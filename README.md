<div align="center">

# SafeSweep

**A defensive, 100% recoverable native Desktop Storage Cleaner built with Rust & Tauri v2.**

[![Rust](https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri)](https://v2.tauri.app/)
[![React](https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5-3178C6?style=flat-square&logo=typescript)](https://www.typescriptlang.org/)
[![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-v4-38BDF8?style=flat-square&logo=tailwindcss)](https://tailwindcss.com/)
[![Safe Mode](https://img.shields.io/badge/Deletion-Trash_Only-10B981?style=flat-square)](https://github.com/Andreyy05/SafeSweep#security--safety-model)

<br />

<img src="docs/screenshot.png" alt="SafeSweep Desktop UI" width="880" />

</div>

---

## Overview

**SafeSweep** is a minimalist, high-speed desktop storage cleaner designed around **Defensive Programming**. Unlike aggressive system cleaners that silently wipe files or touch sensitive OS directories, SafeSweep enforces every safety boundary inside its Rust backend — making it **architecturally impossible** to permanently delete user data or modify critical operating system paths.

Every scan is strictly **read-only**, every item can be inspected directly in Explorer/Finder before selection, and every cleanup moves files exclusively to the **OS Recycle Bin / Trash**.

---

## Key Features

- **Multi-Drive Support:** Automatically discovers all connected drives (`C:\`, `D:\`, `E:\`, external disks, etc.) with real-time usage bars and lets you scan any drive independently.
- **System & App Temp:** Parallel scanning of OS temporary files (`std::env::temp_dir()`) and secondary drive `Temp`/`tmp` folders using `rayon`.
- **Browser Caches (Cache Only):** Safely detects Chrome, Edge, and Brave cache directories while strictly blocking cookies, browsing history, bookmarks, and saved passwords.
- **Old Downloads & Large Installers:** Identifies files in `Downloads` older than a configurable threshold (14–90 days) as well as large installers and archives (`.exe`, `.msi`, `.dmg`, `.pkg`, `.zip`, `.iso` > 100 MB) across any selected drive.
- **Developer Artifacts:** Finds stale `node_modules`, Rust `target/`, `.venv`, and `__pycache__` directories whose parent project hasn't been modified in 14–90+ days — either inside a custom projects folder or automatically on secondary drives.
- **Inspect Before Cleaning:** One-click **Open in Explorer / Finder** next to every scanned file or folder.
- **Graceful Locked-File Handling:** Files locked or in use by running processes (common on Windows) are cleanly skipped and reported in a post-cleanup audit summary instead of failing the batch.

---

## Security & Safety Model

All safety guardrails are enforced in Rust ([`src-tauri/src/safety.rs`](src-tauri/src/safety.rs) and [`src-tauri/src/cleaner.rs`](src-tauri/src/cleaner.rs)) — never trusted to the frontend.

### 1. Zero Permanent Deletion (Trash-Only)
SafeSweep **never** calls `std::fs::remove_file` or `std::fs::remove_dir_all`. Every cleanup action goes exclusively through the [`trash`](https://crates.io/crates/trash) crate (`trash::delete`), ensuring 100% recoverability from the OS Recycle Bin / Trash.

### 2. Multi-Stage Path Validation Pipeline
Before any path is moved to Trash, `safety::validate_path_for_cleanup` runs 5 mandatory checks:

| Stage | Protection | What Is Blocked |
| :--- | :--- | :--- |
| **1. Lexical Traversal** | `reject_path_traversal` | Any path containing `..` (`Component::ParentDir`) |
| **2. Symlink & Junction Guard** | `is_symlink_or_junction` | Symbolic links and Windows NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT`) |
| **3. Canonicalization** | `fs::canonicalize` | Unresolvable paths; strips Windows `\\?\` verbatim prefixes for reliable matching |
| **4. System & Root Blocklist** | `is_root_path`, `is_protected_system_path`, `is_user_home_root` | Drive roots (`C:\`, `/`), user home roots, `Windows`, `System32`, `SysWOW64`, `WinSxS`, `Program Files`, `ProgramData`, `$Recycle.Bin`, `WindowsApps`, `/System`, `/usr`, `/etc`, `/bin`, `/Library`, `/Applications`, and sensitive browser files (`Cookies`, `History`, `Login Data`, `Bookmarks`, `Local State`) |
| **5. Strict Category Allowlist** | `CategoryId` matching | Requires the canonical path to be a **strict descendant** of an approved category target (`Temp`, safe browser cache, `Downloads` / installer files, or an explicitly allowlisted dev artifact folder) |

### 3. Symlink-Safe Traversal
All directory walks in [`scanner.rs`](src-tauri/src/scanner.rs) set `WalkDir::new(...).follow_links(false)` and filter out symlinks/junctions so the scanner can never escape into linked personal or system folders.

### 4. Automated Safety Unit Tests
`safety.rs` includes a dedicated unit test suite (`cargo test --lib`) verifying that root drives, Windows/Unix OS directories, path-traversal payloads (`../../`), user home roots, sensitive browser files, and non-allowlisted project folders (`src/`) are strictly rejected.

---

## Architecture

```text
SafeSweep/
├── docs/
│   └── screenshot.png                # Application screenshot
├── src/                              # React 18 + TypeScript + Tailwind CSS v4
│   ├── App.tsx                       # Main layout, drive state, Tauri IPC & scan-progress listener
│   ├── types.ts                      # Shared TypeScript interfaces matching Rust serde models
│   ├── utils.ts                      # Byte & duration formatters
│   └── components/
│       ├── OverviewBanner.tsx        # Multi-drive selector, disk usage bar & live scan progress
│       ├── CategoryCard.tsx          # Expandable category cards, checkboxes & Explorer/Finder reveal
│       ├── ConfirmModal.tsx          # Confirmation modal before moving items to Trash
│       └── CleanupResultBanner.tsx   # Post-cleanup audit log (freed bytes, moved, skipped)
└── src-tauri/                        # Rust / Tauri v2 Backend
    ├── build.rs                      # Tauri build script + Windows Common-Controls v6 manifest
    ├── tauri.conf.json               # Window & bundle configuration
    └── src/
        ├── models.rs                 # Shared serializable structs & enums
        ├── safety.rs                 # Master path validator, allowlist, blocklist & unit tests
        ├── scanner.rs                # Read-only parallel multi-drive scanner (walkdir + rayon)
        ├── cleaner.rs                # Trash-only cleanup executor with per-path re-validation
        ├── commands.rs               # Async Tauri IPC commands & progress event emitter
        ├── lib.rs                    # Tauri app builder & plugin registration
        └── main.rs                   # Desktop entrypoint
```

---

## Tech Stack

- **Backend:** Rust (2021), Tauri v2, `walkdir`, `trash`, `rayon`, `sysinfo`, `directories`, `serde`, `thiserror`
- **Frontend:** React 18, TypeScript 5, Vite 6, Tailwind CSS v4, Lucide Icons

---

## Getting Started

### Prerequisites
- **Node.js** 20+ & **npm**
- **Rust** toolchain (`rustup`, `cargo`, `rustc`)
- **Tauri v2** OS prerequisites (WebView2 on Windows, Xcode Command Line Tools on macOS, or WebKitGTK on Linux)

### Development

```bash
# 1. Clone the repository
git clone https://github.com/Andreyy05/SafeSweep.git
cd SafeSweep

# 2. Install frontend dependencies
npm install

# 3. Run Rust safety unit tests
cd src-tauri && cargo test --lib && cd ..

# 4. Launch SafeSweep in development mode
npm run tauri dev
```

### Production Build

```bash
# Build standalone native executable
npm run tauri build -- --no-bundle
```

The compiled binary is output to `src-tauri/target/release/safesweep.exe` (Windows) or `src-tauri/target/release/safesweep` (macOS/Linux).

---

## License

MIT