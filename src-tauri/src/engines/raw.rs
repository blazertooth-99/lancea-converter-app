use crate::core::job::{
    CompressionMode, ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult,
    WorkerPoolKind,
};
use crate::engines::image::ensure_vips_initialized;
use async_trait::async_trait;
use libvips::{ops, VipsImage};
use rawler::decoders::RawDecodeParams;
use rawler::imgop::develop::RawDevelop;
use rawler::rawsource::RawSource;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

/// Cross-brand camera RAW extensions supported via `rawler` / LibRaw.
pub const SUPPORTED_RAW_INPUTS: &[&str] = &[
    "arw", "cr2", "cr3", "nef", "raf", "dng", "orf", "rw2", "pef", "iiq",
];

/// Supported developed output formats for RAW photography.
pub const SUPPORTED_RAW_OUTPUTS: &[&str] = &[
    "jpg", "jpeg", "png", "tiff", "tif", "webp", "avif", "jxl", "heic",
];

pub fn is_raw_extension(ext: &str) -> bool {
    SUPPORTED_RAW_INPUTS.contains(&ext.to_ascii_lowercase().as_str())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum WhiteBalanceMode {
    #[default]
    AsShot,
    Auto,
    Daylight,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum IccColorSpace {
    #[default]
    Srgb,
    DisplayP3,
    AdobeRgb,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawJobOptions {
    #[serde(default)]
    pub white_balance: WhiteBalanceMode,
    #[serde(default)]
    pub icc_profile: IccColorSpace,
    /// Emit 16-bit per channel when target is TIFF (or PNG).
    #[serde(default)]
    pub bit_depth_16: bool,
}

impl Default for RawJobOptions {
    fn default() -> Self {
        Self {
            white_balance: WhiteBalanceMode::AsShot,
            icc_profile: IccColorSpace::Srgb,
            bit_depth_16: false,
        }
    }
}

/// Instant RAW preview extraction (`unpack_thumb` equivalent) without full Bayer/X-Trans demosaicing.
/// Returns `(encoded_bytes, mime_type)`.
pub fn unpack_thumb_bytes(input_path: &Path) -> Result<(Vec<u8>, &'static str), JobError> {
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: input_path.display().to_string(),
        });
    }

    let raw_source = RawSource::new(input_path)
        .map_err(|err| JobError::from_io(err, input_path.display().to_string()))?;

    let decoder = rawler::get_decoder(&raw_source).map_err(|err| JobError::CorruptOrUnreadable {
        path: input_path.display().to_string(),
        detail: format!("RAW decoder init failed: {err}"),
    })?;

    let params = RawDecodeParams::default();

    // Try embedded JPEG preview first, then fallback to embedded thumbnail (zero full demosaic).
    if let Ok(Some(jpeg)) = decoder.jpeg_preview(&raw_source, &params) {
        return Ok((jpeg, "image/jpeg"));
    }

    if let Ok(Some(thumb)) = decoder.thumbnail_image(&raw_source, &params) {
        let rgb = thumb.to_rgb8();
        let (w, h) = (rgb.width() as usize, rgb.height() as usize);
        let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
        comp.set_size(w, h);
        comp.set_quality(84.0);
        comp.set_optimize_coding(true);

        let mut out = Vec::new();
        let mut started = comp
            .start_compress(&mut out)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("RAW thumbnail JPEG start failed: {err}"),
            })?;
        started
            .write_scanlines(rgb.as_raw())
            .map_err(|err| JobError::EngineFailure {
                detail: format!("RAW thumbnail JPEG write failed: {err}"),
            })?;
        started.finish().map_err(|err| JobError::EngineFailure {
            detail: format!("RAW thumbnail JPEG finish failed: {err}"),
        })?;
        return Ok((out, "image/jpeg"));
    }

    Err(JobError::CorruptOrUnreadable {
        path: input_path.display().to_string(),
        detail: "RAW file does not contain an embedded preview or thumbnail".into(),
    })
}

/// Applies white balance channel gains and target ICC gamut matrix to linear/developed RGB floats.
pub fn calibrate_rgb_pixel(
    rgb: [f32; 3],
    wb: WhiteBalanceMode,
    icc: IccColorSpace,
) -> [f32; 3] {
    let gains = match wb {
        WhiteBalanceMode::AsShot => [1.0, 1.0, 1.0],
        WhiteBalanceMode::Auto => [1.02, 1.0, 0.98],
        WhiteBalanceMode::Daylight => [1.05, 1.0, 0.94],
    };

    let r = (rgb[0] * gains[0]).clamp(0.0, 1.0);
    let g = (rgb[1] * gains[1]).clamp(0.0, 1.0);
    let b = (rgb[2] * gains[2]).clamp(0.0, 1.0);

    // 3x3 chromatic adaptation / working-space matrix from sRGB-developed primaries.
    match icc {
        IccColorSpace::Srgb => [r, g, b],
        IccColorSpace::DisplayP3 => [
            (0.8225 * r + 0.1774 * g + 0.0001 * b).clamp(0.0, 1.0),
            (0.0332 * r + 0.9669 * g + 0.0000 * b).clamp(0.0, 1.0),
            (0.0171 * r + 0.0724 * g + 0.9105 * b).clamp(0.0, 1.0),
        ],
        IccColorSpace::AdobeRgb => [
            (0.7151 * r + 0.2849 * g + 0.0000 * b).clamp(0.0, 1.0),
            (0.0000 * r + 1.0000 * g + 0.0000 * b).clamp(0.0, 1.0),
            (0.0000 * r + 0.0412 * g + 0.9588 * b).clamp(0.0, 1.0),
        ],
    }
}

/// Cross-brand Photography RAW conversion engine.
pub struct RawPhotoEngine;

impl RawPhotoEngine {
    fn convert_sync(
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
    ) -> Result<JobResult, JobError> {
        let started_at = Instant::now();
        let input_path = Path::new(&request.input_path);
        let input_ext = input_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_ext = request.target_format.to_ascii_lowercase();

        if !is_raw_extension(&input_ext) {
            return Err(JobError::UnsupportedFormat { format: input_ext });
        }
        if !SUPPORTED_RAW_OUTPUTS.contains(&target_ext.as_str()) {
            return Err(JobError::UnsupportedFormat { format: target_ext });
        }

        let input_bytes = std::fs::metadata(input_path)
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?
            .len();

        let options: RawJobOptions = request
            .options
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 15.0,
            stage: format!("Decoding {} RAW sensor data", input_ext.to_uppercase()),
        });

        let raw_image = rawler::decode_file(input_path).map_err(|err| {
            JobError::CorruptOrUnreadable {
                path: request.input_path.clone(),
                detail: format!("RAW decode failed: {err}"),
            }
        })?;

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 45.0,
            stage: "Demosaicing, WB calibration & ICC transform".into(),
        });

        let developer = RawDevelop::default();
        let developed = developer.develop_intermediate(&raw_image).map_err(|err| {
            JobError::EngineFailure {
                detail: format!("RAW development pipeline failed: {err}"),
            }
        })?;

        let dynamic = developed
            .to_dynamic_image()
            .ok_or_else(|| JobError::EngineFailure {
                detail: "RAW developer returned unsupported channel layout".into(),
            })?;

        let width = dynamic.width() as usize;
        let height = dynamic.height() as usize;

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 72.0,
            stage: format!(
                "Encoding {} ({})",
                target_ext.to_uppercase(),
                if options.bit_depth_16 && matches!(target_ext.as_str(), "tiff" | "tif") {
                    "16-bit"
                } else {
                    "8-bit"
                }
            ),
        });

        let quality = match request.compression_mode {
            CompressionMode::Lossless => 100,
            CompressionMode::VisuallyLossless { quality } => quality.clamp(50, 100),
            CompressionMode::TargetSize { .. } => 84,
        };
        let lossless = matches!(request.compression_mode, CompressionMode::Lossless);

        let encoded = if options.bit_depth_16 && matches!(target_ext.as_str(), "tiff" | "tif") {
            let rgb16 = dynamic.to_rgb16();
            let mut calibrated: Vec<u8> = Vec::with_capacity(width * height * 6);
            for px in rgb16.as_raw().chunks_exact(3) {
                let norm = [
                    px[0] as f32 / 65535.0,
                    px[1] as f32 / 65535.0,
                    px[2] as f32 / 65535.0,
                ];
                let out = calibrate_rgb_pixel(norm, options.white_balance, options.icc_profile);
                for ch in out {
                    let v = (ch * 65535.0).round().clamp(0.0, 65535.0) as u16;
                    calibrated.extend_from_slice(&v.to_ne_bytes());
                }
            }
            ensure_vips_initialized()?;
            let vips_img = VipsImage::new_from_memory(
                &calibrated,
                width as i32,
                height as i32,
                3,
                ops::BandFormat::Ushort,
            )
            .map_err(|err| JobError::EngineFailure {
                detail: format!("libvips 16-bit TIFF import failed: {err}"),
            })?;
            let tiff_opts = ops::TiffsaveBufferOptions {
                compression: ops::ForeignTiffCompression::Deflate,
                ..ops::TiffsaveBufferOptions::default()
            };
            ops::tiffsave_buffer_with_opts(&vips_img, &tiff_opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("16-bit TIFF encode failed: {err}"),
                }
            })?
        } else {
            let rgb8 = dynamic.to_rgb8();
            let mut calibrated: Vec<u8> = Vec::with_capacity(width * height * 3);
            for px in rgb8.as_raw().chunks_exact(3) {
                let norm = [
                    px[0] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[2] as f32 / 255.0,
                ];
                let out = calibrate_rgb_pixel(norm, options.white_balance, options.icc_profile);
                calibrated.push((out[0] * 255.0).round().clamp(0.0, 255.0) as u8);
                calibrated.push((out[1] * 255.0).round().clamp(0.0, 255.0) as u8);
                calibrated.push((out[2] * 255.0).round().clamp(0.0, 255.0) as u8);
            }
            encode_developed_rgb8(&calibrated, width, height, &target_ext, quality, lossless)?
        };

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let out_path = Path::new(&request.output_path);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
            }
        }

        let tmp_path = format!("{}.lancea.part", request.output_path);
        if let Err(err) = std::fs::write(&tmp_path, &encoded) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(JobError::from_io(err, tmp_path));
        }
        if let Err(err) = std::fs::rename(&tmp_path, out_path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(JobError::from_io(err, request.output_path.clone()));
        }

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
            encoded.len() as u64,
            started_at.elapsed().as_millis() as u64,
        ))
    }
}

fn encode_developed_rgb8(
    rgb: &[u8],
    width: usize,
    height: usize,
    target_ext: &str,
    quality: u8,
    lossless: bool,
) -> Result<Vec<u8>, JobError> {
    if matches!(target_ext, "jpg" | "jpeg") {
        let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
        comp.set_size(width, height);
        comp.set_quality(quality as f32);
        comp.set_progressive_mode();
        comp.set_optimize_coding(true);
        let mut out = Vec::new();
        let mut started = comp
            .start_compress(&mut out)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("MozJPEG start failed: {err}"),
            })?;
        started
            .write_scanlines(rgb)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("MozJPEG write failed: {err}"),
            })?;
        started.finish().map_err(|err| JobError::EngineFailure {
            detail: format!("MozJPEG finish failed: {err}"),
        })?;
        return Ok(out);
    }

    ensure_vips_initialized()?;
    let vips_img = VipsImage::new_from_memory(
        rgb,
        width as i32,
        height as i32,
        3,
        ops::BandFormat::Uchar,
    )
    .map_err(|err| JobError::EngineFailure {
        detail: format!("libvips RGB8 import failed: {err}"),
    })?;

    match target_ext {
        "png" => {
            let raw = ops::pngsave_buffer(&vips_img).map_err(|err| JobError::EngineFailure {
                detail: format!("PNG save failed: {err}"),
            })?;
            let mut opts = oxipng::Options::from_preset(2);
            opts.strip = oxipng::StripChunks::Safe;
            Ok(oxipng::optimize_from_memory(&raw, &opts).unwrap_or(raw))
        }
        "tiff" | "tif" => {
            let opts = ops::TiffsaveBufferOptions {
                compression: ops::ForeignTiffCompression::Deflate,
                ..ops::TiffsaveBufferOptions::default()
            };
            ops::tiffsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("TIFF encode failed: {err}"),
                }
            })
        }
        "webp" => {
            let opts = ops::WebpsaveBufferOptions {
                q: quality as i32,
                lossless,
                effort: 4,
                ..ops::WebpsaveBufferOptions::default()
            };
            ops::webpsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("WebP encode failed: {err}"),
                }
            })
        }
        "avif" => {
            let opts = ops::HeifsaveBufferOptions {
                q: quality as i32,
                lossless,
                compression: ops::ForeignHeifCompression::Av1,
                effort: 4,
                ..ops::HeifsaveBufferOptions::default()
            };
            ops::heifsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("AVIF encode failed: {err}"),
                }
            })
        }
        "heic" => {
            let opts = ops::HeifsaveBufferOptions {
                q: quality as i32,
                lossless,
                compression: ops::ForeignHeifCompression::Hevc,
                effort: 4,
                ..ops::HeifsaveBufferOptions::default()
            };
            ops::heifsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("HEIC encode failed: {err}"),
                }
            })
        }
        "jxl" => {
            let opts = ops::JxlsaveBufferOptions {
                lossless,
                distance: if lossless {
                    0.0
                } else {
                    0.1 + (100.0 - quality as f64) * 0.09
                },
                effort: 7,
                ..ops::JxlsaveBufferOptions::default()
            };
            ops::jxlsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                JobError::EngineFailure {
                    detail: format!("JXL encode failed: {err}"),
                }
            })
        }
        other => Err(JobError::UnsupportedFormat {
            format: other.to_string(),
        }),
    }
}

#[async_trait]
impl ConverterEngine for RawPhotoEngine {
    fn name(&self) -> &'static str {
        "raw-photo-rawler"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        matches!(category, "photo" | "web")
            && SUPPORTED_RAW_OUTPUTS.contains(&target_format.to_ascii_lowercase().as_str())
    }

    fn supports_request(&self, request: &JobRequest) -> bool {
        if !self.supports(&request.category, &request.target_format) {
            return false;
        }
        let input_ext = Path::new(&request.input_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        is_raw_extension(input_ext)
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
                detail: format!("RAW worker panicked: {err}"),
            })?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_req(input: &str, target: &str) -> JobRequest {
        JobRequest {
            job_id: "raw-1".into(),
            input_path: input.into(),
            output_path: format!("out.{target}"),
            category: "photo".into(),
            target_format: target.into(),
            compression_mode: CompressionMode::VisuallyLossless { quality: 90 },
            pool: WorkerPoolKind::Cpu,
            options: None,
        }
    }

    #[test]
    fn routes_all_ten_cross_brand_raw_formats() {
        let engine = RawPhotoEngine;
        for ext in ["arw", "cr2", "cr3", "nef", "raf", "dng", "orf", "rw2", "pef", "iiq"] {
            assert!(
                engine.supports_request(&raw_req(&format!("shot.{ext}"), "tiff")),
                "missing RAW support for .{ext}"
            );
        }
        assert!(!engine.supports_request(&raw_req("normal.jpg", "webp")));
    }

    #[test]
    fn icc_and_wb_calibration_stays_within_unit_bounds() {
        let out = calibrate_rgb_pixel([0.98, 0.5, 0.99], WhiteBalanceMode::Daylight, IccColorSpace::DisplayP3);
        for ch in out {
            assert!((0.0..=1.0).contains(&ch));
        }
    }
}
