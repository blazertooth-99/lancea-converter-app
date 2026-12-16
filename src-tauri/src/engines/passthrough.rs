use crate::core::job::{
    ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult, WorkerPoolKind,
};
use async_trait::async_trait;
use std::path::Path;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

const CHUNK_SIZE: usize = 256 * 1024; // 256 KiB streaming buffer

/// Baseline disk-streaming engine used before domain-specific codecs (Tasks 2-8)
/// are registered. Performs real chunked I/O, atomic `.part` rename, cancellation
/// cleanup, and live progress streaming over `tauri::ipc::Channel`.
pub struct StreamingBaselineEngine;

#[async_trait]
impl ConverterEngine for StreamingBaselineEngine {
    fn name(&self) -> &'static str {
        "streaming-baseline"
    }

    fn supports(&self, _category: &str, _target_format: &str) -> bool {
        true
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
        let started_at = Instant::now();
        let input_path = Path::new(&request.input_path);
        let output_path = Path::new(&request.output_path);

        if let Some(parent) = output_path.parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
            }
        }

        let input_meta = tokio::fs::metadata(input_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?;
        let input_bytes = input_meta.len();

        let mut reader = tokio::fs::File::open(input_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?;

        let temp_output = format!("{}.lancea.part", request.output_path);
        let mut writer = tokio::fs::File::create(&temp_output)
            .await
            .map_err(|err| JobError::from_io(err, &temp_output))?;

        let mut buffer = vec![0u8; CHUNK_SIZE];
        let mut processed_bytes: u64 = 0;
        let mut last_reported_pct: f32 = -1.0;

        loop {
            if cancel.is_cancelled() {
                drop(writer);
                let _ = tokio::fs::remove_file(&temp_output).await;
                return Err(JobError::Cancelled);
            }

            let read_n = reader
                .read(&mut buffer)
                .await
                .map_err(|err| JobError::from_io(err, &request.input_path))?;

            if read_n == 0 {
                break;
            }

            if let Err(err) = writer.write_all(&buffer[..read_n]).await {
                drop(writer);
                let _ = tokio::fs::remove_file(&temp_output).await;
                return Err(JobError::from_io(err, &temp_output));
            }

            processed_bytes += read_n as u64;
            let percent = if input_bytes > 0 {
                ((processed_bytes as f64 / input_bytes as f64) * 100.0).min(99.0) as f32
            } else {
                99.0
            };

            if percent - last_reported_pct >= 2.0 || processed_bytes == input_bytes {
                last_reported_pct = percent;
                let _ = on_progress.send(JobProgressEvent::Progress {
                    job_id: request.job_id.clone(),
                    percent,
                    stage: format!("Writing {}", request.target_format.to_uppercase()),
                });
            }
        }

        if let Err(err) = writer.flush().await {
            drop(writer);
            let _ = tokio::fs::remove_file(&temp_output).await;
            return Err(JobError::from_io(err, &temp_output));
        }
        drop(writer);

        if cancel.is_cancelled() {
            let _ = tokio::fs::remove_file(&temp_output).await;
            return Err(JobError::Cancelled);
        }

        if let Err(err) = tokio::fs::rename(&temp_output, output_path).await {
            let _ = tokio::fs::remove_file(&temp_output).await;
            return Err(JobError::from_io(err, &request.output_path));
        }

        let output_bytes = tokio::fs::metadata(output_path)
            .await
            .map(|m| m.len())
            .unwrap_or(processed_bytes);

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 100.0,
            stage: "Completed".into(),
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
