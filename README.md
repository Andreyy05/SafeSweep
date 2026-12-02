# SafeSweep

**SafeSweep** is a native, minimalist Desktop Storage Cleaner built with **Rust**, **Tauri v2**, and **React + TypeScript**. Its core engineering philosophy is **Defensive Programming**: the backend makes it architecturally impossible to permanently destroy user data or touch critical operating system files.

---

## Features

- **System & App Temp Scanner:** Finds temporary files in `std::env::temp_dir()` using parallel size calculation (`rayon`).
- **Browser Caches (Cache Only):** Read-only detection of Chrome, Edge, and Brave cache folders — never touches cookies, history, bookmarks, or passwords.
- **Old Downloads & Large Installers:** Identifies files in `Downloads` older than a configurable threshold (default 30 days) or large installers (`.exe`, `.msi`, `.dmg`, `.pkg`, `.zip`, `.iso` > 100 MB).
- **Developer Artifacts (Optional Custom Root):** Lets you pick a projects folder (e.g., `~/Projects`) and safely finds stale `node_modules`, Rust `target/`, `.venv`, or `__pycache__` directories whose parent project hasn't been modified in 30+ days.
- **Inspect Before Cleaning:** Open any scanned file or folder directly in Windows Explorer, macOS Finder, or Linux file manager before selecting it.
- **Graceful Locked-File Handling:** Locked or in-use files (common on Windows) are cleanly skipped and reported in a post-cleanup audit summary instead of failing the batch.

---

## Architecture Overview

```text
SafeSweep/
├── src/                              # React + TypeScript + Tailwind CSS v4 frontend
│   ├── App.tsx                       # Main layout, Tauri IPC calls, scan-progress listener
│   ├── types.ts                      # Shared TypeScript interfaces matching Rust serde models
│   ├── utils.ts                      # Byte & duration formatters
│   └── components/
│       ├── OverviewBanner.tsx        # Primary drive usage bar & reclaimable space summary
│       ├── CategoryCard.tsx          # Expandable category cards & drill-down item list
│       ├── ConfirmModal.tsx          # Confirmation modal before moving items to Trash
│       └── CleanupResultBanner.tsx   # Post-cleanup audit log (freed bytes, moved, skipped)
└── src-tauri/                        # Rust / Tauri v2 backend
    └── src/
        ├── models.rs                 # Shared serializable structs & enums
        ├── safety.rs                 # Master path validator, allowlist, blocklist & unit tests
        ├── scanner.rs                # Read-only parallel storage scanner (walkdir + rayon)
        ├── cleaner.rs                # Trash-only cleanup executor with per-path re-validation
        ├── commands.rs               # Async Tauri IPC commands & progress event emitter
        ├── lib.rs                    # Tauri app builder & plugin registration
        └── main.rs                   # Desktop entrypoint
```

---

## Security & Safety Model

Every safety guardrail is enforced inside the Rust backend (`src-tauri/src/safety.rs` and `src-tauri/src/cleaner.rs`) — never trusted to the frontend alone.

### 1. Zero Permanent Deletion (Trash-Only)
SafeSweep **never** calls `std::fs::remove_file` or `std::fs::remove_dir_all`. Every cleanup operation goes exclusively through the `trash` crate (`trash::delete`), moving selected items to the OS Recycle Bin / Trash so users can always restore them.

### 2. Strict Allowlist & System Path Guard
Before any file or folder is moved to Trash, `safety::validate_path_for_cleanup` runs a multi-stage check:
1. **Lexical Path Traversal Rejection:** Immediately rejects any path containing `..` (`Component::ParentDir`).
2. **Symlink & NTFS Junction Rejection:** Rejects symbolic links and Windows NTFS reparse points/junctions (`FILE_ATTRIBUTE_REPARSE_POINT`) before resolution.
3. **Canonicalization & Blocklist:** Resolves the real path and rejects:
   - Root drives (`C:\`, `D:\`, `/`)
   - User home directories directly (`C:\Users\<user>`, `/Users/<user>`, `/home/<user>`)
   - Protected OS directories (`Windows`, `System32`, `SysWOW64`, `WinSxS`, `Program Files`, `Program Files (x86)`, `ProgramData`, `/System`, `/usr`, `/etc`, `/bin`, `/sbin`, `/lib`, `/Library`, `/Applications`, etc.)
   - Sensitive browser profile files (`Cookies`, `History`, `Login Data`, `Bookmarks`, `Local State`, `Preferences`, etc.)
4. **Category Allowlist:** The canonical path must be a **strict descendant** (never the root folder itself) of one of the approved locations:
   - `SystemTemp`: inside `std::env::temp_dir()`
   - `BrowserCache`: inside detected Chrome/Edge/Brave cache folders only
   - `OldDownloads`: inside the user's `Downloads` folder
   - `DevArtifacts`: inside a validated user-selected projects folder, AND the folder name must be strictly one of `node_modules`, `target`, `.venv`, or `__pycache__`.

### 3. Symlink & Junction Protection
All directory traversals in `scanner.rs` set `WalkDir::new(...).follow_links(false)` and explicitly filter out symlinks and Windows NTFS junctions so the scanner can never escape into linked personal or system directories.

### 4. Read-Only Dry-Run First
Scanning is strictly read-only. Nothing is moved to Trash until the user inspects the breakdown, selects specific items, and confirms the **Move to Trash** modal.

---

## Setup & Development

### Prerequisites
- **Node.js** 20+ & **npm**
- **Rust** toolchain (`rustup`, `cargo`, `rustc`)
- **Tauri v2** system prerequisites (WebView2 on Windows, Xcode Command Line Tools on macOS, or WebKitGTK on Linux)

### Install & Run

```bash
# 1. Install frontend dependencies
npm install

# 2. Run Rust safety unit tests
cd src-tauri
cargo test
cd ..

# 3. Start SafeSweep in development mode
npm run tauri dev

# 4. Build production frontend & check Rust backend
npm run build
cd src-tauri && cargo check
```