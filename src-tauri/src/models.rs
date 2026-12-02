use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryId {
    SystemTemp,
    BrowserCache,
    OldDownloads,
    DevArtifacts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItem {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub category: CategoryId,
    pub is_dir: bool,
    pub modified_days_ago: Option<u64>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySummary {
    pub id: CategoryId,
    pub title: String,
    pub description: String,
    pub total_bytes: u64,
    pub item_count: usize,
    pub items: Vec<ScanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskOverview {
    pub name: String,
    pub mount_point: String,
    pub is_primary: bool,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub stage: String,
    pub current_category: String,
    pub scanned_items: usize,
    pub reclaimable_bytes: u64,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub disk: DiskOverview,
    pub categories: Vec<CategorySummary>,
    pub total_reclaimable_bytes: u64,
    pub total_items: usize,
    pub scan_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOptions {
    #[serde(default)]
    pub target_drive: Option<String>,
    #[serde(default = "default_downloads_days")]
    pub downloads_older_than_days: u64,
    #[serde(default = "default_large_installer_mb")]
    pub large_installer_mb: u64,
    pub dev_root_path: Option<String>,
    #[serde(default = "default_dev_stale_days")]
    pub dev_stale_days: u64,
}

fn default_downloads_days() -> u64 {
    30
}

fn default_large_installer_mb() -> u64 {
    100
}

fn default_dev_stale_days() -> u64 {
    30
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            target_drive: None,
            downloads_older_than_days: default_downloads_days(),
            large_installer_mb: default_large_installer_mb(),
            dev_root_path: None,
            dev_stale_days: default_dev_stale_days(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanItemRequest {
    pub path: String,
    pub category: CategoryId,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedItem {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanSummary {
    pub freed_bytes: u64,
    pub moved_count: usize,
    pub skipped_items: Vec<SkippedItem>,
}