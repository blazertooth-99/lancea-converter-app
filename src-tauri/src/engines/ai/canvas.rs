use crate::core::job::JobError;
use image::{imageops, ImageFormat, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Post-cutout background fill mode for Smart Canvas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CanvasBackground {
    #[default]
    Transparent,
    Solid {
        hex: String,
    },
    /// Standard Indonesian red passport background (`#DB1514`).
    PassportRed,
    /// Standard Indonesian blue passport background (`#0B4EA2`).
    PassportBlue,
    Gradient {
        #[serde(rename = "startHex")]
        start_hex: String,
        #[serde(rename = "endHex")]
        end_hex: String,
        #[serde(rename = "angleDeg", default = "default_angle")]
        angle_deg: u16,
    },
    CustomImage {
        path: String,
    },
}

fn default_angle() -> u16 {
    135
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SmartCanvasOptions {
    #[serde(default)]
    pub background: CanvasBackground,
    /// Automatically crop outer transparent margins around the subject.
    #[serde(default)]
    pub auto_trim: bool,
    /// Uniform padding in pixels around the subject.
    #[serde(default)]
    pub padding_px: u32,
    /// Anti-aliased rounded corner radius in pixels.
    #[serde(default)]
    pub corner_radius_px: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartCanvasRequest {
    /// Path to an already-cutout transparent RGBA PNG/WebP image.
    pub input_path: String,
    pub output_path: String,
    pub target_format: String,
    pub canvas: SmartCanvasOptions,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartCanvasResult {
    pub input_path: String,
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub output_bytes: u64,
}

/// Parses `#RRGGBB` or `RRGGBB` into `[r, g, b]`.
pub fn parse_hex_rgb(hex: &str) -> Result<[u8; 3], JobError> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(JobError::InvalidConfiguration {
            detail: format!("Kode warna hex tidak valid: '{hex}' (gunakan format #RRGGBB)"),
        });
    }
    let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(0);
    Ok([r, g, b])
}

/// Finds the tightest bounding box of non-transparent pixels (`alpha > threshold`).
pub fn find_alpha_bounds(img: &RgbaImage, alpha_threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for (x, y, px) in img.enumerate_pixels() {
        if px[3] > alpha_threshold {
            found = true;
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }

    if found {
        Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
    } else {
        None
    }
}

/// Applies auto-trim, uniform padding, background replacement, and corner radius to an RGBA cutout.
pub fn compose_smart_canvas(
    cutout: &RgbaImage,
    options: &SmartCanvasOptions,
) -> Result<RgbaImage, JobError> {
    // 1. Auto-trim transparent outer margins
    let trimmed = if options.auto_trim {
        if let Some((x, y, w, h)) = find_alpha_bounds(cutout, 8) {
            imageops::crop_imm(cutout, x, y, w, h).to_image()
        } else {
            cutout.clone()
        }
    } else {
        cutout.clone()
    };

    // 2. Apply uniform padding
    let pad = options.padding_px.min(1024);
    let out_w = trimmed.width().saturating_add(pad.saturating_mul(2)).max(1);
    let out_h = trimmed.height().saturating_add(pad.saturating_mul(2)).max(1);

    // 3. Render background layer
    let mut canvas = render_background_layer(out_w, out_h, &options.background)?;

    // 4. Alpha-blend subject over background
    imageops::overlay(&mut canvas, &trimmed, pad as i64, pad as i64);

    // 5. Apply anti-aliased rounded corner mask if requested
    if options.corner_radius_px > 0 {
        let max_r = (out_w.min(out_h) / 2).max(1);
        let radius = options.corner_radius_px.min(max_r) as f32;
        apply_corner_radius(&mut canvas, radius);
    }

    Ok(canvas)
}

fn render_background_layer(
    width: u32,
    height: u32,
    bg: &CanvasBackground,
) -> Result<RgbaImage, JobError> {
    match bg {
        CanvasBackground::Transparent => Ok(RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]))),
        CanvasBackground::PassportRed => {
            Ok(RgbaImage::from_pixel(width, height, Rgba([0xDB, 0x15, 0x14, 255])))
        }
        CanvasBackground::PassportBlue => {
            Ok(RgbaImage::from_pixel(width, height, Rgba([0x0B, 0x4E, 0xA2, 255])))
        }
        CanvasBackground::Solid { hex } => {
            let [r, g, b] = parse_hex_rgb(hex)?;
            Ok(RgbaImage::from_pixel(width, height, Rgba([r, g, b, 255])))
        }
        CanvasBackground::Gradient {
            start_hex,
            end_hex,
            angle_deg,
        } => {
            let c0 = parse_hex_rgb(start_hex)?;
            let c1 = parse_hex_rgb(end_hex)?;
            let rad = (*angle_deg as f32).to_radians();
            let dx = rad.cos();
            let dy = rad.sin();

            let mut img = RgbaImage::new(width, height);
            let wf = (width.saturating_sub(1)).max(1) as f32;
            let hf = (height.saturating_sub(1)).max(1) as f32;

            for (x, y, px) in img.enumerate_pixels_mut() {
                let nx = (x as f32 / wf) - 0.5;
                let ny = (y as f32 / hf) - 0.5;
                let t = (nx * dx + ny * dy + 0.5).clamp(0.0, 1.0);
                let r = (c0[0] as f32 + (c1[0] as f32 - c0[0] as f32) * t).round() as u8;
                let g = (c0[1] as f32 + (c1[1] as f32 - c0[1] as f32) * t).round() as u8;
                let b = (c0[2] as f32 + (c1[2] as f32 - c0[2] as f32) * t).round() as u8;
                *px = Rgba([r, g, b, 255]);
            }
            Ok(img)
        }
        CanvasBackground::CustomImage { path } => {
            let bg_path = Path::new(path);
            if !bg_path.is_file() {
                return Err(JobError::InputNotFound { path: path.clone() });
            }
            let opened = image::open(bg_path).map_err(|err| JobError::CorruptOrUnreadable {
                path: path.clone(),
                detail: format!("Gagal membaca gambar latar kustom: {err}"),
            })?;
            let resized = opened.resize_to_fill(width, height, imageops::FilterType::Lanczos3);
            Ok(resized.to_rgba8())
        }
    }
}

fn apply_corner_radius(img: &mut RgbaImage, radius: f32) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;

    for (x, y, px) in img.enumerate_pixels_mut() {
        let xf = x as f32 + 0.5;
        let yf = y as f32 + 0.5;

        let cx = if xf < radius {
            radius
        } else if xf > wf - radius {
            wf - radius
        } else {
            continue;
        };

        let cy = if yf < radius {
            radius
        } else if yf > hf - radius {
            hf - radius
        } else {
            continue;
        };

        let dist = ((xf - cx).powi(2) + (yf - cy).powi(2)).sqrt();
        if dist >= radius + 0.5 {
            px[3] = 0;
        } else if dist > radius - 0.5 {
            let coverage = (radius + 0.5 - dist).clamp(0.0, 1.0);
            px[3] = ((px[3] as f32) * coverage).round() as u8;
        }
    }
}

/// Saves a composited Smart Canvas RGBA image to `.png`, `.webp`, or `.jpg`.
pub fn save_canvas_output(
    canvas: &RgbaImage,
    output_path: &Path,
    target_format: &str,
) -> Result<u64, JobError> {
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| JobError::from_io(err, parent.to_string_lossy()))?;
        }
    }

    let fmt = target_format
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();

    match fmt.as_str() {
        "png" => {
            canvas
                .save_with_format(output_path, ImageFormat::Png)
                .map_err(|err| JobError::EngineFailure {
                    detail: format!("Gagal menyimpan PNG Smart Canvas: {err}"),
                })?;
        }
        "webp" => {
            canvas
                .save_with_format(output_path, ImageFormat::WebP)
                .map_err(|err| JobError::EngineFailure {
                    detail: format!("Gagal menyimpan WebP Smart Canvas: {err}"),
                })?;
        }
        "jpg" | "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(canvas.clone()).to_rgb8();
            rgb.save_with_format(output_path, ImageFormat::Jpeg)
                .map_err(|err| JobError::EngineFailure {
                    detail: format!("Gagal menyimpan JPEG Smart Canvas: {err}"),
                })?;
        }
        _ => {
            return Err(JobError::UnsupportedFormat {
                format: target_format.to_string(),
            });
        }
    }

    let meta = std::fs::metadata(output_path)
        .map_err(|err| JobError::from_io(err, output_path.to_string_lossy()))?;
    Ok(meta.len())
}

/// Applies Smart Canvas transformations directly to an existing cutout image on disk.
pub fn apply_smart_canvas_sync(req: &SmartCanvasRequest) -> Result<SmartCanvasResult, JobError> {
    let in_path = Path::new(&req.input_path);
    if !in_path.is_file() {
        return Err(JobError::InputNotFound {
            path: req.input_path.clone(),
        });
    }

    let opened = image::open(in_path).map_err(|err| JobError::CorruptOrUnreadable {
        path: req.input_path.clone(),
        detail: format!("Gagal membuka gambar cutout untuk Smart Canvas: {err}"),
    })?;
    let composed = compose_smart_canvas(&opened.to_rgba8(), &req.canvas)?;
    let out_path = Path::new(&req.output_path);
    let output_bytes = save_canvas_output(&composed, out_path, &req.target_format)?;

    Ok(SmartCanvasResult {
        input_path: req.input_path.clone(),
        output_path: req.output_path.clone(),
        width: composed.width(),
        height: composed.height(),
        output_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_trim_padding_and_passport_background_work() {
        // 20x20 transparent canvas with a 6x4 opaque subject in the center
        let mut src = RgbaImage::from_pixel(20, 20, Rgba([0, 0, 0, 0]));
        for y in 8..12 {
            for x in 7..13 {
                src.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }

        let opts = SmartCanvasOptions {
            background: CanvasBackground::PassportBlue,
            auto_trim: true,
            padding_px: 4,
            corner_radius_px: 2,
        };

        let out = compose_smart_canvas(&src, &opts).expect("compose smart canvas");
        // Subject 6x4 + 4px padding on each side -> 14x12
        assert_eq!(out.dimensions(), (14, 12));
        // Subject center pixel remains white
        assert_eq!(*out.get_pixel(7, 6), Rgba([255, 255, 255, 255]));
        // Non-corner border pixel is passport blue
        assert_eq!(*out.get_pixel(7, 0), Rgba([0x0B, 0x4E, 0xA2, 255]));
        // Outer corner pixel is masked transparent by corner_radius_px
        assert_eq!(out.get_pixel(0, 0)[3], 0);
    }
}
