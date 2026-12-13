mod commands;
mod samples;
mod traces;

use std::sync::Arc;

use tauri::Manager;

use crate::samples::Samples;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(Arc::new(Samples::default()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_folder,
            commands::open_sample,
            commands::close_sample,
            commands::list_open,
            commands::read_eic,
            commands::get_peak,
            commands::get_baseline,
            commands::read_scans,
            commands::annotate_feature,
        ])
        .run(tauri::generate_context!())
        .expect("quantion-view failed to start");
}
