pub mod cleaner;
#[cfg(not(test))]
pub mod commands;
pub mod models;
pub mod safety;
pub mod scanner;

#[cfg(not(test))]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_all_disks,
            commands::get_disk_overview,
            commands::scan_system,
            commands::clean_selected_items,
            commands::validate_dev_folder,
            commands::reveal_in_file_manager,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SafeSweep");
}