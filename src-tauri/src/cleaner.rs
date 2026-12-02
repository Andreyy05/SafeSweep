use std::path::Path;

use crate::models::{CleanItemRequest, CleanSummary, SkippedItem};
use crate::safety::validate_path_for_cleanup;

/// Moves user-selected items to the OS Recycle Bin / Trash.
///
/// SAFETY GUARANTEE:
/// - NEVER calls `std::fs::remove_file` or `std::fs::remove_dir_all`.
/// - Every single path is re-validated through `safety::validate_path_for_cleanup`.
/// - Locked/in-use files are gracefully skipped and reported in `skipped_items`.
pub fn clean_items(
    requests: &[CleanItemRequest],
    approved_dev_root: Option<&Path>,
) -> CleanSummary {
    let mut freed_bytes: u64 = 0;
    let mut moved_count: usize = 0;
    let mut skipped_items: Vec<SkippedItem> = Vec::new();

    for req in requests {
        let raw_path = Path::new(&req.path);

        // Mandatory re-validation through the master safety gate
        let validated_path =
            match validate_path_for_cleanup(raw_path, req.category, approved_dev_root) {
                Ok(p) => p,
                Err(err) => {
                    skipped_items.push(SkippedItem {
                        path: req.path.clone(),
                        reason: format!("Blocked by safety guard: {err}"),
                    });
                    continue;
                }
            };

        // Move to OS Recycle Bin / Trash (100% recoverable — zero permanent deletion)
        match trash::delete(&validated_path) {
            Ok(()) => {
                moved_count += 1;
                freed_bytes = freed_bytes.saturating_add(req.size_bytes);
            }
            Err(err) => {
                skipped_items.push(SkippedItem {
                    path: validated_path.display().to_string(),
                    reason: format!("Skipped (file may be in use or locked): {err}"),
                });
            }
        }
    }

    CleanSummary {
        freed_bytes,
        moved_count,
        skipped_items,
    }
}