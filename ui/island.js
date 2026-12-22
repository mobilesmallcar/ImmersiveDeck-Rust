(function () {
  // Top-level document only: prevents iframes from mounting nested menus or corrupting history
  if (window !== window.top) return;
  if (window.__IMDECK_ISLAND_INSTALLED__) return;
  window.__IMDECK_ISLAND_INSTALLED__ = true;

  let recentList = [];
  let renderRecentFn = null;
  let isIncognito = false;
  let applyIncognitoUiFn = null;

  function post(type, payload) {
    try {
      window.ipc.postMessage(JSON.stringify(Object.assign({ type: type }, payload || {})));
    } catch (_) {}
  }

  function pauseAllMedia() {
    try {
      document.querySelectorAll('video, audio').forEach(function (el) {
        try { el.pause(); } catch (_) {}
      });
    } catch (_) {}
  }
  window.__imdeckPauseMedia = pauseAllMedia;
  window.__imdeckSetRecent = function (list) {
    recentList = Array.isArray(list) ? list : [];
    if (renderRecentFn) renderRecentFn();
  };
  window.__imdeckSetIncognito = function (flag) {
    isIncognito = !!flag;
    if (applyIncognitoUiFn) applyIncognitoUiFn();
    if (renderRecentFn) renderRecentFn();
  };

  function makeEl(tag, cls, text, title) {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text !== undefined) el.textContent = text;
    if (title) el.title = title;
    return el;
  }

  function installUI() {
    if (!document.documentElement) return;
    if (document.getElementById('__imdeck_island_host')) return;

    const host = document.createElement('div');
    host.id = '__imdeck_island_host';
    host.style.cssText = 'position:fixed;top:0;left:0;right:0;height:0;z-index:2147483647;pointer-events:none;';
    const shadow = host.attachShadow({ mode: 'closed' });

    const style = document.createElement('style');
    style.textContent = `
      .trigger {
        position: fixed; top: 0; left: 12%; right: 12%; height: 14px;
        pointer-events: auto; z-index: 2147483646;
        display: flex; justify-content: center; align-items: flex-start;
      }
      .grip {
        margin-top: 3px; width: 54px; height: 4px; border-radius: 999px;
        background: rgba(255, 255, 255, 0.28);
        box-shadow: 0 2px 10px rgba(0, 0, 0, 0.45);
        transition: opacity 0.25s ease, width 0.25s ease, background 0.25s ease;
      }
      .trigger:hover .grip {
        width: 78px; background: rgba(255, 255, 255, 0.65);
      }
      .arc-wrap {
        position: fixed; top: 0; left: 50%;
        transform: translate(-50%, -110%) scale(0.95);
        opacity: 0; pointer-events: none;
        transition: transform 0.34s cubic-bezier(.22,1,.36,1), opacity 0.26s ease;
        z-index: 2147483647;
        display: flex; flex-direction: column; align-items: center;
        font-family: "Segoe UI Variable Display", "PingFang SC", "Microsoft YaHei UI", system-ui, sans-serif;
      }
      .arc-wrap.visible {
        transform: translate(-50%, 0) scale(1);
        opacity: 1;
        pointer-events: auto;
      }
      /* Curved translucent Arc Dock hanging seamlessly from top edge */
      .arc-dock {
        display: flex; align-items: center; gap: 8px;
        padding: 10px 26px 14px;
        background: linear-gradient(180deg, rgba(16, 20, 32, 0.92) 0%, rgba(12, 15, 24, 0.84) 100%);
        backdrop-filter: blur(28px) saturate(175%);
        -webkit-backdrop-filter: blur(28px) saturate(175%);
        border: 1px solid rgba(255, 255, 255, 0.18);
        border-top: none;
        border-radius: 0 0 42px 42px;
        box-shadow: 0 22px 58px rgba(0, 0, 0, 0.68), inset 0 -1px 0 rgba(255, 255, 255, 0.22);
        color: #f4f7ff;
        user-select: none;
      }
      button {
        border: none; outline: none; cursor: pointer;
        border-radius: 999px; font-size: 13px; font-weight: 620;
        transition: background 0.18s ease, transform 0.16s ease, box-shadow 0.18s ease;
        display: inline-flex; align-items: center; gap: 6px;
        white-space: nowrap;
      }
      button:active { transform: scale(0.95); }
      .btn-home {
        background: #ffffff; color: #090c14; padding: 8px 16px; font-weight: 740;
        box-shadow: 0 6px 18px rgba(255,255,255,0.22);
      }
      .btn-home:hover { background: #e8efff; transform: translateY(-1px); }
      .btn-pill {
        background: rgba(255,255,255,0.1); color: rgba(255,255,255,0.94);
        padding: 8px 14px;
      }
      .btn-pill:hover, .btn-pill.active {
        background: rgba(255,255,255,0.22); color: #fff;
      }
      .btn-icon {
        background: rgba(255,255,255,0.09); color: #fff;
        width: 34px; height: 34px; justify-content: center; font-size: 15px;
      }
      .btn-icon:hover { background: rgba(255,255,255,0.22); }
      .sep { width: 1px; height: 18px; background: rgba(255,255,255,0.16); margin: 0 2px; }
      .page-title {
        max-width: 170px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
        font-size: 12px; color: rgba(255,255,255,0.68); padding: 0 4px;
      }
      .omnibox {
        width: 240px; padding: 7px 14px; border-radius: 999px;
        background: rgba(255,255,255,0.1); border: 1px solid rgba(255,255,255,0.18);
        color: #fff; font-size: 12.5px; outline: none;
        transition: width 0.22s ease, background 0.18s ease, border-color 0.18s ease;
      }
      .omnibox:focus {
        width: 340px; background: rgba(255,255,255,0.16); border-color: rgba(154,192,255,0.8);
      }
      .omnibox::placeholder { color: rgba(255,255,255,0.52); }
      /* Recent History Popover under the Arc */
      .recent-panel {
        margin-top: 10px;
        width: 440px; max-width: 90vw; max-height: 340px;
        overflow-y: auto;
        background: rgba(14, 18, 29, 0.92);
        backdrop-filter: blur(28px) saturate(165%);
        -webkit-backdrop-filter: blur(28px) saturate(165%);
        border: 1px solid rgba(255, 255, 255, 0.18);
        border-radius: 22px;
        padding: 12px;
        box-shadow: 0 26px 64px rgba(0, 0, 0, 0.72);
        display: none; flex-direction: column; gap: 6px;
        color: #f4f7ff;
      }
      .recent-panel.open { display: flex; }
      .recent-hdr {
        font-size: 12px; font-weight: 700; color: rgba(255,255,255,0.58);
        padding: 4px 10px 6px; display: flex; justify-content: space-between;
      }
      .recent-item {
        display: flex; flex-direction: column; gap: 2px;
        padding: 9px 12px; border-radius: 13px; cursor: pointer;
        background: rgba(255,255,255,0.045);
        border: 1px solid transparent;
        transition: background 0.16s ease, border-color 0.16s ease;
        text-align: left;
      }
      .recent-item:hover {
        background: rgba(255,255,255,0.14);
        border-color: rgba(255,255,255,0.22);
      }
      .recent-title {
        font-size: 13px; font-weight: 650; color: #fff;
        white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
      }
      .arc-dock.incognito {
        background: linear-gradient(180deg, rgba(28, 16, 46, 0.94) 0%, rgba(16, 11, 28, 0.88) 100%);
        border-color: rgba(192, 132, 252, 0.42);
        box-shadow: 0 22px 58px rgba(10, 4, 24, 0.78), 0 0 24px rgba(168, 85, 247, 0.24), inset 0 -1px 0 rgba(216, 180, 254, 0.3);
      }
      .grip.incognito {
        background: rgba(192, 132, 252, 0.65);
        box-shadow: 0 2px 12px rgba(168, 85, 247, 0.55);
      }
      .incog-badge {
        display: none; align-items: center; gap: 5px;
        padding: 5px 11px; border-radius: 999px; font-size: 12px; font-weight: 700;
        background: rgba(168, 85, 247, 0.26); color: #e9d5ff;
        border: 1px solid rgba(192, 132, 252, 0.5);
        white-space: nowrap;
      }
      .incog-badge.show { display: inline-flex; }
      .recent-url {
        font-size: 11px; color: rgba(255,255,255,0.55);
        white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
      }
    `;

    // Pure DOM construction (zero innerHTML -> 100% Trusted Types CSP compliant on YouTube)
    const trigger = makeEl('div', 'trigger');
    const grip = makeEl('div', 'grip');
    trigger.appendChild(grip);

    const wrap = makeEl('div', 'arc-wrap');
    const dock = makeEl('div', 'arc-dock');

    const btnHome = makeEl('button', 'btn-home', '⌂ 返回大厅', '返回主大厅 (Alt+H / Alt+Backspace)');
    const incogBadge = makeEl('span', 'incog-badge', '🕶 无痕模式', '当前为独立内存无痕窗口：不留浏览历史、Cookie 与缓存，关闭即销毁');
    const btnBack = makeEl('button', 'btn-pill', '← 返回上一级', '网页后退 / 返回上一级 (Alt+←)');
    const btnFwd = makeEl('button', 'btn-icon', '›', '前进');
    const btnReload = makeEl('button', 'btn-icon', '↻', '刷新');
    const sep1 = makeEl('div', 'sep');
    const btnRecent = makeEl('button', 'btn-pill', '🕒 最近浏览', '打开最近浏览记录');
    const omnibox = makeEl('input', 'omnibox');
    omnibox.type = 'text';
    omnibox.placeholder = '输入网址或搜索词回车直达...';
    const titleEl = makeEl('span', 'page-title', '');
    const sep2 = makeEl('div', 'sep');
    const btnEdgeApp = makeEl('button', 'btn-pill', '🎬 Edge 4K影院', '用独立 Microsoft Edge 无边框窗口打开（原生 PlayReady 4K/3DMAX 硬件解码）');
    const btnExt = makeEl('button', 'btn-pill', '↗ 外部', '用默认浏览器打开');
    const btnClose = makeEl('button', 'btn-pill', '✕ 关闭', '关闭此内置网页窗口并释放显存');
    btnClose.style.color = '#ff9aa8';

    dock.append(btnHome, incogBadge, btnBack, btnFwd, btnReload, sep1, omnibox, btnRecent, sep2, btnEdgeApp, btnExt, btnClose);

    applyIncognitoUiFn = function () {
      dock.classList.toggle('incognito', isIncognito);
      grip.classList.toggle('incognito', isIncognito);
      incogBadge.classList.toggle('show', isIncognito);
      omnibox.placeholder = isIncognito ? '🕶 无痕搜索或输入网址回车直达（不留痕）...' : '输入网址或搜索词回车直达...';
      btnRecent.textContent = isIncognito ? '🕶 无痕说明' : '🕒 最近浏览';
      btnEdgeApp.textContent = isIncognito ? '🕶 无痕 Edge' : '🎬 Edge 4K影院';
    };
    applyIncognitoUiFn();

    omnibox.addEventListener('keydown', function (e) {
      e.stopPropagation();
      if (e.key === 'Enter') {
        const raw = omnibox.value.trim();
        if (!raw) return;
        const isUrl = /^https?:\/\//i.test(raw) || /^[a-z0-9-]+(\.[a-z]{2,})(\/.*)?$/i.test(raw);
        const dest = isUrl
          ? (/^https?:\/\//i.test(raw) ? raw : 'https://' + raw)
          : 'https://www.bing.com/search?q=' + encodeURIComponent(raw);
        omnibox.blur();
        post('web_open_recent', { url: dest });
      } else if (e.key === 'Escape') {
        omnibox.blur();
      }
    });

    const recentPanel = makeEl('div', 'recent-panel');
    wrap.append(dock, recentPanel);
    shadow.append(style, trigger, wrap);
    document.documentElement.appendChild(host);

    renderRecentFn = function () {
      while (recentPanel.firstChild) recentPanel.removeChild(recentPanel.firstChild);
      if (isIncognito) {
        const hdr = makeEl('div', 'recent-hdr');
        hdr.appendChild(makeEl('span', '', '🕶 无痕浏览保护已开启'));
        hdr.appendChild(makeEl('span', '', '关闭即销毁'));
        recentPanel.appendChild(hdr);
        const note = makeEl('div', 'recent-url', '本窗口使用独立内存无痕会话：不会记录浏览足迹、Cookie、登录态或本地缓存，关窗后痕迹自动清空。');
        note.style.whiteSpace = 'normal';
        note.style.lineHeight = '1.55';
        note.style.padding = '6px 10px 8px';
        recentPanel.appendChild(note);
        return;
      }
      const hdr = makeEl('div', 'recent-hdr');
      hdr.appendChild(makeEl('span', '', '最近浏览记录'));
      hdr.appendChild(makeEl('span', '', '点击直达'));
      recentPanel.appendChild(hdr);

      if (!recentList || recentList.length === 0) {
        recentPanel.appendChild(makeEl('div', 'recent-url', '暂无最近浏览记录'));
        return;
      }
      recentList.forEach(function (entry) {
        const row = makeEl('div', 'recent-item');
        row.appendChild(makeEl('div', 'recent-title', entry.title || entry.url));
        row.appendChild(makeEl('div', 'recent-url', entry.url));
        row.addEventListener('click', function () {
          recentPanel.classList.remove('open');
          btnRecent.classList.remove('active');
          post('web_open_recent', { url: entry.url });
        });
        recentPanel.appendChild(row);
      });
    };

    function syncFullscreenMount() {
      try {
        const target = document.fullscreenElement || document.documentElement;
        if (target && host.parentNode !== target) {
          target.appendChild(host);
        }
      } catch (_) {}
    }
    document.addEventListener('fullscreenchange', syncFullscreenMount);

    let hoverTimer = null;
    let hideTimer = null;

    function showArc() {
      clearTimeout(hideTimer);
      syncFullscreenMount();
      titleEl.textContent = document.title || location.hostname || '沉浸浏览';
      if (document.activeElement !== omnibox) {
        omnibox.value = location.href || '';
      }
      wrap.classList.add('visible');
      grip.style.opacity = '0';
    }
    function scheduleHide(delay) {
      if (document.activeElement === omnibox) return;
      clearTimeout(hoverTimer);
      clearTimeout(hideTimer);
      hideTimer = setTimeout(function () {
        if (document.activeElement === omnibox) return;
        wrap.classList.remove('visible');
        recentPanel.classList.remove('open');
        btnRecent.classList.remove('active');
        grip.style.opacity = '1';
      }, delay || 360);
    }

    trigger.addEventListener('mouseenter', function () {
      clearTimeout(hideTimer);
      hoverTimer = setTimeout(showArc, 75);
    });
    trigger.addEventListener('mouseleave', function () {
      clearTimeout(hoverTimer);
      scheduleHide(420);
    });
    wrap.addEventListener('mouseenter', function () {
      clearTimeout(hideTimer);
    });
    wrap.addEventListener('mouseleave', function () {
      scheduleHide(320);
    });

    btnHome.addEventListener('click', function () {
      pauseAllMedia();
      post('return_home', { url: location.href });
    });
    btnBack.addEventListener('click', function () {
      if (history.length > 1) history.back();
      else { pauseAllMedia(); post('return_home', { url: location.href }); }
    });
    btnFwd.addEventListener('click', function () { history.forward(); });
    btnReload.addEventListener('click', function () { location.reload(); });
    btnRecent.addEventListener('click', function () {
      const opening = !recentPanel.classList.contains('open');
      recentPanel.classList.toggle('open', opening);
      btnRecent.classList.toggle('active', opening);
      if (opening) {
        post('request_recent');
        renderRecentFn();
      }
    });
    btnEdgeApp.addEventListener('click', function () {
      pauseAllMedia();
      post('open_in_edge_app', { url: location.href });
    });
    btnExt.addEventListener('click', function () {
      post('web_nav', { action: 'external', url: location.href });
    });
    btnClose.addEventListener('click', function () {
      pauseAllMedia();
      post('close_self', { url: location.href });
    });

    window.addEventListener('keydown', function (e) {
      // Never intercept plain Escape so Bilibili/iQIYI/Tencent/YouTube video fullscreen exits normally
      if (e.altKey && (e.key === 'Backspace' || e.key === 'h' || e.key === 'H')) {
        e.preventDefault();
        pauseAllMedia();
        post('return_home', { url: location.href });
      } else if (e.altKey && (e.key === 'm' || e.key === 'M')) {
        e.preventDefault();
        if (wrap.classList.contains('visible')) scheduleHide(10);
        else showArc();
      } else if (e.altKey && e.key === 'ArrowLeft') {
        if (history.length > 1) {
          e.preventDefault();
          history.back();
        } else {
          e.preventDefault();
          pauseAllMedia();
          post('return_home', { url: location.href });
        }
      }
    }, true);

    // Mouse thumb side buttons: Back (button 3) & Forward (button 4)
    window.addEventListener('mouseup', function (e) {
      if (e.button === 3) {
        if (history.length <= 1) {
          e.preventDefault();
          pauseAllMedia();
          post('return_home', { url: location.href });
        }
      } else if (e.button === 4) {
        // Native WebView2 handles history.forward(); ensure explicit fallback
        if (history.length > 1) {
          e.preventDefault();
          history.forward();
        }
      }
    }, true);

    let lastSentUrl = '';
    let lastSentTitle = '';
    function reportUrlAndTitle() {
      if (document.hidden) return;
      const curUrl = location.href || '';
      const curTitle = (document.title || '').trim();
      if (!curUrl || !/^https?:\/\//i.test(curUrl)) return;
      if (curUrl !== lastSentUrl || (curTitle && curTitle !== lastSentTitle)) {
        lastSentUrl = curUrl;
        lastSentTitle = curTitle;
        post('web_url_changed', { url: curUrl, title: curTitle });
      }
    }
    setInterval(reportUrlAndTitle, 1200);
    try {
      const titleNode = document.querySelector('title');
      if (titleNode && typeof MutationObserver !== 'undefined') {
        new MutationObserver(reportUrlAndTitle).observe(titleNode, { childList: true, subtree: true, characterData: true });
      }
    } catch (_) {}
    setTimeout(reportUrlAndTitle, 600);

    // Fetch existing recent history on mount
    post('request_recent');
  }

  function safeInstall() {
    try { installUI(); } catch (_) {}
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', safeInstall, { once: true });
  } else {
    safeInstall();
  }
  setTimeout(safeInstall, 500);
})();
