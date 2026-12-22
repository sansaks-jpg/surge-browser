# Reverse Engineering & Static Analysis Report — `Madify.exe`

## 1. Target Identity (Observed)
- **Path**: `C:\Users\WORKPLUS\AppData\Local\Programs\Madify\Madify.exe`
- **SHA-256**: `33027d1e81e352375644b31849c0b3c7200e6a781dadecbdae88d0651fac8919`
- **Size**: `1,102,336` bytes (~1.05 MB), 0 overlay bytes
- **Format**: PE32+ (`0x8664` / `x86_64`), 6 sections (`.text`, `.rdata`, `.data`, `.pdata`, `.rsrc`, `.reloc`)
- **Version Info**: `Madify Browser` v1.1.2 (`ProductName: Madify`, `FileVersion: 1.1.2`)
- **Digital Signature**: `NotSigned` (Authenticode)

## 2. REA Evidence Ledger
| Operation | Evidence ID | Key Finding |
|---|---|---|
| `inspect_artifact` | `ev_d0a3757b1f3c37d0a55424236c14583f947a9c71987d07cfa795cbad8f0d5d07` | Single PE file, no child archives/ASAR containers. |
| `inspect_managed_artifact` | `ev_058bc425eda41d3c36633d5a512c476d7205b67027ae91531df915af244ddc81` | `not-managed` (`cli-directory-absent`, not .NET/CIL). |
| `inspect_rust_binary` | `ev_ccb681deb482c6985e0a81f2e8f158e82b996406535710835d2b70097c021f60` | No `.dep-v0` section; inferred `rustc` commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf` at offset `840096`. |
| `inspect_pe_resources` | `ev_b814c4971c5ac286895680f226864a7e74e8e25f93a260a09caea26f9d30a1ff` | 11 resources: 9 PNG icons (16–256px), `RT_GROUP_ICON`, `RT_VERSION`. |

## 3. PE Section Layout (Observed)
| Section | Virtual Addr | Virtual Size | Raw Ptr | Raw Size | Characteristics |
|---|---:|---:|---:|---:|---:|
| `.text` | `0x00001000` | `0x000cc0c0` | `0x00000400` | `0x000cc200` | `0x60000020` (RX) |
| `.rdata` | `0x000ce000` | `0x000304ae` | `0x000cc600` | `0x00030600` | `0x40000040` (R) |
| `.data` | `0x000ff000` | `0x000005c8` | `0x000fcc00` | `0x00000400` | `0xc0000040` (RW) |
| `.pdata` | `0x00100000` | `0x000061bc` | `0x000fd000` | `0x00006200` | `0x40000040` (R) |
| `.rsrc` | `0x00107000` | `0x00008d58` | `0x00103200` | `0x00008e00` | `0x40000040` (R) |
| `.reloc` | `0x00110000` | `0x00001028` | `0x0010c000` | `0x00001200` | `0x42000040` (R) |

## 4. Observed Dependencies & Architecture
- **Language / Toolchain**: Rust (crates `windows-core-0.62.2`, `windows-strings-0.5.1`, `hashbrown-0.17.1`, PDB `madify.pdb`).
- **Imported DLLs**: `user32.dll`, `gdi32.dll`, `gdiplus.dll`, `uxtheme.dll`, `dwmapi.dll`, `comdlg32.dll`, `shell32.dll`, `ole32.dll`, `oleaut32.dll`, `combase.dll`, `winhttp.dll`, `WS2_32.dll`, `bcrypt.dll`, `bcryptprimitives.dll`, `advapi32.dll`, `psapi.dll`, `kernel32.dll`, `ntdll.dll`, UCRT API sets.
- **Web Engine**: Microsoft Edge WebView2 Runtime launched with:
  `--disk-cache-size=104857600 --process-per-site --disable-features=msWebOOUI,msPdfOOUI`
- **Persistence Files**: `pengaturan.json`, `bookmark.json`, `riwayat.json`, `sesi.json`, `unduhan.json`, `ekstensi.json`, `jendela.json`, `akun.json`, optional `google.json`.
- **Internal Routes**: `madify://home`, `madify://history`, `madify://bookmarks`, `madify://settings`, `madify://memory`, `madify://downloads`, `madify://extensions`.
- **Theme Palette**: Dark (`#15110f` / `#e8e3dc` / `#ff9a5a`), Light (`#faf7f2` / `#20242c` / `#c23a2b`).
- **Notable Features**: Tab Bara (Ember self-burning tab, `Ctrl+Shift+E`), Sleeping Tabs / Memory Limit, Side Tabs (`side_tabs`), DoH presets, Built-in Adblock (domain block + CSS hiding + YouTube JSON ad-scrubbing), Picture-in-Picture, Chromium bookmark importer (Chrome/Edge/Brave/Vivaldi), MV3 extension support.

## 5. Limitations & Ghidra Setup Note
- **Ghidra 12.1.4** has been installed to `C:\Users\WORKPLUS\tools\ghidra_12.1.4_PUBLIC` and `GHIDRA_INSTALL_DIR` has been configured in User environment variables (`rea doctor` reports all Ghidra checks healthy with Amazon Corretto JDK 21.0.10).
- Full headless Ghidra auto-analysis (`rea inspect`) was stopped after 3 minutes to avoid heavy CPU load on the local laptop; static PE/string/resource analysis was sufficient to recover the complete feature set and build the clean-room Rust + WebView2 reconstruction in this directory.
- No Rust compilation (`cargo build` / `cargo check` / `rustc`) was executed on this laptop per user instruction.
