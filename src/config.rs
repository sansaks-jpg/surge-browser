use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Browser settings persisted to `pengaturan.json` in the app data directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Default search engine key: "google", "duckduckgo", "bing", "brave", "ecosia"
    pub engine: String,
    /// Enable Brave adblock-rust + cosmetic + YouTube adblocker
    pub adblock: bool,
    /// Auto-sleep inactive tabs after N seconds (0 = disabled)
    pub sleep_secs: u64,
    /// Discard sleeping tabs completely after N minutes (0 = disabled)
    pub discard_min: u64,
    /// Restore previous session tabs on startup
    pub restore: bool,
    /// Show bookmarks bar under address bar
    pub bookmark_bar: bool,
    /// Wallpaper identifier or custom local image path
    pub wallpaper: String,
    /// Accent color hex (e.g. "#ff9a5a" or "#c23a2b")
    pub accent: String,
    /// Theme mode: "dark", "light", or "system"
    pub mode: String,
    /// Enable animated / live wallpaper on new tab page
    pub live_wall: bool,
    /// Memory limit in MB before auto-sleeping other tabs (0 = disabled)
    pub mem_limit: u64,
    /// Default burn time in minutes for Ember tabs ("Tab Bara")
    pub burn_min: u64,
    /// UI language code: "id", "en", "es"
    pub lang: String,
    /// DNS preset: "system", "google", "cloudflare", "quad9", "adguard", "opendns", "cleanbrowsing", "custom"
    pub dns: String,
    /// Custom DoH URL (e.g. "https://dns.google/dns-query")
    pub dns_own: String,
    /// Check for updates automatically
    pub updates: bool,
    /// Whether onboarding welcome screen has been completed
    pub welcomed: bool,
    /// Use vertical sidebar tabs instead of top horizontal tabs
    pub side_tabs: bool,
    /// Home page URL
    pub home_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: "google".to_string(),
            adblock: true,
            sleep_secs: 900,
            discard_min: 60,
            restore: true,
            bookmark_bar: true,
            wallpaper: "deep-surge".to_string(),
            accent: "#38bdf8".to_string(),
            mode: "dark".to_string(),
            live_wall: false,
            mem_limit: 1500,
            burn_min: 15,
            lang: "id".to_string(),
            dns: "system".to_string(),
            dns_own: String::new(),
            updates: true,
            welcomed: true,
            side_tabs: false,
            home_url: "surge://home".to_string(),
        }
    }
}

impl Settings {
    /// Resolve a user omnibox input (URL or search query) into a navigable URL.
    pub fn resolve_omnibox(&self, raw: &str) -> String {
        let input = raw.trim();
        if input.is_empty() {
            return self.home_url.clone();
        }
        if input.starts_with("surge://")
            || input.starts_with("http://")
            || input.starts_with("https://")
            || input.starts_with("file:///")
            || input.starts_with("about:")
            || input.starts_with("chrome-extension://")
        {
            return input.to_string();
        }
        if !input.contains(' ')
            && (input.contains('.') || input.starts_with("localhost"))
        {
            return format!("https://{input}");
        }
        let query = encode_query_component(input);
        let base = search_engine_url(&self.engine);
        format!("{base}{query}")
    }

    /// Build WebView2 Chromium command-line arguments:
    /// - Lightweight cache & process model
    /// - Chromium MV3 browser extensions (`--enable-features=msWebView2EnableBrowserExtensions` + `--load-extension`)
    /// - Optional DNS over HTTPS (DoH)
    pub fn build_webview2_args(&self, extension_dirs: &[PathBuf]) -> String {
        let mut args = vec![
            "--disk-cache-size=104857600".to_string(),
            "--process-per-site".to_string(),
            "--disable-features=msWebOOUI,msPdfOOUI".to_string(),
            "--enable-features=msWebView2EnableBrowserExtensions".to_string(),
        ];

        if !extension_dirs.is_empty() {
            let joined = extension_dirs
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join(",");
            args.push(format!("--load-extension=\"{joined}\""));
        }

        if let Some(doh_template) = self.resolved_doh_url() {
            args.push(format!(
                "--enable-features=DnsOverHttps<DoHTrial --force-fieldtrials=DoHTrial/Group1 --force-fieldtrial-params=DoHTrial.Group1:Templates/{doh_template}/Fallback/true"
            ));
        }

        args.join(" ")
    }

    pub fn resolved_doh_url(&self) -> Option<String> {
        match self.dns.as_str() {
            "system" | "" => None,
            "google" => Some("https://dns.google/dns-query".into()),
            "cloudflare" => Some("https://cloudflare-dns.com/dns-query".into()),
            "quad9" => Some("https://dns.quad9.net/dns-query".into()),
            "adguard" => Some("https://dns.adguard-dns.com/dns-query".into()),
            "opendns" => Some("https://doh.opendns.com/dns-query".into()),
            "cleanbrowsing" => Some("https://doh.cleanbrowsing.org/doh/family-filter/".into()),
            "custom" => {
                let u = self.dns_own.trim().trim_start_matches("dns:");
                if u.starts_with("https://") {
                    Some(u.to_string())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

pub fn search_engine_url(engine: &str) -> &'static str {
    match engine {
        "duckduckgo" => "https://duckduckgo.com/?q=",
        "bing" => "https://www.bing.com/search?q=",
        "brave" => "https://search.brave.com/search?q=",
        "ecosia" => "https://www.ecosia.org/search?q=",
        _ => "https://www.google.com/search?q=",
    }
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
