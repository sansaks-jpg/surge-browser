use crate::adblock;
use crate::config::Settings;
use crate::extensions::InstalledExtension;
use crate::storage::{Bookmark, DownloadItem, Visit};

/// Render HTML for internal `surge://*` pages.
#[allow(clippy::too_many_arguments)]
pub fn render_internal_page(
    host: &str,
    settings: &Settings,
    bookmarks: &[Bookmark],
    history: &[Visit],
    downloads: &[DownloadItem],
    extensions: &[InstalledExtension],
    custom_filter_count: usize,
    app_mem_mb: u64,
    total_tabs: usize,
    sleeping_tabs: usize,
) -> String {
    let dark = settings.mode != "light";
    let (bg, card, fg, muted, border) = if dark {
        ("#0b1220", "#111c2e", "#e6f1ff", "#8da4c4", "#1e304a")
    } else {
        ("#f4f9fc", "#ffffff", "#0f172a", "#5c708a", "#d6e4f0")
    };
    let accent = if settings.accent.is_empty() {
        if dark { "#38bdf8" } else { "#0284c7" }
    } else {
        settings.accent.as_str()
    };

    let body = match host {
        "history" | "riwayat" => render_history(history),
        "bookmarks" | "bookmark" => render_bookmarks(bookmarks),
        "settings" | "pengaturan" => render_settings(settings, custom_filter_count),
        "memory" => render_memory(app_mem_mb, total_tabs, sleeping_tabs),
        "downloads" | "unduhan" => render_downloads(downloads),
        "extensions" | "ekstensi" => render_extensions(extensions),
        _ => render_home(bookmarks, settings),
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>Surge — {host}</title>
<style>
  :root {{
    --bg: {bg}; --card: {card}; --fg: {fg}; --muted: {muted};
    --border: {border}; --accent: {accent};
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; font-family: "Segoe UI", system-ui, sans-serif;
    background: var(--bg); color: var(--fg); line-height: 1.5;
  }}
  .wrap {{ max-width: 860px; margin: 40px auto; padding: 0 24px; }}
  h1 {{ font-size: 26px; font-weight: 600; margin: 0 0 8px; }}
  p.sub {{ color: var(--muted); margin: 0 0 24px; }}
  .card {{
    background: var(--card); border: 1px solid var(--border);
    border-radius: 14px; padding: 18px 20px; margin-bottom: 14px;
  }}
  .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px; }}
  a.tile {{
    display: flex; flex-direction: column; gap: 4px; text-decoration: none;
    color: var(--fg); background: var(--card); border: 1px solid var(--border);
    border-radius: 12px; padding: 14px; transition: border-color .15s, transform .15s;
  }}
  a.tile:hover {{ border-color: var(--accent); transform: translateY(-1px); }}
  .url {{ color: var(--muted); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
  .search-box {{
    width: 100%; padding: 14px 18px; border-radius: 999px; font-size: 15px;
    border: 1px solid var(--border); background: var(--card); color: var(--fg);
    outline: none; margin-bottom: 24px;
  }}
  .search-box:focus {{ border-color: var(--accent); }}
  .row {{ display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 10px 0; border-bottom: 1px solid var(--border); }}
  .row:last-child {{ border-bottom: none; }}
  button, select, input[type="text"], input[type="number"] {{
    background: var(--bg); color: var(--fg); border: 1px solid var(--border);
    border-radius: 8px; padding: 7px 12px; font-size: 13px;
  }}
  button.primary {{ background: var(--accent); color: #15110f; border: none; font-weight: 600; cursor: pointer; }}
  button:hover {{ opacity: .9; cursor: pointer; }}
  .pill {{
    display: inline-block; padding: 3px 10px; border-radius: 999px;
    font-size: 12px; background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }}
</style>
</head>
<body>
  <div class="wrap">
    {body}
  </div>
</body>
</html>"#,
        lang = settings.lang,
        host = host,
        bg = bg,
        card = card,
        fg = fg,
        muted = muted,
        border = border,
        accent = accent,
        body = body,
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_home(bookmarks: &[Bookmark], settings: &Settings) -> String {
    let tiles: String = bookmarks
        .iter()
        .take(12)
        .map(|b| {
            format!(
                r#"<a class="tile" href="{url}"><strong>{title}</strong><span class="url">{url}</span></a>"#,
                url = escape_html(&b.url),
                title = escape_html(&b.title),
            )
        })
        .collect();

    format!(
        r#"
<h1>Surge</h1>
<p class="sub">Ringan (&lt;5 MB), cepat mengalir, Brave adblock-rust &amp; ekstensi MV3 &middot; <span class="pill">{blocked} iklan diblokir</span></p>
<form onsubmit="event.preventDefault(); const q=document.getElementById('q').value.trim(); if(q) location.href='{engine}'+encodeURIComponent(q);">
  <input id="q" class="search-box" type="search" placeholder="Cari di web atau ketik alamat..." autofocus />
</form>
<div class="grid">{tiles}</div>
<div style="margin-top:28px; display:flex; gap:10px; flex-wrap:wrap;">
  <a class="tile" href="surge://extensions"><strong>Ekstensi</strong><span class="url">Chromium MV3 (.crx / folder)</span></a>
  <a class="tile" href="surge://settings"><strong>Pengaturan</strong><span class="url">Tema, DNS DoH, Adblock</span></a>
  <a class="tile" href="surge://memory"><strong>Memori</strong><span class="url">Tab tidur &amp; RAM</span></a>
  <a class="tile" href="surge://history"><strong>Riwayat</strong><span class="url">Halaman terakhir</span></a>
  <a class="tile" href="surge://bookmarks"><strong>Bookmark</strong><span class="url">Tersimpan</span></a>
</div>"#,
        blocked = adblock::blocked_total(),
        engine = crate::config::search_engine_url(&settings.engine),
        tiles = tiles,
    )
}

fn render_history(history: &[Visit]) -> String {
    if history.is_empty() {
        return r#"<h1>Riwayat</h1><p class="sub">Belum ada riwayat.</p>"#.into();
    }
    let rows: String = history
        .iter()
        .take(150)
        .map(|v| {
            format!(
                r#"<div class="row"><div><a style="color:var(--fg);text-decoration:none;font-weight:500" href="{url}">{title}</a><div class="url">{url}</div></div></div>"#,
                url = escape_html(&v.url),
                title = escape_html(&v.title),
            )
        })
        .collect();
    format!(r#"<h1>Riwayat</h1><div class="card">{rows}</div>"#)
}

fn render_bookmarks(bookmarks: &[Bookmark]) -> String {
    if bookmarks.is_empty() {
        return r#"<h1>Bookmark</h1><p class="sub">Belum ada bookmark. Tekan Ctrl+D atau klik bintang di kotak alamat.</p>"#.into();
    }
    let rows: String = bookmarks
        .iter()
        .map(|b| {
            format!(
                r#"<div class="row"><div><a style="color:var(--fg);text-decoration:none;font-weight:500" href="{url}">{title}</a><div class="url">{url}</div></div></div>"#,
                url = escape_html(&b.url),
                title = escape_html(&b.title),
            )
        })
        .collect();
    format!(r#"<h1>Bookmark</h1><div class="card">{rows}</div>"#)
}

fn render_downloads(downloads: &[DownloadItem]) -> String {
    if downloads.is_empty() {
        return r#"<h1>Unduhan</h1><p class="sub">Belum ada unduhan.</p>"#.into();
    }
    let rows: String = downloads
        .iter()
        .map(|d| {
            format!(
                r#"<div class="row"><div><strong>{path}</strong><div class="url">{url}</div></div><span class="pill">{status}</span></div>"#,
                path = escape_html(&d.path),
                url = escape_html(&d.url),
                status = escape_html(&d.status),
            )
        })
        .collect();
    format!(r#"<h1>Unduhan</h1><div class="card">{rows}</div>"#)
}

fn render_memory(app_mem_mb: u64, total_tabs: usize, sleeping_tabs: usize) -> String {
    format!(
        r#"
<h1>Pemakaian Memori</h1>
<p class="sub">Aplikasi Surge (Rust) memakai ~<strong>{app_mem_mb} MB</strong>, sisanya adalah proses WebView2.</p>
<div class="card">
  <div class="row"><span>Total tab terbuka</span><strong>{total_tabs}</strong></div>
  <div class="row"><span>Tab tidur (hemat RAM)</span><strong>{sleeping_tabs}</strong></div>
  <div class="row"><span>Permintaan iklan diblokir (Brave adblock-rust)</span><strong>{blocked}</strong></div>
</div>"#,
        app_mem_mb = app_mem_mb,
        total_tabs = total_tabs,
        sleeping_tabs = sleeping_tabs,
        blocked = adblock::blocked_total(),
    )
}

fn render_settings(s: &Settings, custom_filter_count: usize) -> String {
    format!(
        r#"
<h1>Pengaturan</h1>
<p class="sub">Edit <code>pengaturan.json</code> di <code>%LOCALAPPDATA%\Surge</code> atau taruh file filter EasyList/uBlock (<code>*.txt</code>) ke folder <code>filters\</code>.</p>
<div class="card">
  <div class="row"><span>Mesin pencari</span><strong>{engine}</strong></div>
  <div class="row"><span>Adblock (Brave adblock-rust)</span><strong>{adblock} ({custom_filter_count} filter list tambahan)</strong></div>
  <div class="row"><span>Mode tema</span><strong>{mode}</strong></div>
  <div class="row"><span>Warna aksen</span><strong>{accent}</strong></div>
  <div class="row"><span>Side tabs (vertikal)</span><strong>{side_tabs}</strong></div>
  <div class="row"><span>Tab Bara (waktu hangus)</span><strong>{burn_min} menit</strong></div>
  <div class="row"><span>Auto-sleep tab</span><strong>{sleep_secs} detik</strong></div>
  <div class="row"><span>Batas RAM</span><strong>{mem_limit} MB</strong></div>
  <div class="row"><span>DNS over HTTPS (DoH)</span><strong>{dns}</strong></div>
</div>"#,
        engine = escape_html(&s.engine),
        adblock = if s.adblock { "Aktif" } else { "Nonaktif" },
        custom_filter_count = custom_filter_count,
        mode = escape_html(&s.mode),
        accent = escape_html(&s.accent),
        side_tabs = if s.side_tabs { "Aktif" } else { "Atas (horizontal)" },
        burn_min = s.burn_min,
        sleep_secs = s.sleep_secs,
        mem_limit = s.mem_limit,
        dns = escape_html(&s.dns),
    )
}

fn render_extensions(extensions: &[InstalledExtension]) -> String {
    let list_html = if extensions.is_empty() {
        r#"<p class="sub" style="margin:0">Belum ada ekstensi terpasang. Pasang folder ekstensi Manifest V3 atau file <code>.crx</code>/<code>.zip</code> di bawah.</p>"#.to_string()
    } else {
        extensions
            .iter()
            .map(|e| {
                let state = if e.enabled { "Aktif" } else { "Nonaktif" };
                format!(
                    r#"<div class="row">
                      <div>
                        <strong>{name}</strong> <span class="pill">v{ver} &middot; MV{mv}</span>
                        <div class="url">{desc}</div>
                        <div class="url">{path}</div>
                      </div>
                      <div style="display:flex;gap:6px">
                        <button onclick="window.ipc.postMessage(JSON.stringify({{cmd:'toggle_extension',id:'{id}'}}))">{state}</button>
                        <button onclick="window.ipc.postMessage(JSON.stringify({{cmd:'remove_extension',id:'{id}'}}))">Hapus</button>
                      </div>
                    </div>"#,
                    name = escape_html(&e.name),
                    ver = escape_html(&e.version),
                    mv = e.manifest_version,
                    desc = escape_html(&e.description),
                    path = escape_html(&e.path),
                    id = escape_html(&e.id),
                    state = state,
                )
            })
            .collect()
    };

    format!(
        r#"
<h1>Ekstensi Chromium (Manifest V3)</h1>
<p class="sub">Ekstensi dimuat melalui WebView2 (<code>--enable-features=msWebView2EnableBrowserExtensions</code> &amp; <code>--load-extension</code>). Mulai ulang browser setelah memasang atau menonaktifkan ekstensi.</p>

<div class="card">
  <form style="display:flex;gap:8px" onsubmit="event.preventDefault(); const p=document.getElementById('ext-path').value.trim(); if(p){{ window.ipc.postMessage(JSON.stringify({{cmd:'install_extension',path:p}})); location.reload(); }}">
    <input id="ext-path" type="text" style="flex:1" placeholder="Path folder ekstensi unpacked atau file .crx / .zip..." />
    <button type="submit" class="primary">Pasang Ekstensi</button>
  </form>
  <p class="sub" style="margin:10px 0 0">Cari ekstensi di <a style="color:var(--accent)" href="https://chromewebstore.google.com/category/extensions">Chrome Web Store</a></p>
</div>

<div class="card">{list_html}</div>"#,
        list_html = list_html,
    )
}
