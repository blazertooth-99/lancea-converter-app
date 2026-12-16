pub mod bg_remove;
pub mod canvas;
pub mod models;
pub mod runtime;
pub mod upscaler;

use crate::core::job::{
    ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult, WorkerPoolKind,
};
use crate::engines::ai::bg_remove::{run_background_removal, BgRemoveOptions};
use crate::engines::ai::runtime::{detect_ort_runtime_report, OrtRuntimeReport};
use crate::engines::ai::upscaler::{
    probe_upscaler_sidecar, run_upscaler, UpscaleOptions, UpscalerSidecarReport,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum AiTaskKind {
    #[default]
    BgRemove,
    Upscale,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiJobOptions {
    #[serde(default)]
    pub task: AiTaskKind,
    #[serde(default)]
    pub bg_remove: BgRemoveOptions,
    #[serde(default)]
    pub upscale: UpscaleOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRuntimeReport {
    pub ort: OrtRuntimeReport,
    pub upscaler: UpscalerSidecarReport,
    pub models_dir: String,
}

pub fn get_ai_runtime_report(custom_upscaler_path: Option<&str>) -> AiRuntimeReport {
    AiRuntimeReport {
        ort: detect_ort_runtime_report(),
        upscaler: probe_upscaler_sidecar(custom_upscaler_path),
        models_dir: models::resolve_models_dir().to_string_lossy().into_owned(),
    }
}

/// Offline AI Studio Engine (ONNX Background Removal + Real-ESRGAN Vulkan Upscaler).
/// Strictly serialized on `gpu_ai_pool` (concurrency = 1) to protect VRAM.
pub struct AiStudioEngine;

#[async_trait]
impl ConverterEngine for AiStudioEngine {
    fn name(&self) -> &'static str {
        "AiStudioEngine(ORT+RealESRGAN)"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        let fmt = target_format
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        category == "ai" && matches!(fmt.as_str(), "png" | "webp" | "jpg" | "jpeg")
    }

    fn preferred_pool(&self) -> WorkerPoolKind {
        WorkerPoolKind::GpuAi
    }

    async fn convert(
        &self,
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: CancellationToken,
    ) -> Result<JobResult, JobError> {
        let started = Instant::now();
        let input_meta = tokio::fs::metadata(&request.input_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?;
        let input_bytes = input_meta.len();

        let ai_opts: AiJobOptions = request
            .options
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let output_bytes = match ai_opts.task {
            AiTaskKind::BgRemove => {
                run_background_removal(
                    &request.job_id,
                    &request.input_path,
                    &request.output_path,
                    &request.target_format,
                    &ai_opts.bg_remove,
                    on_progress,
                    cancel,
                )
                .await?
            }
            AiTaskKind::Upscale => {
                run_upscaler(
                    &request.job_id,
                    &request.input_path,
                    &request.output_path,
                    &request.target_format,
                    &ai_opts.upscale,
                    on_progress,
                    cancel,
                )
                .await?
            }
        };

        Ok(JobResult::from_metrics(
            request.job_id.clone(),
            request.input_path.clone(),
            request.output_path.clone(),
            input_bytes,
            output_bytes,
            started.elapsed().as_millis() as u64,
        ))
    }
}
