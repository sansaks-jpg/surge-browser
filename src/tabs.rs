use std::time::{Duration, Instant};

use serde::Serialize;
use wry::WebView;

use crate::storage::{SavedTab, Session, TabGroup};

pub type TabId = u64;

/// State for a single browser tab.
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub muted: bool,
    pub group: Option<usize>,
    /// True if this is an "Ember tab" ("Tab Bara") — private, auto-burns after `burn_at`.
    pub ember: bool,
    pub burn_at: Option<Instant>,
    /// True when the tab is sleeping (WebView dropped to save RAM; reloads on click).
    pub sleeping: bool,
    pub zoom: f64,
    pub last_active: Instant,
    /// Underlying WebView2 child instance (`None` when sleeping or lazy-unloaded).
    pub webview: Option<WebView>,
}

/// Serializable snapshot sent to the Chrome UI WebView.
#[derive(Debug, Clone, Serialize)]
pub struct TabInfo {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub muted: bool,
    pub group: Option<usize>,
    pub ember: bool,
    pub burn_remaining_secs: Option<u64>,
    pub sleeping: bool,
    pub active: bool,
    pub zoom: f64,
}

#[derive(Debug, Clone)]
pub struct ClosedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

pub struct TabManager {
    next_id: TabId,
    pub tabs: Vec<Tab>,
    pub active_id: Option<TabId>,
    pub groups: Vec<TabGroup>,
    pub closed_stack: Vec<ClosedTab>,
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_id: None,
            groups: Vec::new(),
            closed_stack: Vec::new(),
        }
    }

    pub fn create_tab(
        &mut self,
        url: String,
        title: String,
        ember: bool,
        burn_min: u64,
        pinned: bool,
        group: Option<usize>,
    ) -> TabId {
        let id = self.next_id;
        self.next_id += 1;
        let now = Instant::now();
        let burn_at = if ember && burn_min > 0 {
            Some(now + Duration::from_secs(burn_min * 60))
        } else {
            None
        };
        let tab = Tab {
            id,
            url,
            title,
            pinned,
            muted: false,
            group,
            ember,
            burn_at,
            sleeping: false,
            zoom: 1.0,
            last_active: now,
            webview: None,
        };
        self.tabs.push(tab);
        id
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let id = self.active_id?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_id?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn find_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn set_active(&mut self, id: TabId) {
        self.active_id = Some(id);
        let now = Instant::now();
        for tab in &mut self.tabs {
            let is_active = tab.id == id;
            if is_active {
                tab.last_active = now;
                tab.sleeping = false;
            }
            if let Some(wv) = &tab.webview {
                let _ = wv.set_visible(is_active);
            }
        }
    }

    pub fn close_tab(&mut self, id: TabId) -> Option<TabId> {
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(idx);
        if !removed.ember {
            self.closed_stack.push(ClosedTab {
                url: removed.url,
                title: removed.title,
                pinned: removed.pinned,
            });
            if self.closed_stack.len() > 25 {
                self.closed_stack.remove(0);
            }
        }
        // Dropping `removed.webview` releases WebView2 resources immediately.
        drop(removed.webview);

        if self.active_id == Some(id) {
            if self.tabs.is_empty() {
                self.active_id = None;
            } else {
                let next_idx = idx.min(self.tabs.len() - 1);
                let next_id = self.tabs[next_idx].id;
                self.set_active(next_id);
            }
        }
        self.active_id
    }

    /// Put all inactive tabs to sleep ("Padamkan tab lain") to reclaim RAM.
    pub fn sleep_other_tabs(&mut self) -> usize {
        let active = self.active_id;
        let mut count = 0;
        for tab in &mut self.tabs {
            if Some(tab.id) != active && !tab.sleeping && tab.webview.is_some() {
                tab.webview = None;
                tab.sleeping = true;
                count += 1;
            }
        }
        count
    }

    /// Auto-sleep inactive tabs older than `sleep_secs` and burn expired Ember tabs.
    /// Returns `(slept_count, burned_ids)`.
    pub fn tick_lifecycle(&mut self, sleep_secs: u64) -> (usize, Vec<TabId>) {
        let now = Instant::now();
        let active = self.active_id;
        let mut slept = 0;
        let mut expired_ember = Vec::new();

        for tab in &mut self.tabs {
            if let Some(burn_at) = tab.burn_at {
                if now >= burn_at {
                    expired_ember.push(tab.id);
                    continue;
                }
            }
            if sleep_secs > 0
                && Some(tab.id) != active
                && !tab.sleeping
                && tab.webview.is_some()
                && now.duration_since(tab.last_active).as_secs() >= sleep_secs
            {
                tab.webview = None;
                tab.sleeping = true;
                slept += 1;
            }
        }

        for id in &expired_ember {
            self.close_tab(*id);
        }

        (slept, expired_ember)
    }

    pub fn cycle_next_tab(&mut self) -> Option<TabId> {
        if self.tabs.len() < 2 {
            return self.active_id;
        }
        let cur_idx = self
            .active_id
            .and_then(|id| self.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let next_idx = (cur_idx + 1) % self.tabs.len();
        let next_id = self.tabs[next_idx].id;
        self.set_active(next_id);
        Some(next_id)
    }

    pub fn snapshot_info(&self) -> Vec<TabInfo> {
        let now = Instant::now();
        self.tabs
            .iter()
            .map(|t| TabInfo {
                id: t.id,
                url: t.url.clone(),
                title: t.title.clone(),
                pinned: t.pinned,
                muted: t.muted,
                group: t.group,
                ember: t.ember,
                burn_remaining_secs: t
                    .burn_at
                    .map(|b| b.saturating_duration_since(now).as_secs()),
                sleeping: t.sleeping,
                active: Some(t.id) == self.active_id,
                zoom: t.zoom,
            })
            .collect()
    }

    pub fn to_session(&self) -> Session {
        let tabs: Vec<SavedTab> = self
            .tabs
            .iter()
            .filter(|t| !t.ember)
            .map(|t| SavedTab {
                url: t.url.clone(),
                title: t.title.clone(),
                pinned: t.pinned,
                group: t.group,
            })
            .collect();
        let active = self
            .active_id
            .and_then(|id| {
                self.tabs
                    .iter()
                    .filter(|t| !t.ember)
                    .position(|t| t.id == id)
            })
            .unwrap_or(0);
        Session {
            tabs,
            active,
            groups: self.groups.clone(),
        }
    }
}
