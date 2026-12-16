use crate::core::job::{
    CompressionMode, ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult,
    WorkerPoolKind,
};
use crate::engines::image::ensure_vips_initialized;
use async_trait::async_trait;
use libvips::{ops, VipsImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use serde::Deserialize;
use std::path::Path;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

pub const RASTER_TO_SVG_INPUTS: &[&str] = &["png", "jpg", "jpeg", "webp"];
pub const SVG_TO_RASTER_OUTPUTS: &[&str] = &["png", "webp", "jpg", "jpeg"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VectorJobOptions {
    /// HiDPI rasterization scale for SVG -> Raster (default 2.0x, range 0.25..=8.0).
    #[serde(default = "default_svg_scale")]
    pub svg_scale: f32,
    /// Color precision (1..=8) for `vtracer` Raster -> SVG.
    #[serde(default = "default_color_precision")]
    pub color_precision: i32,
}

fn default_svg_scale() -> f32 {
    2.0
}

fn default_color_precision() -> i32 {
    6
}

impl Default for VectorJobOptions {
    fn default() -> Self {
        Self {
            svg_scale: default_svg_scale(),
            color_precision: default_color_precision(),
        }
    }
}

/// Bidirectional Raster <-> Vector engine:
/// - PNG/JPG/WebP -> color `.svg` via `vtracer`
/// - `.svg` -> high-DPI `.png`/`.webp`/`.jpg` via `resvg`
pub struct VectorEngine;

impl VectorEngine {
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

        let input_meta = std::fs::metadata(input_path)
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?;
        let input_bytes = input_meta.len();

        let options: VectorJobOptions = request
            .options
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        if target_ext == "svg" {
            Self::raster_to_svg(request, &input_ext, input_bytes, &options, on_progress, cancel, started_at)
        } else if input_ext == "svg" {
            Self::svg_to_raster(request, &target_ext, input_bytes, &options, on_progress, cancel, started_at)
        } else {
            Err(JobError::UnsupportedFormat {
                format: format!("{input_ext} -> {target_ext}"),
            })
        }
    }

    fn raster_to_svg(
        request: &JobRequest,
        input_ext: &str,
        input_bytes: u64,
        options: &VectorJobOptions,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
        started_at: Instant,
    ) -> Result<JobResult, JobError> {
        if !RASTER_TO_SVG_INPUTS.contains(&input_ext) {
            return Err(JobError::UnsupportedFormat {
                format: format!("{input_ext} -> svg"),
            });
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 25.0,
            stage: "Tracing color vector paths (vtracer)".into(),
        });

        let out_path = Path::new(&request.output_path);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
            }
        }

        let tmp_svg = format!("{}.lancea.part.svg", request.output_path);
        let mut cfg = vtracer::Config::default();
        cfg.color_mode = vtracer::ColorMode::Color;
        cfg.color_precision = options.color_precision.clamp(1, 8);

        if let Err(err) = vtracer::convert_image_to_svg(
            Path::new(&request.input_path),
            Path::new(&tmp_svg),
            cfg,
        ) {
            let _ = std::fs::remove_file(&tmp_svg);
            return Err(JobError::EngineFailure {
                detail: format!("vtracer vectorization failed: {err}"),
            });
        }

        if cancel.is_cancelled() {
            let _ = std::fs::remove_file(&tmp_svg);
            return Err(JobError::Cancelled);
        }

        std::fs::rename(&tmp_svg, out_path)
            .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;

        let output_bytes = std::fs::metadata(out_path)
            .map(|m| m.len())
            .unwrap_or(0);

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

    fn svg_to_raster(
        request: &JobRequest,
        target_ext: &str,
        input_bytes: u64,
        options: &VectorJobOptions,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
        started_at: Instant,
    ) -> Result<JobResult, JobError> {
        if !SVG_TO_RASTER_OUTPUTS.contains(&target_ext) {
            return Err(JobError::UnsupportedFormat {
                format: format!("svg -> {target_ext}"),
            });
        }

        let svg_data = std::fs::read(&request.input_path)
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?;

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 25.0,
            stage: "Parsing SVG tree (resvg)".into(),
        });

        let usvg_opts = usvg::Options::default();
        let tree = usvg::Tree::from_data(&svg_data, &usvg_opts).map_err(|err| {
            JobError::CorruptOrUnreadable {
                path: request.input_path.clone(),
                detail: format!("Invalid SVG document: {err}"),
            }
        })?;

        let scale = options.svg_scale.clamp(0.25, 8.0);
        let size = tree.size();
        let width = ((size.width() * scale).ceil() as u32).max(1);
        let height = ((size.height() * scale).ceil() as u32).max(1);

        let mut pixmap = Pixmap::new(width, height).ok_or_else(|| JobError::EngineFailure {
            detail: format!("Failed to allocate {width}x{height} raster canvas"),
        })?;

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 55.0,
            stage: format!("Rasterizing {width}x{height}px"),
        });

        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());

        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let quality = match request.compression_mode {
            CompressionMode::Lossless => 100,
            CompressionMode::VisuallyLossless { quality } => quality.clamp(50, 100),
            CompressionMode::TargetSize { .. } => 82,
        };
        let lossless = matches!(request.compression_mode, CompressionMode::Lossless);

        let encoded = match target_ext {
            "png" => {
                let raw_png = pixmap.encode_png().map_err(|err| JobError::EngineFailure {
                    detail: format!("PNG encode from SVG failed: {err}"),
                })?;
                let mut ox_opts = oxipng::Options::from_preset(3);
                ox_opts.strip = oxipng::StripChunks::Safe;
                oxipng::optimize_from_memory(&raw_png, &ox_opts).unwrap_or(raw_png)
            }
            "webp" => {
                ensure_vips_initialized()?;
                let rgba = unpremultiply_rgba(pixmap.data());
                let vips_img = VipsImage::new_from_memory(
                    &rgba,
                    width as i32,
                    height as i32,
                    4,
                    ops::BandFormat::Uchar,
                )
                .map_err(|err| JobError::EngineFailure {
                    detail: format!("libvips RGBA import failed: {err}"),
                })?;
                let opts = ops::WebpsaveBufferOptions {
                    q: quality as i32,
                    lossless,
                    effort: 4,
                    strip: true,
                    ..ops::WebpsaveBufferOptions::default()
                };
                ops::webpsave_buffer_with_opts(&vips_img, &opts).map_err(|err| {
                    JobError::EngineFailure {
                        detail: format!("WebP encode from SVG failed: {err}"),
                    }
                })?
            }
            "jpg" | "jpeg" => {
                let rgb = composite_rgba_on_white(pixmap.data());
                let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
                comp.set_size(width as usize, height as usize);
                comp.set_quality(quality as f32);
                comp.set_progressive_mode();
                comp.set_optimize_coding(true);

                let mut out = Vec::new();
                let mut started =
                    comp.start_compress(&mut out)
                        .map_err(|err| JobError::EngineFailure {
                            detail: format!("MozJPEG start failed: {err}"),
                        })?;
                started
                    .write_scanlines(&rgb)
                    .map_err(|err| JobError::EngineFailure {
                        detail: format!("MozJPEG write failed: {err}"),
                    })?;
                started.finish().map_err(|err| JobError::EngineFailure {
                    detail: format!("MozJPEG finish failed: {err}"),
                })?;
                out
            }
            other => {
                return Err(JobError::UnsupportedFormat {
                    format: other.to_string(),
                });
            }
        };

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

/// Converts premultiplied RGBA from `tiny-skia` into straight RGBA for WebP encoding.
pub fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.chunks_exact(4) {
        let a = px[3];
        if a == 0 || a == 255 {
            out.extend_from_slice(px);
        } else {
            let af = a as f32 / 255.0;
            out.push(((px[0] as f32 / af).round() as u32).min(255) as u8);
            out.push(((px[1] as f32 / af).round() as u32).min(255) as u8);
            out.push(((px[2] as f32 / af).round() as u32).min(255) as u8);
            out.push(a);
        }
    }
    out
}

/// Composites premultiplied RGBA onto a solid white background for JPEG output.
pub fn composite_rgba_on_white(premul: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((premul.len() / 4) * 3);
    for px in premul.chunks_exact(4) {
        let inv_a = 255 - px[3] as u16;
        rgb.push((px[0] as u16 + inv_a).min(255) as u8);
        rgb.push((px[1] as u16 + inv_a).min(255) as u8);
        rgb.push((px[2] as u16 + inv_a).min(255) as u8);
    }
    rgb
}

#[async_trait]
impl ConverterEngine for VectorEngine {
    fn name(&self) -> &'static str {
        "vector-vtracer-resvg"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        matches!(category, "web" | "photo") && target_format.eq_ignore_ascii_case("svg")
    }

    fn supports_request(&self, request: &JobRequest) -> bool {
        if !matches!(request.category.as_str(), "web" | "photo") {
            return false;
        }
        let input_ext = Path::new(&request.input_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_ext = request.target_format.to_ascii_lowercase();

        (target_ext == "svg" && RASTER_TO_SVG_INPUTS.contains(&input_ext.as_str()))
            || (input_ext == "svg" && SVG_TO_RASTER_OUTPUTS.contains(&target_ext.as_str()))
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
                detail: format!("Vector worker panicked: {err}"),
            })?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request(input: &str, target: &str) -> JobRequest {
        JobRequest {
            job_id: "vec-test".into(),
            input_path: input.into(),
            output_path: format!("out.{target}"),
            category: "web".into(),
            target_format: target.into(),
            compression_mode: CompressionMode::VisuallyLossless { quality: 84 },
            pool: WorkerPoolKind::Cpu,
            options: None,
        }
    }

    #[test]
    fn routes_raster_to_svg_and_svg_to_raster() {
        let engine = VectorEngine;
        assert!(engine.supports_request(&sample_request("logo.png", "svg")));
        assert!(engine.supports_request(&sample_request("photo.webp", "svg")));
        assert!(engine.supports_request(&sample_request("icon.svg", "png")));
        assert!(engine.supports_request(&sample_request("icon.svg", "webp")));
        assert!(engine.supports_request(&sample_request("icon.svg", "jpg")));
        assert!(!engine.supports_request(&sample_request("photo.png", "webp")));
    }

    #[test]
    fn white_composite_flattens_transparent_pixels() {
        let premul = vec![0, 0, 0, 0, 128, 0, 0, 128, 10, 20, 30, 255];
        let rgb = composite_rgba_on_white(&premul);
        assert_eq!(rgb, vec![255, 255, 255, 255, 127, 127, 10, 20, 30]);
    }
}
