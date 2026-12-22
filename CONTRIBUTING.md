# Contributing to Surge Browser

Terima kasih sudah tertarik berkontribusi ke **Surge Browser**! Semua kontribusi—mulai dari laporan bug, ide fitur, tema UI, aturan adblock, hingga optimasi Rust—sangat diterima.

## Prinsip Utama Proyek
1. **Ringan & Cepat**: Ukuran binary rilis Windows (`surge.exe`) **wajib tetap di bawah 5 MB** (diverifikasi otomatis oleh CI). Hindari menambah crate berat jika bisa memakai API standar atau Win32 tipis.
2. **Privasi & Bebas Iklan**: Menggunakan `brave/adblock-rust` dan dukungan DNS over HTTPS (DoH).
3. **Nyaman untuk Daily Driver**: Semua shortcut standar browser (`Ctrl+A/C/V/F/P/T/W/Tab/1..9`, dll.) harus tetap konsisten seperti Chrome/Edge.

## Cara Berkontribusi
1. **Fork** repository ini.
2. Buat branch baru untuk perubahan Anda:
   ```bash
   git checkout -b feat/nama-fitur-anda
   ```
3. Lakukan perubahan pada kode:
   - `ui/` — Tampilan Chrome UI (HTML/CSS/JS)
   - `src/main.rs` — Event loop, multi-webview, IPC, dan shortcuts
   - `src/adblock.rs` — Engine `brave/adblock-rust` & filter bawaan
   - `src/extensions.rs` — Manajemen ekstensi Chromium Manifest V3
   - `src/tabs.rs` — Manajemen tab, Tab Bara (Ember), dan Sleeping Tabs
   - `src/config.rs` & `src/storage.rs` — Konfigurasi & persistensi JSON
4. Commit dengan pesan yang jelas lalu push ke fork Anda.
5. Buka **Pull Request** ke branch `main`. GitHub Actions akan otomatis mem-build `surge.exe` dan memverifikasi batas ukuran `< 5 MB`.

## Lisensi
Dengan berkontribusi, Anda setuju bahwa kontribusi Anda dilisensikan di bawah **MIT License** ([LICENSE](LICENSE)).
