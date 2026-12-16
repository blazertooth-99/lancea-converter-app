use crate::core::job::{JobError, JobProgressEvent};
use crate::engines::ai::canvas::{compose_smart_canvas, save_canvas_output, SmartCanvasOptions};
use crate::engines::ai::models::{
    find_manifest_entry, model_file_path, verify_file_sha256, AiModelTier,
};
use crate::engines::ai::runtime::create_offline_ort_session;
use crate::engines::image::ensure_vips_initialized;
use crate::engines::raw::is_raw_extension;
use image::{imageops, RgbaImage};
use ndarray::Array4;
use ort::value::Tensor;
use rawler::decoders::RawDecodeParams;
use rawler::imgop::develop::RawDevelop;
use rawler::rawsource::RawSource;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

/// Supported input formats for Background Removal (standard raster + camera RAW via Task 3).
pub const BG_REMOVE_RASTER_INPUTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "heic", "heif", "tiff", "tif",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum BgRemovePreset {
    /// Fast CPU-friendly (`IS-Net` Apache-2.0 / `BiRefNet-general-lite` MIT).
    #[default]
    FastCpu,
    /// Studio high-accuracy GPU (`BiRefNet v1` MIT / `BEN2_Base` MIT).
    StudioGpu,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BgRemoveOptions {
    #[serde(default)]
    pub preset: BgRemovePreset,
    /// Optional explicit model ID override (`isnet-general`, `birefnet-general-lite`, `birefnet-v1`, `ben2-base`).
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub canvas: SmartCanvasOptions,
}

pub fn resolve_bg_model_id(options: &BgRemoveOptions) -> String {
    if let Some(id) = options.model_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return id.to_string();
    }
    match options.preset {
        BgRemovePreset::FastCpu => "isnet-general".to_string(),
        BgRemovePreset::StudioGpu => "birefnet-v1".to_string(),
    }
}

/// Decodes raster or camera RAW (via Task 3 `rawler` / `libvips`) into an `RgbaImage`.
pub fn load_input_rgba(input_path: &Path) -> Result<RgbaImage, JobError> {
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: input_path.display().to_string(),
        });
    }

    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Pre-decode camera RAW inputs using Task 3 `rawler` pipeline.
    if is_raw_extension(&ext) {
        let raw_source = RawSource::new(input_path)
            .map_err(|err| JobError::from_io(err, input_path.display().to_string()))?;
        let decoder =
            rawler::get_decoder(&raw_source).map_err(|err| JobError::CorruptOrUnreadable {
                path: input_path.display().to_string(),
                detail: format!("Gagal inisialisasi decoder RAW untuk AI: {err}"),
            })?;
        let raw_image = decoder
            .raw_image(&raw_source, &RawDecodeParams::default(), false)
            .map_err(|err| JobError::CorruptOrUnreadable {
                path: input_path.display().to_string(),
                detail: format!("Gagal decode RAW untuk AI: {err}"),
            })?;
        let developed = RawDevelop::default()
            .develop_intermediate(&raw_image)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Gagal develop RAW untuk AI: {err}"),
            })?;
        let dyn_img = developed
            .to_dynamic_image()
            .ok_or_else(|| JobError::EngineFailure {
                detail: "RAW develop tidak menghasilkan citra RGB yang valid".into(),
            })?;
        return Ok(dyn_img.to_rgba8());
    }

    // HEIC/HEIF decoded via persistent libvips (Task 2), then loaded as PNG bytes.
    if ext == "heic" || ext == "heif" {
        ensure_vips_initialized()?;
        let vips_img = libvips::VipsImage::new_from_file(&input_path.to_string_lossy()).map_err(
            |err| JobError::CorruptOrUnreadable {
                path: input_path.display().to_string(),
                detail: format!("Gagal memuat HEIC melalui libvips: {err}"),
            },
        )?;
        let png_bytes = vips_img
            .image_write_to_buffer(".png")
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Gagal konversi HEIC ke buffer PNG: {err}"),
            })?;
        let decoded = image::load_from_memory(&png_bytes).map_err(|err| {
            JobError::CorruptOrUnreadable {
                path: input_path.display().to_string(),
                detail: format!("Gagal decode buffer PNG dari HEIC: {err}"),
            }
        })?;
        return Ok(decoded.to_rgba8());
    }

    let decoded = image::open(input_path).map_err(|err| JobError::CorruptOrUnreadable {
        path: input_path.display().to_string(),
        detail: format!("Gagal membuka gambar input untuk AI: {err}"),
    })?;
    Ok(decoded.to_rgba8())
}

/// Runs 100% offline ONNX background removal + Smart Canvas export.
pub async fn run_background_removal(
    job_id: &str,
    input_path: &str,
    output_path: &str,
    target_format: &str,
    options: &BgRemoveOptions,
    on_progress: &Channel<JobProgressEvent>,
    cancel: CancellationToken,
) -> Result<u64, JobError> {
    let model_id = resolve_bg_model_id(options);
    let entry = find_manifest_entry(&model_id).ok_or_else(|| JobError::InvalidConfiguration {
        detail: format!("Model AI tidak dikenal: {model_id}"),
    })?;
    let model_path = model_file_path(&entry.id);

    if !model_path.is_file() {
        return Err(JobError::InvalidConfiguration {
            detail: format!(
                "Model '{}' ({}) belum diunduh. Unduh sekali di Offline Model Manager agar bisa berjalan 100% offline.",
                entry.name, entry.license
            ),
        });
    }

    let _ = on_progress.send(JobProgressEvent::Progress {
        job_id: job_id.to_string(),
        percent: 8.0,
        stage: format!("Verifikasi SHA-256 {}...", entry.name),
    });

    if !verify_file_sha256(&model_path, &entry.sha256).await? {
        return Err(JobError::CorruptOrUnreadable {
            path: model_path.to_string_lossy().into_owned(),
            detail: format!(
                "Checksum SHA-256 model '{}' tidak cocok. Hapus dan unduh ulang di Model Manager.",
                entry.name
            ),
        });
    }

    if cancel.is_cancelled() {
        return Err(JobError::Cancelled);
    }

    let job_id_owned = job_id.to_string();
    let in_owned = input_path.to_string();
    let out_owned = output_path.to_string();
    let fmt_owned = target_format.to_string();
    let canvas_opts = options.canvas.clone();
    let model_name = entry.name.clone();
    let input_size = entry.input_size;
    let tier_label = match entry.tier {
        AiModelTier::FastCpu => "Mode Cepat",
        AiModelTier::StudioGpu => "Mode Studio",
    };
    let progress_chan = on_progress.clone();
    let cancel_clone = cancel.clone();

    tokio::task::spawn_blocking(move || {
        let _ = progress_chan.send(JobProgressEvent::Progress {
            job_id: job_id_owned.clone(),
            percent: 20.0,
            stage: "Memuat & pre-decode gambar input...".into(),
        });

        let src_rgba = load_input_rgba(Path::new(&in_owned))?;
        if cancel_clone.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = progress_chan.send(JobProgressEvent::Progress {
            job_id: job_id_owned.clone(),
            percent: 42.0,
            stage: format!("Inferensi ONNX offline ({tier_label}: {model_name})..."),
        });

        let alpha_mask = run_onnx_matte_inference(&model_path, &src_rgba, input_size)?;
        if cancel_clone.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        let _ = progress_chan.send(JobProgressEvent::Progress {
            job_id: job_id_owned.clone(),
            percent: 78.0,
            stage: "Menerapkan matte & Smart Canvas...".into(),
        });

        let mut cutout = src_rgba;
        for (x, y, px) in cutout.enumerate_pixels_mut() {
            let mask_val = alpha_mask.get_pixel(x, y)[0];
            px[3] = ((px[3] as u16 * mask_val as u16) / 255) as u8;
        }

        let composed = compose_smart_canvas(&cutout, &canvas_opts)?;
        let out_bytes = save_canvas_output(&composed, Path::new(&out_owned), &fmt_owned)?;

        let _ = progress_chan.send(JobProgressEvent::Progress {
            job_id: job_id_owned,
            percent: 98.0,
            stage: "Menulis hasil AI...".into(),
        });

        Ok(out_bytes)
    })
    .await
    .map_err(|err| JobError::EngineFailure {
        detail: format!("Worker inferensi ONNX berhenti tak terduga: {err}"),
    })?
}

/// Prepares an NCHW normalized RGB tensor, executes the offline `ort` session,
/// and resizes the predicted alpha matte back to the original image dimensions.
fn run_onnx_matte_inference(
    model_path: &Path,
    src_rgba: &RgbaImage,
    input_size: u32,
) -> Result<image::GrayImage, JobError> {
    let (orig_w, orig_h) = src_rgba.dimensions();
    let resized = imageops::resize(
        src_rgba,
        input_size,
        input_size,
        imageops::FilterType::Triangle,
    );

    let size = input_size as usize;
    let mut tensor_data = Array4::<f32>::zeros((1, 3, size, size));
    const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
    const STD: [f32; 3] = [0.229, 0.224, 0.225];

    for y in 0..size {
        for x in 0..size {
            let px = resized.get_pixel(x as u32, y as u32);
            tensor_data[[0, 0, y, x]] = (px[0] as f32 / 255.0 - MEAN[0]) / STD[0];
            tensor_data[[0, 1, y, x]] = (px[1] as f32 / 255.0 - MEAN[1]) / STD[1];
            tensor_data[[0, 2, y, x]] = (px[2] as f32 / 255.0 - MEAN[2]) / STD[2];
        }
    }

    let mut session = create_offline_ort_session(model_path)?;
    let input_tensor = Tensor::from_array(tensor_data).map_err(|err| JobError::EngineFailure {
        detail: format!("Gagal membuat tensor input ORT: {err}"),
    })?;

    let outputs = session
        .run(ort::inputs![input_tensor])
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Eksekusi inferensi ONNX gagal: {err}"),
        })?;

    let (_name, first_out) = outputs.iter().next().ok_or_else(|| JobError::EngineFailure {
        detail: "Model ONNX tidak mengembalikan tensor output".into(),
    })?;

    let (shape, raw_slice) = first_out
        .try_extract_tensor::<f32>()
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal membaca tensor output mask: {err}"),
        })?;

    let out_h = shape.iter().rev().nth(1).copied().unwrap_or(size as i64) as u32;
    let out_w = shape.iter().rev().next().copied().unwrap_or(size as i64) as u32;
    let pixel_count = (out_w as usize).saturating_mul(out_h as usize);

    if raw_slice.len() < pixel_count || pixel_count == 0 {
        return Err(JobError::EngineFailure {
            detail: "Dimensi tensor output mask ONNX tidak valid".into(),
        });
    }

    let plane = &raw_slice[..pixel_count];
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in plane {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }

    // Apply sigmoid when logits exceed [0, 1], then min-max normalize to 0..=255.
    let needs_sigmoid = min_v < -0.05 || max_v > 1.05;
    let mut mask_small = image::GrayImage::new(out_w, out_h);
    let denom = (max_v - min_v).max(1e-6);

    for (idx, &raw) in plane.iter().enumerate() {
        let prob = if needs_sigmoid {
            1.0 / (1.0 + (-raw).exp())
        } else {
            ((raw - min_v) / denom).clamp(0.0, 1.0)
        };
        let x = (idx as u32) % out_w;
        let y = (idx as u32) / out_w;
        mask_small.put_pixel(x, y, image::Luma([(prob * 255.0).round() as u8]));
    }

    Ok(imageops::resize(
        &mask_small,
        orig_w,
        orig_h,
        imageops::FilterType::CatmullRom,
    ))
}
