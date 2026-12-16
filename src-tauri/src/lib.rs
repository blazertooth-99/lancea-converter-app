pub mod core;
pub mod engines;

use crate::core::commands::{
    cancel_all_jobs, cancel_job, generate_srcset_pack, generate_thumbnail, generate_web_icon_pack,
    get_pool_stats, inspect_files, inspect_metadata, probe_video_hardware, strip_metadata_privacy,
    submit_job,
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
            probe_video_hardware
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lancea Converter Tauri application");
}
