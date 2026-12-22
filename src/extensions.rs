use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Installed Chromium Manifest V3 extension metadata persisted in `ekstensi.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub enabled: bool,
    pub manifest_version: u32,
}

/// Validates and reads a Chromium `manifest.json` from an unpacked extension directory.
pub fn parse_manifest(ext_dir: &Path) -> Result<InstalledExtension, String> {
    let manifest_path = ext_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|_| "manifest.json tidak ditemukan di folder ekstensi.".to_string())?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|_| "manifest.json rusak atau bukan JSON valid.".to_string())?;

    let mv = val
        .get("manifest_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    if mv < 3 {
        return Err(
            "Ekstensi ini memakai Manifest V2 yang sudah tidak didukung mesin Chromium/WebView2. Gunakan Manifest V3."
                .into(),
        );
    }

    if val.get("theme").is_some() || val.get("app").is_some() {
        return Err("Ini adalah tema atau aplikasi Chrome, bukan ekstensi.".into());
    }

    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Unnamed Extension")
        .to_string();
    let version = val
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0")
        .to_string();
    let description = val
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let id = ext_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ext")
        .to_string();

    Ok(InstalledExtension {
        id,
        name,
        version,
        description,
        path: ext_dir.to_string_lossy().to_string(),
        enabled: true,
        manifest_version: mv,
    })
}

/// Unpack a `.crx` (CRX3) or `.zip` extension package into `<extensions_dir>/<slug>/`
/// using Windows' built-in `tar.exe` (keeps binary size tiny without pulling in a zip crate).
pub fn install_extension_package(
    package_path: &Path,
    extensions_dir: &Path,
) -> Result<InstalledExtension, String> {
    let _ = fs::create_dir_all(extensions_dir);

    // If user passed an already-unpacked directory, validate directly
    if package_path.is_dir() {
        return parse_manifest(package_path);
    }

    let bytes = fs::read(package_path)
        .map_err(|e| format!("Gagal membaca file paket ekstensi: {e}"))?;

    // Find ZIP local file header ("PK\x03\x04") — skips CRX2/CRX3 header automatically
    let zip_start = bytes
        .windows(4)
        .position(|w| w == b"PK\x03\x04")
        .ok_or_else(|| "Paket ekstensi rusak (header ZIP/CRX tidak ditemukan).".to_string())?;

    let stem = package_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("extension");
    let dest_dir = extensions_dir.join(stem);
    let _ = fs::remove_dir_all(&dest_dir);
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Gagal membuat folder ekstensi: {e}"))?;

    let tmp_zip = extensions_dir.join(format!("{stem}.paket.zip"));
    fs::write(&tmp_zip, &bytes[zip_start..])
        .map_err(|e| format!("Gagal menulis arsip sementara: {e}"))?;

    let status = Command::new("tar.exe")
        .args([
            "-xf",
            &tmp_zip.to_string_lossy(),
            "-C",
            &dest_dir.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("Gagal menjalankan tar.exe: {e}"))?;

    let _ = fs::remove_file(&tmp_zip);

    if !status.success() {
        let _ = fs::remove_dir_all(&dest_dir);
        return Err("Gagal mengekstrak paket ekstensi.".into());
    }

    parse_manifest(&dest_dir)
}

/// Build the `--load-extension=...` flag value for all enabled MV3 extensions.
pub fn enabled_extension_paths(extensions: &[InstalledExtension]) -> Vec<PathBuf> {
    extensions
        .iter()
        .filter(|e| e.enabled && Path::new(&e.path).join("manifest.json").exists())
        .map(|e| PathBuf::from(&e.path))
        .collect()
}
