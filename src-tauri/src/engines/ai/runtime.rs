use crate::core::job::JobError;
use ort::execution_providers::CPUExecutionProvider;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Execution Provider priority order for `ort` running on `gpu_ai_pool` (concurrency = 1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OrtExecutionProviderKind {
    DirectMl,
    Cuda,
    CoreMlMlProgram,
    OpenVino,
    MiGraphX,
    Cpu,
}

impl OrtExecutionProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            OrtExecutionProviderKind::DirectMl => "DirectML",
            OrtExecutionProviderKind::Cuda => "CUDA",
            OrtExecutionProviderKind::CoreMlMlProgram => "CoreML (MLProgram)",
            OrtExecutionProviderKind::OpenVino => "OpenVINO",
            OrtExecutionProviderKind::MiGraphX => "MIGraphX",
            OrtExecutionProviderKind::Cpu => "CPU",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrtEpStatus {
    pub provider: OrtExecutionProviderKind,
    pub label: String,
    pub priority: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrtRuntimeReport {
    pub ort_strategy: String,
    pub target_os: String,
    pub gpu_pool_concurrency: usize,
    pub ep_priority_chain: Vec<OrtEpStatus>,
}

/// Returns the OS-native `ort` Execution Provider priority chain:
/// - Windows: DirectML -> CUDA -> CPU
/// - macOS: CoreML (MLProgram) -> CPU
/// - Linux: CUDA -> OpenVINO -> MIGraphX -> CPU
pub fn os_ep_priority_chain(target_os: &str) -> Vec<OrtExecutionProviderKind> {
    match target_os {
        "windows" => vec![
            OrtExecutionProviderKind::DirectMl,
            OrtExecutionProviderKind::Cuda,
            OrtExecutionProviderKind::Cpu,
        ],
        "macos" => vec![
            OrtExecutionProviderKind::CoreMlMlProgram,
            OrtExecutionProviderKind::Cpu,
        ],
        "linux" => vec![
            OrtExecutionProviderKind::Cuda,
            OrtExecutionProviderKind::OpenVino,
            OrtExecutionProviderKind::MiGraphX,
            OrtExecutionProviderKind::Cpu,
        ],
        _ => vec![OrtExecutionProviderKind::Cpu],
    }
}

/// Returns the live `ort` runtime configuration report for the current platform.
pub fn detect_ort_runtime_report() -> OrtRuntimeReport {
    let os = std::env::consts::OS;
    let chain = os_ep_priority_chain(os)
        .into_iter()
        .enumerate()
        .map(|(idx, provider)| OrtEpStatus {
            provider,
            label: provider.display_name().to_string(),
            priority: idx + 1,
        })
        .collect();

    OrtRuntimeReport {
        ort_strategy: std::env::var("ORT_STRATEGY").unwrap_or_else(|_| "system".into()),
        target_os: os.to_string(),
        gpu_pool_concurrency: 1,
        ep_priority_chain: chain,
    }
}

/// Builds an offline `ort::session::Session` from a local verified `.onnx` file,
/// registering OS-native Execution Providers in priority order with guaranteed CPU fallback.
pub fn create_offline_ort_session(model_path: &Path) -> Result<Session, JobError> {
    if !model_path.is_file() {
        return Err(JobError::InputNotFound {
            path: model_path.display().to_string(),
        });
    }

    let mut providers = Vec::new();

    #[cfg(target_os = "windows")]
    {
        providers.push(ort::execution_providers::DirectMLExecutionProvider::default().build());
        providers.push(ort::execution_providers::CUDAExecutionProvider::default().build());
    }

    #[cfg(target_os = "macos")]
    {
        providers.push(
            ort::execution_providers::CoreMLExecutionProvider::default()
                .with_model_format(ort::execution_providers::CoreMLModelFormat::MLProgram)
                .build(),
        );
    }

    #[cfg(target_os = "linux")]
    {
        providers.push(ort::execution_providers::CUDAExecutionProvider::default().build());
        providers.push(ort::execution_providers::OpenVINOExecutionProvider::default().build());
        providers.push(ort::execution_providers::MIGraphXExecutionProvider::default().build());
    }

    providers.push(CPUExecutionProvider::default().build());

    let builder = Session::builder()
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal membuat ORT SessionBuilder: {err}"),
        })?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal mengatur level optimasi ORT: {err}"),
        })?
        .with_intra_threads(4)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal mengatur intra-threads ORT: {err}"),
        })?
        .with_execution_providers(providers)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal mendaftarkan Execution Provider ORT: {err}"),
        })?;

    builder
        .commit_from_file(model_path)
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal memuat model ONNX '{}': {err}", model_path.display()),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_ep_priority_matches_spec() {
        assert_eq!(
            os_ep_priority_chain("windows"),
            vec![
                OrtExecutionProviderKind::DirectMl,
                OrtExecutionProviderKind::Cuda,
                OrtExecutionProviderKind::Cpu
            ]
        );
        assert_eq!(
            os_ep_priority_chain("macos"),
            vec![
                OrtExecutionProviderKind::CoreMlMlProgram,
                OrtExecutionProviderKind::Cpu
            ]
        );
        assert_eq!(
            os_ep_priority_chain("linux"),
            vec![
                OrtExecutionProviderKind::Cuda,
                OrtExecutionProviderKind::OpenVino,
                OrtExecutionProviderKind::MiGraphX,
                OrtExecutionProviderKind::Cpu
            ]
        );
    }
}
