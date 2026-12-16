use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use tauri::ipc::Channel;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

/// Compression strategy shared across all converter engines.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum CompressionMode {
    Lossless,
    VisuallyLossless {
        /// Quality factor in range 1..=100 (recommended 78..=90).
        quality: u8,
    },
    TargetSize {
        /// Target maximum output file size in bytes.
        target_bytes: u64,
    },
}

/// Execution pool routing so CPU-bound batch work and GPU/AI inference never starve each other.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WorkerPoolKind {
    Cpu,
    GpuAi,
}

/// Path-only conversion request sent over Tauri IPC.
/// Raw file bytes must NEVER cross the IPC boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRequest {
    pub job_id: String,
    pub input_path: String,
    pub output_path: String,
    pub category: String,
    pub target_format: String,
    pub compression_mode: CompressionMode,
    pub pool: WorkerPoolKind,
    #[serde(default)]
    pub options: Option<serde_json::Value>,
}

/// Final telemetry for a completed conversion job.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobResult {
    pub job_id: String,
    pub input_path: String,
    pub output_path: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub saved_bytes: i64,
    pub saved_percent: f64,
    pub duration_ms: u64,
    #[serde(default)]
    pub already_optimal: bool,
}

impl JobResult {
    pub fn from_metrics(
        job_id: String,
        input_path: String,
        output_path: String,
        input_bytes: u64,
        output_bytes: u64,
        duration_ms: u64,
    ) -> Self {
        let saved_bytes = input_bytes as i64 - output_bytes as i64;
        let saved_percent = if input_bytes > 0 {
            (saved_bytes as f64 / input_bytes as f64) * 100.0
        } else {
            0.0
        };
        Self {
            job_id,
            input_path,
            output_path,
            input_bytes,
            output_bytes,
            saved_bytes,
            saved_percent,
            duration_ms,
            already_optimal: false,
        }
    }

    pub fn already_optimal(
        job_id: String,
        input_path: String,
        output_path: String,
        input_bytes: u64,
        duration_ms: u64,
    ) -> Self {
        Self {
            job_id,
            input_path,
            output_path,
            input_bytes,
            output_bytes: input_bytes,
            saved_bytes: 0,
            saved_percent: 0.0,
            duration_ms,
            already_optimal: true,
        }
    }
}

/// Structured, real-world failure modes surfaced to the UI.
#[derive(Debug, Clone, Error, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum JobError {
    #[error("Input file not found: {path}")]
    InputNotFound { path: String },

    #[error("Permission denied accessing '{path}': {detail}")]
    PermissionDenied { path: String, detail: String },

    #[error("File is corrupt or unreadable '{path}': {detail}")]
    CorruptOrUnreadable { path: String, detail: String },

    #[error("Insufficient disk space writing '{path}': {detail}")]
    DiskFull { path: String, detail: String },

    #[error("Unsupported target format: {format}")]
    UnsupportedFormat { format: String },

    #[error("Invalid job configuration: {detail}")]
    InvalidConfiguration { detail: String },

    #[error("Job was cancelled by user")]
    Cancelled,

    #[error("Engine failure: {detail}")]
    EngineFailure { detail: String },

    #[error("I/O error on '{path}': {detail}")]
    Io { path: String, detail: String },
}

impl JobError {
    /// Maps a standard OS I/O error into a structured `JobError`.
    pub fn from_io(err: std::io::Error, path: impl Into<String>) -> Self {
        let path = path.into();
        let raw_code = err.raw_os_error();
        let detail = err.to_string();

        // Windows ERROR_DISK_FULL (112) / ERROR_HANDLE_DISK_FULL (39) or Unix ENOSPC (28)
        if matches!(raw_code, Some(112) | Some(39) | Some(28)) {
            return Self::DiskFull { path, detail };
        }

        match err.kind() {
            ErrorKind::NotFound => Self::InputNotFound { path },
            ErrorKind::PermissionDenied => Self::PermissionDenied { path, detail },
            ErrorKind::InvalidData | ErrorKind::UnexpectedEof => {
                Self::CorruptOrUnreadable { path, detail }
            }
            _ => Self::Io { path, detail },
        }
    }
}

/// Real-time lifecycle and progress events streamed via `tauri::ipc::Channel`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum JobProgressEvent {
    Queued {
        #[serde(rename = "jobId")]
        job_id: String,
        #[serde(rename = "inputBytes")]
        input_bytes: u64,
    },
    Started {
        #[serde(rename = "jobId")]
        job_id: String,
        pool: WorkerPoolKind,
        #[serde(rename = "inputBytes")]
        input_bytes: u64,
    },
    Progress {
        #[serde(rename = "jobId")]
        job_id: String,
        /// 0.0..=100.0
        percent: f32,
        stage: String,
    },
    VideoProgress {
        #[serde(rename = "jobId")]
        job_id: String,
        /// 0.0..=100.0
        percent: f32,
        stage: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fps: Option<f32>,
        #[serde(rename = "etaSecs", default, skip_serializing_if = "Option::is_none")]
        eta_secs: Option<u64>,
    },
    Completed(JobResult),
    Cancelled {
        #[serde(rename = "jobId")]
        job_id: String,
    },
    Failed {
        #[serde(rename = "jobId")]
        job_id: String,
        error: JobError,
    },
}

/// Uniform contract implemented by every conversion engine (photo, web, video, doc, AI).
#[async_trait]
pub trait ConverterEngine: Send + Sync {
    fn name(&self) -> &'static str;

    fn supports(&self, category: &str, target_format: &str) -> bool;

    fn supports_request(&self, request: &JobRequest) -> bool {
        self.supports(&request.category, &request.target_format)
    }

    fn preferred_pool(&self) -> WorkerPoolKind;

    async fn convert(
        &self,
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: CancellationToken,
    ) -> Result<JobResult, JobError>;
}
