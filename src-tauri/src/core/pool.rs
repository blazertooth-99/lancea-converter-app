use crate::core::job::{
    ConverterEngine, JobError, JobProgressEvent, JobRequest, WorkerPoolKind,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tauri::ipc::Channel;
use tokio::sync::{Mutex, Semaphore};
use tokio_util::sync::CancellationToken;

/// Live snapshot of the dual worker pools exposed to the desktop UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolStats {
    pub total_logical_cores: usize,
    pub cpu_concurrency: usize,
    pub cpu_active: usize,
    pub gpu_ai_concurrency: usize,
    pub gpu_ai_active: usize,
    pub active_jobs: usize,
}

/// Computes an adaptive CPU worker concurrency that leaves headroom for the OS & UI thread.
pub fn adaptive_cpu_concurrency(logical_cores: usize) -> usize {
    match logical_cores {
        0..=2 => 1,
        3..=4 => 2,
        5..=8 => logical_cores - 2,
        _ => (logical_cores * 3 / 4).min(12),
    }
}

/// Manages two isolated asynchronous worker pools (`cpu_pool` and `gpu_ai_pool`)
/// plus per-job `CancellationToken` lifecycle.
pub struct JobManager {
    total_logical_cores: usize,
    cpu_concurrency: usize,
    gpu_ai_concurrency: usize,
    cpu_pool: Arc<Semaphore>,
    gpu_ai_pool: Arc<Semaphore>,
    active_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
    engines: Arc<Vec<Arc<dyn ConverterEngine>>>,
}

impl JobManager {
    pub fn new(engines: Vec<Arc<dyn ConverterEngine>>) -> Self {
        let total_logical_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2);
        let cpu_concurrency = adaptive_cpu_concurrency(total_logical_cores);
        let gpu_ai_concurrency = 1;

        Self {
            total_logical_cores,
            cpu_concurrency,
            gpu_ai_concurrency,
            cpu_pool: Arc::new(Semaphore::new(cpu_concurrency)),
            gpu_ai_pool: Arc::new(Semaphore::new(gpu_ai_concurrency)),
            active_tokens: Arc::new(Mutex::new(HashMap::new())),
            engines: Arc::new(engines),
        }
    }

    pub async fn stats(&self) -> PoolStats {
        let cpu_active = self
            .cpu_concurrency
            .saturating_sub(self.cpu_pool.available_permits());
        let gpu_ai_active = self
            .gpu_ai_concurrency
            .saturating_sub(self.gpu_ai_pool.available_permits());
        let active_jobs = self.active_tokens.lock().await.len();

        PoolStats {
            total_logical_cores: self.total_logical_cores,
            cpu_concurrency: self.cpu_concurrency,
            cpu_active,
            gpu_ai_concurrency: self.gpu_ai_concurrency,
            gpu_ai_active,
            active_jobs,
        }
    }

    fn resolve_engine(&self, request: &JobRequest) -> Option<Arc<dyn ConverterEngine>> {
        self.engines
            .iter()
            .find(|engine| engine.supports_request(request))
            .cloned()
    }

    /// Validates input path on disk, registers a cancellation token, and dispatches
    /// the job to either `cpu_pool` or `gpu_ai_pool` without blocking the IPC thread.
    pub async fn submit(
        &self,
        request: JobRequest,
        channel: Channel<JobProgressEvent>,
    ) -> Result<String, JobError> {
        if request.job_id.trim().is_empty() {
            return Err(JobError::InvalidConfiguration {
                detail: "jobId cannot be empty".into(),
            });
        }
        if request.input_path.trim().is_empty() || request.output_path.trim().is_empty() {
            return Err(JobError::InvalidConfiguration {
                detail: "inputPath and outputPath must be non-empty paths".into(),
            });
        }
        if request.input_path == request.output_path {
            return Err(JobError::InvalidConfiguration {
                detail: "outputPath cannot overwrite inputPath in-place".into(),
            });
        }

        let input_meta = tokio::fs::metadata(Path::new(&request.input_path))
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?;

        if !input_meta.is_file() {
            return Err(JobError::CorruptOrUnreadable {
                path: request.input_path.clone(),
                detail: "Target path is not a regular file".into(),
            });
        }

        let input_bytes = input_meta.len();
        if input_bytes == 0 {
            return Err(JobError::CorruptOrUnreadable {
                path: request.input_path.clone(),
                detail: "Input file is 0 bytes (empty or truncated)".into(),
            });
        }

        let engine = self.resolve_engine(&request).ok_or_else(|| {
            JobError::UnsupportedFormat {
                format: format!("{}:{}", request.category, request.target_format),
            }
        })?;

        let pool_kind = match request.pool {
            WorkerPoolKind::GpuAi => WorkerPoolKind::GpuAi,
            WorkerPoolKind::Cpu => engine.preferred_pool(),
        };

        let semaphore = match pool_kind {
            WorkerPoolKind::Cpu => Arc::clone(&self.cpu_pool),
            WorkerPoolKind::GpuAi => Arc::clone(&self.gpu_ai_pool),
        };

        let cancel_token = CancellationToken::new();
        {
            let mut tokens = self.active_tokens.lock().await;
            tokens.insert(request.job_id.clone(), cancel_token.clone());
        }

        let _ = channel.send(JobProgressEvent::Queued {
            job_id: request.job_id.clone(),
            input_bytes,
        });

        let job_id = request.job_id.clone();
        let tokens_ref = Arc::clone(&self.active_tokens);

        tokio::spawn(async move {
            // Wait for a slot in the assigned worker pool, respecting cancellation while queued.
            let permit = tokio::select! {
                _ = cancel_token.cancelled() => {
                    let _ = channel.send(JobProgressEvent::Cancelled { job_id: request.job_id.clone() });
                    tokens_ref.lock().await.remove(&request.job_id);
                    return;
                }
                acquired = semaphore.acquire_owned() => {
                    match acquired {
                        Ok(permit) => permit,
                        Err(_) => {
                            let _ = channel.send(JobProgressEvent::Failed {
                                job_id: request.job_id.clone(),
                                error: JobError::EngineFailure {
                                    detail: "Worker pool closed unexpectedly".into(),
                                },
                            });
                            tokens_ref.lock().await.remove(&request.job_id);
                            return;
                        }
                    }
                }
            };

            let _ = channel.send(JobProgressEvent::Started {
                job_id: request.job_id.clone(),
                pool: pool_kind,
                input_bytes,
            });

            let outcome = engine
                .convert(&request, &channel, cancel_token.clone())
                .await;

            match outcome {
                Ok(result) => {
                    let _ = channel.send(JobProgressEvent::Completed(result));
                }
                Err(JobError::Cancelled) => {
                    let _ = channel.send(JobProgressEvent::Cancelled {
                        job_id: request.job_id.clone(),
                    });
                }
                Err(error) => {
                    let _ = channel.send(JobProgressEvent::Failed {
                        job_id: request.job_id.clone(),
                        error,
                    });
                }
            }

            drop(permit);
            tokens_ref.lock().await.remove(&request.job_id);
        });

        Ok(job_id)
    }

    pub async fn cancel(&self, job_id: &str) -> bool {
        let tokens = self.active_tokens.lock().await;
        if let Some(token) = tokens.get(job_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn cancel_all(&self) -> usize {
        let tokens = self.active_tokens.lock().await;
        let count = tokens.len();
        for token in tokens.values() {
            token.cancel();
        }
        count
    }
}
