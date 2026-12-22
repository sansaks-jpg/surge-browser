# Surge Browser (Rust + WebView2, <5 MB)

Browser desktop ringan bertema air (**target `< 5 MB`**) berbasis **Rust + WebView2** (`tao` + `wry`) dengan mesin adblock **[brave/adblock-rust](https://github.com/brave/adblock-rust)**, dukungan **ekstensi Chromium Manifest V3**, dan **kontrol shortcut ala Chrome** penuh.

## Fitur Utama

1. **Brave `adblock-rust` Engine** ([src/adblock.rs](src/adblock.rs))
   - Menggunakan crate resmi `adblock` dari `brave/adblock-rust` (`default-features = false, features = ["embedded-domain-resolver"]` agar ukuran binary tetap super kecil).
   - Mendukung network blocking + cosmetic CSS per-situs + YouTube ad-scrubbing.
   - **Custom Filter Lists**: Cukup taruh file EasyList / EasyPrivacy / uBlock (`*.txt`) ke `%LOCALAPPDATA%\Surge\filters\` — otomatis dimuat saat browser dibuka tanpa perlu recompile.

2. **Dukungan Ekstensi Chromium (Manifest V3)** ([src/extensions.rs](src/extensions.rs))
   - Mengaktifkan WebView2 extensions (`--enable-features=msWebView2EnableBrowserExtensions` & `--load-extension`).
   - Buka `surge://extensions` untuk memasang folder ekstensi unpacked atau paket `.crx` / `.zip` (ekstraksi memakai `tar.exe` bawaan Windows tanpa menambah ukuran binary), enable/disable, atau hapus ekstensi.

3. **Target Ukuran Binary `< 5 MB`** ([Cargo.toml](Cargo.toml))
   - Menghapus crate berat (`sysinfo`, `chrono`) dan memakai Win32 `K32GetProcessMemoryInfo` + `std::time::SystemTime`.
   - Profile release: `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
   - Termasuk workflow CI [.github/workflows/build-windows.yml](.github/workflows/build-windows.yml) yang mem-build `.exe` di cloud (`windows-latest`) dan otomatis mengecek bahwa ukuran binary `< 5 MB`.

4. **Kontrol & Shortcut Ala Chrome** ([src/main.rs](src/main.rs), [ui/chrome.js](ui/chrome.js))
   - **Native WebView2 / Editing** (`with_browser_accelerator_keys(true)`): `Ctrl+A` (Select All), `Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+Z`, `Ctrl+Y`, `Ctrl+F` (Find in Page), `Ctrl+P` (Print), `Alt+Left` / `Alt+Right` (Back/Forward), klik tengah tab untuk menutup, klik omnibox otomatis select-all URL.
   - **Tab & Window**: `Ctrl+T` (Tab baru), `Ctrl+W` (Tutup tab), `Ctrl+Shift+T` (Buka lagi tab tertutup), `Ctrl+Shift+E` (Tab Bara / Ember Tab), `Ctrl+Tab` / `Ctrl+Shift+Tab` (Pindah tab), `Ctrl+1..9` (Loncat ke tab 1–9), `Ctrl+L` (Fokus address bar), `Ctrl+D` (Bookmark), `Ctrl+H` (Riwayat), `Ctrl+J` (Unduhan), `Ctrl+=` / `-` / `0` (Zoom), `F5` / `Ctrl+R` (Reload), `F11` (Fullscreen), `F12` / `Ctrl+Shift+I` (DevTools), `Alt+Home` (Home).

## Build di Cloud (Tanpa Membebani Laptop)

> Catatan: Sesuai permintaan, build Rust **tidak dijalankan** di laptop lokal Anda.

Push folder ini ke repository GitHub Anda, lalu jalankan workflow **Actions → Build Windows Release (<5MB)** untuk mendapatkan `surge.exe` hasil compile Windows x64 siap pakai.
