pub mod core;
pub mod engines;

use crate::core::commands::{
    cancel_all_jobs, cancel_job, generate_srcset_pack, generate_thumbnail, generate_web_icon_pack,
    get_pool_stats, inspect_files, submit_job,
};
use crate::core::pool::JobManager;
use std::sync::Arc;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let job_manager = Arc::new(JobManager::new(engines::default_engines()));

    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(job_manager)
        .invoke_handler(tauri::generate_handler![
            inspect_files,
            submit_job,
            cancel_job,
            cancel_all_jobs,
            get_pool_stats,
            generate_thumbnail,
            generate_srcset_pack,
            generate_web_icon_pack
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lancea Converter Tauri application");
}
