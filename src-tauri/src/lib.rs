pub mod core;
pub mod engines;

use crate::core::commands::{
    apply_smart_canvas, cancel_all_jobs, cancel_job, delete_ai_model, download_ai_model,
    extract_tables_from_pdf, generate_srcset_pack, generate_thumbnail, generate_web_icon_pack,
    get_ai_runtime_info, get_doc_environment, get_ocr_environment, get_pool_stats, inspect_files,
    inspect_metadata, list_ai_models, pdf_decrypt_file, pdf_encrypt_file, pdf_linearize_file,
    pdf_merge_files, pdf_rotate_pages, pdf_split_pages, probe_pdf_toolkit, probe_video_hardware,
    run_ocr, strip_metadata_privacy, submit_job,
};
use crate::core::pool::JobManager;
use crate::core::preview_protocol::{handle_preview_request, PREVIEW_PROTOCOL_SCHEME};
use std::sync::Arc;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let job_manager = Arc::new(JobManager::new(engines::default_engines()));

    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|_app| {
            // Probe GPU HWAccel fallback chain (NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU) on startup.
            tauri::async_runtime::spawn(async {
                let _ = crate::engines::video::probe_hardware_acceleration(None, false).await;
            });
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(
            PREVIEW_PROTOCOL_SCHEME,
            |_ctx, request, responder| {
                handle_preview_request(request, responder);
            },
        )
        .manage(job_manager)
        .invoke_handler(tauri::generate_handler![
            inspect_files,
            submit_job,
            cancel_job,
            cancel_all_jobs,
            get_pool_stats,
            generate_thumbnail,
            generate_srcset_pack,
            generate_web_icon_pack,
            inspect_metadata,
            strip_metadata_privacy,
            probe_video_hardware,
            list_ai_models,
            download_ai_model,
            delete_ai_model,
            get_ai_runtime_info,
            apply_smart_canvas,
            probe_pdf_toolkit,
            pdf_merge_files,
            pdf_split_pages,
            pdf_rotate_pages,
            pdf_encrypt_file,
            pdf_decrypt_file,
            pdf_linearize_file,
            get_doc_environment,
            get_ocr_environment,
            run_ocr,
            extract_tables_from_pdf
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lancea Converter Tauri application");
}
