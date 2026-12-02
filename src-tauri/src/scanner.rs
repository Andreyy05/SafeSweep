use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Instant, SystemTime};

use directories::UserDirs;
use rayon::prelude::*;
use sysinfo::Disks;
use walkdir::WalkDir;

use crate::models::{
    CategoryId, CategorySummary, DiskOverview, ScanItem, ScanOptions, ScanProgress, ScanResult,
};
use crate::safety::{
    allowed_browser_cache_roots, canonicalize_normalized, is_protected_system_path,
    is_symlink_or_junction, validate_dev_root, ALLOWED_DEV_ARTIFACT_NAMES,
    ALLOWED_INSTALLER_EXTENSIONS,
};

const MAX_ITEMS_PER_CATEGORY: usize = 300;

fn primary_mount_point() -> String {
    #[cfg(windows)]
    {
        std::env::var("SystemDrive")
            .map(|d| format!("{}\\", d.trim_end_matches('\\')))
            .unwrap_or_else(|_| "C:\\".to_string())
    }
    #[cfg(not(windows))]
    {
        "/".to_string()
    }
}

/// Returns all connected drives/partitions with their usage metrics (primary drive first).
pub fn get_all_disks() -> Vec<DiskOverview> {
    let disks = Disks::new_with_refreshed_list();
    let primary = primary_mount_point();

    let mut list: Vec<DiskOverview> = disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|disk| {
            let mount = disk.mount_point().to_string_lossy().to_string();
            let is_primary = mount.eq_ignore_ascii_case(&primary);
            let total = disk.total_space();
            let available = disk.available_space();
            let used = total.saturating_sub(available);
            let used_percent = if total > 0 {
                (used as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            let raw_name = disk.name().to_string_lossy().trim().to_string();
            let name = if raw_name.is_empty() {
                if is_primary {
                    "System Drive".to_string()
                } else {
                    "Local Disk".to_string()
                }
            } else {
                raw_name
            };

            DiskOverview {
                name,
                mount_point: mount,
                is_primary,
                total_bytes: total,
                used_bytes: used,
                available_bytes: available,
                used_percent: (used_percent * 10.0).round() / 10.0,
            }
        })
        .collect();

    list.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.mount_point.to_lowercase().cmp(&b.mount_point.to_lowercase()))
    });

    list
}

/// Returns disk usage metrics for a specific mount point (or the primary OS drive if None).
pub fn get_disk_overview(target_drive: Option<&str>) -> DiskOverview {
    let all = get_all_disks();
    if let Some(target) = target_drive {
        if let Some(found) = all
            .iter()
            .find(|d| d.mount_point.eq_ignore_ascii_case(target))
        {
            return found.clone();
        }
    }
    all.into_iter().next().unwrap_or_else(|| DiskOverview {
        name: "System Drive".to_string(),
        mount_point: primary_mount_point(),
        is_primary: true,
        total_bytes: 0,
        used_bytes: 0,
        available_bytes: 0,
        used_percent: 0.0,
    })
}

/// Safely calculates total size of a file or directory without ever following symlinks or junctions.
pub fn calculate_size_safe(path: &Path) -> u64 {
    if is_symlink_or_junction(path) {
        return 0;
    }

    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };

    if meta.is_file() {
        return meta.len();
    }

    if !meta.is_dir() {
        return 0;
    }

    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_symlink_or_junction(e.path()))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
        .sum()
}

fn modified_days_ago(path: &Path) -> Option<u64> {
    let meta = fs::symlink_metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let elapsed = SystemTime::now().duration_since(modified).ok()?;
    Some(elapsed.as_secs() / 86_400)
}

fn project_stale_days(project_dir: &Path) -> Option<u64> {
    let mut most_recent: Option<SystemTime> = fs::symlink_metadata(project_dir)
        .ok()
        .and_then(|m| m.modified().ok());

    if let Ok(entries) = fs::read_dir(project_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if is_symlink_or_junction(&p) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if ALLOWED_DEV_ARTIFACT_NAMES.contains(&name.as_str()) || name == ".git" {
                continue;
            }
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if let Ok(m) = meta.modified() {
                    most_recent = Some(match most_recent {
                        Some(prev) if prev > m => prev,
                        _ => m,
                    });
                }
            }
        }
    }

    let latest = most_recent?;
    let elapsed = SystemTime::now().duration_since(latest).ok()?;
    Some(elapsed.as_secs() / 86_400)
}

/// Executes a full, strictly read-only storage scan on the selected drive.
pub fn run_scan<F>(options: &ScanOptions, on_progress: F) -> ScanResult
where
    F: Fn(ScanProgress) + Sync,
{
    let started = Instant::now();
    let scanned_items = AtomicUsize::new(0);
    let reclaimable_bytes = AtomicU64::new(0);

    let disk = get_disk_overview(options.target_drive.as_deref());
    let is_primary = disk.is_primary;
    let drive_root = PathBuf::from(&disk.mount_point);

    on_progress(ScanProgress {
        stage: "scanning".to_string(),
        current_category: format!("Temp Files ({})", disk.mount_point),
        scanned_items: 0,
        reclaimable_bytes: 0,
        percent: 12,
    });

    let temp_category = if is_primary {
        scan_system_temp(&scanned_items, &reclaimable_bytes)
    } else {
        scan_drive_temp(&drive_root, &scanned_items, &reclaimable_bytes)
    };

    on_progress(ScanProgress {
        stage: "scanning".to_string(),
        current_category: "Browser Caches".to_string(),
        scanned_items: scanned_items.load(Ordering::Relaxed),
        reclaimable_bytes: reclaimable_bytes.load(Ordering::Relaxed),
        percent: 38,
    });

    let browser_category = if is_primary {
        scan_browser_caches(&scanned_items, &reclaimable_bytes)
    } else {
        CategorySummary {
            id: CategoryId::BrowserCache,
            title: "Browser Caches".to_string(),
            description: "Browser caches live on the primary OS drive.".to_string(),
            total_bytes: 0,
            item_count: 0,
            items: Vec::new(),
        }
    };

    on_progress(ScanProgress {
        stage: "scanning".to_string(),
        current_category: if is_primary {
            "Old Downloads".to_string()
        } else {
            format!("Large Installers ({})", disk.mount_point)
        },
        scanned_items: scanned_items.load(Ordering::Relaxed),
        reclaimable_bytes: reclaimable_bytes.load(Ordering::Relaxed),
        percent: 62,
    });

    let downloads_category = if is_primary {
        scan_old_downloads(options, &scanned_items, &reclaimable_bytes)
    } else {
        scan_drive_installers(&drive_root, options, &scanned_items, &reclaimable_bytes)
    };

    on_progress(ScanProgress {
        stage: "scanning".to_string(),
        current_category: format!("Developer Artifacts ({})", disk.mount_point),
        scanned_items: scanned_items.load(Ordering::Relaxed),
        reclaimable_bytes: reclaimable_bytes.load(Ordering::Relaxed),
        percent: 82,
    });

    let dev_category = if options.dev_root_path.is_some() {
        scan_dev_artifacts(options, None, &scanned_items, &reclaimable_bytes)
    } else if !is_primary {
        // On secondary drives (e.g. D:\), automatically scan for stale dev artifacts safely
        scan_dev_artifacts(options, Some(&drive_root), &scanned_items, &reclaimable_bytes)
    } else {
        scan_dev_artifacts(options, None, &scanned_items, &reclaimable_bytes)
    };

    let categories = vec![
        temp_category,
        browser_category,
        downloads_category,
        dev_category,
    ];

    let total_reclaimable_bytes: u64 = categories.iter().map(|c| c.total_bytes).sum();
    let total_items: usize = categories.iter().map(|c| c.item_count).sum();

    on_progress(ScanProgress {
        stage: "complete".to_string(),
        current_category: "Done".to_string(),
        scanned_items: total_items,
        reclaimable_bytes: total_reclaimable_bytes,
        percent: 100,
    });

    ScanResult {
        disk,
        categories,
        total_reclaimable_bytes,
        total_items,
        scan_duration_ms: started.elapsed().as_millis() as u64,
    }
}

fn scan_system_temp(
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let temp_dir = std::env::temp_dir();
    let entries: Vec<PathBuf> = fs::read_dir(&temp_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| !is_symlink_or_junction(p))
        .collect();

    let mut items: Vec<ScanItem> = entries
        .par_iter()
        .filter_map(|path| {
            let canon = canonicalize_normalized(path).ok()?;
            let meta = fs::symlink_metadata(&canon).ok()?;
            let size = calculate_size_safe(&canon);
            if size == 0 {
                return None;
            }
            let days = modified_days_ago(&canon);
            let name = canon
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| canon.display().to_string());

            scanned_items.fetch_add(1, Ordering::Relaxed);
            reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

            Some(ScanItem {
                path: canon.display().to_string(),
                name,
                size_bytes: size,
                category: CategoryId::SystemTemp,
                is_dir: meta.is_dir(),
                modified_days_ago: days,
                reason: "OS temporary file".to_string(),
            })
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::SystemTemp,
        title: "System & App Temp".to_string(),
        description: "Temporary files created by the OS and installed apps. Safe to move to Trash."
            .to_string(),
        total_bytes,
        item_count,
        items,
    }
}

fn scan_drive_temp(
    drive_root: &Path,
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let mut entries: Vec<PathBuf> = Vec::new();
    for folder in ["Temp", "tmp"] {
        let candidate = drive_root.join(folder);
        if candidate.is_dir() && !is_symlink_or_junction(&candidate) {
            if let Ok(rd) = fs::read_dir(&candidate) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if !is_symlink_or_junction(&p) {
                        entries.push(p);
                    }
                }
            }
        }
    }

    let mut items: Vec<ScanItem> = entries
        .par_iter()
        .filter_map(|path| {
            let canon = canonicalize_normalized(path).ok()?;
            let meta = fs::symlink_metadata(&canon).ok()?;
            let size = calculate_size_safe(&canon);
            if size == 0 {
                return None;
            }
            let days = modified_days_ago(&canon);
            let name = canon
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| canon.display().to_string());

            scanned_items.fetch_add(1, Ordering::Relaxed);
            reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

            Some(ScanItem {
                path: canon.display().to_string(),
                name,
                size_bytes: size,
                category: CategoryId::SystemTemp,
                is_dir: meta.is_dir(),
                modified_days_ago: days,
                reason: format!("Temp folder on {}", drive_root.display()),
            })
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::SystemTemp,
        title: format!("Drive Temp ({})", drive_root.display()),
        description: format!(
            "Temporary files in {}Temp or {}tmp.",
            drive_root.display(),
            drive_root.display()
        ),
        total_bytes,
        item_count,
        items,
    }
}

fn scan_browser_caches(
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let roots = allowed_browser_cache_roots();

    let mut candidate_entries: Vec<(&'static str, PathBuf)> = Vec::new();
    for (browser, root) in roots {
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !is_symlink_or_junction(&p) {
                    candidate_entries.push((browser, p));
                }
            }
        }
    }

    let mut items: Vec<ScanItem> = candidate_entries
        .par_iter()
        .filter_map(|(browser, path)| {
            let canon = canonicalize_normalized(path).ok()?;
            let meta = fs::symlink_metadata(&canon).ok()?;
            let size = calculate_size_safe(&canon);
            if size < 1024 {
                return None;
            }
            let days = modified_days_ago(&canon);
            let file_name = canon
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| canon.display().to_string());

            scanned_items.fetch_add(1, Ordering::Relaxed);
            reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

            Some(ScanItem {
                path: canon.display().to_string(),
                name: format!("{browser} — {file_name}"),
                size_bytes: size,
                category: CategoryId::BrowserCache,
                is_dir: meta.is_dir(),
                modified_days_ago: days,
                reason: format!("{browser} cache data only (cookies & passwords untouched)"),
            })
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::BrowserCache,
        title: "Browser Caches".to_string(),
        description:
            "Chrome, Edge & Brave cache data only. Cookies, history, bookmarks, and passwords are never touched."
                .to_string(),
        total_bytes,
        item_count,
        items,
    }
}

fn scan_old_downloads(
    options: &ScanOptions,
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let min_age_days = options.downloads_older_than_days;
    let large_installer_bytes = options.large_installer_mb.saturating_mul(1024 * 1024);

    let Some(downloads_dir) = UserDirs::new().and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
    else {
        return CategorySummary {
            id: CategoryId::OldDownloads,
            title: "Old Downloads & Installers".to_string(),
            description: format!(
                "Files in Downloads older than {min_age_days} days or installers larger than {} MB.",
                options.large_installer_mb
            ),
            total_bytes: 0,
            item_count: 0,
            items: Vec::new(),
        };
    };

    let entries: Vec<PathBuf> = fs::read_dir(&downloads_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| !is_symlink_or_junction(p))
        .collect();

    let mut items: Vec<ScanItem> = entries
        .par_iter()
        .filter_map(|path| {
            let canon = canonicalize_normalized(path).ok()?;
            let meta = fs::symlink_metadata(&canon).ok()?;
            let days = modified_days_ago(&canon);
            let is_old = days.map(|d| d >= min_age_days).unwrap_or(false);

            let ext = canon
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            let is_installer_ext =
                meta.is_file() && ALLOWED_INSTALLER_EXTENSIONS.contains(&ext.as_str());

            if !is_old && !is_installer_ext {
                return None;
            }

            let size = calculate_size_safe(&canon);
            if size == 0 {
                return None;
            }

            let is_large_installer = is_installer_ext && size >= large_installer_bytes;
            if !is_old && !is_large_installer {
                return None;
            }

            let reason = if is_large_installer && is_old {
                format!(
                    "Large .{ext} installer & {} days old",
                    days.unwrap_or(min_age_days)
                )
            } else if is_large_installer {
                format!("Large .{ext} installer (> {} MB)", options.large_installer_mb)
            } else {
                format!("{} days old in Downloads", days.unwrap_or(min_age_days))
            };

            let name = canon
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| canon.display().to_string());

            scanned_items.fetch_add(1, Ordering::Relaxed);
            reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

            Some(ScanItem {
                path: canon.display().to_string(),
                name,
                size_bytes: size,
                category: CategoryId::OldDownloads,
                is_dir: meta.is_dir(),
                modified_days_ago: days,
                reason,
            })
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::OldDownloads,
        title: "Old Downloads & Installers".to_string(),
        description: format!(
            "Files in Downloads older than {min_age_days} days or installers larger than {} MB.",
            options.large_installer_mb
        ),
        total_bytes,
        item_count,
        items,
    }
}

/// Safely scans a secondary drive (e.g. D:\) for large installer archives (.exe, .msi, .iso, .zip > 100 MB).
fn scan_drive_installers(
    drive_root: &Path,
    options: &ScanOptions,
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let large_installer_bytes = options.large_installer_mb.saturating_mul(1024 * 1024);
    let mut items: Vec<ScanItem> = Vec::new();

    let mut walker = WalkDir::new(drive_root)
        .follow_links(false)
        .max_depth(3)
        .into_iter();

    while let Some(entry_res) = walker.next() {
        let Ok(entry) = entry_res else { continue };
        let path = entry.path();

        if path != drive_root && (is_symlink_or_junction(path) || is_protected_system_path(path)) {
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }

        if entry.file_type().is_dir() {
            let name = entry.file_name().to_string_lossy();
            if name == ".git" || ALLOWED_DEV_ARTIFACT_NAMES.contains(&name.as_ref()) {
                walker.skip_current_dir();
            }
            continue;
        }

        if !entry.file_type().is_file() {
            continue;
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if !ALLOWED_INSTALLER_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }

        let Ok(meta) = entry.metadata() else { continue };
        let size = meta.len();
        if size < large_installer_bytes {
            continue;
        }

        let Ok(canon) = canonicalize_normalized(path) else {
            continue;
        };
        let days = modified_days_ago(&canon);
        let name = canon
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canon.display().to_string());

        scanned_items.fetch_add(1, Ordering::Relaxed);
        reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

        items.push(ScanItem {
            path: canon.display().to_string(),
            name,
            size_bytes: size,
            category: CategoryId::OldDownloads,
            is_dir: false,
            modified_days_ago: days,
            reason: format!("Large .{ext} installer (> {} MB)", options.large_installer_mb),
        });
    }

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::OldDownloads,
        title: format!("Large Installers & Archives ({})", drive_root.display()),
        description: format!(
            "Installers and archives (.exe, .msi, .iso, .zip) larger than {} MB on {}.",
            options.large_installer_mb,
            drive_root.display()
        ),
        total_bytes,
        item_count,
        items,
    }
}

fn scan_dev_artifacts(
    options: &ScanOptions,
    drive_fallback_root: Option<&Path>,
    scanned_items: &AtomicUsize,
    reclaimable_bytes: &AtomicU64,
) -> CategorySummary {
    let stale_days = options.dev_stale_days;

    let scan_root: PathBuf = if let Some(ref raw_root) = options.dev_root_path {
        match validate_dev_root(Path::new(raw_root)) {
            Ok(p) => p,
            Err(_) => {
                return CategorySummary {
                    id: CategoryId::DevArtifacts,
                    title: "Developer Artifacts".to_string(),
                    description: "Selected folder was rejected by SafeSweep safety guardrails."
                        .to_string(),
                    total_bytes: 0,
                    item_count: 0,
                    items: Vec::new(),
                };
            }
        }
    } else if let Some(drive) = drive_fallback_root {
        match canonicalize_normalized(drive) {
            Ok(p) => p,
            Err(_) => return empty_dev_category(),
        }
    } else {
        return empty_dev_category();
    };

    let mut artifact_dirs: Vec<PathBuf> = Vec::new();
    let mut walker = WalkDir::new(&scan_root)
        .follow_links(false)
        .max_depth(5)
        .into_iter();

    while let Some(entry_res) = walker.next() {
        let Ok(entry) = entry_res else { continue };
        let path = entry.path();

        if path != scan_root && (is_symlink_or_junction(path) || is_protected_system_path(path)) {
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }

        if !entry.file_type().is_dir() || path == scan_root {
            continue;
        }

        let name = entry.file_name().to_string_lossy();
        if name == ".git" {
            walker.skip_current_dir();
            continue;
        }

        if ALLOWED_DEV_ARTIFACT_NAMES.contains(&name.as_ref()) {
            artifact_dirs.push(path.to_path_buf());
            walker.skip_current_dir();
        }
    }

    let mut items: Vec<ScanItem> = artifact_dirs
        .par_iter()
        .filter_map(|artifact_path| {
            let canon = canonicalize_normalized(artifact_path).ok()?;
            let parent = canon.parent()?;
            let parent_age = project_stale_days(parent)?;

            if parent_age < stale_days {
                return None;
            }

            let size = calculate_size_safe(&canon);
            if size == 0 {
                return None;
            }

            let project_name = parent
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| parent.display().to_string());
            let artifact_name = canon
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            scanned_items.fetch_add(1, Ordering::Relaxed);
            reclaimable_bytes.fetch_add(size, Ordering::Relaxed);

            Some(ScanItem {
                path: canon.display().to_string(),
                name: format!("{project_name}/{artifact_name}"),
                size_bytes: size,
                category: CategoryId::DevArtifacts,
                is_dir: true,
                modified_days_ago: Some(parent_age),
                reason: format!("Project inactive for {parent_age} days"),
            })
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(MAX_ITEMS_PER_CATEGORY);

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let item_count = items.len();

    CategorySummary {
        id: CategoryId::DevArtifacts,
        title: "Developer Artifacts".to_string(),
        description: format!(
            "Stale node_modules, target, .venv & __pycache__ in {} (inactive {stale_days}+ days).",
            scan_root.display()
        ),
        total_bytes,
        item_count,
        items,
    }
}

fn empty_dev_category() -> CategorySummary {
    CategorySummary {
        id: CategoryId::DevArtifacts,
        title: "Developer Artifacts".to_string(),
        description:
            "Select a projects folder (or switch to a secondary drive) to find stale node_modules, target, .venv, or __pycache__ directories."
                .to_string(),
        total_bytes: 0,
        item_count: 0,
        items: Vec::new(),
    }
}