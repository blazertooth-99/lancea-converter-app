use crate::core::job::{
    CompressionMode, ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult,
    WorkerPoolKind,
};
use async_trait::async_trait;
use base64::Engine as _;
use libvips::{ops, VipsApp, VipsImage};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

/// Supported raster input extensions (handled via libvips + libheif + libjxl + MozJPEG).
pub const SUPPORTED_IMAGE_INPUTS: &[&str] = &[
    "png", "jpg", "jpeg", "heic", "heif", "bmp", "tiff", "tif", "gif", "webp", "jxl",
];

/// Supported raster output extensions.
pub const SUPPORTED_IMAGE_OUTPUTS: &[&str] = &[
    "webp", "avif", "jxl", "jpg", "jpeg", "png", "tiff", "tif", "heic",
];

/// Default responsive `srcset` breakpoints.
pub const DEFAULT_SRCSET_WIDTHS: &[u32] = &[480, 768, 1280, 1920];

/// Default multi-size web icon pack dimensions (px).
pub const DEFAULT_ICON_SIZES: &[u32] = &[16, 32, 48, 64, 128, 180, 192, 512];

static VIPS_INSTANCE: OnceLock<Result<VipsApp, String>> = OnceLock::new();

/// Ensures `libvips` is initialized once per process (persistent instance).
pub fn ensure_vips_initialized() -> Result<(), JobError> {
    let init = VIPS_INSTANCE.get_or_init(|| {
        VipsApp::new("lancea-converter", false)
            .map(|app| {
                // Keep libvips internal thread pool bounded so our Tokio cpu_pool controls concurrency.
                app.concurrency_set(2);
                app
            })
            .map_err(|err| format!("Failed to initialize libvips: {err}"))
    });

    match init {
        Ok(_) => Ok(()),
        Err(detail) => Err(JobError::EngineFailure {
            detail: detail.clone(),
        }),
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImageJobOptions {
    /// When true and input is JPEG with target JXL, perform reversible lossless JPEG -> JXL archival.
    #[serde(default)]
    pub reversible_jxl: bool,
    /// When true, prefer lossless WebP even in non-lossless mode.
    #[serde(default)]
    pub lossless_webp: bool,
    /// Force PNG8 palette quantization (`imagequant` / pngquant).
    #[serde(default)]
    pub png8: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailResult {
    pub input_path: String,
    pub data_url: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SrcsetPackRequest {
    pub input_path: String,
    pub output_dir: String,
    #[serde(default)]
    pub widths: Vec<u32>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default = "default_visual_quality")]
    pub quality: u8,
    #[serde(default)]
    pub alt_text: String,
    #[serde(default = "default_sizes_attr")]
    pub sizes_attr: String,
}

fn default_visual_quality() -> u8 {
    82
}

fn default_sizes_attr() -> String {
    "(max-width: 768px) 100vw, 80vw".to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SrcsetVariantFile {
    pub format: String,
    pub width: u32,
    pub output_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SrcsetPackResult {
    pub input_path: String,
    pub source_width: u32,
    pub source_height: u32,
    pub variants: Vec<SrcsetVariantFile>,
    pub picture_html: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconPackRequest {
    pub input_path: String,
    pub output_dir: String,
    #[serde(default)]
    pub sizes: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconVariantFile {
    pub size: u32,
    pub output_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconPackResult {
    pub input_path: String,
    pub icons: Vec<IconVariantFile>,
    pub html_links: String,
}

/// Outcome of the mandatory output-size guardrail check.
#[derive(Debug, PartialEq, Eq)]
pub enum GuardrailOutcome {
    Optimized(Vec<u8>),
    AlreadyOptimal,
}

/// Mandatory guardrail: if the newly encoded payload is not strictly smaller than the
/// original input file, discard it and keep the original file untouched (`AlreadyOptimal`).
pub fn apply_size_guardrail(input_bytes: u64, encoded: Vec<u8>) -> GuardrailOutcome {
    if encoded.len() as u64 >= input_bytes {
        GuardrailOutcome::AlreadyOptimal
    } else {
        GuardrailOutcome::Optimized(encoded)
    }
}

/// Binary searches encoder quality in `[min_q, max_q]` to find the highest quality whose
/// output fits within `target_bytes`. Runs at most `max_iters` evaluations.
pub fn binary_search_quality<F>(
    target_bytes: u64,
    min_q: u8,
    max_q: u8,
    max_iters: usize,
    mut encode_at_quality: F,
) -> Result<(u8, Vec<u8>), JobError>
where
    F: FnMut(u8) -> Result<Vec<u8>, JobError>,
{
    let mut low = min_q.min(max_q);
    let mut high = max_q.max(min_q);
    let mut best_fit: Option<(u8, Vec<u8>)> = None;
    let mut smallest_overall: Option<(u8, Vec<u8>)> = None;

    for _ in 0..max_iters {
        if low > high {
            break;
        }
        let mid = low + (high - low) / 2;
        let bytes = encode_at_quality(mid)?;
        let len = bytes.len() as u64;

        let is_smaller = smallest_overall
            .as_ref()
            .map(|(_, prev)| len < prev.len() as u64)
            .unwrap_or(true);
        if is_smaller {
            smallest_overall = Some((mid, bytes.clone()));
        }

        if len <= target_bytes {
            best_fit = Some((mid, bytes));
            if mid == high {
                break;
            }
            low = mid.saturating_add(1);
        } else {
            if mid == low {
                break;
            }
            high = mid.saturating_sub(1);
        }
    }

    best_fit
        .or(smallest_overall)
        .ok_or_else(|| JobError::EngineFailure {
            detail: "Target-size binary search failed to produce output".into(),
        })
}

/// Filters requested responsive widths so images are never upscaled beyond `source_width`.
pub fn filter_responsive_widths(requested: &[u32], source_width: u32) -> Vec<u32> {
    let mut widths: Vec<u32> = requested
        .iter()
        .copied()
        .filter(|&w| w > 0 && w <= source_width)
        .collect();
    widths.sort_unstable();
    widths.dedup();
    if widths.is_empty() && source_width > 0 {
        widths.push(source_width);
    }
    widths
}

/// Builds a copy-ready `<picture>` HTML snippet from generated responsive variants.
pub fn build_picture_snippet(
    variants: &[SrcsetVariantFile],
    alt_text: &str,
    sizes_attr: &str,
) -> String {
    let mut lines = Vec::new();
    lines.push("<picture>".to_string());

    for (fmt, mime) in [("avif", "image/avif"), ("webp", "image/webp")] {
        let mut entries: Vec<&SrcsetVariantFile> =
            variants.iter().filter(|v| v.format == fmt).collect();
        entries.sort_by_key(|v| v.width);

        if !entries.is_empty() {
            let srcset = entries
                .iter()
                .map(|v| {
                    let name = Path::new(&v.output_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&v.output_path);
                    format!("{name} {}w", v.width)
                })
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "  <source type=\"{mime}\" srcset=\"{srcset}\" sizes=\"{sizes_attr}\" />"
            ));
        }
    }

    let fallback = variants
        .iter()
        .filter(|v| v.format == "webp")
        .max_by_key(|v| v.width)
        .or_else(|| variants.last());

    if let Some(fb) = fallback {
        let fb_name = Path::new(&fb.output_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&fb.output_path);
        lines.push(format!(
            "  <img src=\"{fb_name}\" alt=\"{alt_text}\" loading=\"lazy\" decoding=\"async\" />"
        ));
    }

    lines.push("</picture>".to_string());
    lines.join("\n")
}

/// Maps perceptual quality `1..=100` to libjxl Butteraugli distance (`0.0` lossless .. `15.0`).
fn quality_to_jxl_distance(quality: u8) -> f64 {
    let q = quality.clamp(1, 100) as f64;
    if q >= 100.0 {
        0.0
    } else if q >= 30.0 {
        0.1 + (100.0 - q) * 0.09
    } else {
        6.4 + (30.0 - q) * 0.25
    }
}

/// Fast shrink-on-load thumbnail generator using `libvips::ops::thumbnail`.
pub fn generate_thumbnail_sync(
    input_path: &str,
    max_size: u32,
) -> Result<ThumbnailResult, JobError> {
    ensure_vips_initialized()?;

    if !Path::new(input_path).is_file() {
        return Err(JobError::InputNotFound {
            path: input_path.to_string(),
        });
    }

    let thumb = ops::thumbnail(input_path, max_size as i32).map_err(|err| {
        JobError::CorruptOrUnreadable {
            path: input_path.to_string(),
            detail: format!("libvips thumbnail decode failed: {err}"),
        }
    })?;

    let width = thumb.get_width();
    let height = thumb.get_height();

    let webp_opts = ops::WebpsaveBufferOptions {
        q: 76,
        effort: 2,
        strip: true,
        ..ops::WebpsaveBufferOptions::default()
    };

    let bytes = ops::webpsave_buffer_with_opts(&thumb, &webp_opts).map_err(|err| {
        JobError::EngineFailure {
            detail: format!("libvips thumbnail webp encode failed: {err}"),
        }
    })?;

    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(ThumbnailResult {
        input_path: input_path.to_string(),
        data_url: format!("data:image/webp;base64,{encoded}"),
        width,
        height,
    })
}

/// Generates a responsive multi-width `srcset` pack (480w, 768w, 1280w, 1920w) in WebP/AVIF.
pub fn generate_srcset_pack_sync(request: &SrcsetPackRequest) -> Result<SrcsetPackResult, JobError> {
    ensure_vips_initialized()?;

    let input_path = Path::new(&request.input_path);
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: request.input_path.clone(),
        });
    }

    let out_dir = Path::new(&request.output_dir);
    std::fs::create_dir_all(out_dir)
        .map_err(|err| JobError::from_io(err, request.output_dir.clone()))?;

    let probe = VipsImage::new_from_file(&request.input_path).map_err(|err| {
        JobError::CorruptOrUnreadable {
            path: request.input_path.clone(),
            detail: format!("libvips failed to open image: {err}"),
        }
    })?;
    let source_width = probe.get_width().max(1) as u32;
    let source_height = probe.get_height().max(1) as u32;

    let widths = filter_responsive_widths(
        if request.widths.is_empty() {
            DEFAULT_SRCSET_WIDTHS
        } else {
            &request.widths
        },
        source_width,
    );

    let formats: Vec<String> = if request.formats.is_empty() {
        vec!["avif".to_string(), "webp".to_string()]
    } else {
        request
            .formats
            .iter()
            .map(|f| f.to_ascii_lowercase())
            .filter(|f| f == "webp" || f == "avif")
            .collect()
    };

    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let quality = request.quality.clamp(40, 100);
    let mut variants = Vec::new();

    for width in widths {
        // Shrink-on-load directly to target breakpoint width.
        let resized = ops::thumbnail(&request.input_path, width as i32).map_err(|err| {
            JobError::EngineFailure {
                detail: format!("libvips resize to {width}w failed: {err}"),
            }
        })?;

        for fmt in &formats {
            let encoded = match fmt.as_str() {
                "avif" => encode_avif_buffer(&resized, quality, false)?,
                _ => encode_webp_buffer(&resized, quality, false)?,
            };

            let out_path = out_dir.join(format!("{stem}-{width}w.{fmt}"));
            let out_path_str = out_path.display().to_string();
            write_atomic_file(&out_path_str, &encoded)?;

            variants.push(SrcsetVariantFile {
                format: fmt.clone(),
                width,
                output_path: out_path_str,
                size_bytes: encoded.len() as u64,
            });
        }
    }

    let picture_html = build_picture_snippet(&variants, &request.alt_text, &request.sizes_attr);

    Ok(SrcsetPackResult {
        input_path: request.input_path.clone(),
        source_width,
        source_height,
        variants,
        picture_html,
    })
}

/// Generates a multi-size square web icon pack (favicon & PWA icons) + HTML `<link>` tags.
pub fn generate_icon_pack_sync(request: &IconPackRequest) -> Result<IconPackResult, JobError> {
    ensure_vips_initialized()?;

    let input_path = Path::new(&request.input_path);
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: request.input_path.clone(),
        });
    }

    let out_dir = Path::new(&request.output_dir);
    std::fs::create_dir_all(out_dir)
        .map_err(|err| JobError::from_io(err, request.output_dir.clone()))?;

    let sizes: Vec<u32> = if request.sizes.is_empty() {
        DEFAULT_ICON_SIZES.to_vec()
    } else {
        request.sizes.clone()
    };

    let mut icons = Vec::new();
    let mut html_lines = Vec::new();

    for size in sizes {
        let thumb_opts = ops::ThumbnailOptions {
            height: size as i32,
            crop: ops::Interesting::Centre,
            ..ops::ThumbnailOptions::default()
        };
        let square = ops::thumbnail_with_opts(&request.input_path, size as i32, &thumb_opts)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("libvips icon thumbnail {size}px failed: {err}"),
            })?;

        let raw_png = ops::pngsave_buffer(&square).map_err(|err| JobError::EngineFailure {
            detail: format!("PNG icon encode failed: {err}"),
        })?;
        let optimized = optimize_png_lossless(&raw_png)?;

        let file_name = if size == 180 {
            "apple-touch-icon.png".to_string()
        } else {
            format!("icon-{size}x{size}.png")
        };
        let out_path = out_dir.join(&file_name);
        let out_path_str = out_path.display().to_string();
        write_atomic_file(&out_path_str, &optimized)?;

        if size == 180 {
            html_lines.push(format!(
                "<link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/{file_name}\" />"
            ));
        } else {
            html_lines.push(format!(
                "<link rel=\"icon\" type=\"image/png\" sizes=\"{size}x{size}\" href=\"/{file_name}\" />"
            ));
        }

        icons.push(IconVariantFile {
            size,
            output_path: out_path_str,
            size_bytes: optimized.len() as u64,
        });
    }

    Ok(IconPackResult {
        input_path: request.input_path.clone(),
        icons,
        html_links: html_lines.join("\n"),
    })
}

fn write_atomic_file(output_path: &str, bytes: &[u8]) -> Result<(), JobError> {
    let path = Path::new(output_path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
        }
    }

    let tmp_path = format!("{output_path}.lancea.part");
    if let Err(err) = std::fs::write(&tmp_path, bytes) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(JobError::from_io(err, tmp_path));
    }

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(JobError::from_io(err, output_path.to_string()));
    }

    Ok(())
}

fn optimize_png_lossless(png_bytes: &[u8]) -> Result<Vec<u8>, JobError> {
    let mut opts = oxipng::Options::from_preset(3);
    opts.strip = oxipng::StripChunks::Safe;
    oxipng::optimize_from_memory(png_bytes, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("OxiPNG optimization failed: {err}"),
    })
}

fn encode_png8_quantized(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> Result<Vec<u8>, JobError> {
    let mut liq = imagequant::new();
    let max_q = quality.clamp(10, 100);
    let min_q = max_q.saturating_sub(25);
    liq.set_quality(min_q, max_q)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("imagequant quality error: {err:?}"),
        })?;
    liq.set_speed(4).map_err(|err| JobError::EngineFailure {
        detail: format!("imagequant speed error: {err:?}"),
    })?;

    let pixels: Vec<imagequant::RGBA> = rgba
        .chunks_exact(4)
        .map(|px| imagequant::RGBA::new(px[0], px[1], px[2], px[3]))
        .collect();

    let mut img =
        liq.new_image(pixels, width, height, 0.0)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("imagequant image creation failed: {err:?}"),
            })?;

    let mut res = liq
        .quantize(&mut img)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("imagequant quantization failed: {err:?}"),
        })?;
    let (palette, indexed_pixels) = res.remapped(&mut img).map_err(|err| JobError::EngineFailure {
        detail: format!("imagequant remap failed: {err:?}"),
    })?;

    let mut png_buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_buf, width as u32, height as u32);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);

        let rgb_palette: Vec<u8> = palette.iter().flat_map(|c| [c.r, c.g, c.b]).collect();
        let alpha_trns: Vec<u8> = palette.iter().map(|c| c.a).collect();
        encoder.set_palette(rgb_palette);
        if alpha_trns.iter().any(|&a| a < 255) {
            encoder.set_trns(alpha_trns);
        }

        let mut writer = encoder.write_header().map_err(|err| JobError::EngineFailure {
            detail: format!("PNG8 header error: {err}"),
        })?;
        writer
            .write_image_data(&indexed_pixels)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("PNG8 write error: {err}"),
            })?;
    }

    optimize_png_lossless(&png_buf)
}

/// Pure lossless JPEG metadata strip: removes EXIF/XMP/COM/APPn segments while preserving
/// SOI, DQT, DHT, SOF, DRI, and SOS entropy-coded DCT data bit-for-bit (zero re-encode).
pub fn strip_jpeg_metadata_lossless(input: &[u8]) -> Result<Vec<u8>, JobError> {
    if input.len() < 4 || input[0] != 0xFF || input[1] != 0xD8 {
        return Err(JobError::CorruptOrUnreadable {
            path: "<memory>".into(),
            detail: "Invalid JPEG header (missing SOI marker 0xFFD8)".into(),
        });
    }

    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2;

    while i + 1 < input.len() {
        if input[i] != 0xFF {
            // Unexpected byte outside marker; copy remainder verbatim to avoid data loss.
            out.extend_from_slice(&input[i..]);
            return Ok(out);
        }
        while i < input.len() && input[i] == 0xFF {
            i += 1;
        }
        if i >= input.len() {
            break;
        }
        let marker = input[i];
        i += 1;

        // EOI or standalone markers without length
        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if i + 1 >= input.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([input[i], input[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > input.len() {
            return Err(JobError::CorruptOrUnreadable {
                path: "<memory>".into(),
                detail: "Truncated JPEG marker segment".into(),
            });
        }

        // Start of Scan (0xDA): copy header + entire entropy-coded stream verbatim.
        if marker == 0xDA {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&input[i..]);
            return Ok(out);
        }

        // Strip COM (0xFE) and APP1..APP15 (0xE1..=0xEF), keep APP0 (JFIF) and all decoding tables.
        let strip_segment = marker == 0xFE || (0xE1..=0xEF).contains(&marker);
        if !strip_segment {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&input[i..i + seg_len]);
        }
        i += seg_len;
    }

    Ok(out)
}

/// Encodes RGB pixels using MozJPEG progressive encoder.
fn encode_mozjpeg_progressive(
    rgb: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> Result<Vec<u8>, JobError> {
    let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
    comp.set_size(width, height);
    comp.set_quality(quality.clamp(10, 100) as f32);
    comp.set_progressive_mode();
    comp.set_optimize_coding(true);

    let mut out = Vec::new();
    let mut started = comp
        .start_compress(&mut out)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("MozJPEG start_compress failed: {err}"),
        })?;
    started
        .write_scanlines(rgb)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("MozJPEG write_scanlines failed: {err}"),
        })?;
    started.finish().map_err(|err| JobError::EngineFailure {
        detail: format!("MozJPEG finish failed: {err}"),
    })?;

    Ok(out)
}

fn encode_webp_buffer(img: &VipsImage, quality: u8, lossless: bool) -> Result<Vec<u8>, JobError> {
    let opts = ops::WebpsaveBufferOptions {
        q: quality.clamp(1, 100) as i32,
        lossless,
        effort: 4,
        smart_subsample: !lossless,
        strip: true,
        ..ops::WebpsaveBufferOptions::default()
    };
    ops::webpsave_buffer_with_opts(img, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("WebP encode failed: {err}"),
    })
}

fn encode_avif_buffer(img: &VipsImage, quality: u8, lossless: bool) -> Result<Vec<u8>, JobError> {
    let opts = ops::HeifsaveBufferOptions {
        q: quality.clamp(1, 100) as i32,
        lossless,
        compression: ops::ForeignHeifCompression::Av1,
        effort: 4,
        strip: true,
        ..ops::HeifsaveBufferOptions::default()
    };
    ops::heifsave_buffer_with_opts(img, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("AVIF encode failed: {err}"),
    })
}

fn encode_heic_buffer(img: &VipsImage, quality: u8, lossless: bool) -> Result<Vec<u8>, JobError> {
    let opts = ops::HeifsaveBufferOptions {
        q: quality.clamp(1, 100) as i32,
        lossless,
        compression: ops::ForeignHeifCompression::Hevc,
        effort: 4,
        strip: true,
        ..ops::HeifsaveBufferOptions::default()
    };
    ops::heifsave_buffer_with_opts(img, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("HEIC encode failed: {err}"),
    })
}

fn encode_jxl_buffer(img: &VipsImage, quality: u8, lossless: bool) -> Result<Vec<u8>, JobError> {
    let opts = ops::JxlsaveBufferOptions {
        lossless,
        distance: if lossless {
            0.0
        } else {
            quality_to_jxl_distance(quality)
        },
        effort: 7,
        ..ops::JxlsaveBufferOptions::default()
    };
    ops::jxlsave_buffer_with_opts(img, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("JXL encode failed: {err}"),
    })
}

fn encode_tiff_buffer(img: &VipsImage, lossless: bool, quality: u8) -> Result<Vec<u8>, JobError> {
    let opts = ops::TiffsaveBufferOptions {
        compression: if lossless {
            ops::ForeignTiffCompression::Deflate
        } else {
            ops::ForeignTiffCompression::Jpeg
        },
        q: quality.clamp(1, 100) as i32,
        strip: true,
        ..ops::TiffsaveBufferOptions::default()
    };
    ops::tiffsave_buffer_with_opts(img, &opts).map_err(|err| JobError::EngineFailure {
        detail: format!("TIFF encode failed: {err}"),
    })
}

fn extract_rgb_bytes(img: &VipsImage) -> Result<(Vec<u8>, usize, usize), JobError> {
    let srgb = ops::colourspace(img, ops::Interpretation::Srgb).map_err(|err| {
        JobError::EngineFailure {
            detail: format!("sRGB colourspace conversion failed: {err}"),
        }
    })?;
    let rgb = if srgb.get_bands() > 3 {
        ops::extract_band_with_opts(
            &srgb,
            0,
            &ops::ExtractBandOptions {
                n: 3,
                ..ops::ExtractBandOptions::default()
            },
        )
        .map_err(|err| JobError::EngineFailure {
            detail: format!("RGB band extraction failed: {err}"),
        })?
    } else {
        srgb
    };
    let width = rgb.get_width() as usize;
    let height = rgb.get_height() as usize;
    let bytes = rgb.image_write_to_memory();
    Ok((bytes, width, height))
}

fn extract_rgba_bytes(img: &VipsImage) -> Result<(Vec<u8>, usize, usize), JobError> {
    let srgb = ops::colourspace(img, ops::Interpretation::Srgb).map_err(|err| {
        JobError::EngineFailure {
            detail: format!("sRGB colourspace conversion failed: {err}"),
        }
    })?;
    let rgba = if srgb.get_bands() == 3 {
        ops::bandjoin_const(&srgb, &mut [255.0]).map_err(|err| JobError::EngineFailure {
            detail: format!("Alpha channel append failed: {err}"),
        })?
    } else {
        srgb
    };
    let width = rgba.get_width() as usize;
    let height = rgba.get_height() as usize;
    let bytes = rgba.image_write_to_memory();
    Ok((bytes, width, height))
}

/// Multi-format Web & Photography raster conversion engine backed by persistent `libvips`,
/// `oxipng`, `imagequant` (`pngquant`), and `mozjpeg`.
pub struct WebImageEngine;

impl WebImageEngine {
    fn convert_sync(
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
    ) -> Result<JobResult, JobError> {
        let started_at = Instant::now();
        ensure_vips_initialized()?;

        let input_path = Path::new(&request.input_path);
        let input_ext = input_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_ext = request.target_format.to_ascii_lowercase();

        if !SUPPORTED_IMAGE_INPUTS.contains(&input_ext.as_str()) {
            return Err(JobError::UnsupportedFormat { format: input_ext });
        }
        if !SUPPORTED_IMAGE_OUTPUTS.contains(&target_ext.as_str()) {
            return Err(JobError::UnsupportedFormat { format: target_ext });
        }

        let raw_input = std::fs::read(input_path)
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?;
        let input_bytes = raw_input.len() as u64;

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 18.0,
            stage: "Decoding via libvips".into(),
        });

        let options: ImageJobOptions = request
            .options
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        // Fast-path: pure lossless PNG -> PNG via OxiPNG without full bitmap decode.
        let encoded = if matches!(request.compression_mode, CompressionMode::Lossless)
            && input_ext == "png"
            && target_ext == "png"
            && !options.png8
        {
            let _ = on_progress.send(JobProgressEvent::Progress {
                job_id: request.job_id.clone(),
                percent: 55.0,
                stage: "OxiPNG lossless optimization".into(),
            });
            optimize_png_lossless(&raw_input)?
        } else if matches!(request.compression_mode, CompressionMode::Lossless)
            && matches!(input_ext.as_str(), "jpg" | "jpeg")
            && matches!(target_ext.as_str(), "jpg" | "jpeg")
        {
            let _ = on_progress.send(JobProgressEvent::Progress {
                job_id: request.job_id.clone(),
                percent: 55.0,
                stage: "Lossless JPEG metadata strip".into(),
            });
            strip_jpeg_metadata_lossless(&raw_input)?
        } else {
            let image = VipsImage::new_from_file(&request.input_path).map_err(|err| {
                JobError::CorruptOrUnreadable {
                    path: request.input_path.clone(),
                    detail: format!("libvips failed to decode image: {err}"),
                }
            })?;

            if cancel.is_cancelled() {
                return Err(JobError::Cancelled);
            }

            let _ = on_progress.send(JobProgressEvent::Progress {
                job_id: request.job_id.clone(),
                percent: 45.0,
                stage: format!("Encoding {}", target_ext.to_uppercase()),
            });

            match &request.compression_mode {
                CompressionMode::Lossless => {
                    encode_for_mode(&image, &target_ext, 100, true, &options)?
                }
                CompressionMode::VisuallyLossless { quality } => {
                    let q = (*quality).clamp(50, 100);
                    let force_lossless = target_ext == "jxl" && options.reversible_jxl;
                    encode_for_mode(&image, &target_ext, q, force_lossless, &options)?
                }
                CompressionMode::TargetSize { target_bytes } => {
                    let target = (*target_bytes).max(1024);
                    let _ = on_progress.send(JobProgressEvent::Progress {
                        job_id: request.job_id.clone(),
                        percent: 62.0,
                        stage: format!("Target size search ({} KB)", target / 1024),
                    });

                    if target_ext == "png" {
                        let (rgba, w, h) = extract_rgba_bytes(&image)?;
                        let (_, best) = binary_search_quality(target, 15, 95, 7, |q| {
                            if cancel.is_cancelled() {
                                return Err(JobError::Cancelled);
                            }
                            encode_png8_quantized(&rgba, w, h, q)
                        })?;
                        best
                    } else {
                        let (_, best) = binary_search_quality(target, 15, 95, 7, |q| {
                            if cancel.is_cancelled() {
                                return Err(JobError::Cancelled);
                            }
                            encode_for_mode(&image, &target_ext, q, false, &options)
                        })?;
                        best
                    }
                }
            }
        };

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 90.0,
            stage: "Verifying size guardrail".into(),
        });

        // Mandatory size guardrail: preserve original when output >= input.
        match apply_size_guardrail(input_bytes, encoded) {
            GuardrailOutcome::AlreadyOptimal => {
                write_atomic_file(&request.output_path, &raw_input)?;
                let _ = on_progress.send(JobProgressEvent::Progress {
                    job_id: request.job_id.clone(),
                    percent: 100.0,
                    stage: "Sudah Optimal".into(),
                });
                Ok(JobResult::already_optimal(
                    request.job_id.clone(),
                    request.input_path.clone(),
                    request.output_path.clone(),
                    input_bytes,
                    started_at.elapsed().as_millis() as u64,
                ))
            }
            GuardrailOutcome::Optimized(bytes) => {
                let output_bytes = bytes.len() as u64;
                write_atomic_file(&request.output_path, &bytes)?;
                let _ = on_progress.send(JobProgressEvent::Progress {
                    job_id: request.job_id.clone(),
                    percent: 100.0,
                    stage: "Selesai".into(),
                });
                Ok(JobResult::from_metrics(
                    request.job_id.clone(),
                    request.input_path.clone(),
                    request.output_path.clone(),
                    input_bytes,
                    output_bytes,
                    started_at.elapsed().as_millis() as u64,
                ))
            }
        }
    }
}

fn encode_for_mode(
    image: &VipsImage,
    target_ext: &str,
    quality: u8,
    lossless: bool,
    options: &ImageJobOptions,
) -> Result<Vec<u8>, JobError> {
    match target_ext {
        "webp" => encode_webp_buffer(image, quality, lossless || options.lossless_webp),
        "avif" => encode_avif_buffer(image, quality, lossless),
        "heic" => encode_heic_buffer(image, quality, lossless),
        "jxl" => encode_jxl_buffer(image, quality, lossless || options.reversible_jxl),
        "jpg" | "jpeg" => {
            let (rgb, w, h) = extract_rgb_bytes(image)?;
            encode_mozjpeg_progressive(&rgb, w, h, quality)
        }
        "png" => {
            if options.png8 && !lossless {
                let (rgba, w, h) = extract_rgba_bytes(image)?;
                encode_png8_quantized(&rgba, w, h, quality)
            } else {
                let raw_png =
                    ops::pngsave_buffer(image).map_err(|err| JobError::EngineFailure {
                        detail: format!("PNG save failed: {err}"),
                    })?;
                optimize_png_lossless(&raw_png)
            }
        }
        "tiff" | "tif" => encode_tiff_buffer(image, lossless, quality),
        other => Err(JobError::UnsupportedFormat {
            format: other.to_string(),
        }),
    }
}

#[async_trait]
impl ConverterEngine for WebImageEngine {
    fn name(&self) -> &'static str {
        "web-image-libvips"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        matches!(category, "web" | "photo")
            && SUPPORTED_IMAGE_OUTPUTS.contains(&target_format.to_ascii_lowercase().as_str())
    }

    fn preferred_pool(&self) -> WorkerPoolKind {
        WorkerPoolKind::Cpu
    }

    async fn convert(
        &self,
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: CancellationToken,
    ) -> Result<JobResult, JobError> {
        let req = request.clone();
        let ch = on_progress.clone();
        tokio::task::spawn_blocking(move || Self::convert_sync(&req, &ch, &cancel))
            .await
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Image worker panicked: {err}"),
            })?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardrail_marks_already_optimal_when_output_not_smaller() {
        let input_bytes = 50_000;
        let larger = vec![0u8; 52_000];
        let equal = vec![0u8; 50_000];

        assert_eq!(
            apply_size_guardrail(input_bytes, larger),
            GuardrailOutcome::AlreadyOptimal
        );
        assert_eq!(
            apply_size_guardrail(input_bytes, equal),
            GuardrailOutcome::AlreadyOptimal
        );
    }

    #[test]
    fn guardrail_accepts_smaller_output() {
        let input_bytes = 50_000;
        let smaller = vec![7u8; 31_200];

        match apply_size_guardrail(input_bytes, smaller.clone()) {
            GuardrailOutcome::Optimized(out) => assert_eq!(out.len(), 31_200),
            GuardrailOutcome::AlreadyOptimal => panic!("expected optimized output"),
        }
    }

    #[test]
    fn binary_search_hits_highest_quality_under_target_size() {
        // Synthetic monotonic encoder: size = quality * 1_000 bytes.
        let (best_q, payload) = binary_search_quality(64_500, 10, 95, 7, |q| {
            Ok(vec![0u8; (q as usize) * 1_000])
        })
        .expect("binary search should succeed");

        assert!(payload.len() <= 64_500);
        assert!(best_q >= 63 && best_q <= 64);
    }

    #[test]
    fn responsive_widths_never_upscale_beyond_source() {
        let widths = filter_responsive_widths(DEFAULT_SRCSET_WIDTHS, 1024);
        assert_eq!(widths, vec![480, 768]);

        let tiny = filter_responsive_widths(DEFAULT_SRCSET_WIDTHS, 320);
        assert_eq!(tiny, vec![320]);
    }

    #[test]
    fn picture_snippet_includes_avif_webp_and_fallback_img() {
        let variants = vec![
            SrcsetVariantFile {
                format: "avif".into(),
                width: 480,
                output_path: "/out/hero-480w.avif".into(),
                size_bytes: 12_000,
            },
            SrcsetVariantFile {
                format: "webp".into(),
                width: 768,
                output_path: "/out/hero-768w.webp".into(),
                size_bytes: 24_000,
            },
        ];

        let html = build_picture_snippet(&variants, "Hero Banner", "100vw");
        assert!(html.contains("<picture>"));
        assert!(html.contains("type=\"image/avif\""));
        assert!(html.contains("hero-480w.avif 480w"));
        assert!(html.contains("type=\"image/webp\""));
        assert!(html.contains("hero-768w.webp 768w"));
        assert!(html.contains("<img src=\"hero-768w.webp\" alt=\"Hero Banner\""));
    }

    #[test]
    fn engine_supports_all_required_web_formats() {
        let engine = WebImageEngine;
        for fmt in ["webp", "avif", "jxl", "jpg", "png", "tiff", "heic"] {
            assert!(engine.supports("web", fmt), "missing support for {fmt}");
        }
        assert!(!engine.supports("web", "svg"));
    }

    #[test]
    fn lossless_jpeg_stripper_removes_exif_and_preserves_scan_data() {
        // SOI + APP1 (EXIF, 6 bytes) + COM (4 bytes) + SOS + payload + EOI
        let jpeg = vec![
            0xFF, 0xD8, // SOI
            0xFF, 0xE1, 0x00, 0x06, b'E', b'x', b'i', b'f', // APP1
            0xFF, 0xFE, 0x00, 0x04, b'H', b'i', // COM
            0xFF, 0xDA, 0x00, 0x03, 0x00, // SOS header
            0xAA, 0xBB, 0xCC, // entropy scan payload
            0xFF, 0xD9, // EOI
        ];

        let stripped = strip_jpeg_metadata_lossless(&jpeg).expect("should strip cleanly");
        assert_eq!(
            stripped,
            vec![0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x03, 0x00, 0xAA, 0xBB, 0xCC, 0xFF, 0xD9]
        );
    }
}
