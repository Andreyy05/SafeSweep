use std::fs;
use std::path::{Component, Path, PathBuf};

use directories::{BaseDirs, UserDirs};
use thiserror::Error;

use crate::models::CategoryId;

/// Explicitly approved developer artifact directory names.
pub const ALLOWED_DEV_ARTIFACT_NAMES: &[&str] = &[
    "node_modules",
    "target",
    ".venv",
    "__pycache__",
];

/// Approved installer file extensions for large installer cleanup on drives.
pub const ALLOWED_INSTALLER_EXTENSIONS: &[&str] = &["exe", "msi", "dmg", "pkg", "zip", "iso"];

/// Sensitive browser profile files/folders that must NEVER be touched under any circumstance.
const FORBIDDEN_BROWSER_SEGMENTS: &[&str] = &[
    "cookies",
    "history",
    "login data",
    "login data for account",
    "web data",
    "bookmarks",
    "preferences",
    "secure preferences",
    "local state",
    "favicons",
    "top sites",
    "shortcuts",
    "sync data",
    "extensions",
    "indexeddb",
    "local storage",
    "sessions",
    "places.sqlite",
    "logins.json",
    "key4.db",
    "cert9.db",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("Path is empty")]
    EmptyPath,

    #[error("Path contains forbidden parent traversal ('..'): {0}")]
    PathTraversalDetected(String),

    #[error("Path does not exist or cannot be resolved: {0}")]
    CannotCanonicalize(String),

    #[error("Path is a symbolic link or NTFS junction and is strictly skipped: {0}")]
    SymlinkOrJunction(String),

    #[error("Path targets a filesystem root or drive root: {0}")]
    RootPathForbidden(String),

    #[error("Path targets a protected operating system directory: {0}")]
    SystemPathForbidden(String),

    #[error("Path targets the user home directory directly: {0}")]
    HomeRootForbidden(String),

    #[error("Path targets a protected browser profile file: {0}")]
    SensitiveBrowserDataForbidden(String),

    #[error("Path is not inside an allowlisted cleanup location for category {category:?}: {path}")]
    NotInAllowlist { category: CategoryId, path: String },

    #[error("Developer artifact folder name is not in the strict allowlist: {0}")]
    DisallowedDevArtifact(String),

    #[error("Custom developer root path is invalid or unsafe: {0}")]
    UnsafeCustomRoot(String),
}

/// Returns true if the path is a symbolic link or (on Windows) an NTFS junction / reparse point.
pub fn is_symlink_or_junction(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };

    if meta.file_type().is_symlink() {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }

    false
}

/// Strips the Windows verbatim `\\?\` prefix so path comparisons and UI display are consistent.
pub fn normalize_canonical_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{}", stripped));
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

/// Canonicalizes a path and normalizes its representation.
pub fn canonicalize_normalized(path: &Path) -> Result<PathBuf, SafetyError> {
    let canonical = fs::canonicalize(path)
        .map_err(|_| SafetyError::CannotCanonicalize(path.display().to_string()))?;
    Ok(normalize_canonical_path(&canonical))
}

/// Rejects any raw path containing `..` traversal components.
pub fn reject_path_traversal(path: &Path) -> Result<(), SafetyError> {
    if path.as_os_str().is_empty() {
        return Err(SafetyError::EmptyPath);
    }

    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(SafetyError::PathTraversalDetected(
                path.display().to_string(),
            ));
        }
    }

    let raw = path.to_string_lossy();
    if raw.contains("/../")
        || raw.contains(r"\..\")
        || raw.ends_with("/..")
        || raw.ends_with(r"\..")
        || raw == ".."
    {
        return Err(SafetyError::PathTraversalDetected(raw.into_owned()));
    }

    Ok(())
}

/// Returns true if the path is a filesystem root (e.g. `C:\`, `/`).
pub fn is_root_path(path: &Path) -> bool {
    if path.parent().is_none() {
        return true;
    }

    let mut non_prefix_count = 0usize;
    for comp in path.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => {}
            _ => non_prefix_count += 1,
        }
    }
    non_prefix_count == 0
}

/// Returns true if the path is inside or equal to a protected OS directory.
pub fn is_protected_system_path(path: &Path) -> bool {
    let normalized = normalize_canonical_path(path);
    let path_str = normalized.to_string_lossy();
    let lower = path_str.to_lowercase().replace('\\', "/");

    let windows_protected_prefixes = [
        "/windows",
        "/program files",
        "/program files (x86)",
        "/programdata",
        "/recovery",
        "/boot",
        "/$recycle.bin",
        "/system volume information",
        "/perflogs",
        "/windowsapps",
    ];

    let without_drive = if lower.len() >= 2 && lower.as_bytes()[1] == b':' {
        &lower[2..]
    } else {
        lower.as_str()
    };

    for prefix in windows_protected_prefixes {
        if without_drive == prefix || without_drive.starts_with(&format!("{}/", prefix)) {
            return true;
        }
    }

    for comp in normalized.components() {
        if let Component::Normal(os_str) = comp {
            let seg = os_str.to_string_lossy().to_lowercase();
            if matches!(seg.as_str(), "system32" | "syswow64" | "winsxs") {
                return true;
            }
        }
    }

    let unix_protected_prefixes = [
        "/system",
        "/usr",
        "/etc",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/boot",
        "/dev",
        "/proc",
        "/sys",
        "/private/etc",
        "/private/var",
        "/library",
        "/applications",
    ];

    for prefix in unix_protected_prefixes {
        if lower == prefix || lower.starts_with(&format!("{}/", prefix)) {
            return true;
        }
    }

    false
}

/// Returns true if the path equals the user's home directory directly.
pub fn is_user_home_root(path: &Path) -> bool {
    let normalized = normalize_canonical_path(path);
    if let Some(base) = BaseDirs::new() {
        if let Ok(home) = canonicalize_normalized(base.home_dir()) {
            return paths_equal(&normalized, &home);
        }
        return paths_equal(&normalized, base.home_dir());
    }
    false
}

/// Returns true if `child` is strictly inside `parent` (not equal to `parent`).
pub fn is_strict_descendant(child: &Path, parent: &Path) -> bool {
    let child_norm = normalize_canonical_path(child);
    let parent_norm = normalize_canonical_path(parent);

    if paths_equal(&child_norm, &parent_norm) {
        return false;
    }

    #[cfg(windows)]
    {
        let c = child_norm.to_string_lossy().to_lowercase();
        let p = parent_norm
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('\\')
            .to_string();
        c.starts_with(&format!(r"{}\", p))
    }

    #[cfg(not(windows))]
    {
        child_norm.starts_with(&parent_norm)
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .trim_end_matches('\\')
            .eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches('\\'))
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn contains_sensitive_browser_segment(path: &Path) -> bool {
    for comp in path.components() {
        if let Component::Normal(os_str) = comp {
            let seg = os_str.to_string_lossy().to_lowercase();
            if FORBIDDEN_BROWSER_SEGMENTS.contains(&seg.as_str()) {
                return true;
            }
        }
    }
    false
}

pub fn allowed_browser_cache_roots() -> Vec<(&'static str, PathBuf)> {
    let mut roots = Vec::new();

    #[cfg(windows)]
    if let Some(base) = BaseDirs::new() {
        let local_app_data = base.data_local_dir();
        let browser_profiles = [
            ("Google Chrome", local_app_data.join(r"Google\Chrome\User Data\Default")),
            ("Microsoft Edge", local_app_data.join(r"Microsoft\Edge\User Data\Default")),
            ("Brave Browser", local_app_data.join(r"BraveSoftware\Brave-Browser\User Data\Default")),
        ];
        let cache_subdirs = [
            r"Cache\Cache_Data",
            "Cache",
            "Code Cache",
            "GPUCache",
        ];

        for (browser, profile) in browser_profiles {
            for sub in cache_subdirs {
                let candidate = profile.join(sub);
                if candidate.is_dir() && !is_symlink_or_junction(&candidate) {
                    if let Ok(canon) = canonicalize_normalized(&candidate) {
                        if sub == "Cache" && profile.join(r"Cache\Cache_Data").is_dir() {
                            continue;
                        }
                        roots.push((browser, canon));
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    if let Some(base) = BaseDirs::new() {
        let caches = base.cache_dir();
        let candidates = [
            ("Google Chrome", caches.join("Google/Chrome/Default/Cache")),
            ("Google Chrome", caches.join("Google/Chrome/Default/Code Cache")),
            ("Microsoft Edge", caches.join("Microsoft Edge/Default/Cache")),
            ("Brave Browser", caches.join("BraveSoftware/Brave-Browser/Default/Cache")),
        ];
        for (browser, candidate) in candidates {
            if candidate.is_dir() && !is_symlink_or_junction(&candidate) {
                if let Ok(canon) = canonicalize_normalized(&candidate) {
                    roots.push((browser, canon));
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    if let Some(base) = BaseDirs::new() {
        let caches = base.cache_dir();
        let candidates = [
            ("Google Chrome", caches.join("google-chrome/Default/Cache")),
            ("Google Chrome", caches.join("google-chrome/Default/Code Cache")),
            ("Microsoft Edge", caches.join("microsoft-edge/Default/Cache")),
            ("Brave Browser", caches.join("BraveSoftware/Brave-Browser/Default/Cache")),
        ];
        for (browser, candidate) in candidates {
            if candidate.is_dir() && !is_symlink_or_junction(&candidate) {
                if let Ok(canon) = canonicalize_normalized(&candidate) {
                    roots.push((browser, canon));
                }
            }
        }
    }

    roots
}

/// Validates a user-chosen root folder for Developer Artifacts scanning.
pub fn validate_dev_root(root: &Path) -> Result<PathBuf, SafetyError> {
    reject_path_traversal(root)?;

    if is_symlink_or_junction(root) {
        return Err(SafetyError::SymlinkOrJunction(root.display().to_string()));
    }

    let canon = canonicalize_normalized(root)?;

    if !canon.is_dir() {
        return Err(SafetyError::UnsafeCustomRoot(format!(
            "Not a directory: {}",
            canon.display()
        )));
    }
    if is_root_path(&canon) {
        return Err(SafetyError::RootPathForbidden(canon.display().to_string()));
    }
    if is_protected_system_path(&canon) {
        return Err(SafetyError::SystemPathForbidden(canon.display().to_string()));
    }
    if is_user_home_root(&canon) {
        return Err(SafetyError::HomeRootForbidden(canon.display().to_string()));
    }

    Ok(canon)
}

/// Checks if a path is inside a drive-level Temp folder (e.g. `D:\Temp\...` or `D:\tmp\...`).
fn is_in_drive_temp_folder(canon: &Path) -> bool {
    let mut comps = canon.components();
    #[cfg(windows)]
    {
        if !matches!(comps.next(), Some(Component::Prefix(_))) {
            return false;
        }
    }
    if !matches!(comps.next(), Some(Component::RootDir)) {
        return false;
    }
    if let Some(Component::Normal(first_dir)) = comps.next() {
        let name = first_dir.to_string_lossy().to_lowercase();
        if (name == "temp" || name == "tmp") && comps.next().is_some() {
            return true;
        }
    }
    false
}

/// Master safety gate: every single path MUST pass this validator before being moved to Trash.
pub fn validate_path_for_cleanup(
    path: &Path,
    category: CategoryId,
    approved_dev_root: Option<&Path>,
) -> Result<PathBuf, SafetyError> {
    reject_path_traversal(path)?;

    if is_root_path(path) {
        return Err(SafetyError::RootPathForbidden(path.display().to_string()));
    }
    if is_protected_system_path(path) {
        return Err(SafetyError::SystemPathForbidden(path.display().to_string()));
    }

    if is_symlink_or_junction(path) {
        return Err(SafetyError::SymlinkOrJunction(path.display().to_string()));
    }

    let canon = canonicalize_normalized(path)?;

    if is_root_path(&canon) {
        return Err(SafetyError::RootPathForbidden(canon.display().to_string()));
    }
    if is_protected_system_path(&canon) {
        return Err(SafetyError::SystemPathForbidden(canon.display().to_string()));
    }
    if is_user_home_root(&canon) {
        return Err(SafetyError::HomeRootForbidden(canon.display().to_string()));
    }

    match category {
        CategoryId::SystemTemp => {
            let temp_root = canonicalize_normalized(&std::env::temp_dir())?;
            if !is_strict_descendant(&canon, &temp_root) && !is_in_drive_temp_folder(&canon) {
                return Err(SafetyError::NotInAllowlist {
                    category,
                    path: canon.display().to_string(),
                });
            }
        }
        CategoryId::BrowserCache => {
            if contains_sensitive_browser_segment(&canon) {
                return Err(SafetyError::SensitiveBrowserDataForbidden(
                    canon.display().to_string(),
                ));
            }
            let allowed_roots = allowed_browser_cache_roots();
            let in_cache = allowed_roots
                .iter()
                .any(|(_, root)| is_strict_descendant(&canon, root));
            if !in_cache {
                return Err(SafetyError::NotInAllowlist {
                    category,
                    path: canon.display().to_string(),
                });
            }
        }
        CategoryId::OldDownloads => {
            let in_downloads = UserDirs::new()
                .and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
                .and_then(|d| canonicalize_normalized(&d).ok())
                .map(|root| is_strict_descendant(&canon, &root))
                .unwrap_or(false);

            let is_installer_file = canon.is_file()
                && canon
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| ALLOWED_INSTALLER_EXTENSIONS.contains(&e.to_lowercase().as_str()))
                    .unwrap_or(false);

            if !in_downloads && !is_installer_file {
                return Err(SafetyError::NotInAllowlist {
                    category,
                    path: canon.display().to_string(),
                });
            }
        }
        CategoryId::DevArtifacts => {
            let folder_name = canon
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !canon.is_dir() || !ALLOWED_DEV_ARTIFACT_NAMES.contains(&folder_name) {
                return Err(SafetyError::DisallowedDevArtifact(
                    canon.display().to_string(),
                ));
            }

            if let Some(dev_root) = approved_dev_root {
                // Allow either a validated project folder OR a non-system drive root (e.g. D:\)
                let dev_root_canon = canonicalize_normalized(dev_root)?;
                if is_protected_system_path(&dev_root_canon) || is_user_home_root(&dev_root_canon) {
                    return Err(SafetyError::UnsafeCustomRoot(
                        dev_root_canon.display().to_string(),
                    ));
                }
                if !is_strict_descendant(&canon, &dev_root_canon) {
                    return Err(SafetyError::NotInAllowlist {
                        category,
                        path: canon.display().to_string(),
                    });
                }
            } else {
                return Err(SafetyError::NotInAllowlist {
                    category,
                    path: canon.display().to_string(),
                });
            }
        }
    }

    Ok(canon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_root_paths() {
        let roots = [r"C:\", r"D:\", "/"];
        for root in roots {
            let res = validate_path_for_cleanup(Path::new(root), CategoryId::SystemTemp, None);
            assert!(
                matches!(res, Err(SafetyError::RootPathForbidden(_))),
                "Expected RootPathForbidden for {root}, got {res:?}"
            );
        }
    }

    #[test]
    fn rejects_windows_and_unix_system_paths() {
        let forbidden = [
            r"C:\Windows",
            r"C:\Windows\System32",
            r"C:\Windows\System32\cmd.exe",
            r"C:\Program Files",
            r"C:\Program Files (x86)\Common Files",
            "/System",
            "/System/Library",
            "/usr",
            "/usr/bin",
            "/etc",
            "/etc/passwd",
            "/bin",
            "/bin/sh",
        ];

        for p in forbidden {
            let res = validate_path_for_cleanup(Path::new(p), CategoryId::SystemTemp, None);
            assert!(
                matches!(res, Err(SafetyError::SystemPathForbidden(_))),
                "Expected SystemPathForbidden for {p}, got {res:?}"
            );
        }
    }

    #[test]
    fn rejects_path_traversal_attempts() {
        let attacks = [
            "../../Windows/System32",
            r"C:\Users\test\AppData\Local\Temp\..\..\Windows",
            "/tmp/../../etc/passwd",
            "..",
            "foo/bar/..",
        ];

        for attack in attacks {
            let res = validate_path_for_cleanup(Path::new(attack), CategoryId::SystemTemp, None);
            assert!(
                matches!(res, Err(SafetyError::PathTraversalDetected(_))),
                "Expected PathTraversalDetected for {attack}, got {res:?}"
            );
        }
    }

    #[test]
    fn rejects_temp_root_itself_but_allows_child_inside_temp() {
        let temp_root = std::env::temp_dir();
        let res_root = validate_path_for_cleanup(&temp_root, CategoryId::SystemTemp, None);
        assert!(
            matches!(res_root, Err(SafetyError::NotInAllowlist { .. })),
            "Deleting temp root itself must be rejected, got {res_root:?}"
        );

        let tmp_dir = tempdir().expect("failed to create tempdir");
        let safe_file = tmp_dir.path().join("safesweep_test_artifact.tmp");
        fs::write(&safe_file, b"test").expect("failed to write temp file");

        let res_child = validate_path_for_cleanup(&safe_file, CategoryId::SystemTemp, None);
        assert!(
            res_child.is_ok(),
            "Valid file inside OS temp dir should be allowed, got {res_child:?}"
        );
    }

    #[test]
    fn rejects_user_home_root_directly() {
        if let Some(base) = BaseDirs::new() {
            let home = base.home_dir();
            let res = validate_path_for_cleanup(home, CategoryId::OldDownloads, None);
            assert!(
                matches!(res, Err(SafetyError::HomeRootForbidden(_))),
                "Home root must be rejected, got {res:?}"
            );
        }
    }

    #[test]
    fn dev_artifacts_strictly_enforces_allowlist_and_root() {
        let workspace = tempdir().expect("failed to create temp workspace");
        let project = workspace.path().join("my-app");
        let node_modules = project.join("node_modules");
        let rust_target = project.join("target");
        let src_dir = project.join("src");
        fs::create_dir_all(&node_modules).unwrap();
        fs::create_dir_all(&rust_target).unwrap();
        fs::create_dir_all(&src_dir).unwrap();

        assert!(validate_path_for_cleanup(
            &node_modules,
            CategoryId::DevArtifacts,
            Some(workspace.path())
        )
        .is_ok());

        assert!(validate_path_for_cleanup(
            &rust_target,
            CategoryId::DevArtifacts,
            Some(workspace.path())
        )
        .is_ok());

        let res_src = validate_path_for_cleanup(
            &src_dir,
            CategoryId::DevArtifacts,
            Some(workspace.path()),
        );
        assert!(
            matches!(res_src, Err(SafetyError::DisallowedDevArtifact(_))),
            "src directory must be rejected, got {res_src:?}"
        );

        let res_no_root =
            validate_path_for_cleanup(&node_modules, CategoryId::DevArtifacts, None);
        assert!(
            matches!(res_no_root, Err(SafetyError::NotInAllowlist { .. })),
            "Dev artifact without approved root must be rejected, got {res_no_root:?}"
        );
    }

    #[test]
    fn rejects_sensitive_browser_segments() {
        assert!(contains_sensitive_browser_segment(Path::new(
            r"C:\Users\me\AppData\Local\Google\Chrome\User Data\Default\Cookies"
        )));
        assert!(contains_sensitive_browser_segment(Path::new(
            r"C:\Users\me\AppData\Local\Google\Chrome\User Data\Default\Login Data"
        )));
        assert!(contains_sensitive_browser_segment(Path::new(
            r"C:\Users\me\AppData\Local\Google\Chrome\User Data\Default\History"
        )));
        assert!(!contains_sensitive_browser_segment(Path::new(
            r"C:\Users\me\AppData\Local\Google\Chrome\User Data\Default\Cache\Cache_Data\f_00001"
        )));
    }
}