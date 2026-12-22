use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::config::Settings;
use crate::extensions::InstalledExtension;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub time: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: u64,
    pub url: String,
    pub path: String,
    pub size: u64,
    pub time: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub group: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabGroup {
    pub name: String,
    pub color: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: usize,
    pub groups: Vec<TabGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowBounds {
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 820,
            maximized: false,
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Manages all JSON persistence files in `%LOCALAPPDATA%\Surge`.
pub struct Storage {
    pub data_dir: PathBuf,
}

impl Storage {
    pub fn new(private: bool) -> Self {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir_name = if private {
            "SurgePrivate"
        } else {
            "Surge"
        };
        let data_dir = base.join(dir_name);
        let _ = fs::create_dir_all(&data_dir);
        Self { data_dir }
    }

    pub fn webview_data_dir(&self) -> PathBuf {
        let dir = self.data_dir.join("EBWebView");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn filters_dir(&self) -> PathBuf {
        let dir = self.data_dir.join("filters");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn extensions_dir(&self) -> PathBuf {
        let dir = self.data_dir.join("extensions");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn read_json<T: DeserializeOwned + Default>(&self, filename: &str) -> T {
        let path = self.data_dir.join(filename);
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn write_json<T: Serialize>(&self, filename: &str, value: &T) {
        let path = self.data_dir.join(filename);
        if let Ok(text) = serde_json::to_string_pretty(value) {
            let _ = fs::write(path, text);
        }
    }

    pub fn load_settings(&self) -> Settings {
        self.read_json("pengaturan.json")
    }

    pub fn save_settings(&self, settings: &Settings) {
        self.write_json("pengaturan.json", settings);
    }

    pub fn load_bookmarks(&self) -> Vec<Bookmark> {
        let list: Vec<Bookmark> = self.read_json("bookmark.json");
        if list.is_empty() {
            vec![
                Bookmark {
                    url: "https://www.google.com/".into(),
                    title: "Google".into(),
                },
                Bookmark {
                    url: "https://www.youtube.com/".into(),
                    title: "YouTube".into(),
                },
                Bookmark {
                    url: "https://mail.google.com/".into(),
                    title: "Gmail".into(),
                },
            ]
        } else {
            list
        }
    }

    pub fn save_bookmarks(&self, bookmarks: &[Bookmark]) {
        self.write_json("bookmark.json", &bookmarks);
    }

    pub fn load_history(&self) -> Vec<Visit> {
        self.read_json("riwayat.json")
    }

    pub fn save_history(&self, history: &[Visit]) {
        self.write_json("riwayat.json", &history);
    }

    pub fn push_history(&self, history: &mut Vec<Visit>, url: &str, title: &str) {
        if url.starts_with("surge://") || url.starts_with("about:") {
            return;
        }
        history.insert(
            0,
            Visit {
                url: url.to_string(),
                title: if title.is_empty() {
                    url.to_string()
                } else {
                    title.to_string()
                },
                time: unix_now(),
            },
        );
        if history.len() > 2000 {
            history.truncate(2000);
        }
        self.save_history(history);
    }

    pub fn load_downloads(&self) -> Vec<DownloadItem> {
        self.read_json("unduhan.json")
    }

    pub fn load_extensions(&self) -> Vec<InstalledExtension> {
        self.read_json("ekstensi.json")
    }

    pub fn save_extensions(&self, extensions: &[InstalledExtension]) {
        self.write_json("ekstensi.json", &extensions);
    }

    pub fn load_session(&self) -> Session {
        self.read_json("sesi.json")
    }

    pub fn save_session(&self, session: &Session) {
        self.write_json("sesi.json", session);
    }

    pub fn load_window_bounds(&self) -> WindowBounds {
        self.read_json("jendela.json")
    }

    pub fn save_window_bounds(&self, bounds: &WindowBounds) {
        self.write_json("jendela.json", bounds);
    }

    /// Import bookmarks from Chromium-based browsers (Chrome, Edge, Brave, Vivaldi).
    pub fn import_chromium_bookmarks(
        &self,
        browser_key: &str,
        existing: &mut Vec<Bookmark>,
    ) -> usize {
        let local = match dirs::data_local_dir() {
            Some(d) => d,
            None => return 0,
        };
        let rel = match browser_key {
            "chrome" => r"Google\Chrome\User Data\Default\Bookmarks",
            "edge" => r"Microsoft\Edge\User Data\Default\Bookmarks",
            "brave" => r"BraveSoftware\Brave-Browser\User Data\Default\Bookmarks",
            "vivaldi" => r"Vivaldi\User Data\Default\Bookmarks",
            _ => return 0,
        };
        let path = local.join(rel);
        let added = import_bookmarks_file(&path, existing);
        if added > 0 {
            self.save_bookmarks(existing);
        }
        added
    }
}

fn import_bookmarks_file(path: &Path, existing: &mut Vec<Bookmark>) -> usize {
    let Ok(raw) = fs::read_to_string(path) else {
        return 0;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return 0;
    };
    let mut added = 0;
    if let Some(roots) = val.get("roots").and_then(|r| r.as_object()) {
        for key in ["bookmark_bar", "other", "synced"] {
            if let Some(node) = roots.get(key) {
                collect_chromium_nodes(node, existing, &mut added);
            }
        }
    }
    added
}

fn collect_chromium_nodes(
    node: &serde_json::Value,
    existing: &mut Vec<Bookmark>,
    added: &mut usize,
) {
    if node.get("type").and_then(|t| t.as_str()) == Some("url") {
        if let Some(url) = node.get("url").and_then(|u| u.as_str()) {
            let title = node
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or(url)
                .to_string();
            if !existing.iter().any(|b| b.url == url) {
                existing.push(Bookmark {
                    url: url.to_string(),
                    title,
                });
                *added += 1;
            }
        }
    }
    if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
        for child in children {
            collect_chromium_nodes(child, existing, added);
        }
    }
}
