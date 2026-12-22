#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock;
mod config;
mod extensions;
mod internal_pages;
mod storage;
mod tabs;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Window, WindowBuilder};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
use wry::WebViewBuilderExtWindows;

use crate::adblock::AdblockEngine;
use crate::config::Settings;
use crate::extensions::InstalledExtension;
use crate::storage::{Bookmark, DownloadItem, Storage, Visit, WindowBounds};
use crate::tabs::{TabId, TabInfo, TabManager};

const CHROME_HTML: &str = include_str!("../ui/chrome.html");
const CHROME_CSS: &str = include_str!("../ui/chrome.css");
const CHROME_JS: &str = include_str!("../ui/chrome.js");

const TOP_CHROME_HEIGHT: f64 = 84.0;
const BOOKMARK_BAR_HEIGHT: f64 = 30.0;
const SIDEBAR_WIDTH: f64 = 220.0;

/// Injected into content WebViews so browser-level Chrome shortcuts work seamlessly
/// even when the web page has focus, while NEVER intercepting native page/edit keys
/// (`Ctrl+A`, `Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+Z`, `Ctrl+Y`, `Ctrl+F`, `Ctrl+P`, etc.).
const CONTENT_SHORTCUTS_SCRIPT: &str = r#"
(function() {
  if (window.__surgeKeysBound) return;
  window.__surgeKeysBound = true;

  function send(payload) {
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  window.addEventListener('keydown', function(e) {
    const ctrl = e.ctrlKey || e.metaKey;
    const key = (e.key || '').toLowerCase();

    // NEVER intercept standard editing/selection/find/print shortcuts:
    // Ctrl+A, Ctrl+C, Ctrl+V, Ctrl+X, Ctrl+Z, Ctrl+Y, Ctrl+F, Ctrl+P
    if (ctrl && !e.shiftKey && !e.altKey && ['a','c','v','x','z','y','f','p'].includes(key)) {
      return;
    }

    if (ctrl && e.shiftKey && key === 'e') {
      e.preventDefault(); send({ cmd: 'new_tab', ember: true });
    } else if (ctrl && e.shiftKey && key === 't') {
      e.preventDefault(); send({ cmd: 'reopen_closed' });
    } else if (ctrl && e.shiftKey && key === 'i') {
      e.preventDefault(); send({ cmd: 'open_dev_tools' });
    } else if (ctrl && !e.shiftKey && key === 't') {
      e.preventDefault(); send({ cmd: 'new_tab' });
    } else if (ctrl && !e.shiftKey && key === 'w') {
      e.preventDefault(); send({ cmd: 'close_active_tab' });
    } else if (ctrl && !e.shiftKey && key === 'l') {
      e.preventDefault(); send({ cmd: 'focus_omnibox' });
    } else if (ctrl && !e.shiftKey && key === 'd') {
      e.preventDefault(); send({ cmd: 'toggle_bookmark' });
    } else if (ctrl && !e.shiftKey && key === 'h') {
      e.preventDefault(); send({ cmd: 'navigate', input: 'surge://history' });
    } else if (ctrl && !e.shiftKey && key === 'j') {
      e.preventDefault(); send({ cmd: 'navigate', input: 'surge://downloads' });
    } else if (ctrl && key === 'tab') {
      e.preventDefault(); send({ cmd: 'cycle_tab', reverse: !!e.shiftKey });
    } else if (ctrl && !e.shiftKey && key >= '1' && key <= '9') {
      e.preventDefault(); send({ cmd: 'switch_tab_index', index: parseInt(key, 10) - 1 });
    } else if (ctrl && (key === '=' || key === '+')) {
      e.preventDefault(); send({ cmd: 'zoom', delta: 0.1 });
    } else if (ctrl && key === '-') {
      e.preventDefault(); send({ cmd: 'zoom', delta: -0.1 });
    } else if (ctrl && key === '0') {
      e.preventDefault(); send({ cmd: 'zoom', delta: 0.0 });
    } else if (e.altKey && key === 'home') {
      e.preventDefault(); send({ cmd: 'navigate', input: 'surge://home' });
    } else if (e.key === 'F11') {
      e.preventDefault(); send({ cmd: 'toggle_fullscreen' });
    } else if (e.key === 'F12') {
      e.preventDefault(); send({ cmd: 'open_dev_tools' });
    }
  }, true);
})();
"#;

#[derive(Debug)]
enum UserEvent {
    Ipc(ChromeCommand),
    OpenUrlInNewTab(String),
    NavigateInternal(TabId, String),
    TitleChanged(TabId, String),
    UrlChanged(TabId, String),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ChromeCommand {
    Ready,
    Navigate { input: String },
    NewTab { url: Option<String>, ember: Option<bool> },
    SwitchTab { id: TabId },
    SwitchTabIndex { index: usize },
    CycleTab { reverse: Option<bool> },
    CloseTab { id: TabId },
    CloseActiveTab,
    ReopenClosed,
    FocusOmnibox,
    Back,
    Forward,
    Reload,
    ToggleBookmark,
    ToggleSideTabs,
    ToggleBookmarkBar,
    ToggleAdblock,
    ToggleTheme,
    SleepOthers,
    Zoom { delta: f64 },
    Pip,
    OpenDevTools,
    ToggleFullscreen,
    ImportBookmarks { browser: String },
    InstallExtension { path: String },
    ToggleExtension { id: String },
    RemoveExtension { id: String },
}

#[derive(Debug, Serialize)]
struct UiStatePayload {
    tabs: Vec<TabInfo>,
    active_url: String,
    active_title: String,
    is_bookmarked: bool,
    bookmarks: Vec<Bookmark>,
    settings: Settings,
    blocked_count: u64,
    app_mem_mb: u64,
    private_window: bool,
}

struct SharedState {
    settings: Settings,
    bookmarks: Vec<Bookmark>,
    history: Vec<Visit>,
    downloads: Vec<DownloadItem>,
    extensions: Vec<InstalledExtension>,
    app_mem_mb: u64,
    total_tabs: usize,
    sleeping_tabs: usize,
}

/// Ultra-lightweight Win32 RAM query (avoids pulling in the heavy `sysinfo` crate).
#[cfg(target_os = "windows")]
fn current_process_mem_mb() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            (pmc.WorkingSetSize as u64) / (1024 * 1024)
        } else {
            0
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn current_process_mem_mb() -> u64 {
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let is_private = args.iter().any(|a| a == "--private");
    let startup_url = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .cloned();

    let storage = Storage::new(is_private);
    let settings = storage.load_settings();
    let bookmarks = storage.load_bookmarks();
    let history = storage.load_history();
    let downloads = storage.load_downloads();
    let installed_exts = storage.load_extensions();
    let bounds = storage.load_window_bounds();

    // Initialize Brave adblock-rust engine (built-in + %LOCALAPPDATA%\MadifyCustom\filters\*.txt)
    let adblock_engine = Arc::new(AdblockEngine::new(&storage.filters_dir()));

    let shared = Arc::new(Mutex::new(SharedState {
        settings: settings.clone(),
        bookmarks,
        history,
        downloads,
        extensions: installed_exts,
        app_mem_mb: current_process_mem_mb(),
        total_tabs: 0,
        sleeping_tabs: 0,
    }));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window_title = if is_private {
        "Surge Browser (Privat)"
    } else {
        "Surge Browser"
    };

    let window = WindowBuilder::new()
        .with_title(window_title)
        .with_inner_size(LogicalSize::new(bounds.width as f64, bounds.height as f64))
        .with_maximized(bounds.maximized)
        .build(&event_loop)
        .expect("Failed to create main browser window");

    let mut web_context = WebContext::new(Some(storage.webview_data_dir()));
    let ext_dirs = extensions::enabled_extension_paths(&shared.lock().unwrap().extensions);
    let browser_args = settings.build_webview2_args(&ext_dirs);
    let initial_chrome_rect = compute_chrome_rect(&window, &shared);
    let chrome_webview = build_chrome_webview(
        &window,
        &mut web_context,
        initial_chrome_rect,
        &browser_args,
        proxy.clone(),
    );

    let mut tab_manager = TabManager::new();
    let mut last_tick = Instant::now();

    let session = if settings.restore && !is_private {
        storage.load_session()
    } else {
        Default::default()
    };

    if let Some(url) = startup_url {
        let id = tab_manager.create_tab(url, "Memuat...".into(), false, 0, false, None);
        tab_manager.set_active(id);
        ensure_tab_webview(
            &window,
            &mut web_context,
            &mut tab_manager,
            id,
            &shared,
            &adblock_engine,
            &browser_args,
            proxy.clone(),
        );
    } else if !session.tabs.is_empty() {
        tab_manager.groups = session.groups;
        let mut created_ids = Vec::new();
        for st in session.tabs {
            let id = tab_manager.create_tab(st.url, st.title, false, 0, st.pinned, st.group);
            if let Some(t) = tab_manager.find_mut(id) {
                t.sleeping = true;
            }
            created_ids.push(id);
        }
        let active_id = created_ids
            .get(session.active)
            .copied()
            .unwrap_or(created_ids[0]);
        tab_manager.set_active(active_id);
        ensure_tab_webview(
            &window,
            &mut web_context,
            &mut tab_manager,
            active_id,
            &shared,
            &adblock_engine,
            &browser_args,
            proxy.clone(),
        );
    } else {
        let home = settings.home_url.clone();
        let id = tab_manager.create_tab(home, "Tab baru".into(), false, 0, false, None);
        tab_manager.set_active(id);
        ensure_tab_webview(
            &window,
            &mut web_context,
            &mut tab_manager,
            id,
            &shared,
            &adblock_engine,
            &browser_args,
            proxy.clone(),
        );
    }

    layout_webviews(&window, &chrome_webview, &tab_manager, &shared);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(2));

        if last_tick.elapsed() >= Duration::from_secs(2) {
            last_tick = Instant::now();
            let mem_mb = current_process_mem_mb();

            let (sleep_secs, mem_limit) = {
                let st = shared.lock().unwrap();
                (st.settings.sleep_secs, st.settings.mem_limit)
            };

            let (slept, burned) = tab_manager.tick_lifecycle(sleep_secs);
            if mem_limit > 0 && mem_mb > mem_limit {
                tab_manager.sleep_other_tabs();
            }

            {
                let mut st = shared.lock().unwrap();
                st.app_mem_mb = mem_mb;
                st.total_tabs = tab_manager.tabs.len();
                st.sleeping_tabs = tab_manager.tabs.iter().filter(|t| t.sleeping).count();
            }

            if slept > 0 || !burned.is_empty() {
                if tab_manager.tabs.is_empty() {
                    let home = shared.lock().unwrap().settings.home_url.clone();
                    let id = tab_manager.create_tab(home, "Tab baru".into(), false, 0, false, None);
                    tab_manager.set_active(id);
                    ensure_tab_webview(
                        &window,
                        &mut web_context,
                        &mut tab_manager,
                        id,
                        &shared,
                        &adblock_engine,
                        &browser_args,
                        proxy.clone(),
                    );
                }
                sync_chrome_ui(&chrome_webview, &tab_manager, &shared, is_private);
            }
        }

        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                layout_webviews(&window, &chrome_webview, &tab_manager, &shared);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let sz = window.inner_size().to_logical::<u32>(window.scale_factor());
                storage.save_window_bounds(&WindowBounds {
                    width: sz.width.max(640),
                    height: sz.height.max(480),
                    maximized: window.is_maximized(),
                });
                if !is_private {
                    storage.save_session(&tab_manager.to_session());
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::OpenUrlInNewTab(url) => {
                    let id = tab_manager.create_tab(url, "Memuat...".into(), false, 0, false, None);
                    tab_manager.set_active(id);
                    ensure_tab_webview(
                        &window,
                        &mut web_context,
                        &mut tab_manager,
                        id,
                        &shared,
                        &adblock_engine,
                        &browser_args,
                        proxy.clone(),
                    );
                    layout_webviews(&window, &chrome_webview, &tab_manager, &shared);
                    sync_chrome_ui(&chrome_webview, &tab_manager, &shared, is_private);
                }
                UserEvent::NavigateInternal(tab_id, url) => {
                    let html = render_surge_url(&url, &shared, &adblock_engine);
                    if let Some(t) = tab_manager.find_mut(tab_id) {
                        t.url = url.clone();
                        t.title = surge_page_title(&url);
                        if let Some(wv) = &t.webview {
                            let _ = wv.load_html(&html);
                        }
                    }
                    sync_chrome_ui(&chrome_webview, &tab_manager, &shared, is_private);
                }
                UserEvent::TitleChanged(tab_id, title) => {
                    if let Some(t) = tab_manager.find_mut(tab_id) {
                        if !title.is_empty() {
                            t.title = title;
                        }
                    }
                    sync_chrome_ui(&chrome_webview, &tab_manager, &shared, is_private);
                }
                UserEvent::UrlChanged(tab_id, url) => {
                    let (ember, title) = if let Some(t) = tab_manager.find_mut(tab_id) {
                        t.url = url.clone();
                        // Apply Brave adblock-rust page-specific cosmetic CSS rules
                        if shared.lock().unwrap().settings.adblock {
                            let css = adblock_engine.cosmetic_css_for_url(&url);
                            if !css.is_empty() {
                                if let Some(wv) = &t.webview {
                                    let js = format!(
                                        "(function(){{var s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s);}})()",
                                        serde_json::to_string(&css).unwrap_or_default()
                                    );
                                    let _ = wv.evaluate_script(&js);
                                }
                            }
                        }
                        (t.ember, t.title.clone())
                    } else {
                        (false, String::new())
                    };
                    if !is_private && !ember {
                        let mut st = shared.lock().unwrap();
                        storage.push_history(&mut st.history, &url, &title);
                    }
                    sync_chrome_ui(&chrome_webview, &tab_manager, &shared, is_private);
                }
                UserEvent::Ipc(cmd) => {
                    handle_chrome_command(
                        cmd,
                        &window,
                        &mut web_context,
                        &chrome_webview,
                        &mut tab_manager,
                        &shared,
                        &adblock_engine,
                        &browser_args,
                        &storage,
                        &proxy,
                        is_private,
                    );
                }
            },
            _ => {}
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_chrome_command(
    cmd: ChromeCommand,
    window: &Window,
    web_context: &mut WebContext,
    chrome_webview: &WebView,
    tab_manager: &mut TabManager,
    shared: &Arc<Mutex<SharedState>>,
    adblock_engine: &Arc<AdblockEngine>,
    browser_args: &str,
    storage: &Storage,
    proxy: &EventLoopProxy<UserEvent>,
    is_private: bool,
) {
    match cmd {
        ChromeCommand::Ready => {}
        ChromeCommand::Navigate { input } => {
            let resolved = {
                let st = shared.lock().unwrap();
                st.settings.resolve_omnibox(&input)
            };
            if let Some(active_id) = tab_manager.active_id {
                if resolved.starts_with("surge://") {
                    let html = render_surge_url(&resolved, shared, adblock_engine);
                    if let Some(t) = tab_manager.find_mut(active_id) {
                        t.url = resolved.clone();
                        t.title = surge_page_title(&resolved);
                        if let Some(wv) = &t.webview {
                            let _ = wv.load_html(&html);
                        }
                    }
                } else if let Some(t) = tab_manager.find_mut(active_id) {
                    t.url = resolved.clone();
                    if let Some(wv) = &t.webview {
                        let _ = wv.load_url(&resolved);
                    }
                }
            }
        }
        ChromeCommand::NewTab { url, ember } => {
            let (home, burn_min) = {
                let st = shared.lock().unwrap();
                (st.settings.home_url.clone(), st.settings.burn_min)
            };
            let is_ember = ember.unwrap_or(false);
            let target_url = url.unwrap_or(home);
            let title = if is_ember { "Tab Bara" } else { "Tab baru" }.to_string();
            let id = tab_manager.create_tab(target_url, title, is_ember, burn_min, false, None);
            tab_manager.set_active(id);
            ensure_tab_webview(
                window,
                web_context,
                tab_manager,
                id,
                shared,
                adblock_engine,
                browser_args,
                proxy.clone(),
            );
            layout_webviews(window, chrome_webview, tab_manager, shared);
        }
        ChromeCommand::SwitchTab { id } => {
            tab_manager.set_active(id);
            ensure_tab_webview(
                window,
                web_context,
                tab_manager,
                id,
                shared,
                adblock_engine,
                browser_args,
                proxy.clone(),
            );
            layout_webviews(window, chrome_webview, tab_manager, shared);
        }
        ChromeCommand::SwitchTabIndex { index } => {
            let target = if index == 8 {
                tab_manager.tabs.last().map(|t| t.id)
            } else {
                tab_manager.tabs.get(index).map(|t| t.id)
            };
            if let Some(id) = target {
                tab_manager.set_active(id);
                ensure_tab_webview(
                    window,
                    web_context,
                    tab_manager,
                    id,
                    shared,
                    adblock_engine,
                    browser_args,
                    proxy.clone(),
                );
                layout_webviews(window, chrome_webview, tab_manager, shared);
            }
        }
        ChromeCommand::CycleTab { reverse } => {
            if tab_manager.tabs.len() >= 2 {
                let cur_idx = tab_manager
                    .active_id
                    .and_then(|id| tab_manager.tabs.iter().position(|t| t.id == id))
                    .unwrap_or(0);
                let len = tab_manager.tabs.len();
                let next_idx = if reverse.unwrap_or(false) {
                    (cur_idx + len - 1) % len
                } else {
                    (cur_idx + 1) % len
                };
                let next_id = tab_manager.tabs[next_idx].id;
                tab_manager.set_active(next_id);
                ensure_tab_webview(
                    window,
                    web_context,
                    tab_manager,
                    next_id,
                    shared,
                    adblock_engine,
                    browser_args,
                    proxy.clone(),
                );
                layout_webviews(window, chrome_webview, tab_manager, shared);
            }
        }
        ChromeCommand::CloseTab { id } => {
            tab_manager.close_tab(id);
            if tab_manager.tabs.is_empty() {
                let home = shared.lock().unwrap().settings.home_url.clone();
                let new_id = tab_manager.create_tab(home, "Tab baru".into(), false, 0, false, None);
                tab_manager.set_active(new_id);
                ensure_tab_webview(
                    window,
                    web_context,
                    tab_manager,
                    new_id,
                    shared,
                    adblock_engine,
                    browser_args,
                    proxy.clone(),
                );
            } else if let Some(active_id) = tab_manager.active_id {
                ensure_tab_webview(
                    window,
                    web_context,
                    tab_manager,
                    active_id,
                    shared,
                    adblock_engine,
                    browser_args,
                    proxy.clone(),
                );
            }
            layout_webviews(window, chrome_webview, tab_manager, shared);
        }
        ChromeCommand::CloseActiveTab => {
            if let Some(id) = tab_manager.active_id {
                handle_chrome_command(
                    ChromeCommand::CloseTab { id },
                    window,
                    web_context,
                    chrome_webview,
                    tab_manager,
                    shared,
                    adblock_engine,
                    browser_args,
                    storage,
                    proxy,
                    is_private,
                );
                return;
            }
        }
        ChromeCommand::ReopenClosed => {
            if let Some(closed) = tab_manager.closed_stack.pop() {
                let id = tab_manager.create_tab(
                    closed.url,
                    closed.title,
                    false,
                    0,
                    closed.pinned,
                    None,
                );
                tab_manager.set_active(id);
                ensure_tab_webview(
                    window,
                    web_context,
                    tab_manager,
                    id,
                    shared,
                    adblock_engine,
                    browser_args,
                    proxy.clone(),
                );
                layout_webviews(window, chrome_webview, tab_manager, shared);
            }
        }
        ChromeCommand::FocusOmnibox => {
            let _ = chrome_webview.focus();
            let _ = chrome_webview.evaluate_script(
                "var o=document.getElementById('omnibox');if(o){o.focus();o.select();}",
            );
        }
        ChromeCommand::Back => {
            if let Some(wv) = tab_manager.active_tab().and_then(|t| t.webview.as_ref()) {
                let _ = wv.evaluate_script("history.back()");
            }
        }
        ChromeCommand::Forward => {
            if let Some(wv) = tab_manager.active_tab().and_then(|t| t.webview.as_ref()) {
                let _ = wv.evaluate_script("history.forward()");
            }
        }
        ChromeCommand::Reload => {
            if let Some(wv) = tab_manager.active_tab().and_then(|t| t.webview.as_ref()) {
                let _ = wv.evaluate_script("location.reload()");
            }
        }
        ChromeCommand::ToggleBookmark => {
            if let Some(tab) = tab_manager.active_tab() {
                let url = tab.url.clone();
                let title = tab.title.clone();
                let mut st = shared.lock().unwrap();
                if let Some(pos) = st.bookmarks.iter().position(|b| b.url == url) {
                    st.bookmarks.remove(pos);
                } else {
                    st.bookmarks.push(Bookmark { url, title });
                }
                storage.save_bookmarks(&st.bookmarks);
            }
        }
        ChromeCommand::ToggleSideTabs => {
            {
                let mut st = shared.lock().unwrap();
                st.settings.side_tabs = !st.settings.side_tabs;
                storage.save_settings(&st.settings);
            }
            layout_webviews(window, chrome_webview, tab_manager, shared);
        }
        ChromeCommand::ToggleBookmarkBar => {
            {
                let mut st = shared.lock().unwrap();
                st.settings.bookmark_bar = !st.settings.bookmark_bar;
                storage.save_settings(&st.settings);
            }
            layout_webviews(window, chrome_webview, tab_manager, shared);
        }
        ChromeCommand::ToggleAdblock => {
            let mut st = shared.lock().unwrap();
            st.settings.adblock = !st.settings.adblock;
            storage.save_settings(&st.settings);
        }
        ChromeCommand::ToggleTheme => {
            let mut st = shared.lock().unwrap();
            st.settings.mode = if st.settings.mode == "light" {
                "dark".into()
            } else {
                "light".into()
            };
            storage.save_settings(&st.settings);
        }
        ChromeCommand::SleepOthers => {
            tab_manager.sleep_other_tabs();
        }
        ChromeCommand::Zoom { delta } => {
            if let Some(tab) = tab_manager.active_tab_mut() {
                tab.zoom = if delta == 0.0 {
                    1.0
                } else {
                    (tab.zoom + delta).clamp(0.5, 3.0)
                };
                if let Some(wv) = &tab.webview {
                    let _ = wv.zoom(tab.zoom);
                }
            }
        }
        ChromeCommand::Pip => {
            if let Some(wv) = tab_manager.active_tab().and_then(|t| t.webview.as_ref()) {
                let _ = wv.evaluate_script(
                    r#"(function(){
                        const v = document.querySelector('video');
                        if (v && document.pictureInPictureEnabled) {
                            if (document.pictureInPictureElement) document.exitPictureInPicture();
                            else v.requestPictureInPicture();
                        }
                    })()"#,
                );
            }
        }
        ChromeCommand::OpenDevTools => {
            if let Some(wv) = tab_manager.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.open_devtools();
            }
        }
        ChromeCommand::ToggleFullscreen => {
            if window.fullscreen().is_some() {
                window.set_fullscreen(None);
            } else {
                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
        ChromeCommand::ImportBookmarks { browser } => {
            let mut st = shared.lock().unwrap();
            storage.import_chromium_bookmarks(&browser, &mut st.bookmarks);
        }
        ChromeCommand::InstallExtension { path } => {
            if let Ok(ext) =
                extensions::install_extension_package(Path::new(&path), &storage.extensions_dir())
            {
                let mut st = shared.lock().unwrap();
                st.extensions.retain(|e| e.id != ext.id);
                st.extensions.push(ext);
                storage.save_extensions(&st.extensions);
            }
        }
        ChromeCommand::ToggleExtension { id } => {
            let mut st = shared.lock().unwrap();
            if let Some(ext) = st.extensions.iter_mut().find(|e| e.id == id) {
                ext.enabled = !ext.enabled;
            }
            storage.save_extensions(&st.extensions);
        }
        ChromeCommand::RemoveExtension { id } => {
            let mut st = shared.lock().unwrap();
            st.extensions.retain(|e| e.id != id);
            storage.save_extensions(&st.extensions);
        }
    }

    sync_chrome_ui(chrome_webview, tab_manager, shared, is_private);
}

fn surge_page_title(url: &str) -> String {
    let host = url
        .strip_prefix("surge://")
        .unwrap_or("home")
        .split('/')
        .next()
        .unwrap_or("home");
    match host {
        "history" | "riwayat" => "Riwayat".into(),
        "bookmarks" | "bookmark" => "Bookmark".into(),
        "settings" | "pengaturan" => "Pengaturan".into(),
        "memory" => "Memori".into(),
        "downloads" | "unduhan" => "Unduhan".into(),
        "extensions" | "ekstensi" => "Ekstensi".into(),
        _ => "Tab baru".into(),
    }
}

fn render_surge_url(
    url: &str,
    shared: &Arc<Mutex<SharedState>>,
    adblock_engine: &Arc<AdblockEngine>,
) -> String {
    let host = url
        .strip_prefix("surge://")
        .unwrap_or("home")
        .split('/')
        .next()
        .unwrap_or("home");
    let st = shared.lock().unwrap();
    internal_pages::render_internal_page(
        host,
        &st.settings,
        &st.bookmarks,
        &st.history,
        &st.downloads,
        &st.extensions,
        adblock_engine.custom_list_count(),
        st.app_mem_mb,
        st.total_tabs,
        st.sleeping_tabs,
    )
}

fn build_chrome_webview(
    window: &Window,
    web_context: &mut WebContext,
    bounds: Rect,
    browser_args: &str,
    proxy: EventLoopProxy<UserEvent>,
) -> WebView {
    let html = CHROME_HTML
        .replace("/*__CSS__*/", CHROME_CSS)
        .replace("/*__JS__*/", CHROME_JS);

    let mut builder = WebViewBuilder::with_web_context(web_context)
        .with_bounds(bounds)
        .with_background_color((11, 18, 32, 255))
        .with_html(html)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<ChromeCommand>(req.body()) {
                let _ = proxy.send_event(UserEvent::Ipc(cmd));
            }
        });

    #[cfg(target_os = "windows")]
    {
        builder = builder.with_additional_browser_args(browser_args);
    }

    builder
        .build_as_child(window)
        .expect("Failed to create Chrome UI WebView")
}

#[allow(clippy::too_many_arguments)]
fn ensure_tab_webview(
    window: &Window,
    web_context: &mut WebContext,
    tab_manager: &mut TabManager,
    tab_id: TabId,
    shared: &Arc<Mutex<SharedState>>,
    adblock_engine: &Arc<AdblockEngine>,
    browser_args: &str,
    proxy: EventLoopProxy<UserEvent>,
) {
    let needs_create = tab_manager
        .find_mut(tab_id)
        .map(|t| t.webview.is_none())
        .unwrap_or(false);
    if !needs_create {
        return;
    }

    let (url, adblock_enabled) = {
        let st = shared.lock().unwrap();
        let tab_url = tab_manager
            .find_mut(tab_id)
            .map(|t| t.url.clone())
            .unwrap_or_else(|| st.settings.home_url.clone());
        (tab_url, st.settings.adblock)
    };

    let content_rect = compute_content_rect(window, shared);
    let adblock_for_nav = Arc::clone(adblock_engine);
    let proxy_title = proxy.clone();
    let proxy_nav = proxy.clone();
    let proxy_newwin = proxy.clone();
    let proxy_ipc = proxy.clone();

    let mut builder = WebViewBuilder::with_web_context(web_context)
        .with_bounds(content_rect)
        .with_background_color((11, 18, 32, 255))
        .with_initialization_script(CONTENT_SHORTCUTS_SCRIPT)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<ChromeCommand>(req.body()) {
                let _ = proxy_ipc.send_event(UserEvent::Ipc(cmd));
            }
        })
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(UserEvent::TitleChanged(tab_id, title));
        })
        .with_navigation_handler(move |nav_url: String| {
            if nav_url.starts_with("surge://") {
                let _ = proxy_nav.send_event(UserEvent::NavigateInternal(tab_id, nav_url));
                return false;
            }
            if adblock_enabled && adblock_for_nav.should_block(&nav_url, &nav_url, "document") {
                return false;
            }
            let _ = proxy_nav.send_event(UserEvent::UrlChanged(tab_id, nav_url));
            true
        })
        .with_new_window_req_handler(move |new_url| {
            let _ = proxy_newwin.send_event(UserEvent::OpenUrlInNewTab(new_url));
            false
        });

    if url.starts_with("surge://") {
        let html = render_surge_url(&url, shared, adblock_engine);
        builder = builder.with_html(html);
    } else {
        builder = builder.with_url(&url);
    }

    if adblock_enabled {
        builder = builder.with_initialization_script(adblock::ADBLOCK_INIT_SCRIPT);
    }

    #[cfg(target_os = "windows")]
    {
        // Enable native Chrome/Edge accelerators (Ctrl+A, Ctrl+C, Ctrl+V, Ctrl+F, Ctrl+P, F5, Alt+Left/Right)
        builder = builder
            .with_browser_accelerator_keys(true)
            .with_additional_browser_args(browser_args);
    }

    if let Ok(wv) = builder.build_as_child(window) {
        let is_active = tab_manager.active_id == Some(tab_id);
        let _ = wv.set_visible(is_active);
        if let Some(tab) = tab_manager.find_mut(tab_id) {
            tab.webview = Some(wv);
            tab.sleeping = false;
        }
    }
}

fn compute_offsets_px(window: &Window, shared: &Arc<Mutex<SharedState>>) -> (i32, i32, bool) {
    let scale = window.scale_factor();
    let (side_tabs, bookmark_bar) = {
        let st = shared.lock().unwrap();
        (st.settings.side_tabs, st.settings.bookmark_bar)
    };
    let top_logical = if side_tabs {
        48.0 + if bookmark_bar { BOOKMARK_BAR_HEIGHT } else { 0.0 }
    } else {
        TOP_CHROME_HEIGHT + if bookmark_bar { BOOKMARK_BAR_HEIGHT } else { 0.0 }
    };
    let left_logical = if side_tabs { SIDEBAR_WIDTH } else { 0.0 };
    (
        (left_logical * scale).round() as i32,
        (top_logical * scale).round() as i32,
        side_tabs,
    )
}

fn compute_chrome_rect(window: &Window, shared: &Arc<Mutex<SharedState>>) -> Rect {
    let phys = window.inner_size();
    let (_left_px, top_px, side_tabs) = compute_offsets_px(window, shared);
    let height = if side_tabs {
        phys.height
    } else {
        (top_px as u32).min(phys.height)
    };
    Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: PhysicalSize::new(phys.width.max(100), height.max(48)).into(),
    }
}

fn compute_content_rect(window: &Window, shared: &Arc<Mutex<SharedState>>) -> Rect {
    let phys = window.inner_size();
    let (left_px, top_px, _side_tabs) = compute_offsets_px(window, shared);
    let w = phys.width.saturating_sub(left_px as u32).max(100);
    let h = phys.height.saturating_sub(top_px as u32).max(100);
    Rect {
        position: PhysicalPosition::new(left_px, top_px).into(),
        size: PhysicalSize::new(w, h).into(),
    }
}

fn layout_webviews(
    window: &Window,
    chrome_webview: &WebView,
    tab_manager: &TabManager,
    shared: &Arc<Mutex<SharedState>>,
) {
    let chrome_rect = compute_chrome_rect(window, shared);
    let content_rect = compute_content_rect(window, shared);

    let _ = chrome_webview.set_bounds(chrome_rect);

    for tab in &tab_manager.tabs {
        if let Some(wv) = &tab.webview {
            let _ = wv.set_bounds(content_rect);
            let _ = wv.set_visible(Some(tab.id) == tab_manager.active_id);
        }
    }
}

fn sync_chrome_ui(
    chrome_webview: &WebView,
    tab_manager: &TabManager,
    shared: &Arc<Mutex<SharedState>>,
    private_window: bool,
) {
    let active_url = tab_manager
        .active_tab()
        .map(|t| t.url.clone())
        .unwrap_or_default();
    let active_title = tab_manager
        .active_tab()
        .map(|t| t.title.clone())
        .unwrap_or_default();

    let payload = {
        let st = shared.lock().unwrap();
        let is_bookmarked = st.bookmarks.iter().any(|b| b.url == active_url);
        UiStatePayload {
            tabs: tab_manager.snapshot_info(),
            active_url,
            active_title,
            is_bookmarked,
            bookmarks: st.bookmarks.clone(),
            settings: st.settings.clone(),
            blocked_count: adblock::blocked_total(),
            app_mem_mb: st.app_mem_mb,
            private_window,
        }
    };

    if let Ok(json) = serde_json::to_string(&payload) {
        let js = format!("window.__surgeUpdate && window.__surgeUpdate({json});");
        let _ = chrome_webview.evaluate_script(&js);
    }
}
