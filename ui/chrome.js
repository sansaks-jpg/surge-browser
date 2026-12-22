(function () {
  function send(payload) {
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  const $ = (id) => document.getElementById(id);

  // Navigation buttons
  $('btn-back').onclick = () => send({ cmd: 'back' });
  $('btn-forward').onclick = () => send({ cmd: 'forward' });
  $('btn-reload').onclick = () => send({ cmd: 'reload' });
  $('btn-home').onclick = () => send({ cmd: 'navigate', input: 'surge://home' });
  $('btn-new-tab').onclick = () => send({ cmd: 'new_tab' });
  $('btn-new-ember').onclick = () => send({ cmd: 'new_tab', ember: true });
  $('btn-side-new').onclick = () => send({ cmd: 'new_tab' });
  $('btn-side-ember').onclick = () => send({ cmd: 'new_tab', ember: true });
  $('btn-bookmark').onclick = () => send({ cmd: 'toggle_bookmark' });
  $('btn-side-tabs').onclick = () => send({ cmd: 'toggle_side_tabs' });
  $('btn-adblock').onclick = () => send({ cmd: 'toggle_adblock' });
  $('btn-sleep').onclick = () => send({ cmd: 'sleep_others' });
  $('btn-pip').onclick = () => send({ cmd: 'pip' });
  $('btn-theme').onclick = () => send({ cmd: 'toggle_theme' });
  $('btn-settings').onclick = () => send({ cmd: 'navigate', input: 'surge://settings' });

  document.querySelectorAll('.foot-btn').forEach((btn) => {
    btn.onclick = () => send({ cmd: 'navigate', input: btn.dataset.nav });
  });

  // Select all URL text on single click when omnibox is not yet focused (Chrome behavior)
  $('omnibox').addEventListener('focus', function () {
    setTimeout(() => this.select(), 0);
  });

  $('omnibox-form').onsubmit = (e) => {
    e.preventDefault();
    const val = $('omnibox').value.trim();
    if (val) {
      send({ cmd: 'navigate', input: val });
      $('omnibox').blur();
    }
  };

  // Chrome-compatible shortcuts when Chrome UI has focus.
  // Explicitly leaves Ctrl+A / C / V / X / Z / Y native inside #omnibox.
  window.addEventListener('keydown', (e) => {
    const ctrl = e.ctrlKey || e.metaKey;
    const key = (e.key || '').toLowerCase();

    if (ctrl && !e.shiftKey && !e.altKey && ['a', 'c', 'v', 'x', 'z', 'y'].includes(key)) {
      return;
    }

    if (ctrl && e.shiftKey && key === 'e') {
      e.preventDefault();
      send({ cmd: 'new_tab', ember: true });
    } else if (ctrl && e.shiftKey && key === 't') {
      e.preventDefault();
      send({ cmd: 'reopen_closed' });
    } else if (ctrl && e.shiftKey && key === 'i') {
      e.preventDefault();
      send({ cmd: 'open_dev_tools' });
    } else if (ctrl && !e.shiftKey && key === 't') {
      e.preventDefault();
      send({ cmd: 'new_tab' });
    } else if (ctrl && !e.shiftKey && key === 'w') {
      e.preventDefault();
      send({ cmd: 'close_active_tab' });
    } else if (ctrl && !e.shiftKey && key === 'l') {
      e.preventDefault();
      $('omnibox').focus();
      $('omnibox').select();
    } else if (ctrl && !e.shiftKey && key === 'd') {
      e.preventDefault();
      send({ cmd: 'toggle_bookmark' });
    } else if (ctrl && !e.shiftKey && key === 'h') {
      e.preventDefault();
      send({ cmd: 'navigate', input: 'surge://history' });
    } else if (ctrl && !e.shiftKey && key === 'j') {
      e.preventDefault();
      send({ cmd: 'navigate', input: 'surge://downloads' });
    } else if (ctrl && key === 'tab') {
      e.preventDefault();
      send({ cmd: 'cycle_tab', reverse: !!e.shiftKey });
    } else if (ctrl && !e.shiftKey && key >= '1' && key <= '9') {
      e.preventDefault();
      send({ cmd: 'switch_tab_index', index: parseInt(key, 10) - 1 });
    } else if (ctrl && (key === '=' || key === '+')) {
      e.preventDefault();
      send({ cmd: 'zoom', delta: 0.1 });
    } else if (ctrl && key === '-') {
      e.preventDefault();
      send({ cmd: 'zoom', delta: -0.1 });
    } else if (ctrl && key === '0') {
      e.preventDefault();
      send({ cmd: 'zoom', delta: 0.0 });
    } else if (e.altKey && key === 'home') {
      e.preventDefault();
      send({ cmd: 'navigate', input: 'surge://home' });
    } else if (e.key === 'F5' || (ctrl && key === 'r')) {
      e.preventDefault();
      send({ cmd: 'reload' });
    } else if (e.key === 'F11') {
      e.preventDefault();
      send({ cmd: 'toggle_fullscreen' });
    } else if (e.key === 'F12') {
      e.preventDefault();
      send({ cmd: 'open_dev_tools' });
    }
  });

  function renderTabs(container, tabs) {
    container.innerHTML = '';
    for (const t of tabs) {
      const el = document.createElement('div');
      el.className = 'tab' + (t.active ? ' active' : '') + (t.sleeping ? ' sleeping' : '') + (t.ember ? ' ember' : '');
      el.onclick = () => send({ cmd: 'switch_tab', id: t.id });

      // Middle-click to close tab (standard Chrome behavior)
      el.onauxclick = (ev) => {
        if (ev.button === 1) {
          ev.preventDefault();
          send({ cmd: 'close_tab', id: t.id });
        }
      };

      const label = document.createElement('span');
      label.className = 'tab-title';
      const prefix = t.ember ? '🔥 ' : (t.sleeping ? '💤 ' : '');
      label.textContent = prefix + (t.title || t.url || 'Tab baru');
      el.appendChild(label);

      const close = document.createElement('button');
      close.className = 'tab-close';
      close.textContent = '×';
      close.onclick = (ev) => {
        ev.stopPropagation();
        send({ cmd: 'close_tab', id: t.id });
      };
      el.appendChild(close);
      container.appendChild(el);
    }
  }

  window.__surgeUpdate = function (state) {
    document.body.classList.toggle('light', state.settings.mode === 'light');
    document.body.classList.toggle('dark', state.settings.mode !== 'light');
    document.body.classList.toggle('has-bookmarks', !!state.settings.bookmark_bar);
    if (state.settings.accent) {
      document.documentElement.style.setProperty('--accent', state.settings.accent);
    }

    const side = !!state.settings.side_tabs;
    $('tab-strip').classList.toggle('hidden', side);
    $('sidebar').classList.toggle('hidden', !side);
    $('bookmark-bar').classList.toggle('hidden', !state.settings.bookmark_bar);

    renderTabs(side ? $('tabs-side') : $('tabs-top'), state.tabs || []);

    if (document.activeElement !== $('omnibox')) {
      $('omnibox').value = state.active_url || '';
    }
    const star = $('btn-bookmark');
    star.classList.toggle('active', !!state.is_bookmarked);
    star.innerHTML = state.is_bookmarked ? '&#9733;' : '&#9734;';

    $('blocked-num').textContent = String(state.blocked_count || 0);
    $('btn-adblock').classList.toggle('off', !state.settings.adblock);
    $('mem-mb').textContent = String(state.app_mem_mb || 0);

    const bmBar = $('bookmark-bar');
    bmBar.innerHTML = '';
    for (const bm of (state.bookmarks || []).slice(0, 20)) {
      const btn = document.createElement('button');
      btn.className = 'bm-item';
      btn.textContent = bm.title || bm.url;
      btn.title = bm.url;
      btn.onclick = () => send({ cmd: 'navigate', input: bm.url });
      bmBar.appendChild(btn);
    }
  };

  send({ cmd: 'ready' });
})();
