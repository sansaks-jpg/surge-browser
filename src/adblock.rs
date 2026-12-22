use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use adblock::engine::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;

pub static BLOCKED_COUNT: AtomicU64 = AtomicU64::new(0);

/// Built-in compact EasyList/EasyPrivacy-compatible ruleset.
/// Users can also drop any `.txt` EasyList / uBlock / ABP filter list files into
/// `%LOCALAPPDATA%\Surge\filters\` and they will be loaded automatically on startup.
const BUILTIN_RULES: &[&str] = &[
    // Major ad networks & trackers
    "||doubleclick.net^",
    "||googlesyndication.com^",
    "||googleadservices.com^",
    "||google-analytics.com^",
    "||adservice.google.com^",
    "||pagead2.googlesyndication.com^",
    "||amazon-adsystem.com^",
    "||adnxs.com^",
    "||adsrvr.org^",
    "||criteo.com^",
    "||criteo.net^",
    "||taboola.com^",
    "||outbrain.com^",
    "||rubiconproject.com^",
    "||pubmatic.com^",
    "||openx.net^",
    "||casalemedia.com^",
    "||moatads.com^",
    "||scorecardresearch.com^",
    "||quantserve.com^",
    "||hotjar.com^",
    "||mixpanel.com^",
    "||segment.io^",
    "||connect.facebook.net^$third-party",
    "||ads.twitter.com^",
    "||ads-twitter.com^",
    "||analytics.tiktok.com^",
    "||popads.net^",
    "||popcash.net^",
    "||propellerads.com^",
    "||mgid.com^",
    "||revcontent.com^",
    "||zedo.com^",
    // Cosmetic rules (ABP syntax parsed by brave/adblock-rust)
    "##ins.adsbygoogle",
    "##.adsbygoogle",
    "##[data-ad-client]",
    "##[data-ad-slot]",
    "##[id^=\"google_ads_\"]",
    "##[id^=\"div-gpt-ad\"]",
    "##[id^=\"gpt-\"]",
    "##iframe[src*=\"googlesyndication\"]",
    "##iframe[src*=\"doubleclick\"]",
    "youtube.com##ytd-ad-slot-renderer",
    "youtube.com##ytd-promoted-sparkles-web-renderer",
    "youtube.com###player-ads",
];

/// Wrapper around Brave's `adblock-rust` Engine.
pub struct AdblockEngine {
    engine: Mutex<Engine>,
    loaded_custom_files: usize,
}

impl AdblockEngine {
    /// Initialize Brave `adblock-rust` with built-in rules plus any `.txt` filter lists
    /// located in `<data_dir>/filters/`.
    pub fn new(filters_dir: &Path) -> Self {
        let _ = fs::create_dir_all(filters_dir);
        let mut filter_set = FilterSet::new(false);
        let opts = ParseOptions::default();

        filter_set.add_filters(
            BUILTIN_RULES.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            opts,
        );

        let mut loaded_custom_files = 0;
        if let Ok(entries) = fs::read_dir(filters_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("txt") {
                    if let Ok(content) = fs::read_to_string(&path) {
                        filter_set.add_filter_list(&content, opts);
                        loaded_custom_files += 1;
                    }
                }
            }
        }

        let engine = Engine::from_filter_set(filter_set, true);
        Self {
            engine: Mutex::new(engine),
            loaded_custom_files,
        }
    }

    pub fn custom_list_count(&self) -> usize {
        self.loaded_custom_files
    }

    /// Check whether a network request should be blocked by `brave/adblock-rust`.
    pub fn should_block(&self, url: &str, source_url: &str, request_type: &str) -> bool {
        let Ok(req) = Request::new(url, source_url, request_type) else {
            return false;
        };
        let eng = self.engine.lock().unwrap();
        let res = eng.check_network_request(&req);
        if res.matched {
            BLOCKED_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        res.matched
    }

    /// Generate page-specific cosmetic hiding CSS from `brave/adblock-rust` for a URL.
    pub fn cosmetic_css_for_url(&self, url: &str) -> String {
        let eng = self.engine.lock().unwrap();
        let res = eng.url_cosmetic_resources(url);
        if res.hide_selectors.is_empty() {
            return String::new();
        }
        let selectors: Vec<&str> = res.hide_selectors.iter().map(|s| s.as_str()).collect();
        format!("{} {{ display: none !important; }}", selectors.join(","))
    }
}

pub fn blocked_total() -> u64 {
    BLOCKED_COUNT.load(Ordering::Relaxed)
}

/// Initialization script injected into web pages when `settings.adblock` is enabled:
/// 1) Hides common ad containers immediately on document start.
/// 2) Scrubs YouTube ad payloads from `Response.prototype.json` and auto-skips video ads.
pub const ADBLOCK_INIT_SCRIPT: &str = r#"
(function() {
  if (location.protocol === 'surge:') return;

  var css = [
    'ins.adsbygoogle',
    '.adsbygoogle',
    '[data-ad-client]',
    '[data-ad-slot]',
    '[id^="google_ads_"]',
    '[id^="div-gpt-ad"]',
    '[id^="gpt-"]',
    'iframe[src*="googlesyndication"]',
    'iframe[src*="doubleclick"]',
    'ytd-ad-slot-renderer',
    'ytd-promoted-sparkles-web-renderer',
    '#player-ads'
  ].join(',') + '{ display: none !important; }';

  function mountStyle() {
    if (document.getElementById('surge-adblock-css')) return;
    var s = document.createElement('style');
    s.id = 'surge-adblock-css';
    s.textContent = css;
    (document.head || document.documentElement).appendChild(s);
  }
  if (document.documentElement) mountStyle();
  document.addEventListener('DOMContentLoaded', mountStyle);

  var isYT = /(^|\.)youtube\.com$/.test(location.hostname);
  if (isYT) {
    var hasAds = function(r) {
      return r && typeof r === 'object' && (r.adPlacements || r.adSlots || r.playerAds || r.playerResponse);
    };
    var scrub = function(o) {
      if (!o || typeof o !== 'object') return o;
      delete o.adPlacements;
      delete o.adSlots;
      delete o.playerAds;
      delete o.adBreakHeartbeatParams;
      if (o.playerResponse) scrub(o.playerResponse);
      return o;
    };
    try {
      var origJson = Response.prototype.json;
      Response.prototype.json = function() {
        return origJson.apply(this, arguments).then(function(r) {
          try { if (hasAds(r)) scrub(r); } catch (e) {}
          return r;
        });
      };
    } catch (e) {}

    setInterval(function() {
      try {
        var btn = document.querySelector('.ytp-ad-skip-button, .ytp-skip-ad-button');
        if (btn) btn.click();
        var player = document.querySelector('.html5-video-player.ad-showing');
        var video = document.querySelector('video');
        if (player && video && isFinite(video.duration) && video.duration > 0) {
          video.currentTime = video.duration;
        }
      } catch (e) {}
    }, 600);
  }
})();
"#;
