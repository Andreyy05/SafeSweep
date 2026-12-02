use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::{AppHandle, Emitter};

use crate::cleaner;
use crate::models::{CleanItemRequest, CleanSummary, DiskOverview, ScanOptions, ScanResult};
use crate::safety::{canonicalize_normalized, reject_path_traversal, validate_dev_root};
use crate::scanner;

#[tauri::command]
pub fn get_all_disks() -> Vec<DiskOverview> {
    scanner::get_all_disks()
}

#[tauri::command]
pub fn get_disk_overview(target_drive: Option<String>) -> DiskOverview {
    scanner::get_disk_overview(target_drive.as_deref())
}

#[tauri::command]
pub async fn scan_system(app: AppHandle, options: ScanOptions) -> Result<ScanResult, String> {
    if let Some(ref root) = options.dev_root_path {
        validate_dev_root(Path::new(root)).map_err(|e| e.to_string())?;
    }

    tauri::async_runtime::spawn_blocking(move || {
        scanner::run_scan(&options, |progress| {
            let _ = app.emit("scan-progress", progress);
        })
    })
    .await
    .map_err(|e| format!("Scan task failed: {e}"))
}

#[tauri::command]
pub async fn clean_selected_items(
    items: Vec<CleanItemRequest>,
    approved_dev_root: Option<String>,
) -> Result<CleanSummary, String> {
    let dev_root_path = approved_dev_root.map(PathBuf::from);

    tauri::async_runtime::spawn_blocking(move || {
        cleaner::clean_items(&items, dev_root_path.as_deref())
    })
    .await
    .map_err(|e| format!("Cleanup task failed: {e}"))
}

#[tauri::command]
pub fn validate_dev_folder(path: String) -> Result<String, String> {
    let validated = validate_dev_root(Path::new(&path)).map_err(|e| e.to_string())?;
    Ok(validated.display().to_string())
}

#[tauri::command]
pub fn reveal_in_file_manager(path: String) -> Result<(), String> {
    let raw = Path::new(&path);
    reject_path_traversal(raw).map_err(|e| e.to_string())?;
    let canon = canonicalize_normalized(raw).map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", canon.display()))
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&canon)
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        let target = if canon.is_dir() {
            canon.as_path()
        } else {
            canon.parent().unwrap_or(canon.as_path())
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {e}"))?;
    }

    Ok(())
}