use crate::core::job::{JobError, JobProgressEvent, JobRequest};
use crate::core::pool::{JobManager, PoolStats};
use crate::core::watcher::{WatchFolderManager, WatchRule, WatchRuleStatus};
use crate::engines::ai::canvas::{apply_smart_canvas_sync, SmartCanvasRequest, SmartCanvasResult};
use crate::engines::ai::models::{
    delete_model, download_model, list_models_status, AiModelStatus, ModelDownloadEvent,
};
use crate::engines::ai::{get_ai_runtime_report, AiRuntimeReport};
use crate::engines::doc::{
    extract_pdf_tables, inspect_doc_environment, DocEnvironmentStatus, TableExtractRequest,
    TableExtractResult,
};
use crate::engines::image::{
    generate_icon_pack_sync, generate_srcset_pack_sync, generate_thumbnail_sync, IconPackRequest,
    IconPackResult, SrcsetPackRequest, SrcsetPackResult, ThumbnailResult,
};
use crate::engines::metadata::{
    inspect_metadata_sync, strip_metadata_sync, MetadataSummary, PrivacyStripRequest,
    PrivacyStripResult,
};
use crate::engines::ocr::{
    inspect_ocr_environment, run_offline_ocr, OcrEnvironmentStatus, OcrRequest, OcrResult,
};
use crate::engines::pdf::{
    pdf_decrypt, pdf_encrypt, pdf_linearize, pdf_merge, pdf_rotate, pdf_split, probe_pdf_tools,
    PdfDecryptRequest, PdfEncryptRequest, PdfLinearizeRequest, PdfMergeRequest, PdfRotateRequest,
    PdfSplitRequest, PdfToolkitOpResult, PdfToolkitReport,
};
use crate::engines::video::{probe_hardware_acceleration, VideoHardwareReport};
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

/// Metadata returned for each file dropped or picked by the user (path-only IPC).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileProbe {
    pub path: String,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
    pub readable: bool,
    pub error: Option<JobError>,
}

#[tauri::command]
pub async fn inspect_files(paths: Vec<String>) -> Result<Vec<FileProbe>, JobError> {
    let mut results = Vec::with_capacity(paths.len());

    for path_str in paths {
        let path = Path::new(&path_str);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&path_str)
            .to_string();
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match tokio::fs::metadata(path).await {
            Ok(meta) if meta.is_file() => {
                let size_bytes = meta.len();
                if size_bytes == 0 {
                    results.push(FileProbe {
                        path: path_str.clone(),
                        file_name,
                        extension,
                        size_bytes: 0,
                        readable: false,
                        error: Some(JobError::CorruptOrUnreadable {
                            path: path_str,
                            detail: "File is 0 bytes (empty or truncated)".into(),
                        }),
                    });
                } else {
                    // Verify read access by opening the handle without reading full content into memory.
                    match tokio::fs::File::open(path).await {
                        Ok(_) => results.push(FileProbe {
                            path: path_str,
                            file_name,
                            extension,
                            size_bytes,
                            readable: true,
                            error: None,
                        }),
                        Err(err) => results.push(FileProbe {
                            path: path_str.clone(),
                            file_name,
                            extension,
                            size_bytes,
                            readable: false,
                            error: Some(JobError::from_io(err, path_str)),
                        }),
                    }
                }
            }
            Ok(_) => results.push(FileProbe {
                path: path_str.clone(),
                file_name,
                extension,
                size_bytes: 0,
                readable: false,
                error: Some(JobError::CorruptOrUnreadable {
                    path: path_str,
                    detail: "Directories cannot be queued directly as single files".into(),
                }),
            }),
            Err(err) => results.push(FileProbe {
                path: path_str.clone(),
                file_name,
                extension,
                size_bytes: 0,
                readable: false,
                error: Some(JobError::from_io(err, path_str)),
            }),
        }
    }

    Ok(results)
}

#[tauri::command]
pub async fn submit_job(
    request: JobRequest,
    on_event: Channel<JobProgressEvent>,
    manager: State<'_, Arc<JobManager>>,
) -> Result<String, JobError> {
    manager.submit(request, on_event).await
}

#[tauri::command]
pub async fn cancel_job(
    job_id: String,
    manager: State<'_, Arc<JobManager>>,
) -> Result<bool, JobError> {
    Ok(manager.cancel(&job_id).await)
}

#[tauri::command]
pub async fn cancel_all_jobs(manager: State<'_, Arc<JobManager>>) -> Result<usize, JobError> {
    Ok(manager.cancel_all().await)
}

#[tauri::command]
pub async fn get_pool_stats(manager: State<'_, Arc<JobManager>>) -> Result<PoolStats, JobError> {
    Ok(manager.stats().await)
}

#[tauri::command]
pub async fn generate_thumbnail(
    input_path: String,
    max_size: Option<u32>,
) -> Result<ThumbnailResult, JobError> {
    let size = max_size.unwrap_or(256).clamp(32, 1024);
    tokio::task::spawn_blocking(move || generate_thumbnail_sync(&input_path, size))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Thumbnail worker panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn generate_srcset_pack(
    request: SrcsetPackRequest,
) -> Result<SrcsetPackResult, JobError> {
    tokio::task::spawn_blocking(move || generate_srcset_pack_sync(&request))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Srcset worker panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn generate_web_icon_pack(
    request: IconPackRequest,
) -> Result<IconPackResult, JobError> {
    tokio::task::spawn_blocking(move || generate_icon_pack_sync(&request))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Icon pack worker panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn inspect_metadata(input_path: String) -> Result<MetadataSummary, JobError> {
    tokio::task::spawn_blocking(move || inspect_metadata_sync(&input_path))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Metadata inspector panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn strip_metadata_privacy(
    request: PrivacyStripRequest,
) -> Result<PrivacyStripResult, JobError> {
    tokio::task::spawn_blocking(move || strip_metadata_sync(&request))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Metadata privacy stripper panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn probe_video_hardware(
    custom_ffmpeg_path: Option<String>,
    force_refresh: Option<bool>,
) -> Result<VideoHardwareReport, JobError> {
    Ok(probe_hardware_acceleration(custom_ffmpeg_path, force_refresh.unwrap_or(false)).await)
}

#[tauri::command]
pub async fn list_ai_models() -> Result<Vec<AiModelStatus>, JobError> {
    Ok(list_models_status().await)
}

#[tauri::command]
pub async fn download_ai_model(
    model_id: String,
    on_event: Channel<ModelDownloadEvent>,
) -> Result<AiModelStatus, JobError> {
    download_model(&model_id, &on_event).await
}

#[tauri::command]
pub async fn delete_ai_model(model_id: String) -> Result<bool, JobError> {
    delete_model(&model_id).await
}

#[tauri::command]
pub async fn get_ai_runtime_info(
    custom_upscaler_path: Option<String>,
) -> Result<AiRuntimeReport, JobError> {
    Ok(get_ai_runtime_report(custom_upscaler_path.as_deref()))
}

#[tauri::command]
pub async fn apply_smart_canvas(
    request: SmartCanvasRequest,
) -> Result<SmartCanvasResult, JobError> {
    tokio::task::spawn_blocking(move || apply_smart_canvas_sync(&request))
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Smart Canvas worker panicked: {err}"),
        })?
}

#[tauri::command]
pub async fn probe_pdf_toolkit(
    custom_qpdf_path: Option<String>,
    custom_pdfcpu_path: Option<String>,
) -> Result<PdfToolkitReport, JobError> {
    Ok(probe_pdf_tools(
        custom_qpdf_path.as_deref(),
        custom_pdfcpu_path.as_deref(),
    ))
}

#[tauri::command]
pub async fn pdf_merge_files(request: PdfMergeRequest) -> Result<PdfToolkitOpResult, JobError> {
    pdf_merge(request).await
}

#[tauri::command]
pub async fn pdf_split_pages(request: PdfSplitRequest) -> Result<PdfToolkitOpResult, JobError> {
    pdf_split(request).await
}

#[tauri::command]
pub async fn pdf_rotate_pages(request: PdfRotateRequest) -> Result<PdfToolkitOpResult, JobError> {
    pdf_rotate(request).await
}

#[tauri::command]
pub async fn pdf_encrypt_file(request: PdfEncryptRequest) -> Result<PdfToolkitOpResult, JobError> {
    pdf_encrypt(request).await
}

#[tauri::command]
pub async fn pdf_decrypt_file(request: PdfDecryptRequest) -> Result<PdfToolkitOpResult, JobError> {
    pdf_decrypt(request).await
}

#[tauri::command]
pub async fn pdf_linearize_file(
    request: PdfLinearizeRequest,
) -> Result<PdfToolkitOpResult, JobError> {
    pdf_linearize(request).await
}

#[tauri::command]
pub async fn get_doc_environment(
    portable_libreoffice_path: Option<String>,
) -> Result<DocEnvironmentStatus, JobError> {
    tokio::task::spawn_blocking(move || {
        inspect_doc_environment(portable_libreoffice_path.as_deref().map(Path::new))
    })
    .await
    .map_err(|err| JobError::EngineFailure {
        detail: format!("Doc environment check panicked: {err}"),
    })
}

#[tauri::command]
pub async fn get_ocr_environment(
    rapidocr_model_dir: Option<String>,
) -> Result<OcrEnvironmentStatus, JobError> {
    tokio::task::spawn_blocking(move || {
        inspect_ocr_environment(rapidocr_model_dir.as_deref().map(Path::new))
    })
    .await
    .map_err(|err| JobError::EngineFailure {
        detail: format!("OCR environment check panicked: {err}"),
    })
}

#[tauri::command]
pub async fn run_ocr(request: OcrRequest) -> Result<OcrResult, JobError> {
    run_offline_ocr(request).await
}

#[tauri::command]
pub async fn extract_tables_from_pdf(
    request: TableExtractRequest,
) -> Result<TableExtractResult, JobError> {
    extract_pdf_tables(request).await
}

/// CLI / OS "Open With" file paths passed when launching the application.
pub struct PendingOpenFiles(pub tokio::sync::Mutex<Vec<String>>);

#[tauri::command]
pub async fn start_watch_folder(
    app: tauri::AppHandle,
    rule: WatchRule,
    watcher: State<'_, Arc<WatchFolderManager>>,
) -> Result<WatchRuleStatus, JobError> {
    watcher.start_rule(app, rule).await
}

#[tauri::command]
pub async fn stop_watch_folder(
    rule_id: String,
    watcher: State<'_, Arc<WatchFolderManager>>,
) -> Result<bool, JobError> {
    Ok(watcher.stop_rule(&rule_id).await)
}

#[tauri::command]
pub async fn list_watch_folders(
    watcher: State<'_, Arc<WatchFolderManager>>,
) -> Result<Vec<WatchRuleStatus>, JobError> {
    Ok(watcher.list_active().await)
}

#[tauri::command]
pub async fn take_open_with_files(
    pending: State<'_, PendingOpenFiles>,
) -> Result<Vec<String>, JobError> {
    let mut guard = pending.0.lock().await;
    Ok(std::mem::take(&mut *guard))
}
