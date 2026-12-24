import { SpringDeck } from './deck.js';
import { createInterstellarSystem } from './interstellar_lock.js';

const state = {
  config: null,
  mediaBase: '',
  mediaToken: '',
  category: 'all',
  bookmarks: [],
  apps: [],
  videos: [],
  runningWindows: [],
  browserWindows: [],
  capabilities: [],
  hasApiKey: false,
  hasTtsApiKey: false,
  pendingPlan: null,
  copilotHistory: [],
  threadVisibleFrom: 0,
  threadHovering: false,
  voiceJobs: [],
  copilotThinking: false,
  isListening: false,
  isSpeaking: false,
  micLevel: 0,
  micTone: 0,
  micSmooth: 0,
  ttsLevel: 0,
  ttsTone: 0,
  ttsSmooth: 0,
  toneSmooth: 0,
  deckPaused: false,
  rightTab: 'stream', // 'stream' | 'powershell' | 'cmd'
  shellCwd: '',
  shellHistory: [],
  shellHistIdx: -1,
  lastDockSig: '',
  showFilteredInOverview: false,
  editingModeId: 'cinema',
  overviewSelectedIdx: 0,
  overviewFlatEntries: [],
  selectedBmUrls: new Set(),
  selectedAppPaths: new Set(),
  editingItemId: null,
  playingVideoIdx: -1,
};

function post(type, payload = {}) {
  try {
    window.ipc.postMessage(JSON.stringify({ type, ...payload }));
  } catch (e) {
    console.warn('IPC unavailable', type, payload);
  }
}

function mediaUrl(absPath) {
  if (!absPath) return '';
  if (absPath.startsWith('http://') || absPath.startsWith('https://')) return absPath;
  return `${state.mediaBase}/media?token=${encodeURIComponent(state.mediaToken)}&path=${encodeURIComponent(absPath)}`;
}

function showToast(msg) {
  const el = document.getElementById('toast');
  el.classList.remove('warm-whisper');
  el.textContent = msg;
  el.classList.add('show');
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => el.classList.remove('show'), 2600);
}

function showWarmWhisper(msg) {
  const clean = String(msg || '').trim();
  if (!clean) return;
  const el = document.getElementById('toast');
  el.classList.add('warm-whisper');
  el.textContent = `✦ ${clean}`;
  el.classList.add('show');
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => {
    el.classList.remove('show');
    setTimeout(() => el.classList.remove('warm-whisper'), 260);
  }, 3900);
}

function escapeHtml(s) {
  return String(s || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function kindLabel(kind) {
  if (kind === 'game') return '游戏';
  if (kind === 'web') return '无边框网页';
  if (kind === 'video_hub') return '本地影院';
  return '软件';
}

function ctaLabel(kind) {
  if (kind === 'game') return '开始游玩';
  if (kind === 'web') return '沉浸打开';
  if (kind === 'video_hub') return '打开影院';
  return '立即启动';
}

function brandGlyph(item) {
  const map = {
    bilibili: 'BILI',
    tencent: '腾讯',
    iqiyi: 'iQ',
    douyin: 'DY',
    youtube: 'YT',
    valorant: 'VAL',
    lol: 'LOL',
    deltaforce: 'DF',
    theater: '▶',
    steam: 'STM',
  };
  if (item.brand_key && map[item.brand_key]) return map[item.brand_key];
  return (item.title || 'APP').slice(0, 3).toUpperCase();
}

function brandBgClass(item) {
  if (item.brand_key) return `brand-${item.brand_key}`;
  return '';
}

function ambientOrbsFor(item) {
  const c = item?.accent_color || '#6366f1';
  const map = {
    bilibili: ['#fb7299', '#23ade5', '#7c4dff'],
    tencent: ['#ff8f1f', '#3b82f6', '#ffb74d'],
    iqiyi: ['#00cc4c', '#00897b', '#34d399'],
    douyin: ['#fe2c55', '#25f4ee', '#7c3aed'],
    youtube: ['#ff2434', '#991b1b', '#f97316'],
    valorant: ['#ff4655', '#5a1e38', '#ff8c66'],
    lol: ['#1fa2ff', '#c89b3c', '#0a5e8c'],
    deltaforce: ['#10b981', '#0ea5e9', '#1e3a5f'],
    theater: ['#7c6bff', '#38bdf8', '#c084fc'],
  };
  if (item?.brand_key && map[item.brand_key]) return map[item.brand_key];
  return [c, '#1e293b', '#38bdf8'];
}

// ==================== DECK INSTANCE ====================
const deck = new SpringDeck(
  document.getElementById('springTrack'),
  (item) => updateHero(item),
  (item) => activateItem(item)
);

function renderCardHtml(item) {
  const cover = item.cover_path ? mediaUrl(item.cover_path) : '';
  const icon = item.icon_path ? mediaUrl(item.icon_path) : '';
  const bcls = brandBgClass(item);
  const inlineBg = bcls ? '' : `style="background:linear-gradient(135deg, ${escapeHtml(item.accent_color || '#5b6ef5')}, #14192b 88%);"`;

  return `
    ${cover
      ? `<img class="card-bg-img" src="${escapeHtml(cover)}" decoding="async" alt="" onerror="if(!this.dataset.retried){this.dataset.retried='1';const u=this.src;setTimeout(()=>{this.src=u+(u.includes('?')?'&':'?')+'r='+Date.now();},120);}" />`
      : `<div class="card-bg-brand ${bcls}" ${inlineBg}></div>`}
    <div class="card-overlay"></div>
    ${!cover && icon ? `<img class="card-center-icon" src="${escapeHtml(icon)}" decoding="async" alt="" />` : ''}
    ${!cover && !icon ? `<div class="card-center-glyph">${escapeHtml(brandGlyph(item))}</div>` : ''}
    <div class="card-content">
      <div class="card-top-row">
        <span class="card-badge">${kindLabel(item.kind)}</span>
      </div>
      <div>
        <div class="card-title">${escapeHtml(item.title)}</div>
        <div class="card-sub">${escapeHtml(item.subtitle)}</div>
      </div>
    </div>
  `;
}

let lastHeroId = '';
function updateHero(item) {
  const info = document.getElementById('heroInfo');
  const bgImg = document.getElementById('bgMediaImg');
  const bgVid = document.getElementById('bgMediaVideo');
  const showcase = document.getElementById('heroShowcase');
  const showcaseImg = document.getElementById('showcaseImg');
  const showcaseIcon = document.getElementById('showcaseIcon');
  const showcaseGlyph = document.getElementById('showcaseGlyph');

  if (!item) {
    lastHeroId = '';
    clearTimeout(updateHero._bgT);
    bgVid.pause();
    bgVid.removeAttribute('src');
    bgVid.classList.remove('visible');
    bgImg.classList.remove('visible');
    showcase.classList.add('hidden-art');
    document.getElementById('heroChip').textContent = '空分类';
    document.getElementById('heroTitle').textContent = '该分类还没有内容';
    document.getElementById('heroSubtitle').textContent = '点击右上角「+ 导入 / 添加」即可添加游戏、网址或软件。';
    document.getElementById('btnLaunch').textContent = '+ 添加内容';
    return;
  }

  const [o1, o2, o3] = ambientOrbsFor(item);
  document.getElementById('bgGradient').style.background = `radial-gradient(circle at 74% 28%, ${o1}33 0%, #090b12 58%, #05060a 100%)`;
  document.getElementById('bgOrb1').style.background = o1;
  document.getElementById('bgOrb2').style.background = o2;
  document.getElementById('bgOrb3').style.background = o3;

  // Resolve effective wallpaper in priority order:
  // Active DesktopSpace independent wallpaper > Active ModeProfile wallpaper > Global wallpaper > Card background
  const effWp = resolveEffectiveWallpaper();
  const gWpPath = effWp.path;
  const gWpKind = effWp.kind;
  const bgWeb = document.getElementById('bgMediaWeb');
  if (gWpPath) {
    clearTimeout(updateHero._bgT);
    const effFallback = resolveEffectiveWallpaper();
    applyGlobalWallpaperBackdrop(gWpPath, gWpKind, effFallback.previewPath || '');
    showcase.classList.add('hidden-art');
  } else {
    if (bgWeb) {
      bgWeb.classList.remove('visible');
      bgWeb.classList.add('hidden');
      if (bgWeb.src) bgWeb.removeAttribute('src');
    }
    // Debounce heavy 4K background video/image decoding during rapid wheel/arrow card scrubbing
    clearTimeout(updateHero._bgT);
    const applyCardBackdrop = () => {
      const bgPath = item.bg_media_path || item.cover_path || '';
      const isVideo = /\.(mp4|webm)$/i.test(bgPath);
      if (bgPath && isVideo) {
        bgImg.classList.remove('visible');
        const url = mediaUrl(bgPath);
        if (bgVid.src !== url) bgVid.src = url;
        bgVid.muted = true;
        bgVid.classList.add('visible');
        if (!state.wpVideoHardPaused) bgVid.play().catch(() => {});
        showcase.classList.add('hidden-art');
      } else if (bgPath) {
        bgVid.pause();
        bgVid.classList.remove('visible');
        const url = mediaUrl(bgPath);
        if (bgImg.src !== url) {
          bgImg.dataset.retried = '';
          bgImg.onerror = () => {
            if (!bgImg.dataset.retried) {
              bgImg.dataset.retried = '1';
              setTimeout(() => {
                bgImg.src = url + (url.includes('?') ? '&' : '?') + 'r=' + Date.now();
              }, 120);
            }
          };
          bgImg.src = url;
        }
        bgImg.classList.add('visible');
        showcase.classList.add('hidden-art');
      } else {
        bgVid.pause();
        bgVid.classList.remove('visible');
        bgImg.classList.remove('visible');
        showcase.classList.remove('hidden-art');
        showcase.style.background = `linear-gradient(135deg, ${o1}38, rgba(12,15,24,0.72))`;
        document.getElementById('showcaseBadge').textContent = item.kind === 'web'
          ? '零边框沉浸 WebView'
          : item.kind === 'video_hub'
          ? '本地 4K 暗黑影院'
          : '一键直达启动';
        if (item.icon_path) {
          showcaseIcon.src = mediaUrl(item.icon_path);
          showcaseIcon.classList.remove('hidden');
          showcaseImg.classList.add('hidden');
          showcaseGlyph.classList.add('hidden');
        } else {
          showcaseIcon.classList.add('hidden');
          showcaseImg.classList.add('hidden');
          showcaseGlyph.textContent = brandGlyph(item);
          showcaseGlyph.classList.remove('hidden');
        }
      }
    };
    if (!lastHeroId) applyCardBackdrop();
    else updateHero._bgT = setTimeout(applyCardBackdrop, 120);
  }

  if (item.id !== lastHeroId) {
    lastHeroId = item.id;
    clearTimeout(updateHero._t);
    info.classList.add('swapping');
    updateHero._t = setTimeout(() => {
      document.getElementById('heroChip').textContent = kindLabel(item.kind) + (item.last_url ? ' · 可无缝续播' : '');
      document.getElementById('heroTitle').textContent = item.title;
      document.getElementById('heroSubtitle').textContent = item.subtitle || item.target;
      document.getElementById('btnLaunch').textContent = ctaLabel(item.kind);
      info.classList.remove('swapping');
    }, 115);
  }
}

function visibleItems() {
  if (!state.config) return [];
  return state.config.items.filter(i => !i.hidden && (state.category === 'all' || i.category_id === state.category));
}

function renderCategories() {
  if (!state.config) return;
  const bar = document.getElementById('catBar');
  const cats = [
    { id: 'all', name: '全部' },
    ...[...state.config.categories].filter(c => c.id !== 'ai').sort((a, b) => a.order - b.order),
  ];
  bar.innerHTML = cats.map(c =>
    `<div class="cat-pill ${state.category === c.id ? 'active' : ''}" data-cat="${escapeHtml(c.id)}">${escapeHtml(c.name)}</div>`
  ).join('');
  bar.querySelectorAll('.cat-pill').forEach(el => {
    el.addEventListener('click', () => selectCategory(el.dataset.cat));
  });

  // Also update manual modal category select
  const sel = document.getElementById('mCategory');
  sel.innerHTML = state.config.categories.map(c =>
    `<option value="${escapeHtml(c.id)}">${escapeHtml(c.name)}</option>`
  ).join('');
}

function selectCategory(catId, preserveId) {
  state.category = catId;
  const isAi = catId === 'ai';
  if (!isAi && document.activeElement?.closest?.('#aiCommandStage')) {
    document.activeElement.blur();
  }
  document.body.classList.toggle('ai-stage-active', isAi);
  const aiLbl = document.getElementById('btnAiStudioLabel');
  if (aiLbl) aiLbl.textContent = isAi ? '返回主页' : 'AI 工坊';
  renderCategories();
  const items = visibleItems();
  const catName = catId === 'all'
    ? '全部内容'
    : ((state.config?.categories || []).find(c => c.id === catId)?.name || catId);
  const countEl = document.getElementById('deckCountLabel');
  if (countEl) countEl.textContent = `${catName} · ${items.length} 项`;
  deck.setItems(items, renderCardHtml, preserveId);
  syncWallpaperHomeMode();
  if (isAi) {
    if (!state.rightTab || !state.aiStudioEnteredOnce) {
      state.aiStudioEnteredOnce = true;
      switchRightStageTab('gemini-text');
    } else {
      switchRightStageTab(state.rightTab);
    }
    renderAiStudioAppsStrip();
    post('gemini_studio_status');
    if (state.aiStageDirty) {
      state.aiStageDirty = false;
      renderTodos();
      if (state.turrets) renderTurretLiveDeck(state.turrets);
      if (state.selfDev) renderSelfDevPinned(state.selfDev);
    }
    window.__kickCyberKinetic?.();
    window.__kickCyberReactor?.();
    post('list_agy_sessions');
    post('refresh_turrets');
    const box = document.getElementById('hackerStreamBox');
    if (box && box.children.length < 2) {
      const t0 = (state.turrets || [])[0];
      pushHackerLine('AGY', t0?.cyber_line || '赛博斯作战矩阵上线 · 正在同步双端反重力炮塔实时战况...');
    }
  }
}

function syncSettingsUI() {
  const s = state.config.settings;
  const styleText = s.deck_style === 'arc' ? '弧形胶片转盘' : '横向叠层 Cover-Flow';
  const scrollText = s.scroll_mode === 'bounded' ? '有起点终点' : '无限循环';
  const modeEl = document.getElementById('deckModeTag');
  if (modeEl) modeEl.textContent = `${styleText} · ${scrollText}`;

  document.getElementById('segCoverFlow').classList.toggle('active', s.deck_style === 'coverflow');
  document.getElementById('segArc').classList.toggle('active', s.deck_style === 'arc');
  document.getElementById('segLoop').classList.toggle('active', s.scroll_mode === 'loop');
  document.getElementById('segBounded').classList.toggle('active', s.scroll_mode === 'bounded');
  document.getElementById('setHotkey').value = s.hotkey;
  document.getElementById('chkDesktopMode').checked = s.desktop_mode !== false;
  document.getElementById('chkSuppressGame').checked = !!s.suppress_hotkey_in_fullscreen_game;
  document.getElementById('chkAutoStart').checked = !!s.auto_start;
  const chkTb = document.getElementById('chkHideTaskbar');
  if (chkTb) chkTb.checked = s.hide_taskbar !== false;
  const chkWinS = document.getElementById('chkWinKeySearch');
  if (chkWinS) chkWinS.checked = s.win_key_deck_search !== false;
  const chkAltTab = document.getElementById('chkNativeAltTab');
  if (chkAltTab) chkAltTab.checked = s.native_alttab_enabled !== false;
  const elevOn = !!state.isElevated;
  const elevBtn = document.getElementById('btnToggleElevatedMode');
  if (elevBtn) {
    elevBtn.textContent = elevOn ? '🛡️ 最高权限运行中 (0x3000) · 点此退回' : '🛡️ 开启最高权限自启（适配无畏契约）';
    elevBtn.style.borderColor = elevOn ? 'rgba(52,211,153,0.72)' : '';
    elevBtn.style.background = elevOn ? 'rgba(16,185,129,0.20)' : '';
    elevBtn.style.color = elevOn ? '#d1fae5' : '';
  }
  const incogOn = !!s.browser_incognito_mode;
  const incogBtn = document.getElementById('btnToggleIncognitoHub');
  if (incogBtn) {
    incogBtn.textContent = incogOn ? '🕶 无痕浏览：开' : '🕶 无痕浏览：关';
    incogBtn.style.borderColor = incogOn ? 'rgba(192,132,252,0.72)' : '';
    incogBtn.style.background = incogOn ? 'rgba(168,85,247,0.22)' : '';
    incogBtn.style.color = incogOn ? '#f3e8ff' : '';
  }
  document.getElementById('hubIncognitoBadge')?.classList.toggle('hidden', !incogOn);

  const vf = document.getElementById('videoFoldersList');
  vf.innerHTML = (s.video_folders || []).map((f, idx) => `
    <div style="display:flex;justify-content:space-between;align-items:center;background:rgba(255,255,255,0.05);padding:7px 10px;border-radius:10px;">
      <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${escapeHtml(f)}</span>
      <button class="hud-btn" style="padding:3px 9px;font-size:11px;" data-rm-vf="${idx}">移除</button>
    </div>
  `).join('');
  vf.querySelectorAll('[data-rm-vf]').forEach(btn => {
    btn.addEventListener('click', () => {
      const idx = Number(btn.dataset.rmVf);
      const next = [...state.config.settings.video_folders];
      next.splice(idx, 1);
      saveSettingsPatch({ video_folders: next });
    });
  });

  deck.setConfig(s.deck_style, s.scroll_mode);
  renderModeStrips();
  renderWhitelistEditor();
  syncTopHudControls();
  syncCyberusServiceControls();
}

function syncCyberusServiceControls() {
  const s = state.config?.settings;
  if (!s) return;
  const al = s.ai?.always_listen_enabled !== false;
  const gp = s.ai?.auto_pause_listen_in_game !== false;
  const orb = s.orb_enabled !== false;
  const corner = s.orb_corner || 'bottom_right';

  const bAl = document.getElementById('btnToggleAlwaysListen');
  if (bAl) {
    bAl.textContent = al ? '🎙 常驻唤醒「赛博斯」：已开启' : '🎙 常驻唤醒「赛博斯」：已关闭';
    bAl.classList.toggle('accent', al);
  }
  const bGp = document.getElementById('btnToggleGamePauseListen');
  if (bGp) {
    bGp.textContent = gp ? '🎮 打游戏自动暂停监听：开' : '🎮 打游戏自动暂停监听：关';
    bGp.classList.toggle('accent', gp);
  }
  const bOrb = document.getElementById('btnToggleOrb');
  if (bOrb) {
    bOrb.textContent = orb ? '🔮 悬浮微球：已开启' : '🔮 悬浮微球：已关闭';
    bOrb.classList.toggle('accent', orb);
  }
  document.querySelectorAll('#orbCornerStrip [data-orb-corner]').forEach(p => {
    p.classList.toggle('active', p.dataset.orbCorner === corner);
  });

  const inpName = document.getElementById('prefAssistantName');
  const inpTitle = document.getElementById('prefUserTitle');
  const inpAlias = document.getElementById('prefWakeAliases');
  const posLbl = document.getElementById('prefHudPosLabel');
  if (inpName && document.activeElement !== inpName) inpName.value = s.ai?.assistant_name || '赛博斯';
  if (inpTitle && document.activeElement !== inpTitle) inpTitle.value = s.ai?.user_title || '指挥官';
  if (inpAlias && document.activeElement !== inpAlias) inpAlias.value = (s.ai?.wake_aliases || ['赛博斯', 'cyberus']).join(', ');
  if (posLbl) posLbl.textContent = `右上角浮层(距顶 ${s.hud_offset_y ?? 68}px · 距右 ${s.hud_offset_x ?? 24}px)：`;
}

document.getElementById('btnSaveUserPrefs')?.addEventListener('click', () => {
  const name = (document.getElementById('prefAssistantName')?.value || '').trim() || '赛博斯';
  const title = (document.getElementById('prefUserTitle')?.value || '').trim() || '指挥官';
  const rawAliases = (document.getElementById('prefWakeAliases')?.value || '')
    .split(/[,，、\s]+/)
    .map(x => x.trim())
    .filter(Boolean);
  if (!rawAliases.some(x => x.toLowerCase() === name.toLowerCase())) rawAliases.unshift(name);
  const ai = {
    ...(state.config?.settings?.ai || {}),
    assistant_name: name,
    user_title: title,
    wake_aliases: rawAliases,
  };
  saveSettingsPatch({ ai });
  showToast(`✓ 个人偏好已保存：助手「${name}」· 唤醒词 ${rawAliases.join(' / ')}`);
});

document.querySelectorAll('[data-nudge]').forEach(btn => {
  btn.addEventListener('click', () => {
    const [target, dx, dy, rst] = String(btn.dataset.nudge || '').split('|');
    post('nudge_overlay_pos', {
      target: target || 'hud',
      dx: Number(dx || 0),
      dy: Number(dy || 0),
      reset: rst === 'reset',
    });
  });
});

function renderAlarmsList(alarms) {
  state.alarms = Array.isArray(alarms) ? alarms : [];
  const box = document.getElementById('alarmsListBox');
  if (!box) return;
  const active = state.alarms.filter(a => !a.fired);
  if (active.length === 0) {
    box.innerHTML = `<span style="font-size:11.5px;color:var(--muted);">⏰ 暂无待响闹钟（直接喊「赛博斯，5分钟后定个闹钟」，响铃强制切音响/外放，说「好了/shut up/关闭」即停）</span>`;
    return;
  }
  box.innerHTML = active.map(a =>
    `<span class="wl-chip">⏰ ${escapeHtml(a.time_display)} · ${escapeHtml(a.label)}<button data-cancel-alarm="${escapeHtml(a.id)}" title="取消闹钟">×</button></span>`
  ).join('');
}

document.getElementById('btnToggleAlwaysListen')?.addEventListener('click', () => {
  const ai = { ...(state.config?.settings?.ai || {}) };
  ai.always_listen_enabled = !(ai.always_listen_enabled !== false);
  saveSettingsPatch({ ai });
  showToast(ai.always_listen_enabled ? '🎙 已开启常驻唤醒，直接喊「赛博斯」即可响应' : '已关闭常驻唤醒（按 Alt+V 仍可随时呼叫）');
});
document.getElementById('btnToggleGamePauseListen')?.addEventListener('click', () => {
  const ai = { ...(state.config?.settings?.ai || {}) };
  ai.auto_pause_listen_in_game = !(ai.auto_pause_listen_in_game !== false);
  saveSettingsPatch({ ai });
  showToast(ai.auto_pause_listen_in_game ? '🎮 打游戏时将自动静音避让语音唤醒' : '已关闭游戏自动避让');
});
document.getElementById('btnToggleOrb')?.addEventListener('click', () => {
  const cur = state.config?.settings?.orb_enabled !== false;
  saveSettingsPatch({ orb_enabled: !cur });
  showToast(!cur ? '🔮 赛博斯桌面自适应悬浮微球已开启' : '已隐藏赛博斯悬浮微球');
});
document.getElementById('orbCornerStrip')?.addEventListener('click', (e) => {
  const p = e.target.closest('[data-orb-corner]');
  if (!p) return;
  saveSettingsPatch({ orb_enabled: true, orb_corner: p.dataset.orbCorner });
  showToast(`🔮 悬浮微球已移动至${p.textContent.trim()}`);
});
document.getElementById('alarmsListBox')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-cancel-alarm]');
  if (b) post('cancel_alarm', { id: b.dataset.cancelAlarm });
});

function syncTopHudControls() {
  const s = state.config?.settings;
  if (!s) return;
  const enabled = s.top_hud_enabled !== false;
  const theme = s.top_hud_theme || 'auto';
  const btn = document.getElementById('btnToggleTopHud');
  if (btn) {
    btn.textContent = enabled ? '🛰️ 顶层悬浮：已开启' : '🛰️ 顶层悬浮：已关闭';
    btn.classList.toggle('accent', enabled);
  }
  document.querySelectorAll('#topHudThemeStrip [data-hud-theme]').forEach(p => {
    p.classList.toggle('active', p.dataset.hudTheme === theme);
  });
}

document.getElementById('btnToggleTopHud')?.addEventListener('click', () => {
  const cur = state.config?.settings?.top_hud_enabled !== false;
  saveSettingsPatch({ top_hud_enabled: !cur });
  showToast(!cur ? '🛰️ 已开启右上角顶层任务悬浮（游戏/视频上方可见）' : '已关闭右上角顶层任务悬浮');
});

document.getElementById('topHudThemeStrip')?.addEventListener('click', (e) => {
  const p = e.target.closest('[data-hud-theme]');
  if (!p) return;
  saveSettingsPatch({ top_hud_enabled: true, top_hud_theme: p.dataset.hudTheme });
  showToast(`已切换悬浮窗配色：${p.textContent.trim()}`);
});

function activeModeProfile() {
  const s = state.config?.settings;
  if (!s) return { id: 'all', name: '全部模式', icon: '🌐', allow_builtin_web: true, whitelist_processes: [] };
  const id = s.active_mode || 'all';
  return (s.mode_profiles || []).find(p => p.id === id) || { id: 'all', name: '全部模式', icon: '🌐', allow_builtin_web: true, whitelist_processes: [] };
}

function isProcessAllowed(procName, isBuiltinWeb) {
  const prof = activeModeProfile();
  if (!prof || prof.id === 'all') return true;
  if (isBuiltinWeb) return !!prof.allow_builtin_web;
  const lp = String(procName || '').trim().toLowerCase().replace(/\.exe$/i, '');
  return (prof.whitelist_processes || []).some(w => {
    const lw = String(w || '').trim().toLowerCase().replace(/\.exe$/i, '');
    return lw && (lp === lw || lp.includes(lw));
  });
}

function resolveEffectiveWallpaper() {
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const activeDesk = desks.find(d => d.id === s.active_desktop_id) || desks[0];
  if (activeDesk && activeDesk.wallpaper_path) {
    if (activeDesk.wallpaper_kind === 'scene') {
      if (activeDesk.wallpaper_preview_path) {
        return { path: activeDesk.wallpaper_preview_path, kind: 'image', previewPath: '' };
      }
    } else {
      return {
        path: activeDesk.wallpaper_path,
        kind: activeDesk.wallpaper_kind || '',
        previewPath: activeDesk.wallpaper_preview_path || '',
      };
    }
  }
  const activeMode = (s.mode_profiles || []).find(m => m.id === s.active_mode);
  if (activeMode && activeMode.wallpaper_path) {
    if (activeMode.wallpaper_kind === 'scene') {
      if (activeMode.wallpaper_preview_path) {
        return { path: activeMode.wallpaper_preview_path, kind: 'image', previewPath: '' };
      }
    } else {
      return {
        path: activeMode.wallpaper_path,
        kind: activeMode.wallpaper_kind || '',
        previewPath: activeMode.wallpaper_preview_path || '',
      };
    }
  }
  if (s.global_wallpaper_path) {
    return { path: s.global_wallpaper_path, kind: s.global_wallpaper_kind || '', previewPath: '' };
  }
  return { path: '', kind: '', previewPath: '' };
}

function renderModeStrips() {
  const profiles = state.config?.settings?.mode_profiles || [];
  const activeId = state.config?.settings?.active_mode || 'all';
  const html = profiles.map(p =>
    `<button class="mode-pill ${p.id === activeId ? 'active' : ''}" data-mode-id="${escapeHtml(p.id)}">${escapeHtml(p.icon)} ${escapeHtml(p.name)}</button>`
  ).join('');
  const homeStrip = document.getElementById('homeModeStrip');
  const ovStrip = document.getElementById('overviewModeStrip');
  if (homeStrip) homeStrip.innerHTML = html;
  if (ovStrip) ovStrip.innerHTML = html;
  renderHomeDesktopBar();
}

function renderHomeDesktopBar() {
  const bar = document.getElementById('homeDesktopBar');
  if (!bar) return;
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const activeId = s.active_desktop_id || desks[0]?.id || '';
  if (desks.length === 0) {
    bar.innerHTML = '';
    return;
  }
  bar.innerHTML = desks.map((d, idx) => `
    <button class="hd-pill ${d.id === activeId ? 'active' : ''}" data-home-desk="${escapeHtml(d.id)}" title="${idx < 3 ? `快捷键 Alt+${idx + 1}` : ''}">
      <span>${escapeHtml(d.icon || '🖥️')}</span>
      <span>${escapeHtml(d.name)}</span>
      ${idx < 3 ? `<kbd>${idx + 1}</kbd>` : ''}
    </button>
  `).join('');
}

let wpHomeSyncRafId = 0;
function scheduleWallpaperHomeSync() {
  if (wpHomeSyncRafId) return;
  wpHomeSyncRafId = requestAnimationFrame(() => {
    wpHomeSyncRafId = 0;
    syncWallpaperHomeMode();
  });
}

function syncWallpaperHomeMode() {
  const eff = resolveEffectiveWallpaper();
  const hasWp = !!eff.path;
  const useWpHome = hasWp && !state.forceDeckCardsView && state.category !== 'ai';
  document.body.classList.toggle('wallpaper-home-mode', useWpHome);

  // Guarantee independent DesktopSpace / Mode wallpaper ALWAYS updates immediately even when
  // SpringDeck.setItems fast-returns on an unchanged card list (e.g. switching Alt+1 / Alt+2 / Alt+3)!
  const wpSig = hasWp ? `${eff.kind || ''}|${eff.path}` : '';
  if (wpSig !== (state._appliedWpSig || '')) {
    if (hasWp) {
      applyGlobalWallpaperBackdrop(eff.path, eff.kind, eff.previewPath);
      document.getElementById('heroShowcase')?.classList.add('hidden-art');
    } else {
      state._appliedWpSig = '';
      updateHero(deck.focusedItem());
    }
  } else if (hasWp) {
    document.getElementById('heroShowcase')?.classList.add('hidden-art');
    const isVid = (eff.kind || '') === 'video' || /\.(mp4|webm|mov)$/i.test(eff.path);
    if (isVid) {
      const bgVid = document.getElementById('bgMediaVideo');
      const hasFrame = Boolean(bgVid) && bgVid.readyState >= 2 && (bgVid.videoWidth > 0 || bgVid.currentTime > 0);
      const isActivelyLoading = Boolean(bgVid)
        && !bgVid.error
        && !hasFrame
        && bgVid.networkState === 2;
      const needsHeal = !bgVid
        || Boolean(bgVid.error)
        || bgVid.preload !== 'auto'
        || (!bgVid.classList.contains('visible') && !isActivelyLoading)
        || (hasFrame && bgVid.paused && !state.wpVideoHardPaused && !state.deckPaused);
      if (needsHeal) {
        applyGlobalWallpaperBackdrop(eff.path, eff.kind, eff.previewPath);
      }
    }
  }

  const toggleBtn = document.getElementById('btnToggleHomeView');
  if (toggleBtn) {
    toggleBtn.classList.toggle('hidden', !hasWp);
    toggleBtn.textContent = useWpHome ? '✦' : '🖼️';
    toggleBtn.title = useWpHome ? '切换到应用大厅' : '返回壁纸首页';
  }
  if (useWpHome) {
    if (performance.now() >= (state.wpSwitchYieldUntil || 0)) {
      sampleWallpaperClockPalette();
    }
    renderWallpaperHomeClock();
    renderWallpaperHomeDock();
    renderWallpaperSideCards();
    renderWallpaperHomeResume();
  }
}

function getClockStyle() {
  const st = state.config?.settings?.clock_style || 'blend';
  return ['blend', 'editorial', 'flip', 'glass', 'analog', 'cyber', 'off'].includes(st) ? st : 'blend';
}

function getWpSideCardsMode() {
  if (state.config?.settings?.wp_side_cards_enabled === false) return 'off';
  const m = state.config?.settings?.wp_side_cards_mode || 'running';
  return ['running', 'hybrid', 'off'].includes(m) ? m : 'running';
}

function syncWpSideCardsModeButtons() {
  const m = getWpSideCardsMode();
  document.querySelectorAll('[data-sc-mode]').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.scMode === m);
  });
}

function setWpSideCardsMode(mode) {
  if (!['running', 'hybrid', 'off'].includes(mode)) return;
  saveSettingsPatch({
    wp_side_cards_mode: mode,
    wp_side_cards_enabled: mode !== 'off',
  });
  syncWpSideCardsModeButtons();
  renderWallpaperHomeDock();
  renderWallpaperSideCards(0);
}

function syncClockStyleButtons() {
  const st = getClockStyle();
  document.querySelectorAll('[data-clk-style]').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.clkStyle === st);
  });
  syncWpSideCardsModeButtons();
}

function setClockStyle(style) {
  if (!['blend', 'editorial', 'flip', 'glass', 'analog', 'cyber', 'off'].includes(style)) return;
  saveSettingsPatch({ clock_style: style });
  syncClockStyleButtons();
  if (style === 'blend') sampleWallpaperClockPalette();
  renderWallpaperHomeClock();
}

let wpClockSampleCvs = null;
const wpClockPaletteCache = new Map();

function applyCachedClockPaletteVars(pal) {
  const root = document.documentElement.style;
  root.setProperty('--wp-clk-tint', pal.tint);
  root.setProperty('--wp-clk-hi', pal.hi);
  root.setProperty('--wp-clk-lo', pal.lo);
  root.setProperty('--wp-clk-rim', pal.rim);
  root.setProperty('--wp-clk-glow', pal.glow);
}

function sampleWallpaperClockPalette(force = false) {
  if (state.deckPaused && !force) return;
  try {
    const vid = document.getElementById('bgMediaVideo');
    const img = document.getElementById('bgMediaImg');
    let src = null;
    let srcKey = '';
    if (vid && vid.classList.contains('visible')) {
      srcKey = vid.dataset.wpUrl || vid.currentSrc || vid.src || '';
      if (!force && srcKey && wpClockPaletteCache.has(srcKey)) {
        applyCachedClockPaletteVars(wpClockPaletteCache.get(srcKey));
        return;
      }
      if (vid.videoWidth > 0) src = vid;
    } else if (img && img.classList.contains('visible')) {
      srcKey = img.src || '';
      if (!force && srcKey && wpClockPaletteCache.has(srcKey)) {
        applyCachedClockPaletteVars(wpClockPaletteCache.get(srcKey));
        return;
      }
      if (img.naturalWidth > 0) src = img;
    }
    if (!src) return;
    if (!wpClockSampleCvs) {
      wpClockSampleCvs = document.createElement('canvas');
      wpClockSampleCvs.width = 24;
      wpClockSampleCvs.height = 14;
    }
    const ctx = wpClockSampleCvs.getContext('2d', { willReadFrequently: true });
    // Sample upper-center band right behind the clock!
    const sw = src.videoWidth || src.naturalWidth;
    const sh = src.videoHeight || src.naturalHeight;
    ctx.drawImage(src, sw * 0.25, sh * 0.08, sw * 0.5, sh * 0.28, 0, 0, 24, 14);
    const data = ctx.getImageData(0, 0, 24, 14).data;
    let r = 0, g = 0, b = 0, cnt = 0;
    for (let i = 0; i < data.length; i += 4) {
      r += data[i]; g += data[i + 1]; b += data[i + 2]; cnt++;
    }
    if (!cnt) return;
    r = Math.round(r / cnt); g = Math.round(g / cnt); b = Math.round(b / cnt);
    const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    // Blend sampled wallpaper hue gently toward luminous pearl (dark bg) or deep velvet ink (bright bg)
    const hr = Math.min(255, Math.round(r * 0.32 + 255 * 0.68));
    const hg = Math.min(255, Math.round(g * 0.32 + 255 * 0.68));
    const hb = Math.min(255, Math.round(b * 0.32 + 255 * 0.68));
    const lr = Math.min(255, Math.round(r * 0.55 + 255 * 0.45));
    const lg = Math.min(255, Math.round(g * 0.55 + 255 * 0.45));
    const lb = Math.min(255, Math.round(b * 0.55 + 255 * 0.45));
    const pal = {
      tint: lum > 0.68 ? `rgba(${Math.round(r*0.25)},${Math.round(g*0.25)},${Math.round(b*0.25)},0.58)` : `rgba(${hr},${hg},${hb},0.72)`,
      hi: lum > 0.72 ? `rgba(20,26,38,0.82)` : `rgba(${hr},${hg},${hb},0.88)`,
      lo: lum > 0.72 ? `rgba(20,26,38,0.34)` : `rgba(${lr},${lg},${lb},0.28)`,
      rim: lum > 0.72 ? `rgba(255,255,255,0.42)` : `rgba(${hr},${hg},${hb},0.36)`,
      glow: `rgba(${Math.round(r*0.35)},${Math.round(g*0.35)},${Math.round(b*0.35)},0.48)`,
    };
    if (srcKey) {
      if (wpClockPaletteCache.size > 24) wpClockPaletteCache.clear();
      wpClockPaletteCache.set(srcKey, pal);
    }
    applyCachedClockPaletteVars(pal);
  } catch (_) {}
}

function getWallpaperSideCardItems() {
  const modePref = getWpSideCardsMode();
  if (modePref === 'off') return [];
  const out = [];
  const usedKeys = new Set();
  const cfgItems = (state.config?.items || []).filter(i => !i.hidden);

  // Helper to match a running app with a curated cover image if available
  const findCoverForApp = (title, proc) => {
    const t = String(title || '').toLowerCase();
    const p = String(proc || '').toLowerCase().replace(/\.exe$/i, '');
    const hit = cfgItems.find(it => {
      const itTitle = String(it.title || '').toLowerCase();
      const itTarget = String(it.target || '').toLowerCase();
      return (p && (itTarget.includes(p) || itTitle.includes(p))) || (t && itTitle && t.includes(itTitle));
    });
    return hit ? (hit.cover_path || hit.bg_media_path || '') : '';
  };

  // 1. Live running built-in web windows FIRST (with live window preview!)
  (state.browserWindows || []).forEach(b => {
    const key = `bw-${b.win_id}`;
    usedKeys.add(key);
    out.push({
      kind: 'browser',
      key,
      win_id: b.win_id,
      title: b.title || '网页窗口',
      preview_url: state.overviewPreviews?.[`web-${b.win_id}`] || '',
      cover_path: findCoverForApp(b.title, ''),
      icon_path: '',
      isLive: true,
    });
  });

  // 2. Live running desktop apps FIRST (with live window preview!)
  const running = [...(state.runningWindows || [])].sort(
    (a, b) => (dockStableOrder.get(a.hwnd) || 0) - (dockStableOrder.get(b.hwnd) || 0)
  );
  running.forEach(w => {
    const stem = String(w.process_name || '').toLowerCase().replace(/\.exe$/i, '');
    const key = `hwnd-${w.hwnd}`;
    usedKeys.add(stem);
    usedKeys.add(String(w.title || '').toLowerCase());
    out.push({
      kind: 'running',
      key,
      hwnd: w.hwnd,
      title: w.title || stem || '应用',
      preview_url: state.overviewPreviews?.[`win-${w.hwnd}`] || '',
      cover_path: findCoverForApp(w.title, stem),
      icon_path: w.icon_path || '',
      isLive: true,
    });
  });

  // In default 'running' mode: ONLY show currently active/running apps (never mix unopened games!).
  if (modePref === 'running') return out;

  // In 'hybrid' mode: append curated games & media so boot (0 running apps) is never empty
  const mode = state.config?.settings?.active_mode || 'all';
  let orderedCfg = cfgItems;
  if (mode === 'gaming') {
    const games = cfgItems.filter(i => i.kind === 'game' || i.category_id === 'game');
    orderedCfg = [...games, ...cfgItems.filter(i => !games.includes(i))];
  } else if (mode === 'cinema') {
    const media = cfgItems.filter(i => i.kind === 'web' || i.kind === 'video_hub');
    orderedCfg = [...media, ...cfgItems.filter(i => !media.includes(i))];
  }
  orderedCfg.forEach(it => {
    const lt = String(it.title || '').toLowerCase();
    if (usedKeys.has(lt)) return;
    out.push({
      kind: 'item',
      key: `item-${it.id}`,
      item_id: it.id,
      title: it.title,
      preview_url: '',
      cover_path: it.cover_path || it.bg_media_path || '',
      icon_path: it.icon_path || '',
      isLive: false,
    });
  });
  return out;
}

const WP_SC_POS_CLASSES = ['pos-far-prev', 'pos-prev', 'pos-active', 'pos-next', 'pos-far-next'];

function setWpSideCardPos(el, pos) {
  WP_SC_POS_CLASSES.forEach(c => el.classList.remove(c));
  el.classList.add(pos);
  el.dataset.scPos = pos;
}

function buildWpSideCardElement(item) {
  const bgPath = item.cover_path || '';
  const isVid = /\.(mp4|webm)$/i.test(bgPath);
  const imgUrl = item.preview_url || (bgPath && !isVid ? mediaUrl(bgPath) : '');
  const icoUrl = item.icon_path ? mediaUrl(item.icon_path) : '';
  const el = document.createElement('div');
  el.className = 'wp-sc-card';
  el.dataset.scKey = item.key;
  el.dataset.scKind = item.kind;
  el.dataset.scImg = imgUrl;
  if (item.kind === 'running') el.dataset.scHwnd = String(item.hwnd);
  else if (item.kind === 'browser') el.dataset.scBw = String(item.win_id);
  else el.dataset.scId = item.item_id || '';
  el.innerHTML = `
    ${item.isLive ? '<span class="wp-sc-live-dot" title="运行中"></span>' : ''}
    ${imgUrl ? `<img class="wp-sc-bg" src="${escapeHtml(imgUrl)}" alt="" />` : (icoUrl ? `<img class="wp-sc-center-ico" src="${escapeHtml(icoUrl)}" alt="" />` : '')}
    <div class="wp-sc-scrim"></div>
    <div class="wp-sc-info">
      ${icoUrl && imgUrl ? `<img class="wp-sc-ico" src="${escapeHtml(icoUrl)}" alt="" />` : ''}
      <div class="wp-sc-title">${escapeHtml(item.title)}</div>
    </div>
  `;
  return el;
}

function renderWallpaperSideCards(scrollDir = 0) {
  const box = document.getElementById('wpSideCards');
  if (!box) return;
  const modePref = getWpSideCardsMode();
  const list = modePref === 'off' ? [] : getWallpaperSideCardItems();
  const visible = modePref !== 'off' && list.length > 0;
  box.classList.toggle('hidden', !visible);
  if (!visible) {
    box.innerHTML = '';
    return;
  }
  const n = list.length;
  if (typeof state.wpSideIdx !== 'number' || Number.isNaN(state.wpSideIdx)) state.wpSideIdx = 0;
  state.wpSideIdx = ((state.wpSideIdx % n) + n) % n;

  const at = (off) => {
    const idx = ((state.wpSideIdx + off) % n + n) % n;
    return { item: list[idx], idx };
  };
  const slots = [];
  if (n === 1) {
    slots.push({ ...at(0), pos: 'pos-active' });
  } else if (n === 2) {
    slots.push({ ...at(0), pos: 'pos-active' }, { ...at(1), pos: 'pos-next' });
  } else if (n === 3) {
    slots.push({ ...at(-1), pos: 'pos-prev' }, { ...at(0), pos: 'pos-active' }, { ...at(1), pos: 'pos-next' });
  } else if (n === 4) {
    slots.push(
      { ...at(-1), pos: 'pos-prev' },
      { ...at(0), pos: 'pos-active' },
      { ...at(1), pos: 'pos-next' },
      { ...at(2), pos: scrollDir >= 0 ? 'pos-far-next' : 'pos-far-prev' },
    );
  } else {
    slots.push(
      { ...at(-2), pos: 'pos-far-prev' },
      { ...at(-1), pos: 'pos-prev' },
      { ...at(0), pos: 'pos-active' },
      { ...at(1), pos: 'pos-next' },
      { ...at(2), pos: 'pos-far-next' },
    );
  }

  const slotMap = new Map(slots.map(s => [s.item.key, s]));
  const existingMap = new Map();
  Array.from(box.querySelectorAll('.wp-sc-card')).forEach(el => {
    const k = el.dataset.scKey;
    if (k && !existingMap.has(k)) {
      existingMap.set(k, el);
    } else {
      el.remove();
    }
  });

  // 1. Glide out any card leaving the 5-slot window
  existingMap.forEach((el, k) => {
    if (!slotMap.has(k)) {
      if (el._scLeaveTimer) clearTimeout(el._scLeaveTimer);
      if (scrollDir !== 0) {
        const exitPos = scrollDir > 0 ? 'pos-far-prev' : 'pos-far-next';
        setWpSideCardPos(el, exitPos);
        el._scLeaveTimer = setTimeout(() => { el.remove(); }, 380);
      } else {
        el.remove();
      }
    }
  });

  // 2. Keep existing DOM cards alive so CSS 3D transitions glide seamlessly!
  const newlyAdded = [];
  slots.forEach(({ item, idx, pos }) => {
    let el = existingMap.get(item.key);
    if (el) {
      if (el._scLeaveTimer) {
        clearTimeout(el._scLeaveTimer);
        el._scLeaveTimer = null;
      }
      el.dataset.scIdx = String(idx);
      const titleEl = el.querySelector('.wp-sc-title');
      if (titleEl && titleEl.textContent !== item.title) titleEl.textContent = item.title;
      const nextImg = item.preview_url || (item.cover_path && !/\.(mp4|webm)$/i.test(item.cover_path) ? mediaUrl(item.cover_path) : '');
      if (nextImg && el.dataset.scImg !== nextImg) {
        el.dataset.scImg = nextImg;
        let bg = el.querySelector('.wp-sc-bg');
        if (!bg) {
          el.querySelector('.wp-sc-center-ico')?.remove();
          bg = document.createElement('img');
          bg.className = 'wp-sc-bg';
          bg.alt = '';
          el.insertBefore(bg, el.firstChild);
        }
        bg.src = nextImg;
      }
      setWpSideCardPos(el, pos);
    } else {
      el = buildWpSideCardElement(item);
      el.dataset.scIdx = String(idx);
      if (scrollDir !== 0) {
        const spawnPos = scrollDir > 0 ? 'pos-far-next' : 'pos-far-prev';
        el.classList.add('no-anim');
        setWpSideCardPos(el, spawnPos);
        box.appendChild(el);
        newlyAdded.push({ el, pos });
      } else {
        el.classList.add('no-anim');
        setWpSideCardPos(el, pos);
        box.appendChild(el);
        newlyAdded.push({ el, pos });
      }
    }
  });

  if (newlyAdded.length > 0) {
    // Force one layout flush so newly spawned off-stage cards animate smoothly into their target slot!
    void box.offsetWidth;
    newlyAdded.forEach(({ el, pos }) => {
      el.classList.remove('no-anim');
      setWpSideCardPos(el, pos);
    });
  }
}

function renderWallpaperHomeClock() {
  const wrap = document.getElementById('wpHomeClock');
  const box = document.getElementById('wpClockRender');
  if (!wrap || !box) return;
  const st = getClockStyle();
  syncClockStyleButtons();
  wrap.classList.toggle('is-off', st === 'off');
  if (st === 'off') {
    if (box._lastClkSig !== 'off') {
      box._lastClkSig = 'off';
      box.innerHTML = '';
    }
    return;
  }

  const now = new Date();
  const hh = String(now.getHours()).padStart(2, '0');
  const mm = String(now.getMinutes()).padStart(2, '0');
  const ss = String(now.getSeconds()).padStart(2, '0');
  const daysCn = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
  const daysEn = ['SUNDAY', 'MONDAY', 'TUESDAY', 'WEDNESDAY', 'THURSDAY', 'FRIDAY', 'SATURDAY'];
  const monthsEn = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  const cnDate = `${now.getMonth() + 1}月${now.getDate()}日 ${daysCn[now.getDay()]}`;
  const enDate = `${daysEn[now.getDay()]} · ${monthsEn[now.getMonth()]} ${now.getDate()}`;
  const needsSeconds = st === 'flip' || st === 'analog' || st === 'cyber';
  const clkSig = `${st}|${hh}:${mm}${needsSeconds ? ':' + ss : ''}|${cnDate}`;
  if (box._lastClkSig === clkSig) return;
  box._lastClkSig = clkSig;

  if (st === 'blend') {
    box.innerHTML = `
      <div class="clk-blend-stage">
        <div class="clk-blend-time-base">${hh}:${mm}</div>
        <div class="clk-blend-time-ghost">${hh}:${mm}</div>
      </div>
      <div class="clk-blend-sub">${escapeHtml(enDate)}</div>
    `;
  } else if (st === 'flip') {
    box.innerHTML = `
      <div class="clk-flip-wrap">
        <div class="clk-flip-card"><span class="clk-flip-num">${hh}</span></div>
        <div class="clk-flip-card"><span class="clk-flip-num">${mm}</span><span class="clk-flip-sec">${ss}</span></div>
      </div>
      <div class="clk-flip-sub">${escapeHtml(cnDate)}</div>
    `;
  } else if (st === 'glass') {
    box.innerHTML = `
      <div class="clk-glass-time">${hh}:${mm}</div>
      <div class="clk-glass-sub">${escapeHtml(cnDate)}</div>
    `;
  } else if (st === 'analog') {
    const secDeg = now.getSeconds() * 6;
    const minDeg = now.getMinutes() * 6 + now.getSeconds() * 0.1;
    const hrDeg = ((now.getHours() % 12) + now.getMinutes() / 60) * 30;
    const ticks = Array.from({ length: 12 }, (_, i) => {
      const major = i % 3 === 0;
      return `<line x1="60" y1="${major ? 9 : 11}" x2="60" y2="${major ? 18 : 15}" stroke="rgba(255,255,255,${major ? 0.9 : 0.45})" stroke-width="${major ? 2.2 : 1.2}" stroke-linecap="round" transform="rotate(${i * 30} 60 60)"/>`;
    }).join('');
    box.innerHTML = `
      <svg class="clk-analog-dial" viewBox="0 0 120 120">
        ${ticks}
        <line x1="60" y1="64" x2="60" y2="32" stroke="#ffffff" stroke-width="3.2" stroke-linecap="round" transform="rotate(${hrDeg} 60 60)"/>
        <line x1="60" y1="66" x2="60" y2="21" stroke="rgba(241,245,249,0.92)" stroke-width="2.1" stroke-linecap="round" transform="rotate(${minDeg} 60 60)"/>
        <line x1="60" y1="70" x2="60" y2="17" stroke="#fb7185" stroke-width="1.3" stroke-linecap="round" transform="rotate(${secDeg} 60 60)"/>
        <circle cx="60" cy="60" r="3.4" fill="#ffffff"/>
        <circle cx="60" cy="60" r="1.5" fill="#fb7185"/>
      </svg>
      <div class="clk-flip-sub">${escapeHtml(cnDate)}</div>
    `;
  } else if (st === 'cyber') {
    box.innerHTML = `
      <div class="clk-cyber-box">
        <div class="clk-cyber-time">${hh}:${mm}<span class="clk-cyber-sec">:${ss}</span></div>
        <div class="clk-cyber-sub">${escapeHtml(daysEn[now.getDay()])} // ${monthsEn[now.getMonth()]} ${String(now.getDate()).padStart(2, '0')}</div>
      </div>
    `;
  } else {
    box.innerHTML = `
      <div class="clk-editorial-time">${hh}<span class="clk-editorial-colon">:</span>${mm}</div>
      <div class="clk-editorial-sub">${escapeHtml(enDate)}</div>
    `;
  }
}

function renderWallpaperHomeDock() {
  const dock = document.getElementById('wpHomeDock');
  if (!dock) return;
  const items = (state.config?.items || []).filter(i => !i.hidden);
  const mode = state.config?.settings?.active_mode || 'all';
  let picked = [];
  if (mode === 'gaming') {
    picked = [
      ...items.filter(i => i.kind === 'game' || i.category_id === 'game'),
      ...items.filter(i => i.kind === 'app').slice(0, 3),
    ];
    if (picked.length < 4) picked = [...picked, ...items.filter(i => i.kind === 'video_hub')];
  } else if (mode === 'cinema') {
    picked = [
      ...items.filter(i => i.kind === 'video_hub'),
      ...items.filter(i => i.kind === 'web'),
      ...items.filter(i => i.kind === 'app').slice(0, 2),
    ];
  } else {
    // 主桌面：核心软件全部直达主页底部 Dock（游戏/影音/历史按 Win 即可直达）
    const coreApps = items.filter(i => i.kind === 'app');
    const hub = items.filter(i => i.kind === 'video_hub').slice(0, 1);
    picked = coreApps.length >= 3 ? [...coreApps, ...hub] : [...coreApps, ...hub, ...items.filter(i => i.kind === 'game').slice(0, 2)];
  }
  const unique = [];
  const seen = new Set();
  for (const it of picked) {
    if (!seen.has(it.id)) {
      seen.add(it.id);
      unique.push(it);
    }
    if (unique.length >= 10) break;
  }

  const iconsHtml = unique.map(it => {
    const imgPath = it.cover_path || it.icon_path || '';
    const iconOnly = !it.cover_path && !!it.icon_path;
    return `
      <button class="wp-dock-item ${iconOnly ? 'icon-fit' : ''}" data-wp-dock-id="${escapeHtml(it.id)}" title="${escapeHtml(it.title)}">
        ${imgPath
          ? `<img src="${escapeHtml(mediaUrl(imgPath))}" alt="" />`
          : `<span>${escapeHtml(brandGlyph(it))}</span>`}
      </button>
    `;
  }).join('');

  const sideOn = getWpSideCardsMode() !== 'off';
  const svgGemini = `<svg viewBox="0 0 24 24" fill="none"><defs><linearGradient id="gmStarG" x1="0" y1="0" x2="24" y2="24"><stop offset="0%" stop-color="#93c5fd"/><stop offset="52%" stop-color="#c4b5fd"/><stop offset="100%" stop-color="#fde68a"/></linearGradient></defs><path d="M12 2.5C13.1 7.6 16.4 10.9 21.5 12C16.4 13.1 13.1 16.4 12 21.5C10.9 16.4 7.6 13.1 2.5 12C7.6 10.9 10.9 7.6 12 2.5Z" fill="url(#gmStarG)"/></svg>`;
  const svgCards = `<svg viewBox="0 0 24 24"><rect x="6" y="4" width="12" height="15" rx="2.5" transform="rotate(-8 12 12)"/><rect x="8" y="6" width="11" height="14" rx="2.5" fill="rgba(255,255,255,0.08)"/></svg>`;
  const svgGrid = `<svg viewBox="0 0 24 24"><rect x="3.5" y="3.5" width="7" height="7" rx="2"/><rect x="13.5" y="3.5" width="7" height="7" rx="2"/><rect x="3.5" y="13.5" width="7" height="7" rx="2"/><rect x="13.5" y="13.5" width="7" height="7" rx="2"/></svg>`;
  const svgWall = `<svg viewBox="0 0 24 24"><rect x="3" y="4.5" width="18" height="15" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M4.5 17.5l4.8-4.8a1.5 1.5 0 0 1 2.1 0l2.1 2.1 2-2a1.5 1.5 0 0 1 2.1 0l2.4 2.4"/></svg>`;
  dock.innerHTML = iconsHtml + `
    <button class="wp-dock-item is-gemini-ultra" id="btnWpDockGeminiUltra" title="Gemini Ultra (Edge 无边框独立窗 · 走家庭组会员免 API 费)">${svgGemini}</button>
    <span class="wp-dock-sep"></span>
    <button class="wp-dock-action icon-only ${sideOn ? 'active' : ''}" id="btnWpDockSideCards" title="${sideOn ? '隐藏右侧悬浮应用卡' : '开启右侧悬浮应用卡'}">${svgCards}</button>
    <button class="wp-dock-action icon-only" id="btnWpDockAllCards" title="展开全部卡片大厅">${svgGrid}</button>
    <button class="wp-dock-action icon-only" id="btnWpDockPickWp" title="为当前桌面更换壁纸">${svgWall}</button>
  `;
}

function renderWallpaperHomeResume() {
  const btn = document.getElementById('wpHomeResume');
  const titleEl = document.getElementById('wpResumeTitle');
  if (!btn || !titleEl) return;
  const visits = (state.config?.recent_visits || []).filter(rv =>
    rv && rv.url && !isNoiseHistoryUrl(rv.url) && /v\.qq\.com|bilibili\.com|iqiyi\.com|youku\.com|douyin\.com|youtube\.com/i.test(rv.url)
  );
  const top = visits[0];
  if (!top) {
    btn.classList.add('hidden');
    btn.dataset.resumeUrl = '';
    btn.dataset.resumeItemId = '';
    return;
  }
  titleEl.textContent = cleanHistoryTitle(top.title, top.url);
  btn.dataset.resumeUrl = top.url;
  btn.dataset.resumeItemId = top.item_id || 'builtin-browser';
  btn.classList.remove('hidden');
}

function renderWhitelistEditor() {
  const profiles = state.config?.settings?.mode_profiles || [];
  const tabsEl = document.getElementById('modeEditTabs');
  if (!tabsEl || profiles.length === 0) return;
  if (!profiles.some(p => p.id === state.editingModeId)) {
    state.editingModeId = profiles.find(p => p.id === 'gaming')?.id || profiles[0].id;
  }
  const prof = profiles.find(p => p.id === state.editingModeId) || profiles[0];

  tabsEl.innerHTML = profiles.map(p =>
    `<button class="mode-pill ${p.id === prof.id ? 'active' : ''}" data-edit-mode="${escapeHtml(p.id)}">${escapeHtml(p.icon)} ${escapeHtml(p.name)}</button>`
  ).join('');

  const isBuiltin = ['all', 'gaming', 'cinema', 'work'].includes(prof.id);
  document.getElementById('btnDeleteCustomMode')?.classList.toggle('hidden', isBuiltin);

  // 1. Mode independent wallpaper label
  const wpLbl = document.getElementById('modeWpLabel');
  if (wpLbl) {
    if (prof.wallpaper_path) {
      const base = String(prof.wallpaper_path).split(/[\\/]/).pop() || prof.wallpaper_path;
      wpLbl.textContent = `${prof.wallpaper_kind === 'video' ? '🎬' : prof.wallpaper_kind === 'scene' ? '✨' : '🖼️'} ${base}`;
      wpLbl.title = prof.wallpaper_path;
    } else {
      wpLbl.textContent = '跟随桌面 / 全局默认';
      wpLbl.title = '';
    }
  }

  // 2. Mode independent audio output selector
  const audioSel = document.getElementById('selModeAudio');
  if (audioSel) {
    const curAudio = prof.audio_device_query || '';
    const devs = state.audioDevices || [];
    const opts = [`<option value="">保持当前（不自动切换）</option>`];
    const seen = new Set();
    for (const d of devs) {
      const val = d.short_kind || d.name || '';
      if (!val || seen.has(val)) continue;
      seen.add(val);
      const label = d.name ? `${d.short_kind || ''} · ${d.name}`.replace(/^\s*·\s*/, '') : val;
      opts.push(`<option value="${escapeHtml(d.name || val)}">${escapeHtml(label)}</option>`);
    }
    if (curAudio && !opts.some(o => o.includes(`value="${escapeHtml(curAudio)}"`))) {
      opts.push(`<option value="${escapeHtml(curAudio)}">${escapeHtml(curAudio)}</option>`);
    }
    audioSel.innerHTML = opts.join('');
    audioSel.value = curAudio;
  }

  // 3. Mode independent display color/brightness style selector
  const styleSel = document.getElementById('selModeDisplayStyle');
  if (styleSel) {
    const styles = (state.displayStyles && state.displayStyles.length)
      ? state.displayStyles
      : (state.config?.display_styles || []);
    const curStyle = prof.display_style_id || '';
    styleSel.innerHTML = [
      `<option value="">保持当前（不自动调节）</option>`,
      ...styles.map(st => `<option value="${escapeHtml(st.id)}">${escapeHtml(st.name)} (亮${st.brightness} / 锐${st.sharpness})</option>`),
    ].join('');
    styleSel.value = curStyle;
  }

  // 4. Whitelist section (hidden for "all" mode since "all" allows every window)
  const wlSec = document.getElementById('modeWhitelistSection');
  if (wlSec) wlSec.classList.toggle('hidden', prof.id === 'all');

  document.getElementById('chkModeAllowWeb').checked = !!prof.allow_builtin_web;

  const chipsEl = document.getElementById('wlChips');
  const list = prof.whitelist_processes || [];
  chipsEl.innerHTML = list.length === 0
    ? `<span style="font-size:12px;color:var(--muted);">暂无白名单进程</span>`
    : list.map(name => `<span class="wl-chip">${escapeHtml(name)}<button data-rm-wl="${escapeHtml(name)}" title="移除">×</button></span>`).join('');

  const quickEl = document.getElementById('wlQuickAdd');
  const existingSet = new Set(list.map(x => x.toLowerCase()));
  const runningProcs = [...new Set((state.runningWindows || []).map(w => w.process_name).filter(Boolean))]
    .filter(p => !existingSet.has(p.toLowerCase()));
  quickEl.innerHTML = runningProcs.length === 0
    ? `<span style="font-size:11.5px;color:var(--muted);">当前运行软件已全部在白名单中</span>`
    : runningProcs.slice(0, 12).map(p => `<button class="wl-add-chip" data-add-wl="${escapeHtml(p)}">+ ${escapeHtml(p)}</button>`).join('');
}

function saveEditedModeProfile(mutator) {
  const profiles = state.config?.settings?.mode_profiles || [];
  const prof = profiles.find(p => p.id === state.editingModeId);
  if (!prof) return;
  const clone = { ...prof, whitelist_processes: [...(prof.whitelist_processes || [])] };
  mutator(clone);
  post('update_mode_profile', { profile: clone });
}

function saveSettingsPatch(patch) {
  state.config.settings = { ...state.config.settings, ...patch };
  syncSettingsUI();
  post('update_settings', { settings: state.config.settings });
}

function activateItem(item) {
  if (!item) {
    openImportModal('manual');
    return;
  }
  const lowTarget = String(item.target || '').toLowerCase();
  if (item.id === 'ai-powershell' || lowTarget.endsWith('powershell.exe')) {
    if (state.category !== 'ai') selectCategory('ai', item.id);
    switchRightStageTab('powershell');
    setTimeout(() => document.getElementById('embeddedShellInput')?.focus(), 60);
    return;
  }
  if (item.id === 'ai-cmd' || lowTarget.endsWith('cmd.exe')) {
    if (state.category !== 'ai') selectCategory('ai', item.id);
    switchRightStageTab('cmd');
    setTimeout(() => document.getElementById('embeddedShellInput')?.focus(), 60);
    return;
  }
  if (item.kind === 'web') {
    const url = item.last_url || item.target;
    post('open_web', { item_id: item.id, url });
  } else if (item.kind === 'video_hub') {
    openTheater();
  } else {
    post('launch_item', { item_id: item.id });
  }
}

// ==================== LOCAL VIDEO THEATER ====================
function openTheater() {
  post('bring_to_front');
  document.getElementById('theaterOverlay').classList.add('open');
  document.getElementById('playerStage').classList.add('hidden');
  document.getElementById('theaterGrid').classList.remove('hidden');
  post('scan_videos');
}

function closeTheater() {
  const v = document.getElementById('localVideoPlayer');
  v.pause();
  v.removeAttribute('src');
  document.getElementById('theaterOverlay').classList.remove('open');
}

function renderVideoGrid() {
  const q = document.getElementById('theaterSearch').value.trim().toLowerCase();
  const list = state.videos.filter(v => !q || v.title.toLowerCase().includes(q) || v.folder.toLowerCase().includes(q));
  document.getElementById('theaterTitle').textContent = `精彩高光录像馆 · ${list.length} 个视频`;
  const grid = document.getElementById('theaterGrid');
  if (list.length === 0) {
    grid.innerHTML = `<div style="color:var(--muted);grid-column:1/-1;text-align:center;padding:60px;">未找到视频文件，可在设置中添加录像目录。</div>`;
    return;
  }
  grid.innerHTML = list.slice(0, 120).map((v) => {
    const realIdx = state.videos.indexOf(v);
    const mb = (v.size_bytes / (1024 * 1024)).toFixed(1);
    const thumb = v.thumb_path
      ? `<img class="video-thumb" src="${escapeHtml(mediaUrl(v.thumb_path))}" loading="lazy" />`
      : v.supported_in_html5
      ? `<video class="video-thumb" src="${escapeHtml(mediaUrl(v.path))}#t=1.2" preload="metadata" muted playsinline></video>`
      : `<div class="video-thumb" style="display:flex;align-items:center;justify-content:center;font-size:32px;color:rgba(255,255,255,0.25);">▶</div>`;
    return `
      <div class="video-tile" data-vidx="${realIdx}">
        ${thumb}
        <div class="video-meta">
          <div class="video-name">${escapeHtml(v.title)}</div>
          <div class="video-sub">${escapeHtml(v.folder)} · ${mb} MB ${v.supported_in_html5 ? '' : '· 外部播放'}</div>
        </div>
      </div>
    `;
  }).join('');
  grid.querySelectorAll('.video-tile').forEach(el => {
    el.addEventListener('click', () => playVideoAt(Number(el.dataset.vidx)));
  });
}

function playVideoAt(idx) {
  if (idx < 0 || idx >= state.videos.length) return;
  state.playingVideoIdx = idx;
  const v = state.videos[idx];
  document.getElementById('theaterGrid').classList.add('hidden');
  document.getElementById('playerStage').classList.remove('hidden');
  document.getElementById('theaterTitle').textContent = v.title;

  const player = document.getElementById('localVideoPlayer');
  const unsup = document.getElementById('unsupportedBox');
  if (v.supported_in_html5) {
    unsup.classList.add('hidden');
    player.classList.remove('hidden');
    player.src = mediaUrl(v.path);
    player.play().catch(() => {});
  } else {
    player.pause();
    player.classList.add('hidden');
    unsup.classList.remove('hidden');
  }
}

// ==================== IMPORT CENTER & CARD EDITOR ====================
function openImportModal(tab = 'bookmarks', editItem = null) {
  closeOverview(false);
  closeSearchModal();
  toggleSettingsDrawer(false);
  post('bring_to_front');
  state.editingItemId = editItem ? editItem.id : null;
  document.getElementById('importModal').classList.add('open');
  switchImportTab(tab);

  const delBtn = document.getElementById('btnDeleteItem');
  const kindSel = document.getElementById('mKind');
  const targetInput = document.getElementById('mTarget');
  if (editItem) {
    const isHub = editItem.kind === 'video_hub';
    delBtn.classList.toggle('hidden', isHub);
    kindSel.value = isHub ? 'web' : editItem.kind;
    kindSel.disabled = isHub;
    targetInput.value = editItem.target;
    targetInput.disabled = isHub;
    document.getElementById('mCategory').value = editItem.category_id;
    document.getElementById('mTitle').value = editItem.title;
    document.getElementById('mSubtitle').value = editItem.subtitle;
    document.getElementById('mCover').value = editItem.cover_path || '';
    document.getElementById('mBgMedia').value = editItem.bg_media_path || '';
  } else {
    delBtn.classList.add('hidden');
    kindSel.disabled = false;
    targetInput.disabled = false;
    kindSel.value = 'web';
    document.getElementById('mCategory').value = 'web';
    targetInput.value = '';
    document.getElementById('mTitle').value = '';
    document.getElementById('mSubtitle').value = '';
    document.getElementById('mCover').value = '';
    document.getElementById('mBgMedia').value = '';
  }

  if (tab === 'bookmarks' && state.bookmarks.length === 0) post('scan_bookmarks');
  if (tab === 'apps' && state.apps.length === 0) post('scan_apps');
}

// ==================== MULTI-STYLE CONVERGE & DISSOLVE MODAL VFX ENGINE ====================
const MODAL_FX_PRESETS = ['shards', 'vortex', 'holoscan', 'fold3d', 'stardust'];
let modalFxCursor = 0;
let activeCanvasFxId = 0;

function pickNextModalFx() {
  const fx = MODAL_FX_PRESETS[modalFxCursor % MODAL_FX_PRESETS.length];
  modalFxCursor = (modalFxCursor + 1) % MODAL_FX_PRESETS.length;
  return fx;
}

let shatterCanvasCtx = null;
let shatterScaleX = 1;
let shatterScaleY = 1;
let shatterLayoutW = 1920;
let shatterLayoutH = 1080;
let shatterOriginX = 0;
let shatterOriginY = 0;
let shatterDirtyRect = null;

function ensureShatterCanvasReady() {
  const canvas = document.getElementById('shatterCanvas');
  if (!canvas) return null;
  // Measure canvas's OWN CSS layout box so coordinates stay 100% aligned with el.getBoundingClientRect()
  // across 1080P 320Hz <-> 4K 160Hz dual-mode switches, any Windows DPI, and any html.style.zoom!
  const cr = canvas.getBoundingClientRect();
  const cw = Math.max(1, cr.width || window.innerWidth);
  const ch = Math.max(1, cr.height || window.innerHeight);
  const vw = Math.max(1, window.innerWidth);
  const vh = Math.max(1, window.innerHeight);
  const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
  // Cap backing buffer to 1920x1080 so modal open/close NEVER allocates a 132MB 8K GPU texture on frame 0!
  const targetW = Math.min(1920, Math.max(640, Math.round(vw * dpr)));
  const targetH = Math.min(1080, Math.max(360, Math.round(vh * dpr)));
  if (canvas.width !== targetW || canvas.height !== targetH) {
    canvas.width = targetW;
    canvas.height = targetH;
    shatterDirtyRect = null;
  }
  shatterLayoutW = cw;
  shatterLayoutH = ch;
  shatterOriginX = cr.left || 0;
  shatterOriginY = cr.top || 0;
  shatterScaleX = targetW / cw;
  shatterScaleY = targetH / ch;
  if (!shatterCanvasCtx) shatterCanvasCtx = canvas.getContext('2d');
  shatterCanvasCtx.setTransform(
    shatterScaleX,
    0,
    0,
    shatterScaleY,
    -shatterOriginX * shatterScaleX,
    -shatterOriginY * shatterScaleY
  );
  return shatterCanvasCtx;
}

function clearShatterDirty(ctx, nextPadRect) {
  if (!ctx) return;
  if (shatterDirtyRect) {
    ctx.clearRect(shatterDirtyRect.x, shatterDirtyRect.y, shatterDirtyRect.w, shatterDirtyRect.h);
  }
  shatterDirtyRect = nextPadRect || null;
}

function computeFxBounds(rect, pad = 320) {
  const x = Math.max(shatterOriginX, Math.floor(rect.left - pad));
  const y = Math.max(shatterOriginY, Math.floor(rect.top - pad));
  const right = Math.min(shatterOriginX + shatterLayoutW, Math.ceil(rect.right + pad));
  const bottom = Math.min(shatterOriginY + shatterLayoutH, Math.ceil(rect.bottom + pad));
  return { x, y, w: Math.max(1, right - x), h: Math.max(1, bottom - y) };
}

window.addEventListener('resize', () => {
  ensureShatterCanvasReady();
  refreshCachedAudioPillRects();
});

function playModalFx(el, phase, preset) {
  if (!el) return;
  const fx = preset || el.dataset.activeFx || 'shards';
  if (phase === 'open') {
    el.dataset.activeFx = fx;
    MODAL_FX_PRESETS.forEach(p => el.classList.remove(`fx-in-${p}`));
    void el.offsetWidth;
    el.classList.add(`fx-in-${fx}`);
  }
  const rect = el.getBoundingClientRect();
  if (rect.width < 20 || rect.height < 20) return;

  if (fx === 'shards') {
    runShardAnimation(el, phase === 'open' ? 'assemble' : 'dissolve', rect);
    return;
  }

  const ctx = ensureShatterCanvasReady();
  if (!ctx) return;
  const bounds = computeFxBounds(rect, 340);
  clearShatterDirty(ctx, bounds);
  const myId = ++activeCanvasFxId;
  const cx = rect.left + rect.width * 0.5;
  const cy = rect.top + rect.height * 0.5;
  const start = performance.now();

  if (fx === 'vortex') {
    const isOpen = phase === 'open';
    const dur = isOpen ? 390 : 370;
    const pts = Array.from({ length: 36 }, (_, i) => ({
      ang: (i / 36) * Math.PI * 2 + Math.random() * 0.4,
      rad: Math.max(rect.width, rect.height) * (0.48 + Math.random() * 0.42),
      sz: 2.2 + Math.random() * 3.8,
      hue: 188 + Math.random() * 105,
      spin: (isOpen ? 2.4 : -2.8) + (Math.random() - 0.5) * 0.8,
    }));
    const draw = (now) => {
      if (myId !== activeCanvasFxId) return;
      const t = Math.min(1, (now - start) / dur);
      const ease = isOpen ? Math.pow(1 - t, 2.6) : Math.pow(t, 1.5);
      const alpha = isOpen ? Math.sin(t * Math.PI) : Math.pow(1 - t, 1.3);
      ctx.clearRect(bounds.x, bounds.y, bounds.w, bounds.h);
      const ringR = (isOpen ? (0.15 + 0.55 * ease) : (0.55 * (1 - t * 0.88))) * Math.max(rect.width, rect.height);
      ctx.save();
      ctx.strokeStyle = `rgba(125, 211, 252, ${(alpha * 0.52).toFixed(3)})`;
      ctx.lineWidth = isOpen ? (1.5 + 3 * ease) : (2.5 * (1 - t));
      ctx.beginPath();
      ctx.ellipse(cx, cy, Math.max(4, ringR), Math.max(4, ringR * 0.62), 0, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
      for (const p of pts) {
        const k = isOpen ? ease : (1 - ease);
        const a = p.ang + p.spin * (isOpen ? ease : t);
        const rx = cx + Math.cos(a) * p.rad * k;
        const ry = cy + Math.sin(a) * p.rad * 0.68 * k;
        ctx.fillStyle = `hsla(${p.hue}, 88%, 74%, ${(alpha * 0.85).toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(rx, ry, p.sz * (0.45 + 0.65 * k), 0, Math.PI * 2);
        ctx.fill();
      }
      if (t < 1) requestAnimationFrame(draw);
      else clearShatterDirty(ctx, null);
    };
    requestAnimationFrame(draw);
    return;
  }

  if (fx === 'holoscan') {
    const isOpen = phase === 'open';
    const dur = 350;
    const sparks = Array.from({ length: 28 }, () => ({
      rx: rect.left + Math.random() * rect.width,
      vy: (isOpen ? 1 : -1) * (18 + Math.random() * 44),
      len: 10 + Math.random() * 24,
      hue: 185 + Math.random() * 55,
    }));
    const draw = (now) => {
      if (myId !== activeCanvasFxId) return;
      const t = Math.min(1, (now - start) / dur);
      const p = isOpen ? (1 - Math.pow(1 - t, 2.2)) : (1 - Math.pow(t, 1.5));
      const beamY = rect.top + rect.height * p;
      const alpha = Math.sin(t * Math.PI);
      ctx.clearRect(bounds.x, bounds.y, bounds.w, bounds.h);
      const grad = ctx.createLinearGradient(rect.left, beamY - 26, rect.left, beamY + 26);
      grad.addColorStop(0, 'rgba(56, 189, 248, 0)');
      grad.addColorStop(0.5, `rgba(186, 230, 253, ${(alpha * 0.85).toFixed(3)})`);
      grad.addColorStop(1, 'rgba(56, 189, 248, 0)');
      ctx.fillStyle = grad;
      ctx.fillRect(rect.left - 18, beamY - 26, rect.width + 36, 52);
      ctx.fillStyle = `rgba(255, 255, 255, ${(alpha * 0.92).toFixed(3)})`;
      ctx.fillRect(rect.left - 10, beamY - 1.5, rect.width + 20, 3);
      for (const s of sparks) {
        const sy = beamY + s.vy * (0.25 + 0.5 * (1 - alpha));
        ctx.strokeStyle = `hsla(${s.hue}, 92%, 78%, ${(alpha * 0.72).toFixed(3)})`;
        ctx.lineWidth = 1.4;
        ctx.beginPath();
        ctx.moveTo(s.rx, beamY);
        ctx.lineTo(s.rx, sy);
        ctx.stroke();
      }
      if (t < 1) requestAnimationFrame(draw);
      else clearShatterDirty(ctx, null);
    };
    requestAnimationFrame(draw);
    return;
  }

  if (fx === 'fold3d') {
    const isOpen = phase === 'open';
    const dur = 360;
    const streaks = Array.from({ length: 20 }, (_, i) => ({
      y: rect.top + (i / 20) * rect.height + (Math.random() - 0.5) * 20,
      w: 50 + Math.random() * 140,
      xOff: (Math.random() - 0.5) * 160,
      hue: 205 + Math.random() * 85,
    }));
    const draw = (now) => {
      if (myId !== activeCanvasFxId) return;
      const t = Math.min(1, (now - start) / dur);
      const alpha = isOpen ? Math.sin(t * Math.PI) : Math.pow(1 - t, 1.35);
      const shift = isOpen ? (1 - Math.pow(1 - t, 3)) : Math.pow(t, 1.5);
      ctx.clearRect(bounds.x, bounds.y, bounds.w, bounds.h);
      for (const s of streaks) {
        const x = isOpen
          ? (rect.right + 120 - shift * (rect.width * 0.6 + 120) + s.xOff * (1 - shift))
          : (rect.left + rect.width * 0.4 + shift * (rect.width * 0.75 + 160) + s.xOff);
        const g = ctx.createLinearGradient(x - s.w, s.y, x + s.w, s.y);
        g.addColorStop(0, 'rgba(255,255,255,0)');
        g.addColorStop(0.5, `hsla(${s.hue}, 85%, 78%, ${(alpha * 0.56).toFixed(3)})`);
        g.addColorStop(1, 'rgba(255,255,255,0)');
        ctx.fillStyle = g;
        ctx.fillRect(x - s.w, s.y, s.w * 2, 2.2);
      }
      if (t < 1) requestAnimationFrame(draw);
      else clearShatterDirty(ctx, null);
    };
    requestAnimationFrame(draw);
    return;
  }

  // 'stardust': glowing motes rush inward to border on open, drift upward like embers on close!
  const isOpen = phase === 'open';
  const dur = 410;
  const motes = Array.from({ length: 38 }, () => {
    const side = Math.floor(Math.random() * 4);
    let tx = rect.left + Math.random() * rect.width;
    let ty = rect.top + Math.random() * rect.height;
    if (side === 0) ty = rect.top;
    else if (side === 1) ty = rect.bottom;
    else if (side === 2) tx = rect.left;
    else tx = rect.right;
    const dx = tx - cx;
    const dy = ty - cy;
    const dist = Math.hypot(dx, dy) || 1;
    return {
      tx, ty,
      ox: (dx / dist) * (120 + Math.random() * 240),
      oy: (dy / dist) * (100 + Math.random() * 200),
      driftX: (Math.random() - 0.5) * 90,
      driftY: -(60 + Math.random() * 140),
      sz: 1.8 + Math.random() * 3.4,
      hue: 32 + Math.random() * 190,
    };
  });
  const draw = (now) => {
    if (myId !== activeCanvasFxId) return;
    const t = Math.min(1, (now - start) / dur);
    const k = isOpen ? Math.pow(1 - t, 3) : Math.pow(t, 1.35);
    const alpha = isOpen ? Math.sin(t * Math.PI) : Math.pow(1 - t, 1.3);
    ctx.clearRect(bounds.x, bounds.y, bounds.w, bounds.h);
    for (const m of motes) {
      const x = isOpen ? (m.tx + m.ox * k) : (m.tx + m.driftX * k);
      const y = isOpen ? (m.ty + m.oy * k) : (m.ty + m.driftY * k);
      ctx.fillStyle = `hsla(${m.hue}, 90%, 78%, ${(alpha * 0.88).toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(x, y, m.sz * (isOpen ? (0.5 + 0.5 * (1 - k)) : (1 - t * 0.5)), 0, Math.PI * 2);
      ctx.fill();
    }
    if (t < 1) requestAnimationFrame(draw);
    else clearShatterDirty(ctx, null);
  };
  requestAnimationFrame(draw);
}

function shatterElement(el) {
  runShardAnimation(el, 'dissolve');
}

function assembleElement(el) {
  runShardAnimation(el, 'assemble');
}

function runShardAnimation(el, mode, preRect) {
  if (!el) return;
  const rect = preRect || el.getBoundingClientRect();
  if (rect.width < 20 || rect.height < 20) return;

  const ctx = ensureShatterCanvasReady();
  if (!ctx) return;
  const bounds = computeFxBounds(rect, 360);
  clearShatterDirty(ctx, bounds);
  const myId = ++activeCanvasFxId;

  const shards = [];
  const cols = Math.max(4, Math.min(7, Math.round(rect.width / 115)));
  const rows = Math.max(4, Math.min(6, Math.round(rect.height / 120)));
  const cellW = rect.width / cols;
  const cellH = rect.height / rows;
  const cx = rect.left + rect.width * 0.5;
  const cy = rect.top + rect.height * 0.5;

  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const tx = rect.left + c * cellW + cellW * 0.5;
      const ty = rect.top + r * cellH + cellH * 0.5;
      const dx = tx - cx;
      const dy = ty - cy;
      const dist = Math.hypot(dx, dy) || 1;
      const spread = 85 + Math.random() * 210;
      const ox = (dx / dist) * spread + (Math.random() - 0.5) * 140 + (mode === 'assemble' ? 120 : 40);
      const oy = (dy / dist) * spread + (Math.random() - 0.5) * 140;
      shards.push({
        tx, ty, ox, oy,
        w: cellW * (0.44 + Math.random() * 0.42),
        h: cellH * (0.44 + Math.random() * 0.42),
        rot0: (Math.random() - 0.5) * 2.2,
        hue: 205 + Math.random() * 65,
      });
    }
  }

  const start = performance.now();
  const duration = mode === 'assemble' ? 360 : 400;
  function draw(now) {
    if (myId !== activeCanvasFxId) return;
    const rawT = Math.min(1, (now - start) / duration);
    const k = mode === 'assemble' ? Math.pow(1 - rawT, 3) : Math.pow(rawT, 1.35);
    const alphaEnv = mode === 'assemble'
      ? Math.sin(rawT * Math.PI) * 0.92 + (rawT < 0.7 ? 0.25 : 0)
      : Math.pow(1 - rawT, 1.45);
    ctx.clearRect(bounds.x, bounds.y, bounds.w, bounds.h);
    const a = Math.max(0, Math.min(1, alphaEnv));
    if (a > 0.01) {
      for (const s of shards) {
        const x = s.tx + s.ox * k;
        const y = s.ty + s.oy * k + (mode === 'dissolve' ? rawT * rawT * 36 : 0);
        const rot = s.rot0 * k;
        const sc = mode === 'assemble' ? (0.55 + 0.45 * (1 - k)) : (1 - rawT * 0.45);
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(rot);
        ctx.scale(sc, sc);
        ctx.fillStyle = `hsla(${s.hue}, 70%, 82%, ${(a * 0.42).toFixed(3)})`;
        ctx.beginPath();
        ctx.moveTo(-s.w * 0.5, -s.h * 0.35);
        ctx.lineTo(s.w * 0.4, -s.h * 0.5);
        ctx.lineTo(s.w * 0.5, s.h * 0.35);
        ctx.lineTo(-s.w * 0.35, s.h * 0.5);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }
    if (rawT < 1) requestAnimationFrame(draw);
    else clearShatterDirty(ctx, null);
  }
  requestAnimationFrame(draw);
}

// ==================== RUNNING APPS DOCK ====================
const dockStableOrder = new Map();
let dockStableSeq = 0;

function resolveWindowDesktopObj(hwnd, procName, isBuiltinWeb, browserId) {
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const primary = desks[0] || { id: 'desktop-1', name: '主桌面', icon: '🖥️', mode_id: 'all' };
  const explicitId = isBuiltinWeb
    ? state.browserDesktopMap?.[String(browserId)]
    : state.windowDesktopMap?.[String(hwnd)];
  if (explicitId) {
    const found = desks.find(d => d.id === explicitId);
    if (found) return found;
  }
  const modes = s.mode_profiles || [];
  const matches = desks.filter(d => d.mode_id !== 'all').filter(d => {
    const prof = modes.find(m => m.id === d.mode_id);
    if (!prof) return false;
    if (isBuiltinWeb) return !!prof.allow_builtin_web;
    const lp = String(procName || '').trim().toLowerCase().replace(/\.exe$/i, '');
    return (prof.whitelist_processes || []).some(w => {
      const lw = String(w || '').trim().toLowerCase().replace(/\.exe$/i, '');
      return lw && (lp === lw || lp.includes(lw));
    });
  });
  return matches.length === 1 ? matches[0] : primary;
}

function renderRunningDock(force = false) {
  const dock = document.getElementById('runningDock');
  if (!dock) return;
  const allWins = state.runningWindows || [];
  const allBwins = state.browserWindows || [];
  // Way 1: ALWAYS show ALL running apps across ALL desktops in the top bar (labeled by desktop badge);
  // clicking any app automatically jumps to its desktop and focuses that window!
  const bwins = allBwins;
  const winsRaw = allWins;
  // Keep stable slot order per HWND so clicking a pill NEVER jumps it to slot #1 under your mouse!
  const aliveHwnds = new Set(winsRaw.map(w => w.hwnd));
  for (const k of Array.from(dockStableOrder.keys())) {
    if (!aliveHwnds.has(k)) dockStableOrder.delete(k);
  }
  for (const w of winsRaw) {
    if (!dockStableOrder.has(w.hwnd)) dockStableOrder.set(w.hwnd, ++dockStableSeq);
  }
  const wins = [...winsRaw].sort((a, b) => (dockStableOrder.get(a.hwnd) || 0) - (dockStableOrder.get(b.hwnd) || 0));
  const hiddenCount = 0;

  const sig = JSON.stringify({
    primaryDesk: (state.config?.settings?.desktop_spaces || [])[0]?.id || 'desktop-1',
    bwins: bwins.map(b => [b.win_id, b.title]),
    wins: wins.map(w => [w.hwnd, w.title, w.icon_path]),
    wmap: state.windowDesktopMap || {},
    bmap: state.browserDesktopMap || {},
  });
  if (!force && sig === state.lastDockSig) return;
  state.lastDockSig = sig;

  if (wins.length === 0 && bwins.length === 0 && hiddenCount === 0) {
    dock.innerHTML = `<span class="running-dock-label">当前无其他运行中窗口 · 点击下方卡片、按 Ctrl+K 搜网址，或连按 2 次 Alt 呼出窗口总览</span>`;
    return;
  }

  const total = wins.length + bwins.length;
  const primaryDeskId = (state.config?.settings?.desktop_spaces || [])[0]?.id || 'desktop-1';
  const webPills = bwins.map(b => {
    const dObj = resolveWindowDesktopObj(0, 'ImmersiveDeck', true, b.win_id);
    const deskBadge = dObj.id !== primaryDeskId
      ? `<span class="run-desk-tag" title="点击将自动切回「${escapeHtml(dObj.name)}」">${escapeHtml(dObj.icon)} ${escapeHtml(dObj.name.replace('桌面', ''))}</span>`
      : '';
    return `
    <div class="run-pill has-audio-channel${state.mutedBrowserIds?.has(b.win_id) ? ' is-muted' : ''}" data-browser-id="${b.win_id}" style="${b.incognito ? 'border-color:rgba(192,132,252,0.78);background:rgba(147,51,234,0.28);box-shadow:0 0 12px rgba(168,85,247,0.25);' : 'border-color:rgba(167,139,250,0.55);background:rgba(124,107,255,0.22);'}">
      <span class="run-dot" style="background:${escapeHtml(b.incognito ? '#c084fc' : (b.accent_color || '#c084fc'))};box-shadow:0 0 8px ${escapeHtml(b.incognito ? '#c084fc' : (b.accent_color || '#c084fc'))};"></span>
      <span class="run-title">${b.incognito ? '🕶 无痕 · ' : '内置 · '}${escapeHtml(String(b.title || '').replace(/^🕶\s*/, ''))}</span>
      ${deskBadge}
      <button class="run-audio-btn" data-mute-bw="${b.win_id}" data-mute-label="内置·${escapeHtml(b.title)}">${state.mutedBrowserIds?.has(b.win_id) ? '🔇' : '<i></i><i></i><i></i>'}</button>
      <button class="run-close" data-close-browser-id="${b.win_id}">×</button>
    </div>
  `;
  }).join('');

  const hiddenPill = hiddenCount > 0
    ? `<button class="hud-btn" data-open-overview-all="1" style="padding:5px 11px;font-size:11.5px;opacity:0.78;">+${hiddenCount} 个按模式隐藏</button>`
    : '';

  dock.innerHTML =
    `<span class="running-dock-label">正在运行 · ${total}</span>` +
    webPills +
    wins.slice(0, 12).map(w => {
      const stem = String(w.process_name || '').toLowerCase().replace(/\.exe$/i, '');
      const dObj = resolveWindowDesktopObj(w.hwnd, w.process_name, false, 0);
      const deskBadge = dObj.id !== primaryDeskId
        ? `<span class="run-desk-tag" title="点击将自动切回「${escapeHtml(dObj.name)}」">${escapeHtml(dObj.icon)} ${escapeHtml(dObj.name.replace('桌面', ''))}</span>`
        : '';
      return `
      <div class="run-pill" data-hwnd="${w.hwnd}" data-proc="${escapeHtml(stem)}">
        <span class="run-dot"></span>
        ${w.icon_path ? `<img src="${escapeHtml(mediaUrl(w.icon_path))}" alt="" />` : ''}
        <span class="run-title">${escapeHtml(w.title)}</span>
        ${deskBadge}
        <button class="run-audio-btn" data-mute-proc="${escapeHtml(stem)}" data-mute-label="${escapeHtml(w.title)}"><i></i><i></i><i></i></button>
        <button class="run-close" data-close-hwnd="${w.hwnd}">×</button>
      </div>
    `;
    }).join('') +
    hiddenPill;
  syncDockAudioBadges(true);
  scheduleWindowWhispersFetch(bwins, wins);
  if (document.body.classList.contains('wallpaper-home-mode')) {
    renderWallpaperSideCards();
  }
}

// Single delegated listener on #runningDock so clicks NEVER get swallowed by re-renders
document.getElementById('runningDock').addEventListener('click', (e) => {
  hideDockPreview(true);
  const muteBw = e.target.closest('[data-mute-bw]');
  if (muteBw) {
    e.stopPropagation();
    const bid = Number(muteBw.dataset.muteBw);
    const pill = muteBw.closest('.run-pill');
    if (pill) {
      const r = pill.getBoundingClientRect();
      spawnFrostBurst(r.left + r.width / 2, r.top + r.height / 2, !pill.classList.contains('is-muted'));
    }
    post('toggle_app_mute', { browser_id: bid, label: muteBw.dataset.muteLabel || '内置网页' });
    return;
  }
  const muteProc = e.target.closest('[data-mute-proc]');
  if (muteProc) {
    e.stopPropagation();
    const pill = muteProc.closest('.run-pill');
    if (pill) {
      const r = pill.getBoundingClientRect();
      spawnFrostBurst(r.left + r.width / 2, r.top + r.height / 2, !pill.classList.contains('is-muted'));
    }
    post('toggle_app_mute', {
      process_name: muteProc.dataset.muteProc,
      label: muteProc.dataset.muteLabel || muteProc.dataset.muteProc,
    });
    return;
  }
  if (e.target.closest('[data-open-overview-all]')) {
    state.showFilteredInOverview = true;
    openOverview(false);
    return;
  }
  const closeBw = e.target.closest('[data-close-browser-id]');
  if (closeBw) {
    e.stopPropagation();
    const bid = Number(closeBw.dataset.closeBrowserId);
    const info = (state.browserWindows || []).find(b => b.win_id === bid);
    showWarmWhisper(getWindowWhisper(`bw:${bid}`, info?.title, '内置网页', 'close'));
    post('close_browser_win', { win_id: bid });
    return;
  }
  const bwPill = e.target.closest('[data-browser-id]');
  if (bwPill) {
    const bid = Number(bwPill.dataset.browserId);
    const info = (state.browserWindows || []).find(b => b.win_id === bid);
    showWarmWhisper(getWindowWhisper(`bw:${bid}`, info?.title, '内置网页', 'open'));
    post('focus_browser_win', { win_id: bid });
    return;
  }
  const closeBtn = e.target.closest('[data-close-hwnd]');
  if (closeBtn) {
    e.stopPropagation();
    const hw = Number(closeBtn.dataset.closeHwnd);
    const info = (state.runningWindows || []).find(w => w.hwnd === hw);
    showWarmWhisper(getWindowWhisper(`hw:${hw}`, info?.title, info?.process_name, 'close'));
    post('close_running_window', { hwnd: hw });
    return;
  }
  const pill = e.target.closest('[data-hwnd]');
  if (pill) {
    const hw = Number(pill.dataset.hwnd);
    const info = (state.runningWindows || []).find(w => w.hwnd === hw);
    showWarmWhisper(getWindowWhisper(`hw:${hw}`, info?.title, info?.process_name, 'open'));
    post('focus_running_window', { hwnd: hw });
  }
});

// ==================== DEEPSEEK TIME-AWARE WARM COMPANION WHISPERS ====================
const windowWhisperCache = new Map();
const windowWhisperRequested = new Set();

function getTimeContext() {
  const d = new Date();
  const h = d.getHours();
  const hhmm = `${String(h).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  let period = '白天';
  if (h >= 0 && h < 6) period = '凌晨深夜';
  else if (h < 9) period = '清晨';
  else if (h < 12) period = '上午';
  else if (h < 14) period = '午间';
  else if (h < 18) period = '下午';
  else if (h < 22) period = '傍晚夜晚';
  else period = '深夜';
  return { h, hhmm, period, bucket: `${d.getDate()}-${Math.floor(h / 2)}` };
}

function buildWarmFallbackWhisper(title, app, mode) {
  const { h, period } = getTimeContext();
  const t = `${title || ''} ${app || ''}`.toLowerCase();
  const isLate = h >= 23 || h < 6;
  const isVideo = /腾讯视频|爱奇艺|bilibili|哔哩|youtube|抖音|douyin|potplayer|vlc/.test(t);
  const isMusic = /qqmusic|qq音乐|cloudmusic|网易云|spotify|张惠妹|音乐/.test(t);
  const isGame = /wegame|英雄联盟|无畏契约|valorant|steam|delta|三角洲|league/.test(t);
  const isChat = /微信|weixin|wechat|qq|discord/.test(t);
  const isCode = /antigravity|zcode|code|powershell|cmd|terminal/.test(t);

  if (mode === 'close') {
    if (isLate) return '帮你收好啦，夜深了让眼睛歇会儿，早点睡个好觉～';
    if (isVideo) return '先合上屏幕放松一下眼睛吧，好剧随时都在。';
    if (isGame) return '战局收官啦，喝口水伸个懒腰休息一会儿～';
    return '已经帮你轻轻关掉啦，此刻的桌面又清爽了些。';
  }
  if (mode === 'open') {
    if (isLate) return `${period}啦，陪你再看一小会儿，记得早点休息哦～`;
    if (isMusic) return '旋律已经就位，愿好歌替你接住所有情绪。';
    if (isVideo) return '放松心情，慢慢享受这段专属你的好时光吧～';
    if (isGame) return '状态拉满，祝你这把顺风顺水、玩得尽兴！';
    return `好嘞，这就陪你一起看看～`;
  }
  // hover
  if (isLate && isVideo) return `${period}还在追剧呀，这集看完记得早点钻被窝～`;
  if (isLate && isMusic) return `${period}有歌陪着不会孤单，慢慢听，今晚辛苦啦。`;
  if (isLate && isGame) return `${period}还在开黑呀，打完这把就早点去补觉吧！`;
  if (isLate && isCode) return `${period}还在折腾项目，你已经很厉害啦，注意护眼～`;
  if (isLate) return `已经${period}啦，忙完手头这点事就好好休息吧。`;
  if (isMusic) return '听着喜欢的旋律，把此刻的节奏放慢一点吧～';
  if (isVideo) return '偷得浮生半日闲，看点喜欢的内容充充电～';
  if (isGame) return '随时可以开一局放松一下，开心最重要！';
  if (isChat) return '看看有没有惦记你的消息，记得照顾好自己～';
  if (isCode) return '灵感在线中，稳步推进就好，别忘了喝口水。';
  return `${period}好呀，一切都在有条不紊地陪着你～`;
}

function getWindowWhisper(key, title, app, mode = 'hover') {
  const { bucket } = getTimeContext();
  const cached = windowWhisperCache.get(`${bucket}|${key}`);
  if (cached && cached[mode]) return cached[mode];
  return buildWarmFallbackWhisper(title, app, mode);
}

function scheduleWindowWhispersFetch(bwins, wins) {
  const { hhmm, period, bucket } = getTimeContext();
  const pending = [];
  for (const b of (bwins || []).slice(0, 4)) {
    const key = `bw:${b.win_id}`;
    const ck = `${bucket}|${key}|${b.title}`;
    if (!windowWhisperRequested.has(ck)) {
      windowWhisperRequested.add(ck);
      pending.push({ key, title: b.title || '内置网页', app: '内置网页' });
    }
  }
  for (const w of (wins || []).slice(0, 8)) {
    const key = `hw:${w.hwnd}`;
    const ck = `${bucket}|${key}|${w.title}`;
    if (!windowWhisperRequested.has(ck)) {
      windowWhisperRequested.add(ck);
      pending.push({ key, title: w.title || w.process_name, app: w.process_name || '' });
    }
  }
  if (pending.length === 0) return;
  clearTimeout(scheduleWindowWhispersFetch._t);
  scheduleWindowWhispersFetch._t = setTimeout(() => {
    post('fetch_window_whispers', { local_time: hhmm, period, items: pending.slice(0, 8) });
  }, 420);
}

function handleWindowWhispersReady(list) {
  const { bucket } = getTimeContext();
  for (const w of (list || [])) {
    if (!w || !w.key) continue;
    windowWhisperCache.set(`${bucket}|${w.key}`, w);
    if (dockPreviewTarget && dockPreviewTarget.key === w.key && w.hover) {
      const subEl = document.getElementById('dpSub');
      if (subEl) subEl.textContent = `✦ ${w.hover}`;
    }
  }
}

// Live Window Snapshot Popover on Hover over any Running Pill!
let dockPreviewSeq = 0;
let dockPreviewTarget = null;
let dockPreviewHoverTimer = null;
let dockPreviewHideTimer = null;

function hideDockPreview(immediate = false) {
  clearTimeout(dockPreviewHoverTimer);
  clearTimeout(dockPreviewHideTimer);
  const doHide = () => {
    dockPreviewTarget = null;
    document.getElementById('dockPreviewPop')?.classList.remove('open');
  };
  if (immediate) doHide();
  else dockPreviewHideTimer = setTimeout(doHide, 160);
}

function showDockPreviewForPill(pillEl) {
  clearTimeout(dockPreviewHideTimer);
  const bwId = pillEl.dataset.browserId ? Number(pillEl.dataset.browserId) : null;
  const hwnd = pillEl.dataset.hwnd ? Number(pillEl.dataset.hwnd) : null;
  if (!bwId && !hwnd) return;

  const key = bwId ? `bw:${bwId}` : `hw:${hwnd}`;
  const info = bwId
    ? (state.browserWindows || []).find(b => b.win_id === bwId)
    : (state.runningWindows || []).find(w => w.hwnd === hwnd);
  const title = info?.title || pillEl.textContent.trim();
  const sub = `✦ ${getWindowWhisper(key, title, bwId ? '内置网页' : info?.process_name, 'hover')}`;

  const pop = document.getElementById('dockPreviewPop');
  if (!pop) return;
  const r = pillEl.getBoundingClientRect();
  const z = parseFloat(document.documentElement.style.zoom || '1') || 1;
  const popW = 360;
  const vw = window.innerWidth / z;
  const left = Math.max(16, Math.min(vw - popW - 16, (r.left + r.width / 2) / z - popW / 2));
  pop.style.left = `${Math.round(left)}px`;
  pop.style.top = `${Math.round(r.bottom / z + 10)}px`;

  document.getElementById('dpTitle').textContent = title;
  document.getElementById('dpSub').textContent = sub;

  if (!dockPreviewTarget || dockPreviewTarget.key !== key) {
    const img = document.getElementById('dpThumbImg');
    const fb = document.getElementById('dpFallback');
    img.classList.add('hidden');
    fb.classList.remove('hidden');
    fb.textContent = '正在捕捉此刻画面...';
  }

  dockPreviewTarget = { key, bwId, hwnd, title, app: bwId ? '内置网页' : info?.process_name };
  pop.classList.add('open');

  dockPreviewSeq += 1;
  const seq = dockPreviewSeq;
  if (bwId) post('request_window_preview', { browser_id: bwId, key, seq });
  else post('request_window_preview', { hwnd, key, seq });
}

document.getElementById('runningDock').addEventListener('mouseover', (e) => {
  const pill = e.target.closest('[data-browser-id], [data-hwnd]');
  if (!pill) return;
  clearTimeout(dockPreviewHideTimer);
  clearTimeout(dockPreviewHoverTimer);
  dockPreviewHoverTimer = setTimeout(() => showDockPreviewForPill(pill), 90);
});
document.getElementById('runningDock').addEventListener('mouseout', (e) => {
  const related = e.relatedTarget;
  if (related && (related.closest?.('#dockPreviewPop') || related.closest?.('#runningDock'))) return;
  hideDockPreview(false);
});
document.getElementById('dockPreviewPop')?.addEventListener('mouseenter', () => {
  clearTimeout(dockPreviewHideTimer);
});
document.getElementById('dockPreviewPop')?.addEventListener('mouseleave', () => {
  hideDockPreview(false);
});
document.getElementById('dpThumbWrap')?.addEventListener('click', () => {
  if (!dockPreviewTarget) return;
  const t = dockPreviewTarget;
  hideDockPreview(true);
  showWarmWhisper(getWindowWhisper(t.key, t.title, t.app, 'open'));
  if (t.bwId) post('focus_browser_win', { win_id: t.bwId });
  else if (t.hwnd) post('focus_running_window', { hwnd: t.hwnd });
});
document.getElementById('dpCloseBtn')?.addEventListener('click', (e) => {
  e.stopPropagation();
  if (!dockPreviewTarget) return;
  const t = dockPreviewTarget;
  hideDockPreview(true);
  showWarmWhisper(getWindowWhisper(t.key, t.title, t.app, 'close'));
  if (t.bwId) post('close_browser_win', { win_id: t.bwId });
  else if (t.hwnd) post('close_running_window', { hwnd: t.hwnd });
});

// ==================== MISSION CONTROL WINDOW OVERVIEW (Win+Tab / Double-Alt) ====================
state.overviewPreviews = state.overviewPreviews || {};
let lastOverviewDomSig = '';
let lastOverviewCycleAt = 0;
let lastOverviewCycleSrc = '';

function openOverview(fromDoubleAlt = false, opts = {}) {
  closeSearchModal(true);
  toggleSettingsDrawer(false);
  closeImportModal();
  if (document.getElementById('copilotModal')?.classList.contains('open')) closeCopilotModal();
  try { document.activeElement?.blur?.(); } catch (_) {}
  if (!fromDoubleAlt) post('bring_to_front');
  const hasBundledWins = Array.isArray(opts.windows);
  if (hasBundledWins) {
    state.runningWindows = opts.windows;
    if (Array.isArray(opts.browserWindows)) state.browserWindows = opts.browserWindows;
    renderRunningDock(false);
  } else {
    post('list_running_windows');
  }
  state.overviewSelectedIdx = 0;
  document.getElementById('overviewModal').classList.add('open');
  renderModeStrips();
  renderOverview();
  if (opts.fromWinTab) {
    lastOverviewCycleAt = performance.now();
    lastOverviewCycleSrc = 'ipc';
    const entries = state.overviewFlatEntries || [];
    const prevFg = Number(opts.prevFgHwnd || 0);
    if (opts.reverse && entries.length > 1) {
      state.overviewSelectedIdx = entries.length - 1;
      syncOverviewSelectionUI(true);
    } else if (
      entries.length > 1 &&
      prevFg !== 0 &&
      entries[0].kind === 'win' &&
      Number(entries[0].data.hwnd) === prevFg
    ) {
      state.overviewSelectedIdx = 1;
      syncOverviewSelectionUI(true);
    }
  }
}

function syncOverviewSelectionUI(scroll = true) {
  const body = document.getElementById('overviewBody');
  if (!body) return;
  let activeEl = null;
  body.querySelectorAll('.ov-tile[data-ov-idx]').forEach(el => {
    const isSel = Number(el.dataset.ovIdx) === state.overviewSelectedIdx;
    el.classList.toggle('selected', isSel);
    if (isSel) activeEl = el;
  });
  if (scroll && activeEl) {
    activeEl.scrollIntoView({ block: 'nearest' });
  }
}

function cycleOverview(delta = 1, source = 'ipc') {
  const modal = document.getElementById('overviewModal');
  if (!modal || !modal.classList.contains('open')) return;
  const now = performance.now();
  if (source !== lastOverviewCycleSrc && now - lastOverviewCycleAt < 75) return;
  lastOverviewCycleAt = now;
  lastOverviewCycleSrc = source;
  const n = (state.overviewFlatEntries || []).length;
  if (n <= 0) return;
  state.overviewSelectedIdx = (state.overviewSelectedIdx + delta + n) % n;
  syncOverviewSelectionUI(true);
}

function closeOverview(notifyRustDismiss = false) {
  const modal = document.getElementById('overviewModal');
  if (!modal.classList.contains('open')) return;
  modal.classList.remove('open');
  if (notifyRustDismiss) post('overview_dismissed');
}

document.getElementById('btnOverviewHome')?.addEventListener('click', () => {
  state.pendingOverviewConfirm = false;
  closeOverview(false);
  post('overview_stay_home');
});

function renderOverview(forceRebuild = false) {
  const body = document.getElementById('overviewBody');
  if (!body) return;
  const prof = activeModeProfile();
  const allBwins = state.browserWindows || [];
  const allWins = state.runningWindows || [];

  const allowWeb = isProcessAllowed('ImmersiveDeck', true);
  const shownWeb = allowWeb ? allBwins : [];
  const hiddenWeb = allowWeb ? [] : allBwins;

  const shownApps = allWins.filter(w => isProcessAllowed(w.process_name, false));
  const hiddenApps = allWins.filter(w => !isProcessAllowed(w.process_name, false));

  const flat = [];
  shownWeb.forEach(b => flat.push({ kind: 'web', data: b }));
  shownApps.forEach(w => flat.push({ kind: 'win', data: w }));
  if (state.showFilteredInOverview) {
    hiddenWeb.forEach(b => flat.push({ kind: 'web', data: b }));
    hiddenApps.forEach(w => flat.push({ kind: 'win', data: w }));
  }
  state.overviewFlatEntries = flat;
  if (state.overviewSelectedIdx >= flat.length) state.overviewSelectedIdx = Math.max(0, flat.length - 1);

  const cntEl = document.getElementById('ovCountPill');
  if (cntEl) cntEl.textContent = `${shownWeb.length + shownApps.length}`;

  const domSig = [
    prof.id,
    state.showFilteredInOverview ? '1' : '0',
    ...shownWeb.map(b => `w:${b.win_id}:${b.title || ''}:${b.url || ''}:${resolveWindowDesktopObj(0, 'ImmersiveDeck', true, b.win_id).id}`),
    '|',
    ...shownApps.map(w => `a:${w.hwnd}:${w.title || ''}:${w.is_minimized ? 1 : 0}:${w.icon_path || ''}:${resolveWindowDesktopObj(w.hwnd, w.process_name, false, 0).id}`),
    '|',
    ...hiddenWeb.map(b => `hw:${b.win_id}:${b.title || ''}`),
    ...hiddenApps.map(w => `ha:${w.hwnd}:${w.title || ''}:${w.is_minimized ? 1 : 0}`),
  ].join('~');

  if (!forceRebuild && domSig === lastOverviewDomSig && body.children.length > 0) {
    syncOverviewSelectionUI(false);
    renderOverviewDesktopStrip();
    return;
  }
  lastOverviewDomSig = domSig;

  let idxCounter = 0;
  const renderWebTile = (b) => {
    const idx = idxCounter++;
    const sel = idx === state.overviewSelectedIdx ? 'selected' : '';
    const key = `web-${b.win_id}`;
    const prevUrl = state.overviewPreviews?.[key] || '';
    const dObj = resolveWindowDesktopObj(0, 'ImmersiveDeck', true, b.win_id);
    let host = b.url || '';
    try { host = new URL(b.url).hostname; } catch (_) {}
    return `
      <div class="ov-tile ov-tile-web ${sel}" data-ov-idx="${idx}" data-ov-key="${escapeHtml(key)}">
        <div class="ov-tile-head">
          <div class="ov-tile-id">
            <span class="ov-tile-dot"></span>
            <span style="font-size:15px;">🌐</span>
            <div style="min-width:0;flex:1;">
              <div class="ov-tile-title">${escapeHtml(b.title || '内置网页')}</div>
              <div class="ov-tile-sub">${escapeHtml(host)}</div>
            </div>
          </div>
          <button class="ov-tile-desk-btn" data-ov-move-web="${b.win_id}" data-cur-desk="${escapeHtml(dObj.id)}" title="点击切换该窗口归属桌面">${escapeHtml(dObj.icon)} ${escapeHtml(dObj.name.replace('桌面', ''))}</button>
          <button class="ov-tile-close" data-ov-close-web="${b.win_id}" title="关闭并释放显存">×</button>
        </div>
        <div class="ov-preview-stage">
          <img class="ov-preview-img ${prevUrl ? '' : 'hidden'}" data-ov-img="${escapeHtml(key)}" decoding="async" ${prevUrl ? `src="${escapeHtml(prevUrl)}"` : ''} onerror="this.classList.add('hidden');this.nextElementSibling?.classList.remove('hidden');" alt="" />
          <div class="ov-preview-fallback ${prevUrl ? 'hidden' : ''}" data-ov-fb="${escapeHtml(key)}"><span style="font-size:28px;">🎬</span><span>${escapeHtml(host || '无边框内置网页')}</span></div>
        </div>
      </div>
    `;
  };

  const renderAppTile = (w) => {
    const idx = idxCounter++;
    const sel = idx === state.overviewSelectedIdx ? 'selected' : '';
    const key = `win-${w.hwnd}`;
    const prevUrl = state.overviewPreviews?.[key] || '';
    const icoUrl = w.icon_path ? mediaUrl(w.icon_path) : '';
    const dObj = resolveWindowDesktopObj(w.hwnd, w.process_name, false, 0);
    return `
      <div class="ov-tile ${sel}" data-ov-idx="${idx}" data-ov-key="${escapeHtml(key)}">
        <div class="ov-tile-head">
          <div class="ov-tile-id">
            <span class="ov-tile-dot ${w.is_minimized ? 'min' : ''}"></span>
            ${icoUrl ? `<img class="ov-tile-ico" src="${escapeHtml(icoUrl)}" decoding="async" alt="" />` : `<span style="font-size:15px;">🪟</span>`}
            <div style="min-width:0;flex:1;">
              <div class="ov-tile-title">${escapeHtml(w.title)}</div>
              <div class="ov-tile-sub">${escapeHtml(w.process_name)}${w.is_minimized ? ' · 已最小化' : ''}</div>
            </div>
          </div>
          <button class="ov-tile-desk-btn" data-ov-move-hwnd="${w.hwnd}" data-cur-desk="${escapeHtml(dObj.id)}" title="点击切换该窗口归属桌面">${escapeHtml(dObj.icon)} ${escapeHtml(dObj.name.replace('桌面', ''))}</button>
          <button class="ov-tile-close" data-ov-close-hwnd="${w.hwnd}" title="关闭窗口">×</button>
        </div>
        <div class="ov-preview-stage">
          <img class="ov-preview-img ${prevUrl ? '' : 'hidden'}" data-ov-img="${escapeHtml(key)}" decoding="async" ${prevUrl ? `src="${escapeHtml(prevUrl)}"` : ''} onerror="this.classList.add('hidden');this.nextElementSibling?.classList.remove('hidden');" alt="" />
          <div class="ov-preview-fallback ${prevUrl ? 'hidden' : ''}" data-ov-fb="${escapeHtml(key)}">${icoUrl ? `<img src="${escapeHtml(icoUrl)}" decoding="async" alt="" />` : `<span style="font-size:28px;">🪟</span>`}<span>${w.is_minimized ? '已最小化 · 点击恢复' : '实时画面加载中...'}</span></div>
        </div>
      </div>
    `;
  };

  let html = '';
  if (shownWeb.length > 0) {
    html += `
      <div>
        <div class="ov-sec-title"><span>内置无边框网页 (${shownWeb.length})</span></div>
        <div class="overview-grid">${shownWeb.map(renderWebTile).join('')}</div>
      </div>
    `;
  }

  html += `
    <div>
      <div class="ov-sec-title"><span>${escapeHtml(prof.name)}窗口 (${shownApps.length})</span><span>${prof.id === 'all' ? '全部运行中应用' : '当前模式白名单'}</span></div>
      ${shownApps.length > 0
        ? `<div class="overview-grid">${shownApps.map(renderAppTile).join('')}</div>`
        : `<div class="history-empty">当前模式下暂无打开的窗口，可切回「全部」或点右上角回到主舱</div>`}
    </div>
  `;

  const filteredTotal = hiddenWeb.length + hiddenApps.length;
  if (filteredTotal > 0) {
    html += `
      <div>
        <div class="ov-sec-title">
          <span>已过滤的其它窗口 (${filteredTotal})</span>
          <button class="sht-btn" data-toggle-filtered="1">${state.showFilteredInOverview ? '收起' : '展开查看'}</button>
        </div>
        ${state.showFilteredInOverview
          ? `<div class="overview-grid">${hiddenWeb.map(renderWebTile).join('')}${hiddenApps.map(renderAppTile).join('')}</div>`
          : ''}
      </div>
    `;
  }

  body.innerHTML = html;
  renderOverviewDesktopStrip();
}

function renderOverviewDesktopStrip() {
  const strip = document.getElementById('ovDesktopStrip');
  if (!strip) return;
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const activeId = s.active_desktop_id || desks[0]?.id || '';
  const modes = s.mode_profiles || [];
  const gradients = [
    'linear-gradient(135deg, rgba(14,116,144,0.52), rgba(15,23,42,0.92))',
    'linear-gradient(135deg, rgba(124,58,237,0.52), rgba(15,23,42,0.92))',
    'linear-gradient(135deg, rgba(190,24,93,0.48), rgba(15,23,42,0.92))',
    'linear-gradient(135deg, rgba(16,185,129,0.45), rgba(15,23,42,0.92))',
  ];

  const cardsHtml = desks.map((d, idx) => {
    const isActive = d.id === activeId;
    const modeObj = modes.find(m => m.id === d.mode_id);
    const thumbPath = d.wallpaper_preview_path
      || (d.wallpaper_path && d.wallpaper_kind !== 'video' && d.wallpaper_kind !== 'scene' ? d.wallpaper_path : '')
      || modeObj?.wallpaper_preview_path
      || (modeObj?.wallpaper_path && modeObj?.wallpaper_kind !== 'video' && modeObj?.wallpaper_kind !== 'scene' ? modeObj.wallpaper_path : '');
    const isVidWp = !thumbPath && ((d.wallpaper_path && d.wallpaper_kind === 'video') || (modeObj?.wallpaper_path && modeObj?.wallpaper_kind === 'video'));
    const hkBadge = idx < 3 ? `<span class="ov-desk-hk">Alt+${idx + 1}</span>` : `<span class="ov-desk-hk">#${idx + 1}</span>`;
    const wpFlag = d.wallpaper_path ? '🖼 独立壁纸' : (modeObj?.wallpaper_path ? '🎨 模式壁纸' : '');
    const modeOpts = modes.map(m =>
      `<option value="${escapeHtml(m.id)}" ${m.id === d.mode_id ? 'selected' : ''}>${escapeHtml(m.icon)} ${escapeHtml(m.name)}</option>`
    ).join('');
    const isEditing = state.renamingDesktopId === d.id;
    return `
      <div class="ov-desk-card ${isActive ? 'active' : ''}" data-desk-id="${escapeHtml(d.id)}">
        <div class="ov-desk-thumb" style="background:${gradients[idx % gradients.length]};">
          ${thumbPath
            ? `<img src="${escapeHtml(mediaUrl(thumbPath))}" alt="" onerror="this.remove();" />`
            : `<span style="font-size:22px;opacity:0.85;">${escapeHtml(d.icon || '🖥️')}${isVidWp ? ' 🎬' : ''}</span>`}
          ${hkBadge}
          <div class="ov-desk-actions">
            <button class="ov-desk-act" data-desk-wp="${escapeHtml(d.id)}" title="为该桌面独立设置壁纸">🖼</button>
            <button class="ov-desk-act" data-desk-rename="${escapeHtml(d.id)}" title="重命名桌面">✎</button>
            ${desks.length > 1 ? `<button class="ov-desk-act danger" data-desk-del="${escapeHtml(d.id)}" title="删除此桌面">×</button>` : ''}
          </div>
          ${wpFlag ? `<span style="position:absolute;bottom:4px;left:7px;font-size:10px;padding:1px 5px;border-radius:5px;background:rgba(2,6,23,0.68);color:#e2e8f0;">${wpFlag}</span>` : ''}
        </div>
        <div class="ov-desk-meta">
          ${isEditing
            ? `<input class="ov-desk-name-input" data-desk-name-input="${escapeHtml(d.id)}" value="${escapeHtml(d.name)}" />`
            : `<div class="ov-desk-name" title="${escapeHtml(d.name)}">${escapeHtml(d.icon || '🖥️')} ${escapeHtml(d.name)}</div>`}
          <select class="ov-desk-mode-sel" data-desk-mode="${escapeHtml(d.id)}" title="绑定场景模式">${modeOpts}</select>
        </div>
      </div>
    `;
  }).join('');

  strip.innerHTML = cardsHtml + `
    <button class="ov-desk-add" id="btnAddDesktopSpace" title="新建一个独立桌面空间">
      <span style="font-size:22px;line-height:1;">＋</span>
      <span>新建桌面</span>
    </button>
  `;

  if (state.renamingDesktopId) {
    const inp = strip.querySelector(`[data-desk-name-input="${CSS.escape(state.renamingDesktopId)}"]`);
    if (inp) {
      inp.focus();
      inp.select();
    }
  }
}

function activateOverviewEntry(entry) {
  if (!entry) return;
  state.pendingOverviewConfirm = false;
  closeOverview(false);
  if (entry.kind === 'web') post('focus_browser_win', { win_id: entry.data.win_id });
  else post('focus_running_window', { hwnd: entry.data.hwnd, force_focus: true });
}

document.getElementById('overviewBody').addEventListener('click', (e) => {
  const moveHwnd = e.target.closest('[data-ov-move-hwnd]');
  if (moveHwnd) {
    e.stopPropagation();
    const desks = state.config?.settings?.desktop_spaces || [];
    if (desks.length > 1) {
      const curIdx = desks.findIndex(d => d.id === moveHwnd.dataset.curDesk);
      const nextDesk = desks[(curIdx + 1) % desks.length];
      post('assign_window_desktop', { hwnd: Number(moveHwnd.dataset.ovMoveHwnd), desktop_id: nextDesk.id });
    }
    return;
  }
  const moveWeb = e.target.closest('[data-ov-move-web]');
  if (moveWeb) {
    e.stopPropagation();
    const desks = state.config?.settings?.desktop_spaces || [];
    if (desks.length > 1) {
      const curIdx = desks.findIndex(d => d.id === moveWeb.dataset.curDesk);
      const nextDesk = desks[(curIdx + 1) % desks.length];
      post('assign_window_desktop', { browser_id: Number(moveWeb.dataset.ovMoveWeb), desktop_id: nextDesk.id });
    }
    return;
  }
  if (e.target.closest('[data-toggle-filtered]')) {
    state.showFilteredInOverview = !state.showFilteredInOverview;
    renderOverview();
    return;
  }
  const closeWeb = e.target.closest('[data-ov-close-web]');
  if (closeWeb) {
    e.stopPropagation();
    post('close_browser_win', { win_id: Number(closeWeb.dataset.ovCloseWeb) });
    return;
  }
  const closeHwnd = e.target.closest('[data-ov-close-hwnd]');
  if (closeHwnd) {
    e.stopPropagation();
    post('close_running_window', { hwnd: Number(closeHwnd.dataset.ovCloseHwnd) });
    return;
  }
  const tile = e.target.closest('[data-ov-idx]');
  if (tile) {
    const entry = state.overviewFlatEntries[Number(tile.dataset.ovIdx)];
    activateOverviewEntry(entry);
  }
});

// ==================== UNIFIED WIN COMMAND CENTER (Win / Win+Q / Ctrl+K / Ctrl+H) ====================
let searchSelectedIdx = 0;
let searchActiveTab = 'overview'; // 'overview' | 'running' | 'games' | 'web' | 'history' | 'apps'
const SEARCH_TABS_ORDER = ['overview', 'running', 'games', 'web', 'history', 'apps'];

function setSearchTab(tab, keepQuery = false) {
  if (!SEARCH_TABS_ORDER.includes(tab)) tab = 'overview';
  searchActiveTab = tab;
  searchSelectedIdx = 0;
  resetHistoryClearConfirm();
  document.querySelectorAll('#searchTabsBar .search-tab').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.stab === tab);
  });
  const histBar = document.getElementById('searchHistoryToolbar');
  if (histBar) histBar.classList.toggle('hidden', tab !== 'history');
  const inp = document.getElementById('quickSearchInput');
  if (inp) {
    if (!keepQuery) inp.value = '';
    const ph = {
      overview: '搜索运行窗口、游戏、历史剧集、系统设置，或直接吩咐赛博斯...',
      running: '筛选正在运行的软件和内置网页...',
      games: '搜索游戏名称一键启动...',
      web: '搜索影音与常用网站...',
      history: '搜索历史剧名、集数或站点（如：仙逆、雪中悍刀行、腾讯、B站）...',
      apps: '搜索常用软件、系统控制或主舱功能...',
    };
    inp.placeholder = ph[tab] || ph.overview;
  }
  renderQuickSearch();
}

const FLOATING_COCKPIT_MODAL_IDS = [
  'sysmonModal',
  'fileHubModal',
  'controlCenterModal',
  'notifModal',
  'snapHudModal',
  'lanShareModal',
  'calendarModal',
  'orgStudioModal',
];

function isAnyFloatingCockpitOpen() {
  if (document.getElementById('deckPromptModal')?.classList.contains('open')) return true;
  if (document.getElementById('hidConflictDialog')) return true;
  return FLOATING_COCKPIT_MODAL_IDS.some(id => document.getElementById(id)?.classList.contains('open'));
}

function closeAllFloatingModals(exceptId = '') {
  if (exceptId !== 'searchModal') closeSearchModal(true, false);
  if (exceptId !== 'overviewModal') closeOverview(false);
  if (exceptId !== 'settingsDrawer' && document.getElementById('settingsDrawer')?.classList.contains('open')) {
    toggleSettingsDrawer(false);
  }
  if (exceptId !== 'importModal' && document.getElementById('importModal')?.classList.contains('open')) {
    document.getElementById('importModal')?.classList.remove('open');
  }
  if (exceptId !== 'copilotModal' && document.getElementById('copilotModal')?.classList.contains('open')) {
    closeCopilotModal();
  }
  if (exceptId !== 'sysmonModal') closeSysmonCockpit(false);
  if (exceptId !== 'fileHubModal') closeFileHub(false);
  if (exceptId !== 'controlCenterModal') closeControlCenter();
  if (exceptId !== 'notifModal') closeNotifDrawer();
  if (exceptId !== 'snapHudModal') closeSnapHud();
  if (exceptId !== 'lanShareModal') closeLanShareModal();
  if (exceptId !== 'calendarModal') closeCalendarModal();
  if (exceptId !== 'orgStudioModal') closeOrgStudioModal();
}

let deckPromptResolver = null;
function closeDeckPrompt(result = null) {
  const modal = document.getElementById('deckPromptModal');
  modal?.classList.remove('open');
  const fn = deckPromptResolver;
  deckPromptResolver = null;
  if (fn) fn(result);
}
function openDeckPrompt({ title = '请输入名称', defaultValue = '', placeholder = '' } = {}) {
  if (deckPromptResolver) closeDeckPrompt(null);
  const modal = document.getElementById('deckPromptModal');
  const titleEl = document.getElementById('deckPromptTitle');
  const inp = document.getElementById('deckPromptInput');
  if (!modal || !inp) return Promise.resolve(null);
  if (titleEl) titleEl.textContent = title;
  inp.placeholder = placeholder || '';
  inp.value = defaultValue || '';
  modal.classList.add('open');
  setTimeout(() => { inp.focus(); inp.select(); }, 25);
  return new Promise(resolve => { deckPromptResolver = resolve; });
}
document.getElementById('btnDeckPromptCancel')?.addEventListener('click', () => closeDeckPrompt(null));
document.getElementById('btnDeckPromptOk')?.addEventListener('click', () => {
  const val = (document.getElementById('deckPromptInput')?.value || '').trim();
  closeDeckPrompt(val || null);
});
document.getElementById('deckPromptModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'deckPromptModal') closeDeckPrompt(null);
});

function openSearchModal(initialTab = 'overview', prefillQuery = '') {
  closeAllFloatingModals('searchModal');
  post('bring_to_front');
  post('list_running_windows');
  if (!state._appsScanRequested || !Array.isArray(state.apps) || state.apps.length === 0) {
    state._appsScanRequested = true;
    post('scan_apps');
  }
  const modal = document.getElementById('searchModal');
  const wasOpen = modal.classList.contains('open');
  modal.classList.add('open');
  const inp = document.getElementById('quickSearchInput');
  if (inp) inp.value = typeof prefillQuery === 'string' ? prefillQuery : '';
  setSearchTab(initialTab || 'overview', true);
  if (!wasOpen) {
    const card = document.getElementById('searchCard');
    const fx = pickNextModalFx();
    requestAnimationFrame(() => playModalFx(card, 'open', fx));
  }
  if (inp) setTimeout(() => { inp.focus(); if (prefillQuery) inp.select(); }, 35);
}

function closeSearchModal(silent = false, notifyRust = !silent) {
  const modal = document.getElementById('searchModal');
  if (!modal || !modal.classList.contains('open')) return;
  resetHistoryClearConfirm();
  const card = document.getElementById('searchCard');
  if (!silent) playModalFx(card, 'close');
  modal.classList.remove('open');
  if (notifyRust) post('search_dismissed');
}

function executeQuickSearchRow(r) {
  if (!r) return;
  if (r.kind === 'switch_tab') {
    setSearchTab(r.tab, false);
    document.getElementById('quickSearchInput')?.focus();
    return;
  }
  post('search_executed');
  closeSearchModal(false, false);
  if (r.kind === 'running') post('focus_running_window', { hwnd: r.hwnd, force_focus: true });
  else if (r.kind === 'installed_app') post('launch_installed_app', { path: r.path, title: r.title });
  else if (r.kind === 'tray') post('tray_wake', { exe_path: r.exe_path, hidden_hwnd: r.hidden_hwnd, label: r.title });
  else if (r.kind === 'driver') post('open_peripheral_driver', { url: r.url, name: r.title });
  else if (r.kind === 'local_file') {
    if (r.is_dir) openFileHub(r.path);
    else post('fh_open', { path: r.path });
  }
  else if (r.kind === 'browser') post('focus_browser_win', { win_id: r.win_id });
  else if (r.kind === 'sys') {
    if (r.action === 'restart' || r.action === 'shutdown') {
      openPowerPopover(r.action);
    } else {
      post('open_system_action', { action: r.action });
    }
  }
  else if (r.kind === 'deck_cmd') {
    if (r.cmd === 'toggle_ime') post('toggle_ime');
    else if (r.cmd === 'toggle_taskbar') {
      const curHide = state.config?.settings?.hide_taskbar !== false;
      post('toggle_taskbar', { hide: !curHide });
    } else if (r.cmd === 'clear_music_scope') post('clear_music_scope');
    else if (r.cmd === 'toggle_incognito_browser') {
      const next = !state.config?.settings?.browser_incognito_mode;
      saveSettingsPatch({ browser_incognito_mode: next });
      showToast(next ? '🕶 已开启全局无痕浏览（主舱与赛博斯打开网页均不留痕）' : '已关闭全局无痕浏览，恢复正常浏览');
    } else if (r.cmd === 'open_incognito_browser') {
      post('open_web', { item_id: 'builtin-browser', url: 'https://www.bing.com/', incognito: true });
    } else if (r.cmd === 'open_history') openSearchModal('history');
    else if (r.cmd === 'open_sysmon') openSysmonCockpit(false, 'procs');
    else if (r.cmd === 'open_startup') openSysmonCockpit(false, 'startup');
    else if (r.cmd === 'open_ports') openSysmonCockpit(false, 'ports');
    else if (r.cmd === 'open_file_hub') openFileHub('');
    else if (r.cmd === 'open_control_center') openControlCenter();
    else if (r.cmd === 'open_notif') openNotifDrawer();
    else if (r.cmd === 'open_snap_hud') post('snap_open_hud');
    else if (r.cmd === 'open_lan_share') openLanShareModal();
    else if (r.cmd === 'open_calendar') openCalendarModal(r.year, r.month, r.focusIso);
    else if (r.cmd === 'open_org_studio') openOrgStudioModal(false, 'org');
    else if (r.cmd === 'open_creator_studio') openOrgStudioModal(false, 'creator');
    else if (r.cmd === 'open_ai_studio') selectCategory('ai');
    else if (r.cmd === 'open_gemini_ultra') openGeminiUltraWindow();
    else if (r.cmd === 'open_settings') toggleSettingsDrawer(true);
    else if (r.cmd === 'quit_and_restore_windows') openPowerPopover('quit_and_restore_windows');
    else if (r.cmd === 'quit_deck') post('open_system_action', { action: 'quit_deck' });
  } else if (r.kind === 'calendar_event') {
    openCalendarModal(r.year, r.month, r.focusIso);
  } else if (r.kind === 'history') post('open_web', { item_id: r.item_id || 'builtin-browser', url: r.url });
  else if (r.kind === 'browse') post('open_web', { item_id: r.item_id || 'builtin-browser', url: r.url });
  else if (r.kind === 'ai') {
    openCopilotModal(false);
    setTimeout(() => sendCopilotText(r.prompt), 90);
  } else if (r.item) activateItem(r.item);
}

function syncSearchSelectionUI(scroll = true) {
  const box = document.getElementById('quickSearchResults');
  if (!box) return;
  const els = box.querySelectorAll('[data-sidx]');
  els.forEach((el) => {
    const active = Number(el.dataset.sidx) === searchSelectedIdx;
    el.classList.toggle('active', active);
    if (active && scroll) el.scrollIntoView({ block: 'nearest' });
  });
}

function renderPosterCardHtml(it, sidx) {
  const cover = it.cover_path ? mediaUrl(it.cover_path) : '';
  const icon = it.icon_path ? mediaUrl(it.icon_path) : '';
  const accent = escapeHtml(it.accent_color || '#3b82f6');
  const styleBg = cover ? '' : `style="background:linear-gradient(145deg, ${accent}55, rgba(13,18,31,0.95) 85%);"`;
  return `
    <div class="sp-poster-card ${sidx === searchSelectedIdx ? 'active' : ''}" data-sidx="${sidx}" ${styleBg}>
      ${cover ? `<img class="sp-poster-bg" src="${escapeHtml(cover)}" loading="lazy" decoding="async" alt="" />` : ''}
      <div class="sp-poster-scrim"></div>
      ${(!cover && icon) ? `<img class="sp-poster-ico" src="${escapeHtml(icon)}" loading="lazy" decoding="async" alt="" />` : ''}
      <div class="sp-poster-title">${escapeHtml(it.title)}</div>
      <div class="sp-poster-sub">${escapeHtml(it.subtitle || kindLabel(it.kind))}</div>
    </div>`;
}

function renderHistoryItemRowHtml(rv, sidx) {
  const site = detectHistorySite(rv.url);
  const cleanT = cleanHistoryTitle(rv.title, rv.url);
  const shortUrl = (rv.url || '').replace(/^https?:\/\//i, '');
  return `
    <div class="search-row ${sidx === searchSelectedIdx ? 'active' : ''}" data-sidx="${sidx}">
      <div class="sr-lead">
        <span class="history-site-badge site-${site.key}">${site.label}</span>
        <div class="sr-meta">
          <div class="sr-title">${escapeHtml(cleanT)}</div>
          <div class="sr-sub">${escapeHtml(shortUrl)}</div>
        </div>
      </div>
      <div class="sr-right">
        <div class="history-time-col">
          <span class="history-rel">${formatRelTime(rv.visited_at)}</span>
          <span class="history-clock">${formatHistoryClock(rv.visited_at)}</span>
        </div>
        ${site.isVideo ? `<button class="history-edge-btn" data-sp-edge="${sidx}" title="用独立 Edge 4K 影院打开（省内存不卡顿）">🎬 Edge 4K</button>` : ''}
        <button class="history-del-btn" data-sp-del="${sidx}" title="删除此条历史">×</button>
      </div>
    </div>`;
}

const INSTALLED_APP_ALIASES = [
  { re: /微信|wechat|weixin/i, kw: '微信 wx wechat weixin 聊天 社交' },
  { re: /^qq$|tencent.*qq/i, kw: 'qq 企鹅 聊天 社交' },
  { re: /qq音乐|qqmusic/i, kw: 'qq音乐 音乐 听歌 music qqyy' },
  { re: /网易云|cloudmusic/i, kw: '网易云音乐 音乐 听歌 music wyy' },
  { re: /chrome/i, kw: 'chrome 谷歌 浏览器 browser google' },
  { re: /edge/i, kw: 'edge 微软 浏览器 browser' },
  { re: /clash/i, kw: 'clash verge vpn 代理 梯子 翻墙 科学上网' },
  { re: /todesk/i, kw: 'todesk 远程 远控 远程桌面' },
  { re: /antigravity/i, kw: 'antigravity agy 反重力 ai ide' },
  { re: /steam/i, kw: 'steam 蒸汽 游戏平台' },
  { re: /wegame/i, kw: 'wegame 腾讯游戏 lol 瓦 无畏契约' },
  { re: /mchose|迈从/i, kw: 'mchose 迈从 驱动 键盘 鼠标 外设' },
  { re: /压缩|7-?zip|winrar|bandizip/i, kw: '压缩 解压 zip rar' },
  { re: /剪映|capcut/i, kw: '剪映 剪辑 视频 jianying capcut' },
  { re: /kimi/i, kw: 'kimi ai 月之暗面' },
  { re: /zcode|visual studio code|vscode/i, kw: 'code vscode zcode 编辑器 写代码' },
  { re: /blender/i, kw: 'blender 3d 建模 渲染' },
  { re: /钉钉|dingtalk/i, kw: '钉钉 dingtalk 办公' },
  { re: /飞书|feishu/i, kw: '飞书 feishu 办公' },
  { re: /wps|word|excel|powerpoint/i, kw: 'wps office 文档 表格 办公' },
  { re: /obs/i, kw: 'obs 录屏 直播' },
  { re: /photoshop/i, kw: 'photoshop ps 修图 p图' },
  { re: /notepad|记事本/i, kw: '记事本 notepad 文本' },
  { re: /calc|计算器/i, kw: '计算器 calc' },
];

function damerauLevenshtein(a, b) {
  const m = a.length, n = b.length;
  if (m === 0) return n;
  if (n === 0) return m;
  if (Math.abs(m - n) > 2) return 3;
  const dp = Array.from({ length: m + 1 }, () => new Int16Array(n + 1));
  for (let i = 0; i <= m; i++) dp[i][0] = i;
  for (let j = 0; j <= n; j++) dp[0][j] = j;
  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let val = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        val = Math.min(val, dp[i - 2][j - 2] + 1);
      }
      dp[i][j] = val;
    }
  }
  return dp[m][n];
}

function isSubsequenceAscii(q, target) {
  if (q.length < 2 || q.length > target.length) return false;
  let qi = 0;
  for (let ti = 0; ti < target.length && qi < q.length; ti++) {
    if (target[ti] === q[qi]) qi++;
  }
  return qi === q.length;
}

function fuzzyScoreText(q, titleRaw, extraKw = '') {
  if (!q) return 1;
  const title = (titleRaw || '').toLowerCase();
  const extra = (extraKw || '').toLowerCase();
  if (title === q) return 100;
  if (title.startsWith(q)) return 88;
  if (title.includes(q)) return 74;
  if (extra && extra.includes(q)) return 68;

  // Token-level typo tolerance (Damerau-Levenshtein: stean -> steam, chorme -> chrome, wecaht -> wechat, toesk -> todesk)
  const cleanQ = q.replace(/\s+/g, '');
  if (cleanQ.length >= 3 && /^[a-z0-9]+$/.test(cleanQ)) {
    const tokens = `${title} ${extra}`.split(/[^a-z0-9]+/).filter(t => t.length >= 3);
    let best = 0;
    for (const tok of tokens) {
      const dist = damerauLevenshtein(cleanQ, tok);
      if (dist === 1) best = Math.max(best, 64);
      else if (dist === 2 && cleanQ.length >= 5) best = Math.max(best, 54);
      else if (tok.length > cleanQ.length) {
        // Also compare against prefix of longer token (e.g., "antigrv" vs "antigravity")
        const pdist = damerauLevenshtein(cleanQ, tok.slice(0, cleanQ.length));
        if (pdist === 1 && cleanQ.length >= 4) best = Math.max(best, 56);
      }
    }
    if (best > 0) return best;

    // Initials match (e.g. "gc" -> "Google Chrome", "cv" -> "Clash Verge")
    const words = title.split(/[^a-z0-9]+/).filter(Boolean);
    if (words.length >= 2) {
      const initials = words.map(w => w[0]).join('');
      if (initials.startsWith(cleanQ)) return 52;
    }
    // Compact subsequence (e.g. "stm" -> "steam", "tdd" -> "todesk")
    const compactTitle = title.replace(/[^a-z0-9]+/g, '');
    if (cleanQ.length >= 3 && compactTitle.length <= cleanQ.length + 4 && isSubsequenceAscii(cleanQ, compactTitle)) {
      return 46;
    }
  }
  return 0;
}

const spotlightAiCache = new Map();
let spotlightAiTimer = 0;
let spotlightAiReqSeq = 0;

function scheduleSpotlightAiSearch(rawQ, candidates, localStrongCount) {
  const q = rawQ.trim().toLowerCase();
  if (q.length < 2) return;
  const looksLikeUrl = /^https?:\/\//i.test(rawQ) || /^[a-z0-9-]+(\.[a-z]{2,})(\/.*)?$/i.test(rawQ);
  if (looksLikeUrl) return;
  if (localStrongCount >= 2) return;
  if (spotlightAiCache.has(q)) return;
  if (state.spotlightAiInFlightQuery === q) return;

  clearTimeout(spotlightAiTimer);
  spotlightAiTimer = setTimeout(() => {
    const liveRaw = (document.getElementById('quickSearchInput')?.value || '').trim();
    if (liveRaw.toLowerCase() !== q) return;
    if (!document.getElementById('searchModal')?.classList.contains('open')) return;
    const reqId = ++spotlightAiReqSeq;
    state.spotlightAiInFlightQuery = q;
    state.spotlightAiPendingReqId = reqId;
    post('spotlight_ai_search', {
      req_id: reqId,
      query: liveRaw,
      candidates: candidates.slice(0, 120),
    });
    renderQuickSearch();
  }, 260);
}

function scoreInstalledAppMatch(app, q) {
  if (!q) return 1;
  const title = (app.title || '').toLowerCase();
  let extra = '';
  for (const al of INSTALLED_APP_ALIASES) {
    if (al.re.test(title)) extra += ' ' + al.kw;
  }
  const score = fuzzyScoreText(q, title, extra);
  if (score > 0) return score;
  const path = (app.target_path || '').toLowerCase();
  if (path.includes(q)) return 40;
  return 0;
}

function renderQuickSearch() {
  const inp = document.getElementById('quickSearchInput');
  const rawQ = (inp?.value || '').trim();
  const q = rawQ.toLowerCase();
  const box = document.getElementById('quickSearchResults');
  if (!box) return;

  const browsers = state.browserWindows || [];
  const externals = state.runningWindows || [];
  const allItems = (state.config?.items || []).filter(it => !it.hidden);
  const games = allItems.filter(it => it.kind === 'game');
  const videoHubs = allItems.filter(it => it.kind === 'video_hub');
  const webs = [...videoHubs, ...allItems.filter(it => it.kind === 'web')];
  const apps = allItems.filter(it => it.kind !== 'game' && it.kind !== 'web' && it.kind !== 'video_hub');
  const existingTitles = new Set(allItems.map(it => (it.title || '').trim().toLowerCase()));
  const installedApps = (Array.isArray(state.apps) ? state.apps : []).filter(a => {
    const t = (a?.title || '').trim().toLowerCase();
    return t && !existingTitles.has(t) && !t.includes('immersivedeck');
  });
  const visits = (state.config?.recent_visits || []).filter(rv => !isNoiseHistoryUrl(rv.url));

  // Sync live counts on tab pills
  const setCnt = (id, n) => { const el = document.getElementById(id); if (el) el.textContent = n > 0 ? String(n) : ''; };
  setCnt('stabCntRunning', browsers.length + externals.length);
  setCnt('stabCntGames', games.length);
  setCnt('stabCntWeb', webs.length);
  setCnt('stabCntHistory', visits.length);
  setCnt('stabCntApps', apps.length + installedApps.length);

  const restoreBtn = document.getElementById('btnHistoryRestore');
  const savedOpen = (state.config?.last_open_webs || []).filter(rv => !isNoiseHistoryUrl(rv.url));
  if (restoreBtn) {
    restoreBtn.textContent = savedOpen.length > 0 ? `↻ 恢复上次网页 (${savedOpen.length})` : '↻ 恢复上次网页';
  }

  const sysShortcuts = [
    { act: 'explorer', ico: '📁', kw: '文件资源管理器 explorer win+e 磁盘 文件夹', title: '文件资源管理器', sub: 'Win + E' },
    { act: 'settings', ico: '⚙️', kw: '系统设置 windows settings win+i 设置', title: 'Windows 系统设置', sub: 'Win + I' },
    { act: 'display', ico: '🖥️', kw: '显示 分辨率 刷新率 display 160hz 300hz', title: '显示与刷新率', sub: '分辨率 / HDR' },
    { act: 'sound', ico: '🔊', kw: '声音 音频 扬声器 sound 耳机 音响', title: '声音输出设备', sub: '耳机 / 音响' },
    { act: 'bluetooth', ico: '📡', kw: '蓝牙 bluetooth 耳机 手柄 外设', title: '蓝牙与外设', sub: '设备连接' },
    { act: 'network', ico: '🌐', kw: '网络 wifi network 代理 vpn', title: '网络与 Wi-Fi', sub: '连接状态' },
    { act: 'cmd_admin', ico: '🛡️', kw: 'cmd 管理员 admin 命令行 提示符 终端 elevated', title: 'CMD 命令行 (管理员)', sub: '管理员权限终端' },
    { act: 'powershell_admin', ico: '🛡️', kw: 'powershell ps 管理员 admin 终端 命令行 elevated', title: 'PowerShell (管理员)', sub: '管理员权限终端' },
    { act: 'taskmgr', ico: '📊', kw: '任务管理器 taskmgr cpu 内存 进程', title: '任务管理器', sub: '进程与内存' },
    { act: 'lock', ico: '🔒', kw: '锁屏 lock 离开', title: '立即锁屏', sub: '安全离开' },
    { act: 'sleep', ico: '🌙', kw: '睡眠 休眠 待机 sleep suspend', title: '系统睡眠', sub: '低功耗待机' },
    { act: 'restart', ico: '🔄', kw: '重启 重新启动 reboot restart 电源', title: '重启电脑', sub: '需二次确认' },
    { act: 'shutdown', ico: '⏻', kw: '关机 电源 关掉电脑 shutdown poweroff', title: '关机', sub: '需二次确认' },
  ];
  const deckShortcuts = [
    { cmd: 'open_gemini_ultra', ico: '💎', kw: 'gemini ultra 谷歌 网页版 banana 生图 对话 家庭组 会员', title: 'Gemini Ultra (Edge 无边框独立窗)', sub: '直连家庭组 Ultra 会员 · 免 API 费对话与 Nano Banana 生图' },
    { cmd: 'open_ai_studio', ico: '✨', kw: 'ai 工坊 领域 gemini banana nano 生图 画图 修图 配音 tts 语言创作 文案', title: 'AI 工坊 · Gemini & Nano Banana', sub: '语言创作 · 原生生图修图 · 3.8 语音配音 · 反重力炮塔' },
    { cmd: 'open_org_studio', ico: '🏛️', kw: '组织 部门 团队 协作 员工 角色 提示词 活边界 prompt sop org studio 自媒体 独立开发', title: 'Org Studio · 部门协作与提示词维护', sub: '多业务组织 · 部门链路 · 成员活边界与专属 Prompt' },
    { cmd: 'open_creator_studio', ico: '🎬', kw: '创作 流水线 看板 短视频 抖音 小红书 剪映 排障 归因 creator studio 5部门', title: 'Creator Studio · 5部门创作流水线看板', sub: '情报 · 策划 · 声音 · 剪辑 · 运营全链路状态与红灯定位' },
    { cmd: 'open_file_hub', ico: '📁', kw: '文件 文件夹 资源管理器 极速文件台 磁盘 预览 雷达 file explorer alt+e win+e', title: '极速文件台 (Alt+E)', sub: '空格秒预览 · 秒搜文件 · 磁盘空间雷达' },
    { cmd: 'open_control_center', ico: '🎛️', kw: '控制中心 蓝牙 wifi 无线 电源 性能 麦克风 静音 bluetooth power mic', title: '快捷控制中心', sub: 'Wi-Fi · 蓝牙电量 · 电源模式 · 麦克风静音' },
    { cmd: 'open_notif', ico: '🔔', kw: '通知 通知中心 免打扰 消息 notification dnd win+n', title: '系统通知中心 & 免打扰', sub: '查看历史通知 · 游戏桌面自动静默' },
    { cmd: 'open_snap_hud', ico: '⊞', kw: '分屏 吸附 窗口布局 画中画 snap layout alt+w', title: '窗口分屏吸附 (Alt+W)', sub: '14 种 4K 分屏、三列、居中专注与画中画' },
    { cmd: 'open_calendar', ico: '📅', kw: '日历 万年历 农历 国历 公历 生日 过生 过生日 纪念日 节气 节日 身份证 calendar lunar birthday', title: '万年历与生日管家', sub: '身份证公历/农历自动换算今年日期 · 生日倒计时与提前提醒' },
    { cmd: 'open_lan_share', ico: '📱', kw: '手机 快传 局域网 扫码 互传 传文件 lan share qr', title: '手机局域网快传', sub: '扫码零压缩传图/文件 · 文字直达剪贴板' },
    { cmd: 'open_sysmon', ico: '🎚️', kw: '系统监控 混音器 音量 任务管理器 进程 后台 托盘 性能 cpu gpu 内存 sysmon mixer taskmgr win+g alt+g', title: '系统监控与音量混音台 (Alt+G)', sub: '硬件曲线 · 分应用混音 · 智能进程树 · 后台托盘' },
    { cmd: 'open_startup', ico: '🚀', kw: '开机自启 开机启动 启动项 自启动 startup boot todesk', title: '开机自启管理 (Alt+G)', sub: '同步 Windows 启动项与后台守护服务 · 一键开关' },
    { cmd: 'open_ports', ico: '🌐', kw: '端口 占用 网络连接 listen tcp udp port netstat', title: '网络端口与连接查杀 (Alt+G)', sub: '一键查杀占用端口进程' },
    { cmd: 'open_incognito_browser', ico: '🕶', kw: '无痕 隐私 隐身 浏览器 incognito inprivate private browser 秘密', title: '打开无痕浏览器（不留痕）', sub: '独立内存会话 · 不留历史、Cookie 与缓存，关窗即销毁' },
    { cmd: 'toggle_incognito_browser', ico: '🛡️', kw: '无痕 隐私 隐身 模式 开关 incognito inprivate 设置 赛博斯', title: state.config?.settings?.browser_incognito_mode ? '关闭全局无痕浏览模式（当前：开）' : '开启全局无痕浏览模式（当前：关）', sub: '开启后，主舱与赛博斯打开的所有网页自动进入无痕浏览' },
    { cmd: 'open_history', ico: '🕒', kw: '浏览历史 历史记录 刚才看的 追剧 观看记录 history ctrl+h', title: '查看全部浏览历史 (Ctrl+H)', sub: '追剧记录 · 一键内置或 Edge 4K 续播' },
    { cmd: 'toggle_ime', ico: '⌨️', kw: '输入法 中英文 拼音 英文 ime', title: '切换中 / 英文输入法', sub: '主舱快捷功能' },
    { cmd: 'toggle_taskbar', ico: '🪟', kw: '任务栏 隐藏任务栏 显示任务栏 taskbar', title: state.config?.settings?.hide_taskbar !== false ? '临时显示 Windows 任务栏' : '隐藏 Windows 任务栏', sub: '桌面接管开关' },
    { cmd: 'clear_music_scope', ico: '🎵', kw: '音乐 随机播放 清空歌单 随便放', title: '恢复音乐全曲库随机', sub: 'QQ 音乐智能控制' },
    { cmd: 'open_settings', ico: '⚙️', kw: '主舱设置 战略中枢 nexus 壁纸 语音包', title: '打开战略中枢 · NEXUS (Tab)', sub: '壁纸 / 语音包 / 快捷键' },
    { cmd: 'quit_deck', ico: '🚪', kw: '退出 关闭主舱 exit quit', title: '退出 ImmersiveDeck 主舱', sub: '自动恢复 Windows 原生任务栏与 Alt+Tab' },
    { cmd: 'quit_and_restore_windows', ico: '🪟', kw: '恢复 原生 windows 还原 卸载 退出接管 任务栏 restore uninstall native', title: '彻底退回原生 Windows（关闭全部接管与自启）', sub: '恢复原生任务栏 · 原生快捷键 · 屏幕基线 · 取消自启' },
  ];

  const rows = [];
  const pushRow = (r) => { rows.push(r); return rows.length - 1; };

  // MODE A: Structured visual overview when no search query
  if (!q && searchActiveTab === 'overview') {
    const sections = [];

    // 0. Pinned Admin Terminals + WebHID Drivers (Admin-only so it fits cleanly on 1 row!)
    {
      const termDefs = [
        { act: 'cmd_admin', ico: '🛡️', label: 'CMD 管理员' },
        { act: 'powershell_admin', ico: '🛡️', label: 'PowerShell 管理员' },
      ];
      const tChips = termDefs.map(td => {
        const idx = pushRow({ kind: 'sys', action: td.act, title: td.label });
        return `<div class="sp-run-chip ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}"><span class="sp-run-name">${td.ico} ${td.label}</span></div>`;
      }).join('');
      const drvList = Array.isArray(state.config?.peripheral_drivers) ? state.config.peripheral_drivers : [];
      const drvChips = drvList.map(drv => {
        const idx = pushRow({ kind: 'driver', url: drv.url, title: drv.name });
        return `<div class="sp-run-chip is-driver ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}" title="Edge WebHID 独立窗打开 · ${escapeHtml(drv.url)}"><span class="sp-run-name">${escapeHtml(drv.icon || '🎛️')} ${escapeHtml(drv.name)}</span></div>`;
      }).join('');
      sections.push(`
        <div class="sp-section">
          <div class="sp-sec-hdr">
            <span class="sp-sec-title">常用终端与外设驱动 (WebHID)</span>
            <button class="sp-sec-more" data-sp-goto="apps">全部系统工具 ›</button>
          </div>
          <div class="sp-running-strip">${tChips}${drvChips}</div>
        </div>`);
    }

    // 1. Running Windows + Background Tray Residents Strip (supports Pin-to-Front, 2-row compact cap + Expand All!)
    const trays = Array.isArray(state.trayResidents) ? state.trayResidents : [];
    if (browsers.length > 0 || externals.length > 0 || trays.length > 0) {
      const pinnedKeys = getSpPinnedRunningKeys();
      const pinRank = (k) => {
        const i = pinnedKeys.indexOf(k);
        return i >= 0 ? i : 9999;
      };
      const entries = [];
      browsers.forEach(b => {
        const pkey = `web:${(b.title || b.url || '内置网页').trim().toLowerCase()}`;
        entries.push({ type: 'browser', pkey, b });
      });
      externals.forEach(w => {
        const pkey = `app:${(w.process_name || w.title || '').trim().toLowerCase()}`;
        entries.push({ type: 'running', pkey, w });
      });
      trays.forEach((t, ti) => {
        const pkey = `tray:${(t.process_stem || t.display_name || '').trim().toLowerCase()}`;
        entries.push({ type: 'tray', pkey, t, ti });
      });
      entries.sort((a, b) => pinRank(a.pkey) - pinRank(b.pkey));

      const expanded = !!state.spRunningExpanded;
      const chips = entries.map(ent => {
        const isPinned = pinRank(ent.pkey) < 9999;
        const pinBtn = `<button class="sp-run-pin" data-sp-pin-key="${escapeHtml(ent.pkey)}" title="${isPinned ? '取消固定' : '固定到前排'}">${isPinned ? '📌' : '📍'}</button>`;
        if (ent.type === 'browser') {
          const b = ent.b;
          const idx = pushRow({ kind: 'browser', win_id: b.win_id, title: b.title || '内置网页' });
          return `
            <div class="sp-run-chip ${isPinned ? 'is-pinned' : ''} ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
              <span class="sp-run-dot"></span>
              <span class="sp-run-name">🌐 ${escapeHtml(b.title || '内置网页')}</span>
              ${pinBtn}
              <button class="sp-run-close" data-sp-close-web="${b.win_id}" title="关闭">×</button>
            </div>`;
        }
        if (ent.type === 'running') {
          const w = ent.w;
          const idx = pushRow({ kind: 'running', hwnd: w.hwnd, title: w.title });
          const ico = w.icon_path ? `<img class="sp-run-ico" src="${escapeHtml(mediaUrl(w.icon_path))}" alt="" />` : '';
          return `
            <div class="sp-run-chip ${isPinned ? 'is-pinned' : ''} ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}" title="${escapeHtml(w.title)}">
              <span class="sp-run-dot"></span>
              ${ico}
              <span class="sp-run-name">${escapeHtml(w.title)}</span>
              ${pinBtn}
              <button class="sp-run-close" data-sp-close-hwnd="${w.hwnd}" title="关闭窗口">×</button>
            </div>`;
        }
        const t = ent.t;
        const idx = pushRow({ kind: 'tray', exe_path: t.exe_path, hidden_hwnd: t.hidden_hwnd, pids: t.pids, title: t.display_name });
        const ico = t.icon_path ? `<img class="sp-run-ico" src="${escapeHtml(mediaUrl(t.icon_path))}" alt="" />` : '';
        return `
          <div class="sp-run-chip is-tray ${isPinned ? 'is-pinned' : ''} ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}" title="后台驻留 · ${escapeHtml(t.hint || '')} · 点击唤出">
            <span class="sp-run-dot"></span>
            ${ico}
            <span class="sp-run-name">${escapeHtml(t.display_name)} <small style="opacity:.65">后台</small></span>
            ${pinBtn}
            <button class="sp-run-close" data-sp-quit-tray="${ent.ti}" title="彻底退出后台进程">×</button>
          </div>`;
      });
      const totalRun = entries.length;
      sections.push(`
        <div class="sp-section">
          <div class="sp-sec-hdr">
            <span class="sp-sec-title">正在运行 (${browsers.length + externals.length})${trays.length > 0 ? ` · 后台托盘 (${trays.length})` : ''}</span>
            <span class="sp-sec-actions">
              ${totalRun > 5 ? `<button class="sp-sec-more" data-sp-toggle-running="1">${expanded ? '收起为两排 ▴' : `展开所有 (${totalRun}) ▾`}</button>` : ''}
              <button class="sp-sec-more" data-sp-goto="running">列表视图 ›</button>
            </span>
          </div>
          <div class="sp-running-strip ${expanded ? '' : 'is-clamped'}" id="spRunningStrip">${chips.join('')}</div>
        </div>`);
    }

    // 2. Games Poster Grid (top 4)
    if (games.length > 0) {
      const cards = games.slice(0, 4).map(it => {
        const idx = pushRow({ kind: 'item', item: it, title: it.title });
        return renderPosterCardHtml(it, idx);
      }).join('');
      sections.push(`
        <div class="sp-section">
          <div class="sp-sec-hdr">
            <span class="sp-sec-title">常玩游戏</span>
            ${games.length > 4 ? `<button class="sp-sec-more" data-sp-goto="games">全部游戏 (${games.length}) ›</button>` : ''}
          </div>
          <div class="sp-poster-grid sp-poster-compact">${cards}</div>
        </div>`);
    }

    // 3. Streaming / Video Hub Poster Grid right above History (includes 本地高光录像馆 + streaming webs!)
    if (webs.length > 0) {
      const wTop = webs.slice(0, 6);
      const wcards = wTop.map(it => {
        const idx = pushRow({ kind: 'item', item: it, title: it.title });
        return renderPosterCardHtml(it, idx);
      }).join('');
      sections.push(`
        <div class="sp-section">
          <div class="sp-sec-hdr">
            <span class="sp-sec-title">影音网页与本地高光视频</span>
            ${webs.length > 6 ? `<button class="sp-sec-more" data-sp-goto="web">全部影音 (${webs.length}) ›</button>` : ''}
          </div>
          <div class="sp-poster-grid sp-poster-compact ${wTop.length >= 6 ? 'cols-6' : (wTop.length === 5 ? 'cols-5' : '')}">${wcards}</div>
        </div>`);
    }

    // 4. Recent Browsing History Shelf (top 3 concrete titled items so generic site homepages don't crowd episodes!)
    if (visits.length > 0) {
      const isGenericTitle = (rv) => /^(腾讯视频|哔哩哔哩|bilibili|抖音|爱奇艺|优酷|youtube|网页|无标题网页)$/i.test(cleanHistoryTitle(rv.title, rv.url).trim());
      const concrete = visits.filter(rv => isConcreteVideoUrl(rv.url) && !isGenericTitle(rv));
      const previewVisits = (concrete.length >= 3 ? concrete : visits.filter(rv => !isGenericTitle(rv))).slice(0, 3);
      const finalPreview = previewVisits.length > 0 ? previewVisits : visits.slice(0, 3);
      const histRows = finalPreview.map(rv => {
        const idx = pushRow({ kind: 'history', url: rv.url, item_id: rv.item_id || 'builtin-browser', title: cleanHistoryTitle(rv.title, rv.url) });
        return renderHistoryItemRowHtml(rv, idx);
      }).join('');
      sections.push(`
        <div class="sp-section">
          <div class="sp-sec-hdr">
            <span class="sp-sec-title">最近追剧与浏览</span>
            <button class="sp-sec-more" data-sp-goto="history">全部历史 (${visits.length}) ›</button>
          </div>
          <div class="sp-list">${histRows}</div>
        </div>`);
    }

    if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
    box._rows = rows;
    box.innerHTML = sections.join('') || `<div class="history-empty">暂无内容，直接输入关键词搜索或吩咐赛博斯</div>`;
    syncSearchSelectionUI();
    return;
  }

  // MODE B: Specific Tab View (with optional live query filtering!)
  if (searchActiveTab === 'running') {
    const listHtml = [];
    browsers.forEach(b => {
      if (!q || (b.title || '').toLowerCase().includes(q) || (b.url || '').toLowerCase().includes(q)) {
        const idx = pushRow({ kind: 'browser', win_id: b.win_id, title: b.title || '内置网页' });
        listHtml.push(`
          <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
            <div class="sr-lead">
              <span class="sr-glyph">🌐</span>
              <div class="sr-meta">
                <div class="sr-title">${escapeHtml(b.title || '内置网页')}</div>
                <div class="sr-sub">${escapeHtml(b.url || '无边框内置网页')}</div>
              </div>
            </div>
            <div class="sr-right">
              <span class="deck-mode-tag">切回</span>
              <button class="history-del-btn" data-sp-close-web="${b.win_id}" title="关闭">×</button>
            </div>
          </div>`);
      }
    });
    externals.forEach(w => {
      if (!q || w.title.toLowerCase().includes(q) || w.process_name.toLowerCase().includes(q)) {
        const idx = pushRow({ kind: 'running', hwnd: w.hwnd, title: w.title });
        const lead = w.icon_path
          ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(w.icon_path))}" alt="" />`
          : `<span class="sr-glyph">🪟</span>`;
        listHtml.push(`
          <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
            <div class="sr-lead">
              ${lead}
              <div class="sr-meta">
                <div class="sr-title">${escapeHtml(w.title)}</div>
                <div class="sr-sub">正在运行 · ${escapeHtml(w.process_name)}</div>
              </div>
            </div>
            <div class="sr-right">
              <span class="deck-mode-tag">切回</span>
              <button class="history-del-btn" data-sp-close-hwnd="${w.hwnd}" title="关闭窗口">×</button>
            </div>
          </div>`);
      }
    });
    const trays = Array.isArray(state.trayResidents) ? state.trayResidents : [];
    trays.forEach((t, ti) => {
      if (!q || (t.display_name || '').toLowerCase().includes(q) || (t.process_stem || '').toLowerCase().includes(q) || '后台 托盘 tray'.includes(q)) {
        const idx = pushRow({ kind: 'tray', exe_path: t.exe_path, hidden_hwnd: t.hidden_hwnd, pids: t.pids, title: t.display_name });
        const lead = t.icon_path
          ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(t.icon_path))}" alt="" />`
          : `<span class="sr-glyph">🛰️</span>`;
        listHtml.push(`
          <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
            <div class="sr-lead">
              ${lead}
              <div class="sr-meta">
                <div class="sr-title">${escapeHtml(t.display_name)}</div>
                <div class="sr-sub">后台托盘驻留 · ${Math.round(t.total_mem_mb || 0)} MB · ${escapeHtml(t.process_stem)}</div>
              </div>
            </div>
            <div class="sr-right">
              <span class="deck-mode-tag" style="color:#6ee7b7;border-color:rgba(52,211,153,0.35);">唤出</span>
              <button class="history-del-btn" data-sp-quit-tray="${ti}" title="彻底退出后台进程">×</button>
            </div>
          </div>`);
      }
    });
    if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
    box._rows = rows;
    box.innerHTML = listHtml.length > 0
      ? `<div class="sp-list">${listHtml.join('')}</div>`
      : `<div class="history-empty">当前没有匹配的运行中窗口</div>`;
    syncSearchSelectionUI();
    return;
  }

  if (searchActiveTab === 'games' || searchActiveTab === 'web') {
    const src = searchActiveTab === 'games' ? games : webs;
    const filtered = src.filter(it =>
      !q || it.title.toLowerCase().includes(q) || (it.subtitle || '').toLowerCase().includes(q) || (it.target || '').toLowerCase().includes(q)
    );
    const cards = filtered.map(it => {
      const idx = pushRow({ kind: 'item', item: it, title: it.title });
      return renderPosterCardHtml(it, idx);
    }).join('');
    if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
    box._rows = rows;
    box.innerHTML = filtered.length > 0
      ? `<div class="sp-poster-grid">${cards}</div>`
      : `<div class="history-empty">没有找到匹配的${searchActiveTab === 'games' ? '游戏' : '影音网站'}</div>`;
    syncSearchSelectionUI();
    return;
  }

  if (searchActiveTab === 'history') {
    const filtered = visits.filter(rv => {
      const site = detectHistorySite(rv.url);
      if (historyModalFilter === 'video' && !site.isVideo) return false;
      if (historyModalFilter === 'web' && site.isVideo) return false;
      return matchHistoryQuery(rv, q);
    });
    const html = filtered.map(rv => {
      const idx = pushRow({ kind: 'history', url: rv.url, item_id: rv.item_id || 'builtin-browser', title: cleanHistoryTitle(rv.title, rv.url) });
      return renderHistoryItemRowHtml(rv, idx);
    }).join('');
    if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
    box._rows = rows;
    box.innerHTML = filtered.length > 0
      ? `<div class="sp-list">${html}</div>`
      : `<div class="history-empty">${visits.length === 0 ? '暂无内置网页浏览记录，打开腾讯视频、B站、抖音等网页后会自动永久记录。' : '没有匹配的浏览历史，试试搜：仙逆、雪中悍刀行、腾讯、B站'}</div>`;
    syncSearchSelectionUI();
    return;
  }

  if (searchActiveTab === 'apps') {
    const sections = [];
    const filtApps = apps.filter(it =>
      !q || it.title.toLowerCase().includes(q) || (it.subtitle || '').toLowerCase().includes(q) || (it.target || '').toLowerCase().includes(q)
    );
    if (filtApps.length > 0) {
      const appCards = filtApps.map(it => {
        const idx = pushRow({ kind: 'item', item: it, title: it.title });
        return renderPosterCardHtml(it, idx);
      }).join('');
      sections.push(`<div class="sp-section"><div class="sp-sec-hdr"><span class="sp-sec-title">常用软件与工具</span></div><div class="sp-poster-grid">${appCards}</div></div>`);
    }
    const filtInstalled = installedApps
      .map(a => ({ a, score: scoreInstalledAppMatch(a, q) }))
      .filter(x => x.score > 0)
      .sort((x, y) => y.score - x.score || x.a.title.localeCompare(y.a.title, 'zh-CN'))
      .map(x => x.a);
    if (filtInstalled.length > 0) {
      const appTiles = filtInstalled.slice(0, q ? 36 : 48).map(a => {
        const idx = pushRow({ kind: 'installed_app', path: a.target_path, title: a.title });
        const ico = a.icon_path
          ? `<img class="sr-thumb icon" style="width:26px;height:26px;border-radius:7px;flex-shrink:0;" src="${escapeHtml(mediaUrl(a.icon_path))}" alt="" />`
          : `<span class="sp-sys-ico">⚡</span>`;
        return `<div class="sp-sys-tile ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}" title="${escapeHtml(a.target_path)}">${ico}<div class="sp-sys-meta"><div class="sp-sys-title">${escapeHtml(a.title)}</div><div class="sp-sys-sub">本机应用</div></div></div>`;
      }).join('');
      sections.push(`<div class="sp-section"><div class="sp-sec-hdr"><span class="sp-sec-title">本机已安装应用 (${filtInstalled.length})</span></div><div class="sp-sys-grid">${appTiles}</div></div>`);
    }
    const filtDeck = deckShortcuts.filter(d => !q || d.kw.includes(q) || d.title.toLowerCase().includes(q));
    const filtSys = sysShortcuts.filter(s => !q || s.kw.includes(q) || s.title.toLowerCase().includes(q));
    if (filtDeck.length > 0 || filtSys.length > 0) {
      const tiles = [];
      filtDeck.forEach(d => {
        const idx = pushRow({ kind: 'deck_cmd', cmd: d.cmd, title: d.title });
        tiles.push(`<div class="sp-sys-tile ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}"><span class="sp-sys-ico">${d.ico}</span><div class="sp-sys-meta"><div class="sp-sys-title">${escapeHtml(d.title)}</div><div class="sp-sys-sub">${escapeHtml(d.sub)}</div></div></div>`);
      });
      filtSys.forEach(s => {
        const idx = pushRow({ kind: 'sys', action: s.act, title: s.title });
        tiles.push(`<div class="sp-sys-tile ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}"><span class="sp-sys-ico">${s.ico}</span><div class="sp-sys-meta"><div class="sp-sys-title">${escapeHtml(s.title)}</div><div class="sp-sys-sub">${escapeHtml(s.sub)}</div></div></div>`);
      });
      sections.push(`<div class="sp-section"><div class="sp-sec-hdr"><span class="sp-sec-title">系统与主舱控制</span></div><div class="sp-sys-grid">${tiles.join('')}</div></div>`);
    }
    if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
    box._rows = rows;
    box.innerHTML = sections.join('') || `<div class="history-empty">没有匹配的应用或系统功能</div>`;
    syncSearchSelectionUI();
    return;
  }

  // MODE C: Global Live Search (when user types on 'overview')
  const listHtml = [];

  // 0. Birthday & Calendar Upcoming Search ("生日", "过生", "纪念日", "日历", or person's name!)
  const calUpcoming = Array.isArray(state.calendarUpcoming) ? state.calendarUpcoming : [];
  const isBirthdayQuery = /^(生日|过生|过生日|寿|纪念日|农历|日历|万年历|birthday|bday|cal)/i.test(q)
    || q.includes('生日') || q.includes('过生') || q.includes('纪念日') || q.includes('日历');
  if (calUpcoming.length > 0) {
    const matchedCal = calUpcoming.filter(o => {
      if (isBirthdayQuery) return true;
      const hay = `${o.name || ''} ${o.note || ''} ${o.solar_md || ''} ${o.lunar_md || ''} ${o.zodiac || ''}`.toLowerCase();
      return hay.includes(q);
    });
    matchedCal.slice(0, 8).forEach(o => {
      const idx = pushRow({
        kind: 'calendar_event',
        year: o.solar_date?.year,
        month: o.solar_date?.month,
        focusIso: o.solar_iso,
        title: o.name,
      });
      const calLabel = o.occ_calendar === 'lunar' ? '农历' : '公历';
      const kindLabel = o.kind === 'anniversary' ? '纪念日' : o.kind === 'event' ? '日程' : '生日';
      const ageTxt = o.kind === 'birthday' && o.age_turning > 0 ? ` · ${o.age_turning}周岁` : '';
      const badgeTxt = o.days_until === 0 ? '🎉 今天！' : o.days_until === 1 ? '明天过生' : `还有 ${o.days_until} 天`;
      const badgeStyle = o.days_until <= 3
        ? 'color:#ffe4e6;border-color:rgba(251,113,133,0.6);background:rgba(251,113,133,0.22);'
        : 'color:#bae6fd;border-color:rgba(56,189,248,0.4);';
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${o.kind === 'anniversary' ? '💍' : '🎂'}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(o.name)} · ${calLabel}${kindLabel}${ageTxt}</div><div class="sr-sub">今年公历 ${escapeHtml(o.solar_iso)} · 农历 ${escapeHtml(o.lunar_md)} · 出生 ${escapeHtml(o.birth_solar_str)}</div></div></div>
          <span class="deck-mode-tag" style="${badgeStyle}">${badgeTxt}</span>
        </div>`);
    });
  } else if (isBirthdayQuery) {
    const idx = pushRow({ kind: 'deck_cmd', cmd: 'open_calendar', title: '万年历与生日管家' });
    listHtml.push(`
      <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
        <div class="sr-lead"><span class="sr-glyph">🎂</span><div class="sr-meta"><div class="sr-title">添加第一个生日 / 纪念日</div><div class="sr-sub">支持填身份证日期并自动换算今年公历与农历</div></div></div>
        <span class="deck-mode-tag">打开日历</span>
      </div>`);
  }

  const prioritizedSys = new Set();
  const isTerminalQuery = /^(cmd|ps|powershell|admin|终端|命令行|管理员|提示符)/i.test(q) || q.includes('管理员') || q.includes('cmd') || q.includes('powershell');
  if (isTerminalQuery) {
    sysShortcuts.forEach(s => {
      if ((s.act === 'cmd_admin' || s.act === 'powershell_admin' || s.act === 'cmd' || s.act === 'powershell') && (s.kw.includes(q) || s.title.toLowerCase().includes(q))) {
        prioritizedSys.add(s.act);
        const idx = pushRow({ kind: 'sys', action: s.act, title: s.title });
        listHtml.push(`
          <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
            <div class="sr-lead"><span class="sr-glyph">${s.ico}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(s.title)}</div><div class="sr-sub">Windows 系统 · ${escapeHtml(s.sub)}</div></div></div>
            <span class="deck-mode-tag">${s.act.includes('admin') ? '管理员直达' : '系统直达'}</span>
          </div>`);
      }
    });
  }
  const drvList = Array.isArray(state.config?.peripheral_drivers) ? state.config.peripheral_drivers : [];
  drvList.forEach(drv => {
    const hay = `${drv.name || ''} ${drv.url || ''} ${drv.keywords || ''} ${drv.device_type || ''} 驱动 driver 外设`.toLowerCase();
    if (hay.includes(q)) {
      const idx = pushRow({ kind: 'driver', url: drv.url, title: drv.name });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${escapeHtml(drv.icon || '🎛️')}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(drv.name)}</div><div class="sr-sub">外设网页驱动 · ${escapeHtml(drv.url)}</div></div></div>
          <span class="deck-mode-tag">Edge WebHID</span>
        </div>`);
    }
  });
  const traysSearch = Array.isArray(state.trayResidents) ? state.trayResidents : [];
  traysSearch.forEach((t, ti) => {
    const wxMatch = (q === 'wx' && /weixin|wechat|微信/i.test(`${t.process_stem} ${t.display_name}`));
    if (wxMatch || (t.display_name || '').toLowerCase().includes(q) || (t.process_stem || '').toLowerCase().includes(q) || q.includes('后台') || q.includes('托盘')) {
      const idx = pushRow({ kind: 'tray', exe_path: t.exe_path, hidden_hwnd: t.hidden_hwnd, pids: t.pids, title: t.display_name });
      const lead = t.icon_path ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(t.icon_path))}" alt="" />` : `<span class="sr-glyph">🛰️</span>`;
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(t.display_name)}</div><div class="sr-sub">后台托盘驻留 · ${Math.round(t.total_mem_mb || 0)} MB · 点击唤出</div></div></div>
          <div class="sr-right">
            <span class="deck-mode-tag" style="color:#6ee7b7;border-color:rgba(52,211,153,0.35);">后台唤出</span>
            <button class="history-del-btn" data-sp-quit-tray="${ti}" title="彻底退出">×</button>
          </div>
        </div>`);
    }
  });
  browsers.forEach(b => {
    if ((b.title || '').toLowerCase().includes(q) || (b.url || '').toLowerCase().includes(q)) {
      const idx = pushRow({ kind: 'browser', win_id: b.win_id, title: b.title || '网页' });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">🌐</span><div class="sr-meta"><div class="sr-title">内置 · ${escapeHtml(b.title || '网页')}</div><div class="sr-sub">${escapeHtml(b.url || '')}</div></div></div>
          <span class="deck-mode-tag">切回窗口</span>
        </div>`);
    }
  });
  externals.forEach(w => {
    if (w.title.toLowerCase().includes(q) || w.process_name.toLowerCase().includes(q)) {
      const idx = pushRow({ kind: 'running', hwnd: w.hwnd, title: w.title });
      const lead = w.icon_path ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(w.icon_path))}" alt="" />` : `<span class="sr-glyph">🪟</span>`;
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(w.title)}</div><div class="sr-sub">正在运行 · ${escapeHtml(w.process_name)}</div></div></div>
          <span class="deck-mode-tag">切回窗口</span>
        </div>`);
    }
  });
  // Build compact candidate catalog for DeepSeek semantic/typo fallback
  const aiCatalog = [];
  const aiLookup = new Map();
  allItems.forEach(it => {
    const cid = `item:${it.id}`;
    aiCatalog.push({ id: cid, n: it.title, k: it.kind });
    aiLookup.set(cid, { kind: 'item', item: it });
  });
  installedApps.forEach(a => {
    const cid = `app:${a.title}`;
    aiCatalog.push({ id: cid, n: a.title, k: 'app' });
    aiLookup.set(cid, { kind: 'installed_app', app: a });
  });
  drvList.forEach(drv => {
    const cid = `drv:${drv.name}`;
    aiCatalog.push({ id: cid, n: drv.name, k: 'driver' });
    aiLookup.set(cid, { kind: 'driver', drv });
  });
  deckShortcuts.forEach(d => {
    const cid = `deck:${d.cmd}`;
    aiCatalog.push({ id: cid, n: d.title, k: 'tool' });
    aiLookup.set(cid, { kind: 'deck_cmd', d });
  });
  sysShortcuts.forEach(s => {
    const cid = `sys:${s.act}`;
    aiCatalog.push({ id: cid, n: s.title, k: 'sys' });
    aiLookup.set(cid, { kind: 'sys', s });
  });

  const shownAiKeys = new Set();
  let localStrongHits = 0;

  allItems.forEach(it => {
    const sc = fuzzyScoreText(q, it.title, `${it.subtitle || ''} ${it.target || ''}`);
    if (sc > 0) {
      if (sc >= 70) localStrongHits++;
      shownAiKeys.add(`item:${it.id}`);
      const idx = pushRow({ kind: 'item', item: it, title: it.title });
      const imgPath = it.cover_path || it.icon_path;
      const lead = imgPath
        ? `<img class="sr-thumb ${it.cover_path ? '' : 'icon'}" src="${escapeHtml(mediaUrl(imgPath))}" alt="" />`
        : `<span class="sr-glyph">${it.kind === 'game' ? '🎮' : it.kind === 'web' ? '🌐' : '⚡'}</span>`;
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(it.title)}</div><div class="sr-sub">${escapeHtml(kindLabel(it.kind))}${it.subtitle ? ' · ' + escapeHtml(it.subtitle) : ''}${sc < 70 ? ' · 模糊纠错' : ''}</div></div></div>
          <span class="deck-mode-tag">打开</span>
        </div>`);
    }
  });
  const installedHits = installedApps
    .map(a => ({ a, score: scoreInstalledAppMatch(a, q) }))
    .filter(x => x.score > 0)
    .sort((x, y) => y.score - x.score || x.a.title.localeCompare(y.a.title, 'zh-CN'))
    .slice(0, 10);
  installedHits.forEach(({ a, score }) => {
    if (score >= 70) localStrongHits++;
    shownAiKeys.add(`app:${a.title}`);
    const idx = pushRow({ kind: 'installed_app', path: a.target_path, title: a.title });
    const lead = a.icon_path
      ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(a.icon_path))}" alt="" />`
      : `<span class="sr-glyph">⚡</span>`;
    listHtml.push(`
      <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
        <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(a.title)}</div><div class="sr-sub">本机已安装应用${score < 68 ? ' · 模糊纠错匹配' : ''}</div></div></div>
        <span class="deck-mode-tag">${score < 68 ? '智能纠错' : '启动应用'}</span>
      </div>`);
  });

  // DeepSeek semantic / fuzzy rescue results (cached or freshly returned!)
  const aiMatches = spotlightAiCache.get(q) || [];
  aiMatches.forEach(m => {
    if (shownAiKeys.has(m.id)) return;
    const entry = aiLookup.get(m.id);
    if (!entry) return;
    shownAiKeys.add(m.id);
    if (entry.kind === 'installed_app') {
      const a = entry.app;
      const idx = pushRow({ kind: 'installed_app', path: a.target_path, title: a.title });
      const lead = a.icon_path
        ? `<img class="sr-thumb icon" src="${escapeHtml(mediaUrl(a.icon_path))}" alt="" />`
        : `<span class="sr-glyph">⚡</span>`;
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(a.title)}</div><div class="sr-sub">DeepSeek 语义联想 · ${escapeHtml(m.reason || '本机应用')}</div></div></div>
          <span class="deck-mode-tag" style="color:#c4b5fd;border-color:rgba(167,139,250,0.42);">✦ DeepSeek</span>
        </div>`);
    } else if (entry.kind === 'item') {
      const it = entry.item;
      const idx = pushRow({ kind: 'item', item: it, title: it.title });
      const imgPath = it.cover_path || it.icon_path;
      const lead = imgPath
        ? `<img class="sr-thumb ${it.cover_path ? '' : 'icon'}" src="${escapeHtml(mediaUrl(imgPath))}" alt="" />`
        : `<span class="sr-glyph">✨</span>`;
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead">${lead}<div class="sr-meta"><div class="sr-title">${escapeHtml(it.title)}</div><div class="sr-sub">DeepSeek 语义联想 · ${escapeHtml(m.reason || kindLabel(it.kind))}</div></div></div>
          <span class="deck-mode-tag" style="color:#c4b5fd;border-color:rgba(167,139,250,0.42);">✦ DeepSeek</span>
        </div>`);
    } else if (entry.kind === 'driver') {
      const drv = entry.drv;
      const idx = pushRow({ kind: 'driver', url: drv.url, title: drv.name });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${escapeHtml(drv.icon || '🎛️')}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(drv.name)}</div><div class="sr-sub">DeepSeek 语义联想 · ${escapeHtml(m.reason || '外设驱动')}</div></div></div>
          <span class="deck-mode-tag" style="color:#c4b5fd;border-color:rgba(167,139,250,0.42);">✦ DeepSeek</span>
        </div>`);
    } else if (entry.kind === 'deck_cmd') {
      const d = entry.d;
      const idx = pushRow({ kind: 'deck_cmd', cmd: d.cmd, title: d.title });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${d.ico}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(d.title)}</div><div class="sr-sub">DeepSeek 语义联想 · ${escapeHtml(m.reason || d.sub)}</div></div></div>
          <span class="deck-mode-tag" style="color:#c4b5fd;border-color:rgba(167,139,250,0.42);">✦ DeepSeek</span>
        </div>`);
    } else if (entry.kind === 'sys') {
      const s = entry.s;
      const idx = pushRow({ kind: 'sys', action: s.act, title: s.title });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${s.ico}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(s.title)}</div><div class="sr-sub">DeepSeek 语义联想 · ${escapeHtml(m.reason || s.sub)}</div></div></div>
          <span class="deck-mode-tag" style="color:#c4b5fd;border-color:rgba(167,139,250,0.42);">✦ DeepSeek</span>
        </div>`);
    }
  });
  if (q.length >= 2) {
    scheduleSpotlightAiSearch(rawQ, aiCatalog, localStrongHits);
    if (state.spotlightAiInFlightQuery === q && listHtml.length === 0) {
      listHtml.push(`<div style="padding:8px 14px;font-size:12px;color:#c4b5fd;opacity:0.86;">✦ DeepSeek 正在语义模糊联想「${escapeHtml(rawQ)}」...</div>`);
    }
  }
  const histHits = visits.filter(rv => matchHistoryQuery(rv, q));
  histHits.sort((a, b) => Number(isConcreteVideoUrl(b.url)) - Number(isConcreteVideoUrl(a.url)));
  histHits.slice(0, 8).forEach(rv => {
    const idx = pushRow({ kind: 'history', url: rv.url, item_id: rv.item_id || 'builtin-browser', title: cleanHistoryTitle(rv.title, rv.url) });
    listHtml.push(renderHistoryItemRowHtml(rv, idx));
  });
  if (q.length >= 2) {
    scheduleSpotlightFileSearch(q);
    if (state.spotlightFileQuery === q && Array.isArray(state.spotlightFileHits)) {
      state.spotlightFileHits.slice(0, 6).forEach(f => {
        const idx = pushRow({ kind: 'local_file', path: f.path, is_dir: f.is_dir, title: f.name });
        listHtml.push(`
          <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
            <div class="sr-lead"><span class="sr-glyph">${fhKindIcon(f.kind)}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(f.name)}</div><div class="sr-sub">本地${f.is_dir ? '文件夹' : '文件'} · ${escapeHtml(f.path)}</div></div></div>
            <span class="deck-mode-tag">${f.is_dir ? '文件台打开' : '打开文件'}</span>
          </div>`);
      });
    }
  }
  deckShortcuts.forEach(d => {
    if (d.kw.includes(q) || d.title.toLowerCase().includes(q)) {
      const idx = pushRow({ kind: 'deck_cmd', cmd: d.cmd, title: d.title });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${d.ico}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(d.title)}</div><div class="sr-sub">${escapeHtml(d.sub)}</div></div></div>
          <span class="deck-mode-tag">主舱功能</span>
        </div>`);
    }
  });
  sysShortcuts.forEach(s => {
    if (prioritizedSys.has(s.act)) return;
    if (s.kw.includes(q) || s.title.toLowerCase().includes(q)) {
      const idx = pushRow({ kind: 'sys', action: s.act, title: s.title });
      listHtml.push(`
        <div class="search-row ${idx === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx}">
          <div class="sr-lead"><span class="sr-glyph">${s.ico}</span><div class="sr-meta"><div class="sr-title">${escapeHtml(s.title)}</div><div class="sr-sub">Windows 系统 · ${escapeHtml(s.sub)}</div></div></div>
          <span class="deck-mode-tag">系统直达</span>
        </div>`);
    }
  });
  if (rawQ) {
    const looksLikeUrl = /^https?:\/\//i.test(rawQ) || /^[a-z0-9-]+(\.[a-z]{2,})(\/.*)?$/i.test(rawQ);
    const targetUrl = looksLikeUrl
      ? (/^https?:\/\//i.test(rawQ) ? rawQ : `https://${rawQ}`)
      : `https://www.bing.com/search?q=${encodeURIComponent(rawQ)}`;
    const incogMode = !!state.config?.settings?.browser_incognito_mode;
    const idx1 = pushRow({ kind: 'browse', url: targetUrl, title: rawQ });
    listHtml.push(`
      <div class="search-row ${idx1 === searchSelectedIdx ? 'active' : ''}" data-sidx="${idx1}">
        <div class="sr-lead"><span class="sr-glyph">${incogMode ? '🕶' : (looksLikeUrl ? '🌐' : '🔍')}</span><div class="sr-meta"><div class="sr-title">${incogMode ? (looksLikeUrl ? `无痕打开网址：${escapeHtml(rawQ)}` : `无痕浏览器搜：「${escapeHtml(rawQ)}」`) : (looksLikeUrl ? `打开网址：${escapeHtml(rawQ)}` : `内置浏览器搜：「${escapeHtml(rawQ)}」`)}</div><div class="sr-sub">${incogMode ? '🕶 无痕模式已开 · 不留历史与 Cookie · ' : ''}${escapeHtml(targetUrl)}</div></div></div>
        <span class="deck-mode-tag" ${incogMode ? 'style="color:#e9d5ff;border-color:rgba(192,132,252,0.55);"' : ''}>${incogMode ? '🕶 无痕直达' : '极速浏览'}</span>
      </div>`);
    if (!looksLikeUrl) {
      const idxAi = pushRow({ kind: 'ai', prompt: rawQ, title: rawQ });
      listHtml.push(`
        <div class="search-row ${idxAi === searchSelectedIdx ? 'active' : ''}" data-sidx="${idxAi}">
          <div class="sr-lead"><span class="sr-glyph">🎙</span><div class="sr-meta"><div class="sr-title">交给赛博斯执行：「${escapeHtml(rawQ)}」</div><div class="sr-sub">智能执行、点歌、找剧或控制电脑</div></div></div>
          <span class="deck-mode-tag">赛博斯</span>
        </div>`);
    }
  }

  if (searchSelectedIdx >= rows.length) searchSelectedIdx = 0;
  box._rows = rows;
  box.innerHTML = listHtml.length > 0
    ? `<div class="sp-list">${listHtml.join('')}</div>`
    : `<div class="history-empty">没有匹配结果</div>`;
  syncSearchSelectionUI();
}

function formatRelTime(epochSec) {
  if (!epochSec) return '';
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - Number(epochSec));
  if (diff < 60) return '刚刚';
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  return `${Math.floor(diff / 86400)} 天前`;
}

function formatHistoryClock(epochSec) {
  if (!epochSec) return '';
  const d = new Date(Number(epochSec) * 1000);
  if (Number.isNaN(d.getTime())) return '';
  const now = new Date();
  const pad = n => String(n).padStart(2, '0');
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const sameDay = d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
  if (sameDay) return `今天 ${hm}`;
  const yest = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (d.getFullYear() === yest.getFullYear() && d.getMonth() === yest.getMonth() && d.getDate() === yest.getDate()) {
    return `昨天 ${hm}`;
  }
  return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${hm}`;
}

function isNoiseHistoryUrl(url) {
  const u = (url || '').trim().toLowerCase();
  if (!u || (!u.startsWith('http://') && !u.startsWith('https://'))) return true;
  if (u.startsWith('http://127.0.0.1') || u.startsWith('http://localhost')) return true;
  return [
    'personal-center-header/pages/browser',
    'transfer_login_page',
    'accounts.google.com/o/oauth2',
    'accounts.google.com/v3/signin',
    'graph.qq.com/oauth',
    'xui.ptlogin2.qq.com',
    'ssl.ptlogin2.qq.com',
    'passport.bilibili.com/login',
    'sso.douyin.com',
    '/oauth/authorize',
    'about:blank',
  ].some(m => u.includes(m));
}

function detectHistorySite(url) {
  const u = (url || '').toLowerCase();
  if (u.includes('v.qq.com') || u.includes('film.qq.com')) return { key: 'tencent', label: '腾讯视频', isVideo: true };
  if (u.includes('bilibili.com')) return { key: 'bilibili', label: 'B站', isVideo: true };
  if (u.includes('douyin.com')) return { key: 'douyin', label: '抖音', isVideo: true };
  if (u.includes('iqiyi.com')) return { key: 'iqiyi', label: '爱奇艺', isVideo: true };
  if (u.includes('youku.com')) return { key: 'youku', label: '优酷', isVideo: true };
  if (u.includes('youtube.com') || u.includes('youtu.be')) return { key: 'youtube', label: 'YouTube', isVideo: true };
  if (u.includes('mgtv.com')) return { key: 'mgtv', label: '芒果TV', isVideo: true };
  return { key: 'web', label: '网页', isVideo: false };
}

function isConcreteVideoUrl(url) {
  const u = (url || '').toLowerCase();
  return u.includes('/x/cover/') || u.includes('/x/page/') || u.includes('/video/bv')
    || u.includes('/bangumi/play/') || u.includes('watch?v=') || u.includes('/v_')
    || u.includes('modal_id=');
}

function cleanHistoryTitle(rawTitle, url) {
  let s = (rawTitle || '').trim();
  const suffixes = [
    '_动漫_高清完整版视频在线观看_腾讯视频',
    '_电视剧_高清完整版视频在线观看_腾讯视频',
    '_电影_高清完整版视频在线观看_腾讯视频',
    '_综艺_高清完整版视频在线观看_腾讯视频',
    '_高清完整版视频在线观看_腾讯视频',
    '_完整版视频在线观看_腾讯视频',
    '_1080P在线观看平台_腾讯视频',
    '_腾讯视频',
    '-腾讯视频',
    '_哔哩哔哩_bilibili',
    '-哔哩哔哩',
    ' - 抖音',
    '-抖音',
    '-高清完整正版视频在线观看-优酷',
    '-爱奇艺',
    ' - YouTube',
  ];
  for (const suf of suffixes) {
    if (s.endsWith(suf)) s = s.slice(0, -suf.length).trim();
  }
  s = s.replace(/_/g, ' ').replace(/\s+/g, ' ').trim();
  if (!s || s === '无标题网页') {
    return `${detectHistorySite(url).label} · ${(url || '').replace(/^https?:\/\//i, '').slice(0, 42)}`;
  }
  return s;
}

function normalizeHistorySearchToken(str) {
  return (str || '').toLowerCase()
    .replace(/第十集/g, '10').replace(/第九集/g, '9').replace(/第八集/g, '8')
    .replace(/第七集/g, '7').replace(/第六集/g, '6').replace(/第五集/g, '5')
    .replace(/第四集/g, '4').replace(/第三集/g, '3').replace(/第二集/g, '2').replace(/第一集/g, '1')
    .replace(/第0?(\d+)集/g, '$1')
    .replace(/[\s_\-·]+/g, '');
}

function matchHistoryQuery(rv, q) {
  const cleanQ = (q || '').trim().toLowerCase();
  if (!cleanQ) return true;
  const site = detectHistorySite(rv.url);
  const cleanT = cleanHistoryTitle(rv.title, rv.url);
  const hay = `${cleanT} ${rv.title || ''} ${rv.url || ''} ${site.label}`.toLowerCase();
  if (hay.includes(cleanQ)) return true;
  const normHay = normalizeHistorySearchToken(hay);
  const parts = cleanQ.split(/\s+/).filter(Boolean).map(normalizeHistorySearchToken).filter(Boolean);
  return parts.length > 0 && parts.every(p => normHay.includes(p));
}

let historyModalFilter = 'all';
let historyClearConfirmTimer = null;
let hubClearConfirmTimer = null;

function resetHistoryClearConfirm() {
  if (historyClearConfirmTimer) {
    clearTimeout(historyClearConfirmTimer);
    historyClearConfirmTimer = null;
  }
  const btn = document.getElementById('btnHistoryClearAll');
  if (btn) {
    btn.dataset.armed = '';
    btn.textContent = '清空全部';
    btn.style.color = 'rgba(255,180,190,0.82)';
  }
}

function openHistoryModal(prefillQuery = '') {
  openSearchModal('history', prefillQuery || '');
}

function closeHistoryModal() {
  if (searchActiveTab === 'history') closeSearchModal();
}

function renderHistoryModal() {
  if (document.getElementById('searchModal')?.classList.contains('open')) {
    renderQuickSearch();
  }
}

document.getElementById('btnOpenHistory')?.addEventListener('click', () => openSearchModal('history'));
document.getElementById('btnOpenFullHistory')?.addEventListener('click', () => openSearchModal('history'));
document.getElementById('searchTabsBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-stab]');
  if (!btn) return;
  setSearchTab(btn.dataset.stab, true);
  document.getElementById('quickSearchInput')?.focus();
});
document.getElementById('historyFilterRow')?.addEventListener('click', (e) => {
  const pill = e.target.closest('[data-hfilter]');
  if (!pill) return;
  historyModalFilter = pill.dataset.hfilter || 'all';
  document.querySelectorAll('#historyFilterRow .history-filter-pill').forEach(el => {
    el.classList.toggle('active', el === pill);
  });
  renderQuickSearch();
});
function getSpPinnedRunningKeys() {
  try {
    const arr = JSON.parse(localStorage.getItem('imdeck_sp_pinned_running') || '[]');
    return Array.isArray(arr) ? arr : [];
  } catch {
    return [];
  }
}
function toggleSpPinnedRunningKey(key) {
  if (!key) return false;
  const cur = getSpPinnedRunningKeys();
  const idx = cur.indexOf(key);
  let pinnedNow = false;
  if (idx >= 0) {
    cur.splice(idx, 1);
  } else {
    cur.unshift(key);
    pinnedNow = true;
  }
  try { localStorage.setItem('imdeck_sp_pinned_running', JSON.stringify(cur.slice(0, 32))); } catch {}
  return pinnedNow;
}

document.getElementById('quickSearchResults')?.addEventListener('click', (e) => {
  const box = e.currentTarget;
  const rows = box?._rows || [];
  const toggleRunBtn = e.target.closest('[data-sp-toggle-running]');
  if (toggleRunBtn) {
    e.stopPropagation();
    state.spRunningExpanded = !state.spRunningExpanded;
    renderQuickSearch();
    return;
  }
  const pinRunBtn = e.target.closest('[data-sp-pin-key]');
  if (pinRunBtn) {
    e.stopPropagation();
    const pinnedNow = toggleSpPinnedRunningKey(pinRunBtn.dataset.spPinKey);
    showToast(pinnedNow ? '📌 已固定到「正在运行」前排' : '已取消固定');
    renderQuickSearch();
    return;
  }
  const gotoBtn = e.target.closest('[data-sp-goto]');
  if (gotoBtn) {
    e.stopPropagation();
    setSearchTab(gotoBtn.dataset.spGoto, false);
    document.getElementById('quickSearchInput')?.focus();
    return;
  }
  const closeWeb = e.target.closest('[data-sp-close-web]');
  if (closeWeb) {
    e.stopPropagation();
    post('close_browser_win', { win_id: Number(closeWeb.dataset.spCloseWeb) });
    return;
  }
  const closeHwnd = e.target.closest('[data-sp-close-hwnd]');
  if (closeHwnd) {
    e.stopPropagation();
    post('close_running_window', { hwnd: Number(closeHwnd.dataset.spCloseHwnd) });
    return;
  }
  const quitTray = e.target.closest('[data-sp-quit-tray]');
  if (quitTray) {
    e.stopPropagation();
    const t = (state.trayResidents || [])[Number(quitTray.dataset.spQuitTray)];
    if (t) post('tray_quit', { pids: t.pids || [], label: t.display_name || t.process_stem });
    return;
  }
  const delBtn = e.target.closest('[data-sp-del]');
  if (delBtn) {
    e.stopPropagation();
    const r = rows[Number(delBtn.dataset.spDel)];
    if (r?.url) post('delete_recent_visit', { url: r.url });
    return;
  }
  const edgeBtn = e.target.closest('[data-sp-edge]');
  if (edgeBtn) {
    e.stopPropagation();
    const r = rows[Number(edgeBtn.dataset.spEdge)];
    if (r?.url) {
      closeSearchModal();
      post('open_web_in_edge', { item_id: r.item_id || 'builtin-browser', url: r.url, title: r.title || '' });
      showToast('🎬 正在用 Edge 超清影院模式打开...');
    }
    return;
  }
  const itemEl = e.target.closest('[data-sidx]');
  if (!itemEl) return;
  executeQuickSearchRow(rows[Number(itemEl.dataset.sidx)]);
});
document.getElementById('quickSearchResults')?.addEventListener('mouseover', (e) => {
  const itemEl = e.target.closest('[data-sidx]');
  if (!itemEl) return;
  const idx = Number(itemEl.dataset.sidx);
  if (!Number.isNaN(idx) && idx !== searchSelectedIdx) {
    searchSelectedIdx = idx;
    syncSearchSelectionUI(false);
  }
});
document.getElementById('btnHistoryRestore')?.addEventListener('click', () => {
  closeSearchModal();
  post('restore_last_webs');
});
document.getElementById('btnHistoryClearAll')?.addEventListener('click', (e) => {
  const btn = e.currentTarget;
  if (btn.dataset.armed === '1') {
    resetHistoryClearConfirm();
    post('clear_recent_visits');
    showToast('🗑 已清空全部浏览历史');
  } else {
    btn.dataset.armed = '1';
    btn.textContent = '再点确认清空';
    btn.style.color = '#fda4af';
    historyClearConfirmTimer = setTimeout(resetHistoryClearConfirm, 4000);
  }
});

function renderHubHistory() {
  const list = document.getElementById('hubHistoryList');
  const restoreBtn = document.getElementById('btnRestoreWebs');
  const savedOpen = (state.config?.last_open_webs || []).filter(rv => !isNoiseHistoryUrl(rv.url));
  if (restoreBtn) {
    restoreBtn.textContent = savedOpen.length > 0
      ? `↻ 恢复上次网页 (${savedOpen.length})`
      : '↻ 恢复上次网页';
  }
  if (!list) return;
  const visits = (state.config?.recent_visits || []).filter(rv => !isNoiseHistoryUrl(rv.url));
  if (visits.length === 0) {
    list._items = [];
    list.innerHTML = `<div style="font-size:12px;color:rgba(255,255,255,0.38);padding:8px 4px;">暂无内置网页浏览记录，打开抖音/B站/腾讯视频等网页后会自动永久记录。</div>`;
    return;
  }
  const top = visits.slice(0, 30);
  list._items = top;
  list.innerHTML = top.map((rv, idx) => {
    const site = detectHistorySite(rv.url);
    const cleanT = cleanHistoryTitle(rv.title, rv.url);
    return `
    <div class="hub-history-row" data-hidx="${idx}">
      <span class="history-site-badge site-${site.key}">${site.label}</span>
      <div style="min-width:0;flex:1;">
        <div class="hub-history-title">${escapeHtml(cleanT)}</div>
        <div class="hub-history-url">${escapeHtml((rv.url || '').replace(/^https?:\/\//i, ''))}</div>
      </div>
      <div class="hub-history-right">
        <span class="hub-history-time">${formatRelTime(rv.visited_at)}</span>
        ${site.isVideo ? `<button class="history-edge-btn" data-hub-edge="${idx}" style="padding:3px 7px;font-size:10.5px;" title="Edge 4K 影院模式打开">Edge 4K</button>` : ''}
        <button class="history-del-btn" data-hub-del="${idx}" style="width:22px;height:22px;font-size:12px;" title="删除">×</button>
      </div>
    </div>`;
  }).join('');
}

document.getElementById('hubHistoryList')?.addEventListener('click', (e) => {
  const list = e.currentTarget;
  const items = list?._items || [];
  const delBtn = e.target.closest('[data-hub-del]');
  if (delBtn) {
    e.stopPropagation();
    const rv = items[Number(delBtn.dataset.hubDel)];
    if (rv) post('delete_recent_visit', { url: rv.url });
    return;
  }
  const edgeBtn = e.target.closest('[data-hub-edge]');
  if (edgeBtn) {
    e.stopPropagation();
    const rv = items[Number(edgeBtn.dataset.hubEdge)];
    if (rv) {
      toggleSettingsDrawer(false);
      post('open_web_in_edge', { item_id: rv.item_id || 'builtin-browser', url: rv.url, title: cleanHistoryTitle(rv.title, rv.url) });
      showToast('🎬 正在用 Edge 超清影院模式打开...');
    }
    return;
  }
  const row = e.target.closest('[data-hidx]');
  if (!row) return;
  const rv = items[Number(row.dataset.hidx)];
  if (!rv) return;
  toggleSettingsDrawer(false);
  post('open_web', { item_id: rv.item_id || 'builtin-browser', url: rv.url });
});
document.getElementById('btnRestoreWebs')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  post('restore_last_webs');
});
document.getElementById('btnClearHistory')?.addEventListener('click', (e) => {
  const btn = e.currentTarget;
  if (btn.dataset.armed === '1') {
    if (hubClearConfirmTimer) { clearTimeout(hubClearConfirmTimer); hubClearConfirmTimer = null; }
    btn.dataset.armed = '';
    btn.textContent = '清空';
    btn.style.color = 'rgba(255,255,255,0.55)';
    post('clear_recent_visits');
    showToast('🗑 已清空全部浏览历史');
  } else {
    btn.dataset.armed = '1';
    btn.textContent = '再点确认';
    btn.style.color = '#fda4af';
    hubClearConfirmTimer = setTimeout(() => {
      btn.dataset.armed = '';
      btn.textContent = '清空';
      btn.style.color = 'rgba(255,255,255,0.55)';
      hubClearConfirmTimer = null;
    }, 4000);
  }
});

function closeImportModal() {
  const modal = document.getElementById('importModal');
  if (!modal.classList.contains('open')) return;
  shatterElement(modal.querySelector('.modal-card'));
  modal.classList.remove('open');
}

function flushDeferredNexusRenders() {
  if (!state.nexusDirty || !state.config) return;
  state.nexusDirty = false;
  syncSettingsUI();
  interstellar.syncSettingsControls();
  renderVoicePacksHub();
  if (state.alarms) renderAlarmsList(state.alarms);
  renderHubHistory();
  renderPeripheralDriversSettings();
  syncAiConfigUI();
  renderCapabilities();
}

function switchHubTab(tab) {
  const validTabs = ['quick', 'vpn', 'display', 'wallpapers', 'appearance', 'ai', 'tools'];
  const safeTab = validTabs.includes(tab) ? tab : 'quick';
  state.activeHubTab = safeTab;
  const metaMap = {
    quick: ['快捷与系统', '音频直切、常用入口与本机控制'],
    vpn: ['VPN 网络', '直连 Mihomo 内核 · 节点秒切与延迟测速'],
    display: ['显示器', '原生 DDC/CI 硬件调光、双模刷新率与色彩风格'],
    wallpapers: ['壁纸与锁屏', '4K 动态壁纸、首页时钟与沉浸锁屏'],
    appearance: ['外观与模式', '主舱布局、全局快捷键、场景白名单与性能体检'],
    ai: ['赛博斯中台', '语音唤醒、性格语音套件与大模型接口'],
    tools: ['能力与脚本', '内置能力清单与自定义 PowerShell 脚本工具'],
  };
  const [titleTxt, subTxt] = metaMap[safeTab] || metaMap.quick;
  const titleEl = document.getElementById('nxPageTitle');
  const subEl = document.getElementById('nxPageSub');
  if (titleEl) titleEl.textContent = titleTxt;
  if (subEl) subEl.textContent = subTxt;
  document.querySelectorAll('[data-htab]').forEach(b => b.classList.toggle('active', b.dataset.htab === safeTab));
  validTabs.forEach(t => {
    document.getElementById(`htab-${t}`)?.classList.toggle('hidden', t !== safeTab);
  });
  tab = safeTab;
  if (tab === 'quick') {
    renderHubHistory();
    renderPeripheralDriversSettings();
    post('list_audio_devices');
  }
  if (tab === 'vpn') {
    renderVpnHub();
    post('vpn_get_snapshot');
  }
  if (tab === 'display') {
    post('probe_display');
  }
  if (tab === 'wallpapers') {
    if (!state.wpFilterTouched) {
      state.wpFilter = 'video';
      document.querySelectorAll('#wpFilterRow [data-wpf]').forEach(x => x.classList.toggle('active', x.dataset.wpf === 'video'));
    }
    if (!state.wpTargetExplicit) {
      const activeDeskId = state.config?.settings?.active_desktop_id || (state.config?.settings?.desktop_spaces || [])[0]?.id || '';
      if (activeDeskId) state.wpTarget = { kind: 'desktop', id: activeDeskId };
    }
    state.wpTargetExplicit = false;
    syncWallpaperMuteBtn();
    syncClockStyleButtons();
    renderWallpaperTargetBar();
    renderWallpaperLibrary();
    if (!state.wallpapers || state.wallpapers.length === 0 || (Date.now() - (state.lastWpScanAt || 0) > 30000)) {
      state.lastWpScanAt = Date.now();
      post('scan_wallpapers');
    }
  }
  if (tab === 'tools') renderCapabilities();
  if (tab === 'ai') syncAiConfigUI();
  if (tab === 'appearance') {
    if (!state.editModeExplicit) {
      const curMode = state.config?.settings?.active_mode;
      if (curMode) state.editingModeId = curMode;
    }
    state.editModeExplicit = false;
    post('list_audio_devices');
    post('probe_display');
    renderWhitelistEditor();
    syncUiScaleButtons();
    post('get_system_diagnostics');
  }
}

document.getElementById('hubNavPills')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-htab]');
  if (b) switchHubTab(b.dataset.htab);
});

function toggleSettingsDrawer(forceOpen, targetTab) {
  const drawer = document.getElementById('settingsDrawer');
  const panel = drawer.querySelector('.drawer-panel');
  const isOpen = drawer.classList.contains('open');
  const next = forceOpen !== undefined ? forceOpen : !isOpen;
  if (next) {
    closeOverview(false);
    closeSearchModal();
    closeImportModal();
    if (document.getElementById('copilotModal')?.classList.contains('open')) closeCopilotModal();
    post('bring_to_front');
    flushDeferredNexusRenders();
    if (targetTab) switchHubTab(targetTab);
  }
  if (!next && isOpen) {
    shatterElement(panel);
  }
  drawer.classList.toggle('open', next);
  if (next && !isOpen) {
    panel.style.opacity = '0.01';
    requestAnimationFrame(() => {
      assembleElement(panel);
      setTimeout(() => { panel.style.opacity = ''; }, 170);
    });
  }
}

function switchImportTab(tab) {
  document.querySelectorAll('.tab-btn').forEach(b => b.classList.toggle('active', b.dataset.tab === tab));
  ['bookmarks', 'apps', 'manual'].forEach(t => {
    document.getElementById(`tab-${t}`).classList.toggle('hidden', t !== tab);
  });
  if (tab === 'bookmarks' && state.bookmarks.length === 0) post('scan_bookmarks');
  if (tab === 'apps' && state.apps.length === 0) post('scan_apps');
}

function renderBookmarks() {
  const q = document.getElementById('bmSearch').value.trim().toLowerCase();
  const list = state.bookmarks.filter(b =>
    !q || b.title.toLowerCase().includes(q) || b.url.toLowerCase().includes(q) || b.folder.toLowerCase().includes(q)
  );
  const el = document.getElementById('bmList');
  if (list.length === 0) {
    el.innerHTML = `<div style="color:var(--muted);padding:20px;">未扫描到匹配的 Chrome/Edge 书签。</div>`;
    return;
  }
  el.innerHTML = list.slice(0, 100).map(b => {
    const checked = state.selectedBmUrls.has(b.url);
    return `
      <div class="import-row ${checked ? 'checked' : ''}" data-bm-url="${escapeHtml(b.url)}">
        <div style="width:34px;height:34px;border-radius:9px;background:rgba(255,255,255,0.1);display:flex;align-items:center;justify-content:center;font-weight:700;font-size:12px;">${escapeHtml(b.source.slice(0,2))}</div>
        <div class="import-row-text">
          <div class="import-row-title">${escapeHtml(b.title)}</div>
          <div class="import-row-sub">${escapeHtml(b.folder || b.source)} · ${escapeHtml(b.url)}</div>
        </div>
      </div>
    `;
  }).join('');
  el.querySelectorAll('.import-row').forEach(row => {
    row.addEventListener('click', () => {
      const u = row.dataset.bmUrl;
      if (state.selectedBmUrls.has(u)) state.selectedBmUrls.delete(u);
      else state.selectedBmUrls.add(u);
      row.classList.toggle('checked', state.selectedBmUrls.has(u));
    });
  });
}

function renderApps() {
  const q = document.getElementById('appSearch').value.trim().toLowerCase();
  const list = state.apps.filter(a => !q || a.title.toLowerCase().includes(q));
  const el = document.getElementById('appList');
  if (list.length === 0) {
    el.innerHTML = `<div style="color:var(--muted);padding:20px;">正在扫描开始菜单与桌面软件...</div>`;
    return;
  }
  el.innerHTML = list.slice(0, 120).map(a => {
    const checked = state.selectedAppPaths.has(a.target_path);
    const iconHtml = a.icon_path
      ? `<img src="${escapeHtml(mediaUrl(a.icon_path))}" alt="" />`
      : `<div style="width:34px;height:34px;border-radius:9px;background:rgba(255,255,255,0.12);display:flex;align-items:center;justify-content:center;font-weight:700;">APP</div>`;
    return `
      <div class="import-row ${checked ? 'checked' : ''}" data-app-path="${escapeHtml(a.target_path)}">
        ${iconHtml}
        <div class="import-row-text">
          <div class="import-row-title">${escapeHtml(a.title)}</div>
          <div class="import-row-sub">${escapeHtml(a.target_path)}</div>
        </div>
      </div>
    `;
  }).join('');
  el.querySelectorAll('.import-row').forEach(row => {
    row.addEventListener('click', () => {
      const p = row.dataset.appPath;
      if (state.selectedAppPaths.has(p)) state.selectedAppPaths.delete(p);
      else state.selectedAppPaths.add(p);
      row.classList.toggle('checked', state.selectedAppPaths.has(p));
    });
  });
}

// ==================== WIRE UI EVENTS ====================
document.getElementById('btnLaunch').addEventListener('click', () => activateItem(deck.focusedItem()));
document.getElementById('btnEditCard').addEventListener('click', () => {
  const cur = deck.focusedItem();
  if (cur) openImportModal('manual', cur);
});
document.getElementById('btnOpenOverview')?.addEventListener('click', () => { toggleSettingsDrawer(false); openOverview(false); });
document.getElementById('btnCloseOverview')?.addEventListener('click', () => closeOverview(true));
document.getElementById('btnOverviewConfig')?.addEventListener('click', () => {
  closeOverview(false);
  const active = state.config?.settings?.active_mode;
  if (active && active !== 'all') state.editingModeId = active;
  toggleSettingsDrawer(true, 'appearance');
  renderWhitelistEditor();
});
document.getElementById('overviewModal').addEventListener('click', (e) => {
  if (e.target.id === 'overviewModal') closeOverview(true);
});

// Mission Control Bottom Multi-Desktop Strip interactions
document.getElementById('ovDesktopStrip')?.addEventListener('click', (e) => {
  if (e.target.closest('#btnAddDesktopSpace')) {
    e.stopPropagation();
    const count = (state.config?.settings?.desktop_spaces || []).length;
    post('create_desktop', { name: `桌面 ${count + 1}`, icon: '✨', mode_id: 'all' });
    return;
  }
  const wpBtn = e.target.closest('[data-desk-wp]');
  if (wpBtn) {
    e.stopPropagation();
    const did = wpBtn.dataset.deskWp;
    state.wpTarget = { kind: 'desktop', id: did };
    state.wpTargetExplicit = true;
    if (did && did !== state.config?.settings?.active_desktop_id) {
      post('switch_desktop', { id: did });
    }
    closeOverview(false);
    toggleSettingsDrawer(true, 'wallpapers');
    return;
  }
  const renBtn = e.target.closest('[data-desk-rename]');
  if (renBtn) {
    e.stopPropagation();
    state.renamingDesktopId = renBtn.dataset.deskRename;
    renderOverviewDesktopStrip();
    return;
  }
  const delBtn = e.target.closest('[data-desk-del]');
  if (delBtn) {
    e.stopPropagation();
    post('delete_desktop', { id: delBtn.dataset.deskDel });
    return;
  }
  if (e.target.closest('select') || e.target.closest('input')) {
    e.stopPropagation();
    return;
  }
  const card = e.target.closest('[data-desk-id]');
  if (card) {
    post('switch_desktop', { id: card.dataset.deskId });
  }
});
document.getElementById('ovDesktopStrip')?.addEventListener('change', (e) => {
  const sel = e.target.closest('[data-desk-mode]');
  if (!sel) return;
  e.stopPropagation();
  const did = sel.dataset.deskMode;
  const desk = (state.config?.settings?.desktop_spaces || []).find(d => d.id === did);
  if (!desk) return;
  post('update_desktop', { desktop: { ...desk, mode_id: sel.value } });
});
document.getElementById('ovDesktopStrip')?.addEventListener('keydown', (e) => {
  const inp = e.target.closest('[data-desk-name-input]');
  if (!inp) return;
  e.stopPropagation();
  if (e.key === 'Enter') {
    const did = inp.dataset.deskNameInput;
    const desk = (state.config?.settings?.desktop_spaces || []).find(d => d.id === did);
    const nextName = inp.value.trim();
    state.renamingDesktopId = null;
    if (desk && nextName) {
      post('update_desktop', { desktop: { ...desk, name: nextName } });
    } else {
      renderOverviewDesktopStrip();
    }
  } else if (e.key === 'Escape') {
    state.renamingDesktopId = null;
    renderOverviewDesktopStrip();
  }
});
document.getElementById('ovDesktopStrip')?.addEventListener('focusout', (e) => {
  const inp = e.target.closest('[data-desk-name-input]');
  if (!inp) return;
  const did = inp.dataset.deskNameInput;
  const desk = (state.config?.settings?.desktop_spaces || []).find(d => d.id === did);
  const nextName = inp.value.trim();
  state.renamingDesktopId = null;
  if (desk && nextName && nextName !== desk.name) {
    post('update_desktop', { desktop: { ...desk, name: nextName } });
  } else {
    renderOverviewDesktopStrip();
  }
});

document.getElementById('homeDesktopBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-home-desk]');
  if (!btn) return;
  if (state.category === 'ai') selectCategory('all');
  post('switch_desktop', { id: btn.dataset.homeDesk });
});
document.getElementById('btnAiStudioToggle')?.addEventListener('click', () => {
  if (state.category === 'ai') {
    state.forceDeckCardsView = false;
    selectCategory('all');
  } else {
    selectCategory('ai');
  }
});
document.getElementById('btnExitAiStudio')?.addEventListener('click', () => {
  state.forceDeckCardsView = false;
  selectCategory('all');
});
document.getElementById('btnToggleHomeView')?.addEventListener('click', () => {
  if (state.category === 'ai') {
    selectCategory('all');
    return;
  }
  state.forceDeckCardsView = !state.forceDeckCardsView;
  syncWallpaperHomeMode();
});
document.getElementById('wpHomeDock')?.addEventListener('click', (e) => {
  if (e.target.closest('#btnWpDockGeminiUltra')) {
    openGeminiUltraWindow();
    return;
  }
  if (e.target.closest('#btnWpDockSideCards')) {
    const curMode = getWpSideCardsMode();
    const nextMode = curMode === 'off' ? 'running' : 'off';
    setWpSideCardsMode(nextMode);
    return;
  }
  if (e.target.closest('#btnWpDockAllCards')) {
    state.forceDeckCardsView = true;
    syncWallpaperHomeMode();
    return;
  }
  if (e.target.closest('#btnWpDockPickWp')) {
    const did = state.config?.settings?.active_desktop_id || (state.config?.settings?.desktop_spaces || [])[0]?.id || '';
    state.wpTarget = did ? { kind: 'desktop', id: did } : { kind: 'global', id: '' };
    toggleSettingsDrawer(true, 'wallpapers');
    return;
  }
  const btn = e.target.closest('[data-wp-dock-id]');
  if (!btn) return;
  const item = (state.config?.items || []).find(i => i.id === btn.dataset.wpDockId);
  if (item) activateItem(item);
});
let wpSideWheelLockAt = 0;
document.getElementById('wpSideCards')?.addEventListener('wheel', (e) => {
  e.preventDefault();
  e.stopPropagation();
  const now = performance.now();
  if (now - wpSideWheelLockAt < 55) return;
  wpSideWheelLockAt = now;
  const delta = e.deltaY > 0 ? 1 : -1;
  state.wpSideIdx = (Number(state.wpSideIdx) || 0) + delta;
  renderWallpaperSideCards(delta);
}, { passive: false });
document.getElementById('wpSideCards')?.addEventListener('click', (e) => {
  const card = e.target.closest('.wp-sc-card');
  if (!card) return;
  const pos = card.dataset.scPos;
  if (pos === 'pos-active') {
    const kind = card.dataset.scKind;
    if (kind === 'running' && card.dataset.scHwnd) {
      post('focus_running_window', { hwnd: Number(card.dataset.scHwnd), force_focus: true });
    } else if (kind === 'browser' && card.dataset.scBw) {
      post('focus_browser_win', { win_id: Number(card.dataset.scBw) });
    } else {
      const item = (state.config?.items || []).find(i => i.id === card.dataset.scId);
      if (item) activateItem(item);
    }
  } else {
    const dir = pos === 'pos-prev' ? -1 : 1;
    state.wpSideIdx = Number(card.dataset.scIdx) || 0;
    renderWallpaperSideCards(dir);
  }
});
document.getElementById('wpHomeResume')?.addEventListener('click', (e) => {
  const btn = e.currentTarget;
  const url = btn.dataset.resumeUrl;
  if (url) {
    post('open_web', {
      item_id: btn.dataset.resumeItemId || 'builtin-browser',
      url,
      navigate_exact: true,
    });
  }
});
document.getElementById('wpClockHoverBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-clk-style]');
  if (btn) setClockStyle(btn.dataset.clkStyle);
});
document.getElementById('wpClockStyleSettingsBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-clk-style]');
  if (btn) setClockStyle(btn.dataset.clkStyle);
});
document.getElementById('wpSideCardsModeSettingsBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-sc-mode]');
  if (btn) setWpSideCardsMode(btn.dataset.scMode);
});
document.getElementById('btnPickLockscreenImg')?.addEventListener('click', () => {
  post('pick_file', { field: 'lockscreenImage', kind: 'image' });
});
document.getElementById('btnOpenWinLockSettings')?.addEventListener('click', () => {
  post('open_lockscreen_settings');
});

const interstellar = createInterstellarSystem({
  post,
  getMediaUrl: (p) => mediaUrl(p),
  getConfig: () => state.config,
  resolveEffectiveWallpaper,
  showToast,
});

document.getElementById('btnEnterInterstellarLock')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  post('enter_interstellar_lock');
});
document.getElementById('btnPreviewBootWarp')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  post('preview_boot_warp');
});
document.getElementById('btnToggleBootWarp')?.addEventListener('click', () => {
  const cur = state.config?.settings?.boot_warp_enabled !== false;
  saveSettingsPatch({ boot_warp_enabled: !cur });
});
document.getElementById('btnToggleUnlockWarp')?.addEventListener('click', () => {
  const cur = state.config?.settings?.unlock_warp_enabled !== false;
  saveSettingsPatch({ unlock_warp_enabled: !cur });
});
document.getElementById('btnPickInterstellarLockMedia')?.addEventListener('click', () => {
  post('pick_file', { field: 'interstellarLockMedia', kind: 'media' });
});
document.getElementById('btnUseCurWpForInterstellarLock')?.addEventListener('click', () => {
  const eff = resolveEffectiveWallpaper();
  if (!eff.path) {
    showToast('当前桌面还没有配置壁纸，请先选一个壁纸');
    return;
  }
  post('set_lock_wallpaper', { path: eff.path, kind: eff.kind || '', sync_windows: true });
});
document.getElementById('btnResetInterstellarLockWp')?.addEventListener('click', () => {
  post('set_lock_wallpaper', { path: '', kind: '', sync_windows: false });
});
document.getElementById('btnSaveInterstellarPin')?.addEventListener('click', () => {
  const inp = document.getElementById('inputInterstellarPin');
  const pin = (inp?.value || '').trim();
  if (!/^\d{4,8}$/.test(pin)) {
    showToast('请输入 4~8 位纯数字密码');
    inp?.focus();
    return;
  }
  post('set_lock_pin', { pin });
  if (inp) inp.value = '';
});
document.getElementById('btnClearInterstellarPin')?.addEventListener('click', () => {
  post('clear_lock_pin');
});

// ==================== SLEEK VISIONOS CUSTOM RIGHT-CLICK CONTEXT MENU ====================
const deckCtxMenu = document.getElementById('deckContextMenu');
function closeDeckContextMenu() {
  deckCtxMenu?.classList.add('hidden');
}
function openDeckContextMenu(clientX, clientY) {
  if (!deckCtxMenu) return;
  if (interstellar.isLocked() || interstellar.isBooting()) return;
  closePowerPopover();

  const desksWrap = document.getElementById('deckCtxDesks');
  if (desksWrap) {
    const desks = (state.config?.settings?.desktop_spaces || []).slice(0, 3);
    const activeId = state.config?.settings?.active_desktop_id || desks[0]?.id || '';
    desksWrap.innerHTML = desks
      .map(
        (d, idx) =>
          `<button type="button" class="deck-ctx-desk-pill ${d.id === activeId ? 'active' : ''}" data-ctx-desk="${escapeHtml(d.id)}" title="Alt+${idx + 1}">${escapeHtml(d.name)}</button>`
      )
      .join('');
  }
  const muted = state.config?.settings?.global_wallpaper_muted !== false;
  const muteTag = document.getElementById('ctxWpMuteTag');
  if (muteTag) muteTag.textContent = muted ? '已静音' : '开启中';
  const isWpHome = document.body.classList.contains('wallpaper-home-mode');
  const viewLbl = document.getElementById('ctxHomeViewLabel');
  if (viewLbl) viewLbl.textContent = isWpHome ? '展开应用大厅' : '返回壁纸首页';

  deckCtxMenu.classList.remove('hidden');
  const mw = deckCtxMenu.offsetWidth || 236;
  const mh = deckCtxMenu.offsetHeight || 290;
  const x = Math.min(Math.max(10, clientX), Math.max(10, window.innerWidth - mw - 10));
  const y = Math.min(Math.max(10, clientY), Math.max(10, window.innerHeight - mh - 10));
  deckCtxMenu.style.left = `${x}px`;
  deckCtxMenu.style.top = `${y}px`;
}

document.addEventListener('contextmenu', (e) => {
  const tag = (e.target?.tagName || '').toLowerCase();
  const isEditable =
    tag === 'input' ||
    tag === 'textarea' ||
    !!e.target?.isContentEditable;
  if (isEditable) return;
  e.preventDefault();
  openDeckContextMenu(e.clientX, e.clientY);
});
deckCtxMenu?.addEventListener('click', (e) => {
  e.stopPropagation();
  const deskBtn = e.target.closest('[data-ctx-desk]');
  if (deskBtn) {
    const did = deskBtn.dataset.ctxDesk;
    closeDeckContextMenu();
    if (did && did !== state.config?.settings?.active_desktop_id) {
      post('switch_desktop', { id: did });
    }
    return;
  }
  const btn = e.target.closest('[data-ctx]');
  if (!btn) return;
  const act = btn.dataset.ctx;
  closeDeckContextMenu();
  if (act === 'wallpaper') {
    const did = state.config?.settings?.active_desktop_id || (state.config?.settings?.desktop_spaces || [])[0]?.id || '';
    state.wpTarget = did ? { kind: 'desktop', id: did } : { kind: 'global', id: '' };
    toggleSettingsDrawer(true, 'wallpapers');
  } else if (act === 'toggle_wp_mute') {
    const cur = state.config?.settings?.global_wallpaper_muted !== false;
    saveSettingsPatch({ global_wallpaper_muted: !cur });
    const bgVid = document.getElementById('bgMediaVideo');
    if (bgVid) bgVid.muted = !cur;
    syncWallpaperMuteBtn();
    showToast(!cur ? '🔇 壁纸已静音' : '🔊 已开启壁纸声音');
  } else if (act === 'toggle_home_view') {
    state.forceDeckCardsView = !state.forceDeckCardsView;
    syncWallpaperHomeMode();
  } else if (act === 'cyberus') {
    post('open_voice_overlay');
  } else if (act === 'hz_4k') {
    post('set_display_mode', { width: 3840, height: 2160, hz: 160 });
  } else if (act === 'hz_320') {
    post('set_display_mode', { width: 1920, height: 1080, hz: 320 });
  } else if (act === 'lock') {
    post('enter_interstellar_lock');
  } else if (act === 'settings') {
    toggleSettingsDrawer(true, 'quick');
  }
});
document.addEventListener('click', (e) => {
  if (deckCtxMenu && !deckCtxMenu.classList.contains('hidden') && !deckCtxMenu.contains(e.target)) {
    closeDeckContextMenu();
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closeDeckContextMenu();
});
window.addEventListener('wheel', () => closeDeckContextMenu(), { passive: true });
document.getElementById('btnCaptureWpLockscreen')?.addEventListener('click', () => {
  const eff = resolveEffectiveWallpaper();
  if (eff.path && eff.kind === 'image' && /\.(jpe?g|png|bmp)$/i.test(eff.path)) {
    post('set_lockscreen_file', { path: eff.path });
    return;
  }
  const vid = document.getElementById('bgMediaVideo');
  const img = document.getElementById('bgMediaImg');
  try {
    const cvs = document.createElement('canvas');
    if (vid && vid.classList.contains('visible') && vid.videoWidth > 0 && vid.videoHeight > 0) {
      cvs.width = vid.videoWidth;
      cvs.height = vid.videoHeight;
      cvs.getContext('2d').drawImage(vid, 0, 0, cvs.width, cvs.height);
      const dataUrl = cvs.toDataURL('image/jpeg', 0.94);
      post('set_lockscreen_image_data', { data_url: dataUrl });
      return;
    }
    if (img && img.classList.contains('visible') && img.naturalWidth > 0 && img.naturalHeight > 0) {
      cvs.width = img.naturalWidth;
      cvs.height = img.naturalHeight;
      cvs.getContext('2d').drawImage(img, 0, 0, cvs.width, cvs.height);
      const dataUrl = cvs.toDataURL('image/jpeg', 0.94);
      post('set_lockscreen_image_data', { data_url: dataUrl });
      return;
    }
    showToast('当前桌面还没有正在显示的 4K 壁纸画面，请先选一个壁纸或点「选本地 4K 图片设锁屏」');
  } catch (err) {
    showToast('截取当前壁纸失败，请改用「选本地 4K 图片设锁屏」');
  }
});
let wpClockPaletteTick = 0;
setInterval(() => {
  if (state.deckPaused) return;
  if (document.body.classList.contains('wallpaper-home-mode') && getClockStyle() !== 'off') {
    wpClockPaletteTick = (wpClockPaletteTick + 1) % 12;
    if (getClockStyle() === 'blend' && wpClockPaletteTick === 0) {
      sampleWallpaperClockPalette();
    }
    renderWallpaperHomeClock();
  }
}, 1000);

['homeModeStrip', 'overviewModeStrip'].forEach(id => {
  document.getElementById(id).addEventListener('click', (e) => {
    const btn = e.target.closest('[data-mode-id]');
    if (!btn) return;
    post('set_workspace_mode', { mode: btn.dataset.modeId });
  });
});

document.getElementById('modeEditTabs').addEventListener('click', (e) => {
  const btn = e.target.closest('[data-edit-mode]');
  if (!btn) return;
  state.editingModeId = btn.dataset.editMode;
  renderWhitelistEditor();
});
document.getElementById('btnNewCustomMode')?.addEventListener('click', () => {
  const inp = document.getElementById('newModeNameInput');
  if (!inp) return;
  if (inp.classList.contains('hidden')) {
    inp.classList.remove('hidden');
    inp.value = '';
    inp.focus();
  } else {
    const name = inp.value.trim();
    if (!name) {
      inp.classList.add('hidden');
      return;
    }
    inp.value = '';
    inp.classList.add('hidden');
    post('create_mode_profile', { name, icon: '⚡' });
  }
});
document.getElementById('newModeNameInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    document.getElementById('btnNewCustomMode')?.click();
  } else if (e.key === 'Escape') {
    e.target.classList.add('hidden');
  }
});
document.getElementById('btnDeleteCustomMode')?.addEventListener('click', () => {
  if (state.editingModeId) post('delete_mode_profile', { id: state.editingModeId });
});
document.getElementById('btnOpenModeWpLib')?.addEventListener('click', () => {
  if (!state.editingModeId) return;
  state.wpTarget = { kind: 'mode', id: state.editingModeId };
  state.wpTargetExplicit = true;
  switchHubTab('wallpapers');
});
document.getElementById('btnPickModeWp')?.addEventListener('click', () => {
  if (!state.editingModeId) return;
  post('pick_file', { field: `modeWallpaper:${state.editingModeId}`, kind: 'media' });
});
document.getElementById('btnClearModeWp')?.addEventListener('click', () => {
  saveEditedModeProfile(p => {
    p.wallpaper_path = null;
    p.wallpaper_kind = '';
    p.wallpaper_preview_path = null;
  });
});
document.getElementById('selModeAudio')?.addEventListener('change', (e) => {
  const v = e.target.value.trim();
  saveEditedModeProfile(p => { p.audio_device_query = v || null; });
});
document.getElementById('selModeDisplayStyle')?.addEventListener('change', (e) => {
  const v = e.target.value.trim();
  saveEditedModeProfile(p => { p.display_style_id = v || null; });
});
document.getElementById('chkModeAllowWeb').addEventListener('change', (e) => {
  saveEditedModeProfile(p => { p.allow_builtin_web = e.target.checked; });
});
document.getElementById('wlChips').addEventListener('click', (e) => {
  const rm = e.target.closest('[data-rm-wl]');
  if (!rm) return;
  const target = rm.dataset.rmWl.toLowerCase();
  saveEditedModeProfile(p => {
    p.whitelist_processes = p.whitelist_processes.filter(x => x.toLowerCase() !== target);
  });
});
document.getElementById('wlQuickAdd').addEventListener('click', (e) => {
  const add = e.target.closest('[data-add-wl]');
  if (!add) return;
  const name = add.dataset.addWl;
  saveEditedModeProfile(p => {
    if (!p.whitelist_processes.some(x => x.toLowerCase() === name.toLowerCase())) {
      p.whitelist_processes.push(name);
    }
  });
});
document.getElementById('btnWlAddCustom').addEventListener('click', () => {
  const inp = document.getElementById('wlCustomInput');
  const name = inp.value.trim();
  if (!name) return;
  inp.value = '';
  saveEditedModeProfile(p => {
    if (!p.whitelist_processes.some(x => x.toLowerCase() === name.toLowerCase())) {
      p.whitelist_processes.push(name);
    }
  });
});

document.getElementById('btnOpenSearch')?.addEventListener('click', () => { toggleSettingsDrawer(false); openSearchModal(); });
document.getElementById('btnTopSearch')?.addEventListener('click', () => { toggleSettingsDrawer(false); openSearchModal(); });
document.getElementById('imePill')?.addEventListener('click', () => {
  post('toggle_ime');
});
document.getElementById('btnClearMusicScope')?.addEventListener('click', (e) => {
  e.stopPropagation();
  post('clear_music_scope');
});
document.getElementById('btnFavMusic')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const btn = e.currentTarget;
  btn.textContent = '♥';
  btn.classList.add('faved');
  post('favorite_current_song');
  setTimeout(() => { btn.textContent = '♡'; btn.classList.remove('faved'); }, 1800);
});
document.getElementById('quickSearchInput').addEventListener('input', () => {
  searchSelectedIdx = 0;
  renderQuickSearch();
});
document.getElementById('quickSearchInput').addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { closeSearchModal(); return; }
  if (e.key === 'Tab') {
    e.preventDefault();
    const cur = SEARCH_TABS_ORDER.indexOf(searchActiveTab);
    const next = (cur + (e.shiftKey ? -1 : 1) + SEARCH_TABS_ORDER.length) % SEARCH_TABS_ORDER.length;
    setSearchTab(SEARCH_TABS_ORDER[next], true);
    return;
  }
  const box = document.getElementById('quickSearchResults');
  const len = (box._rows || []).length;
  if (e.key === 'ArrowDown' && len > 0) {
    e.preventDefault();
    searchSelectedIdx = (searchSelectedIdx + 1) % len;
    syncSearchSelectionUI();
    return;
  }
  if (e.key === 'ArrowUp' && len > 0) {
    e.preventDefault();
    searchSelectedIdx = (searchSelectedIdx - 1 + len) % len;
    syncSearchSelectionUI();
    return;
  }
  if (e.key === 'Enter' && len > 0) {
    e.preventDefault();
    executeQuickSearchRow(box._rows[searchSelectedIdx] || box._rows[0]);
  }
});
document.getElementById('searchModal').addEventListener('click', (e) => {
  if (e.target.id === 'searchModal') closeSearchModal();
});
document.getElementById('btnOpenImport')?.addEventListener('click', () => { toggleSettingsDrawer(false); openImportModal('bookmarks'); });
document.getElementById('btnCloseImport').addEventListener('click', closeImportModal);
document.getElementById('importModal').addEventListener('click', (e) => {
  if (e.target.id === 'importModal') closeImportModal();
});
document.getElementById('btnOpenSettings').addEventListener('click', () => toggleSettingsDrawer(true));
document.getElementById('btnCloseSettings').addEventListener('click', () => toggleSettingsDrawer(false));
document.getElementById('settingsDrawer').addEventListener('click', (e) => {
  if (e.target.id === 'settingsDrawer') toggleSettingsDrawer(false);
});
document.getElementById('btnHideDeck')?.addEventListener('click', () => { toggleSettingsDrawer(false); post('hide_window'); });

document.querySelectorAll('.tab-btn').forEach(btn => {
  btn.addEventListener('click', () => switchImportTab(btn.dataset.tab));
});
document.getElementById('bmSearch').addEventListener('input', renderBookmarks);
document.getElementById('appSearch').addEventListener('input', renderApps);

document.getElementById('btnImportSelectedBm').addEventListener('click', () => {
  const chosen = state.bookmarks.filter(b => state.selectedBmUrls.has(b.url));
  if (chosen.length === 0) return showToast('请先勾选至少一个书签');
  post('import_bookmarks', { bookmarks: chosen });
  state.selectedBmUrls.clear();
  closeImportModal();
  showToast(`正在导入 ${chosen.length} 个网址并抓取高清封面...`);
});

document.getElementById('btnImportSelectedApps').addEventListener('click', () => {
  const chosen = state.apps.filter(a => state.selectedAppPaths.has(a.target_path));
  if (chosen.length === 0) return showToast('请先勾选至少一个软件');
  post('import_apps', { apps: chosen });
  state.selectedAppPaths.clear();
  closeImportModal();
  showToast(`已导入 ${chosen.length} 个常用软件`);
});

document.getElementById('btnFetchMeta').addEventListener('click', () => {
  const url = document.getElementById('mTarget').value.trim();
  if (!url) return showToast('请先输入网址');
  showToast('正在自动抓取页面标题与高清封面...');
  post('fetch_url_meta', { url });
});
document.getElementById('btnPickExe').addEventListener('click', () => post('pick_file', { field: 'mTarget', kind: 'exe' }));
document.getElementById('btnPickCover').addEventListener('click', () => post('pick_file', { field: 'mCover', kind: 'cover' }));
document.getElementById('btnPickBg').addEventListener('click', () => post('pick_file', { field: 'mBgMedia', kind: 'video' }));

document.getElementById('btnSaveManual').addEventListener('click', () => {
  const title = document.getElementById('mTitle').value.trim();
  const target = document.getElementById('mTarget').value.trim();
  if (!title || !target) return showToast('请填写标题和网址/路径');
  const existing = state.editingItemId ? state.config.items.find(i => i.id === state.editingItemId) : null;
  const item = {
    id: existing ? existing.id : `custom-${Date.now()}`,
    kind: existing && existing.kind === 'video_hub' ? 'video_hub' : document.getElementById('mKind').value,
    title,
    subtitle: document.getElementById('mSubtitle').value.trim() || target,
    category_id: document.getElementById('mCategory').value || 'web',
    target: existing && existing.kind === 'video_hub' ? existing.target : target,
    launch_args: existing ? existing.launch_args : null,
    cover_path: document.getElementById('mCover').value.trim() || null,
    bg_media_path: document.getElementById('mBgMedia').value.trim() || null,
    icon_path: existing ? existing.icon_path : null,
    accent_color: existing ? existing.accent_color : '#6366f1',
    brand_key: existing ? existing.brand_key : null,
    hidden: false,
    pinned: existing ? existing.pinned : true,
    last_used_at: existing ? existing.last_used_at : null,
    last_url: existing ? existing.last_url : null,
  };
  post('upsert_item', { item });
  closeImportModal();
});

document.getElementById('btnDeleteItem').addEventListener('click', () => {
  if (!state.editingItemId) return;
  post('delete_item', { item_id: state.editingItemId });
  closeImportModal();
});

// Settings drawer events
document.getElementById('segCoverFlow').addEventListener('click', () => saveSettingsPatch({ deck_style: 'coverflow' }));
document.getElementById('segArc').addEventListener('click', () => saveSettingsPatch({ deck_style: 'arc' }));
document.getElementById('segLoop').addEventListener('click', () => saveSettingsPatch({ scroll_mode: 'loop' }));
document.getElementById('segBounded').addEventListener('click', () => saveSettingsPatch({ scroll_mode: 'bounded' }));
document.getElementById('btnApplyHotkey').addEventListener('click', () => {
  saveSettingsPatch({ hotkey: document.getElementById('setHotkey').value.trim() });
});
document.getElementById('chkDesktopMode').addEventListener('change', (e) => {
  saveSettingsPatch({ desktop_mode: e.target.checked });
});
document.getElementById('btnQuitToWindows').addEventListener('click', () => {
  post('quit_app');
});
document.getElementById('chkSuppressGame').addEventListener('change', (e) => {
  saveSettingsPatch({ suppress_hotkey_in_fullscreen_game: e.target.checked });
});
document.getElementById('chkAutoStart').addEventListener('change', (e) => {
  saveSettingsPatch({ auto_start: e.target.checked });
});
document.getElementById('chkHideTaskbar')?.addEventListener('change', (e) => {
  post('toggle_taskbar', { hide: e.target.checked });
});
document.getElementById('chkWinKeySearch')?.addEventListener('change', (e) => {
  saveSettingsPatch({ win_key_deck_search: e.target.checked });
});
document.getElementById('chkNativeAltTab')?.addEventListener('change', (e) => {
  saveSettingsPatch({ native_alttab_enabled: e.target.checked });
  showToast(e.target.checked ? '✨ 已启用自研 Alt+Tab 液态玻璃切窗' : '🪟 已恢复 Windows 系统原生 Alt+Tab');
});
document.getElementById('btnRescanGames').addEventListener('click', () => {
  post('rescan_games');
  showToast('正在重新扫描 Steam / WeGame 游戏...');
});
document.getElementById('btnAddVideoFolder').addEventListener('click', () => {
  post('pick_file', { field: 'videoFolder', kind: 'folder' });
});

// Theater controls
document.getElementById('btnTheaterBack').addEventListener('click', closeTheater);
document.getElementById('btnTheaterRescan').addEventListener('click', () => post('scan_videos'));
document.getElementById('theaterSearch').addEventListener('input', renderVideoGrid);
document.getElementById('btnBackToGrid').addEventListener('click', () => {
  document.getElementById('localVideoPlayer').pause();
  document.getElementById('playerStage').classList.add('hidden');
  document.getElementById('theaterGrid').classList.remove('hidden');
});
document.getElementById('btnPrevClip').addEventListener('click', () => playVideoAt(state.playingVideoIdx - 1));
document.getElementById('btnNextClip').addEventListener('click', () => playVideoAt(state.playingVideoIdx + 1));
const openExtVid = () => {
  const v = state.videos[state.playingVideoIdx];
  if (v) post('open_external_video', { path: v.path });
};
document.getElementById('btnOpenVideoExt').addEventListener('click', openExtVid);
document.getElementById('btnOpenExternalVideo').addEventListener('click', openExtVid);

// ==================== WHEEL & KEYBOARD NAVIGATION ====================
let wheelLock = 0;
window.addEventListener('wheel', (e) => {
  if (state.category === 'ai' || isAnyFloatingCockpitOpen()) return;
  if (e.target.closest('#aiCommandStage') || e.target.closest('#musicFloatHud')) return;
  if (
    document.getElementById('copilotModal').classList.contains('open') ||
    document.getElementById('overviewModal').classList.contains('open') ||
    document.getElementById('importModal').classList.contains('open') ||
    document.getElementById('settingsDrawer').classList.contains('open') ||
    document.getElementById('searchModal').classList.contains('open') ||
    document.getElementById('historyModal')?.classList.contains('open') ||
    document.getElementById('theaterOverlay').classList.contains('open')
  ) return;
  const now = Date.now();
  if (now - wheelLock < 115) return;
  wheelLock = now;
  const dir = (Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY) > 0 ? 1 : -1;
  deck.step(dir);
}, { passive: true });

window.addEventListener('keydown', (e) => {
  if (document.getElementById('deckPromptModal')?.classList.contains('open')) {
    if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); closeDeckPrompt(null); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopImmediatePropagation();
      const val = (document.getElementById('deckPromptInput')?.value || '').trim();
      closeDeckPrompt(val || null);
    }
    return;
  }
  if (['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement?.tagName)) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopImmediatePropagation();
      const inSearch = document.getElementById('searchModal')?.classList.contains('open');
      document.activeElement.blur();
      if (inSearch) closeSearchModal();
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && (e.key === 'h' || e.key === 'H')) {
      e.preventDefault();
      if (document.getElementById('searchModal')?.classList.contains('open') && searchActiveTab === 'history') closeSearchModal();
      else openSearchModal('history');
    }
    return;
  }
  if (isAnyFloatingCockpitOpen()) {
    return;
  }
  if (e.ctrlKey && !e.shiftKey && !e.altKey && (e.key === 'h' || e.key === 'H')) {
    e.preventDefault();
    if (document.getElementById('searchModal')?.classList.contains('open') && searchActiveTab === 'history') closeSearchModal();
    else openSearchModal('history');
    return;
  }
  if ((e.ctrlKey && (e.key === 'k' || e.key === 'K')) || e.key === '/') {
    e.preventDefault();
    openSearchModal();
    return;
  }
  if (e.key === 'Tab') {
    e.preventDefault();
    if (document.getElementById('overviewModal').classList.contains('open')) {
      if (e.repeat) return;
      cycleOverview(e.shiftKey ? -1 : 1, 'dom');
      return;
    }
    // Never let Win+Tab leak into opening Settings Drawer!
    if (e.metaKey) return;
    if (document.getElementById('importModal').classList.contains('open')) closeImportModal();
    else if (document.getElementById('searchModal').classList.contains('open')) {
      const cur = SEARCH_TABS_ORDER.indexOf(searchActiveTab);
      const next = (cur + (e.shiftKey ? -1 : 1) + SEARCH_TABS_ORDER.length) % SEARCH_TABS_ORDER.length;
      setSearchTab(SEARCH_TABS_ORDER[next], true);
      document.getElementById('quickSearchInput')?.focus();
    }
    else toggleSettingsDrawer();
    return;
  }
  if (e.key === 'Escape' && state.voiceOverlayOpen) {
    e.preventDefault();
    post('dismiss_voice_overlay');
    return;
  }
  if (document.getElementById('copilotModal').classList.contains('open')) {
    if (e.key === 'Escape') {
      closeCopilotModal();
    } else if (e.key === 'Enter' && state.pendingPlan && state.pendingPlan.plan_steps?.length > 0) {
      e.preventDefault();
      confirmPendingPlan();
    }
    return;
  }
  if (document.getElementById('overviewModal').classList.contains('open')) {
    const n = state.overviewFlatEntries.length;
    if (e.key === 'Escape') {
      closeOverview(true);
    } else if ((e.key === 'ArrowRight' || e.key === 'Tab') && n > 0) {
      e.preventDefault();
      state.overviewSelectedIdx = (state.overviewSelectedIdx + (e.shiftKey ? -1 : 1) + n) % n;
      syncOverviewSelectionUI(true);
    } else if (e.key === 'ArrowLeft' && n > 0) {
      e.preventDefault();
      state.overviewSelectedIdx = (state.overviewSelectedIdx - 1 + n) % n;
      syncOverviewSelectionUI(true);
    } else if (e.key === 'ArrowDown' && n > 0) {
      e.preventDefault();
      state.overviewSelectedIdx = Math.min(n - 1, state.overviewSelectedIdx + 4);
      syncOverviewSelectionUI(true);
    } else if (e.key === 'ArrowUp' && n > 0) {
      e.preventDefault();
      state.overviewSelectedIdx = Math.max(0, state.overviewSelectedIdx - 4);
      syncOverviewSelectionUI(true);
    } else if (e.key === 'Enter' && n > 0) {
      e.preventDefault();
      activateOverviewEntry(state.overviewFlatEntries[state.overviewSelectedIdx]);
    } else if (e.key === 'Delete' && n > 0) {
      e.preventDefault();
      const ent = state.overviewFlatEntries[state.overviewSelectedIdx];
      if (ent?.kind === 'web') post('close_browser_win', { win_id: ent.data.win_id });
      else if (ent?.kind === 'win') post('close_running_window', { hwnd: ent.data.hwnd });
    }
    return;
  }
  if (document.getElementById('searchModal').classList.contains('open')) {
    const box = document.getElementById('quickSearchResults');
    const len = (box?._rows || []).length;
    if (e.key === 'Escape') closeSearchModal();
    else if (e.key === 'ArrowDown' && len > 0) {
      e.preventDefault();
      searchSelectedIdx = (searchSelectedIdx + 1) % len;
      syncSearchSelectionUI();
    } else if (e.key === 'ArrowUp' && len > 0) {
      e.preventDefault();
      searchSelectedIdx = (searchSelectedIdx - 1 + len) % len;
      syncSearchSelectionUI();
    } else if (e.key === 'Enter' && len > 0) {
      e.preventDefault();
      executeQuickSearchRow(box._rows[searchSelectedIdx] || box._rows[0]);
    }
    return;
  }
  if (document.getElementById('historyModal')?.classList.contains('open')) {
    if (e.key === 'Escape') closeHistoryModal();
    return;
  }
  if (document.getElementById('importModal').classList.contains('open')) {
    if (e.key === 'Escape') closeImportModal();
    return;
  }
  if (document.getElementById('settingsDrawer').classList.contains('open')) {
    if (e.key === 'Escape') toggleSettingsDrawer(false);
    return;
  }
  if (document.getElementById('theaterOverlay').classList.contains('open')) {
    const playerStage = document.getElementById('playerStage');
    const player = document.getElementById('localVideoPlayer');
    if (e.key === 'Escape') {
      if (!playerStage.classList.contains('hidden')) {
        player.pause();
        playerStage.classList.add('hidden');
        document.getElementById('theaterGrid').classList.remove('hidden');
      } else {
        closeTheater();
      }
    } else if (!playerStage.classList.contains('hidden')) {
      if (e.key === ' ') { e.preventDefault(); player.paused ? player.play() : player.pause(); }
      else if (e.key === 'ArrowRight') player.currentTime += 5;
      else if (e.key === 'ArrowLeft') player.currentTime = Math.max(0, player.currentTime - 5);
    }
    return;
  }

  if (state.category === 'ai') {
    if (e.key === 'Escape') {
      e.preventDefault();
      selectCategory('all');
    }
    return;
  }

  if (e.key === 'ArrowRight') deck.step(1);
  else if (e.key === 'ArrowLeft') deck.step(-1);
  else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    if (!state.config) return;
    const ids = ['all', ...state.config.categories.map(c => c.id)];
    const cur = ids.indexOf(state.category);
    const next = (cur + (e.key === 'ArrowDown' ? 1 : -1) + ids.length) % ids.length;
    selectCategory(ids[next]);
  } else if (e.key === 'Enter') {
    activateItem(deck.focusedItem());
  } else if (e.key === 'Escape') {
    if (state.forceDeckCardsView && resolveEffectiveWallpaper().path) {
      state.forceDeckCardsView = false;
      syncWallpaperHomeMode();
    } else {
      post('hide_window');
    }
  }
});

// Mouse thumb side buttons (Back = button 3, Forward = button 4)
window.addEventListener('mouseup', (e) => {
  if (e.button !== 3 && e.button !== 4) return;
  e.preventDefault();
  if (e.button === 3) {
    if (state.voiceOverlayOpen) {
      post('dismiss_voice_overlay');
      return;
    }
    if (document.getElementById('deckPromptModal')?.classList.contains('open')) {
      closeDeckPrompt(null);
    } else if (document.getElementById('hidConflictDialog')) {
      document.getElementById('hidConflictDialog')?.remove();
    } else if (document.getElementById('sysmonModal')?.classList.contains('open')) {
      closeSysmonCockpit(true);
    } else if (document.getElementById('fileHubModal')?.classList.contains('open')) {
      if (!document.getElementById('fhQuickLook')?.classList.contains('hidden')) closeFileHubQuickLook();
      else closeFileHub(true);
    } else if (document.getElementById('controlCenterModal')?.classList.contains('open')) {
      closeControlCenter();
    } else if (document.getElementById('notifModal')?.classList.contains('open')) {
      closeNotifDrawer();
    } else if (document.getElementById('snapHudModal')?.classList.contains('open')) {
      closeSnapHud();
    } else if (document.getElementById('lanShareModal')?.classList.contains('open')) {
      closeLanShareModal();
    } else if (document.getElementById('calendarModal')?.classList.contains('open')) {
      closeCalendarModal();
    } else if (document.getElementById('orgStudioModal')?.classList.contains('open')) {
      closeOrgStudioModal();
    } else if (document.getElementById('copilotModal').classList.contains('open')) {
      closeCopilotModal();
    } else if (document.getElementById('overviewModal').classList.contains('open')) {
      closeOverview(true);
    } else if (document.getElementById('searchModal').classList.contains('open')) {
      closeSearchModal();
    } else if (document.getElementById('historyModal')?.classList.contains('open')) {
      closeHistoryModal();
    } else if (document.getElementById('importModal').classList.contains('open')) {
      closeImportModal();
    } else if (document.getElementById('settingsDrawer').classList.contains('open')) {
      toggleSettingsDrawer(false);
    } else if (document.getElementById('theaterOverlay').classList.contains('open')) {
      const ps = document.getElementById('playerStage');
      if (!ps.classList.contains('hidden')) {
        document.getElementById('localVideoPlayer').pause();
        ps.classList.add('hidden');
        document.getElementById('theaterGrid').classList.remove('hidden');
      } else {
        closeTheater();
      }
    } else if (state.category === 'ai') {
      selectCategory('all');
    } else {
      deck.step(-1);
    }
  } else if (e.button === 4) {
    if (isAnyFloatingCockpitOpen() || state.category === 'ai') return;
    if (document.getElementById('theaterOverlay').classList.contains('open')) {
      const ps = document.getElementById('playerStage');
      if (!ps.classList.contains('hidden')) playVideoAt(state.playingVideoIdx + 1);
    } else {
      deck.step(1);
    }
  }
});

// ==================== CYBER AI STREAM, TODOS, SYSTEM CENTER & VOICE COPILOT ====================
let activeTtsAudio = null;
let activeTtsSrcNode = null;
let queuedTtsNext = null;
let ttsGeneration = 0;
let ttsAudioCtx = null;
let ttsVocalGain = null;
let ttsVocalLimiter = null;
let ttsAnalyser = null;
let ttsFreqBuf = null;

function ensureTtsVocalBus() {
  const AC = window.AudioContext || window.webkitAudioContext;
  if (!AC) return null;
  if (!ttsAudioCtx) ttsAudioCtx = new AC();
  if (ttsAudioCtx.state === 'suspended') ttsAudioCtx.resume().catch(() => {});
  if (!ttsVocalGain) {
    // Broadcast vocal mastering chain: +5.3 dB presence boost + soft peak limiter (zero clipping)
    // Ensures CosyVoice2 / IndexTTS / Fish Audio / Edge-TTS all speak loud & clear over ducked BGM.
    const gain = ttsAudioCtx.createGain();
    gain.gain.value = 1.85;
    const limiter = ttsAudioCtx.createDynamicsCompressor();
    limiter.threshold.value = -6;
    limiter.knee.value = 8;
    limiter.ratio.value = 10;
    limiter.attack.value = 0.002;
    limiter.release.value = 0.12;
    const analyser = ttsAudioCtx.createAnalyser();
    analyser.fftSize = 256;
    analyser.smoothingTimeConstant = 0.65;
    gain.connect(limiter);
    limiter.connect(analyser);
    analyser.connect(ttsAudioCtx.destination);
    ttsVocalGain = gain;
    ttsVocalLimiter = limiter;
    ttsAnalyser = analyser;
    ttsFreqBuf = new Uint8Array(analyser.frequencyBinCount);
  }
  return ttsVocalGain;
}

// Ultra-subtle 0ms Web Audio tactile sci-fi earcons (Apple/Jarvis feedback — zero wait!)
function playCyberChime(kind = 'exec') {
  try {
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    if (!ttsAudioCtx) ttsAudioCtx = new AC();
    if (ttsAudioCtx.state === 'suspended') ttsAudioCtx.resume().catch(() => {});
    const now = ttsAudioCtx.currentTime;
    const osc = ttsAudioCtx.createOscillator();
    const gain = ttsAudioCtx.createGain();
    osc.type = 'sine';
    if (kind === 'listen') {
      osc.frequency.setValueAtTime(520, now);
      osc.frequency.exponentialRampToValueAtTime(760, now + 0.065);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.055, now + 0.014);
      gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.09);
      osc.connect(gain); gain.connect(ttsAudioCtx.destination);
      osc.start(now); osc.stop(now + 0.095);
    } else if (kind === 'done') {
      osc.frequency.setValueAtTime(587.3, now);
      osc.frequency.setValueAtTime(880, now + 0.055);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.055, now + 0.014);
      gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.16);
      osc.connect(gain); gain.connect(ttsAudioCtx.destination);
      osc.start(now); osc.stop(now + 0.17);
    } else {
      osc.frequency.setValueAtTime(640, now);
      osc.frequency.exponentialRampToValueAtTime(920, now + 0.05);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.05, now + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.075);
      osc.connect(gain); gain.connect(ttsAudioCtx.destination);
      osc.start(now); osc.stop(now + 0.08);
    }
  } catch (_) {}
}

function updateVoiceLiveBadge() {
  const lbl = document.getElementById('voiceLiveLabel');
  if (!lbl) return;
  if (state.isListening) {
    const inp = document.getElementById('copilotInput');
    lbl.textContent = (inp && inp.value.trim())
      ? '正在录入 · 实时转写（回车立即发送）'
      : '正在录入 · 请直接说话...';
  } else if (state.isSpeaking) {
    lbl.textContent = 'AI 语音播报中 · 点声波随时打断';
  } else {
    lbl.textContent = '点击声波说话 · Alt+V';
  }
}

function setSpeakingVisual(active) {
  state.isSpeaking = !!active;
  if (!active) {
    state.ttsLevel = 0;
    state.ttsTone = 0;
    scheduleThreadFade(5500);
  } else {
    clearTimeout(scheduleThreadFade._t);
    document.getElementById('copilotThread')?.classList.remove('fading-out');
  }
  document.getElementById('copilotVoiceDeck')?.classList.toggle('speaking', !!active);
  document.getElementById('aiLeftPanel')?.classList.toggle('speaking', !!active);
  updateVoiceLiveBadge();
}

function stopTtsSpeaking() {
  ttsGeneration += 1;
  queuedTtsNext = null;
  setSpeakingVisual(false);
  post('tts_playback_state', { playing: false });
  try {
    if (activeTtsSrcNode) {
      try { activeTtsSrcNode.disconnect(); } catch (_) {}
      activeTtsSrcNode = null;
    }
    if (activeTtsAudio) {
      activeTtsAudio.pause();
      activeTtsAudio.currentTime = 0;
      activeTtsAudio.src = '';
      activeTtsAudio = null;
    }
  } catch (_) {}
  try {
    if ('speechSynthesis' in window) window.speechSynthesis.cancel();
  } catch (_) {}
}

function fallbackBrowserSpeak(text, gen) {
  const isBackendPriority = typeof gen === 'number' && (gen === 0 || gen >= 1000000000);
  if (!isBackendPriority && typeof gen === 'number' && gen !== ttsGeneration) return;
  if (!isBackendPriority && state.isListening) return;
  try {
    if (!('speechSynthesis' in window)) return;
    window.speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(String(text));
    u.lang = 'zh-CN';
    u.rate = 1.08;
    const voices = window.speechSynthesis.getVoices() || [];
    const zh = voices.find(v => /zh-CN|Chinese/i.test(v.lang) && /Xiaoxiao|Yunxi|Microsoft/i.test(v.name))
      || voices.find(v => /zh/i.test(v.lang));
    if (zh) u.voice = zh;
    u.onstart = () => {
      setSpeakingVisual(true);
      post('tts_playback_state', { playing: true });
    };
    u.onend = () => {
      setSpeakingVisual(false);
      post('tts_playback_state', { playing: false });
    };
    u.onerror = () => {
      setSpeakingVisual(false);
      post('tts_playback_state', { playing: false });
    };
    window.speechSynthesis.speak(u);
  } catch (_) {}
}

function playCyberTtsAudio(absPath, gen) {
  const isBackendPriority = typeof gen === 'number' && (gen === 0 || gen >= 1000000000);
  if (!isBackendPriority && typeof gen === 'number' && gen !== ttsGeneration) return;
  if (!isBackendPriority && state.isListening) return;
  try {
    if (activeTtsSrcNode) {
      try { activeTtsSrcNode.disconnect(); } catch (_) {}
      activeTtsSrcNode = null;
    }
    if (activeTtsAudio) {
      activeTtsAudio.pause();
      activeTtsAudio.src = '';
      activeTtsAudio = null;
    }
    const audio = new Audio();
    audio.crossOrigin = 'anonymous';
    audio.src = mediaUrl(absPath);
    audio.volume = 1.0;
    activeTtsAudio = audio;

    // Wire real-time Web Audio broadcast vocal bus (gain + soft limiter + FFT analyzer)
    try {
      const bus = ensureTtsVocalBus();
      if (bus && ttsAudioCtx) {
        const srcNode = ttsAudioCtx.createMediaElementSource(audio);
        srcNode.connect(bus);
        activeTtsSrcNode = srcNode;
      }
    } catch (_) {
      activeTtsSrcNode = null;
    }

    audio.onplay = () => {
      if (activeTtsAudio === audio) {
        setSpeakingVisual(true);
        post('tts_playback_state', { playing: true });
      }
    };
    audio.onended = () => {
      if (activeTtsAudio === audio) {
        if (activeTtsSrcNode) {
          try { activeTtsSrcNode.disconnect(); } catch (_) {}
          activeTtsSrcNode = null;
        }
        activeTtsAudio = null;
        if (queuedTtsNext && queuedTtsNext.gen === gen) {
          const nextItem = queuedTtsNext;
          queuedTtsNext = null;
          playCyberTtsAudio(nextItem.path, nextItem.gen, true);
        } else {
          setSpeakingVisual(false);
          post('tts_playback_state', { playing: false });
        }
      }
    };
    audio.onerror = () => {
      if (activeTtsAudio === audio) {
        if (activeTtsSrcNode) {
          try { activeTtsSrcNode.disconnect(); } catch (_) {}
          activeTtsSrcNode = null;
        }
        activeTtsAudio = null;
        setSpeakingVisual(false);
        post('tts_playback_state', { playing: false });
      }
    };
    audio.play().catch(() => {
      setSpeakingVisual(false);
      post('tts_playback_state', { playing: false });
    });
  } catch (_) {
    setSpeakingVisual(false);
    post('tts_playback_state', { playing: false });
  }
}

function speakText(text, taskKind = 'chat', toneStyle = null) {
  if (!text || state.config?.settings?.ai?.tts_enabled === false || state.isListening) return;
  stopTtsSpeaking();
  const gen = ttsGeneration;
  post('tts_speak', { text: String(text), gen, task_kind: taskKind, tone_style: toneStyle || null });
}

function renderSelfDevPinned(sd) {
  if (!sd) return;
  const sidEl = document.getElementById('selfDevSid');
  const badgeEl = document.getElementById('selfDevBadge');
  const listEl = document.getElementById('selfDevHistoryList');
  if (!sidEl || !badgeEl || !listEl) return;

  const sid = String(sd.session_id || '').trim();
  const running = !!sd.running;
  const cur = String(sd.current_task || '').trim();
  badgeEl.textContent = running ? '改装中…' : '常驻待命';
  badgeEl.classList.toggle('running', running);
  sidEl.textContent = running && cur
    ? `⚡ 正在改装：${cur.slice(0, 24)}`
    : (sid ? `CLI 专享会话 · ${sid.slice(0, 8)}（独立隔离）` : 'CLI 专享会话 · 就绪');

  const hist = Array.isArray(sd.history) ? sd.history : [];
  if (!hist.length) {
    listEl.innerHTML = `<div class="sd-empty">语音说「帮我改一下主舱…」即可由本专享会话后台完成并记录于此</div>`;
    return;
  }
  listEl.innerHTML = hist.slice(0, 8).map((r) => {
    const dt = r.finished_at ? new Date(r.finished_at * 1000) : null;
    const tm = dt ? `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}` : '';
    const icon = r.ok ? '<span class="sd-ok">✓</span>' : '<span class="sd-err">!</span>';
    const txt = escapeHtml(String(r.prompt || r.summary || '主舱改装').slice(0, 28));
    return `<div class="sd-item" title="${escapeHtml(r.summary || r.prompt || '')}">${icon}<span>${txt}</span><span class="sd-time">${tm}</span></div>`;
  }).join('');
}

document.getElementById('selfDevQuickInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const inp = e.target;
    const val = inp.value.trim();
    if (!val) return;
    inp.value = '';
    post('run_self_dev', { prompt: val });
    showToast('🛠 已派发给专享主舱改装会话后台执行');
  }
});

function showTaskDoneBanner(title, detail, shouldSpeak = false) {
  const b = document.getElementById('taskDoneBanner');
  document.getElementById('taskDoneTitle').textContent = title || '任务已完成';
  document.getElementById('taskDoneDetail').textContent = detail || '';
  b.classList.add('show');
  playCyberChime('done');
  if (shouldSpeak) {
    if (detail) appendCopilotTurn('assistant', detail);
    speakText(detail || title, 'turret');
  }
  clearTimeout(showTaskDoneBanner._t);
  showTaskDoneBanner._t = setTimeout(() => b.classList.remove('show'), 5600);
}

const CYBER_GLYPHS = '01█▓▒░λ∆ΞΨ#$%<>/:+';
const TOOL_CN_MAP = {
  read_file: '正在查阅代码与文档',
  edit_file: '正在精修代码模块',
  write_file: '正在生成新文件',
  run_command: '正在终端执行任务',
  search_web: '正在全网检索信息',
  update_focus: '正在推进当前阶段',
  invoke_subagent: '正在调度子智能体协作',
  manage_task: '正在同步后台任务进度',
};
let cyberAmbientIdx = 0;

function getLiveAmbientWhisper() {
  // ZERO static boilerplate! Dynamically narrate REAL live Antigravity App + CLI turret telemetry!
  const pool = [];
  const turrets = state.turrets || [];
  for (const t of turrets) {
    if (t.cyber_line) pool.push([t.source === 'cli' ? 'AGY' : 'AGENT', t.cyber_line]);
    if (t.next_hint) pool.push(['STREAM', `[${t.callsign}] ${t.next_hint}`]);
    const progStep = (t.steps || []).find(s => s.status === 'in_progress');
    if (progStep) {
      pool.push(['AGY', `⚡ [${t.callsign}] 正在突破「${progStep.title}」(${t.done_count}/${t.total_count})`]);
    }
  }
  if (pool.length === 0) {
    const latestWin = (state.runningWindows || [])[0]?.title || '';
    pool.push(['AGY', '双联炮塔热备待命 · 对赛博斯说「一号炮塔开火」立即突击！']);
    if (latestWin) pool.push(['STREAM', `战场监控锁定 · ${latestWin.slice(0, 26)}`]);
  }
  const pick = pool[cyberAmbientIdx % pool.length];
  cyberAmbientIdx += 1;
  return pick;
}

function renderTurretLiveDeck(turrets) {
  state.turrets = Array.isArray(turrets) ? turrets : [];
  const deckEl = document.getElementById('turretLiveDeck');
  if (!deckEl) return;
  if (state.turrets.length === 0) {
    deckEl.innerHTML = '';
    return;
  }
  deckEl.innerHTML = state.turrets.slice(0, 2).map(t => {
    const prog = t.total_count > 0 ? ` · ${t.done_count}/${t.total_count}` : '';
    const stepsHtml = (t.steps || []).slice(-4).map(s => {
      const ico = s.status === 'done' ? '✓' : s.status === 'in_progress' ? '▶' : '○';
      return `<div class="ts-row ${escapeHtml(s.status)}">${ico} ${escapeHtml(s.title)}</div>`;
    }).join('');
    const fallbackRow = !stepsHtml
      ? `<div class="ts-row in_progress">⚡ ${escapeHtml(t.current_step || t.topic)}</div>`
      : '';
    return `
      <div class="turret-block ${t.is_active ? 'active' : ''}" data-turret-src="${escapeHtml(t.source)}" data-turret-id="${escapeHtml(t.session_id)}" title="点击锁定此炮塔直接免确认开火">
        <div class="turret-hdr">
          <span class="turret-fire-hint">[点此开火]</span>
          <span>${escapeHtml(t.callsign)}${prog} · ${escapeHtml(t.updated_label)}</span>
          <span class="turret-dot"></span>
        </div>
        <div class="turret-steps-inline">${stepsHtml || fallbackRow}</div>
      </div>
    `;
  }).join('');
}

document.getElementById('turretLiveDeck')?.addEventListener('click', (e) => {
  const blk = e.target.closest('.turret-block');
  if (!blk) return;
  const src = blk.dataset.turretSrc || 'app';
  const sid = blk.dataset.turretId || '';
  switchRightStageTab('agy');
  setTimeout(() => {
    const sel = document.getElementById('agySessionSelect');
    const targetVal = `${src}|${sid}`;
    if (sel && Array.from(sel.options).some(o => o.value === targetVal)) {
      sel.value = targetVal;
    }
    document.getElementById('agyPromptInput')?.focus();
  }, 120);
});

function renderVoicePacksHub() {
  const grid = document.getElementById('voicePacksGrid');
  if (!grid) return;
  const packs = state.voicePacks || [];
  const activeId = state.config?.settings?.ai?.active_voice_pack || 'cyberus_tactical';
  const dlProg = state.voicePackDownloadProg || {};

  grid.innerHTML = packs.map(p => {
    const isActive = p.id === activeId;
    const prog = dlProg[p.id];
    const dlLabel = prog
      ? `⬇ 缓存中 ${prog.done}/${prog.total}`
      : p.downloaded
      ? '✓ 离线秒播'
      : '⬇ 下载套件';
    return `
      <div class="vp-card ${isActive ? 'active' : ''} ${p.enabled ? '' : 'disabled'}" data-vp-id="${escapeHtml(p.id)}">
        <div class="vp-top">
          <span class="vp-name">${escapeHtml(p.name)}</span>
          <span class="vp-badge">${escapeHtml(p.badge)}</span>
        </div>
        <div class="vp-desc">${escapeHtml(p.persona)}</div>
        <div class="vp-btns">
          <button type="button" class="vp-btn ${isActive ? 'primary' : ''}" data-vp-act="use">${isActive ? '✓ 主力使用中' : '设为主力'}</button>
          <button type="button" class="vp-btn" data-vp-act="audition">▶ 试听</button>
          <button type="button" class="vp-btn ${p.downloaded ? 'done' : ''}" data-vp-act="download">${dlLabel}</button>
          <button type="button" class="vp-btn" data-vp-act="toggle">${p.enabled ? '关闭' : '开启'}</button>
        </div>
      </div>
    `;
  }).join('');

  const routing = state.config?.settings?.ai?.task_voice_routing || {};
  document.querySelectorAll('.vp-route-sel').forEach(sel => {
    const tk = sel.dataset.taskRoute;
    const cur = routing[tk] || 'auto';
    sel.innerHTML = `<option value="auto">跟随主力语音包</option>` + packs
      .filter(p => p.enabled)
      .map(p => `<option value="${escapeHtml(p.id)}">${escapeHtml(p.name)}</option>`)
      .join('');
    sel.value = cur;
  });
}

document.getElementById('voicePacksGrid')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-vp-act]');
  const card = e.target.closest('[data-vp-id]');
  if (!btn || !card) return;
  e.stopPropagation();
  const pid = card.dataset.vpId;
  const act = btn.dataset.vpAct;
  const ai = { ...(state.config?.settings?.ai || {}) };
  const pack = (state.voicePacks || []).find(p => p.id === pid);
  if (act === 'use') {
    ai.active_voice_pack = pid;
    ai.disabled_voice_packs = (ai.disabled_voice_packs || []).filter(x => x !== pid);
    if (pack) {
      ai.tts_voice = pack.voice;
      pack.enabled = true;
    }
    saveSettingsPatch({ ai });
    renderVoicePacksHub();
    post('audition_voice_pack', { pack_id: pid, gen: ++ttsGeneration });
    showToast(`🎙 赛博斯已切换语音包：${pack?.name || pid}`);
  } else if (act === 'audition') {
    post('audition_voice_pack', { pack_id: pid, gen: ++ttsGeneration });
    showToast(`▶ 正在试听「${pack?.name || pid}」...`);
  } else if (act === 'download') {
    state.voicePackDownloadProg[pid] = { done: 0, total: Math.max(1, (pack?.phrases || []).length || 6) };
    renderVoicePacksHub();
    post('download_voice_pack', { pack_id: pid });
  } else if (act === 'toggle') {
    const list = new Set(ai.disabled_voice_packs || []);
    const willDisable = !list.has(pid);
    if (willDisable) list.add(pid);
    else list.delete(pid);
    ai.disabled_voice_packs = Array.from(list);
    if (pack) pack.enabled = !willDisable;
    saveSettingsPatch({ ai });
    renderVoicePacksHub();
    showToast(willDisable ? `已停用语音包「${pack?.name || pid}」` : `已启用语音包「${pack?.name || pid}」`);
  }
});

document.querySelectorAll('.vp-route-sel').forEach(sel => {
  sel.addEventListener('change', () => {
    const ai = { ...(state.config?.settings?.ai || {}) };
    const routing = { ...(ai.task_voice_routing || {}) };
    routing[sel.dataset.taskRoute] = sel.value;
    ai.task_voice_routing = routing;
    saveSettingsPatch({ ai });
    showToast('已保存该任务场景的专属语音包');
  });
});

function stylizeCyberLine(tag, rawText) {
  const txt = String(rawText || '').trim();
  if (/^Calling\s+(\w+)\(\)/i.test(txt)) {
    const fn = txt.match(/^Calling\s+(\w+)\(\)/i)[1].toLowerCase();
    return `反重力 · ${TOOL_CN_MAP[fn] || `调用工具 ${fn}`}`;
  }
  if (/^AUTO_EXEC\s*\/\//i.test(txt)) {
    return `正在执行 · ${txt.replace(/^AUTO_EXEC\s*\/\//i, '').trim()}`;
  }
  if (/^EXEC\s*\/\//i.test(txt)) {
    return `正在执行 · ${txt.replace(/^EXEC\s*\/\//i, '').trim()}`;
  }
  return txt.replace(/\s+/g, ' ').slice(0, 38);
}

function pushHackerLine(tag, text) {
  const box = document.getElementById('hackerStreamBox');
  const led = document.getElementById('cyberLed');
  if (!box) return;

  const colorCls = /agent|plan|agy/i.test(tag) ? 'c-violet'
    : /ps1|exec|cua/i.test(tag) ? 'c-amber'
    : /mic/i.test(tag) ? 'c-pink'
    : /stream|out/i.test(tag) ? 'c-emerald' : '';
  const glyphTag = /agent|plan|agy/i.test(tag) ? 'λ'
    : /ps1|exec|cua/i.test(tag) ? '»'
    : /mic/i.test(tag) ? '◉'
    : /stream|out/i.test(tag) ? '∆' : '::';

  const finalStr = stylizeCyberLine(tag, text);
  if (!finalStr) return;

  // Dim older live lines gracefully
  Array.from(box.children).forEach((el, idx, arr) => {
    if (idx < arr.length - 2) el.classList.add('aging');
  });

  const row = document.createElement('div');
  row.className = `cyber-kline ${colorCls}`;
  row.style.marginRight = `${Math.floor(Math.random() * 48)}px`;
  row.innerHTML = `<span class="ck-text"></span><span class="ck-glyph">${glyphTag}</span>`;
  box.appendChild(row);

  // Keep at most 6 floating lines on canvas so it NEVER becomes a heavy log wall
  while (box.children.length > 6) {
    const oldest = box.firstElementChild;
    if (oldest) oldest.remove();
  }

  requestAnimationFrame(() => row.classList.add('live'));

  // Cyberpunk glyph-scramble decode animation (letters jump & decode into neon text!)
  const span = row.querySelector('.ck-text');
  let step = 0;
  const totalSteps = Math.max(10, Math.min(24, finalStr.length + 6));
  const decodeTimer = setInterval(() => {
    step += 1;
    const locked = Math.floor((step / totalSteps) * finalStr.length);
    let out = finalStr.slice(0, locked);
    const scrambleLen = Math.min(4, finalStr.length - locked);
    for (let k = 0; k < scrambleLen; k++) {
      out += CYBER_GLYPHS[Math.floor(Math.random() * CYBER_GLYPHS.length)];
    }
    span.textContent = out;
    if (step >= totalSteps) {
      span.textContent = finalStr;
      clearInterval(decodeTimer);
    }
  }, 26);

  led?.classList.add('pulsing');
  clearTimeout(pushHackerLine._ledT);
  pushHackerLine._ledT = setTimeout(() => led?.classList.remove('pulsing'), 1800);

  // Smooth auto fade-out lifecycle: hold -> dim -> dissolve into mist
  setTimeout(() => {
    if (row.isConnected) row.classList.add('aging');
  }, 4800);
  setTimeout(() => {
    if (!row.isConnected) return;
    row.classList.add('fading');
    setTimeout(() => { if (row.isConnected) row.remove(); }, 680);
  }, 7800);
}

// Ambient floating kinetic cyberpunk micro-glyph shimmer canvas (Active ONLY in AI 领域!)
(function startCyberKineticCanvas() {
  const canvas = document.getElementById('cyberKineticCanvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const glyphs = '01λ∆ΞΨ09AF#$%<>:/'.split('');
  const cols = 22;
  const drops = Array.from({ length: cols }, (_, i) => ({
    x: (i + 0.5) * (canvas.width / cols),
    y: Math.random() * canvas.height,
    vy: 0.45 + Math.random() * 1.15,
    alpha: 0.1 + Math.random() * 0.35,
    ch: glyphs[Math.floor(Math.random() * glyphs.length)],
    hue: i % 5 === 0 ? '#ff3b9a' : i % 3 === 0 ? '#00ff9d' : '#00f5ff',
    tick: Math.floor(Math.random() * 30),
  }));

  let lastTs = 0;
  let kineticRafId = 0;
  function tick(now) {
    if (state.deckPaused || !document.body.classList.contains('ai-stage-active') || state.rightTab !== 'stream') {
      kineticRafId = 0;
      return;
    }
    kineticRafId = requestAnimationFrame(tick);
    if (now - lastTs < 34) return; // smooth ~30fps low-power ambient shimmer
    lastTs = now;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.font = '600 11px "Cascadia Code", Consolas, monospace';
    for (const d of drops) {
      d.y -= d.vy;
      d.tick += 1;
      if (d.tick % 9 === 0) d.ch = glyphs[Math.floor(Math.random() * glyphs.length)];
      if (d.y < -16) {
        d.y = canvas.height + 12;
        d.alpha = 0.08 + Math.random() * 0.36;
      }
      ctx.globalAlpha = d.alpha * (0.65 + 0.35 * Math.sin(now * 0.003 + d.x));
      ctx.fillStyle = d.hue;
      ctx.fillText(d.ch, d.x, d.y);
    }
    ctx.globalAlpha = 1;
  }
  window.__kickCyberKinetic = () => {
    if (!kineticRafId && !state.deckPaused && document.body.classList.contains('ai-stage-active') && state.rightTab === 'stream') {
      kineticRafId = requestAnimationFrame(tick);
    }
  };
  window.__kickCyberKinetic();

  // Subtle ambient cyber-text drift when AI 领域 is visible — real readable Chinese status!
  setInterval(() => {
    if (state.deckPaused || !document.body.classList.contains('ai-stage-active') || state.rightTab !== 'stream') return;
    const box = document.getElementById('hackerStreamBox');
    if (box && box.children.length < 4) {
      const [tg, tx] = getLiveAmbientWhisper();
      pushHackerLine(tg, tx);
    }
  }, 3200);
})();

state.pendingEvictingTodos = [];
state.lastRenderedTodos = [];

function renderTodos() {
  const listEl = document.getElementById('todoList');
  const badge = document.getElementById('todoCountBadge');
  const capEl = document.getElementById('todoDailyCap');
  if (!listEl) return;
  const todos = (state.config?.todos || []).slice(0, 10);
  const pendingCount = todos.filter(t => !t.done).length;
  if (badge) badge.textContent = `${pendingCount} 项待办`;
  if (capEl) capEl.textContent = `今日 ${todos.length}/10`;

  const currentIds = new Set(todos.map(t => t.id));
  const evicting = (state.pendingEvictingTodos || []).filter(t => t && !currentIds.has(t.id));
  state.pendingEvictingTodos = [];
  state.lastRenderedTodos = todos.map(t => ({ ...t }));

  if (todos.length === 0 && evicting.length === 0) {
    listEl.innerHTML = `<div style="font-size:11.5px;color:rgba(148,163,184,0.68);text-align:center;padding:18px 6px;">今日待办已清空 · 每日零点自动刷新（最多保留 10 条）</div>`;
    return;
  }

  const renderRow = (t, extraCls = '', delayMs = 0) => {
    const isRunningAi = !t.done && String(t.id || '').startsWith('ai-task-');
    const styleAttr = delayMs > 0 ? ` style="animation-delay:${delayMs}ms"` : '';
    return `
    <div class="todo-card ${t.done ? 'done' : ''} ${extraCls}" data-todo-id="${escapeHtml(t.id)}"${styleAttr}>
      <button class="todo-check-ring" data-toggle-todo="${escapeHtml(t.id)}" title="标记完成">${t.done ? '✓' : ''}</button>
      <span class="todo-card-text" title="${escapeHtml(t.text)}">${escapeHtml(t.text)}</span>
      ${isRunningAi ? `<span class="todo-running-pill">执行中</span>` : (!t.done ? `<button class="todo-ai-run" data-ai-todo="${escapeHtml(t.text)}" title="让 DeepSeek 规划并执行此待办">⚡</button>` : '')}
      <button class="todo-del" data-del-todo="${escapeHtml(t.id)}" title="删除">×</button>
    </div>
  `;
  };

  const activeHtml = todos.map(t => renderRow(t)).join('');
  const evictHtml = evicting.map((t, idx) => renderRow(t, 'evicting', idx * 120)).join('');
  listEl.innerHTML = activeHtml + evictHtml;

  if (evicting.length > 0) {
    const totalMs = 1420 + evicting.length * 120;
    setTimeout(() => {
      listEl.querySelectorAll('.todo-card.evicting').forEach(el => el.remove());
      if (listEl.children.length === 0 && (state.config?.todos || []).length === 0) {
        listEl.innerHTML = `<div style="font-size:11.5px;color:rgba(148,163,184,0.68);text-align:center;padding:18px 6px;">今日待办已清空 · 每日零点自动刷新（最多保留 10 条）</div>`;
      }
    }, totalMs);
  }
}

function switchRightStageTab(tab) {
  state.rightTab = tab;
  document.querySelectorAll('[data-rtab]').forEach(b => b.classList.toggle('active', b.dataset.rtab === tab));
  const isText = tab === 'gemini-text';
  const isBanana = tab === 'gemini-banana';
  const isTts = tab === 'gemini-tts';
  const isStream = tab === 'stream';
  const isAgy = tab === 'agy';
  const isShell = tab === 'powershell' || tab === 'cmd';
  document.getElementById('aiRightPanel')?.classList.toggle('shell-open', !isStream);
  document.getElementById('rtab-gemini-text')?.classList.toggle('hidden', !isText);
  document.getElementById('rtab-gemini-banana')?.classList.toggle('hidden', !isBanana);
  document.getElementById('rtab-gemini-tts')?.classList.toggle('hidden', !isTts);
  document.getElementById('rtab-stream')?.classList.toggle('hidden', !isStream);
  document.getElementById('rtab-agy')?.classList.toggle('hidden', !isAgy);
  document.getElementById('rtab-shell')?.classList.toggle('hidden', !isShell);
  if (isStream) {
    window.__kickCyberKinetic?.();
  } else if (isAgy) {
    post('list_agy_sessions');
    setTimeout(() => document.getElementById('agyPromptInput')?.focus(), 50);
  } else if (isText) {
    setTimeout(() => document.getElementById('geminiTextInput')?.focus(), 50);
  } else if (isBanana) {
    setTimeout(() => document.getElementById('bananaPromptInput')?.focus(), 50);
  } else if (isTts) {
    setTimeout(() => document.getElementById('geminiTtsText')?.focus(), 50);
  } else if (isShell) {
    const cwdLabel = state.shellCwd || '~';
    const shortCwd = cwdLabel.length > 26 ? '…' + cwdLabel.slice(-24) : cwdLabel;
    document.getElementById('embeddedShellPrompt').textContent = `${tab === 'cmd' ? 'CMD' : 'PS'} ${shortCwd}>`;
  }
}

function appendAgyStreamLine(tag, text) {
  const out = document.getElementById('agyStreamOut');
  if (!out || !text) return;
  const div = document.createElement('div');
  const cls = /cua/i.test(tag) ? 'cua' : /agy|agent/i.test(tag) ? 'agy' : 'out';
  div.className = `sh-line ${cls}`;
  const prefix = /cua/i.test(tag) ? '[CUA]' : /agent/i.test(tag) ? '[TOOL]' : '[AGY]';
  div.textContent = `${prefix} ${text}`;
  out.appendChild(div);
  while (out.children.length > 160) out.removeChild(out.firstChild);
  if (!state.deckPaused) out.scrollTop = out.scrollHeight;
}

function renderAgySessionsDropdown(sessions, hasCua, hasAgy) {
  const sel = document.getElementById('agySessionSelect');
  const pill = document.getElementById('agyEnginePill');
  if (pill) {
    pill.textContent = `${hasCua ? 'CUA 后台在线' : 'UIA 模式'} · ${hasAgy ? 'AGY 免确认' : 'CLI 未装'}`;
  }
  if (!sel) return;
  const prev = sel.value;
  const list = Array.isArray(sessions) ? sessions : [];
  if (list.length === 0) {
    sel.innerHTML = `<option value="latest_app|">新建反重力 CLI 专属会话</option>`;
    return;
  }
  sel.innerHTML = list.map(s => {
    const badge = s.source === 'app'
      ? (s.linked_cli_id ? '🔗 App→CLI' : '🌉 App桥接')
      : '⚡ CLI';
    const val = `${s.source}|${s.id}`;
    return `<option value="${escapeHtml(val)}">[${badge}] ${escapeHtml(s.title)} · ${escapeHtml(s.updated_label)}</option>`;
  }).join('');
  if (prev && Array.from(sel.options).some(o => o.value === prev)) {
    sel.value = prev;
  }
}

document.getElementById('btnRefreshAgySessions')?.addEventListener('click', () => {
  post('list_agy_sessions');
  showToast('已刷新反重力 App / CLI 会话列表');
});

document.getElementById('agyPromptInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const prompt = String(e.target.value || '').trim();
    if (!prompt) return;
    e.target.value = '';
    const selVal = String(document.getElementById('agySessionSelect')?.value || 'latest_app|');
    const [session_source, session_id] = selVal.split('|');
    appendAgyStreamLine('AGY', `>>> ${prompt}`);
    pushHackerLine('AGY', `续跑指令 · ${prompt.slice(0, 32)}`);
    post('run_agy_session', {
      session_source: session_source || 'latest_app',
      session_id: session_id || '',
      prompt,
    });
  }
});

function appendShellLine(cls, text) {
  const out = document.getElementById('embeddedShellOut');
  if (!out) return;
  const div = document.createElement('div');
  div.className = `sh-line ${cls}`;
  div.textContent = text;
  out.appendChild(div);
  while (out.children.length > 120) out.removeChild(out.firstChild);
  out.scrollTop = out.scrollHeight;
}

let pendingShellStrategy = null;

function containsChineseChars(s) {
  return /[\u4e00-\u9fff]/.test(String(s || ''));
}

function hideShellStrategyCard() {
  pendingShellStrategy = null;
  const card = document.getElementById('shellStrategyCard');
  if (card) {
    card.classList.add('hidden');
    card.innerHTML = '';
  }
}

function requestGeminiShellStrategy(rawPrompt) {
  const prompt = String(rawPrompt || '').trim();
  if (!prompt) return;
  if (state.rightTab === 'stream' || state.rightTab === 'agy') switchRightStageTab('powershell');
  const sh = state.rightTab === 'cmd' ? 'cmd' : 'powershell';
  appendShellLine('sys', `✨ 正在调用 Gemini 策略引擎安全分析（不直接执行）: ${prompt}`);
  pushHackerLine('AGY', `Gemini 终端安全策略分析 · ${prompt.slice(0, 24)}`);
  const card = document.getElementById('shellStrategyCard');
  if (card) {
    card.className = 'shell-strategy-card';
    card.innerHTML = `<div class="ss-note" style="margin:0;">✦ Gemini 正在评估风险并生成最小权限执行策略，请稍候...</div>`;
  }
  post('translate_shell_strategy', { shell: sh, prompt, cwd: state.shellCwd });
}

function renderShellStrategyCard(strategy) {
  pendingShellStrategy = strategy;
  const card = document.getElementById('shellStrategyCard');
  if (!card) return;
  const risk = strategy.risk || 'safe';
  const badgeText = risk === 'danger'
    ? '🔴 高危拦截 · 强烈建议先核对'
    : risk === 'caution'
    ? '🟡 谨慎修改 · 请确认范围'
    : '🟢 安全只读 · 可放心执行';
  const stepsHtml = (strategy.strategy_steps || []).length > 0
    ? `<div class="ss-note" style="margin-bottom:4px;">步骤：${strategy.strategy_steps.map(escapeHtml).join(' → ')}</div>`
    : '';
  card.className = `shell-strategy-card risk-${risk}`;
  card.innerHTML = `
    <div class="ss-hdr">
      <span style="font-weight:700;color:#e2e8f0;">✨ ${escapeHtml(strategy.engine || 'Gemini')} 安全策略</span>
      <span class="ss-badge ${escapeHtml(risk)}">${badgeText}</span>
    </div>
    <div class="ss-note" style="color:#f1f5f9;">${escapeHtml(strategy.explanation || '')}</div>
    ${stepsHtml}
    <div class="ss-cmd">${escapeHtml(strategy.command || '')}</div>
    <div class="ss-note">🛡 安全评估：${escapeHtml(strategy.safety_notes || '')}</div>
    <div class="ss-actions">
      <button class="ai-preset-chip" id="btnCancelShellStrat">× 放弃</button>
      <button class="ai-preset-chip" id="btnExecShellStrat" style="border-color:rgba(52,211,153,0.55);color:#6ee7b7;">▶ 确认执行</button>
    </div>
  `;
  document.getElementById('btnCancelShellStrat')?.addEventListener('click', () => {
    hideShellStrategyCard();
    appendShellLine('sys', '已放弃该策略，未执行任何操作。');
  });
  document.getElementById('btnExecShellStrat')?.addEventListener('click', () => {
    const cmd = pendingShellStrategy?.command;
    hideShellStrategyCard();
    if (cmd) runEmbeddedCommand(cmd, true);
  });
}

function runEmbeddedCommand(rawCmd, forceRaw = false) {
  const cmd = String(rawCmd || '').trim();
  if (!cmd) return;
  if (!forceRaw && containsChineseChars(cmd)) {
    requestGeminiShellStrategy(cmd);
    return;
  }
  hideShellStrategyCard();
  if (state.rightTab === 'stream' || state.rightTab === 'agy') switchRightStageTab('powershell');
  const sh = state.rightTab === 'cmd' ? 'cmd' : 'powershell';
  state.shellHistory.push(cmd);
  state.shellHistIdx = state.shellHistory.length;
  appendShellLine('cmd', `${sh === 'cmd' ? 'CMD' : 'PS'} ${state.shellCwd || '~'}> ${cmd}`);
  pushHackerLine('PS1', `[${sh}] ${cmd}`);
  post('exec_embedded_shell', { shell: sh, cmd, cwd: state.shellCwd });
}

document.getElementById('btnGeminiStrategy')?.addEventListener('click', () => {
  const inp = document.getElementById('embeddedShellInput');
  const val = String(inp?.value || '').trim();
  if (!val) {
    showToast('请先输入你的中文需求，例如「查看内存最高的5个进程」');
    inp?.focus();
    return;
  }
  inp.value = '';
  requestGeminiShellStrategy(val);
});

document.getElementById('aiTermTabs').addEventListener('click', (e) => {
  const b = e.target.closest('[data-rtab]');
  if (b) switchRightStageTab(b.dataset.rtab);
});
document.getElementById('btnClearTerm')?.addEventListener('click', () => {
  if (state.rightTab === 'stream') {
    document.getElementById('hackerStreamBox').innerHTML = '';
  } else {
    document.getElementById('embeddedShellOut').innerHTML = '';
  }
});
document.getElementById('shellPresets').addEventListener('click', (e) => {
  const chip = e.target.closest('[data-scmd]');
  if (chip) runEmbeddedCommand(chip.dataset.scmd);
});
document.getElementById('embeddedShellInput').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const val = e.target.value;
    e.target.value = '';
    runEmbeddedCommand(val);
  } else if (e.key === 'ArrowUp') {
    if (state.shellHistory.length > 0) {
      e.preventDefault();
      state.shellHistIdx = Math.max(0, state.shellHistIdx - 1);
      e.target.value = state.shellHistory[state.shellHistIdx] || '';
    }
  } else if (e.key === 'ArrowDown') {
    if (state.shellHistory.length > 0) {
      e.preventDefault();
      state.shellHistIdx = Math.min(state.shellHistory.length, state.shellHistIdx + 1);
      e.target.value = state.shellHistory[state.shellHistIdx] || '';
    }
  }
});

document.getElementById('btnAddTodo')?.addEventListener('click', () => {
  const inp = document.getElementById('todoInput');
  const txt = inp?.value.trim() || '';
  if (!txt) return;
  inp.value = '';
  post('add_todo', { text: txt });
});
document.getElementById('btnStageAiPlan')?.addEventListener('click', () => {
  const inp = document.getElementById('todoInput');
  const txt = inp?.value.trim() || '';
  if (!txt) {
    openCopilotModal(false);
    return;
  }
  submitCopilotPrompt(txt);
});
document.getElementById('btnStageCaps')?.addEventListener('click', () => {
  toggleSettingsDrawer(true, 'tools');
});
document.getElementById('btnStageConfirm')?.addEventListener('click', confirmPendingPlan);
document.getElementById('btnStageCancel')?.addEventListener('click', cancelPendingPlan);
document.getElementById('todoInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    const txt = e.target.value.trim();
    if (!txt) return;
    e.target.value = '';
    post('add_todo', { text: txt });
  }
});
document.getElementById('todoList').addEventListener('click', (e) => {
  const aiBtn = e.target.closest('[data-ai-todo]');
  if (aiBtn) { submitCopilotPrompt(aiBtn.dataset.aiTodo); return; }
  const del = e.target.closest('[data-del-todo]');
  if (del) { post('delete_todo', { id: del.dataset.delTodo }); return; }
  const tog = e.target.closest('[data-toggle-todo]');
  if (tog) { post('toggle_todo', { id: tog.dataset.toggleTodo }); }
});
document.querySelectorAll('[data-media-act]').forEach(btn => {
  btn.addEventListener('click', () => {
    const act = btn.dataset.mediaAct;
    // Optimistic 0ms play/pause UI flip so button & vinyl respond instantly before SMTC round-trip!
    if (act === 'play_pause' && lastMusicState && lastMusicState.active) {
      const nextPlaying = !lastMusicState.playing;
      lastMusicState = { ...lastMusicState, playing: nextPlaying };
      const pb = document.getElementById('mfPlayBtn');
      if (pb) pb.textContent = nextPlaying ? '⏸' : '▶';
      document.getElementById('musicFloatHud')?.classList.toggle('playing', nextPlaying);
      document.getElementById('musicCenterBackdrop')?.classList.toggle('playing', nextPlaying);
      document.getElementById('musicVibeCanvas')?.classList.toggle('paused-still', !nextPlaying);
      if (nextPlaying) ensureMusicStageLoop();
    }
    post('media_control', { action: act });
  });
});

// Top-Right Power Popover (Lock / Sleep / Restart / Shutdown with inline 2-step safe confirmation)
let powerArmedAction = null;
let powerArmTimer = null;

function resetPowerArmed() {
  powerArmedAction = null;
  clearTimeout(powerArmTimer);
  document.querySelectorAll('#powerPopover .power-item[data-confirm="true"]').forEach((btn) => {
    btn.classList.remove('armed');
    const act = btn.dataset.power;
    const b = btn.querySelector('.pwr-body b');
    const sm = btn.querySelector('.pwr-body small');
    if (b) b.textContent = act === 'restart' ? '重启电脑' : '关机';
    if (sm) sm.textContent = '点击后再次确认';
  });
}

function closePowerPopover() {
  const pop = document.getElementById('powerPopover');
  const btn = document.getElementById('btnOpenPower');
  if (pop) pop.classList.add('hidden');
  if (btn) btn.classList.remove('active');
  resetPowerArmed();
}

function armPowerItem(act) {
  resetPowerArmed();
  const target = document.querySelector(`#powerPopover .power-item[data-power="${act}"]`);
  if (!target) return;
  powerArmedAction = act;
  target.classList.add('armed');
  const b = target.querySelector('.pwr-body b');
  const sm = target.querySelector('.pwr-body small');
  if (b) b.textContent = act === 'restart' ? '确认重启电脑？' : '确认立即关机？';
  if (sm) sm.textContent = '再次点击立即执行 · 5秒取消';
  powerArmTimer = setTimeout(resetPowerArmed, 5000);
}

function openPowerPopover(preArmAction = null) {
  closeHudToolsPopover?.();
  const pop = document.getElementById('powerPopover');
  const btn = document.getElementById('btnOpenPower');
  if (!pop || !btn) return;
  const r = btn.getBoundingClientRect();
  pop.style.top = `${Math.round(r.bottom + 36)}px`;
  pop.style.right = `${Math.max(16, Math.round(window.innerWidth - r.right))}px`;
  pop.classList.remove('hidden');
  btn.classList.add('active');
  resetPowerArmed();
  if (preArmAction === 'restart' || preArmAction === 'shutdown') {
    armPowerItem(preArmAction);
  }
}

document.getElementById('btnOpenPower')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const pop = document.getElementById('powerPopover');
  if (!pop) return;
  if (pop.classList.contains('hidden')) openPowerPopover();
  else closePowerPopover();
});

document.getElementById('btnQuitAndRestoreWin')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  openPowerPopover('quit_and_restore_windows');
});

document.getElementById('powerPopover')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const item = e.target.closest('.power-item[data-power]');
  if (!item) return;
  const act = item.dataset.power;
  const needsConfirm = item.dataset.confirm === 'true';
  if (needsConfirm && powerArmedAction !== act) {
    armPowerItem(act);
    return;
  }
  closePowerPopover();
  if (act === 'interstellar_lock') {
    post('enter_interstellar_lock');
    return;
  }
  if (act === 'preview_boot_warp') {
    post('preview_boot_warp');
    return;
  }
  post('open_system_action', { action: act });
});

document.addEventListener('click', (e) => {
  const wrap = document.getElementById('hudPowerWrap');
  const pop = document.getElementById('powerPopover');
  if (pop && !pop.contains(e.target) && (!wrap || !wrap.contains(e.target))) {
    closePowerPopover();
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closePowerPopover();
});

// Windows System Control Grid inside Centered Hub
document.getElementById('sysGrid')?.addEventListener('click', (e) => {
  const tile = e.target.closest('[data-sys]');
  if (!tile) return;
  const act = tile.dataset.sys;
  toggleSettingsDrawer(false);
  if (act === 'restart' || act === 'shutdown') {
    openPowerPopover(act);
    return;
  }
  post('open_system_action', { action: act });
});
document.getElementById('btnHubToggleTts')?.addEventListener('click', () => {
  const cur = state.config?.settings?.ai?.tts_enabled !== false;
  post('save_ai_config', { tts_enabled: !cur });
});

// AI Voice Copilot + Plan-Confirm + Capability Center + Native Windows Speech Engine
function setListeningVisual(active) {
  state.isListening = active;
  if (!active) {
    state.micLevel = 0;
    state.micTone = 0;
    document.getElementById('copilotInput')?.classList.remove('live-partial');
  }
  document.getElementById('aiLeftPanel')?.classList.toggle('listening', active);
  document.getElementById('copilotVoiceDeck')?.classList.toggle('listening', active);
  const pill = document.getElementById('voiceOrbIcon');
  if (pill) pill.textContent = active ? '● 正在收音 (点击停止)' : '点击收音';
  if (!active) {
    const db1 = document.getElementById('homeMicDb');
    const db2 = document.getElementById('copilotMicDb');
    if (db1) db1.textContent = '00dB';
    if (db2) db2.textContent = 'STANDBY · 00dB';
  }
  updateVoiceLiveBadge();
}

function stopVoiceListening() {
  if (state.isListening) {
    post('stop_voice_listen');
  }
  setListeningVisual(false);
}

function setHomeCaption(txt) {
  const el = document.getElementById('homeVoiceCaption');
  if (el) el.textContent = txt;
}

function startVoiceListening(forceStart = false) {
  if (state.isListening && !forceStart) {
    stopVoiceListening();
    return;
  }
  // Barge-in: immediately silence AI speech the moment user starts voice input
  stopTtsSpeaking();
  playCyberChime('listen');
  setListeningVisual(true);
  const vs = document.getElementById('voiceStatusText');
  if (vs) vs.textContent = '>> SenseVoice 正在聆听...';
  setHomeCaption('● 正在聆听，请直接说话...');
  post('start_voice_listen');
}

function handleNativeVoiceEvent(ev) {
  if (!ev || !ev.ev) return;
  const vs = document.getElementById('voiceStatusText');
  if (ev.ev === 'ready') {
    stopTtsSpeaking();
    setListeningVisual(true);
    if (vs) vs.textContent = '>> 🎧 正在持续收音...';
    setHomeCaption('>> ● LISTENING...');
  } else if (ev.ev === 'level') {
    const v = Math.max(0, Math.min(100, Number(ev.v) || 0));
    const tone = Math.max(0, Math.min(100, Number(ev.t) || 0));
    state.micLevel = v;
    state.micTone = tone;
    const db = String(Math.round(v)).padStart(2, '0');
    const db1 = document.getElementById('homeMicDb');
    const db2 = document.getElementById('copilotMicDb');
    if (db1) db1.textContent = `LIVE ${db}dB`;
    if (db2) db2.textContent = `REC · ${db}dB`;
  } else if (ev.ev === 'partial') {
    stopTtsSpeaking();
    const t = String(ev.text || '').trim();
    if (t && state.isListening) {
      const inp = document.getElementById('copilotInput');
      if (inp) {
        inp.value = t;
        inp.classList.add('live-partial');
      }
      setHomeCaption(`● ${t}`);
      updateVoiceLiveBadge();
    }
  } else if (ev.ev === 'interim') {
    stopTtsSpeaking();
    const t = String(ev.text || '').trim();
    if (t) {
      const inp = document.getElementById('copilotInput');
      if (inp && !inp.value.trim()) inp.placeholder = t;
      if (vs) vs.textContent = `>> ${t}`;
      setHomeCaption(`● ${t}`);
    }
  } else if (ev.ev === 'final') {
    const t = String(ev.text || '').trim();
    const meaningful = t.replace(/[\s，。！？、,.!?~～…·\-_"'“”‘’]+/g, '');
    setListeningVisual(false);
    const inp = document.getElementById('copilotInput');
    if (inp) inp.placeholder = '说一句话，实时出字；满意按回车直接发...';
    if (meaningful) {
      if (vs) vs.textContent = `>> ✅ 「${t}」`;
      setHomeCaption(`「${t}」`);
      if (!document.getElementById('copilotModal').classList.contains('open')) {
        openCopilotModal(false);
      }
      submitCopilotPrompt(t);
    } else {
      setHomeCaption('NEURAL VOICE READY');
    }
  } else if (ev.ev === 'timeout') {
    setListeningVisual(false);
    if (vs) vs.textContent = '>> 未检测到清晰语音';
    setHomeCaption('STANDBY');
  } else if (ev.ev === 'error') {
    setListeningVisual(false);
    const m = ev.msg || '麦克风设备异常';
    if (vs) vs.textContent = `>> ⚠ ${m}`;
    setHomeCaption(`ERR: ${m}`);
  } else if (ev.ev === 'stopped' || ev.ev === 'ended') {
    if (state.isListening) {
      setListeningVisual(false);
      if (vs) vs.textContent = '>> 已停止收音';
      setHomeCaption('STANDBY');
    }
  }
}

// 60fps Cyberpunk Holographic Audio Reactor & Mirrored Spectrum Canvas
(function startCyberReactorLoop() {
  const homeCanvas = document.getElementById('homeReactorCanvas');
  const copilotCanvas = document.getElementById('copilotReactorCanvas');
  const barSeeds = Array.from({ length: 64 }, (_, i) => Math.sin(i * 1.37) * 0.5 + 0.5);

  function renderHomeReactor(t, lvl, active) {
    if (!homeCanvas || !document.body.classList.contains('ai-stage-active')) return;
    const ctx = homeCanvas.getContext('2d');
    const w = homeCanvas.width, h = homeCanvas.height;
    const cx = w / 2, cy = h / 2;
    ctx.clearRect(0, 0, w, h);

    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(t * (active ? 1.2 : 0.3));
    ctx.strokeStyle = active ? 'rgba(255, 42, 133, 0.8)' : 'rgba(0, 245, 255, 0.48)';
    ctx.lineWidth = 1.3;
    ctx.setLineDash([6, 5, 2, 5]);
    ctx.beginPath();
    ctx.arc(0, 0, 34, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();

    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(-t * (active ? 1.65 : 0.4));
    for (let i = 0; i < 4; i++) {
      const a0 = i * (Math.PI / 2) + 0.16;
      const a1 = a0 + 0.85;
      ctx.strokeStyle = i % 2 === 0
        ? (active ? '#ff2a85' : '#00f5ff')
        : (active ? '#00f5ff' : 'rgba(139, 92, 246, 0.78)');
      ctx.lineWidth = active ? 2.2 : 1.5;
      ctx.beginPath();
      ctx.arc(0, 0, 28 + lvl * 2.5, a0, a1);
      ctx.stroke();
    }
    ctx.restore();

    const spikes = 28;
    const baseR = 17;
    for (let i = 0; i < spikes; i++) {
      const ang = (i / spikes) * Math.PI * 2 + t * 0.2;
      const wave = Math.sin(t * (active ? 9 : 2.6) + i * 0.65) * 0.5 + 0.5;
      const amp = active
        ? (3 + (lvl * 12 + 4) * (0.3 + 0.7 * wave * barSeeds[i]))
        : (2 + 3.5 * wave * barSeeds[i]);
      ctx.strokeStyle = active
        ? (i % 3 === 0 ? '#ff2a85' : i % 2 === 0 ? '#00f5ff' : '#00ff9d')
        : (i % 4 === 0 ? 'rgba(255, 42, 133, 0.65)' : 'rgba(0, 245, 255, 0.8)');
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(ang) * baseR, cy + Math.sin(ang) * baseR);
      ctx.lineTo(cx + Math.cos(ang) * (baseR + amp), cy + Math.sin(ang) * (baseR + amp));
      ctx.stroke();
    }
  }

  function renderCopilotDeck(t, lvl, tone, mode) {
    if (!copilotCanvas || !document.getElementById('copilotModal')?.classList.contains('open')) return;
    const ctx = copilotCanvas.getContext('2d');
    const w = copilotCanvas.width, h = copilotCanvas.height;
    const cy = h / 2;
    ctx.clearRect(0, 0, w, h);

    const isRec = mode === 'listening';
    const isSpk = mode === 'speaking';
    const isActive = isRec || isSpk;

    // Calm, silky Siri x Cyberpunk liquid-neon ribbons (graceful breathing, zero wild thrashing!)
    const freqScale = 0.92 + tone * 0.28;
    const spdScale = isActive ? (0.85 + lvl * 0.52) : 0.55;
    const ribbons = isRec
      ? [
          { color: 'rgba(255, 42, 133, 0.90)', amp: 1.0, freq: 1.85 * freqScale, speed: 2.3 * spdScale, phase: 0.0, lw: 2.5 },
          { color: 'rgba(0, 245, 255, 0.88)', amp: 0.80, freq: 2.55 * freqScale, speed: -1.9 * spdScale, phase: 1.5, lw: 2.1 },
          { color: 'rgba(0, 255, 157, 0.72)', amp: 0.58, freq: 3.35 * freqScale, speed: 2.8 * spdScale, phase: 3.0, lw: 1.6 },
          { color: 'rgba(255, 255, 255, 0.84)', amp: 0.40, freq: 2.25 * freqScale, speed: 2.6 * spdScale, phase: 0.7, lw: 1.2 },
        ]
      : isSpk
      ? [
          { color: 'rgba(0, 245, 255, 0.92)', amp: 1.0, freq: 1.9 * freqScale, speed: 2.1 * spdScale, phase: 0.2, lw: 2.5 },
          { color: 'rgba(168, 85, 247, 0.84)', amp: 0.78, freq: 2.65 * freqScale, speed: -1.7 * spdScale, phase: 1.8, lw: 2.1 },
          { color: 'rgba(0, 255, 180, 0.66)', amp: 0.55, freq: 3.45 * freqScale, speed: 2.5 * spdScale, phase: 3.2, lw: 1.6 },
          { color: 'rgba(240, 250, 255, 0.88)', amp: 0.38, freq: 2.35 * freqScale, speed: 2.3 * spdScale, phase: 1.0, lw: 1.2 },
        ]
      : [
          { color: 'rgba(0, 245, 255, 0.56)', amp: 0.9, freq: 1.8, speed: 1.25, phase: 0.0, lw: 1.8 },
          { color: 'rgba(139, 92, 246, 0.46)', amp: 0.7, freq: 2.4, speed: -1.0, phase: 1.6, lw: 1.4 },
          { color: 'rgba(255, 255, 255, 0.55)', amp: 0.4, freq: 2.1, speed: 1.4, phase: 0.7, lw: 1.0 },
        ];

    const baseHeight = isRec
      ? (7.5 + lvl * 27.5)
      : isSpk
      ? (6.8 + lvl * 25.0)
      : 4.0;

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const r of ribbons) {
      ctx.beginPath();
      const steps = 120;
      for (let i = 0; i <= steps; i++) {
        const u = i / steps;
        const x = u * w;
        const env = Math.pow(Math.sin(u * Math.PI), 1.8);
        const harmonic =
          Math.sin(u * Math.PI * 2 * r.freq + t * r.speed + r.phase) * 0.68 +
          Math.sin(u * Math.PI * 2 * (r.freq * 1.65) - t * (r.speed * 0.75)) * 0.24 +
          Math.sin(u * Math.PI * 2 * (r.freq * 2.4) + t * (r.speed * 1.1)) * 0.08 * tone;
        const yOff = harmonic * baseHeight * r.amp * env;
        if (i === 0) ctx.moveTo(x, cy + yOff);
        else ctx.lineTo(x, cy + yOff);
      }
      ctx.strokeStyle = r.color;
      ctx.lineWidth = r.lw;
      ctx.shadowBlur = isActive ? (11 + lvl * 8) : 6;
      ctx.shadowColor = r.color;
      ctx.stroke();
    }
    ctx.restore();
  }

  function sampleTtsAudio(now) {
    if (!state.isSpeaking) {
      state.ttsLevel = 0;
      state.ttsTone = 0;
      return;
    }
    if (ttsAnalyser && ttsFreqBuf) {
      ttsAnalyser.getByteFrequencyData(ttsFreqBuf);
      // Human voice energy sits primarily in bins 2..48 (~300Hz - 8kHz)
      let lowSum = 0, highSum = 0;
      const nLow = 18, nHigh = 30;
      for (let i = 2; i < 2 + nLow && i < ttsFreqBuf.length; i++) lowSum += ttsFreqBuf[i];
      for (let i = 2 + nLow; i < 2 + nLow + nHigh && i < ttsFreqBuf.length; i++) highSum += ttsFreqBuf[i];
      const lowAvg = lowSum / (nLow * 255);
      const highAvg = highSum / (nHigh * 255);
      const energy = Math.min(1, Math.pow(lowAvg * 1.9 + highAvg * 1.3, 0.72));
      const brightness = Math.min(1, highAvg / Math.max(0.05, lowAvg + highAvg));
      state.ttsLevel = energy * 100;
      state.ttsTone = brightness * 100;
    } else {
      // Fallback expressive cadence pulse for browser speechSynthesis
      const t = now * 0.001;
      state.ttsLevel = (0.35 + 0.55 * Math.abs(Math.sin(t * 7.2) * Math.cos(t * 3.1))) * 100;
      state.ttsTone = (0.3 + 0.6 * Math.abs(Math.sin(t * 5.4))) * 100;
    }
  }

  let reactorRafId = 0;
  let lastReactorTs = 0;
  function frame(now) {
    const copilotOpen = !!document.getElementById('copilotModal')?.classList.contains('open');
    const aiStageOn = !state.deckPaused && document.body.classList.contains('ai-stage-active');
    if (!copilotOpen && !aiStageOn) {
      reactorRafId = 0;
      return;
    }
    reactorRafId = requestAnimationFrame(frame);
    if (now - lastReactorTs < 15) return; // cap to ~60fps even on 320Hz monitors
    lastReactorTs = now;

    sampleTtsAudio(now);
    const mode = state.isListening ? 'listening' : state.isSpeaking ? 'speaking' : 'idle';
    const rawLvl = state.isListening
      ? (state.micLevel / 100)
      : state.isSpeaking
      ? (state.ttsLevel / 100)
      : 0;
    const rawTone = state.isListening
      ? (state.micTone / 100)
      : state.isSpeaking
      ? (state.ttsTone / 100)
      : 0.2;

    const alpha = rawLvl > state.micSmooth ? 0.18 : 0.09;
    state.micSmooth += (rawLvl - state.micSmooth) * alpha;
    state.toneSmooth += (rawTone - state.toneSmooth) * 0.14;

    const t = now * 0.001;
    if (aiStageOn) renderHomeReactor(t, state.micSmooth, state.isListening || state.isSpeaking);
    if (copilotOpen) renderCopilotDeck(t, state.micSmooth, state.toneSmooth, mode);
  }
  window.__kickCyberReactor = () => {
    if (!reactorRafId) {
      const copilotOpen = !!document.getElementById('copilotModal')?.classList.contains('open');
      const aiStageOn = !state.deckPaused && document.body.classList.contains('ai-stage-active');
      if (copilotOpen || aiStageOn) reactorRafId = requestAnimationFrame(frame);
    }
  };
  window.__kickCyberReactor();
})();

document.getElementById('btnHomeReactor')?.addEventListener('click', startVoiceListening);

function switchCopilotTab(tab) {
  const curOpen = tab !== 'chat' && !document.getElementById(`ctab-${tab}`)?.classList.contains('hidden');
  const target = curOpen ? 'chat' : tab;
  document.querySelectorAll('[data-ctab]').forEach(b => b.classList.toggle('active', b.dataset.ctab === target && target !== 'chat'));
  ['caps', 'cfg'].forEach(t => {
    document.getElementById(`ctab-${t}`)?.classList.toggle('hidden', t !== target);
  });
  if (target === 'caps') renderCapabilities();
  if (target === 'cfg') syncAiConfigUI();
}

function syncAiConfigUI() {
  const ai = state.config?.settings?.ai || {};
  const ttsOn = ai.tts_enabled !== false;
  const mb = document.getElementById('copilotModelBadge');
  if (mb) mb.textContent = ai.model || 'deepseek-v4.1-flash';
  const tt = document.getElementById('btnToggleTts');
  if (tt) tt.textContent = ttsOn ? '🔊' : '🔇';
  const htt = document.getElementById('btnHubToggleTts');
  if (htt) htt.textContent = ttsOn ? '🔊 播报：开' : '🔇 播报：关';
  const bu = document.getElementById('aiBaseUrl');
  if (bu) bu.value = ai.api_base_url || 'https://opencode.ai/zen/go/v1';
  const ml = document.getElementById('aiModel');
  if (ml) ml.value = ai.model || 'deepseek-v4.1-flash';
  const vSel = document.getElementById('aiTtsVoice');
  if (vSel) vSel.value = ai.tts_voice || 'zh-CN-XiaoyiNeural';
  const hwEl = document.getElementById('aiHotwords');
  if (hwEl && Array.isArray(ai.hotwords)) hwEl.value = ai.hotwords.join(', ');
  const ak = document.getElementById('aiApiKey');
  if (ak) ak.value = '';
  const ks = document.getElementById('aiKeyStatus');
  if (ks) {
    ks.textContent = state.hasApiKey
      ? '✅ 已安全配置本机 OpenCode API Key（随时可用）'
      : '⚠ 尚未配置 API Key，请粘贴后保存';
  }
  syncTtsEngineUI();
}

function syncTtsEngineUI() {
  const ai = state.config?.settings?.ai || {};
  const prov = ai.tts_provider || 'edge';
  const packId = ai.active_voice_pack || 'lively_daily';
  document.querySelectorAll('#ttsProviderStrip [data-tts-prov]').forEach(b => {
    b.classList.toggle('active', b.dataset.ttsProv === prov);
  });
  const fields = document.getElementById('ttsCloudFields');
  if (fields) fields.style.display = prov === 'edge' ? 'none' : 'flex';
  const modelInp = document.getElementById('ttsEngineModel');
  if (modelInp && document.activeElement !== modelInp) {
    modelInp.value = ai.tts_model || (prov === 'fish' ? 's3-pro-free' : 'FunAudioLLM/CosyVoice2-0.5B');
  }
  const refInp = document.getElementById('ttsCustomVoiceRef');
  if (refInp && document.activeElement !== refInp) {
    refInp.value = (ai.tts_custom_voices && ai.tts_custom_voices[packId]) || '';
  }
  const refLbl = document.getElementById('ttsCustomRefLabel');
  if (refLbl) {
    const packObj = (state.voicePacks || []).find(p => p.id === packId);
    const pname = packObj ? packObj.name : packId;
    refLbl.textContent = `当前角色「${pname}」专属音色 ID / Fish 模型 ID（可选，切不同角色可分别绑定）`;
  }
  const ks = document.getElementById('ttsKeyStatus');
  if (ks) {
    ks.textContent = state.hasTtsApiKey
      ? '✅ 已安全配置本机语音引擎 Key（切换即生效，失败自动回退免费语音）'
      : '💡 点击上方按钮领免费额度/免费 Key，粘贴后点保存即可白嫖试听';
    ks.style.color = state.hasTtsApiKey ? '#4ade80' : '#fde68a';
  }
}

function renderCapabilities() {
  const box = document.getElementById('capListBox');
  if (!box) return;
  const caps = state.capabilities || [];
  box.innerHTML = caps.map(c => {
    const badgeText = c.kind === 'builtin' ? '⚡ 内置秒执行' : c.kind === 'script' ? '📜 封装脚本' : '🚀 反重力兜底';
    const scriptId = c.id.startsWith('script:') ? c.id.slice(7) : '';
    const extraBtns = scriptId
      ? `<div style="display:flex;gap:6px;margin-top:4px;">
           <button class="hud-btn" style="padding:3px 10px;font-size:11px;" data-run-script="${escapeHtml(scriptId)}">▶ 试运行</button>
           <button class="hud-btn" style="padding:3px 10px;font-size:11px;color:#ff808b;" data-del-script="${escapeHtml(scriptId)}">删除</button>
         </div>`
      : '';
    return `
      <div class="cap-card">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">
          <b style="font-size:13.5px;">${escapeHtml(c.name)}</b>
          <span class="plan-badge ${escapeHtml(c.kind)}">${badgeText}</span>
        </div>
        <div style="font-size:12px;color:var(--muted);line-height:1.45;">${escapeHtml(c.description)}</div>
        <div style="font-size:11.5px;color:#93c5fd;">示例：${escapeHtml(c.example)}</div>
        ${extraBtns}
      </div>
    `;
  }).join('');
}

function normJobTitle(s) {
  return String(s || '').replace(/[\s，。！？、,.!?~～…]+/g, '').toLowerCase();
}

function renderJobChips() {
  const box = document.getElementById('copilotJobChips');
  if (!box) return;
  if (state.voiceJobs.length === 0) {
    box.classList.add('hidden');
    box.innerHTML = '';
    return;
  }
  box.classList.remove('hidden');
  const now = Date.now();
  box.innerHTML = state.voiceJobs.slice(-5).map(j => {
    const sec = Math.max(0, Math.floor((now - (j.startedAt || now)) / 1000));
    const prefix = j.status === 'done' ? '✓ 已完成'
      : j.status === 'error' ? '✕ 失败'
      : j.status === 'waiting' ? '待确认'
      : j.status === 'stalled' ? `⚠ 可能卡住 ${sec}s`
      : j.status === 'running' ? `进行中 ${sec}s`
      : `思考中 ${sec}s`;
    const subHtml = j.detail && (j.status === 'running' || j.status === 'stalled')
      ? `<span class="vj-sub">· ${escapeHtml(j.detail)}</span>`
      : '';
    const actHtml = j.status === 'waiting'
      ? `<button class="vj-act" data-confirm-job="${j.id}">✓ 确认</button><button class="vj-x" data-dismiss-job="${j.id}" title="取消">×</button>`
      : (j.status === 'running' || j.status === 'stalled' || j.status === 'planning')
      ? `<button class="vj-x" data-dismiss-job="${j.id}" title="关闭此任务提示">×</button>`
      : '';
    return `<div class="vj-chip ${j.status} ${j.fading ? 'fading' : ''}"><span class="vj-dot"></span><span class="vj-txt">${prefix} · ${escapeHtml(j.title)}</span>${subHtml}${actHtml}</div>`;
  }).join('');
}

// 1Hz live ticker for elapsed seconds + automatic stall/timeout watchdog so you ALWAYS know if a job is alive or stuck!
setInterval(() => {
  if (state.voiceJobs.length === 0) return;
  const now = Date.now();
  let dirty = false;
  for (const j of state.voiceJobs) {
    if (j.status === 'planning' || j.status === 'running' || j.status === 'stalled') {
      dirty = true;
      const idleSec = (now - (j.lastProgressAt || j.startedAt || now)) / 1000;
      if (j.status === 'planning' && idleSec >= 18) {
        j.status = 'stalled';
        j.detail = '模型响应超时，可点 × 关闭重试';
      } else if (j.status === 'running' && idleSec >= 24) {
        j.status = 'stalled';
        j.detail = '长时间无进展，可按 Esc 或点 × 停止';
      }
    }
  }
  if (dirty) renderJobChips();
}, 1000);

document.getElementById('copilotJobChips')?.addEventListener('click', (e) => {
  const cBtn = e.target.closest('[data-confirm-job]');
  if (cBtn) {
    const jid = Number(cBtn.dataset.confirmJob);
    const job = state.voiceJobs.find(j => j.id === jid);
    if (job && job.plan) {
      state.pendingPlan = job.plan;
      confirmPendingPlan();
    }
    return;
  }
  const xBtn = e.target.closest('[data-dismiss-job]');
  if (xBtn) {
    const jid = Number(xBtn.dataset.dismissJob);
    state.voiceJobs = state.voiceJobs.filter(j => j.id !== jid);
    if (state.pendingPlan && state.pendingPlan._jobId === jid) {
      state.pendingPlan = null;
      document.getElementById('copilotPlanBox')?.classList.add('hidden');
    }
    renderJobChips();
  }
});

function upsertVoiceJob(id, title, status, planObj = undefined, detail = undefined) {
  if (!id) return;
  const now = Date.now();
  const cleanTitle = title ? String(title).trim().replace(/[。！？.!?]+$/, '').slice(0, 22) : '';
  let job = state.voiceJobs.find(j => j.id === id);

  // Smart Merge / Dedupe: if an active job with the exact same normalized title already exists, merge into it!
  if (!job && cleanTitle) {
    const nt = normJobTitle(cleanTitle);
    const existing = state.voiceJobs.find(j =>
      (j.status === 'planning' || j.status === 'waiting' || j.status === 'running' || j.status === 'stalled') &&
      normJobTitle(j.title) === nt
    );
    if (existing) {
      existing.id = id;
      job = existing;
    }
  }

  if (!job) {
    job = {
      id,
      title: cleanTitle || '指令',
      status,
      detail: detail || '',
      startedAt: now,
      lastProgressAt: now,
      fading: false,
      plan: planObj || null,
    };
    state.voiceJobs.push(job);
    if (state.voiceJobs.length > 6) state.voiceJobs.shift();
  } else {
    if (cleanTitle && !isVoiceConfirmText(cleanTitle)) job.title = cleanTitle;
    job.status = status;
    job.lastProgressAt = now;
    if (status === 'running' && !job.runningStarted) {
      job.startedAt = now;
      job.runningStarted = true;
    }
    if (detail !== undefined) job.detail = detail;
    job.fading = false;
    if (planObj !== undefined) job.plan = planObj;
  }
  renderJobChips();

  if (status === 'done' || status === 'error') {
    setTimeout(() => {
      const target = state.voiceJobs.find(j => j.id === id);
      if (!target || (target.status !== 'done' && target.status !== 'error')) return;
      target.fading = true;
      renderJobChips();
      setTimeout(() => {
        state.voiceJobs = state.voiceJobs.filter(j => j.id !== id);
        renderJobChips();
      }, 600);
    }, 4200);
  }
}

function scheduleThreadFade(delayMs = 6800) {
  clearTimeout(scheduleThreadFade._t);
  // Never fade while user is hovering, speaking, listening, thinking, or confirming a plan!
  if (state.threadHovering || state.isSpeaking || state.isListening || state.copilotThinking || state.pendingPlan) {
    return;
  }
  const el = document.getElementById('copilotThread');
  if (!el || el.classList.contains('hidden')) return;
  scheduleThreadFade._t = setTimeout(() => {
    if (state.threadHovering || state.isSpeaking || state.isListening || state.copilotThinking || state.pendingPlan) {
      return;
    }
    el.classList.add('fading-out');
    setTimeout(() => {
      if (!el.classList.contains('fading-out')) return;
      state.threadVisibleFrom = state.copilotHistory.length;
      el.classList.remove('fading-out');
      el.classList.add('hidden');
      el.innerHTML = '';
    }, 720);
  }, delayMs);
}

document.getElementById('copilotThread')?.addEventListener('mouseenter', () => {
  state.threadHovering = true;
  clearTimeout(scheduleThreadFade._t);
  document.getElementById('copilotThread')?.classList.remove('fading-out');
});
document.getElementById('copilotThread')?.addEventListener('mouseleave', () => {
  state.threadHovering = false;
  scheduleThreadFade(4500);
});

function renderCopilotThread() {
  const el = document.getElementById('copilotThread');
  if (!el) return;
  const visible = state.copilotHistory.slice(state.threadVisibleFrom);
  const activeThinking = state.voiceJobs.some(j => j.status === 'planning');
  if (visible.length === 0 && !activeThinking) {
    el.classList.add('hidden');
    el.classList.remove('fading-out');
    el.innerHTML = '';
    return;
  }
  clearTimeout(scheduleThreadFade._t);
  el.classList.remove('hidden', 'fading-out');
  const html = visible.slice(-10).map(m =>
    `<div class="vt-msg ${m.role === 'user' ? 'user' : 'assistant'}">${escapeHtml(m.content)}</div>`
  ).join('');
  const thinkingHtml = activeThinking
    ? `<div class="vt-msg thinking">正在规划指令...</div>`
    : '';
  el.innerHTML = html + thinkingHtml;
  el.scrollTop = el.scrollHeight;
}

function appendCopilotTurn(role, content) {
  const clean = String(content || '').trim();
  if (!clean) return;
  state.copilotHistory.push({ role, content: clean });
  if (state.copilotHistory.length > 24) {
    const cut = state.copilotHistory.length - 24;
    state.copilotHistory = state.copilotHistory.slice(-24);
    state.threadVisibleFrom = Math.max(0, state.threadVisibleFrom - cut);
  }
  renderCopilotThread();
  if (role === 'assistant') scheduleThreadFade(7200);
}

function resetCopilotConversation() {
  stopTtsSpeaking();
  clearTimeout(scheduleThreadFade._t);
  state.copilotHistory = [];
  state.threadVisibleFrom = 0;
  state.pendingPlan = null;
  state.copilotThinking = false;
  renderCopilotThread();
  document.getElementById('copilotPlanBox')?.classList.add('hidden');
  document.getElementById('copilotExecLog')?.classList.add('hidden');
  document.getElementById('stagePlanDrawer')?.classList.add('hidden');
  const inp = document.getElementById('copilotInput');
  if (inp) inp.value = '';
  showToast('已开启新对话');
}

function isVoiceConfirmText(raw) {
  const norm = String(raw || '').replace(/[\s，。！？、,.!?~～…“”"'`]+/g, '').toLowerCase();
  if (!norm) return false;
  if (/^(确认|确定|确认执行|确定执行|执行|执行吧|好的|好|好呀|好啊|好嘞|行|行吧|可以|可以的|开始|开始吧|开始执行|没问题|没毛病|就这么办|就按这个来|是的|对|对的|嗯|嗯嗯|同意|批准|打开吧|干吧|yes|ok|okay|confirm|go|doit)$/.test(norm)) {
    return true;
  }
  return norm.length <= 8 && /^(嗯|好|好的|行|可以|对|是的)?(确认|确定|执行|开始|没问题|同意)/.test(norm);
}

function isVoiceCancelText(raw) {
  const norm = String(raw || '').replace(/[\s，。！？、,.!?~～…“”"'`]+/g, '').toLowerCase();
  if (!norm) return false;
  return /^(取消|取消执行|算了|算了吧|不要|不要了|不用|不用了|别执行|不执行|停止|停|停下|撤回|不做了|cancel|no|nope|stop)$/.test(norm);
}

function summarizePendingPlan(plan) {
  if (!plan || !Array.isArray(plan.plan_steps) || plan.plan_steps.length === 0) return '';
  const stepText = plan.plan_steps.map((s, i) => `${i + 1}. ${s.label} (${s.tool})`).join('；');
  return `${plan.reply_speech || ''} [步骤: ${stepText}]`;
}

function openCopilotModal(autoListen = false) {
  closeOverview(false);
  closeSearchModal(false, false);
  toggleSettingsDrawer(false);
  closeImportModal();
  post('bring_to_front');
  document.getElementById('copilotModal').classList.add('open');
  window.__kickCyberReactor?.();
  switchCopilotTab('chat');
  syncAiConfigUI();
  renderCopilotThread();
  setTimeout(() => document.getElementById('copilotInput').focus(), 40);
  if (autoListen) startVoiceListening(true);
}

function closeCopilotModal() {
  stopVoiceListening();
  stopTtsSpeaking();
  const m = document.getElementById('copilotModal');
  if (!m.classList.contains('open')) return;
  shatterElement(document.getElementById('copilotCard'));
  m.classList.remove('open');
}

let aiPlanReqSeq = 0;
let lastPromptNorm = '';
let lastPromptAt = 0;
let lastSubmittedRaw = '';

function submitCopilotPrompt(rawText) {
  const txt = String(rawText || '').trim();
  const meaningful = txt.replace(/[\s，。！？、,.!?~～…·\-_"'“”‘’]+/g, '');
  if (!meaningful) return;

  // Dedupe guard: prevent accidental double-submission of the exact same utterance within 2.2s
  const nowMs = Date.now();
  if (meaningful === lastPromptNorm && (nowMs - lastPromptAt) < 2200) return;
  lastPromptNorm = meaningful;
  lastPromptAt = nowMs;
  lastSubmittedRaw = txt;

  stopTtsSpeaking();
  const copilotInp = document.getElementById('copilotInput');
  if (copilotInp) copilotInp.value = '';
  const todoInp = document.getElementById('todoInput');
  if (todoInp) todoInp.value = '';

  // If user spoke a confirmation/cancel, check pendingPlan OR any waiting job chip first (never create a bogus "确认执行" chip!)
  if (isVoiceConfirmText(txt)) {
    const waitingJob = [...state.voiceJobs].reverse().find(j => j.status === 'waiting' && j.plan);
    if (state.pendingPlan && state.pendingPlan.plan_steps?.length > 0) {
      appendCopilotTurn('user', txt);
      confirmPendingPlan();
      return;
    } else if (waitingJob) {
      appendCopilotTurn('user', txt);
      state.pendingPlan = waitingJob.plan;
      confirmPendingPlan();
      return;
    }
  }
  if (isVoiceCancelText(txt)) {
    const waitingJob = [...state.voiceJobs].reverse().find(j => j.status === 'waiting');
    if (state.pendingPlan && state.pendingPlan.plan_steps?.length > 0) {
      appendCopilotTurn('user', txt);
      cancelPendingPlan();
      return;
    } else if (waitingJob) {
      appendCopilotTurn('user', txt);
      state.pendingPlan = waitingJob.plan;
      cancelPendingPlan();
      return;
    }
  }

  aiPlanReqSeq += 1;
  const reqId = aiPlanReqSeq;
  if (!isVoiceConfirmText(txt)) {
    upsertVoiceJob(reqId, txt, 'planning');
  }

  // Send prior conversation turns + current pending plan summary before pushing this turn
  const historyForApi = state.copilotHistory.slice(-16).map(m => ({ role: m.role, content: m.content }));
  const pendingSummary = summarizePendingPlan(state.pendingPlan);
  appendCopilotTurn('user', txt);
  state.copilotThinking = true;
  renderCopilotThread();

  document.getElementById('copilotExecLog').classList.add('hidden');
  document.getElementById('copilotPlanBox').classList.add('hidden');
  const stageDrawer = document.getElementById('stagePlanDrawer');
  if (stageDrawer && document.body.classList.contains('ai-stage-active')) {
    stageDrawer.classList.remove('hidden');
    document.getElementById('stagePlanSpeech').textContent = '🤖 DeepSeek 正在结合上下文规划...';
    document.getElementById('stagePlanSteps').innerHTML = '';
    document.getElementById('stagePlanBtns').classList.add('hidden');
  }
  pushHackerLine('PLAN', `>> ${txt}`);
  post('ai_plan', {
    text: txt,
    req_id: reqId,
    history: historyForApi,
    pending_plan_summary: pendingSummary,
  });
}

function confirmPendingPlan() {
  if (!state.pendingPlan) return;
  stopTtsSpeaking();
  const steps = state.pendingPlan.plan_steps || [];
  const jobId = state.pendingPlan._jobId || (++aiPlanReqSeq);
  const taskTitle = state.pendingPlan._title || lastSubmittedRaw || steps.map(s => s.label).join(' · ');
  state.pendingPlan = null;
  upsertVoiceJob(jobId, taskTitle, 'running');
  document.getElementById('copilotPlanBox')?.classList.add('hidden');
  document.getElementById('copilotPlanActions')?.classList.add('hidden');
  document.getElementById('stagePlanDrawer')?.classList.add('hidden');
  pushHackerLine('EXEC', `EXEC // ${steps.map(s => s.label).join(' + ')}`);
  post('ai_execute_plan', { steps, task_title: taskTitle, job_id: jobId });
}

function cancelPendingPlan() {
  stopTtsSpeaking();
  const jid = state.pendingPlan?._jobId;
  state.pendingPlan = null;
  if (jid) {
    state.voiceJobs = state.voiceJobs.filter(j => j.id !== jid);
    renderJobChips();
  }
  document.getElementById('copilotPlanBox').classList.add('hidden');
  document.getElementById('stagePlanDrawer')?.classList.add('hidden');
  appendCopilotTurn('assistant', '好的，已取消刚才的执行方案。');
  speakText('好的，已取消执行。');
  showToast('已取消该执行方案');
}

document.getElementById('btnOpenCopilot').addEventListener('click', () => openCopilotModal(true));
document.getElementById('btnCloseCopilot').addEventListener('click', closeCopilotModal);
document.getElementById('copilotModal').addEventListener('click', (e) => {
  if (e.target.id === 'copilotModal') closeCopilotModal();
});
document.querySelectorAll('[data-ctab]').forEach(b => {
  b.addEventListener('click', () => switchCopilotTab(b.dataset.ctab));
});
document.getElementById('btnVoiceOrb').addEventListener('click', startVoiceListening);
document.getElementById('btnCopilotSend').addEventListener('click', () => {
  const inp = document.getElementById('copilotInput');
  const val = inp.value.trim();
  if (!val) return;
  if (state.isListening) stopVoiceListening();
  submitCopilotPrompt(val);
});
document.getElementById('copilotInput').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const val = e.target.value.trim();
    if (!val) return;
    if (state.isListening) stopVoiceListening();
    submitCopilotPrompt(val);
  } else if (e.key === 'Escape') {
    closeCopilotModal();
  }
});
document.getElementById('btnConfirmPlan').addEventListener('click', confirmPendingPlan);
document.getElementById('btnCancelPlan').addEventListener('click', cancelPendingPlan);
document.getElementById('btnResetCopilotChat')?.addEventListener('click', resetCopilotConversation);
document.getElementById('btnToggleTts').addEventListener('click', () => {
  const cur = state.config?.settings?.ai?.tts_enabled !== false;
  if (cur) stopTtsSpeaking();
  post('save_ai_config', { tts_enabled: !cur });
});
document.getElementById('ttsProviderStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-tts-prov]');
  if (!b) return;
  const prov = b.dataset.ttsProv || 'edge';
  if (state.config?.settings?.ai) {
    state.config.settings.ai.tts_provider = prov;
    if (prov === 'fish' && (!state.config.settings.ai.tts_model || state.config.settings.ai.tts_model.includes('/'))) {
      state.config.settings.ai.tts_model = 's3-pro-free';
    } else if (prov === 'siliconflow' && (!state.config.settings.ai.tts_model || !state.config.settings.ai.tts_model.includes('/'))) {
      state.config.settings.ai.tts_model = 'FunAudioLLM/CosyVoice2-0.5B';
    }
  }
  syncTtsEngineUI();
  if (prov === 'edge') {
    post('save_tts_engine', { tts_provider: 'edge', audition: false });
  }
});
document.getElementById('btnOpenSfKey')?.addEventListener('click', () => {
  post('open_external_url', { url: 'https://cloud.siliconflow.cn/account/ak' });
});
document.getElementById('btnOpenFishKey')?.addEventListener('click', () => {
  post('open_external_url', { url: 'https://fish.audio/app/api-keys/' });
});
document.getElementById('btnSaveTtsEngine')?.addEventListener('click', () => {
  const activeBtn = document.querySelector('#ttsProviderStrip [data-tts-prov].active');
  const prov = activeBtn?.dataset.ttsProv || state.config?.settings?.ai?.tts_provider || 'edge';
  const keyInp = document.getElementById('ttsEngineKey');
  post('save_tts_engine', {
    tts_provider: prov,
    tts_model: (document.getElementById('ttsEngineModel')?.value || '').trim(),
    tts_api_key: (keyInp?.value || '').trim(),
    custom_voice_ref: (document.getElementById('ttsCustomVoiceRef')?.value || '').trim(),
    pack_id: state.config?.settings?.ai?.active_voice_pack || 'lively_daily',
    audition: true,
  });
  if (keyInp) keyInp.value = '';
});

document.getElementById('btnSaveAiCfg').addEventListener('click', () => {
  post('save_ai_config', {
    api_base_url: document.getElementById('aiBaseUrl').value.trim(),
    model: document.getElementById('aiModel').value.trim(),
    tts_voice: document.getElementById('aiTtsVoice')?.value || 'zh-CN-XiaoyiNeural',
    hotwords: document.getElementById('aiHotwords')?.value || '',
    api_key: document.getElementById('aiApiKey').value.trim(),
    tts_enabled: state.config?.settings?.ai?.tts_enabled !== false,
  });
});
document.getElementById('btnTestVoice')?.addEventListener('click', () => {
  const voice = document.getElementById('aiTtsVoice')?.value || 'zh-CN-XiaoyiNeural';
  post('save_ai_config', { tts_voice: voice, tts_enabled: true });
  setTimeout(() => speakText('神经链路已接通，赛博语音系统随时待命。'), 150);
});
document.getElementById('btnSaveScriptTool').addEventListener('click', () => {
  const name = document.getElementById('stName').value.trim();
  const desc = document.getElementById('stDesc').value.trim();
  const cmd = document.getElementById('stCmd').value.trim();
  if (!name || !cmd) return showToast('请填写工具名称和 PowerShell 命令');
  post('save_script_tool', {
    tool: { id: `script-${Date.now()}`, name, description: desc || name, command_ps: cmd },
  });
  document.getElementById('stName').value = '';
  document.getElementById('stDesc').value = '';
  document.getElementById('stCmd').value = '';
});
document.getElementById('capListBox').addEventListener('click', (e) => {
  const runBtn = e.target.closest('[data-run-script]');
  if (runBtn) {
    showToast('正在后台运行封装脚本...');
    post('run_script_tool', { id: runBtn.dataset.runScript });
    return;
  }
  const delBtn = e.target.closest('[data-del-script]');
  if (delBtn) {
    post('delete_script_tool', { id: delBtn.dataset.delScript });
  }
});

// ==================== RUST -> JS BRIDGE ====================
window.__isWpVideoHardPaused = () => !!state.wpVideoHardPaused;
window.__setWallpaperVideoPaused = (paused) => {
  state.wpVideoHardPaused = !!paused;
  const lockVidOn = interstellar.isLocked() && document.getElementById('interstellarLockVideo')?.classList.contains('visible');
  if (state.wpVideoHardPaused || lockVidOn) {
    document.querySelectorAll('.backdrop-layer .bg-media-video').forEach((v) => v.pause());
    return;
  }
  const bgVid = document.getElementById('bgMediaVideo');
  if (bgVid && bgVid.classList.contains('visible')) {
    bgVid.play().catch(() => {});
  }
};

window.__deckPause = (paused, pauseVideo = false) => {
  state.deckPaused = !!paused;
  if (!paused) state.wpVideoHardPaused = false;
  document.body.classList.toggle('is-paused', !!paused);
  deck.setPaused(!!paused);
  const bgVid = document.getElementById('bgMediaVideo');
  if (bgVid) {
    if (pauseVideo || state.wpVideoHardPaused) {
      bgVid.pause();
    } else if (bgVid.classList.contains('visible')) {
      bgVid.play().catch(() => {});
    }
  }
  if (paused) {
    document.querySelectorAll('#fhQlBody video, #fhQlBody audio, #ttsHistoryList audio').forEach(m => {
      try { m.pause(); } catch (_) {}
    });
  }
  if (!paused) {
    musicLastFrameAt = 0;
    dockLastFrameAt = 0;
    updateClock();
    if (document.getElementById('sysmonModal')?.classList.contains('open')) {
      post('sysmon_get_snapshot');
    }
    if (document.body.classList.contains('wallpaper-home-mode') && getClockStyle() !== 'off') {
      renderWallpaperHomeClock();
      if (getClockStyle() === 'blend') sampleWallpaperClockPalette();
    }
    if (state.musicHudDirty) {
      state.musicHudDirty = false;
      updateMusicFloatHud(lastMusicState);
    } else if (lastMusicState?.active && lastMusicState?.playing) {
      ensureMusicStageLoop();
    }
    window.__kickCyberKinetic?.();
    window.__kickCyberReactor?.();
    refreshCachedAudioPillRects();
    ensureDockAudioFxLoop();
    schedulePrewarmDesktopVideos();
  }
};

function dismissAllDeckPanels(skipWallpaperSync = false) {
  closeDeckPrompt(null);
  closeOverview(false);
  closeSearchModal(true);
  closeHistoryModal();
  document.getElementById('settingsDrawer')?.classList.remove('open');
  closeSysmonCockpit(false);
  closeFileHub(false);
  closeControlCenter();
  closeNotifDrawer();
  closeSnapHud();
  closeLanShareModal();
  closeCalendarModal();
  closeOrgStudioModal(true);
  document.getElementById('importModal')?.classList.remove('open');
  if (document.getElementById('copilotModal')?.classList.contains('open')) {
    closeCopilotModal();
  }
  document.getElementById('powerPopover')?.classList.remove('open');
  closePowerPopover();
  closeHudToolsPopover?.();
  closeDeckContextMenu();
  document.getElementById('hidConflictDialog')?.remove();
  const th = document.getElementById('theaterOverlay');
  if (th && th.classList.contains('open')) closeTheater();
  if (state.category === 'ai') selectCategory('all');
  hideDockPreview(true);
  stopTtsSpeaking();
  try { document.activeElement?.blur?.(); } catch (_) {}
  state.forceDeckCardsView = false;
  if (!skipWallpaperSync) {
    syncWallpaperHomeMode();
  }
}

window.__onRustEvent = (msg) => {
  if (!msg || !msg.type) return;
  if (msg.type === 'state_sync') {
    const curId = deck.focusedItem()?.id;
    const prevDeskId = state.config?.settings?.active_desktop_id || '';
    const prevModeId = state.config?.settings?.active_mode || '';
    state.config = msg.config;
    if (Array.isArray(msg.calendar_upcoming)) {
      state.calendarUpcoming = msg.calendar_upcoming;
    }
    const nextDeskId = state.config?.settings?.active_desktop_id || '';
    const nextModeId = state.config?.settings?.active_mode || '';
    if (nextDeskId && nextDeskId !== prevDeskId) {
      state.wpTarget = { kind: 'desktop', id: nextDeskId };
    }
    if (nextModeId && (nextDeskId !== prevDeskId || nextModeId !== prevModeId)) {
      state.editingModeId = nextModeId;
    }
    const nexusOpen = !!document.getElementById('settingsDrawer')?.classList.contains('open');
    const copilotOpen = !!document.getElementById('copilotModal')?.classList.contains('open');
    const aiStageOpen = document.body.classList.contains('ai-stage-active');

    if (msg.voice_packs) state.voicePacks = msg.voice_packs;
    if (msg.turrets) state.turrets = msg.turrets;
    if (msg.self_dev) state.selfDev = msg.self_dev;
    if (msg.alarms) state.alarms = msg.alarms;

    applyResponsiveUiScale();
    applyMusicStageMode(state.config?.settings?.music_stage_mode || localStorage.getItem('imdeck_music_mode') || 'center', false);
    const savedStory = typeof state.config?.settings?.music_story_enabled === 'boolean'
      ? state.config.settings.music_story_enabled
      : (localStorage.getItem('imdeck_music_story') === '1');
    applyMusicStoryEnabled(savedStory, false);
    if (Array.isArray(msg.capabilities)) state.capabilities = msg.capabilities;
    if (typeof msg.has_api_key === 'boolean') state.hasApiKey = msg.has_api_key;
    if (typeof msg.has_tts_api_key === 'boolean') state.hasTtsApiKey = msg.has_tts_api_key;
    if (typeof msg.is_elevated === 'boolean') state.isElevated = msg.is_elevated;
    if (msg.media_base) state.mediaBase = msg.media_base;
    if (msg.media_token) state.mediaToken = msg.media_token;

    // Always keep main Deck Config + Mode Strips + Desktop Bar crisp in <1ms
    if (state.config?.settings) {
      deck.setConfig(state.config.settings.deck_style, state.config.settings.scroll_mode);
    }
    renderModeStrips();
    renderCategories();

    if (nexusOpen) {
      state.nexusDirty = false;
      syncSettingsUI();
      interstellar.syncSettingsControls();
      if (msg.voice_packs) renderVoicePacksHub();
      if (msg.alarms) renderAlarmsList(msg.alarms);
      renderHubHistory();
      renderPeripheralDriversSettings();
      syncAiConfigUI();
      renderCapabilities();
      if (!document.getElementById('htab-wallpapers')?.classList.contains('hidden')) {
        renderWallpaperTargetBar();
        renderWallpaperLibrary();
      }
      if (state.activeHubTab === 'vpn') renderVpnHub();
    } else {
      state.nexusDirty = true;
      if (copilotOpen) syncAiConfigUI();
    }

    if (aiStageOpen) {
      state.aiStageDirty = false;
      renderTodos();
      if (msg.turrets) renderTurretLiveDeck(msg.turrets);
      if (msg.self_dev) renderSelfDevPinned(msg.self_dev);
    } else {
      state.aiStageDirty = true;
    }

    if (document.getElementById('searchModal')?.classList.contains('open')) renderQuickSearch();
    renderRunningDock(false);
    if (document.getElementById('overviewModal').classList.contains('open')) renderOverview();
    selectCategory(state.category, curId);
    // Sync effective desktop/mode wallpaper synchronously on state_sync so Alt+1/2/3 switches never lag a frame!
    const effAfterSync = resolveEffectiveWallpaper();
    const nextWpSig = effAfterSync.path ? `${effAfterSync.kind || ''}|${effAfterSync.path}` : '';
    if (nextWpSig !== (state._appliedWpSig || '')) {
      if (effAfterSync.path) {
        applyGlobalWallpaperBackdrop(effAfterSync.path, effAfterSync.kind, effAfterSync.previewPath);
        document.getElementById('heroShowcase')?.classList.add('hidden-art');
      } else {
        state._appliedWpSig = '';
        updateHero(deck.focusedItem());
      }
    }
    scheduleWallpaperHomeSync();
    schedulePrewarmDesktopVideos();
  } else if (msg.type === 'desktop_fast_switch') {
    if (state.config?.settings) {
      // Unpause immediately on intentional desktop switch so Alt+1/2/3 from any maximized app NEVER stalls on wpVideoHardPaused!
      state.deckPaused = false;
      state.wpVideoHardPaused = false;
      document.body.classList.remove('is-paused');
      const prevModeId = state.config.settings.active_mode || '';
      const nextDeskId = msg.active_desktop_id || state.config.settings.active_desktop_id;
      const nextModeId = msg.active_mode || state.config.settings.active_mode;
      state.config.settings.active_desktop_id = nextDeskId;
      state.config.settings.active_mode = nextModeId;
      state.wpTarget = { kind: 'desktop', id: nextDeskId };
      state.editingModeId = nextModeId;
      if (msg.show_wallpaper_home) state.forceDeckCardsView = false;
      if (msg.dismiss_panels) {
        dismissAllDeckPanels(true);
      }
      renderModeStrips();
      if (prevModeId !== nextModeId) {
        if (document.getElementById('overviewModal')?.classList.contains('open')) renderOverview();
        if (document.getElementById('searchModal')?.classList.contains('open')) renderQuickSearch();
      }
      if (document.getElementById('settingsDrawer')?.classList.contains('open')) {
        syncSettingsUI();
      } else {
        state.nexusDirty = true;
      }
      syncWallpaperHomeMode();
    }
  } else if (msg.type === 'play_interstellar_boot') {
    interstellar.playBootWarp(msg.mode || 'boot');
  } else if (msg.type === 'enter_interstellar_lock') {
    interstellar.enterLock(msg.has_pin);
  } else if (msg.type === 'interstellar_unlock_result') {
    interstellar.onUnlockResult(!!msg.ok, msg.error || '');
  } else if (msg.type === 'show_wallpaper_home') {
    state.forceDeckCardsView = false;
    scheduleWallpaperHomeSync();
  } else if (msg.type === 'dismiss_all_panels') {
    // Win+D nuclear clean sweep: silently close EVERY modal, search, settings, history, copilot, theater, and popover!
    dismissAllDeckPanels();
  } else if (msg.type === 'win_d_on_desktop_probe') {
    // When Win+D fires while already on desktop: if any overlay/panel is open, close it and stay on clean desktop;
    // otherwise signal Rust to toggle back to the previous stage (built-in browser or external app)!
    const panelChecks = [
      ['searchModal', () => document.getElementById('searchModal')?.classList.contains('open')],
      ['settingsDrawer', () => document.getElementById('settingsDrawer')?.classList.contains('open')],
      ['historyModal', () => document.getElementById('historyModal')?.classList.contains('open')],
      ['importModal', () => document.getElementById('importModal')?.classList.contains('open')],
      ['copilotModal', () => document.getElementById('copilotModal')?.classList.contains('open')],
      ['powerPopover.open', () => document.getElementById('powerPopover')?.classList.contains('open')],
      ['powerPopover.!hidden', () => Boolean(document.getElementById('powerPopover') && !document.getElementById('powerPopover').classList.contains('hidden'))],
      ['hudToolsPopover', () => { try { return Boolean(document.getElementById('hudToolsPopover')?.matches(':popover-open')); } catch (_) { return false; } }],
      ['deckContextMenu', () => document.getElementById('deckContextMenu')?.classList.contains('open')],
      ['theaterOverlay', () => document.getElementById('theaterOverlay')?.classList.contains('open')],
      ['sysmonModal', () => document.getElementById('sysmonModal')?.classList.contains('open')],
      ['fileHubModal', () => document.getElementById('fileHubModal')?.classList.contains('open')],
      ['controlCenterModal', () => document.getElementById('controlCenterModal')?.classList.contains('open')],
      ['notifModal', () => document.getElementById('notifModal')?.classList.contains('open')],
      ['snapHudModal', () => document.getElementById('snapHudModal')?.classList.contains('open')],
      ['lanShareModal', () => document.getElementById('lanShareModal')?.classList.contains('open')],
      ['calendarModal', () => document.getElementById('calendarModal')?.classList.contains('open')],
      ['orgStudioModal', () => document.getElementById('orgStudioModal')?.classList.contains('open')],
      ['overviewModal', () => document.getElementById('overviewModal')?.classList.contains('open')],
      ['hidConflictDialog', () => Boolean(document.getElementById('hidConflictDialog'))],
      ['forceDeckCardsView', () => Boolean(state.forceDeckCardsView)],
    ];
    let openPanel = '';
    for (const [name, fn] of panelChecks) {
      if (fn()) { openPanel = name; break; }
    }
    const hadPanels = Boolean(openPanel);
    if (hadPanels) {
      dismissAllDeckPanels();
    }
    post('win_d_probe_result', { had_panels: hadPanels, open_panel: openPanel });
  } else if (msg.type === 'open_calendar_modal') {
    openCalendarModal(msg.year, msg.month, msg.focus_iso);
  } else if (msg.type === 'calendar_month_result') {
    handleCalendarMonthResult(msg.view);
  } else if (msg.type === 'calendar_preview_result') {
    handleCalendarPreviewResult(msg);
  } else if (msg.type === 'sysmon_graceful_blocked') {
    const exp = Date.now() + 5500;
    if (msg.group_id) {
      state.sysmonForceArmed = state.sysmonForceArmed || {};
      state.sysmonForceArmed[msg.group_id] = exp;
    }
    if (Array.isArray(msg.pids)) {
      state.sysmonForceArmedPids = state.sysmonForceArmedPids || {};
      msg.pids.forEach(pid => { state.sysmonForceArmedPids[pid] = exp; });
    }
    if (document.getElementById('sysmonModal')?.classList.contains('open')) {
      renderSysmonProcessTable();
    }
  } else if (msg.type === 'peripheral_driver_conflict') {
    showPeripheralDriverConflictDialog(msg);
  } else if (msg.type === 'vpn_snapshot') {
    state.vpn = msg.snapshot || null;
    updateVpnTopPill();
    if (document.getElementById('settingsDrawer')?.classList.contains('open') && state.activeHubTab === 'vpn') {
      renderVpnHub();
    }
    if (msg.toast) showToast(msg.toast);
  } else if (msg.type === 'toggle_sysmon_cockpit') {
    if (msg.open) openSysmonCockpit(true);
    else closeSysmonCockpit(false);
  } else if (msg.type === 'sysmon_snapshot') {
    handleSysmonSnapshot(msg);
  } else if (msg.type === 'sysmon_startup_result') {
    state.sysmonStartup = Array.isArray(msg.items) ? msg.items : [];
    renderSysmonStartupList();
    if (msg.toast) showToast(msg.toast);
  } else if (msg.type === 'sysmon_ports_result') {
    state.sysmonPorts = Array.isArray(msg.ports) ? msg.ports : [];
    renderSysmonPortsTable();
  } else if (msg.type === 'toggle_file_hub') {
    if (document.getElementById('fileHubModal')?.classList.contains('open')) closeFileHub(true);
    else openFileHub('', true);
  } else if (msg.type === 'fh_init_result') {
    state.fhDrives = msg.drives || [];
    state.fhPins = msg.pins || [];
    state.fhPath = msg.path || '';
    state.fhEntries = msg.entries || [];
    state.fhRadarMode = false;
    state.fhSelectedIdx = 0;
    renderFileHubAll();
    if (msg.error) showToast(msg.error);
  } else if (msg.type === 'fh_list_result') {
    if (state.fhPath && state.fhPath !== msg.path) {
      state.fhHistory.push(state.fhPath);
      if (state.fhHistory.length > 30) state.fhHistory.shift();
    }
    state.fhPath = msg.path || '';
    state.fhEntries = msg.entries || [];
    state.fhRadarMode = false;
    state.fhSelectedIdx = 0;
    renderFileHubMain();
    if (msg.toast) showToast(msg.toast);
  } else if (msg.type === 'fh_search_result') {
    state.fhEntries = msg.entries || [];
    state.fhRadarMode = false;
    state.fhSelectedIdx = 0;
    renderFileHubMain(true);
  } else if (msg.type === 'spotlight_ai_result') {
    const incomingQ = (msg.query || '').trim().toLowerCase();
    if (state.spotlightAiInFlightQuery === incomingQ) {
      state.spotlightAiInFlightQuery = '';
    }
    if (incomingQ) {
      if (spotlightAiCache.size > 40) {
        const firstKey = spotlightAiCache.keys().next().value;
        if (firstKey !== undefined) spotlightAiCache.delete(firstKey);
      }
      spotlightAiCache.set(incomingQ, Array.isArray(msg.matches) ? msg.matches : []);
    }
    const curQ = (document.getElementById('quickSearchInput')?.value || '').trim().toLowerCase();
    if (curQ && curQ === incomingQ && document.getElementById('searchModal')?.classList.contains('open')) {
      renderQuickSearch();
    }
  } else if (msg.type === 'spotlight_file_hits') {
    const incomingQ = (msg.query || '').trim().toLowerCase();
    const curQ = (document.getElementById('quickSearchInput')?.value || '').trim().toLowerCase();
    if (!curQ || incomingQ !== curQ) return;
    state.spotlightFileQuery = incomingQ;
    state.spotlightFileHits = msg.entries || [];
    if (document.getElementById('searchModal')?.classList.contains('open')) renderQuickSearch();
  } else if (msg.type === 'fh_preview_result') {
    renderFileHubQuickLook(msg.preview);
  } else if (msg.type === 'fh_radar_result') {
    state.fhRadarItems = msg.items || [];
    state.fhRadarMode = true;
    renderFileHubRadar();
  } else if (msg.type === 'cc_snapshot') {
    state.cc = msg.snapshot || null;
    renderControlCenter();
    if (msg.toast) showToast(msg.toast);
  } else if (msg.type === 'lan_share_state') {
    state.lanShare = msg.status || null;
    renderLanShare();
    if (msg.toast) showToast(msg.toast);
  } else if (msg.type === 'org_studio_ready') {
    const loadEl = document.getElementById('orgStudioLoading');
    const frame = document.getElementById('orgStudioFrame');
    if (msg.ok && msg.url) {
      state.orgStudioUrl = String(msg.url).replace(/\/+$/, '');
      const targetUrl = resolveStudioFrameUrl();
      if (frame) {
        if (!frame.src || frame.src === 'about:blank' || state.orgStudioForceReload || frame.dataset.loadedUrl !== targetUrl) {
          state.orgStudioForceReload = false;
          frame.dataset.loadedUrl = targetUrl;
          frame.src = targetUrl;
        }
        frame.classList.remove('hidden');
      }
      if (loadEl) loadEl.classList.add('hidden');
    } else {
      if (loadEl) {
        loadEl.textContent = msg.error || 'Studio 服务启动失败';
        loadEl.classList.remove('hidden');
      }
      if (msg.error) showToast(msg.error);
    }
  } else if (msg.type === 'sys_notifications_result') {
    state.sysNotifs = Array.isArray(msg.items) ? msg.items : [];
    state.notifDndManual = !!msg.dnd_manual;
    state.notifDndGaming = !!msg.dnd_gaming;
    renderNotifDrawer();
  } else if (msg.type === 'sys_notifications_dnd') {
    state.notifDndManual = !!msg.dnd_manual;
    state.notifDndGaming = !!msg.dnd_gaming;
    renderNotifDrawer();
  } else if (msg.type === 'sys_notifications_push') {
    state.sysNotifs = Array.isArray(msg.items) ? msg.items : state.sysNotifs;
    const fresh = Array.isArray(msg.fresh) ? msg.fresh : [];
    state.notifUnread = (state.notifUnread || 0) + fresh.length;
    updateNotifBadge();
    if (!msg.dnd && !state.deckPaused && fresh.length > 0) {
      fresh.slice(0, 2).forEach(showLiveNotifBubble);
    }
    if (document.getElementById('notifModal')?.classList.contains('open')) renderNotifDrawer();
  } else if (msg.type === 'open_snap_hud') {
    openSnapHud(msg.hwnd || 0, msg.title || '');
  } else if (msg.type === 'open_copilot_with_screenshot') {
    openCopilotModal(false);
    const inp = document.getElementById('copilotInput');
    if (inp) {
      inp.value = msg.path
        ? `我刚截了一张图（已保存至 ${msg.path} 并复制到剪贴板），请帮我分析一下：`
        : '我刚截了一张图，请帮我分析一下：';
      setTimeout(() => { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); }, 60);
    }
  } else if (msg.type === 'bookmarks_result') {
    state.bookmarks = msg.bookmarks || [];
    renderBookmarks();
  } else if (msg.type === 'apps_result') {
    state.apps = msg.apps || [];
    renderApps();
    if (document.getElementById('searchModal')?.classList.contains('open')) {
      renderQuickSearch();
    }
  } else if (msg.type === 'videos_result') {
    state.videos = msg.videos || [];
    renderVideoGrid();
  } else if (msg.type === 'url_meta_result') {
    if (msg.meta) {
      if (msg.meta.title && !document.getElementById('mTitle').value.trim()) {
        document.getElementById('mTitle').value = msg.meta.title;
      }
      if (msg.meta.cover_path) document.getElementById('mCover').value = msg.meta.cover_path;
      showToast('封面与标题抓取成功！');
    } else if (msg.error) {
      showToast(msg.error);
    }
  } else if (msg.type === 'pick_file_result') {
    if (msg.path) {
      if (msg.field === 'videoFolder') {
        const next = [...state.config.settings.video_folders, msg.path];
        saveSettingsPatch({ video_folders: next });
        showToast('已添加录像目录');
      } else if (msg.field === 'lockscreenImage') {
        post('set_lockscreen_file', { path: msg.path });
      } else if (msg.field === 'interstellarLockMedia') {
        const isVid = /\.(mp4|webm|mov|mkv)$/i.test(msg.path);
        post('set_lock_wallpaper', { path: msg.path, kind: isVid ? 'video' : 'image', sync_windows: true });
      } else if (msg.field === 'globalWallpaper') {
        const isVid = /\.(mp4|webm|mov)$/i.test(msg.path);
        const isWeb = /\.html?$/i.test(msg.path);
        const kind = isVid ? 'video' : isWeb ? 'web' : 'image';
        applyWallpaperToTarget(msg.path, kind, isVid ? null : msg.path, '本地文件');
      } else if (msg.field && msg.field.startsWith('modeWallpaper:')) {
        const mid = msg.field.slice('modeWallpaper:'.length);
        const isVid = /\.(mp4|webm|mov)$/i.test(msg.path);
        const isWeb = /\.html?$/i.test(msg.path);
        const kind = isVid ? 'video' : isWeb ? 'web' : 'image';
        const prof = (state.config?.settings?.mode_profiles || []).find(p => p.id === mid);
        if (prof) {
          post('update_mode_profile', {
            profile: { ...prof, wallpaper_path: msg.path, wallpaper_kind: kind, wallpaper_preview_path: isVid ? null : msg.path },
          });
          showToast(`🖼️ 已为「${prof.name}」设置独立壁纸`);
        }
      } else if (msg.field && msg.field.startsWith('desktopWallpaper:')) {
        const did = msg.field.slice('desktopWallpaper:'.length);
        const isVid = /\.(mp4|webm|mov)$/i.test(msg.path);
        const isWeb = /\.html?$/i.test(msg.path);
        const kind = isVid ? 'video' : isWeb ? 'web' : 'image';
        const desk = (state.config?.settings?.desktop_spaces || []).find(d => d.id === did);
        if (desk) {
          post('update_desktop', {
            desktop: { ...desk, wallpaper_path: msg.path, wallpaper_kind: kind, wallpaper_preview_path: isVid ? null : msg.path },
          });
          showToast(`🖼️ 已为「${desk.name}」设置独立壁纸`);
        }
      } else {
        const input = document.getElementById(msg.field);
        if (input) input.value = msg.path;
      }
    }
  } else if (msg.type === 'wallpapers_result') {
    state.wallpapers = msg.wallpapers || [];
    renderWallpaperLibrary();
  } else if (msg.type === 'audio_devices_result') {
    state.audioDevices = msg.devices || [];
    renderAudioDeviceStrip();
    if (document.getElementById('settingsDrawer')?.classList.contains('open')) renderWhitelistEditor();
    else state.nexusDirty = true;
  } else if (msg.type === 'display_mode_badge') {
    updateHudDisplayBadge(msg.width, msg.height, msg.hz);
    const dispPane = document.getElementById('htab-display');
    if (dispPane && !dispPane.classList.contains('hidden')) {
      clearTimeout(window._dispAutoProbeTimer);
      window._dispAutoProbeTimer = setTimeout(() => post('probe_display'), 450);
    }
  } else if (msg.type === 'display_snapshot') {
    state.displaySnapshot = msg.snapshot || null;
    if (Array.isArray(msg.styles)) state.displayStyles = msg.styles;
    if (msg.active_style_id !== undefined) state.activeDisplayStyleId = msg.active_style_id;
    renderDisplayHub();
    if (document.getElementById('settingsDrawer')?.classList.contains('open')) renderWhitelistEditor();
    else state.nexusDirty = true;
  } else if (msg.type === 'window_desktop_map_sync') {
    state.windowDesktopMap = msg.windows || {};
    state.browserDesktopMap = msg.browsers || {};
    renderRunningDock(false);
    if (document.getElementById('overviewModal').classList.contains('open')) renderOverview();
  } else if (msg.type === 'select_edit_mode') {
    if (msg.mode_id) {
      state.editingModeId = msg.mode_id;
      renderWhitelistEditor();
    }
  } else if (msg.type === 'display_styles_updated') {
    if (Array.isArray(msg.styles)) state.displayStyles = msg.styles;
    if (msg.active_style_id !== undefined) state.activeDisplayStyleId = msg.active_style_id;
    renderDisplayStylesStrip();
  } else if (msg.type === 'todo_evict_anim') {
    if (Array.isArray(msg.evicted) && msg.evicted.length > 0) {
      state.pendingEvictingTodos = msg.evicted;
    }
  } else if (msg.type === 'agy_sessions_result') {
    renderAgySessionsDropdown(msg.sessions || [], !!msg.has_cua, !!msg.has_agy);
  } else if (msg.type === 'gemini_studio_status') {
    handleGeminiStudioStatus(msg);
  } else if (msg.type === 'gemini_ref_picked') {
    handleGeminiRefPicked(msg);
  } else if (msg.type === 'gemini_text_result') {
    handleGeminiTextResult(msg);
  } else if (msg.type === 'gemini_banana_result') {
    handleGeminiBananaResult(msg);
  } else if (msg.type === 'gemini_tts_result') {
    handleGeminiTtsResult(msg);
  } else if (msg.type === 'self_dev_state') {
    renderSelfDevPinned(msg);
  } else if (msg.type === 'turret_telemetry') {
    renderTurretLiveDeck(msg.turrets || []);
  } else if (msg.type === 'periodic_gc_hygiene') {
    runJsMemoryHygiene();
  } else if (msg.type === 'open_nexus_hub') {
    toggleSettingsDrawer(true, msg.tab || 'quick');
  } else if (msg.type === 'voice_pack_event') {
    const ev = msg.event || {};
    state.voicePackDownloadProg = state.voicePackDownloadProg || {};
    if (ev.ev === 'pack_progress' && ev.pack_id) {
      state.voicePackDownloadProg[ev.pack_id] = { done: ev.done, total: ev.total };
      renderVoicePacksHub();
    } else if (ev.ev === 'pack_ready' && ev.pack_id) {
      delete state.voicePackDownloadProg[ev.pack_id];
      const hit = (state.voicePacks || []).find(p => p.id === ev.pack_id);
      if (hit) hit.downloaded = true;
      renderVoicePacksHub();
      showToast(`✓ 语音套件「${hit?.name || ev.pack_id}」已离线缓存完毕（0ms 秒播）`);
    }
  } else if (msg.type === 'tts_audio_ready') {
    queuedTtsNext = null;
    if (msg.path) playCyberTtsAudio(msg.path, msg.gen);
  } else if (msg.type === 'tts_audio_next') {
    if (msg.path) {
      if (activeTtsAudio && !activeTtsAudio.ended) {
        queuedTtsNext = { path: msg.path, gen: msg.gen };
      } else {
        playCyberTtsAudio(msg.path, msg.gen);
      }
    }
  } else if (msg.type === 'tts_fallback') {
    if (msg.text) fallbackBrowserSpeak(msg.text, msg.gen);
  } else if (msg.type === 'stop_tts') {
    stopTtsSpeaking();
  } else if (msg.type === 'voice_dim') {
    const dim = !!msg.on;
    state.voiceOverlayOpen = dim;
    document.querySelectorAll('#musicCenterBackdrop, #musicStoryAside').forEach((el) => {
      el.style.transition = 'opacity 0.22s ease, filter 0.22s ease';
      el.style.opacity = dim ? '0.07' : '';
      el.style.filter = dim ? 'blur(6px)' : '';
    });
    const bgVid = document.getElementById('bgMediaVideo');
    if (bgVid && bgVid.classList.contains('visible') && !state.wpVideoHardPaused && bgVid.paused) {
      bgVid.play().catch(() => {});
    }
  } else if (msg.type === 'deck_go_back') {
    const anyModalOpen =
      isAnyFloatingCockpitOpen() ||
      ['settingsDrawer', 'copilotModal', 'importModal', 'overviewModal', 'searchModal', 'theaterOverlay']
        .some(id => document.getElementById(id)?.classList.contains('open'));
    if (anyModalOpen) {
      dismissAllDeckPanels();
    } else if (state.category && state.category !== 'all') {
      selectCategory('all');
    }
  } else if (msg.type === 'embedded_shell_result') {
    if (msg.cwd) {
      state.shellCwd = msg.cwd;
      const shortCwd = msg.cwd.length > 26 ? '…' + msg.cwd.slice(-24) : msg.cwd;
      document.getElementById('embeddedShellPrompt').textContent = `${msg.shell === 'cmd' ? 'CMD' : 'PS'} ${shortCwd}>`;
    }
    appendShellLine(msg.ok ? 'out' : 'err', msg.output || '');
  } else if (msg.type === 'shell_strategy_result') {
    if (msg.ok && msg.strategy) {
      renderShellStrategyCard(msg.strategy);
    } else {
      hideShellStrategyCard();
      appendShellLine('err', `Gemini 策略生成失败：${msg.error || '请稍后重试'}`);
    }
  } else if (msg.type === 'voice_event') {
    handleNativeVoiceEvent(msg.event);
  } else if (msg.type === 'open_copilot') {
    openCopilotModal(!!msg.auto_listen);
  } else if (msg.type === 'ai_plan_result') {
    const jobId = Number(msg.req_id || 0);
    const jobObj = state.voiceJobs.find(j => j.id === jobId);
    const box = document.getElementById('copilotPlanBox');
    const stageDrawer = document.getElementById('stagePlanDrawer');
    if (!msg.ok) {
      if (jobId) upsertVoiceJob(jobId, jobObj?.title || '指令', 'error');
      state.copilotThinking = state.voiceJobs.some(j => j.status === 'planning');
      const errTxt = `❌ 规划失败：${msg.error || '请检查网络与 API Key'}`;
      appendCopilotTurn('assistant', errTxt);
      box.classList.add('hidden');
      speakText('抱歉，连接大模型失败，请检查网络或密钥配置。');
    } else {
      const plan = msg.plan;
      // If DeepSeek semantically corrected misheard AI/tech jargon, update the last user bubble cleanly!
      if (plan.corrected_input && typeof plan.corrected_input === 'string' && plan.corrected_input.trim()) {
        const cleanFix = plan.corrected_input.trim();
        if (jobObj) jobObj.title = cleanFix.slice(0, 22);
        for (let i = state.copilotHistory.length - 1; i >= 0; i--) {
          if (state.copilotHistory[i].role === 'user') {
            state.copilotHistory[i].content = cleanFix;
            renderCopilotThread();
            break;
          }
        }
      }
      const steps = plan.plan_steps || [];
      const shouldAutoExec = steps.length > 0 && (!!plan.auto_execute || isVoiceConfirmText(lastSubmittedRaw));

      if (shouldAutoExec) {
        const rawTitle = (plan.corrected_input && plan.corrected_input.trim()) || jobObj?.title || lastSubmittedRaw;
        const taskTitle = (!rawTitle || isVoiceConfirmText(rawTitle))
          ? steps.map(s => s.label).join(' · ')
          : rawTitle;
        if (jobId) upsertVoiceJob(jobId, taskTitle, 'running', null, '正在启动...');
        state.copilotThinking = state.voiceJobs.some(j => j.status === 'planning');
        playCyberChime('exec');
        const naturalSpeech = (plan.reply_speech || '').trim();
        const isDelegated = steps.some(s => s.tool === 'delegate_to_antigravity' || s.tool === 'gui_operate');
        if (naturalSpeech && !isDelegated) {
          appendCopilotTurn('assistant', naturalSpeech);
          speakText(naturalSpeech, 'chat', plan.tone_style || null);
        }
        pushHackerLine('EXEC', `AUTO_EXEC // ${steps.map(s => s.label).join(' + ')}`);
        post('ai_execute_plan', {
          steps,
          task_title: taskTitle,
          job_id: jobId,
          already_spoke: !!(naturalSpeech && !isDelegated),
        });
        return;
      }

      if (steps.length > 0) {
        plan._jobId = jobId;
        plan._title = jobObj?.title || lastSubmittedRaw;
      }
      if (jobId && steps.length === 0) {
        upsertVoiceJob(jobId, jobObj?.title || '问答', 'done', null);
      } else if (jobId) {
        // Distinct amber "waiting" state with clickable [✓ 确认] & [×] directly on the chip!
        upsertVoiceJob(jobId, jobObj?.title || '待确认', 'waiting', plan);
      }
      state.copilotThinking = state.voiceJobs.some(j => j.status === 'planning');
      state.pendingPlan = steps.length > 0 ? plan : null;
      appendCopilotTurn('assistant', plan.reply_speech);

      const stepsHtml = steps.map((s, idx) => {
        const bText = s.kind === 'antigravity' ? '🚀 移交反重力' : s.kind === 'script' ? '📜 封装脚本' : '⚡ 内置工具';
        return `<div class="plan-step-row"><span class="plan-badge ${escapeHtml(s.kind)}">${idx + 1}. ${bText}</span><span>${escapeHtml(s.label)}</span></div>`;
      }).join('');
      if (steps.length > 0) {
        box.classList.remove('hidden');
        const speechEl = document.getElementById('copilotReplySpeech');
        if (speechEl) {
          speechEl.textContent = '';
          speechEl.classList.add('hidden');
        }
        document.getElementById('copilotPlanSteps').innerHTML = stepsHtml;
        document.getElementById('copilotPlanActions').classList.remove('hidden');
      } else {
        box.classList.add('hidden');
      }
      if (stageDrawer && document.body.classList.contains('ai-stage-active')) {
        stageDrawer.classList.remove('hidden');
        document.getElementById('stagePlanSpeech').textContent = plan.reply_speech;
        document.getElementById('stagePlanSteps').innerHTML = stepsHtml;
        document.getElementById('stagePlanBtns').classList.toggle('hidden', steps.length === 0);
      }
      speakText(plan.reply_speech, 'chat', plan.tone_style || null);
      pushHackerLine('PLAN', `已规划 ${steps.length} 步操作，等待确认`);
    }
  } else if (msg.type === 'ai_exec_result') {
    const logEl = document.getElementById('copilotExecLog');
    if (logEl) logEl.classList.add('hidden');
    if (msg.job_id && !msg.is_async) {
      upsertVoiceJob(Number(msg.job_id), null, msg.ok === false ? 'error' : 'done');
    }
    if (!msg.already_spoke) {
      const summary = msg.summary_speech || (msg.logs || []).join('，') || '搞定啦。';
      appendCopilotTurn('assistant', summary);
      speakText(summary);
    } else {
      scheduleThreadFade(5500);
    }
    if (msg.close_copilot) {
      stopVoiceListening();
      document.getElementById('copilotModal')?.classList.remove('open');
    }
  } else if (msg.type === 'script_tool_result') {
    if (msg.job_id) upsertVoiceJob(Number(msg.job_id), msg.name, msg.ok ? 'done' : 'error');
    pushHackerLine('PS1', `${msg.name}: ${String(msg.output || '').replace(/\s+/g, ' ').slice(0, 90)}`);
    showTaskDoneBanner(`脚本执行完成：${msg.name}`, String(msg.output || '').slice(0, 90), false);
    speakText(`${msg.name}执行完成`);
  } else if (msg.type === 'ai_stream_line') {
    pushHackerLine(msg.tag || 'AI', msg.line || '');
    if (/agy|agent|cua|stream/i.test(String(msg.tag || ''))) {
      appendAgyStreamLine(msg.tag || 'AGY', msg.line || '');
    }
    if (msg.job_id) {
      const j = state.voiceJobs.find(x => x.id === Number(msg.job_id));
      if (j && (j.status === 'running' || j.status === 'stalled')) {
        j.status = 'running';
        j.lastProgressAt = Date.now();
        j.detail = String(msg.line || '').replace(/^第\s*\d+\s*步\s*·\s*/, '').slice(0, 20);
        renderJobChips();
      }
    }
  } else if (msg.type === 'task_done_banner') {
    if (msg.job_id) upsertVoiceJob(Number(msg.job_id), null, msg.ok === false ? 'error' : 'done');
    showTaskDoneBanner(msg.title, msg.detail, !!msg.speak);
  } else if (msg.type === 'open_theater_search') {
    openTheater();
    const inp = document.getElementById('theaterSearch');
    if (inp) {
      inp.value = msg.query || '';
      setTimeout(renderVideoGrid, 220);
    }
  } else if (msg.type === 'open_overview') {
    openOverview(true, {
      fromWinTab: !!msg.from_win_tab,
      reverse: !!msg.reverse,
      prevFgHwnd: Number(msg.prev_fg_hwnd || 0),
      windows: msg.windows,
      browserWindows: msg.browser_windows,
    });
  } else if (msg.type === 'cycle_overview') {
    cycleOverview(Number(msg.delta) || 1, msg.repeat ? 'repeat' : 'ipc');
  } else if (msg.type === 'confirm_overview_selected') {
    const ov = document.getElementById('overviewModal');
    if (ov && ov.classList.contains('open')) {
      const entries = state.overviewFlatEntries || [];
      if (entries.length > 0) {
        const idx = Math.max(0, Math.min(state.overviewSelectedIdx || 0, entries.length - 1));
        activateOverviewEntry(entries[idx]);
      } else {
        state.pendingOverviewConfirm = true;
        setTimeout(() => {
          if (state.pendingOverviewConfirm) {
            state.pendingOverviewConfirm = false;
            closeOverview(true);
          }
        }, 450);
      }
    }
  } else if (msg.type === 'close_overview') {
    state.pendingOverviewConfirm = false;
    closeOverview(false);
  } else if (msg.type === 'tray_residents_result') {
    if (Array.isArray(msg.tray_residents)) {
      state.trayResidents = msg.tray_residents;
      renderHudTrayStrip();
    }
  } else if (msg.type === 'running_windows_result') {
    state.runningWindows = msg.windows || [];
    state.browserWindows = msg.browser_windows || [];
    if (Array.isArray(msg.tray_residents)) {
      state.trayResidents = msg.tray_residents;
      renderHudTrayStrip();
    }
    renderRunningDock(false);
    if (document.getElementById('settingsDrawer')?.classList.contains('open')) renderWhitelistEditor();
    else state.nexusDirty = true;
    if (document.getElementById('overviewModal').classList.contains('open')) {
      renderOverview();
      if (state.pendingOverviewConfirm && (state.overviewFlatEntries || []).length > 0) {
        const idx = Math.max(0, Math.min(state.overviewSelectedIdx || 0, state.overviewFlatEntries.length - 1));
        activateOverviewEntry(state.overviewFlatEntries[idx]);
      }
    }
    if (document.getElementById('searchModal').classList.contains('open')) renderQuickSearch();
  } else if (msg.type === 'overview_previews_batch' || msg.type === 'overview_preview_ready') {
    const entries = msg.type === 'overview_previews_batch'
      ? (Array.isArray(msg.items) ? msg.items : [])
      : (msg.key && msg.path ? [{ key: msg.key, path: msg.path }] : []);
    if (entries.length > 0) {
      if (!state.overviewPreviews) state.overviewPreviews = {};
      const body = document.getElementById('overviewBody');
      const ovOpen = !!(body && document.getElementById('overviewModal')?.classList.contains('open'));
      const ts = Date.now();
      for (const ent of entries) {
        if (!ent.key || !ent.path) continue;
        const url = `${mediaUrl(ent.path)}&ts=${ts}`;
        state.overviewPreviews[ent.key] = url;
        if (ovOpen) {
          const escKey = CSS.escape(ent.key);
          const pre = new Image();
          pre.decoding = 'async';
          const applyPreview = () => {
            const liveBody = document.getElementById('overviewBody');
            if (!liveBody) return;
            const img = liveBody.querySelector(`[data-ov-img="${escKey}"]`);
            const fb = liveBody.querySelector(`[data-ov-fb="${escKey}"]`);
            if (img) {
              img.src = url;
              img.classList.remove('hidden');
            }
            if (fb) fb.classList.add('hidden');
          };
          pre.src = url;
          if (typeof pre.decode === 'function') {
            pre.decode().then(applyPreview).catch(applyPreview);
          } else {
            applyPreview();
          }
        }
      }
      if (!state.deckPaused && document.body.classList.contains('wallpaper-home-mode')) {
        renderWallpaperSideCards(0);
      }
    }
  } else if (msg.type === 'window_preview_ready') {
    if (dockPreviewTarget && msg.key === dockPreviewTarget.key && msg.seq === dockPreviewSeq) {
      const img = document.getElementById('dpThumbImg');
      const fb = document.getElementById('dpFallback');
      if (msg.path) {
        img.src = `${mediaUrl(msg.path)}&ts=${Date.now()}`;
        img.classList.remove('hidden');
        fb.classList.add('hidden');
      } else {
        img.classList.add('hidden');
        fb.classList.remove('hidden');
        fb.textContent = msg.minimized ? '窗口已最小化 · 点击直接恢复' : '实时画面不可用 · 点击切回窗口';
      }
    }
  } else if (msg.type === 'music_state') {
    updateMusicFloatHud(msg.music);
    const m = msg.music || {};
    interstellar.updateLockMusicWhisper(m.playing ? (m.title || '') : '', m.playing ? (m.artist || '') : '');
  } else if (msg.type === 'song_story_ready') {
    handleSongStoryReady(msg.key, msg.story);
  } else if (msg.type === 'window_whispers_ready') {
    handleWindowWhispersReady(msg.whispers || []);
  } else if (msg.type === 'app_audio_states') {
    updateAppAudioStates(msg.sessions || []);
  } else if (msg.type === 'app_mute_feedback') {
    const lbl = String(msg.label || msg.process || '应用').slice(0, 18);
    showToast(msg.muted ? `❄ 已单独静音：${lbl}` : `🔊 已恢复声音：${lbl}`);
  } else if (msg.type === 'volume_updated') {
    showMusicVolumeHud(Number(msg.percent));
  } else if (msg.type === 'browser_mute_toggled') {
    if (!state.mutedBrowserIds) state.mutedBrowserIds = new Set();
    const bid = Number(msg.browser_id);
    if (state.mutedBrowserIds.has(bid)) {
      state.mutedBrowserIds.delete(bid);
      showToast('🔊 已恢复内置网页声音');
    } else {
      state.mutedBrowserIds.add(bid);
      showToast('❄ 已单独静音此内置网页');
    }
    syncDockAudioBadges();
  } else if (msg.type === 'open_deck_search') {
    toggleSettingsDrawer(false);
    closeHistoryModal();
    openSearchModal();
  } else if (msg.type === 'toggle_deck_search') {
    if (document.getElementById('searchModal')?.classList.contains('open')) {
      closeSearchModal(false, true);
    } else {
      toggleSettingsDrawer(false);
      closeHistoryModal();
      openSearchModal();
    }
  } else if (msg.type === 'close_deck_search') {
    closeSearchModal(true, false);
  } else if (msg.type === 'open_history_modal') {
    openHistoryModal(msg.query || '');
  } else if (msg.type === 'system_status') {
    const st = msg.status || {};
    const imeBtn = document.getElementById('imePill');
    const imeLbl = document.getElementById('imeLabel');
    if (imeBtn && imeLbl) {
      const isZh = st.is_chinese !== false;
      imeLbl.textContent = st.ime_label || (isZh ? '中' : 'EN');
      imeBtn.classList.toggle('is-zh', isZh);
      imeBtn.classList.toggle('is-en', !isZh);
      imeBtn.title = isZh ? '当前：中文输入法（点击切英文）' : '当前：英文输入法（点击切中文）';
    }
    const batEl = document.getElementById('batteryPill');
    const batIco = document.getElementById('batteryIcon');
    const batPct = document.getElementById('batteryPct');
    if (batEl && batIco && batPct) {
      if (typeof st.battery_pct === 'number' && st.battery_pct >= 0) {
        batEl.classList.remove('hidden');
        batPct.textContent = `${st.battery_pct}%`;
        batIco.textContent = st.charging ? '⚡' : '🔋';
        batEl.classList.toggle('charging', !!st.charging);
        batEl.classList.toggle('low', !st.charging && st.battery_pct <= 20);
      } else {
        batEl.classList.add('hidden');
      }
    }
    if (typeof st.dpi_percent === 'number' && st.dpi_percent >= 100) {
      document.querySelectorAll('#sysDpiRow [data-dpi]').forEach(b => {
        b.classList.toggle('active', Number(b.dataset.dpi) === st.dpi_percent);
      });
    }
  } else if (msg.type === 'system_diagnostics') {
    renderSystemDiagnostics(msg.diagnostics || {});
  } else if (msg.type === 'music_scope_state') {
    const badge = document.getElementById('musicScopeBadge');
    const txt = document.getElementById('musicScopeTxt');
    if (badge && txt) {
      const s = String(msg.summary || '').trim();
      if (s) {
        txt.textContent = s;
        badge.classList.remove('hidden');
      } else {
        badge.classList.add('hidden');
      }
    }
  } else if (msg.type === 'toast') {
    showToast(msg.message);
  }
};

let lastLyricKey = '';
let lastMusicState = null;
let musicClockPos = 0;
let musicClockPerf = 0;
let musicWords = [];
let mcbWordEls = [];
let mfWordEls = [];
let musicRafId = 0;
let musicWavePhase = 0;
let musicLastFrameAt = 0;
let musicLastCssAt = 0;

const audioLive = {
  bass: 0, mid: 0, high: 0, pitch: 0.45, beat: 0,
  sBass: 0, sMid: 0, sHigh: 0, sPitch: 0.45, sBeat: 0,
  lastAt: 0,
};

window.__onAudioFrame = (bass, mid, high, pitch, beat) => {
  audioLive.bass = Math.max(0, Math.min(1, Number(bass) || 0));
  audioLive.mid = Math.max(0, Math.min(1, Number(mid) || 0));
  audioLive.high = Math.max(0, Math.min(1, Number(high) || 0));
  audioLive.pitch = Math.max(0, Math.min(1, Number(pitch) || 0.45));
  audioLive.beat = Math.max(0, Math.min(1, Number(beat) || 0));
  audioLive.lastAt = performance.now();
};

function getMusicStageMode() {
  return state.config?.settings?.music_stage_mode || localStorage.getItem('imdeck_music_mode') || 'center';
}

function applyMusicStageMode(mode, persist = false) {
  const m = mode === 'center' ? 'center' : 'corner';
  document.body.classList.toggle('music-center-mode', m === 'center');
  const btn = document.getElementById('btnToggleMusicCenter');
  if (btn) {
    btn.textContent = m === 'center' ? '⤡' : '⤢';
    btn.title = m === 'center' ? '缩回右下角显示' : '放大为居中半透明歌词背景';
  }
  try { localStorage.setItem('imdeck_music_mode', m); } catch (_) {}
  if (persist) {
    saveSettingsPatch({ music_stage_mode: m });
    showToast(m === 'center' ? '已切换为居中音调律动歌词（已记住选择）' : '已缩回右下角悬浮歌词（已记住选择）');
  }
  if (lastMusicState) updateMusicFloatHud(lastMusicState);
}

function fallbackWordList(text, start, end) {
  const clean = String(text || '').replace(/\s{2,}/g, ' ').trim();
  if (!clean) return [];
  const parts = clean.match(/[A-Za-z0-9]+(?:['’\-][A-Za-z0-9]+)*[,.!?;:~…]*|[\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af][，。！？、；：~…]*|\S+/g) || [clean];
  const s0 = Number(start) || 0;
  const span = Math.max(1.2, Math.min(7.5, (Number(end) || (s0 + 3.6)) - s0));
  const step = (span * 0.92) / parts.length;
  return parts.map((tok, i) => {
    const isCjk = /[\u4e00-\u9fff]/.test(tok);
    const nextCjk = i + 1 < parts.length && /[\u4e00-\u9fff]/.test(parts[i + 1]);
    return {
      t: tok + (i + 1 < parts.length && !isCjk && !nextCjk ? ' ' : ''),
      s: s0 + i * step,
      e: s0 + (i + 1) * step,
    };
  });
}

function renderLyricWordSpans(container, words, clsName) {
  if (!container) return [];
  container.innerHTML = '';
  const frag = document.createDocumentFragment();
  const els = [];
  for (const w of words) {
    const sp = document.createElement('span');
    sp.className = clsName;
    sp.textContent = w.t;
    frag.appendChild(sp);
    els.push(sp);
  }
  container.appendChild(frag);
  return els;
}

function pitchToColors(pitch) {
  // Smooth pitch spectrum: low pitch -> deep cyan/indigo, mid -> electric aqua/violet, high -> neon rose/gold!
  const p = Math.max(0, Math.min(1, pitch));
  let h1, h2;
  if (p < 0.45) {
    const t = p / 0.45;
    h1 = 204 - t * 24;        // 204° sky-blue -> 180° neon cyan
    h2 = 242 - t * 34;        // 242° indigo -> 208° electric blue
  } else if (p < 0.78) {
    const t = (p - 0.45) / 0.33;
    h1 = 180 + t * 116;       // 180° cyan -> 296° vibrant orchid
    h2 = 208 + t * 124;       // 208° blue -> 332° neon magenta
  } else {
    const t = (p - 0.78) / 0.22;
    h1 = 296 + t * 50;        // 296° -> 346° electric rose
    h2 = 332 + t * 72;        // 332° -> 404° (44° solar gold)
  }
  const c1 = `hsl(${h1 % 360} 98% 68%)`;
  const c2 = `hsl(${h2 % 360} 98% 72%)`;
  const glow = `hsla(${h1 % 360} 100% 64% / 0.82)`;
  const glowSoft = `hsla(${h1 % 360} 95% 62% / 0.34)`;
  const aura1 = `hsla(${h1 % 360} 96% 58% / 0.16)`;
  const aura2 = `hsla(${h2 % 360} 92% 58% / 0.10)`;
  return { c1, c2, glow, glowSoft, aura1, aura2, h1: h1 % 360, h2: h2 % 360 };
}

function drawCenterMusicWave(bass, mid, high, pitch, beat, pal) {
  const cvs = document.getElementById('mcbWaveCanvas');
  if (!cvs || !document.body.classList.contains('music-center-mode')) return;
  const ctx = cvs.getContext('2d');
  if (!ctx) return;
  const W = cvs.width;
  const H = cvs.height;
  ctx.clearRect(0, 0, W, H);

  const energy = Math.max(0.08, bass * 0.45 + mid * 0.4 + beat * 0.42);
  const freq = 2.2 + pitch * 4.4;
  musicWavePhase += 0.055 + pitch * 0.085 + beat * 0.06;

  // Dual translucent harmonic ribbons with smooth edge fade
  const layers = [
    { amp: (H * 0.32) * energy, freq, phase: musicWavePhase, width: 2.2, alpha: 0.72, hue: pal.h1 },
    { amp: (H * 0.22) * (energy * 0.85 + high * 0.25), freq: freq * 1.48, phase: -musicWavePhase * 0.75 + 1.4, width: 1.35, alpha: 0.44, hue: pal.h2 },
  ];

  for (const ly of layers) {
    const grad = ctx.createLinearGradient(0, 0, W, 0);
    grad.addColorStop(0, `hsla(${ly.hue} 98% 68% / 0)`);
    grad.addColorStop(0.18, `hsla(${ly.hue} 98% 68% / ${ly.alpha})`);
    grad.addColorStop(0.5, `hsla(${pal.h2} 100% 74% / ${Math.min(0.92, ly.alpha + 0.18)})`);
    grad.addColorStop(0.82, `hsla(${ly.hue} 98% 68% / ${ly.alpha})`);
    grad.addColorStop(1, `hsla(${ly.hue} 98% 68% / 0)`);

    ctx.beginPath();
    const steps = 64;
    for (let i = 0; i <= steps; i++) {
      const u = i / steps;
      const x = u * W;
      const env = Math.sin(u * Math.PI);
      const env2 = env * env;
      const y = H * 0.5
        + Math.sin(u * Math.PI * 2 * ly.freq + ly.phase) * ly.amp * env2
        + Math.cos(u * Math.PI * 4 * (ly.freq * 0.6) - ly.phase * 1.3) * (ly.amp * 0.32 * high) * env2;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = grad;
    ctx.lineWidth = ly.width;
    ctx.lineCap = 'round';
    ctx.stroke();
  }
}

function stepMusicStageFrame(nowPerf) {
  musicRafId = 0;
  if (!lastMusicState || !lastMusicState.active || state.deckPaused) return;
  const playing = !!lastMusicState.playing;
  // Yield GPU completely for ~520ms while a 4K desktop wallpaper video is switching so it decodes with ZERO stutter!
  const wpYielding = nowPerf < (state.wpSwitchYieldUntil || 0);
  const bgVidVisible = document.getElementById('bgMediaVideo')?.classList.contains('visible');
  // Cap to 30 FPS while 4K live wallpaper is active (cuts GPU/DOM overhead 50%+ on 160Hz/4K!), 60 FPS otherwise
  const minFrameMs = bgVidVisible ? 32.0 : 15.5;
  if (musicLastFrameAt && (nowPerf - musicLastFrameAt) < minFrameMs) {
    if (playing) musicRafId = requestAnimationFrame(stepMusicStageFrame);
    return;
  }
  const dtScale = musicLastFrameAt ? Math.min(2.5, Math.max(0.4, (nowPerf - musicLastFrameAt) / 16.67)) : 1.0;
  musicLastFrameAt = nowPerf;
  const isCenter = getMusicStageMode() === 'center';

  // Smooth live WASAPI audio (or musical gentle fallback if loopback silent/warming up)
  const hasLiveAudio = playing && (nowPerf - audioLive.lastAt) < 700;
  let tBass, tMid, tHigh, tPitch, tBeat;
  if (hasLiveAudio) {
    tBass = audioLive.bass;
    tMid = audioLive.mid;
    tHigh = audioLive.high;
    tPitch = audioLive.pitch;
    tBeat = audioLive.beat;
  } else if (playing) {
    const t = nowPerf * 0.001;
    tBass = 0.24 + 0.14 * Math.sin(t * 5.2);
    tMid = 0.28 + 0.12 * Math.sin(t * 3.7 + 1.1);
    tHigh = 0.22 + 0.14 * Math.cos(t * 6.4);
    tPitch = 0.45 + 0.22 * Math.sin(t * 1.3);
    tBeat = Math.max(0, Math.sin(t * 5.2) - 0.55) * 0.8;
  } else {
    tBass = tMid = tHigh = tBeat = 0;
    tPitch = 0.42;
  }

  // Fast attack, silky release for natural bouncing physics
  audioLive.sBass += (tBass - audioLive.sBass) * (tBass > audioLive.sBass ? 0.38 : 0.14);
  audioLive.sMid += (tMid - audioLive.sMid) * (tMid > audioLive.sMid ? 0.34 : 0.14);
  audioLive.sHigh += (tHigh - audioLive.sHigh) * (tHigh > audioLive.sHigh ? 0.32 : 0.15);
  audioLive.sPitch += (tPitch - audioLive.sPitch) * 0.10;
  audioLive.sBeat += (tBeat - audioLive.sBeat) * (tBeat > audioLive.sBeat ? 0.52 : 0.16);

  const bass = audioLive.sBass;
  const mid = audioLive.sMid;
  const high = audioLive.sHigh;
  const pitch = audioLive.sPitch;
  const beat = audioLive.sBeat;
  const energy = Math.min(1, bass * 0.42 + mid * 0.4 + beat * 0.45);
  const pal = pitchToColors(pitch);

  // Throttle CSS custom property cascade updates to ~12 FPS (saves massive GPU/style recalc on 320Hz screens!)
  if (!musicLastCssAt || (nowPerf - musicLastCssAt) >= 82) {
    musicLastCssAt = nowPerf;
    const centerEl = document.getElementById('musicCenterBackdrop');
    if (centerEl) {
      centerEl.style.setProperty('--mcb-c1', pal.c1);
      centerEl.style.setProperty('--mcb-c2', pal.c2);
      centerEl.style.setProperty('--mcb-glow', pal.glow);
      centerEl.style.setProperty('--mcb-glow-soft', pal.glowSoft);
      centerEl.style.setProperty('--mcb-glow-r', `${(12 + energy * 24 + high * 10).toFixed(1)}px`);
      centerEl.style.setProperty('--mcb-aura-c1', pal.aura1);
      centerEl.style.setProperty('--mcb-aura-c2', pal.aura2);
    }
    const hudEl = document.getElementById('musicFloatHud');
    if (hudEl) {
      hudEl.style.setProperty('--mcb-c1', pal.c1);
      hudEl.style.setProperty('--mcb-glow', pal.glow);
    }
  }

  // Dynamic breathing aura scale synced to bass + beat
  const auraEl = document.getElementById('mcbAura');
  if (auraEl && isCenter) {
    const auraScale = 0.94 + bass * 0.16 + beat * 0.14;
    const auraOp = 0.46 + energy * 0.44;
    auraEl.style.transform = `scale(${auraScale.toFixed(3)})`;
    auraEl.style.opacity = auraOp.toFixed(3);
  }

  // Real-time 4-bar equalizer in bottom-right music pill
  const eqSpans = document.querySelectorAll('#mfEq span');
  if (eqSpans.length === 4 && hasLiveAudio) {
    const vals = [bass, mid, high, (mid + high) * 0.55 + beat * 0.35];
    eqSpans.forEach((sp, idx) => {
      sp.style.animation = 'none';
      const hPx = Math.max(3, Math.min(16, 3 + vals[idx] * 13));
      sp.style.height = `${hPx.toFixed(1)}px`;
    });
  } else if (eqSpans.length === 4 && !playing) {
    eqSpans.forEach(sp => { sp.style.height = '4px'; });
  }

  // 60fps interpolated timeline clock for word-by-word karaoke sweep
  const elapsed = playing ? Math.min(2.4, Math.max(0, (nowPerf - musicClockPerf) / 1000)) : 0;
  const curPos = musicClockPos + elapsed;

  if (musicWords.length > 0) {
    let activeIdx = -1;
    for (let i = 0; i < musicWords.length; i++) {
      if (curPos >= musicWords[i].s && curPos < musicWords[i].e) {
        activeIdx = i;
        break;
      }
    }
    if (activeIdx === -1) {
      if (curPos < musicWords[0].s) activeIdx = 0;
      else if (curPos >= musicWords[musicWords.length - 1].e) activeIdx = musicWords.length - 1;
      else {
        for (let i = musicWords.length - 1; i >= 0; i--) {
          if (curPos >= musicWords[i].s) { activeIdx = i; break; }
        }
      }
    }

    // Center backdrop word-by-word bounce + karaoke sweep
    if (isCenter && mcbWordEls.length === musicWords.length) {
      for (let i = 0; i < musicWords.length; i++) {
        const w = musicWords[i];
        const el = mcbWordEls[i];
        if (i < activeIdx || curPos >= w.e) {
          el.classList.remove('active');
          el.classList.add('sung');
          const dist = Math.abs(i - activeIdx);
          const symp = dist === 1 ? (2.5 + beat * 6 + mid * 3.5) : (beat * 2.2);
          const sc = dist === 1 ? (1.02 + beat * 0.04) : 1;
          el.style.transform = `translate3d(0, ${(-symp).toFixed(2)}px, 0) scale(${sc.toFixed(3)})`;
        } else if (i === activeIdx) {
          el.classList.remove('sung');
          el.classList.add('active');
          const prog = Math.max(8, Math.min(100, ((curPos - w.s) / Math.max(0.08, w.e - w.s)) * 100));
          el.style.setProperty('--wp', `${prog.toFixed(1)}%`);
          // Active sung word bounces dynamically with beat, vocal mid, and high-note pitch!
          const lift = 5 + beat * 15 + mid * 8 + pitch * 8;
          const sc = 1.07 + beat * 0.14 + mid * 0.06 + pitch * 0.04;
          const tilt = (pitch - 0.45) * 3.8 * (i % 2 === 0 ? 1 : -1) * (0.4 + energy * 0.8);
          el.style.transform = `translate3d(0, ${(-lift).toFixed(2)}px, 0) scale(${sc.toFixed(3)}) rotate(${tilt.toFixed(2)}deg)`;
        } else {
          el.classList.remove('active', 'sung');
          const dist = i - activeIdx;
          const symp = dist === 1 ? (2.2 + beat * 5.5 + mid * 3.0) : (beat * 1.8);
          const sc = dist === 1 ? (1.015 + beat * 0.03) : 1;
          el.style.transform = `translate3d(0, ${(-symp).toFixed(2)}px, 0) scale(${sc.toFixed(3)})`;
        }
      }
    }

    // Corner HUD word-by-word highlight (when in corner mode)
    if (!isCenter && mfWordEls.length === musicWords.length) {
      for (let i = 0; i < musicWords.length; i++) {
        const w = musicWords[i];
        const el = mfWordEls[i];
        if (i < activeIdx || curPos >= w.e) {
          el.classList.remove('active');
          el.classList.add('sung');
        } else if (i === activeIdx) {
          el.classList.remove('sung');
          el.classList.add('active');
        } else {
          el.classList.remove('active', 'sung');
        }
      }
    }
  }

  if (!wpYielding) {
    if (isCenter) {
      drawCenterMusicWave(bass, mid, high, pitch, beat, pal);
    }
    if (playing && musicStoryEnabled && currentSongStory) {
      renderVibeImpactFrame(bass, mid, high, pitch, beat, dtScale);
    }
  }

  if (playing) {
    musicRafId = requestAnimationFrame(stepMusicStageFrame);
  } else {
    musicLastFrameAt = 0;
  }
}

let musicPausedSettledKey = '';

function ensureMusicStageLoop() {
  if (!musicRafId && lastMusicState?.active && !state.deckPaused) {
    if (!lastMusicState.playing) {
      const k = `${lastMusicState.title || ''}|${lastMusicState.lyric || ''}`;
      if (musicPausedSettledKey === k) return;
      musicPausedSettledKey = k;
    } else {
      musicPausedSettledKey = '';
    }
    musicRafId = requestAnimationFrame(stepMusicStageFrame);
  }
}

function updateMusicFloatHud(m) {
  lastMusicState = m;
  if (state.deckPaused) {
    state.musicHudDirty = true;
    if (musicRafId) { cancelAnimationFrame(musicRafId); musicRafId = 0; }
    return;
  }
  const hud = document.getElementById('musicFloatHud');
  const center = document.getElementById('musicCenterBackdrop');
  if (!hud) return;
  if (!m || !m.active || !m.title) {
    hud.classList.add('hidden');
    hud.classList.remove('playing');
    center?.classList.add('hidden');
    center?.classList.remove('playing');
    if (musicRafId) { cancelAnimationFrame(musicRafId); musicRafId = 0; }
    return;
  }

  // Re-anchor 60fps local playback clock smoothly
  musicClockPos = Number(m.pos) || 0;
  musicClockPerf = performance.now();

  const isCenter = getMusicStageMode() === 'center';
  document.body.classList.toggle('music-center-mode', isCenter);
  hud.classList.remove('hidden');
  hud.classList.toggle('playing', !!m.playing);
  document.getElementById('mfTitle').textContent = m.title || '';
  document.getElementById('mfArtist').textContent = m.artist || (m.playing ? '正在播放' : '已暂停');
  const pb = document.getElementById('mfPlayBtn');
  if (pb) pb.textContent = m.playing ? '⏸' : '▶';

  const prvLrc = (m.prev_lyric || '').trim();
  const curLrc = (m.lyric || '').trim();
  const nxtLrc = (m.next_lyric || '').trim();
  const displayLine = curLrc || m.title || '';
  const lineKey = `${m.title}|${m.line_start || 0}|${displayLine}`;

  const nowEl = document.getElementById('mfLyricNow');
  const nextEl = document.getElementById('mfLyricNext');
  const cNow = document.getElementById('mcbLyricNow');

  if (lineKey !== lastLyricKey) {
    lastLyricKey = lineKey;
    const rawWords = Array.isArray(m.words) && m.words.length > 0
      ? m.words
      : fallbackWordList(displayLine, m.line_start || musicClockPos, m.line_end || (musicClockPos + 3.8));
    musicWords = rawWords;

    mfWordEls = renderLyricWordSpans(nowEl, musicWords, 'mf-w');
    if (nowEl) {
      nowEl.style.animation = 'none';
      void nowEl.offsetWidth;
      nowEl.style.animation = '';
    }

    mcbWordEls = renderLyricWordSpans(cNow, musicWords, 'mcb-w');
    if (cNow) {
      cNow.style.animation = 'none';
      void cNow.offsetWidth;
      cNow.style.animation = '';
    }
    // Update smoothed lyric singing cadence (chars/sec) so dock snowflakes dance at the song's true pace!
    const lineDur = Math.max(0.9, Math.min(8.5, (Number(m.line_end) || 0) - (Number(m.line_start) || 0) || 3.4));
    const charCnt = Math.max(2, String(displayLine || '').replace(/\s+/g, '').length);
    const wps = Math.max(1.2, Math.min(7.5, charCnt / lineDur));
    lyricCadenceTarget = (wps - 1.2) / (7.5 - 1.2); // 0.0 (slow ballad) .. 1.0 (fast upbeat)
  }
  if (nextEl) nextEl.textContent = nxtLrc;

  if (center) {
    center.classList.toggle('hidden', !isCenter);
    center.classList.toggle('playing', !!m.playing);
    const tag = document.getElementById('mcbTrackTag');
    if (tag) tag.textContent = m.artist ? `${m.title} · ${m.artist}` : (m.title || '');
    const cPrev = document.getElementById('mcbLyricPrev');
    if (cPrev) cPrev.textContent = prvLrc;
    const cNext = document.getElementById('mcbLyricNext');
    if (cNext) cNext.textContent = nxtLrc;
  }
  // Smoothly fade out rain/snow/firework particles when paused so they NEVER stutter frame-by-frame!
  document.getElementById('musicVibeCanvas')?.classList.toggle('paused-still', !m.playing);

  ensureMusicStageLoop();
  maybeRequestSongStory(m);
}

// ==================== SONG BACKSTORY (WHISPER SIDE) + 5-VIBE IMPACT CANVAS ====================
let musicStoryEnabled = localStorage.getItem('imdeck_music_story') === '1';
let currentSongStory = null;
let currentStoryKey = '';
let storyRequestedKey = '';
const storyCache = new Map();
const vibeParticles = [];
const vibeRipples = [];
let vibeLastType = '';
let vibePhase = 0;

function hexToRgba(hex, alpha) {
  const clean = String(hex || '#00f5ff').replace('#', '');
  const full = clean.length === 3 ? clean.split('').map(c => c + c).join('') : clean.padEnd(6, 'f');
  const r = parseInt(full.slice(0, 2), 16) || 0;
  const g = parseInt(full.slice(2, 4), 16) || 200;
  const b = parseInt(full.slice(4, 6), 16) || 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function seedVibeParticles(vibe, W, H) {
  vibeParticles.length = 0;
  vibeRipples.length = 0;
  vibeLastType = vibe;
  const count = vibe === 'heartbreak' ? 68 : vibe === 'passion' ? 54 : vibe === 'nostalgia' ? 32 : vibe === 'dreamy' ? 48 : 26;
  for (let i = 0; i < count; i++) {
    vibeParticles.push({
      x: Math.random() * W,
      y: Math.random() * H,
      vx: vibe === 'heartbreak' ? -1.4 - Math.random() * 1.4 : (Math.random() - 0.5) * 0.7,
      vy: vibe === 'heartbreak' ? 7 + Math.random() * 8
        : vibe === 'passion' ? -(1.4 + Math.random() * 2.8)
        : vibe === 'nostalgia' ? -(0.18 + Math.random() * 0.45)
        : (Math.random() - 0.5) * 0.45,
      size: vibe === 'nostalgia' ? (10 + Math.random() * 34)
        : vibe === 'heartbreak' ? (14 + Math.random() * 26)
        : (1.4 + Math.random() * 3.2),
      alpha: 0.14 + Math.random() * 0.45,
      phase: Math.random() * Math.PI * 2,
      warm: Math.random() > 0.45,
    });
  }
}

let storyCycleTimer = 0;
let storySlides = [];
let storySlideIdx = 0;
let lastAlbumPicUrl = '';

function buildStorySlides(story, musicState) {
  const slides = [];
  if (story && story.story && story.story.trim()) {
    slides.push({
      tag: `✦ ${story.era_tag || '歌曲背后'}`,
      text: story.story.trim(),
      mood: story.mood_line ? `— ${story.mood_line}` : '',
    });
  }
  const neteaseComments = Array.isArray(musicState?.comments) ? musicState.comments : [];
  for (const c of neteaseComments) {
    if (!c || !c.text) continue;
    const likeTxt = c.likes >= 10000
      ? `♥ ${(c.likes / 10000).toFixed(1)}w`
      : c.likes > 0
      ? `♥ ${c.likes}`
      : '';
    slides.push({
      tag: `💬 网易云热评 · @${c.user || '云村听友'} ${likeTxt}`.trim(),
      text: `“${c.text}”`,
      mood: story?.mood_line ? `— ${story.mood_line}` : '',
    });
  }
  const aiComments = Array.isArray(story?.comments) ? story.comments : [];
  for (const txt of aiComments) {
    if (!txt) continue;
    slides.push({
      tag: `✦ 乐评拾光 · ${story?.title || ''}`,
      text: `“${txt}”`,
      mood: story?.era_tag ? `— ${story.era_tag}` : '',
    });
  }
  return slides;
}

function renderActiveStorySlide(animate = false) {
  const aside = document.getElementById('musicStoryAside');
  if (!aside || !musicStoryEnabled || storySlides.length === 0) {
    aside?.classList.remove('visible');
    aside?.classList.add('hidden');
    return;
  }
  const sl = storySlides[storySlideIdx % storySlides.length];
  const applyText = () => {
    document.getElementById('msEraTag').textContent = sl.tag || '';
    document.getElementById('msStoryText').textContent = sl.text || '';
    document.getElementById('msMoodLine').textContent = sl.mood || '';
    aside.classList.remove('hidden', 'swapping');
    requestAnimationFrame(() => aside.classList.add('visible'));
  };
  if (animate && aside.classList.contains('visible')) {
    aside.classList.add('swapping');
    setTimeout(applyText, 360);
  } else {
    applyText();
  }
}

function applyStoryVisuals(story) {
  const aside = document.getElementById('musicStoryAside');
  const albumVeil = document.getElementById('musicAlbumVeil');
  const veil = document.getElementById('musicVibeVeil');
  const cvs = document.getElementById('musicVibeCanvas');
  clearInterval(storyCycleTimer);
  storyCycleTimer = 0;

  if (!musicStoryEnabled || !lastMusicState?.active) {
    aside?.classList.remove('visible');
    aside?.classList.add('hidden');
    albumVeil?.classList.remove('visible');
    albumVeil?.classList.add('hidden');
    veil?.classList.remove('visible');
    veil?.classList.add('hidden');
    cvs?.classList.remove('visible');
    cvs?.classList.add('hidden');
    return;
  }

  // Real HD album-art blurred mood backdrop wash (every song gets its own visual soul!)
  const pic = String(lastMusicState?.album_pic || '').trim();
  if (albumVeil) {
    if (pic) {
      if (pic !== lastAlbumPicUrl) {
        lastAlbumPicUrl = pic;
        albumVeil.style.backgroundImage = `url("${pic.replace(/"/g, '\\"')}")`;
      }
      albumVeil.classList.remove('hidden');
      requestAnimationFrame(() => albumVeil.classList.add('visible'));
    } else {
      albumVeil.classList.remove('visible');
      albumVeil.classList.add('hidden');
    }
  }

  const effStory = story || currentSongStory;
  const c1 = effStory?.accent_primary || '#00f5ff';
  const c2 = effStory?.accent_secondary || '#a855f7';
  const imp = Math.max(0.42, Math.min(1, Number(effStory?.impact) || 0.72));

  document.documentElement.style.setProperty('--ms-c1', c1);
  document.documentElement.style.setProperty('--ms-c2', c2);
  document.documentElement.style.setProperty('--ms-veil-1', hexToRgba(c1, 0.12 + imp * 0.14));
  document.documentElement.style.setProperty('--ms-veil-2', hexToRgba(c2, 0.08 + imp * 0.12));
  document.documentElement.style.setProperty('--ms-veil-op', (0.45 + imp * 0.42).toFixed(2));

  storySlides = buildStorySlides(effStory, lastMusicState);
  storySlideIdx = 0;
  renderActiveStorySlide(false);
  if (storySlides.length > 1) {
    storyCycleTimer = setInterval(() => {
      if (!musicStoryEnabled || state.deckPaused || !lastMusicState?.active) return;
      storySlideIdx = (storySlideIdx + 1) % storySlides.length;
      renderActiveStorySlide(true);
    }, 7600);
  }

  if (veil) {
    veil.classList.remove('hidden');
    requestAnimationFrame(() => veil.classList.add('visible'));
  }
  if (cvs && effStory) {
    cvs.classList.remove('hidden');
    cvs.classList.toggle('paused-still', !lastMusicState?.playing);
    requestAnimationFrame(() => cvs.classList.add('visible'));
    const targetW = Math.max(480, Math.round(window.innerWidth * 0.5));
    const targetH = Math.max(270, Math.round(window.innerHeight * 0.5));
    if (cvs.width !== targetW || cvs.height !== targetH) {
      cvs.width = targetW;
      cvs.height = targetH;
    }
    if (vibeLastType !== effStory.vibe || vibeParticles.length === 0) {
      seedVibeParticles(effStory.vibe || 'passion', cvs.width, cvs.height);
    }
  }
  if (lastMusicState?.playing) ensureMusicStageLoop();
}

function applyMusicStoryEnabled(enabled, persist = false) {
  musicStoryEnabled = !!enabled;
  const btn = document.getElementById('btnToggleMusicStory');
  if (btn) {
    btn.classList.toggle('active', musicStoryEnabled);
    btn.title = musicStoryEnabled ? '已开启歌曲背景故事与意境特效（点击关闭）' : '开启歌曲背景故事与意境氛围特效';
  }
  const hubBtn = document.getElementById('btnToggleStoryHub');
  if (hubBtn) {
    hubBtn.textContent = musicStoryEnabled ? '✦ 歌曲故事与意境：开' : '✦ 歌曲故事与意境：关';
  }
  try { localStorage.setItem('imdeck_music_story', musicStoryEnabled ? '1' : '0'); } catch (_) {}
  if (persist) {
    saveSettingsPatch({ music_story_enabled: musicStoryEnabled });
    showToast(musicStoryEnabled ? '✦ 已开启歌曲背景故事与意境氛围冲击力' : '已关闭歌曲背景故事与意境特效');
  }
  if (!musicStoryEnabled) {
    applyStoryVisuals(null);
  } else if (lastMusicState?.active) {
    maybeRequestSongStory(lastMusicState, true);
  }
}

function maybeRequestSongStory(m, force = false) {
  if (!musicStoryEnabled || !m || !m.active || !m.title) {
    if (!m || !m.active) applyStoryVisuals(null);
    return;
  }
  const key = `${m.title}||${m.artist || ''}`.toLowerCase();
  const commentSig = `${(m.comments || []).length}|${m.album_pic || ''}`;
  if (storyCache.has(key)) {
    const cached = storyCache.get(key);
    if (force || currentStoryKey !== key || maybeRequestSongStory._lastMeta !== `${key}|${commentSig}`) {
      maybeRequestSongStory._lastMeta = `${key}|${commentSig}`;
      currentStoryKey = key;
      currentSongStory = cached;
      applyStoryVisuals(cached);
    }
    return;
  }
  // If NetEase album cover or hot comments arrived before DeepSeek finishes, display them right away!
  if ((m.album_pic || (m.comments && m.comments.length > 0)) && maybeRequestSongStory._lastMeta !== `${key}|${commentSig}`) {
    maybeRequestSongStory._lastMeta = `${key}|${commentSig}`;
    applyStoryVisuals(currentSongStory);
  }
  if (!force && storyRequestedKey === key) return;
  storyRequestedKey = key;
  post('fetch_song_story', {
    key,
    title: m.title,
    artist: m.artist || '',
    lyric: m.lyric || m.next_lyric || '',
  });
}

function handleSongStoryReady(key, story) {
  if (!story) return;
  if (storyCache.size >= 40) {
    const oldestKey = storyCache.keys().next().value;
    if (oldestKey !== undefined) storyCache.delete(oldestKey);
  }
  storyCache.set(key, story);
  const curKey = lastMusicState?.active ? `${lastMusicState.title}||${lastMusicState.artist || ''}`.toLowerCase() : '';
  if (key === curKey && musicStoryEnabled) {
    currentStoryKey = key;
    currentSongStory = story;
    applyStoryVisuals(story);
  }
}

function renderVibeImpactFrame(bass, mid, high, pitch, beat, dtScale = 1.0) {
  const cvs = document.getElementById('musicVibeCanvas');
  const story = currentSongStory;
  if (!cvs || !story || cvs.classList.contains('hidden')) return;
  // Half-resolution (0.5x) backing buffer for atmospheric rain/bokeh = 4x less GPU fillrate, silky smooth 60fps!
  const targetW = Math.max(480, Math.round(window.innerWidth * 0.5));
  const targetH = Math.max(270, Math.round(window.innerHeight * 0.5));
  if (cvs.width !== targetW || cvs.height !== targetH) {
    cvs.width = targetW;
    cvs.height = targetH;
    seedVibeParticles(story.vibe || 'dreamy', cvs.width, cvs.height);
  }
  const ctx = cvs.getContext('2d');
  if (!ctx) return;
  const W = cvs.width;
  const H = cvs.height;
  ctx.clearRect(0, 0, W, H);

  const vibe = story.vibe || 'dreamy';
  const imp = Math.max(0.35, Math.min(1, Number(story.impact) || 0.72));
  const c1 = story.accent_primary || '#00f5ff';
  const c2 = story.accent_secondary || '#a855f7';
  const kick = Math.min(1, beat * imp * 1.35 + bass * imp * 0.45);
  vibePhase += (0.018 + pitch * 0.025 + beat * 0.02) * dtScale;

  // Dynamic veil pulse matching impact & beat
  const veil = document.getElementById('musicVibeVeil');
  if (veil) {
    const vOp = Math.min(0.95, (0.36 + imp * 0.34) + kick * 0.28);
    veil.style.opacity = vOp.toFixed(3);
  }

  // Spawn shockwave/ripple ring on strong beats for passion / heartbreak / cyberpunk
  if (beat > (vibe === 'passion' ? 0.34 : 0.46) && vibeRipples.length < 6) {
    vibeRipples.push({
      x: vibe === 'heartbreak' ? (W * (0.2 + Math.random() * 0.6)) : W * 0.5,
      y: vibe === 'heartbreak' ? (H * (0.2 + Math.random() * 0.55)) : H * 0.43,
      r: 24,
      maxR: (vibe === 'passion' ? 520 : 380) * (0.65 + imp * 0.55),
      alpha: (0.18 + imp * 0.26) * (0.6 + beat * 0.6),
      color: Math.random() > 0.5 ? c1 : c2,
    });
  }

  if (vibe === 'passion') {
    // Incandescent rising embers + diagonal energy light-slashes + fierce beat shockwaves
    if (kick > 0.35) {
      ctx.save();
      ctx.globalAlpha = Math.min(0.38, kick * 0.34 * imp);
      const g = ctx.createLinearGradient(0, H, W, 0);
      g.addColorStop(0, 'transparent');
      g.addColorStop(0.45, c1);
      g.addColorStop(0.55, c2);
      g.addColorStop(1, 'transparent');
      ctx.strokeStyle = g;
      ctx.lineWidth = 2 + kick * 8;
      ctx.beginPath();
      const shift = Math.sin(vibePhase * 2.1) * 140;
      ctx.moveTo(W * 0.15 + shift, H * 0.95);
      ctx.lineTo(W * 0.85 + shift, H * 0.05);
      ctx.stroke();
      ctx.restore();
    }
    for (const p of vibeParticles) {
      p.y += p.vy * (1 + kick * 2.2 + imp * 0.7);
      p.x += Math.sin(vibePhase * 2.4 + p.phase) * (0.9 + high * 1.8);
      if (p.y < -20) { p.y = H + 10; p.x = Math.random() * W; }
      const r = p.size * (0.85 + kick * 0.9);
      ctx.fillStyle = hexToRgba(p.warm ? c1 : c2, Math.min(0.85, p.alpha * (0.65 + imp * 0.6 + kick * 0.5)));
      ctx.beginPath();
      ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
      ctx.fill();
    }
  } else if (vibe === 'heartbreak') {
    // Cinematic slanted glistening rain streaks + misty emotional ripples
    ctx.lineCap = 'round';
    for (const p of vibeParticles) {
      const spd = 0.85 + imp * 0.6 + bass * 0.6;
      p.x += p.vx * spd;
      p.y += p.vy * spd;
      if (p.y > H + 30 || p.x < -30) {
        p.x = Math.random() * (W + 180);
        p.y = -20 - Math.random() * 80;
      }
      ctx.strokeStyle = hexToRgba(p.warm ? c1 : c2, p.alpha * (0.48 + imp * 0.42));
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      ctx.moveTo(p.x, p.y);
      ctx.lineTo(p.x - p.vx * 2.1, p.y - p.size);
      ctx.stroke();
    }
  } else if (vibe === 'nostalgia') {
    // Warm floating cinema bokeh orbs + soft drifting vintage light-leak
    const lg = ctx.createRadialGradient(
      W * (0.18 + 0.12 * Math.sin(vibePhase * 0.6)), H * 0.22, 10,
      W * 0.22, H * 0.25, W * 0.45
    );
    lg.addColorStop(0, hexToRgba(c1, 0.14 * imp + bass * 0.08));
    lg.addColorStop(1, 'transparent');
    ctx.fillStyle = lg;
    ctx.fillRect(0, 0, W, H);

    for (const p of vibeParticles) {
      p.y += p.vy * (0.7 + mid * 0.8);
      p.x += Math.sin(vibePhase + p.phase) * 0.35;
      if (p.y < -60) { p.y = H + 50; p.x = Math.random() * W; }
      const r = p.size * (0.9 + bass * 0.22);
      const rg = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, r);
      rg.addColorStop(0, hexToRgba(p.warm ? c1 : c2, p.alpha * 0.45 * imp));
      rg.addColorStop(1, 'transparent');
      ctx.fillStyle = rg;
      ctx.beginPath();
      ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
      ctx.fill();
    }
  } else if (vibe === 'cyberpunk') {
    // Sweeping prism laser beams from upper corners + kinetic beat particles
    ctx.save();
    for (let i = 0; i < 3; i++) {
      const ang = -0.35 + i * 0.38 + Math.sin(vibePhase * (0.8 + i * 0.25)) * 0.22;
      const sx = i % 2 === 0 ? W * 0.12 : W * 0.88;
      const ex = sx + Math.sin(ang) * W * 0.9;
      const ey = H * 1.05;
      const bg = ctx.createLinearGradient(sx, 0, ex, ey);
      bg.addColorStop(0, hexToRgba(i % 2 === 0 ? c1 : c2, (0.14 + kick * 0.22) * imp));
      bg.addColorStop(1, 'transparent');
      ctx.strokeStyle = bg;
      ctx.lineWidth = 28 + kick * 48 * imp;
      ctx.beginPath();
      ctx.moveTo(sx, -20);
      ctx.lineTo(ex, ey);
      ctx.stroke();
    }
    ctx.restore();
    for (const p of vibeParticles) {
      p.x += Math.cos(vibePhase + p.phase) * (1.2 + high * 2.4);
      p.y += Math.sin(vibePhase * 1.4 + p.phase) * (0.9 + beat * 2.2);
      if (p.x < 0) p.x = W; if (p.x > W) p.x = 0;
      if (p.y < 0) p.y = H; if (p.y > H) p.y = 0;
      ctx.fillStyle = hexToRgba(p.warm ? c1 : c2, p.alpha * (0.55 + kick * 0.5));
      ctx.fillRect(p.x, p.y, p.size * 1.4, p.size * 1.4);
    }
  } else {
    // dreamy: delicate twinkling starfield + gossamer moonlight bokeh (no heavy flat ribbon!)
    for (const p of vibeParticles) {
      p.x += p.vx * 0.55;
      p.y += p.vy * 0.55;
      if (p.x < 0) p.x = W; if (p.x > W) p.x = 0;
      if (p.y < 0) p.y = H; if (p.y > H) p.y = 0;
      const tw = 0.35 + 0.65 * Math.sin(vibePhase * 2.2 + p.phase);
      const r = p.size * (0.7 + high * 0.55);
      ctx.fillStyle = hexToRgba(p.warm ? c1 : c2, p.alpha * tw * (0.55 + imp * 0.38));
      ctx.beginPath();
      ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
      ctx.fill();
      if (r > 2.4 && tw > 0.78) {
        ctx.strokeStyle = hexToRgba(p.warm ? c1 : c2, p.alpha * tw * 0.45);
        ctx.lineWidth = 0.8;
        ctx.beginPath();
        ctx.moveTo(p.x - r * 2.6, p.y); ctx.lineTo(p.x + r * 2.6, p.y);
        ctx.moveTo(p.x, p.y - r * 2.6); ctx.lineTo(p.x, p.y + r * 2.6);
        ctx.stroke();
      }
    }
  }

  // Draw & advance expanding shockwave / mist ripples
  for (let i = vibeRipples.length - 1; i >= 0; i--) {
    const rp = vibeRipples[i];
    rp.r += vibe === 'passion' ? 9.5 : 4.2;
    rp.alpha *= vibe === 'passion' ? 0.94 : 0.965;
    if (rp.r >= rp.maxR || rp.alpha < 0.01) {
      vibeRipples.splice(i, 1);
      continue;
    }
    ctx.strokeStyle = hexToRgba(rp.color, rp.alpha);
    ctx.lineWidth = vibe === 'passion' ? 2.2 : 1.3;
    ctx.beginPath();
    ctx.arc(rp.x, rp.y, rp.r, 0, Math.PI * 2);
    ctx.stroke();
  }
}

// ==================== PER-APP AUDIO SNOWFLAKE MICRO-TREMOR & FROST-FREEZE MUTE FX ====================
state.appAudioMap = new Map();
state.mutedBrowserIds = new Set();
const frostBursts = [];
let dockAudioRafId = 0;
let dockSnowTick = 0;
let lyricCadenceTarget = 0.32;
let lyricCadenceSmooth = 0.32;
const MUSIC_PROC_STEMS = new Set(['qqmusic', 'cloudmusic', 'spotify', 'kugou', 'kuwo', 'applemusic', 'foobar2000', 'musicbee']);

function updateAppAudioStates(sessions) {
  state.appAudioMap = new Map();
  let musicMuted = false;
  let hasMusicSession = false;
  for (const s of (sessions || [])) {
    const k = String(s.process || '').toLowerCase();
    if (!k) continue;
    state.appAudioMap.set(k, s);
    if (MUSIC_PROC_STEMS.has(k)) {
      hasMusicSession = true;
      if (s.muted) musicMuted = true;
    }
  }
  const mBtn = document.getElementById('btnMuteMusicOnly');
  if (mBtn && hasMusicSession) {
    mBtn.classList.toggle('muted', musicMuted);
    mBtn.textContent = musicMuted ? '🔇' : '🔊';
    mBtn.title = musicMuted ? '已单独静音音乐（点击恢复）' : '单独静音音乐（不影响其他软件声音）';
  }
  syncDockAudioBadges();
}

let lastAudiblePillSig = '';
function syncDockAudioBadges(forceRectRefresh = false) {
  let anyActive = false;
  const audibleKeys = [];
  document.querySelectorAll('#runningDock .run-pill[data-proc]').forEach(pill => {
    const proc = (pill.dataset.proc || '').toLowerCase();
    const info = state.appAudioMap?.get(proc);
    const hasChannel = !!info;
    const isMuted = !!(info && info.muted);
    const isAudible = !!(info && info.active && !info.muted);
    pill.classList.toggle('has-audio-channel', hasChannel);
    pill.classList.toggle('has-audio', isAudible);
    pill.classList.toggle('is-muted', isMuted);
    pill.dataset.audioPeak = isAudible ? String(info.peak || 0.25) : '0';
    const btn = pill.querySelector('.run-audio-btn');
    if (btn) {
      if (isMuted) {
        if (btn.textContent !== '🔇') btn.innerHTML = '🔇';
      } else {
        if (!btn.querySelector('i')) btn.innerHTML = '<i></i><i></i><i></i>';
      }
    }
    if (isAudible) {
      anyActive = true;
      audibleKeys.push(`${proc}:${pill.dataset.hwnd || ''}`);
    }
  });

  document.querySelectorAll('#runningDock .run-pill[data-browser-id]').forEach(pill => {
    const bid = Number(pill.dataset.browserId);
    const muted = state.mutedBrowserIds?.has(bid);
    pill.classList.toggle('is-muted', !!muted);
    const btn = pill.querySelector('.run-audio-btn');
    if (btn) {
      if (muted) {
        if (btn.textContent !== '🔇') btn.innerHTML = '🔇';
      } else if (!btn.querySelector('i')) {
        btn.innerHTML = '<i></i><i></i><i></i>';
      }
    }
  });

  const nextAudibleSig = audibleKeys.join('|');
  if (forceRectRefresh || nextAudibleSig !== lastAudiblePillSig) {
    lastAudiblePillSig = nextAudibleSig;
    if (!state.deckPaused) refreshCachedAudioPillRects();
  }
  if ((anyActive || frostBursts.length > 0) && !state.deckPaused) {
    ensureDockAudioFxLoop();
  }
}

let cachedAudioPillRects = [];
let dockLastFrameAt = 0;

function refreshCachedAudioPillRects() {
  const pills = Array.from(document.querySelectorAll('#runningDock .run-pill.has-audio'));
  cachedAudioPillRects = pills.map(pill => {
    const r = pill.getBoundingClientRect();
    return {
      left: r.left,
      top: r.top,
      right: r.right,
      bottom: r.bottom,
      width: r.width,
      height: r.height,
      peak: Math.max(0.15, Math.min(1, Number(pill.dataset.audioPeak) || 0.25)),
    };
  }).filter(r => r.width > 0 && r.height > 0);
}

function drawMiniSnowflake(ctx, x, y, r, rot, alpha, color) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(rot);
  ctx.strokeStyle = color;
  ctx.globalAlpha = alpha;
  ctx.lineWidth = Math.max(0.7, r * 0.26);
  ctx.lineCap = 'round';
  for (let i = 0; i < 3; i++) {
    const a = (i * Math.PI) / 3;
    const dx = Math.cos(a) * r;
    const dy = Math.sin(a) * r;
    ctx.beginPath();
    ctx.moveTo(-dx, -dy);
    ctx.lineTo(dx, dy);
    ctx.stroke();
  }
  ctx.restore();
}

function spawnFrostBurst(cx, cy, isFreezing) {
  const count = 14;
  for (let i = 0; i < count; i++) {
    const ang = (i / count) * Math.PI * 2 + (Math.random() - 0.5) * 0.35;
    const spd = (isFreezing ? 1.8 : 1.4) + Math.random() * 2.4;
    frostBursts.push({
      x: cx + (Math.random() - 0.5) * 18,
      y: cy + (Math.random() - 0.5) * 8,
      vx: Math.cos(ang) * spd,
      vy: Math.sin(ang) * spd - 0.35,
      r: 2.2 + Math.random() * 2.8,
      rot: Math.random() * Math.PI,
      vrot: (Math.random() - 0.5) * 0.16,
      life: 1.0,
      color: isFreezing ? '#bae6fd' : '#67e8f9',
    });
  }
  ensureDockAudioFxLoop();
}

function stepDockAudioFx(nowPerf) {
  dockAudioRafId = 0;
  const cvs = document.getElementById('dockAudioCanvas');
  if (!cvs || state.deckPaused) return;
  if (cachedAudioPillRects.length === 0 && frostBursts.length === 0) {
    const ctx = cvs.getContext('2d');
    ctx && ctx.clearRect(0, 0, cvs.width, cvs.height);
    return;
  }
  // Smooth 40 FPS cap + zero getBoundingClientRect() layout thrashing inside RAF!
  const ts = nowPerf || performance.now();
  if (dockLastFrameAt && (ts - dockLastFrameAt) < 24.0) {
    dockAudioRafId = requestAnimationFrame(stepDockAudioFx);
    return;
  }
  const dtNorm = dockLastFrameAt ? Math.min(2.0, Math.max(0.5, (ts - dockLastFrameAt) / 25.0)) : 1.0;
  dockLastFrameAt = ts;

  if (cvs.width !== window.innerWidth || cvs.height !== window.innerHeight) {
    cvs.width = window.innerWidth;
    cvs.height = window.innerHeight;
    refreshCachedAudioPillRects();
  }
  const ctx = cvs.getContext('2d');
  if (!ctx) return;
  ctx.clearRect(0, 0, cvs.width, cvs.height);
  // Gracefully pace snowflake drift & tremor to the current song's real lyric singing speed!
  lyricCadenceSmooth += (lyricCadenceTarget - lyricCadenceSmooth) * 0.06;
  const paceStep = (0.015 + lyricCadenceSmooth * 0.030) * dtNorm;
  dockSnowTick += paceStep;

  // Delicate trembling snowflakes orbiting tightly around ONLY active sounding pills (subtle, zero reflow!)
  for (let pIdx = 0; pIdx < cachedAudioPillRects.length; pIdx++) {
    const r = cachedAudioPillRects[pIdx];
    const peak = r.peak;
    const flakes = 7;
    for (let i = 0; i < flakes; i++) {
      const seed = pIdx * 19 + i * 2.37;
      const t = (i / flakes) + dockSnowTick * 0.016;
      const frac = t % 1;
      // Distribute neatly along pill perimeter with gentle lyric-paced tremor
      const perim = 2 * (r.width + r.height);
      let d = frac * perim;
      let px = r.left, py = r.top, nx = 0, ny = -1;
      if (d < r.width) { px = r.left + d; py = r.top; nx = 0; ny = -1; }
      else if (d < r.width + r.height) { px = r.right; py = r.top + (d - r.width); nx = 1; ny = 0; }
      else if (d < 2 * r.width + r.height) { px = r.right - (d - r.width - r.height); py = r.bottom; nx = 0; ny = 1; }
      else { px = r.left; py = r.bottom - (d - 2 * r.width - r.height); nx = -1; ny = 0; }

      const tremor = Math.sin(dockSnowTick * 2.2 + seed) * (0.9 + peak * 2.0);
      const lift = 3.2 + Math.abs(Math.cos(dockSnowTick * 1.25 + seed)) * (2.6 + peak * 3.0);
      const fx = px + nx * lift + Math.cos(dockSnowTick * 1.8 + seed) * tremor * 0.55;
      const fy = py + ny * lift + Math.sin(dockSnowTick * 2.0 + seed) * tremor * 0.55;
      const alpha = 0.20 + 0.34 * (0.5 + 0.5 * Math.sin(dockSnowTick * 1.6 + seed)) * (0.65 + peak * 0.45);
      const rad = 1.6 + (i % 3) * 0.6 + peak * 0.65;
      drawMiniSnowflake(ctx, fx, fy, rad, dockSnowTick * 0.42 + seed, alpha, '#e0f2fe');
    }
  }

  // Frost-freeze / thaw crystal bursts on mute toggle
  for (let i = frostBursts.length - 1; i >= 0; i--) {
    const b = frostBursts[i];
    b.x += b.vx;
    b.y += b.vy;
    b.vx *= 0.93;
    b.vy *= 0.93;
    b.rot += b.vrot;
    b.life -= 0.036;
    if (b.life <= 0) {
      frostBursts.splice(i, 1);
      continue;
    }
    drawMiniSnowflake(ctx, b.x, b.y, b.r * (0.6 + b.life * 0.5), b.rot, b.life * 0.85, b.color);
  }

  dockAudioRafId = requestAnimationFrame(stepDockAudioFx);
}

function ensureDockAudioFxLoop() {
  if (!dockAudioRafId && !state.deckPaused) {
    dockAudioRafId = requestAnimationFrame(stepDockAudioFx);
  }
}

document.getElementById('btnToggleMusicStory')?.addEventListener('click', (e) => {
  e.stopPropagation();
  applyMusicStoryEnabled(!musicStoryEnabled, true);
});
document.getElementById('btnToggleStoryHub')?.addEventListener('click', () => {
  applyMusicStoryEnabled(!musicStoryEnabled, true);
});
document.getElementById('btnToggleIncognitoHub')?.addEventListener('click', () => {
  const next = !state.config?.settings?.browser_incognito_mode;
  saveSettingsPatch({ browser_incognito_mode: next });
  showToast(next ? '🕶 已开启全局无痕浏览（主舱与赛博斯打开的网页全部不留痕）' : '已关闭全局无痕浏览，恢复正常浏览');
});
document.getElementById('btnToggleElevatedMode')?.addEventListener('click', () => {
  const nextEnable = !state.isElevated;
  post('toggle_elevated_autostart', { enable: nextEnable });
});
document.getElementById('btnOpenIncognitoNow')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  post('open_web', { item_id: 'builtin-browser', url: 'https://www.bing.com/', incognito: true });
});
document.getElementById('btnMuteMusicOnly')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const btn = e.currentTarget;
  const r = btn.getBoundingClientRect();
  spawnFrostBurst(r.left + r.width / 2, r.top + r.height / 2, !btn.classList.contains('muted'));
  post('toggle_app_mute', { process_name: '__music__', label: '音乐播放器' });
});

// Mouse wheel over bottom-right Music Bar = instant 1ms WASAPI volume control!
let musicVolWheelAt = 0;
function showMusicVolumeHud(pct) {
  const pop = document.getElementById('mfVolPop');
  if (!pop) return;
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  document.getElementById('mfVolPct').textContent = `${clamped}%`;
  document.getElementById('mfVolFill').style.width = `${clamped}%`;
  document.getElementById('mfVolIcon').textContent = clamped === 0 ? '🔇' : clamped < 35 ? '🔉' : '🔊';
  pop.classList.add('show');
  clearTimeout(showMusicVolumeHud._t);
  showMusicVolumeHud._t = setTimeout(() => pop.classList.remove('show'), 1500);
}
document.getElementById('musicFloatHud')?.addEventListener('wheel', (e) => {
  e.preventDefault();
  e.stopPropagation();
  const now = performance.now();
  if (now - musicVolWheelAt < 45) return;
  musicVolWheelAt = now;
  const delta = e.deltaY < 0 ? 5 : -5;
  post('adjust_volume', { delta });
}, { passive: false });

applyMusicStoryEnabled(musicStoryEnabled, false);

document.getElementById('btnToggleMusicCenter')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const next = getMusicStageMode() === 'center' ? 'corner' : 'center';
  applyMusicStageMode(next, true);
});
document.getElementById('btnRefreshMusic')?.addEventListener('click', () => {
  closeSettings();
  post('refresh_music');
});
document.getElementById('mfCornerLyrics')?.addEventListener('click', () => {
  applyMusicStageMode('center', true);
});
// Apply saved preference immediately on page boot
applyMusicStageMode(localStorage.getItem('imdeck_music_mode') || 'center', false);

document.getElementById('mfMeta')?.addEventListener('click', () => {
  if (interstellar.isLocked()) return;
  post('ai_execute_plan', {
    steps: [{ tool: 'desktop_control', args: { action: 'focus_window', value: 'QQ音乐' }, label: '打开音乐播放器' }],
    task_title: '切回音乐播放器',
    already_spoke: true,
  });
});

// ==================== BUILT-IN LIVE WALLPAPER ENGINE + 3-SLOT WARM DESKTOP VIDEO POOL ====================
state.wallpapers = [];
state.wpFilter = 'all';
const MAX_WP_VIDEO_POOL = 3;
let wpVideoPoolLruTick = 0;

function getWpVideoPool() {
  return Array.from(document.querySelectorAll('.backdrop-layer .bg-media-video'));
}

function acquireWarmWpVideoSlot(url, muted) {
  const layer = document.querySelector('.backdrop-layer');
  let pool = getWpVideoPool();
  let target = pool.find((v) => v.dataset.wpUrl === url);
  if (!target) {
    if (pool.length < MAX_WP_VIDEO_POOL && layer) {
      target = document.createElement('video');
      target.className = 'bg-media-video';
      target.muted = true;
      target.loop = true;
      target.playsInline = true;
      target.preload = 'metadata';
      const anchor = document.getElementById('bgMediaWeb') || layer.querySelector('.bg-vignette');
      layer.insertBefore(target, anchor || null);
      pool.push(target);
    } else {
      // Reuse the least-recently-used inactive slot
      const candidates = pool.filter((v) => !v.classList.contains('visible'));
      const pickPool = candidates.length > 0 ? candidates : pool;
      pickPool.sort((a, b) => (Number(a.dataset.lru || 0) - Number(b.dataset.lru || 0)));
      target = pickPool[0];
    }
  }
  target.dataset.lru = String(++wpVideoPoolLruTick);

  // Deactivate & pause every other slot while transferring id="bgMediaVideo" to the active slot!
  for (const v of pool) {
    if (v !== target) {
      clearTimeout(v._wpStallWatchdog);
      clearTimeout(v._wpErrRetryTimer);
      v.classList.remove('visible');
      v.pause();
      if (v.id === 'bgMediaVideo') v.removeAttribute('id');
    }
  }
  target.id = 'bgMediaVideo';
  target.muted = muted;
  // Upgrade activated slot from standby 'metadata' to 'auto' so high-bitrate MP4s
  // (e.g. 250MB / 50Mbps Workshop wallpapers) stream & decode frames cleanly.
  target.preload = 'auto';

  const hasDecodedFrame = target.readyState >= 2 && (target.videoWidth > 0 || target.currentTime > 0);
  // Only tear down & call load() when src changed, errored, or has zero metadata (readyState === 0).
  // If standby already parsed metadata (readyState === 1), upgrading preload='auto' + play() reuses
  // the existing pipeline without resetting readyState back to 0 (eliminates 1-3s cold-switch stall!).
  const needsReload = target.dataset.wpUrl !== url
    || !target.getAttribute('src')
    || Boolean(target.error)
    || target.networkState === 3
    || (target.readyState === 0 && target.networkState !== 2);

  if (needsReload) {
    clearTimeout(target._wpStallWatchdog);
    clearTimeout(target._wpErrRetryTimer);
    target.dataset.wpUrl = url;
    target.dataset.wpErrRetries = '0';
    target._lastHealLoadAt = performance.now();
    state.wpSwitchYieldUntil = performance.now() + 260;
    target.preload = 'auto';
    target.src = url;
    target.load();
  } else {
    state.wpSwitchYieldUntil = performance.now() + 90;
  }
  const revealWhenReady = () => {
    if (target.id !== 'bgMediaVideo') return;
    if (target.readyState < 2 || (target.videoWidth === 0 && target.currentTime === 0)) return;
    clearTimeout(target._wpStallWatchdog);
    clearTimeout(target._wpErrRetryTimer);
    target.dataset.wpErrRetries = '0';
    target.classList.add('visible');
    document.getElementById('bgMediaImg')?.classList.remove('visible');
    if (!state.deckPaused && !state.wpVideoHardPaused) {
      target.play().catch(() => {});
      setTimeout(() => sampleWallpaperClockPalette(), 220);
    }
  };
  target.onloadeddata = revealWhenReady;
  target.oncanplay = revealWhenReady;
  target.onplaying = () => {
    if (target.id === 'bgMediaVideo') {
      clearTimeout(target._wpStallWatchdog);
      clearTimeout(target._wpErrRetryTimer);
      target.dataset.wpErrRetries = '0';
      target.classList.add('visible');
      document.getElementById('bgMediaImg')?.classList.remove('visible');
    }
  };
  target.onerror = () => {
    if (target.id !== 'bgMediaVideo' || state.deckPaused || state.wpVideoHardPaused) return;
    const retries = Number(target.dataset.wpErrRetries || 0);
    if (retries >= 2) return;
    target.dataset.wpErrRetries = String(retries + 1);
    clearTimeout(target._wpErrRetryTimer);
    target._wpErrRetryTimer = setTimeout(() => {
      if (target.id === 'bgMediaVideo' && !state.deckPaused && !state.wpVideoHardPaused) {
        try {
          target._lastHealLoadAt = performance.now();
          target.preload = 'auto';
          target.load();
          target.play().catch(() => {});
        } catch (_) {}
      }
    }, 900);
  };
  return target;
}

let prewarmDeskTimer = 0;
function schedulePrewarmDesktopVideos() {
  clearTimeout(prewarmDeskTimer);
  prewarmDeskTimer = setTimeout(() => {
    if (state.deckPaused || !state.config?.settings || !state.mediaBase) return;
    const desks = (state.config.settings.desktop_spaces || []).slice(0, MAX_WP_VIDEO_POOL);
    const layer = document.querySelector('.backdrop-layer');
    if (!layer) return;
    for (const d of desks) {
      const p = d.wallpaper_path;
      const k = d.wallpaper_kind || (p && /\.(mp4|webm|mov)$/i.test(p) ? 'video' : '');
      if (!p || k !== 'video') continue;
      const url = mediaUrl(p);
      let pool = getWpVideoPool();
      if (pool.some((v) => v.dataset.wpUrl === url)) continue;
      if (pool.length < MAX_WP_VIDEO_POOL) {
        const standby = document.createElement('video');
        standby.className = 'bg-media-video';
        standby.muted = true;
        standby.loop = true;
        standby.playsInline = true;
        // Keep inactive desktops on lightweight 'metadata' preload so 3 simultaneous 2K/4K streams
        // never starve disk I/O or trigger Chromium hardware-decoder eviction; active slot upgrades to 'auto'.
        standby.preload = 'metadata';
        standby.dataset.wpUrl = url;
        standby.dataset.lru = String(++wpVideoPoolLruTick);
        standby.src = url;
        const anchor = document.getElementById('bgMediaWeb') || layer.querySelector('.bg-vignette');
        layer.insertBefore(standby, anchor || null);
      }
    }
  }, 650);
}

function applyGlobalWallpaperBackdrop(absPath, kind, previewFallbackPath = '') {
  const bgImg = document.getElementById('bgMediaImg');
  const bgWeb = document.getElementById('bgMediaWeb');
  const muted = state.config?.settings?.global_wallpaper_muted !== false;
  const effKind = kind || (/\.(mp4|webm|mov)$/i.test(absPath) ? 'video' : /\.html?$/i.test(absPath) ? 'web' : 'image');
  state._appliedWpSig = `${kind || ''}|${absPath || ''}`;
  const effPreview = previewFallbackPath || resolveEffectiveWallpaper().previewPath || '';

  if (effKind === 'video') {
    if (bgWeb) { bgWeb.classList.remove('visible'); bgWeb.classList.add('hidden'); bgWeb.removeAttribute('src'); }
    const url = mediaUrl(absPath);
    if (!state.deckPaused) state.wpVideoHardPaused = false;
    const bgVid = acquireWarmWpVideoSlot(url, muted);
    const hasDecodedFrame = bgVid.readyState >= 2 && (bgVid.videoWidth > 0 || bgVid.currentTime > 0);
    if (hasDecodedFrame) {
      bgVid.classList.add('visible');
      bgImg.classList.remove('visible');
    } else {
      // Keep undecoded video hidden behind instant poster until first frame is ready (zero black flash!)
      bgVid.classList.remove('visible');
      if (effPreview) {
        const posterUrl = mediaUrl(effPreview);
        if (bgImg.getAttribute('src') !== posterUrl) bgImg.src = posterUrl;
        bgImg.classList.add('visible');
      }
    }
    const lockVidOn = interstellar.isLocked() && document.getElementById('interstellarLockVideo')?.classList.contains('visible');
    if (!state.wpVideoHardPaused && !lockVidOn) {
      bgVid.play().catch(() => {
        if (bgVid.readyState < 2 && !bgVid.error) {
          bgVid.addEventListener('canplay', () => {
            if (bgVid.id === 'bgMediaVideo' && !state.wpVideoHardPaused) {
              bgVid.classList.add('visible');
              bgImg.classList.remove('visible');
              bgVid.play().catch(() => {});
            }
          }, { once: true });
        }
      });
      if (!hasDecodedFrame) {
        clearTimeout(bgVid._wpStallWatchdog);
        bgVid._wpStallWatchdog = setTimeout(() => {
          const stillActive = bgVid.id === 'bgMediaVideo' && !state.wpVideoHardPaused && !state.deckPaused;
          const stillUnready = bgVid.readyState < 2 || (bgVid.videoWidth === 0 && bgVid.currentTime === 0);
          // NEVER abort an in-flight download (networkState === 2 without error); only recover genuinely stalled/errored slots!
          if (stillActive && stillUnready && (bgVid.networkState !== 2 || Boolean(bgVid.error))) {
            try {
              bgVid._lastHealLoadAt = performance.now();
              bgVid.preload = 'auto';
              bgVid.load();
              bgVid.play().catch(() => {});
            } catch (_) {}
          }
        }, 3500);
      }
    }
  } else if (effKind === 'web') {
    bgImg.classList.remove('visible');
    getWpVideoPool().forEach((v) => { v.pause(); v.classList.remove('visible'); });
    if (bgWeb) {
      const url = mediaUrl(absPath);
      if (bgWeb.src !== url) bgWeb.src = url;
      bgWeb.classList.remove('hidden');
      requestAnimationFrame(() => bgWeb.classList.add('visible'));
    }
  } else {
    getWpVideoPool().forEach((v) => { v.pause(); v.classList.remove('visible'); });
    if (bgWeb) { bgWeb.classList.remove('visible'); bgWeb.classList.add('hidden'); bgWeb.removeAttribute('src'); }
    bgImg.src = mediaUrl(absPath);
    bgImg.classList.add('visible');
  }
}

function syncWallpaperMuteBtn() {
  const muted = state.config?.settings?.global_wallpaper_muted !== false;
  const btn = document.getElementById('btnToggleWpMute');
  if (btn) btn.textContent = muted ? '🔇 壁纸声音：静音' : '🔊 壁纸声音：开启';
}

function getActiveWpTarget() {
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const modes = s.mode_profiles || [];
  if (!state.wpTarget) {
    state.wpTarget = { kind: 'desktop', id: s.active_desktop_id || desks[0]?.id || '' };
  }
  if (state.wpTarget.kind === 'desktop' && !desks.some(d => d.id === state.wpTarget.id)) {
    state.wpTarget = { kind: 'global', id: '' };
  }
  if (state.wpTarget.kind === 'mode' && !modes.some(m => m.id === state.wpTarget.id)) {
    state.wpTarget = { kind: 'global', id: '' };
  }
  return state.wpTarget;
}

function getWpTargetPath() {
  const s = state.config?.settings || {};
  const t = getActiveWpTarget();
  if (t.kind === 'desktop') {
    return (s.desktop_spaces || []).find(d => d.id === t.id)?.wallpaper_path || '';
  }
  if (t.kind === 'mode') {
    return (s.mode_profiles || []).find(m => m.id === t.id)?.wallpaper_path || '';
  }
  return s.global_wallpaper_path || '';
}

function applyWallpaperToTarget(mediaPath, kind, previewPath, title) {
  const s = state.config?.settings || {};
  const t = getActiveWpTarget();
  if (t.kind === 'desktop') {
    const desk = (s.desktop_spaces || []).find(d => d.id === t.id);
    if (desk) {
      post('update_desktop', {
        desktop: { ...desk, wallpaper_path: mediaPath, wallpaper_kind: kind, wallpaper_preview_path: previewPath || null },
      });
      showToast(mediaPath ? `🖼️ 已为「${desk.name}」设置独立壁纸：${title}` : `↺ 已恢复「${desk.name}」跟随默认壁纸`);
      return;
    }
  }
  if (t.kind === 'mode') {
    const prof = (s.mode_profiles || []).find(m => m.id === t.id);
    if (prof) {
      post('update_mode_profile', {
        profile: { ...prof, wallpaper_path: mediaPath, wallpaper_kind: kind, wallpaper_preview_path: previewPath || null },
      });
      showToast(mediaPath ? `🖼️ 已为「${prof.name}」设置专属壁纸：${title}` : `↺ 已清除「${prof.name}」专属壁纸`);
      return;
    }
  }
  saveSettingsPatch({ global_wallpaper_path: mediaPath, global_wallpaper_kind: kind });
  showToast(mediaPath ? `🖼️ 已设为全局内置壁纸：${title}` : '已恢复随卡片切换动态背景');
}

function renderWallpaperTargetBar() {
  const bar = document.getElementById('wpTargetBar');
  if (!bar) return;
  const s = state.config?.settings || {};
  const desks = s.desktop_spaces || [];
  const modes = (s.mode_profiles || []).filter(m => m.id !== 'all');
  const cur = getActiveWpTarget();
  const isSel = (k, id) => cur.kind === k && cur.id === id;
  bar.innerHTML = [
    `<span class="wp-target-label">应用到：</span>`,
    `<button class="mode-pill ${isSel('global', '') ? 'active' : ''}" data-wpt="global|">🌐 全局默认</button>`,
    ...desks.map((d, i) => `<button class="mode-pill ${isSel('desktop', d.id) ? 'active' : ''}" data-wpt="desktop|${escapeHtml(d.id)}">${escapeHtml(d.icon || '🖥️')} ${escapeHtml(d.name)}${i < 3 ? ` (Alt+${i + 1})` : ''}${d.wallpaper_path ? ' ·✓' : ''}</button>`),
    ...modes.map(m => `<button class="mode-pill ${isSel('mode', m.id) ? 'active' : ''}" data-wpt="mode|${escapeHtml(m.id)}">${escapeHtml(m.icon)} ${escapeHtml(m.name)}${m.wallpaper_path ? ' ·✓' : ''}</button>`),
  ].join('');
}

document.getElementById('wpTargetBar')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-wpt]');
  if (!btn) return;
  const [kind, id] = btn.dataset.wpt.split('|');
  state.wpTarget = { kind, id: id || '' };
  if (kind === 'desktop' && id && id !== state.config?.settings?.active_desktop_id) {
    post('switch_desktop', { id });
  }
  renderWallpaperTargetBar();
  renderWallpaperLibrary();
});

function renderWallpaperLibrary() {
  const grid = document.getElementById('wpGrid');
  if (!grid) return;
  syncWallpaperMuteBtn();
  renderWallpaperTargetBar();
  const activePath = getWpTargetPath();
  const kindRank = { video: 0, image: 1, web: 2, scene: 3 };
  const list = (state.wallpapers || [])
    .filter(w => state.wpFilter === 'all' || w.kind === state.wpFilter)
    .sort((a, b) => (kindRank[a.kind] ?? 9) - (kindRank[b.kind] ?? 9));
  if (list.length === 0) {
    grid.innerHTML = `<div style="color:var(--muted);padding:20px;grid-column:1/-1;text-align:center;">该分类下暂无壁纸，可点右上角「+ 选本地视频 / 图片」直接导入任意 4K MP4 动态壁纸</div>`;
    return;
  }
  grid.innerHTML = list.map(w => {
    const isNative = w.kind === 'video' || w.kind === 'web' || w.kind === 'image';
    const matchPath = w.kind === 'scene' ? w.project_json_path : w.media_path;
    const isActive = activePath && activePath.toLowerCase() === String(matchPath || '').toLowerCase();
    const badge = w.kind === 'video' ? '🎬 视频 · 内置' : w.kind === 'web' ? '🌐 网页 · 内置' : w.kind === 'image' ? '🖼 图片 · 内置' : '✨ 场景 · WE';
    return `
      <div class="wp-card ${isActive ? 'active' : ''}" data-wp-id="${escapeHtml(w.id)}">
        ${w.preview_path ? `<img class="wp-thumb" src="${escapeHtml(mediaUrl(w.preview_path))}" alt="" loading="lazy" />` : `<div class="wp-thumb"></div>`}
        <span class="wp-badge ${isNative ? 'native' : ''}">${badge}</span>
        <div class="wp-meta">${escapeHtml(w.title)}</div>
      </div>
    `;
  }).join('');
}

document.getElementById('wpFilterRow')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-wpf]');
  if (!b) return;
  state.wpFilterTouched = true;
  state.wpFilter = b.dataset.wpf;
  document.querySelectorAll('#wpFilterRow [data-wpf]').forEach(x => x.classList.toggle('active', x === b));
  renderWallpaperLibrary();
});
document.getElementById('wpGrid')?.addEventListener('click', (e) => {
  const card = e.target.closest('[data-wp-id]');
  if (!card) return;
  const wp = (state.wallpapers || []).find(x => x.id === card.dataset.wpId);
  if (!wp) return;
  if (wp.kind === 'scene') {
    applyWallpaperToTarget(wp.project_json_path, 'scene', wp.preview_path, wp.title);
    post('apply_we_scene', { project_json: wp.project_json_path, title: wp.title });
    showToast(`✨ 已联动 WE 场景（内置预览为缩略图较糊，想要 4K 原画超清请选「🎬 视频壁纸」或本地 4K 图片）`);
  } else {
    applyWallpaperToTarget(wp.media_path, wp.kind, wp.preview_path || (wp.kind === 'image' ? wp.media_path : null), wp.title);
  }
  renderWallpaperLibrary();
});
document.getElementById('btnPickLocalWallpaper')?.addEventListener('click', () => {
  post('pick_file', { field: 'globalWallpaper', kind: 'media' });
});
document.getElementById('btnToggleWpMute')?.addEventListener('click', () => {
  const cur = state.config?.settings?.global_wallpaper_muted !== false;
  saveSettingsPatch({ global_wallpaper_muted: !cur });
  const bgVid = document.getElementById('bgMediaVideo');
  if (bgVid) bgVid.muted = !cur;
  syncWallpaperMuteBtn();
});
document.getElementById('btnClearGlobalWp')?.addEventListener('click', () => {
  applyWallpaperToTarget(null, '', null, '');
  renderWallpaperLibrary();
});

// ==================== ZERO-LAG ADAPTIVE UI SCALING (4K 160Hz <-> 1080p 300Hz) & AUDIO OUTPUT PILLS ====================
state.audioDevices = [];

let currentAppliedZoom = 1.0;

function computeEffectiveUiScale() {
  const pref = String(state.config?.settings?.ui_scale || localStorage.getItem('imdeck_ui_scale') || 'auto');
  if (pref !== 'auto') {
    const num = parseFloat(pref);
    if (!Number.isNaN(num) && num >= 0.65 && num <= 1.2) return num;
  }
  // Recover true unzoomed CSS viewport so changing zoom NEVER oscillates on resize!
  const rawW = Math.round(window.innerWidth * currentAppliedZoom);
  const rawH = Math.round(window.innerHeight * currentAppliedZoom);
  if (rawH <= 760 || rawW <= 1340) return 0.78;
  if (rawH <= 880 || rawW <= 1520) return 0.86;
  return 1.0;
}

function syncUiScaleButtons() {
  const pref = String(state.config?.settings?.ui_scale || 'auto');
  document.querySelectorAll('#uiScaleRow [data-scale]').forEach(b => {
    b.classList.toggle('active', b.dataset.scale === pref);
  });
}

function applyResponsiveUiScale() {
  const z = computeEffectiveUiScale();
  if (Math.abs(z - currentAppliedZoom) > 0.005) {
    currentAppliedZoom = z;
    document.documentElement.style.zoom = z === 1 ? '' : String(z);
  }
  syncUiScaleButtons();
  requestAnimationFrame(() => {
    ensureShatterCanvasReady();
    deck.layoutFrame();
  });
}

window.__onDisplayChanged = () => {
  setTimeout(applyResponsiveUiScale, 60);
};

document.getElementById('uiScaleRow')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-scale]');
  if (!b) return;
  const sc = b.dataset.scale;
  try { localStorage.setItem('imdeck_ui_scale', sc); } catch (_) {}
  saveSettingsPatch({ ui_scale: sc });
  applyResponsiveUiScale();
  showToast(sc === 'auto' ? '已开启分辨率自适应缩放（0ms 零延迟）' : `界面缩放已设为 ${Math.round(parseFloat(sc) * 100)}%`);
});

document.getElementById('sysDpiRow')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-dpi]');
  if (!b) return;
  const pct = Number(b.dataset.dpi);
  if (!pct) return;
  document.querySelectorAll('#sysDpiRow [data-dpi]').forEach(x => x.classList.toggle('active', x === b));
  post('set_system_dpi', { percent: pct });
});

function audioDeviceIcon(kind) {
  if (kind === 'headphone') return '🎧';
  if (kind === 'speaker') return '🔊';
  if (kind === 'laptop') return '💻';
  if (kind === 'monitor') return '🖥️';
  return '🔈';
}

function renderAudioDeviceStrip() {
  const box = document.getElementById('audioOutStrip');
  if (!box) return;
  const devs = state.audioDevices || [];
  if (devs.length === 0) {
    box.innerHTML = `<span style="font-size:12px;color:var(--muted);">正在读取本机声音输出设备...</span>`;
    return;
  }
  box.innerHTML = devs.map(d => {
    const shortName = d.name.replace(/\s*\(High Definition Audio Device\)/i, ' (本机)').replace(/\s*\(NVIDIA High Definition Audio\)/i, ' (显示器)');
    return `<button class="mode-pill ${d.is_default ? 'active' : ''}" data-audio-id="${escapeHtml(d.id)}" title="${escapeHtml(d.name)}">${audioDeviceIcon(d.short_kind)} ${escapeHtml(shortName)}</button>`;
  }).join('');
}

document.getElementById('audioOutStrip')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-audio-id]');
  if (!btn) return;
  post('switch_audio_device', { target: btn.dataset.audioId });
});

function runJsMemoryHygiene() {
  // Keep in-memory JS caches strictly bounded so 24/7 uptime stays flat & silky!
  while (storyCache.size > 25) {
    const k = storyCache.keys().next().value;
    if (k === undefined) break;
    storyCache.delete(k);
  }
  while (windowWhisperCache.size > 40) {
    const k = windowWhisperCache.keys().next().value;
    if (k === undefined) break;
    windowWhisperCache.delete(k);
  }
  if (windowWhisperRequested.size > 80) windowWhisperRequested.clear();
  const alive = new Set((state.runningWindows || []).map(w => w.hwnd));
  for (const k of dockStableOrder.keys()) {
    if (!alive.has(k)) dockStableOrder.delete(k);
  }
  // Release idle hidden background <video> GPU buffers ONLY for slots not configured on active desktop_spaces
  const configuredDeskUrls = new Set(
    (state.config?.settings?.desktop_spaces || [])
      .map((d) => (d.wallpaper_path ? mediaUrl(d.wallpaper_path) : ''))
      .filter(Boolean)
  );
  getWpVideoPool().forEach((v) => {
    if (!v.classList.contains('visible') && v.getAttribute('src') && !configuredDeskUrls.has(v.dataset.wpUrl || '')) {
      try { v.pause(); v.removeAttribute('src'); v.dataset.wpUrl = ''; v.load(); } catch (_) {}
    }
  });
}

function renderSystemDiagnostics(d) {
  const pillsEl = document.getElementById('diagEnvPills');
  const sumEl = document.getElementById('diagStorageSummary');
  if (!pillsEl || !sumEl) return;
  const pill = (ok, label, tip = '') => {
    const bg = ok ? 'rgba(16,185,129,0.16)' : 'rgba(251,191,36,0.16)';
    const bd = ok ? 'rgba(52,211,153,0.45)' : 'rgba(251,191,36,0.48)';
    const fg = ok ? '#a7f3d0' : '#fde68a';
    return `<span title="${escapeHtml(tip)}" style="display:inline-flex;align-items:center;gap:5px;padding:4px 10px;border-radius:99px;background:${bg};border:1px solid ${bd};color:${fg};font-weight:600;">${ok ? '✓' : '!'} ${escapeHtml(label)}</span>`;
  };
  const py = d.python || {};
  const pkgs = d.packages || {};
  const model = d.sensevoice_model || {};
  const st = d.storage || {};
  const mem = d.memory || {};
  const miss = Array.isArray(pkgs.missing) && pkgs.missing.length ? `缺少: ${pkgs.missing.join(', ')}` : '依赖齐全';
  pillsEl.innerHTML = [
    pill(!!py.ok, py.ok ? `Python ${py.version || '就绪'}` : '未检测到 Python', py.path || '运行「一键安装依赖.bat」'),
    pill(!!pkgs.ok, pkgs.ok ? '语音/TTS 依赖齐全' : `缺依赖 (${(pkgs.missing || []).length})`, miss),
    pill(!!model.ok, model.ok ? `离线语音模型 (${model.size_mb || 0} MB)` : '未找到 SenseVoice 模型'),
    pill(!!d.scripts_ok, d.scripts_ok ? '后台脚本就绪' : '缺少伴随脚本'),
    pill(!!d.api_key_ok, d.api_key_ok ? 'AI 接口密钥已配置' : '未配 AI 密钥（本地指令仍可用）'),
    pill(true, `内存守护：每 ${mem.auto_trim_mins || 15} 分钟自动瘦身`, '自动释放 WebView2 空闲内存、进全屏游戏瞬间释放，每 30 分钟清理过期磁盘缓存'),
  ].join('');
  const memLine = typeof mem.total_mb === 'number'
    ? `实时内存占用 <b style="color:#fff;">${mem.total_mb} MB</b>（含主舱 + ${Math.max(0, (mem.proc_count || 1) - 1)} 个 WebView2/语音子进程；每 15 分钟自动瘦身，进全屏游戏瞬间释放）。<br/>`
    : '';
  sumEl.innerHTML = `${memLine}本机磁盘缓存 <b style="color:#fff;">${st.total_mb ?? 0} MB</b>（内置网页 ${st.web_profile_mb ?? 0} MB · 主舱内核 ${st.home_profile_mb ?? 0} MB · 语音与素材 ${st.assets_mb ?? 0} MB · TTS 临时文件 ${st.tts_cache_files ?? 0} 个）。每 30 分钟自动清理过期缓存且保留全部网页登录态。`;
}

document.getElementById('btnRefreshDiag')?.addEventListener('click', () => {
  const sumEl = document.getElementById('diagStorageSummary');
  if (sumEl) sumEl.textContent = '正在刷新体检、内存与缓存统计...';
  post('get_system_diagnostics');
});
document.getElementById('btnReloadHomeUi')?.addEventListener('click', () => {
  toggleSettingsDrawer(false);
  post('reload_home_ui');
});
document.getElementById('btnCleanCaches')?.addEventListener('click', () => {
  const sumEl = document.getElementById('diagStorageSummary');
  if (sumEl) sumEl.textContent = '正在释放 WebView2 闲置内存并安全清理临时缓存（保留全部登录状态）...';
  post('clean_caches');
});

// ==================== Hardware Display DDC/CI & Refresh Rate Hub ====================
const _dispTimers = {};
function scheduleDisplayVcp(code, value, refresh = false) {
  const key = String(code);
  clearTimeout(_dispTimers[key]);
  _dispTimers[key] = setTimeout(() => {
    post('set_display_vcp', { code: Number(code), value: Number(value), refresh });
  }, 60);
}

function renderDisplayStylesStrip() {
  const box = document.getElementById('dispStyleStrip');
  if (!box) return;
  const styles = state.displayStyles || [];
  box.innerHTML = '';
  styles.forEach((st) => {
    const btn = document.createElement('div');
    btn.className = 'disp-style-card' + (state.activeDisplayStyleId === st.id ? ' active' : '');
    btn.dataset.styleId = st.id;
    const title = document.createElement('span');
    title.textContent = st.name;
    const meta = document.createElement('span');
    meta.className = 'disp-style-meta';
    meta.textContent = `亮${st.brightness} · 对比${st.contrast}`;
    btn.appendChild(title);
    btn.appendChild(meta);
    if (!st.builtin) {
      const del = document.createElement('span');
      del.className = 'disp-style-del';
      del.title = '删除自定义风格';
      del.textContent = '×';
      del.addEventListener('click', (ev) => {
        ev.stopPropagation();
        post('delete_display_style', { id: st.id });
      });
      btn.appendChild(del);
    }
    btn.addEventListener('click', () => {
      state.activeDisplayStyleId = st.id;
      if (state.displaySnapshot) {
        state.displaySnapshot.brightness = st.brightness;
        state.displaySnapshot.contrast = st.contrast;
        state.displaySnapshot.sharpness = st.sharpness;
        state.displaySnapshot.color_preset = st.color_preset;
        state.displaySnapshot.red = st.red;
        state.displaySnapshot.green = st.green;
        state.displaySnapshot.blue = st.blue;
        renderDisplayHub();
      } else {
        renderDisplayStylesStrip();
      }
      post('apply_display_style', { id: st.id });
    });
    box.appendChild(btn);
  });
}

function updateHudDisplayBadge(w, h, hz) {
  const el = document.getElementById('hudDispLabel');
  if (!el || !w || !h) return;
  const tag = w === 3840 ? '4K' : w === 2560 ? '2K' : w === 1920 ? '1080P' : `${w}×${h}`;
  el.textContent = `${tag} · ${hz}Hz`;
  const pill = document.getElementById('hudDispPill');
  if (pill) pill.title = `当前显示：${w}×${h} @ ${hz}Hz · 点击直达显示器快捷设置`;
}

document.getElementById('hudDispPill')?.addEventListener('click', () => {
  toggleSettingsDrawer(true, 'display');
});

function renderDisplayHub() {
  const snap = state.displaySnapshot;
  renderDisplayStylesStrip();
  if (!snap) return;
  updateHudDisplayBadge(snap.current_width, snap.current_height, snap.current_hz);

  const dot = document.getElementById('dispDdcDot');
  const modelEl = document.getElementById('dispModelName');
  const badgeEl = document.getElementById('dispModeBadge');
  const subEl = document.getElementById('dispStatusSub');
  if (dot) dot.classList.toggle('off', !snap.ddc_supported);
  if (modelEl) modelEl.textContent = snap.model_name || '主显示器';
  if (badgeEl) badgeEl.textContent = `${snap.current_width}×${snap.current_height} @ ${snap.current_hz}Hz`;
  if (subEl) {
    subEl.textContent = snap.ddc_supported
      ? 'DDC/CI 硬件通道已直连 · 拖滑块或语音均可实时生效'
      : '当前为笔记本内屏模式 · 亮度自动走系统 WMI 调节，刷新率照常支持秒切';
  }

  const syncRange = (id, valId, v) => {
    const el = document.getElementById(id);
    const vEl = document.getElementById(valId);
    if (el) el.value = String(v ?? 0);
    if (vEl) vEl.textContent = String(v ?? 0);
  };
  syncRange('dispBrightness', 'dispBrightnessVal', snap.brightness);
  syncRange('dispContrast', 'dispContrastVal', snap.contrast);
  syncRange('dispSharpness', 'dispSharpnessVal', snap.sharpness);
  syncRange('dispRed', 'dispRedVal', snap.red);
  syncRange('dispGreen', 'dispGreenVal', snap.green);
  syncRange('dispBlue', 'dispBlueVal', snap.blue);

  document.querySelectorAll('#dispColorTempStrip [data-ctemp]').forEach((b) => {
    b.classList.toggle('active', Number(b.dataset.ctemp) === Number(snap.color_preset));
  });
  document.querySelectorAll('#dispQuickBrightStrip [data-qbright]').forEach((b) => {
    b.classList.toggle('active', Number(b.dataset.qbright) === Number(snap.brightness));
  });
  document.querySelectorAll('#dispInputStrip [data-input]').forEach((b) => {
    b.classList.toggle('active', Number(b.dataset.input) === Number(snap.input_source));
  });

  const hzBox = document.getElementById('dispHzStrip');
  const resBox = document.getElementById('dispResStrip');
  const modes = snap.modes || [];
  if (hzBox) {
    hzBox.innerHTML = '';
    const rateSet = new Set();
    modes.forEach((m) => (m.refresh_rates || []).forEach((r) => {
      if (r >= 60 || r === 24 || r === 30 || r === snap.current_hz) rateSet.add(r);
    }));
    const rates = Array.from(rateSet).sort((a, b) => a - b).filter((r) => r !== 59 && r !== 119);
    rates.forEach((hz) => {
      const btn = document.createElement('button');
      btn.className = 'seg-btn' + (hz === snap.current_hz ? ' active' : '');
      btn.textContent = `${hz}Hz`;
      btn.addEventListener('click', () => {
        post('set_display_mode', { hz });
      });
      hzBox.appendChild(btn);
    });
  }
  if (resBox) {
    resBox.innerHTML = '';
    modes.forEach((m) => {
      const btn = document.createElement('button');
      const isCur = m.width === snap.current_width && m.height === snap.current_height;
      btn.className = 'seg-btn' + (isCur ? ' active' : '');
      const maxHz = Math.max(...(m.refresh_rates || [60]));
      const base = m.width === 3840 ? '4K' : m.width === 2560 ? '2K' : m.width === 1920 ? '1080P' : `${m.width}×${m.height}`;
      btn.textContent = `${base} · ${maxHz}Hz`;
      btn.addEventListener('click', () => {
        post('set_display_mode', { width: m.width, height: m.height });
      });
      resBox.appendChild(btn);
    });
  }
}

document.getElementById('btnDispProbe')?.addEventListener('click', () => post('probe_display'));
document.getElementById('btnDispRestore')?.addEventListener('click', () => post('restore_display_baseline'));
document.getElementById('btnSaveDispStyle')?.addEventListener('click', () => {
  const inp = document.getElementById('dispNewStyleName');
  const name = (inp?.value || '').trim();
  if (!name) {
    showToast('请先给当前画面起个风格名字~');
    inp?.focus();
    return;
  }
  const activeCt = document.querySelector('#dispColorTempStrip .seg-btn.active');
  const activeSc = document.querySelector('#dispSceneStrip .seg-btn.active');
  post('save_display_style', {
    name,
    brightness: Number(document.getElementById('dispBrightness')?.value || 0),
    contrast: Number(document.getElementById('dispContrast')?.value || 50),
    sharpness: Number(document.getElementById('dispSharpness')?.value || 5),
    color_preset: Number(activeCt?.dataset.ctemp || 11),
    red: Number(document.getElementById('dispRed')?.value || 50),
    green: Number(document.getElementById('dispGreen')?.value || 50),
    blue: Number(document.getElementById('dispBlue')?.value || 50),
    scene_mode: activeSc ? Number(activeSc.dataset.scene) : 0,
  });
  if (inp) inp.value = '';
});

[
  ['dispBrightness', 'dispBrightnessVal', 0x10],
  ['dispContrast', 'dispContrastVal', 0x12],
  ['dispSharpness', 'dispSharpnessVal', 0x87],
  ['dispRed', 'dispRedVal', 0x16],
  ['dispGreen', 'dispGreenVal', 0x18],
  ['dispBlue', 'dispBlueVal', 0x1A],
].forEach(([id, valId, vcpCode]) => {
  const el = document.getElementById(id);
  el?.addEventListener('input', () => {
    const v = Number(el.value);
    const vEl = document.getElementById(valId);
    if (vEl) vEl.textContent = String(v);
    state.activeDisplayStyleId = null;
    if (vcpCode === 0x16 || vcpCode === 0x18 || vcpCode === 0x1A) {
      document.querySelectorAll('#dispColorTempStrip [data-ctemp]').forEach((b) => {
        b.classList.toggle('active', Number(b.dataset.ctemp) === 11);
      });
    }
    scheduleDisplayVcp(vcpCode, v, false);
  });
});

document.querySelectorAll('.disp-step-btn[data-bstep]').forEach((btn) => {
  btn.addEventListener('click', () => {
    const el = document.getElementById('dispBrightness');
    if (!el) return;
    const next = Math.max(0, Math.min(100, Number(el.value) + Number(btn.dataset.bstep)));
    el.value = String(next);
    const vEl = document.getElementById('dispBrightnessVal');
    if (vEl) vEl.textContent = String(next);
    state.activeDisplayStyleId = null;
    scheduleDisplayVcp(0x10, next, false);
  });
});

document.getElementById('dispColorTempStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-ctemp]');
  if (!b) return;
  document.querySelectorAll('#dispColorTempStrip [data-ctemp]').forEach((x) => x.classList.toggle('active', x === b));
  state.activeDisplayStyleId = null;
  post('set_display_vcp', { code: 0x14, value: Number(b.dataset.ctemp), refresh: true });
});

document.getElementById('dispQuickBrightStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-qbright]');
  if (!b) return;
  const v = Number(b.dataset.qbright);
  const el = document.getElementById('dispBrightness');
  const vEl = document.getElementById('dispBrightnessVal');
  if (el) el.value = String(v);
  if (vEl) vEl.textContent = String(v);
  document.querySelectorAll('#dispQuickBrightStrip [data-qbright]').forEach((x) => x.classList.toggle('active', x === b));
  state.activeDisplayStyleId = null;
  post('set_display_vcp', { code: 0x10, value: v, refresh: false });
});

document.getElementById('dispInputStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-input]');
  if (!b) return;
  document.querySelectorAll('#dispInputStrip [data-input]').forEach((x) => x.classList.toggle('active', x === b));
  post('set_display_vcp', { code: 0x60, value: Number(b.dataset.input), refresh: false });
});

// Self-healing live 4K wallpaper watchdog: resumes playback immediately if Chromium pauses video on overlay/mic focus
setInterval(() => {
  if (state.wpVideoHardPaused) return;
  if (interstellar.isLocked() && document.getElementById('interstellarLockVideo')?.classList.contains('visible')) return;
  const bgVid = document.getElementById('bgMediaVideo');
  if (bgVid && bgVid.src) {
    const hasFrame = bgVid.readyState >= 2 && (bgVid.videoWidth > 0 || bgVid.currentTime > 0);
    if (hasFrame && !bgVid.classList.contains('visible')) {
      bgVid.classList.add('visible');
      document.getElementById('bgMediaImg')?.classList.remove('visible');
    }
    const now = performance.now();
    if (
      !hasFrame
      && (bgVid.networkState !== 2 || Boolean(bgVid.error))
      && !state.deckPaused
      && now - (bgVid._lastHealLoadAt || 0) > 3500
    ) {
      try {
        bgVid._lastHealLoadAt = now;
        bgVid.preload = 'auto';
        bgVid.load();
      } catch (_) {}
    }
    if (hasFrame && bgVid.classList.contains('visible') && bgVid.paused) {
      bgVid.play().catch(() => {});
    }
  }
}, 1400);

// Clock ticker
function updateClock() {
  const d = new Date();
  document.getElementById('hudClock').textContent =
    `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}
updateClock();
setInterval(() => {
  if (!state.deckPaused) updateClock();
}, 15000);

applyResponsiveUiScale();
window.addEventListener('resize', () => {
  applyResponsiveUiScale();
});

// ================= Native System VPN Hub & Quick Screenshot Wiring =================
function updateVpnTopPill() {
  const dot = document.getElementById('vpnHudDot');
  const lbl = document.getElementById('vpnHudLabel');
  if (!dot || !lbl) return;
  const v = state.vpn;
  dot.className = 'vpn-dot';
  if (!v || !v.running) {
    lbl.textContent = 'VPN 离线';
    return;
  }
  const mode = (v.mode || 'rule').toLowerCase();
  if (mode === 'direct' || (!v.system_proxy_enabled && !v.tun_enabled)) {
    dot.classList.add('direct');
    lbl.textContent = mode === 'direct' ? '直连' : 'VPN 暂停';
  } else if (mode === 'global') {
    dot.classList.add('global');
    lbl.textContent = v.active_node ? `全局·${v.active_node.slice(0, 8)}` : '全局';
  } else {
    dot.classList.add('online');
    const shortNode = (v.active_node || '').replace(/^[\p{Emoji}\s]+/u, '').slice(0, 8) || '规则';
    lbl.textContent = v.active_delay_ms ? `${shortNode} ${v.active_delay_ms}ms` : shortNode;
  }
}

function renderVpnHub() {
  const v = state.vpn;
  const dot = document.getElementById('vpnStatusDot');
  const txt = document.getElementById('vpnStatusText');
  const meta = document.getElementById('vpnActiveMeta');
  const sysSub = document.getElementById('vpnSysProxySub');
  const btnSys = document.getElementById('btnVpnSysProxy');
  const btnTun = document.getElementById('btnVpnTun');
  const btnGameDirect = document.getElementById('btnVpnGamingDirect');
  const grpTabs = document.getElementById('vpnGroupTabs');
  const grid = document.getElementById('vpnNodeGrid');
  if (!txt || !grid) return;

  const gameAuto = !!state.config?.settings?.vpn_gaming_auto_direct;
  if (btnGameDirect) {
    btnGameDirect.classList.toggle('on', gameAuto);
    btnGameDirect.textContent = gameAuto ? '已开启' : '已关闭';
  }

  if (!v) {
    txt.textContent = '正在连接 Mihomo 内核...';
    grid.innerHTML = '<div class="vpn-empty">正在读取 Clash Verge 节点列表...</div>';
    return;
  }

  if (dot) {
    dot.className = 'vpn-dot';
    if (v.running) {
      dot.classList.add(v.mode === 'global' ? 'global' : v.mode === 'direct' ? 'direct' : 'online');
    }
  }
  if (!v.running) {
    txt.textContent = 'Mihomo 内核未运行';
    if (meta) meta.textContent = v.error || '请确认 Clash Verge 已启动';
    if (btnSys) { btnSys.classList.toggle('on', !!v.system_proxy_enabled); btnSys.textContent = v.system_proxy_enabled ? '已开启' : '已关闭'; }
    if (btnTun) { btnTun.classList.remove('on'); btnTun.textContent = '未连接'; }
    grid.innerHTML = '<div class="vpn-empty">请先启动 Clash Verge 内核后点击右上角「刷新」</div>';
    return;
  }

  const modeCn = v.mode === 'global' ? '全局代理' : v.mode === 'direct' ? '直连模式' : '规则分流';
  txt.textContent = `Mihomo 运行中 · ${modeCn}`;
  if (meta) {
    const delayStr = v.active_delay_ms ? ` · ${v.active_delay_ms} ms` : '';
    meta.textContent = v.active_node
      ? `当前主力节点：${v.active_node}${delayStr} · 端口 ${v.mixed_port}`
      : `端口 ${v.mixed_port} · 支持赛博斯语音切节点与测速`;
  }
  if (sysSub) sysSub.textContent = `127.0.0.1:${v.mixed_port || 7897}`;
  if (btnSys) {
    btnSys.classList.toggle('on', !!v.system_proxy_enabled);
    btnSys.textContent = v.system_proxy_enabled ? '已开启' : '已关闭';
  }
  if (btnTun) {
    btnTun.classList.toggle('on', !!v.tun_enabled);
    btnTun.textContent = v.tun_enabled ? '已开启' : '已关闭';
  }
  document.querySelectorAll('#vpnModeSeg [data-vmode]').forEach((b) => {
    b.classList.toggle('active', b.dataset.vmode === v.mode);
  });

  const groups = Array.isArray(v.groups) ? v.groups : [];
  if (!state.vpnSelectedGroup || !groups.some((g) => g.name === state.vpnSelectedGroup)) {
    state.vpnSelectedGroup = v.active_group || (groups[0]?.name || '');
  }
  if (grpTabs) {
    grpTabs.innerHTML = groups.slice(0, 8).map((g) => `
      <button class="vpn-grp-pill ${g.name === state.vpnSelectedGroup ? 'active' : ''}" data-vgrp="${escapeHtml(g.name)}">${escapeHtml(g.name)}</button>
    `).join('');
  }
  const curGroup = groups.find((g) => g.name === state.vpnSelectedGroup) || groups[0];
  if (!curGroup || !curGroup.nodes?.length) {
    grid.innerHTML = '<div class="vpn-empty">当前策略组暂无可选节点</div>';
    return;
  }
  grid.innerHTML = curGroup.nodes.map((n) => {
    const isActive = n.name === curGroup.now;
    let delayHtml = '<span style="opacity:.55">--</span>';
    if (typeof n.delay_ms === 'number' && n.delay_ms > 0) {
      const cls = n.delay_ms < 120 ? 'vpn-delay-fast' : n.delay_ms < 260 ? 'vpn-delay-mid' : 'vpn-delay-slow';
      delayHtml = `<span class="${cls}">${n.delay_ms} ms</span>`;
    }
    return `
      <button class="vpn-node-card ${isActive ? 'active' : ''}" data-vnode="${escapeHtml(n.name)}" data-vgrp="${escapeHtml(curGroup.name)}" title="${escapeHtml(n.name)}">
        <div class="vpn-node-name">${escapeHtml(n.name)}</div>
        <div class="vpn-node-meta">
          <span>${escapeHtml(n.kind || 'Proxy')}</span>
          ${delayHtml}
        </div>
      </button>
    `;
  }).join('');
}

document.getElementById('vpnHudPill')?.addEventListener('click', () => {
  toggleSettingsDrawer(true, 'vpn');
});
document.getElementById('btnQuickScreenshot')?.addEventListener('click', () => {
  closeHudToolsPopover();
  post('trigger_screenshot');
});
document.getElementById('btnQuickClipboard')?.addEventListener('click', () => {
  closeHudToolsPopover();
  post('trigger_clipboard');
});
document.getElementById('btnVpnRefresh')?.addEventListener('click', () => {
  post('vpn_get_snapshot');
  showToast('正在刷新 VPN 状态...');
});
document.getElementById('btnVpnTestDelay')?.addEventListener('click', () => {
  const grp = state.vpnSelectedGroup || state.vpn?.active_group || '';
  if (!grp) { showToast('未找到可测速的策略组'); return; }
  showToast(`⚡ 正在测试「${grp}」全部节点延迟...`);
  post('vpn_test_group', { group: grp });
});
document.getElementById('btnVpnSysProxy')?.addEventListener('click', () => {
  const cur = !!state.vpn?.system_proxy_enabled;
  post('vpn_set_system_proxy', { enable: !cur, port: state.vpn?.mixed_port || 7897 });
});
document.getElementById('btnVpnTun')?.addEventListener('click', () => {
  const cur = !!state.vpn?.tun_enabled;
  post('vpn_set_tun', { enable: !cur });
});
document.getElementById('btnVpnGamingDirect')?.addEventListener('click', () => {
  const cur = !!state.config?.settings?.vpn_gaming_auto_direct;
  post('vpn_set_gaming_auto_direct', { enable: !cur });
});
document.getElementById('vpnModeSeg')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-vmode]');
  if (!b) return;
  post('vpn_set_mode', { mode: b.dataset.vmode });
});
document.getElementById('vpnGroupTabs')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-vgrp]');
  if (!b) return;
  state.vpnSelectedGroup = b.dataset.vgrp;
  renderVpnHub();
});
document.getElementById('vpnNodeGrid')?.addEventListener('click', (e) => {
  const c = e.target.closest('[data-vnode]');
  if (!c) return;
  post('vpn_select_node', { group: c.dataset.vgrp, node: c.dataset.vnode });
});

// ===== Top HUD Micro-Tray Residents, Peripheral Web Drivers & Unified Alt+G System Monitor + Mixer =====
state.trayResidents = [];
state.sysmon = null;
state.sysmonHistory = { cpu: [], mem: [], gpu: [], net: [] };
state.sysmonFilter = 'all';
state.sysmonQuery = '';
state.sysmonSort = { col: 'mem', dir: 'descending' };
state.sysmonExpanded = new Set();
state.sysmonRightTab = 'procs';
state.sysmonStartup = [];
state.sysmonStartupFilter = 'all';
state.sysmonStartupQuery = '';
let sysmonPollTimer = null;
let hudTrayQuitArm = { id: '', until: 0 };
const smCollator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

function renderHudTrayStrip() {
  const strip = document.getElementById('hudTrayStrip');
  if (!strip) return;
  const list = Array.isArray(state.trayResidents) ? state.trayResidents : [];
  if (list.length === 0) {
    strip.classList.add('hidden');
    strip.innerHTML = '';
    return;
  }
  strip.classList.remove('hidden');
  strip.innerHTML = list.slice(0, 4).map((t, i) => {
    const inner = t.icon_path
      ? `<img src="${escapeHtml(mediaUrl(t.icon_path))}" alt="" />`
      : `<span style="font-size:12px;">🛰</span>`;
    return `<button type="button" class="hud-tray-btn" data-htray="${i}" title="${escapeHtml(t.display_name)}（后台驻留 · ${Math.round(t.total_mem_mb || 0)} MB）\n左键唤出 · 右键两次退出">${inner}<span class="tray-live-dot"></span></button>`;
  }).join('');
}

document.getElementById('hudTrayStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-htray]');
  if (!b) return;
  const t = (state.trayResidents || [])[Number(b.dataset.htray)];
  if (t) post('tray_wake', { exe_path: t.exe_path, hidden_hwnd: t.hidden_hwnd, label: t.display_name || t.process_stem });
});
document.getElementById('hudTrayStrip')?.addEventListener('contextmenu', (e) => {
  const b = e.target.closest('[data-htray]');
  if (!b) return;
  e.preventDefault();
  e.stopPropagation();
  const t = (state.trayResidents || [])[Number(b.dataset.htray)];
  if (!t) return;
  const now = Date.now();
  if (hudTrayQuitArm.id === t.id && now < hudTrayQuitArm.until) {
    hudTrayQuitArm = { id: '', until: 0 };
    post('tray_quit', { pids: t.pids || [], label: t.display_name || t.process_stem });
  } else {
    hudTrayQuitArm = { id: t.id, until: now + 3200 };
    showToast(`再右键一次即可彻底退出后台「${t.display_name}」`);
  }
});

function renderPeripheralDriversSettings() {
  const listEl = document.getElementById('peripheralDriversList');
  if (!listEl) return;
  const drivers = Array.isArray(state.config?.peripheral_drivers) ? state.config.peripheral_drivers : [];
  if (drivers.length === 0) {
    listEl.innerHTML = `<div class="sm-empty" style="grid-column:1/-1;">尚未配置外设网页驱动，点击右上角「+ 添加驱动」</div>`;
    return;
  }
  listEl.innerHTML = drivers.map((d, i) => `
    <div class="drv-card">
      <span class="drv-ico">${escapeHtml(d.icon || '🎛️')}</span>
      <div class="drv-meta">
        <div class="drv-name">${escapeHtml(d.name)}</div>
        <div class="drv-url">${escapeHtml((d.url || '').replace(/^https?:\/\//i, ''))}</div>
      </div>
      <div class="drv-actions">
        <button type="button" class="sm-mini-btn" data-drv-open="${i}" title="用 Edge 独立窗打开（支持 WebHID）">打开</button>
        <button type="button" class="sm-mini-btn danger" data-drv-del="${i}" title="移除">×</button>
      </div>
    </div>`).join('');
}

document.getElementById('peripheralDriversList')?.addEventListener('click', (e) => {
  const drivers = Array.isArray(state.config?.peripheral_drivers) ? [...state.config.peripheral_drivers] : [];
  const openBtn = e.target.closest('[data-drv-open]');
  if (openBtn) {
    const d = drivers[Number(openBtn.dataset.drvOpen)];
    if (d) post('open_peripheral_driver', { url: d.url, name: d.name });
    return;
  }
  const delBtn = e.target.closest('[data-drv-del]');
  if (delBtn) {
    const idx = Number(delBtn.dataset.drvDel);
    if (!Number.isNaN(idx) && idx >= 0 && idx < drivers.length) {
      drivers.splice(idx, 1);
      post('save_peripheral_drivers', { drivers });
    }
  }
});
document.getElementById('btnToggleAddDriver')?.addEventListener('click', () => {
  const form = document.getElementById('peripheralDriverAddForm');
  form?.classList.toggle('hidden');
  if (form && !form.classList.contains('hidden')) document.getElementById('drvInputName')?.focus();
});
document.getElementById('btnCancelNewDriver')?.addEventListener('click', () => {
  document.getElementById('peripheralDriverAddForm')?.classList.add('hidden');
});
document.getElementById('btnSaveNewDriver')?.addEventListener('click', () => {
  const name = (document.getElementById('drvInputName')?.value || '').trim();
  const device_type = document.getElementById('drvInputType')?.value || 'other';
  let url = (document.getElementById('drvInputUrl')?.value || '').trim();
  const keywords = (document.getElementById('drvInputKw')?.value || '').trim();
  if (!name || !url) { showToast('请填写驱动名称和网址'); return; }
  if (!/^https?:\/\//i.test(url)) url = `https://${url}`;
  const iconMap = { keyboard: '⌨️', mouse: '🖱️', audio: '🎧', other: '🎛️' };
  const drivers = Array.isArray(state.config?.peripheral_drivers) ? [...state.config.peripheral_drivers] : [];
  drivers.push({
    id: `drv-${Date.now()}`,
    name,
    device_type,
    url,
    keywords: `${name} ${keywords} 驱动 driver`.trim(),
    icon: iconMap[device_type] || '🎛️',
  });
  post('save_peripheral_drivers', { drivers });
  ['drvInputName', 'drvInputUrl', 'drvInputKw'].forEach(id => { const el = document.getElementById(id); if (el) el.value = ''; });
  document.getElementById('peripheralDriverAddForm')?.classList.add('hidden');
});

function syncRangeCssVars(el) {
  if (!el) return;
  el.style.setProperty('--attr-min', el.min || '0');
  el.style.setProperty('--attr-max', el.max || '100');
  el.style.setProperty('--control-value', el.value);
  el.setAttribute('aria-valuetext', `${el.value}%`);
}

function renderSparkSvg(svgId, values, strokeColor, fillColor, maxVal = 100) {
  const svg = document.getElementById(svgId);
  if (!svg) return;
  const pts = values.length > 0 ? values : [0];
  const W = 180;
  const H = 38;
  const cap = Math.max(maxVal, ...pts, 1);
  const step = pts.length > 1 ? W / (pts.length - 1) : W;
  const coords = pts.map((v, i) => {
    const x = +(i * step).toFixed(1);
    const y = +(H - 3 - (Math.max(0, v) / cap) * (H - 7)).toFixed(1);
    return `${x},${y}`;
  });
  const area = `0,${H} ${coords.join(' ')} ${W},${H}`;
  svg.innerHTML = `<polygon points="${area}" fill="${fillColor}"></polygon><polyline points="${coords.join(' ')}" fill="none" stroke="${strokeColor}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"></polyline>`;
}

function formatNetSpeed(kbps) {
  const v = Number(kbps || 0);
  if (v >= 1024) return `${(v / 1024).toFixed(1)} MB/s`;
  return `${Math.round(v)} KB/s`;
}

function switchSysmonRightTab(tab) {
  const next = tab === 'startup' ? 'startup' : tab === 'ports' ? 'ports' : 'procs';
  state.sysmonRightTab = next;
  document.querySelectorAll('#smRightTabs [data-sm-rtab]').forEach(b => {
    const active = b.dataset.smRtab === next;
    b.classList.toggle('active', active);
    b.setAttribute('aria-selected', active ? 'true' : 'false');
  });
  document.getElementById('smPaneProcs')?.classList.toggle('hidden', next !== 'procs');
  document.getElementById('smPaneStartup')?.classList.toggle('hidden', next !== 'startup');
  document.getElementById('smPanePorts')?.classList.toggle('hidden', next !== 'ports');
  if (next === 'startup') {
    post('sysmon_list_startup');
    renderSysmonStartupList();
  } else if (next === 'ports') {
    post('sysmon_list_ports');
    renderSysmonPortsTable();
  }
}

function renderSysmonStartupList() {
  const items = Array.isArray(state.sysmonStartup) ? state.sysmonStartup : [];
  const enabledCnt = items.filter(x => x.enabled).length;
  const badge = document.getElementById('smStartupBadge');
  if (badge) badge.textContent = `${enabledCnt}/${items.length}`;
  const box = document.getElementById('smStartupList');
  if (!box) return;
  const q = (state.sysmonStartupQuery || '').trim().toLowerCase();
  const f = state.sysmonStartupFilter || 'all';
  const filtered = items.filter(it => {
    if (f === 'enabled' && !it.enabled) return false;
    if (f === 'disabled' && it.enabled) return false;
    if (!q) return true;
    return (it.display_name || '').toLowerCase().includes(q)
      || (it.name || '').toLowerCase().includes(q)
      || (it.command || '').toLowerCase().includes(q)
      || (it.source_label || '').toLowerCase().includes(q);
  });
  if (filtered.length === 0) {
    box.innerHTML = `<div class="sm-empty">${items.length === 0 ? '正在读取 Windows 开机启动项...' : '没有匹配的开机启动项'}</div>`;
    return;
  }
  box.innerHTML = filtered.map((it) => {
    const ico = it.icon_path
      ? `<img class="sm-app-ico" src="${escapeHtml(mediaUrl(it.icon_path))}" alt="" />`
      : `<span class="sm-app-ico-fallback">${it.source === 'service' ? '🛡️' : '🚀'}</span>`;
    const tags = [
      `<span class="sm-proc-tag ${it.source === 'service' ? 'tray' : ''}">${escapeHtml(it.source_label)}</span>`,
      it.requires_admin ? `<span class="sm-proc-tag">管理员</span>` : '',
      it.is_deck_self ? `<span class="sm-proc-tag fg">主舱</span>` : '',
    ].join('');
    return `
      <div class="sm-startup-row ${it.enabled ? '' : 'is-disabled'}">
        ${ico}
        <div class="sm-startup-meta">
          <div class="sm-startup-title-row">
            <span class="sm-startup-name">${escapeHtml(it.display_name)}</span>
            ${tags}
          </div>
          <div class="sm-startup-cmd" title="${escapeHtml(it.command || it.exe_path || it.name)}">${escapeHtml(it.command || it.exe_path || it.name)}</div>
        </div>
        <button type="button" class="sm-switch-btn ${it.enabled ? 'on' : ''}" role="switch" aria-checked="${it.enabled ? 'true' : 'false'}" data-st-src="${escapeHtml(it.source)}" data-st-name="${escapeHtml(it.name)}" data-st-next="${it.enabled ? '0' : '1'}">
          ${it.enabled ? '已启用' : '已禁用'}
        </button>
      </div>`;
  }).join('');
}

function openSysmonCockpit(fromHotkey = false, initialTab = null) {
  const modal = document.getElementById('sysmonModal');
  if (!modal) return;
  closeAllFloatingModals('sysmonModal');
  modal.classList.add('open');
  if (initialTab) switchSysmonRightTab(initialTab);
  if (!fromHotkey) post('sysmon_set_open', { open: true, restore_prev: false });
  post('sysmon_get_snapshot');
  if (initialTab !== 'startup') post('sysmon_list_startup');
  if (initialTab !== 'ports') post('sysmon_list_ports');
  if (sysmonPollTimer) clearInterval(sysmonPollTimer);
  sysmonPollTimer = setInterval(() => {
    if (!state.deckPaused && modal.classList.contains('open')) post('sysmon_get_snapshot');
  }, 1500);
}

function closeSysmonCockpit(restorePrev = false) {
  const modal = document.getElementById('sysmonModal');
  if (!modal) return;
  const wasOpen = modal.classList.contains('open');
  modal.classList.remove('open');
  if (sysmonPollTimer) {
    clearInterval(sysmonPollTimer);
    sysmonPollTimer = null;
  }
  if (wasOpen) post('sysmon_set_open', { open: false, restore_prev: !!restorePrev });
}

function handleSysmonSnapshot(msg) {
  state.sysmon = msg;
  if (Array.isArray(msg.tray_residents)) {
    state.trayResidents = msg.tray_residents;
    renderHudTrayStrip();
  }
  const hw = msg.hardware;
  if (hw) {
    const pushHist = (arr, v) => { arr.push(v); if (arr.length > 36) arr.shift(); };
    pushHist(state.sysmonHistory.cpu, hw.cpu_pct || 0);
    pushHist(state.sysmonHistory.mem, hw.mem_pct || 0);
    pushHist(state.sysmonHistory.gpu, hw.gpu ? hw.gpu.util_pct : 0);
    pushHist(state.sysmonHistory.net, (hw.net_down_kbps || 0) + (hw.net_up_kbps || 0));
  }
  if (msg.toast) showToast(msg.toast);
  if (document.getElementById('sysmonModal')?.classList.contains('open')) {
    renderSysmonCockpit();
  }
}

function renderSysmonCockpit() {
  const d = state.sysmon;
  if (!d) return;
  const hw = d.hardware;
  if (hw) {
    const sub = document.getElementById('smHeaderSub');
    if (sub) sub.textContent = `共 ${hw.process_total} 个进程（聚合为 ${(d.processes || []).length} 项） · ${hw.logical_cpus} 逻辑核心 · WASAPI 混音`;
    const cpuEl = document.getElementById('smCpuVal');
    if (cpuEl) cpuEl.textContent = `${Math.round(hw.cpu_pct || 0)}%`;
    const cpuMeta = document.getElementById('smCpuMeta');
    if (cpuMeta) cpuMeta.textContent = `${hw.logical_cpus} 线程 · ${hw.process_total} 进程`;
    renderSparkSvg('smCpuSpark', state.sysmonHistory.cpu, '#38bdf8', 'rgba(56,189,248,0.16)', 100);

    const memEl = document.getElementById('smMemVal');
    if (memEl) memEl.textContent = `${Math.round(hw.mem_pct || 0)}%`;
    const memMeta = document.getElementById('smMemMeta');
    if (memMeta) memMeta.textContent = `${hw.mem_used_gb.toFixed(1)} / ${hw.mem_total_gb.toFixed(1)} GB`;
    renderSparkSvg('smMemSpark', state.sysmonHistory.mem, '#a78bfa', 'rgba(167,139,250,0.16)', 100);

    const gpuEl = document.getElementById('smGpuVal');
    const gpuMeta = document.getElementById('smGpuMeta');
    if (hw.gpu) {
      if (gpuEl) gpuEl.textContent = `${Math.round(hw.gpu.util_pct || 0)}%`;
      const vUsed = (hw.gpu.vram_used_mb / 1024).toFixed(1);
      const vTot = (hw.gpu.vram_total_mb / 1024).toFixed(1);
      if (gpuMeta) gpuMeta.textContent = `${hw.gpu.temp_c}°C · 显存 ${vUsed}/${vTot} GB · ${hw.gpu.name}`;
    } else {
      if (gpuEl) gpuEl.textContent = '--';
      if (gpuMeta) gpuMeta.textContent = '未检测到 NVIDIA GPU 遥测';
    }
    renderSparkSvg('smGpuSpark', state.sysmonHistory.gpu, '#34d399', 'rgba(52,211,153,0.16)', 100);

    const netEl = document.getElementById('smNetVal');
    const netMeta = document.getElementById('smNetMeta');
    if (netEl) netEl.textContent = `↓ ${formatNetSpeed(hw.net_down_kbps)}`;
    if (netMeta) netMeta.textContent = `↓ ${formatNetSpeed(hw.net_down_kbps)} · ↑ ${formatNetSpeed(hw.net_up_kbps)}`;
    renderSparkSvg('smNetSpark', state.sysmonHistory.net, '#fbbf24', 'rgba(251,191,36,0.16)', 512);
  }

  // Audio Mixer
  const mx = d.mixer;
  if (mx) {
    const mRange = document.getElementById('smMasterRange');
    const mVal = document.getElementById('smMasterVal');
    const mMute = document.getElementById('smMasterMuteBtn');
    const masterLocked = isMixerSliderLocked('__master__');
    if (mRange && !masterLocked) {
      mRange.value = String(mx.master_volume ?? 50);
      syncRangeCssVars(mRange);
    }
    if (mVal && !masterLocked) mVal.textContent = mx.master_muted ? '已静音' : `${mx.master_volume ?? 50}%`;
    if (mMute && !masterLocked) {
      mMute.classList.toggle('muted', !!mx.master_muted);
      mMute.textContent = mx.master_muted ? '🔇' : '🔊';
      mMute.dataset.muted = mx.master_muted ? '1' : '0';
    }
    const devStrip = document.getElementById('smAudioDevStrip');
    if (devStrip && Array.isArray(mx.devices)) {
      devStrip.innerHTML = mx.devices.map(dev => `
        <button type="button" class="sm-dev-pill ${dev.is_default ? 'active' : ''}" data-sm-dev="${escapeHtml(dev.id)}" title="${escapeHtml(dev.name)}">
          ${dev.short_kind === 'headphone' ? '🎧' : dev.short_kind === 'speaker' ? '🔊' : dev.short_kind === 'monitor' ? '🖥️' : '🔈'} ${escapeHtml(dev.name)}
        </button>`).join('');
    }
    const cnt = document.getElementById('smMixerCount');
    const sessions = Array.isArray(mx.sessions) ? mx.sessions : [];
    if (cnt) cnt.textContent = `${sessions.length} 个通道`;
    const mList = document.getElementById('smMixerList');
    if (mList) {
      if (!isAnyAppMixerSliderLocked()) {
        mList.innerHTML = sessions.length === 0
          ? `<div class="sm-empty">当前没有应用正在输出音频</div>`
          : sessions.map(s => {
              const ico = s.icon_path
                ? `<img class="sm-app-ico" src="${escapeHtml(mediaUrl(s.icon_path))}" alt="" />`
                : `<span class="sm-app-ico-fallback">🎵</span>`;
              const peakPct = Math.min(100, Math.round((s.peak || 0) * 100));
              return `
                <div class="sm-mixer-row">
                  ${ico}
                  <button type="button" class="sm-mute-btn ${s.muted ? 'muted' : ''}" data-sm-app-mute="${escapeHtml(s.process)}" data-muted="${s.muted ? '1' : '0'}" title="静音/取消静音" aria-label="${escapeHtml(s.display_name)} 静音">${s.muted ? '🔇' : '🔊'}</button>
                  <div class="sm-slider-wrap">
                    <div class="sm-slider-head">
                      <label for="smRng_${escapeHtml(s.process)}">${escapeHtml(s.display_name)}</label>
                      <span class="sm-vol-num" data-sm-vol-lbl="${escapeHtml(s.process)}">${s.muted ? '静音' : `${s.volume}%`}</span>
                    </div>
                    <input type="range" id="smRng_${escapeHtml(s.process)}" class="sm-range" min="0" max="100" step="1" value="${s.volume}" data-sm-app-vol="${escapeHtml(s.process)}" />
                    <div class="sm-peak-bar"><div class="sm-peak-fill" style="width:${peakPct}%"></div></div>
                  </div>
                </div>`;
            }).join('');
        mList.querySelectorAll('input.sm-range').forEach(syncRangeCssVars);
      }
    }
  }

  // Tray Residents inside Cockpit
  const trays = Array.isArray(d.tray_residents) ? d.tray_residents : [];
  const tCnt = document.getElementById('smTrayCount');
  if (tCnt) tCnt.textContent = String(trays.length);
  const tList = document.getElementById('smTrayList');
  if (tList) {
    tList.innerHTML = trays.length === 0
      ? `<div class="sm-empty">当前没有缩到系统托盘的后台桌面软件</div>`
      : trays.map((t, i) => {
          const ico = t.icon_path
            ? `<img class="sm-app-ico" src="${escapeHtml(mediaUrl(t.icon_path))}" alt="" />`
            : `<span class="sm-app-ico-fallback">🛰️</span>`;
          return `
            <div class="sm-tray-row">
              ${ico}
              <div class="sm-tray-meta">
                <div class="sm-tray-name">${escapeHtml(t.display_name)}</div>
                <div class="sm-tray-sub">${Math.round(t.total_mem_mb || 0)} MB · ${t.pids.length} 个进程</div>
              </div>
              <button type="button" class="sm-mini-btn" data-sm-tray-wake="${i}">唤出</button>
              <button type="button" class="sm-mini-btn danger" data-sm-tray-quit="${i}">退出</button>
            </div>`;
        }).join('');
  }

  // Smart Grouped Process Table
  renderSysmonProcessTable();
}

function renderSysmonProcessTable() {
  const tbody = document.getElementById('smProcTbody');
  if (!tbody || !state.sysmon) return;
  const raw = Array.isArray(state.sysmon.processes) ? state.sysmon.processes : [];
  const q = (state.sysmonQuery || '').trim().toLowerCase();
  const f = state.sysmonFilter || 'all';

  let list = raw.filter(p => {
    if (f !== 'all' && p.category !== f) return false;
    if (!q) return true;
    return (p.display_name || '').toLowerCase().includes(q)
      || (p.process_stem || '').toLowerCase().includes(q)
      || (p.window_title || '').toLowerCase().includes(q);
  });

  const { col, dir } = state.sysmonSort;
  const factor = dir === 'ascending' ? 1 : -1;
  list.sort((a, b) => {
    if (a.is_hung !== b.is_hung) return a.is_hung ? -1 : 1;
    if (col === 'name') return factor * smCollator.compare(a.display_name || '', b.display_name || '');
    if (col === 'cpu') return factor * ((a.total_cpu_pct || 0) - (b.total_cpu_pct || 0));
    return factor * ((a.total_mem_mb || 0) - (b.total_mem_mb || 0));
  });

  const catTag = (p) => {
    if (p.is_hung) return `<span class="sm-proc-tag hung">未响应</span>`;
    if (p.category === 'foreground') return `<span class="sm-proc-tag fg">前台</span>`;
    if (p.category === 'tray') return `<span class="sm-proc-tag tray">托盘</span>`;
    if (p.category === 'system') return `<span class="sm-proc-tag">系统</span>`;
    return '';
  };

  const nowMs = Date.now();
  const rowsHtml = [];
  list.slice(0, 90).forEach(p => {
    const exp = state.sysmonExpanded.has(p.group_id);
    const hasKids = (p.children || []).length > 1;
    const forceArmed = Boolean(p.is_hung) || ((state.sysmonForceArmed?.[p.group_id] || 0) > nowMs);
    const killLabel = forceArmed ? '强杀' : '退出';
    const killTip = !p.can_kill
      ? 'title="受保护的关键系统进程"'
      : forceArmed
        ? 'title="强制结束进程组（TerminateProcess）"'
        : 'title="默认发送 WM_CLOSE 温和退出；按住 Shift 点击可直接强制结束"';
    const ico = p.icon_path
      ? `<img class="sm-app-ico" style="width:20px;height:20px;" src="${escapeHtml(mediaUrl(p.icon_path))}" alt="" />`
      : `<span class="sm-app-ico-fallback" style="width:20px;height:20px;font-size:10px;">⚙</span>`;
    rowsHtml.push(`
      <tr class="${p.is_hung ? 'is-hung' : ''}" data-gid="${escapeHtml(p.group_id)}">
        <td data-value="${escapeHtml(p.display_name)}">
          <div class="sm-proc-cell">
            ${hasKids ? `<button type="button" class="sm-exp-btn" data-sm-exp="${escapeHtml(p.group_id)}" aria-expanded="${exp}" title="展开子进程">${exp ? '▾' : '▸'}</button>` : `<span style="width:18px;display:inline-block;"></span>`}
            ${ico}
            <span class="sm-proc-title" title="${escapeHtml(p.window_title || p.exe_path || p.display_name)}">${escapeHtml(p.display_name)}</span>
            ${hasKids ? `<span class="sm-proc-tag">${p.process_count}</span>` : ''}
            ${catTag(p)}
          </div>
        </td>
        <td data-value="${p.total_cpu_pct}">${(p.total_cpu_pct || 0).toFixed(1)}%</td>
        <td data-value="${p.total_mem_mb}">${p.total_mem_mb >= 1024 ? `${(p.total_mem_mb / 1024).toFixed(2)} GB` : `${Math.round(p.total_mem_mb)} MB`}</td>
        <td>
          <button type="button" class="sm-mini-btn danger ${forceArmed ? 'force-armed' : ''}" data-sm-kill="${escapeHtml(p.group_id)}" data-sm-force="${forceArmed ? '1' : '0'}" ${p.can_kill ? '' : 'disabled'} ${killTip}>${killLabel}</button>
        </td>
      </tr>`);
    if (exp && hasKids) {
      p.children.slice(0, 12).forEach(c => {
        const childForce = Boolean(c.is_hung) || ((state.sysmonForceArmedPids?.[c.pid] || 0) > nowMs);
        rowsHtml.push(`
          <tr class="sm-child-row">
            <td>↳ ${escapeHtml(c.name)} <span style="opacity:.55">PID ${c.pid}</span>${c.is_hung ? ' <span class="sm-proc-tag hung">卡死</span>' : ''}</td>
            <td>${(c.cpu_pct || 0).toFixed(1)}%</td>
            <td>${Math.round(c.mem_mb || 0)} MB</td>
            <td><button type="button" class="sm-mini-btn danger ${childForce ? 'force-armed' : ''}" data-sm-kill-pid="${c.pid}" data-sm-kill-name="${escapeHtml(c.name)}" data-sm-force="${childForce ? '1' : '0'}" ${p.can_kill ? '' : 'disabled'}>${childForce ? '强杀' : '退出'}</button></td>
          </tr>`);
      });
    }
  });
  tbody.innerHTML = rowsHtml.join('') || `<tr><td colspan="4" class="sm-empty">没有匹配的进程</td></tr>`;
}

document.getElementById('btnQuickSysmon')?.addEventListener('click', () => {
  closeHudToolsPopover();
  openSysmonCockpit(false);
});
document.getElementById('smRightTabs')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-sm-rtab]');
  if (b) switchSysmonRightTab(b.dataset.smRtab);
});
document.getElementById('smStartupFilters')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-smstf]');
  if (!b) return;
  state.sysmonStartupFilter = b.dataset.smstf || 'all';
  document.querySelectorAll('#smStartupFilters .sm-fpill').forEach(p => p.classList.toggle('active', p === b));
  renderSysmonStartupList();
});
document.getElementById('smStartupSearch')?.addEventListener('input', (e) => {
  state.sysmonStartupQuery = e.target.value || '';
  renderSysmonStartupList();
});
document.getElementById('smStartupList')?.addEventListener('click', (e) => {
  const btn = e.target.closest('[data-st-src]');
  if (!btn) return;
  const source = btn.dataset.stSrc;
  const name = btn.dataset.stName;
  const enabled = btn.dataset.stNext === '1';
  post('sysmon_toggle_startup', { source, name, enabled });
});

// ===== Top-Right Floating Quick-Tools Dropdown (Hover + Click + Keyboard Menu) =====
const hudToolsTrigger = document.getElementById('btnHudTools');
const hudToolsPopover = document.getElementById('hudToolsPopover');
const hudToolsMenu = hudToolsPopover?.querySelector('[focusgroup~="menu"]');
let hudToolsOpenTimer = null;
let hudToolsCloseTimer = null;
let hudToolsOpenedByHoverAt = 0;
let hudToolsPinned = false;
let hudToolsEnterOnOpen = false;
let hudToolsPointerPress = false;

function isHudToolsOpen() {
  return Boolean(hudToolsPopover?.matches?.(':popover-open'));
}

function positionHudToolsFallback() {
  if (!hudToolsPopover || !hudToolsTrigger || CSS.supports('position-area: block-end')) return;
  const r = hudToolsTrigger.getBoundingClientRect();
  const pw = hudToolsPopover.offsetWidth || 268;
  const left = Math.max(12, Math.min(window.innerWidth - pw - 12, r.right - pw));
  hudToolsPopover.style.top = `${Math.round(r.bottom + 8)}px`;
  hudToolsPopover.style.left = `${Math.round(left)}px`;
}

function openHudToolsPopover(fromHover = false) {
  if (!hudToolsPopover || !hudToolsTrigger) return;
  clearTimeout(hudToolsCloseTimer);
  closePowerPopover();
  if (!isHudToolsOpen()) {
    try {
      hudToolsPopover.showPopover({ source: hudToolsTrigger });
    } catch (_) {
      try { hudToolsPopover.showPopover(); } catch (_) {}
    }
    positionHudToolsFallback();
  }
  if (fromHover) {
    hudToolsOpenedByHoverAt = Date.now();
  }
}

function closeHudToolsPopover() {
  clearTimeout(hudToolsOpenTimer);
  clearTimeout(hudToolsCloseTimer);
  hudToolsPinned = false;
  if (isHudToolsOpen()) {
    try { hudToolsPopover.hidePopover(); } catch (_) {}
  }
}

function scheduleHudToolsClose() {
  clearTimeout(hudToolsOpenTimer);
  if (hudToolsPinned) return;
  clearTimeout(hudToolsCloseTimer);
  hudToolsCloseTimer = setTimeout(() => {
    if (!hudToolsPinned) closeHudToolsPopover();
  }, 210);
}

if (hudToolsTrigger && hudToolsPopover) {
  if (CSS.supports('anchor-name: --a') && !('source' in ToggleEvent.prototype)) {
    hudToolsTrigger.style.anchorName = '--hud-tools-trigger';
    hudToolsPopover.style.positionAnchor = '--hud-tools-trigger';
  }
  const canHover = window.matchMedia('(hover: hover)');

  hudToolsTrigger.addEventListener('pointerenter', () => {
    if (!canHover.matches) return;
    clearTimeout(hudToolsCloseTimer);
    if (isHudToolsOpen()) return;
    clearTimeout(hudToolsOpenTimer);
    hudToolsOpenTimer = setTimeout(() => openHudToolsPopover(true), 65);
  });
  hudToolsTrigger.addEventListener('pointerleave', () => {
    if (!canHover.matches) return;
    scheduleHudToolsClose();
  });
  hudToolsPopover.addEventListener('pointerenter', () => {
    if (!canHover.matches) return;
    clearTimeout(hudToolsCloseTimer);
  });
  hudToolsPopover.addEventListener('pointerleave', () => {
    if (!canHover.matches) return;
    scheduleHudToolsClose();
  });

  hudToolsTrigger.addEventListener('pointerdown', () => {
    hudToolsPointerPress = true;
  });

  // If hover just opened the popover right before click, pin it open instead of immediately toggling shut
  hudToolsTrigger.addEventListener('click', (e) => {
    const justHovered = isHudToolsOpen() && !hudToolsPinned && (Date.now() - hudToolsOpenedByHoverAt < 450);
    if (justHovered) {
      e.preventDefault();
      hudToolsPinned = true;
      return;
    }
    if (!hudToolsPointerPress) {
      hudToolsEnterOnOpen = true;
    }
    hudToolsPointerPress = false;
    if (!('commandForElement' in HTMLButtonElement.prototype)) {
      if (isHudToolsOpen()) closeHudToolsPopover();
      else {
        hudToolsPinned = true;
        openHudToolsPopover(false);
      }
    } else if (!isHudToolsOpen()) {
      hudToolsPinned = true;
    } else {
      hudToolsPinned = false;
    }
  });

  hudToolsTrigger.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      hudToolsEnterOnOpen = true;
      hudToolsPinned = true;
      if (!isHudToolsOpen()) openHudToolsPopover(false);
      else hudToolsMenu?.querySelector('button')?.focus({ preventScroll: true });
    }
  });

  hudToolsPopover.addEventListener('toggle', (e) => {
    const open = e.newState === 'open';
    hudToolsTrigger.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) {
      closePowerPopover();
      positionHudToolsFallback();
      if (hudToolsEnterOnOpen) {
        hudToolsEnterOnOpen = false;
        hudToolsMenu?.querySelector('button')?.focus({ preventScroll: true });
      }
    } else {
      hudToolsPinned = false;
      hudToolsEnterOnOpen = false;
    }
  });

  hudToolsPopover.addEventListener('click', (e) => {
    if (e.target.closest('.hud-tool-item')) {
      closeHudToolsPopover();
    }
  });

  // Fallback for browsers without native focusgroup support
  if (hudToolsMenu && !('focusGroup' in HTMLElement.prototype)) {
    hudToolsMenu.setAttribute('role', 'menu');
    hudToolsMenu.querySelectorAll('button:not([role])').forEach((item) => {
      item.setAttribute('role', 'menuitem');
    });
    hudToolsMenu.addEventListener('keydown', (event) => {
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
      const items = [...hudToolsMenu.querySelectorAll('button')].filter(
        (item) => !item.disabled && item.getAttribute('aria-disabled') !== 'true'
      );
      const current = items.indexOf(document.activeElement);
      if (current < 0 || items.length === 0) return;
      const next = event.key === 'Home'
        ? 0
        : event.key === 'End'
          ? items.length - 1
          : (current + (event.key === 'ArrowUp' ? -1 : 1) + items.length) % items.length;
      event.preventDefault();
      event.stopImmediatePropagation();
      items[next].focus({ preventScroll: true });
    }, true);
  }
}
document.getElementById('btnCloseSysmon')?.addEventListener('click', () => closeSysmonCockpit(true));
document.getElementById('btnSmRefresh')?.addEventListener('click', () => {
  post('sysmon_get_snapshot');
  showToast('正在刷新硬件与进程遥测...');
});
document.getElementById('btnSmRestartExplorer')?.addEventListener('click', () => {
  showToast('🔄 正在安全重启 Windows 资源管理器...');
  post('sysmon_restart_explorer');
});
document.getElementById('btnSmNativeTaskmgr')?.addEventListener('click', () => {
  closeSysmonCockpit(false);
  post('open_system_action', { action: 'taskmgr' });
});
document.getElementById('sysmonModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'sysmonModal') closeSysmonCockpit(true);
});
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && document.getElementById('hidConflictDialog')) {
    e.preventDefault();
    document.getElementById('hidConflictDialog')?.remove();
    return;
  }
  if (e.key === 'Escape' && document.getElementById('sysmonModal')?.classList.contains('open')) {
    e.preventDefault();
    closeSysmonCockpit(true);
  }
});

// Master & Per-App Volume Mixer Events (40ms Coalesced Throttle + Global Pointer-Release Cooldown Lock)
const mixerDragState = {
  activeKey: null,
  cooldownUntilByKey: {},
  timersByKey: {},
  latestPayloadByKey: {},
};

function isMixerSliderLocked(key) {
  if (mixerDragState.activeKey === key) return true;
  return (mixerDragState.cooldownUntilByKey[key] || 0) > Date.now();
}

function isAnyAppMixerSliderLocked() {
  if (mixerDragState.activeKey && mixerDragState.activeKey !== '__master__') return true;
  const now = Date.now();
  return Object.entries(mixerDragState.cooldownUntilByKey).some(
    ([k, until]) => k !== '__master__' && until > now
  );
}

function flushMixerThrottleKey(key) {
  if (mixerDragState.timersByKey[key]) {
    clearTimeout(mixerDragState.timersByKey[key]);
    delete mixerDragState.timersByKey[key];
  }
  const item = mixerDragState.latestPayloadByKey[key];
  if (item) {
    delete mixerDragState.latestPayloadByKey[key];
    post(item.cmd, item.payload);
  }
}

function scheduleThrottledMixerPost(key, cmd, payload) {
  mixerDragState.latestPayloadByKey[key] = { cmd, payload };
  if (mixerDragState.timersByKey[key]) return;
  mixerDragState.timersByKey[key] = setTimeout(() => {
    delete mixerDragState.timersByKey[key];
    const latest = mixerDragState.latestPayloadByKey[key];
    if (latest) {
      delete mixerDragState.latestPayloadByKey[key];
      post(latest.cmd, latest.payload);
    }
  }, 40);
}

function releaseActiveMixerDrag() {
  const key = mixerDragState.activeKey;
  if (!key) return;
  mixerDragState.activeKey = null;
  mixerDragState.cooldownUntilByKey[key] = Date.now() + 420;
  flushMixerThrottleKey(key);
}
window.addEventListener('pointerup', releaseActiveMixerDrag);
window.addEventListener('pointercancel', releaseActiveMixerDrag);

const smMasterRangeEl = document.getElementById('smMasterRange');
if (smMasterRangeEl) {
  syncRangeCssVars(smMasterRangeEl);
  smMasterRangeEl.addEventListener('pointerdown', () => {
    mixerDragState.activeKey = '__master__';
  });
  smMasterRangeEl.addEventListener('input', () => {
    syncRangeCssVars(smMasterRangeEl);
    const v = Number(smMasterRangeEl.value);
    const lbl = document.getElementById('smMasterVal');
    if (lbl) lbl.textContent = `${v}%`;
    mixerDragState.cooldownUntilByKey['__master__'] = Date.now() + 420;
    scheduleThrottledMixerPost('__master__', 'mixer_set_master_volume', { volume: v, muted: false });
  });
  smMasterRangeEl.addEventListener('change', () => flushMixerThrottleKey('__master__'));
}
document.getElementById('smMasterMuteBtn')?.addEventListener('click', (e) => {
  const b = e.currentTarget;
  const nextMuted = b.dataset.muted !== '1';
  b.dataset.muted = nextMuted ? '1' : '0';
  b.classList.toggle('muted', nextMuted);
  b.textContent = nextMuted ? '🔇' : '🔊';
  mixerDragState.cooldownUntilByKey['__master__'] = Date.now() + 420;
  post('mixer_set_master_volume', { muted: nextMuted });
});
document.getElementById('smAudioDevStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-sm-dev]');
  if (!b) return;
  post('switch_audio_device', { target: b.dataset.smDev });
  setTimeout(() => post('sysmon_get_snapshot'), 260);
});
document.getElementById('smMixerList')?.addEventListener('pointerdown', (e) => {
  const rng = e.target.closest('input[data-sm-app-vol]');
  if (rng && rng.dataset.smAppVol) {
    mixerDragState.activeKey = rng.dataset.smAppVol;
  }
});
document.getElementById('smMixerList')?.addEventListener('input', (e) => {
  const rng = e.target.closest('input[data-sm-app-vol]');
  if (!rng) return;
  syncRangeCssVars(rng);
  const proc = rng.dataset.smAppVol;
  const v = Number(rng.value);
  const lbl = document.querySelector(`[data-sm-vol-lbl="${CSS.escape(proc)}"]`);
  if (lbl) lbl.textContent = `${v}%`;
  mixerDragState.cooldownUntilByKey[proc] = Date.now() + 420;
  scheduleThrottledMixerPost(proc, 'mixer_set_app_volume', { process: proc, volume: v, muted: false });
});
document.getElementById('smMixerList')?.addEventListener('change', (e) => {
  const rng = e.target.closest('input[data-sm-app-vol]');
  if (rng?.dataset.smAppVol) flushMixerThrottleKey(rng.dataset.smAppVol);
});
document.getElementById('smMixerList')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-sm-app-mute]');
  if (!b) return;
  const proc = b.dataset.smAppMute;
  const nextMuted = b.dataset.muted !== '1';
  b.dataset.muted = nextMuted ? '1' : '0';
  b.classList.toggle('muted', nextMuted);
  b.textContent = nextMuted ? '🔇' : '🔊';
  mixerDragState.cooldownUntilByKey[proc] = Date.now() + 420;
  post('mixer_set_app_volume', { process: proc, muted: nextMuted });
});

function showPeripheralDriverConflictDialog(msg) {
  document.getElementById('hidConflictDialog')?.remove();
  const wrap = document.createElement('div');
  wrap.id = 'hidConflictDialog';
  wrap.className = 'hid-conflict-backdrop';
  const conflictName = msg.conflict_name || '本地外设驱动';
  const drvName = msg.name || '外设网页驱动';
  const pidCnt = Array.isArray(msg.conflict_pids) ? msg.conflict_pids.length : 1;
  wrap.innerHTML = `
    <div class="hid-conflict-card" role="alertdialog" aria-modal="true">
      <div class="hid-conflict-title">🔌 检测到本地驱动正在占用 HID 通道</div>
      <div class="hid-conflict-desc">
        后台正在运行 <strong>${escapeHtml(conflictName)}</strong>（${pidCnt} 个进程）。<br/>
        桌面端驱动通常会独占 USB HID 句柄，导致打开「${escapeHtml(drvName)}」网页时搜不到设备或连接失败。
      </div>
      <div class="hid-conflict-actions">
        <button type="button" class="hid-conflict-btn" data-hid-act="cancel">取消</button>
        <button type="button" class="hid-conflict-btn" data-hid-act="ignore">直接打开网页</button>
        <button type="button" class="hid-conflict-btn primary" data-hid-act="kill">⚡ 一键退出本地驱动并打开</button>
      </div>
    </div>`;
  wrap.addEventListener('click', (e) => {
    if (e.target === wrap) { wrap.remove(); return; }
    const btn = e.target.closest('[data-hid-act]');
    if (!btn) return;
    const act = btn.dataset.hidAct;
    wrap.remove();
    if (act === 'kill') {
      post('open_peripheral_driver', { url: msg.url, name: msg.name, kill_conflict: true });
    } else if (act === 'ignore') {
      post('open_peripheral_driver', { url: msg.url, name: msg.name, ignore_conflict: true });
    }
  });
  document.body.appendChild(wrap);
  wrap.querySelector('[data-hid-act="kill"]')?.focus();
}

// Tray Residents list inside Cockpit
document.getElementById('smTrayList')?.addEventListener('click', (e) => {
  const trays = Array.isArray(state.sysmon?.tray_residents) ? state.sysmon.tray_residents : [];
  const wakeBtn = e.target.closest('[data-sm-tray-wake]');
  if (wakeBtn) {
    const t = trays[Number(wakeBtn.dataset.smTrayWake)];
    if (t) {
      closeSysmonCockpit(false);
      post('tray_wake', { exe_path: t.exe_path, hidden_hwnd: t.hidden_hwnd, label: t.display_name });
    }
    return;
  }
  const quitBtn = e.target.closest('[data-sm-tray-quit]');
  if (quitBtn) {
    const t = trays[Number(quitBtn.dataset.smTrayQuit)];
    if (t) {
      post('tray_quit', {
        pids: t.pids || [],
        label: t.display_name,
        force: Boolean(e.shiftKey),
        from_cockpit: true,
      });
    }
  }
});

// Process Filter, Search, Sort (Invoker Command + Click Fallback) & Kill
document.getElementById('smProcFilters')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-smf]');
  if (!b) return;
  state.sysmonFilter = b.dataset.smf || 'all';
  document.querySelectorAll('#smProcFilters .sm-fpill').forEach(p => p.classList.toggle('active', p === b));
  renderSysmonProcessTable();
});
document.getElementById('smProcSearch')?.addEventListener('input', (e) => {
  state.sysmonQuery = e.target.value || '';
  renderSysmonProcessTable();
});
const smProcTableEl = document.getElementById('smProcTable');
function handleSmTableSort(button) {
  const th = button?.closest('th');
  if (!th || !smProcTableEl) return;
  const col = th.dataset.col || 'mem';
  const nextDir = th.getAttribute('aria-sort') === 'ascending' ? 'descending' : 'ascending';
  for (const h of smProcTableEl.tHead.rows[0].cells) h.removeAttribute('aria-sort');
  th.setAttribute('aria-sort', nextDir);
  state.sysmonSort = { col, dir: nextDir };
  renderSysmonProcessTable();
  const statusEl = document.getElementById('smProcStatus');
  if (statusEl) statusEl.textContent = `已按${button.textContent.trim()}${nextDir === 'ascending' ? '升序' : '降序'}排列`;
}
if (smProcTableEl) {
  smProcTableEl.addEventListener('command', (e) => {
    if (e.command === '--sort') handleSmTableSort(e.source);
  });
  if (!('commandForElement' in HTMLButtonElement.prototype)) {
    for (const btn of smProcTableEl.tHead.querySelectorAll('button[command="--sort"]')) {
      btn.addEventListener('click', () => handleSmTableSort(btn));
    }
  }
}
document.getElementById('smProcTbody')?.addEventListener('click', (e) => {
  const expBtn = e.target.closest('[data-sm-exp]');
  if (expBtn) {
    const gid = expBtn.dataset.smExp;
    if (state.sysmonExpanded.has(gid)) state.sysmonExpanded.delete(gid);
    else state.sysmonExpanded.add(gid);
    renderSysmonProcessTable();
    return;
  }
  const killBtn = e.target.closest('[data-sm-kill]');
  if (killBtn) {
    const gid = killBtn.dataset.smKill;
    const grp = (state.sysmon?.processes || []).find(p => p.group_id === gid);
    const force = Boolean(e.shiftKey) || killBtn.dataset.smForce === '1' || Boolean(grp?.is_hung);
    if (grp && grp.can_kill) {
      if (state.sysmonForceArmed) delete state.sysmonForceArmed[gid];
      post('sysmon_kill_group', { pids: grp.pids, label: grp.display_name, group_id: gid, force });
    }
    return;
  }
  const killPid = e.target.closest('[data-sm-kill-pid]');
  if (killPid) {
    const pid = Number(killPid.dataset.smKillPid);
    const force = Boolean(e.shiftKey) || killPid.dataset.smForce === '1';
    if (pid > 0) {
      if (state.sysmonForceArmedPids) delete state.sysmonForceArmedPids[pid];
      post('sysmon_kill_group', { pids: [pid], label: killPid.dataset.smKillName || `PID ${pid}`, force });
    }
  }
});

post('init');
post('list_audio_devices');
setTimeout(() => { post('vpn_get_snapshot'); post('list_running_windows'); post('notif_get_all'); }, 450);
setInterval(() => {
  if (!state.deckPaused) post('vpn_get_snapshot');
}, 30000);

// ===== 1. Alt+G Network & Ports Tab =====
state.sysmonPorts = [];
state.sysmonPortsFilter = 'all';
state.sysmonPortsQuery = '';

function renderSysmonPortsTable() {
  const list = Array.isArray(state.sysmonPorts) ? state.sysmonPorts : [];
  const badge = document.getElementById('smPortsBadge');
  const listenCnt = list.filter(p => p.state === 'LISTEN').length;
  if (badge) badge.textContent = String(listenCnt);
  const tbody = document.getElementById('smPortsTbody');
  if (!tbody) return;
  const f = state.sysmonPortsFilter || 'all';
  const q = (state.sysmonPortsQuery || '').trim().toLowerCase();
  const filtered = list.filter(p => {
    if (f !== 'all' && p.state !== f) return false;
    if (!q) return true;
    return String(p.local_port).includes(q)
      || (p.display_name || '').toLowerCase().includes(q)
      || (p.process_name || '').toLowerCase().includes(q)
      || (p.remote_addr || '').toLowerCase().includes(q);
  });
  tbody.innerHTML = filtered.slice(0, 120).map(p => `
    <tr>
      <td><span class="sm-proc-tag ${p.state === 'LISTEN' ? 'tray' : p.state === 'ESTABLISHED' ? 'fg' : ''}">${escapeHtml(p.protocol)} · ${escapeHtml(p.state)}</span></td>
      <td><strong style="color:#7dd3fc;">:${p.local_port}</strong> <span style="opacity:.52;font-size:11px;">${escapeHtml(p.local_addr)}</span></td>
      <td style="opacity:.74;font-size:11.5px;">${p.remote_port ? `${escapeHtml(p.remote_addr)}:${p.remote_port}` : escapeHtml(p.remote_addr)}</td>
      <td>${escapeHtml(p.display_name)} <span style="opacity:.52;font-size:11px;">PID ${p.pid}</span></td>
      <td><button type="button" class="sm-mini-btn danger" data-port-kill-pid="${p.pid}" data-port-kill-name="${escapeHtml(p.display_name)}" ${p.can_kill ? '' : 'disabled'}>结束</button></td>
    </tr>`).join('') || `<tr><td colspan="5" class="sm-empty">没有匹配的网络端口</td></tr>`;
}

document.getElementById('smPortsFilters')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-smpf]');
  if (!b) return;
  state.sysmonPortsFilter = b.dataset.smpf || 'all';
  document.querySelectorAll('#smPortsFilters .sm-fpill').forEach(x => x.classList.toggle('active', x === b));
  renderSysmonPortsTable();
});
document.getElementById('smPortsSearch')?.addEventListener('input', (e) => {
  state.sysmonPortsQuery = e.target.value || '';
  renderSysmonPortsTable();
});
document.getElementById('btnSmPortsRefresh')?.addEventListener('click', () => post('sysmon_list_ports'));
document.getElementById('smPortsTbody')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-port-kill-pid]');
  if (!b) return;
  const pid = Number(b.dataset.portKillPid);
  if (pid > 0) {
    post('sysmon_kill_group', { pids: [pid], label: b.dataset.portKillName || `PID ${pid}`, force: true });
    setTimeout(() => post('sysmon_list_ports'), 360);
  }
});

// ===== 2. VisionOS Instant File Hub (Alt+E + Spacebar QuickLook + Disk Radar + Spotlight File Search) =====
state.fhDrives = [];
state.fhPins = [];
state.fhPath = '';
state.fhEntries = [];
state.fhHistory = [];
state.fhSelectedIdx = 0;
state.fhRadarMode = false;
state.fhRadarItems = [];
state.spotlightFileQuery = '';
state.spotlightFileHits = [];
let spFileSearchTimer = null;

function scheduleSpotlightFileSearch(q) {
  if (state.spotlightFileQuery === q) return;
  if (spFileSearchTimer) clearTimeout(spFileSearchTimer);
  spFileSearchTimer = setTimeout(() => {
    post('fh_search', { query: q, from_spotlight: true });
  }, 180);
}

function fhKindIcon(kind) {
  switch (kind) {
    case 'dir': return '📁';
    case 'image': return '🖼️';
    case 'video': return '🎬';
    case 'audio': return '🎵';
    case 'pdf': return '📕';
    case 'text': return '📝';
    case 'archive': return '🗜️';
    case 'exe': return '⚡';
    default: return '📄';
  }
}

function formatBytes(b) {
  const n = Number(b || 0);
  if (n >= 1024 ** 3) return `${(n / 1024 ** 3).toFixed(2)} GB`;
  if (n >= 1024 ** 2) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  if (n >= 1024) return `${Math.round(n / 1024)} KB`;
  return `${n} B`;
}

const FH_RENDER_PAGE_SIZE = 300;
state.fhRenderLimit = FH_RENDER_PAGE_SIZE;
state.fhOpenedFromHotkey = false;

function openFileHub(initialPath = '', fromHotkey = false) {
  closeHudToolsPopover();
  const modal = document.getElementById('fileHubModal');
  if (!modal) return;
  closeAllFloatingModals('fileHubModal');
  state.fhOpenedFromHotkey = !!fromHotkey;
  state.fhRenderLimit = FH_RENDER_PAGE_SIZE;
  modal.classList.add('open');
  post('fh_init', { path: initialPath || state.fhPath || '' });
}

function closeFileHub(restorePrev = false) {
  closeFileHubQuickLook();
  const modal = document.getElementById('fileHubModal');
  const wasOpen = modal?.classList.contains('open');
  modal?.classList.remove('open');
  const shouldRestore = !!(wasOpen && restorePrev && state.fhOpenedFromHotkey);
  state.fhOpenedFromHotkey = false;
  if (wasOpen) post('fh_closed', { restore_prev: shouldRestore });
}

function renderFileHubAll() {
  const pinsEl = document.getElementById('fhPins');
  if (pinsEl) {
    pinsEl.innerHTML = (state.fhPins || []).map(p => `
      <button type="button" class="fh-pin-btn ${state.fhPath.toLowerCase() === p.path.toLowerCase() ? 'active' : ''}" data-fh-go="${escapeHtml(p.path)}">
        <span>${escapeHtml(p.icon)}</span><span>${escapeHtml(p.name)}</span>
      </button>`).join('');
  }
  const drvEl = document.getElementById('fhDrives');
  if (drvEl) {
    drvEl.innerHTML = (state.fhDrives || []).map(d => `
      <button type="button" class="fh-drive-card" data-fh-go="${escapeHtml(d.path)}">
        <div class="fh-drive-top"><span>${escapeHtml(d.label)}</span><span style="opacity:.7">${d.free_gb} GB 空</span></div>
        <div class="fh-drive-bar"><div class="fh-drive-fill ${d.used_pct >= 85 ? 'warn' : ''}" style="width:${Math.min(100, d.used_pct)}%"></div></div>
      </button>`).join('');
  }
  renderFileHubMain();
}

function renderFileHubCrumbs() {
  const box = document.getElementById('fhCrumbs');
  if (!box) return;
  const raw = (state.fhPath || '').replace(/\\+$/, '');
  if (!raw) { box.innerHTML = ''; return; }
  const parts = raw.split('\\').filter(Boolean);
  let acc = '';
  box.innerHTML = parts.map((seg, i) => {
    acc = i === 0 ? `${seg}\\` : `${acc}${seg}\\`;
    return `${i > 0 ? '<span class="fh-crumb-sep">›</span>' : ''}<button type="button" class="fh-crumb" data-fh-go="${escapeHtml(acc)}">${escapeHtml(seg)}</button>`;
  }).join('');
}

function renderFileHubMain(isSearch = false, keepLimit = false) {
  renderFileHubCrumbs();
  document.getElementById('fhRadarPane')?.classList.add('hidden');
  const listEl = document.getElementById('fhList');
  if (!listEl) return;
  listEl.classList.remove('hidden');
  if (!keepLimit) state.fhRenderLimit = FH_RENDER_PAGE_SIZE;
  const items = Array.isArray(state.fhEntries) ? state.fhEntries : [];
  if (items.length === 0) {
    listEl.innerHTML = `<div class="sm-empty">${isSearch ? '未找到匹配文件' : '该文件夹为空'}</div>`;
    return;
  }
  const limit = Math.max(FH_RENDER_PAGE_SIZE, state.fhRenderLimit || FH_RENDER_PAGE_SIZE);
  const visibleItems = items.slice(0, limit);
  const remaining = items.length - visibleItems.length;
  const moreHtml = remaining > 0
    ? `<button type="button" class="fh-load-more-btn" data-fh-load-more="1">加载更多（剩余 ${remaining} 项）</button>`
    : '';
  listEl.innerHTML = visibleItems.map((f, i) => `
    <div class="fh-row ${i === state.fhSelectedIdx ? 'selected' : ''}" data-fh-idx="${i}">
      <span class="fh-ico">${fhKindIcon(f.kind)}</span>
      <span class="fh-name" title="${escapeHtml(f.path)}">${escapeHtml(f.name)}</span>
      <span class="fh-size">${f.is_dir ? '文件夹' : formatBytes(f.size_bytes)}</span>
      <div class="fh-acts">
        ${f.is_dir ? '' : `<button type="button" class="sm-mini-btn" data-fh-ql="${i}" title="空格秒预览">预览</button>`}
        <button type="button" class="sm-mini-btn" data-fh-ren="${i}" title="重命名">改名</button>
        <button type="button" class="sm-mini-btn" data-fh-rev="${i}" title="在资源管理器定位">定位</button>
        <button type="button" class="sm-mini-btn danger" data-fh-del="${i}" title="移入回收站">删</button>
      </div>
    </div>`).join('') + moreHtml;
}

function renderFileHubRadar() {
  document.getElementById('fhList')?.classList.add('hidden');
  const pane = document.getElementById('fhRadarPane');
  if (!pane) return;
  pane.classList.remove('hidden');
  const items = Array.isArray(state.fhRadarItems) ? state.fhRadarItems : [];
  pane.innerHTML = items.length === 0
    ? `<div class="sm-empty">没有可统计的项目</div>`
    : `<div style="font-size:12px;color:#93c5fd;padding:4px 8px 10px;">📡 当前目录磁盘空间占用排行（点击文件夹钻取）</div>` + items.map(it => `
      <div class="fh-radar-row" data-fh-radar-go="${escapeHtml(it.path)}" data-fh-radar-dir="${it.is_dir ? '1' : '0'}">
        <div class="fh-radar-top">
          <span>${it.is_dir ? '📁' : '📄'} ${escapeHtml(it.name)}</span>
          <strong>${formatBytes(it.size_bytes)} (${it.pct}%)</strong>
        </div>
        <div class="fh-drive-bar"><div class="fh-drive-fill ${it.pct >= 35 ? 'warn' : ''}" style="width:${Math.max(2, Math.min(100, it.pct))}%"></div></div>
      </div>`).join('');
}

function renderFileHubQuickLook(prev) {
  const ql = document.getElementById('fhQuickLook');
  const nameEl = document.getElementById('fhQlName');
  const body = document.getElementById('fhQlBody');
  if (!ql || !body || !prev) return;
  ql.dataset.path = prev.path || '';
  if (nameEl) nameEl.textContent = `${fhKindIcon(prev.kind)} ${prev.name} · ${formatBytes(prev.size_bytes)}`;
  if (prev.kind === 'image' && prev.stream_url) {
    body.innerHTML = `<img src="${escapeHtml(prev.stream_url)}" alt="${escapeHtml(prev.name)}" />`;
  } else if (prev.kind === 'video' && prev.stream_url) {
    body.innerHTML = `<video src="${escapeHtml(prev.stream_url)}" controls autoplay></video>`;
  } else if (prev.kind === 'audio' && prev.stream_url) {
    body.innerHTML = `<audio src="${escapeHtml(prev.stream_url)}" controls autoplay style="width:80%"></audio>`;
  } else if (prev.kind === 'pdf' && prev.stream_url) {
    body.innerHTML = `<iframe src="${escapeHtml(prev.stream_url)}"></iframe>`;
  } else if (prev.kind === 'text' && typeof prev.text_content === 'string') {
    body.innerHTML = `<pre>${escapeHtml(prev.text_content)}${prev.truncated ? '\n\n...（仅预览前 64 KB）' : ''}</pre>`;
  } else {
    body.innerHTML = `<div class="sm-empty">该文件类型暂不支持内联预览，点击右上角「默认程序打开」</div>`;
  }
  ql.classList.remove('hidden');
}

function closeFileHubQuickLook() {
  const ql = document.getElementById('fhQuickLook');
  if (!ql) return;
  ql.classList.add('hidden');
  const body = document.getElementById('fhQlBody');
  if (body) body.innerHTML = '';
}

document.getElementById('btnQuickFileHub')?.addEventListener('click', () => openFileHub('', false));
document.getElementById('btnCloseFileHub')?.addEventListener('click', () => closeFileHub(true));
document.getElementById('fileHubModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'fileHubModal') closeFileHub(true);
  const go = e.target.closest('[data-fh-go]');
  if (go) { post('fh_list', { path: go.dataset.fhGo }); return; }
  const rgo = e.target.closest('[data-fh-radar-go]');
  if (rgo && rgo.dataset.fhRadarDir === '1') { post('fh_list', { path: rgo.dataset.fhRadarGo }); }
});
document.getElementById('btnFhBack')?.addEventListener('click', () => {
  const prev = state.fhHistory.pop();
  if (prev) post('fh_list', { path: prev });
});
document.getElementById('btnFhUp')?.addEventListener('click', () => {
  const clean = (state.fhPath || '').replace(/\\+$/, '');
  const idx = clean.lastIndexOf('\\');
  if (idx > 0) post('fh_list', { path: clean.slice(0, idx + 1) });
});
document.getElementById('btnFhOpenExplorer')?.addEventListener('click', () => {
  if (state.fhPath) {
    const p = state.fhPath;
    closeFileHub(false);
    post('fh_reveal', { path: p });
  }
});
document.getElementById('btnFhRadar')?.addEventListener('click', () => {
  if (!state.fhPath) return;
  if (state.fhRadarMode) { state.fhRadarMode = false; renderFileHubMain(); return; }
  showToast('📡 正在扫描当前目录磁盘占用...');
  post('fh_radar', { path: state.fhPath });
});
document.getElementById('btnFhMkdir')?.addEventListener('click', async () => {
  if (!state.fhPath) return;
  const parentDir = state.fhPath;
  const name = await openDeckPrompt({
    title: '新建文件夹',
    defaultValue: '新建文件夹',
    placeholder: '请输入文件夹名称...',
  });
  if (name && name.trim()) post('fh_mkdir', { parent: parentDir, name: name.trim() });
});
let fhSearchTimer = null;
document.getElementById('fhSearchInput')?.addEventListener('input', (e) => {
  const q = (e.target.value || '').trim();
  if (fhSearchTimer) clearTimeout(fhSearchTimer);
  if (!q) { post('fh_list', { path: state.fhPath }); return; }
  fhSearchTimer = setTimeout(() => post('fh_search', { query: q, root: state.fhPath }), 220);
});
document.getElementById('fhSearchInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    const q = (e.target.value || '').trim();
    if (q) post('fh_search', { query: q }); // Global user-roots search on Enter!
  }
});
document.getElementById('fhList')?.addEventListener('click', async (e) => {
  const more = e.target.closest('[data-fh-load-more]');
  if (more) {
    e.stopPropagation();
    state.fhRenderLimit = (state.fhRenderLimit || FH_RENDER_PAGE_SIZE) + FH_RENDER_PAGE_SIZE;
    renderFileHubMain(false, true);
    return;
  }
  const ql = e.target.closest('[data-fh-ql]');
  if (ql) { e.stopPropagation(); const f = state.fhEntries[Number(ql.dataset.fhQl)]; if (f) post('fh_preview', { path: f.path }); return; }
  const ren = e.target.closest('[data-fh-ren]');
  if (ren) {
    e.stopPropagation();
    const f = state.fhEntries[Number(ren.dataset.fhRen)];
    if (f) {
      const parentDir = state.fhPath;
      const next = await openDeckPrompt({
        title: '重命名项目',
        defaultValue: f.name,
        placeholder: '输入新名称...',
      });
      if (next && next.trim() && next.trim() !== f.name) post('fh_rename', { path: f.path, new_name: next.trim(), parent: parentDir });
    }
    return;
  }
  const rev = e.target.closest('[data-fh-rev]');
  if (rev) {
    e.stopPropagation();
    const f = state.fhEntries[Number(rev.dataset.fhRev)];
    if (f) { closeFileHub(false); post('fh_reveal', { path: f.path }); }
    return;
  }
  const del = e.target.closest('[data-fh-del]');
  if (del) { e.stopPropagation(); const f = state.fhEntries[Number(del.dataset.fhDel)]; if (f) post('fh_delete_trash', { path: f.path, parent: state.fhPath }); return; }
  const row = e.target.closest('[data-fh-idx]');
  if (!row) return;
  state.fhSelectedIdx = Number(row.dataset.fhIdx);
  document.querySelectorAll('#fhList .fh-row').forEach((r, idx) => r.classList.toggle('selected', idx === state.fhSelectedIdx));
});
document.getElementById('fhList')?.addEventListener('dblclick', (e) => {
  const row = e.target.closest('[data-fh-idx]');
  if (!row) return;
  const f = state.fhEntries[Number(row.dataset.fhIdx)];
  if (!f) return;
  if (f.is_dir) post('fh_list', { path: f.path });
  else { closeFileHub(false); post('fh_open', { path: f.path }); }
});
document.getElementById('btnFhQlClose')?.addEventListener('click', closeFileHubQuickLook);
document.getElementById('btnFhQlOpen')?.addEventListener('click', () => {
  const p = document.getElementById('fhQuickLook')?.dataset.path;
  if (p) { closeFileHub(false); post('fh_open', { path: p }); }
});

// ===== 3. VisionOS Control Center (Wi-Fi · Bluetooth · Power Mode · Hardware Mic Mute) =====
state.cc = null;
function openControlCenter() {
  closeHudToolsPopover();
  const modal = document.getElementById('controlCenterModal');
  if (!modal) return;
  closeAllFloatingModals('controlCenterModal');
  modal.classList.add('open');
  post('cc_get_snapshot');
}
function closeControlCenter() {
  document.getElementById('controlCenterModal')?.classList.remove('open');
}
function renderControlCenter() {
  const c = state.cc;
  if (!c) return;
  const micBtn = document.getElementById('btnCcMicToggle');
  if (micBtn) {
    micBtn.classList.toggle('is-muted', !!c.mic_muted);
    micBtn.dataset.muted = c.mic_muted ? '1' : '0';
  }
  const micIco = document.getElementById('ccMicIco');
  if (micIco) micIco.textContent = c.mic_muted ? '🔇' : '🎙';
  const micSub = document.getElementById('ccMicSub');
  if (micSub) micSub.textContent = !c.mic_available ? '未检测到麦克风' : (c.mic_muted ? '硬件已静音 · 点击恢复' : '正常收音中 · 点击一键闭麦');
  const micPill = document.getElementById('ccMicPill');
  if (micPill) micPill.textContent = !c.mic_available ? '无设备' : (c.mic_muted ? '已闭麦' : '开启');

  document.querySelectorAll('#ccPowerSeg [data-pmode]').forEach(b => {
    b.classList.toggle('active', b.dataset.pmode === c.power_mode);
  });

  const w = c.wifi || {};
  const wBadge = document.getElementById('ccWifiBadge');
  if (wBadge) wBadge.textContent = w.connected ? `${w.ssid} · ${w.signal_pct}%` : '未连接 Wi-Fi';
  const wList = document.getElementById('ccWifiList');
  if (wList) {
    const nets = Array.isArray(w.networks) ? w.networks : [];
    wList.innerHTML = nets.length === 0
      ? `<div class="sm-empty">${w.connected ? `已连接：${escapeHtml(w.ssid)}` : '未扫描到附近 Wi-Fi（可能正在使用有线网）'}</div>`
      : nets.slice(0, 14).map(n => `
        <div class="cc-row ${n.connected ? 'active' : ''}">
          <div><div class="cc-row-name">${escapeHtml(n.ssid)}</div><div class="cc-row-sub">信号 ${n.signal_pct}% · ${escapeHtml(n.auth || 'Wi-Fi')}</div></div>
          ${n.connected ? `<span class="sm-proc-tag tray">已连接</span>` : `<button type="button" class="sm-mini-btn" data-cc-wifi="${escapeHtml(n.ssid)}">连接</button>`}
        </div>`).join('');
  }

  const btList = document.getElementById('ccBtList');
  if (btList) {
    const devs = Array.isArray(c.bluetooth) ? c.bluetooth : [];
    btList.innerHTML = devs.length === 0
      ? `<div class="sm-empty">暂未检测到已配对蓝牙外设</div>`
      : devs.map(d => `
        <div class="cc-row ${d.connected ? 'active' : ''}">
          <div>
            <div class="cc-row-name">${escapeHtml(d.name)}</div>
            <div class="cc-row-sub">${d.connected ? '已连接' : '已配对（待机）'}${typeof d.battery_pct === 'number' ? ` · 🔋 电量 ${d.battery_pct}%` : ''}</div>
          </div>
          ${typeof d.battery_pct === 'number' ? `<span class="sm-proc-tag ${d.battery_pct <= 20 ? 'hung' : 'tray'}">${d.battery_pct}%</span>` : `<span class="sm-proc-tag">${d.connected ? '在线' : '待机'}</span>`}
        </div>`).join('');
  }
}
document.getElementById('btnQuickControlCenter')?.addEventListener('click', openControlCenter);
document.getElementById('btnCloseControlCenter')?.addEventListener('click', closeControlCenter);
document.getElementById('controlCenterModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'controlCenterModal') closeControlCenter();
});
document.getElementById('btnCcRefresh')?.addEventListener('click', () => post('cc_get_snapshot'));
document.getElementById('btnCcMicToggle')?.addEventListener('click', (e) => {
  const nextMuted = e.currentTarget.dataset.muted !== '1';
  post('cc_set_mic_mute', { muted: nextMuted });
});
document.getElementById('ccPowerSeg')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-pmode]');
  if (b) post('cc_set_power_mode', { mode: b.dataset.pmode });
});
document.getElementById('ccWifiList')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-cc-wifi]');
  if (b) post('cc_connect_wifi', { ssid: b.dataset.ccWifi });
});
document.getElementById('btnCcOpenBtSys')?.addEventListener('click', () => {
  closeControlCenter();
  post('open_system_action', { action: 'bluetooth' });
});

// ===== 4. VisionOS System Notification Center & Gaming DND =====
state.sysNotifs = [];
state.notifDndManual = false;
state.notifDndGaming = false;
state.notifUnread = 0;

function updateNotifBadge() {
  const el = document.getElementById('hudToolsNotifCnt');
  if (el) el.innerHTML = state.notifUnread > 0 ? `<kbd style="color:#fcd34d;">${state.notifUnread}</kbd>` : '';
}
function showLiveNotifBubble(n) {
  const stack = document.getElementById('liveNotifStack');
  if (!stack || !n) return;
  const el = document.createElement('div');
  el.className = 'notif-live-bubble';
  el.innerHTML = `<div class="notif-card-top"><span>${escapeHtml(n.app_name || '通知')}</span><span>刚刚</span></div><div class="notif-card-title">${escapeHtml(n.title || '')}</div>${n.body ? `<div class="notif-card-body">${escapeHtml(n.body)}</div>` : ''}`;
  el.addEventListener('click', () => { el.remove(); openNotifDrawer(); });
  stack.prepend(el);
  setTimeout(() => el.remove(), 5200);
}
function openNotifDrawer() {
  closeHudToolsPopover();
  closeAllFloatingModals('notifModal');
  state.notifUnread = 0;
  updateNotifBadge();
  document.getElementById('notifModal')?.classList.add('open');
  post('notif_get_all');
}
function closeNotifDrawer() {
  document.getElementById('notifModal')?.classList.remove('open');
}
function renderNotifDrawer() {
  const dndBtn = document.getElementById('btnNotifDndToggle');
  if (dndBtn) {
    dndBtn.classList.toggle('on', !!state.notifDndManual);
    dndBtn.setAttribute('aria-checked', state.notifDndManual ? 'true' : 'false');
    dndBtn.textContent = state.notifDndManual ? '🔕 免打扰：开' : '🔕 免打扰：关';
  }
  const sub = document.getElementById('notifDndSub');
  if (sub) {
    sub.textContent = state.notifDndGaming
      ? '🎮 当前在游戏桌面（Alt+2），已自动静默收纳通知'
      : state.notifDndManual ? '🔕 手动免打扰已开启，新通知静默收纳' : '实时收纳 Windows 系统与应用通知';
  }
  const box = document.getElementById('notifList');
  if (!box) return;
  const items = Array.isArray(state.sysNotifs) ? state.sysNotifs : [];
  box.innerHTML = items.length === 0
    ? `<div class="sm-empty">暂无最近系统通知</div>`
    : items.map(n => `
      <div class="notif-card">
        <div class="notif-card-top"><span>${escapeHtml(n.app_name)}</span><span>${formatRelTime(n.arrived_ts)}</span></div>
        <div class="notif-card-title">${escapeHtml(n.title)}</div>
        ${n.body ? `<div class="notif-card-body">${escapeHtml(n.body)}</div>` : ''}
      </div>`).join('');
}
document.getElementById('btnQuickNotif')?.addEventListener('click', openNotifDrawer);
document.getElementById('btnCloseNotif')?.addEventListener('click', closeNotifDrawer);
document.getElementById('notifModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'notifModal') closeNotifDrawer();
});
document.getElementById('btnNotifDndToggle')?.addEventListener('click', () => {
  post('notif_set_dnd', { enabled: !state.notifDndManual });
});
document.getElementById('btnNotifRefresh')?.addEventListener('click', () => post('notif_get_all'));
document.getElementById('btnNotifMarkRead')?.addEventListener('click', () => {
  state.notifUnread = 0;
  updateNotifBadge();
  showToast('✅ 已全部标为已读');
});

// ===== 5. VisionOS Visual Window Snap HUD (Alt+W) =====
state.snapTargetHwnd = 0;
function openSnapHud(hwnd, title) {
  closeHudToolsPopover();
  const modal = document.getElementById('snapHudModal');
  if (!modal) return;
  closeAllFloatingModals('snapHudModal');
  state.snapTargetHwnd = hwnd || (state.runningWindows?.[0]?.hwnd || 0);
  const sel = document.getElementById('snapWinSelect');
  if (sel) {
    const wins = Array.isArray(state.runningWindows) ? state.runningWindows : [];
    const prettyProc = (p) => {
      const low = String(p || '').replace(/\.exe$/i, '').toLowerCase();
      const map = {
        qqmusic: 'QQ音乐', cloudmusic: '网易云音乐', weixin: '微信', wechat: '微信',
        chrome: 'Chrome', msedge: 'Edge', code: 'VS Code', antigravity: 'Antigravity',
        wegame: 'WeGame', 'clash-verge': 'Clash Verge', explorer: '资源管理器',
      };
      return map[low] || String(p || '').replace(/\.exe$/i, '');
    };
    const fmtWin = (w) => {
      const app = prettyProc(w.process_name);
      const t = String(w.title || '').trim();
      if (!app || t.toLowerCase().includes(app.toLowerCase())) return t || app;
      return `[${app}] ${t}`;
    };
    const opts = wins.map(w => `<option value="${w.hwnd}" ${w.hwnd === state.snapTargetHwnd ? 'selected' : ''}>${escapeHtml(fmtWin(w))}</option>`);
    if (state.snapTargetHwnd && !wins.some(w => w.hwnd === state.snapTargetHwnd)) {
      opts.unshift(`<option value="${state.snapTargetHwnd}" selected>${escapeHtml(title || '当前活动窗口')}</option>`);
    }
    sel.innerHTML = opts.join('') || `<option value="0">暂无可分屏窗口</option>`;
  }
  const lbl = document.getElementById('snapTargetLabel');
  if (lbl) lbl.textContent = title ? `当前目标：${title} · 点击区域或按 1-9 秒速分屏` : '点击任意布局区域或按数字键 1-9 秒速吸附';
  modal.classList.add('open');
}
function closeSnapHud() {
  document.getElementById('snapHudModal')?.classList.remove('open');
}
function applySnapChoice(layout) {
  const sel = document.getElementById('snapWinSelect');
  const hwnd = Number(sel?.value || state.snapTargetHwnd || 0);
  closeSnapHud();
  post('snap_apply_layout', { hwnd, layout });
}
document.getElementById('btnQuickSnapHud')?.addEventListener('click', () => {
  closeHudToolsPopover();
  post('snap_open_hud');
});
document.getElementById('btnCloseSnapHud')?.addEventListener('click', closeSnapHud);
document.getElementById('snapHudModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'snapHudModal') closeSnapHud();
});
document.getElementById('snapZoneGrid')?.addEventListener('click', (e) => {
  const c = e.target.closest('[data-snap]');
  if (c) applySnapChoice(c.dataset.snap);
});

// ===== 6. VisionOS LAN Phone <-> PC Instant Share =====
state.lanShare = null;
function openLanShareModal() {
  closeHudToolsPopover();
  closeAllFloatingModals('lanShareModal');
  document.getElementById('lanShareModal')?.classList.add('open');
  post('lan_share_status');
}
function closeLanShareModal() {
  document.getElementById('lanShareModal')?.classList.remove('open');
}
function renderLanShare() {
  const st = state.lanShare;
  if (!st) return;
  const toggleBtn = document.getElementById('btnLanToggle');
  if (toggleBtn) {
    toggleBtn.textContent = st.running ? '关闭局域网快传' : '开启局域网快传';
    toggleBtn.classList.toggle('accent', !st.running);
  }
  const qr = document.getElementById('lanQrBox');
  if (qr) {
    qr.innerHTML = st.running && st.qr_svg
      ? st.qr_svg
      : `<div class="sm-empty">点击右上角「开启局域网快传」生成专属二维码</div>`;
  }
  const urlEl = document.getElementById('lanUrlText');
  if (urlEl) urlEl.textContent = st.running ? st.url : '未开启（端口零暴露）';
  const items = Array.isArray(st.items) ? st.items : [];
  const cnt = document.getElementById('lanCountBadge');
  if (cnt) cnt.textContent = String(items.length);
  const list = document.getElementById('lanItemsList');
  if (list) {
    list.innerHTML = items.length === 0
      ? `<div class="sm-empty">扫码后，手机发来的照片/文件/文字会实时出现在这里</div>`
      : items.map(it => `
        <div class="lan-item-row">
          <div style="min-width:0;flex:1;">
            <div class="cc-row-name">${it.direction === 'phone_to_pc' ? '📱→💻' : '💻→📱'} ${escapeHtml(it.name)}</div>
            <div class="cc-row-sub">${it.kind === 'file' ? formatBytes(it.size_bytes) : '文字片段'} · ${formatRelTime(it.created_at)}</div>
          </div>
          ${it.path ? `<button type="button" class="sm-mini-btn" data-lan-open="${escapeHtml(it.path)}">打开</button>` : ''}
        </div>`).join('');
  }
}
document.getElementById('btnQuickLanShare')?.addEventListener('click', openLanShareModal);
state.studioActiveView = 'org';
function resolveStudioFrameUrl() {
  const base = String(state.orgStudioUrl || '').replace(/\/+$/, '');
  if (!base) return '';
  return state.studioActiveView === 'creator'
    ? `${base}/creator?embed=1`
    : `${base}/?embed=1`;
}
function syncStudioCockpitHeader() {
  const isCreator = state.studioActiveView === 'creator';
  const titleEl = document.getElementById('orgStudioTitle');
  const subEl = document.getElementById('orgStudioSub');
  if (titleEl) {
    titleEl.textContent = isCreator
      ? 'Creator Studio · 5部门流水线与排障看板'
      : 'Org Studio · 部门协作与提示词维护系统';
  }
  if (subEl) {
    subEl.textContent = isCreator
      ? '情报 · 策划 · 声音 · 剪辑 · 运营全链路健康度 · 卡点红灯 3 秒定位与 24h 流量归因'
      : '多业务组织模板 · 部门上下游交接 · 员工职责与活边界 · 一键导出整队派活指令';
  }
  document.querySelectorAll('#studioViewPills [data-studio-view]').forEach(btn => {
    const active = btn.dataset.studioView === state.studioActiveView;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-selected', active ? 'true' : 'false');
  });
}
function openOrgStudioModal(forceReload = false, view = null) {
  closeHudToolsPopover();
  closeAllFloatingModals('orgStudioModal');
  if (view === 'org' || view === 'creator') state.studioActiveView = view;
  syncStudioCockpitHeader();
  document.getElementById('orgStudioModal')?.classList.add('open');
  const frame = document.getElementById('orgStudioFrame');
  const loadEl = document.getElementById('orgStudioLoading');
  const targetUrl = resolveStudioFrameUrl();
  const needLoad = forceReload || !frame?.src || frame.src === 'about:blank' || (targetUrl && frame.dataset.loadedUrl !== targetUrl);
  state.orgStudioForceReload = !!needLoad;
  if (needLoad) {
    if (targetUrl && frame) {
      state.orgStudioForceReload = false;
      frame.dataset.loadedUrl = targetUrl;
      frame.src = targetUrl;
      frame.classList.remove('hidden');
      loadEl?.classList.add('hidden');
      return;
    }
    if (loadEl) {
      loadEl.textContent = '正在唤起本地 Studio 服务...';
      loadEl.classList.remove('hidden');
    }
    if (frame) frame.classList.add('hidden');
  }
  post('org_studio_ensure');
}
function closeOrgStudioModal(releaseFrame = false) {
  document.getElementById('orgStudioModal')?.classList.remove('open');
  if (releaseFrame) {
    const frame = document.getElementById('orgStudioFrame');
    if (frame && frame.src && frame.src !== 'about:blank') {
      frame.dataset.loadedUrl = '';
      frame.src = 'about:blank';
    }
  }
}
document.getElementById('btnQuickOrgStudio')?.addEventListener('click', () => openOrgStudioModal(false, 'org'));
document.getElementById('btnQuickCreatorStudio')?.addEventListener('click', () => openOrgStudioModal(false, 'creator'));
document.getElementById('btnAiOpenOrgStudio')?.addEventListener('click', () => openOrgStudioModal(false, 'org'));
document.getElementById('btnAiOpenCreatorStudio')?.addEventListener('click', () => openOrgStudioModal(false, 'creator'));
document.getElementById('studioViewPills')?.addEventListener('click', (e) => {
  const pill = e.target.closest('[data-studio-view]');
  if (!pill) return;
  openOrgStudioModal(false, pill.dataset.studioView);
});
document.getElementById('btnCloseOrgStudio')?.addEventListener('click', () => closeOrgStudioModal(false));
document.getElementById('btnOrgStudioRefresh')?.addEventListener('click', () => openOrgStudioModal(true, state.studioActiveView));
document.getElementById('btnOrgStudioPopout')?.addEventListener('click', () => {
  const path = state.studioActiveView === 'creator' ? '/creator' : '/';
  closeOrgStudioModal(false);
  post('org_studio_popout', { path });
});
window.addEventListener('message', (e) => {
  if (e.data && e.data.type === 'org_studio_esc' && document.getElementById('orgStudioModal')?.classList.contains('open')) {
    closeOrgStudioModal(false);
  }
});
document.getElementById('orgStudioModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'orgStudioModal') closeOrgStudioModal();
});
document.getElementById('btnCloseLanShare')?.addEventListener('click', closeLanShareModal);
document.getElementById('lanShareModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'lanShareModal') closeLanShareModal();
});
document.getElementById('btnLanToggle')?.addEventListener('click', () => {
  if (state.lanShare?.running) post('lan_share_stop');
  else post('lan_share_start');
});
document.getElementById('btnLanCopyUrl')?.addEventListener('click', () => {
  if (state.lanShare?.url) {
    navigator.clipboard?.writeText(state.lanShare.url);
    showToast('📋 已复制局域网快传地址');
  }
});
document.getElementById('btnLanOpenDir')?.addEventListener('click', () => {
  if (state.lanShare?.save_dir) openFileHub(state.lanShare.save_dir);
});
document.getElementById('btnLanPickFile')?.addEventListener('click', () => post('lan_share_pick_file'));
document.getElementById('btnLanSendText')?.addEventListener('click', () => {
  const inp = document.getElementById('lanTextInput');
  const txt = (inp?.value || '').trim();
  if (!txt) return;
  post('lan_share_send_text', { text: txt });
  inp.value = '';
});
document.getElementById('lanItemsList')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-lan-open]');
  if (b) post('fh_open', { path: b.dataset.lanOpen });
});

// Unified Keyboard Handling for File Hub (Space QuickLook / Arrows / Enter / Delete) + Snap HUD (1-9, 0) + Esc
window.addEventListener('keydown', (e) => {
  const tag = (document.activeElement?.tagName || '').toLowerCase();
  const inInput = tag === 'input' || tag === 'textarea' || tag === 'select';

  if (document.getElementById('snapHudModal')?.classList.contains('open')) {
    if (e.key === 'Escape') { e.preventDefault(); closeSnapHud(); return; }
    const map = { '1': 'left', '2': 'right', '3': 'left_70', '4': 'right_30', '5': 'three_left', '6': 'three_mid', '7': 'three_right', '8': 'center_80', '9': 'pip_br', '0': 'maximize' };
    if (!inInput && map[e.key]) { e.preventDefault(); applySnapChoice(map[e.key]); return; }
  }
  if (document.getElementById('fileHubModal')?.classList.contains('open')) {
    const qlOpen = !document.getElementById('fhQuickLook')?.classList.contains('hidden');
    if (e.key === 'Escape') {
      e.preventDefault();
      if (qlOpen) closeFileHubQuickLook();
      else closeFileHub(true);
      return;
    }
    if (!inInput && e.code === 'Space') {
      e.preventDefault();
      if (qlOpen) closeFileHubQuickLook();
      else {
        const f = state.fhEntries[state.fhSelectedIdx];
        if (f && !f.is_dir) post('fh_preview', { path: f.path });
      }
      return;
    }
    if (!inInput && !qlOpen && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault();
      const max = Math.max(0, (state.fhEntries || []).length - 1);
      state.fhSelectedIdx = e.key === 'ArrowDown' ? Math.min(max, state.fhSelectedIdx + 1) : Math.max(0, state.fhSelectedIdx - 1);
      document.querySelectorAll('#fhList .fh-row').forEach((r, idx) => {
        const active = idx === state.fhSelectedIdx;
        r.classList.toggle('selected', active);
        if (active) r.scrollIntoView({ block: 'nearest' });
      });
      return;
    }
    if (!inInput && !qlOpen && e.key === 'Enter') {
      const f = state.fhEntries[state.fhSelectedIdx];
      if (f) {
        e.preventDefault();
        if (f.is_dir) post('fh_list', { path: f.path });
        else { closeFileHub(false); post('fh_open', { path: f.path }); }
      }
      return;
    }
    if (!inInput && !qlOpen && e.key === 'Delete') {
      const f = state.fhEntries[state.fhSelectedIdx];
      if (f) { e.preventDefault(); post('fh_delete_trash', { path: f.path, parent: state.fhPath }); }
      return;
    }
  }
  if (e.key === 'Escape') {
    if (document.getElementById('controlCenterModal')?.classList.contains('open')) { e.preventDefault(); closeControlCenter(); }
    else if (document.getElementById('notifModal')?.classList.contains('open')) { e.preventDefault(); closeNotifDrawer(); }
    else if (document.getElementById('lanShareModal')?.classList.contains('open')) { e.preventDefault(); closeLanShareModal(); }
  else if (document.getElementById('calendarModal')?.classList.contains('open')) { e.preventDefault(); closeCalendarModal(); }
    else if (document.getElementById('orgStudioModal')?.classList.contains('open')) { e.preventDefault(); closeOrgStudioModal(false); }
    else if (!inInput && state.category === 'ai') { e.preventDefault(); selectCategory('all'); }
  }
});

// =============================================================================
// VisionOS Google Gemini Studio Controller (Language + Nano Banana + 3.8 TTS)
// =============================================================================
const geminiStudio = {
  hasKey: false,
  keyMask: '',
  history: [],
  textSystemPrompt: '',
  textPrevId: '',
  textRefPath: '',
  textBusy: false,
  bananaRatio: '16:9',
  bananaSize: '2K',
  bananaRefPath: '',
  bananaEditPrevId: '',
  bananaActiveItem: null,
  bananaBusy: false,
  ttsBusy: false,
};

function renderAiStudioAppsStrip() {
  const strip = document.getElementById('aiStudioAppsStrip');
  if (!strip) return;
  const aiApps = (state.config?.items || []).filter(i => !i.hidden && i.category_id === 'ai' && i.kind === 'app');
  if (aiApps.length === 0) {
    strip.classList.add('hidden');
    strip.innerHTML = '';
    return;
  }
  strip.classList.remove('hidden');
  strip.innerHTML = aiApps.slice(0, 6).map(it => {
    const img = it.icon_path || it.cover_path || '';
    return `<button class="gs-app-chip" data-gs-launch="${escapeHtml(it.id)}" title="快捷启动 ${escapeHtml(it.title)}">
      ${img ? `<img src="${escapeHtml(mediaUrl(img))}" alt="" />` : '<span>⚡</span>'}
      <span>${escapeHtml(it.title)}</span>
    </button>`;
  }).join('');
}

document.getElementById('aiStudioAppsStrip')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-gs-launch]');
  if (!b) return;
  const item = (state.config?.items || []).find(i => i.id === b.dataset.gsLaunch);
  if (item) activateItem(item);
});

document.getElementById('aiQuickTodoInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    const txt = String(e.target.value || '').trim();
    if (!txt) return;
    e.target.value = '';
    post('add_todo', { text: txt });
  }
});

function handleGeminiStudioStatus(msg) {
  geminiStudio.hasKey = !!msg.has_key;
  geminiStudio.keyMask = msg.key_mask || '';
  if (Array.isArray(msg.history)) geminiStudio.history = msg.history;

  const dot = document.getElementById('geminiKeyDot');
  const sub = document.getElementById('geminiKeySub');
  const btn = document.getElementById('btnToggleGeminiKeyEdit');
  if (dot) dot.classList.toggle('ok', geminiStudio.hasKey);
  if (sub) {
    sub.textContent = geminiStudio.hasKey
      ? `已就绪 · ${geminiStudio.keyMask}（官方直连）`
      : '未配置 Key · 点右侧配置（仅存本机）';
  }
  if (btn) btn.textContent = geminiStudio.hasKey ? '更换 Key' : '配置 Key';

  renderBananaGallery();
  renderTtsHistory();
}

document.getElementById('btnToggleGeminiKeyEdit')?.addEventListener('click', () => {
  const ed = document.getElementById('geminiKeyEditor');
  if (!ed) return;
  ed.classList.toggle('hidden');
  if (!ed.classList.contains('hidden')) {
    setTimeout(() => document.getElementById('geminiKeyInput')?.focus(), 40);
  }
});

document.getElementById('btnSaveGeminiKey')?.addEventListener('click', () => {
  const inp = document.getElementById('geminiKeyInput');
  const val = String(inp?.value || '').trim();
  post('gemini_save_key', { api_key: val });
  if (inp) inp.value = '';
  document.getElementById('geminiKeyEditor')?.classList.add('hidden');
});

document.getElementById('geminiKeyInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    document.getElementById('btnSaveGeminiKey')?.click();
  }
});

function openGeminiUltraWindow() {
  post('open_web_in_edge', {
    item_id: 'gemini-ultra-web',
    title: 'Gemini Ultra',
    url: 'https://gemini.google.com/app',
  });
}

document.getElementById('btnOpenGeminiUltraWeb')?.addEventListener('click', () => {
  openGeminiUltraWindow();
});

document.getElementById('btnOpenAiStudioKey')?.addEventListener('click', () => {
  post('open_web_in_edge', {
    item_id: 'google-ai-studio-key',
    title: 'Google AI Studio API Key',
    url: 'https://aistudio.google.com/apikey',
  });
});

function handleGeminiRefPicked(msg) {
  const path = msg.path || '';
  if (!path) return;
  if (msg.target === 'text') {
    geminiStudio.textRefPath = path;
    renderTextRefBar();
  } else {
    geminiStudio.bananaRefPath = path;
    geminiStudio.bananaEditPrevId = '';
    renderBananaContextBar();
  }
}

// --- Tab 1: Language Creation ---
function renderTextRefBar() {
  const bar = document.getElementById('geminiTextRefBar');
  const img = document.getElementById('geminiTextRefThumb');
  const name = document.getElementById('geminiTextRefName');
  if (!bar) return;
  if (!geminiStudio.textRefPath) {
    bar.classList.add('hidden');
    return;
  }
  bar.classList.remove('hidden');
  if (img) img.src = mediaUrl(geminiStudio.textRefPath);
  if (name) name.textContent = geminiStudio.textRefPath.split(/[\\/]/).pop() || geminiStudio.textRefPath;
}

document.getElementById('geminiTextPresets')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-sys]');
  if (!b) return;
  geminiStudio.textSystemPrompt = b.dataset.sys || '';
  document.querySelectorAll('#geminiTextPresets .gs-pill').forEach(p => p.classList.toggle('active', p === b));
});

document.getElementById('btnGeminiTextNew')?.addEventListener('click', () => {
  geminiStudio.textPrevId = '';
  geminiStudio.textRefPath = '';
  renderTextRefBar();
  const thread = document.getElementById('geminiTextThread');
  if (thread) {
    thread.innerHTML = `<div class="gs-empty-state">
      <div class="gs-empty-ico">✦</div>
      <div class="gs-empty-title">已开启新对话</div>
      <div class="gs-empty-sub">上下文已清空，输入新需求即可继续创作。</div>
    </div>`;
  }
  showToast('已重置 Gemini 语言创作上下文');
});

document.getElementById('btnPickTextRef')?.addEventListener('click', () => {
  post('gemini_pick_ref', { target: 'text' });
});
document.getElementById('btnClearTextRef')?.addEventListener('click', () => {
  geminiStudio.textRefPath = '';
  renderTextRefBar();
});

function appendGeminiTextBubble(role, text, metaLabel, imgPath) {
  const thread = document.getElementById('geminiTextThread');
  if (!thread) return;
  thread.querySelector('.gs-empty-state')?.remove();
  const div = document.createElement('div');
  div.className = `gs-msg ${role}`;
  const copyBtn = role === 'model'
    ? `<button class="gs-mini-btn" data-copy-reply="1">📋 复制</button>`
    : '';
  const imgHtml = imgPath
    ? `<img class="gs-msg-img" src="${escapeHtml(mediaUrl(imgPath))}" alt="" />`
    : '';
  div.innerHTML = `
    <div class="gs-msg-meta">
      <span>${escapeHtml(metaLabel || (role === 'user' ? '你' : 'Gemini'))}</span>
      ${copyBtn}
    </div>
    ${imgHtml}
    <div class="gs-msg-body">${escapeHtml(text)}</div>
  `;
  if (role === 'model') {
    div.querySelector('[data-copy-reply]')?.addEventListener('click', () => {
      navigator.clipboard?.writeText(text).then(() => showToast('📋 已复制创作文本')).catch(() => {});
    });
  }
  thread.appendChild(div);
  thread.scrollTop = thread.scrollHeight;
  return div;
}

function submitGeminiText() {
  if (geminiStudio.textBusy) return;
  const inp = document.getElementById('geminiTextInput');
  const prompt = String(inp?.value || '').trim();
  if (!prompt) return;
  if (!geminiStudio.hasKey) {
    document.getElementById('geminiKeyEditor')?.classList.remove('hidden');
    showToast('请先在左侧配置你的 Google Gemini API Key');
    return;
  }
  const model = document.getElementById('geminiTextModel')?.value || 'gemini-4-hydrogen';
  const refPath = geminiStudio.textRefPath;
  inp.value = '';
  geminiStudio.textRefPath = '';
  renderTextRefBar();

  appendGeminiTextBubble('user', prompt, '你', refPath);
  const thinking = appendGeminiTextBubble('model', '正在思考并生成内容…', model, '');
  if (thinking) thinking.id = 'gsTextThinkingNode';

  geminiStudio.textBusy = true;
  const btn = document.getElementById('btnGeminiTextSend');
  if (btn) { btn.disabled = true; btn.textContent = '生成中…'; }

  post('gemini_text_run', {
    req_id: String(Date.now()),
    model,
    prompt,
    system_instruction: geminiStudio.textSystemPrompt,
    ref_image: refPath,
    previous_interaction_id: geminiStudio.textPrevId,
  });
}

function handleGeminiTextResult(msg) {
  geminiStudio.textBusy = false;
  const btn = document.getElementById('btnGeminiTextSend');
  if (btn) { btn.disabled = false; btn.textContent = '发送'; }
  document.getElementById('gsTextThinkingNode')?.remove();

  if (msg.ok) {
    if (msg.interaction_id) geminiStudio.textPrevId = msg.interaction_id;
    appendGeminiTextBubble('model', msg.text || '', msg.model || 'Gemini 4', '');
  } else {
    appendGeminiTextBubble('error', msg.error || '请求失败', '错误提示', '');
  }
}

document.getElementById('btnGeminiTextSend')?.addEventListener('click', submitGeminiText);
document.getElementById('geminiTextInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    submitGeminiText();
  }
});

// --- Tab 2: Nano Banana Image Generation & Editing ---
document.getElementById('bananaRatioPills')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-ratio]');
  if (!b) return;
  geminiStudio.bananaRatio = b.dataset.ratio;
  document.querySelectorAll('#bananaRatioPills .gs-pill').forEach(p => p.classList.toggle('active', p === b));
});
document.getElementById('bananaSizePills')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-size]');
  if (!b) return;
  geminiStudio.bananaSize = b.dataset.size;
  document.querySelectorAll('#bananaSizePills .gs-pill').forEach(p => p.classList.toggle('active', p === b));
});

function renderBananaContextBar() {
  const bar = document.getElementById('bananaContextBar');
  const img = document.getElementById('bananaRefThumb');
  const lbl = document.getElementById('bananaContextLabel');
  if (!bar) return;
  if (geminiStudio.bananaRefPath) {
    bar.classList.remove('hidden');
    if (img) { img.classList.remove('hidden'); img.src = mediaUrl(geminiStudio.bananaRefPath); }
    if (lbl) lbl.textContent = `参考图：${geminiStudio.bananaRefPath.split(/[\\/]/).pop()}`;
  } else if (geminiStudio.bananaEditPrevId) {
    bar.classList.remove('hidden');
    if (img) img.classList.add('hidden');
    if (lbl) lbl.textContent = '✏️ 连续修图模式：基于上一张作品继续微调（点 × 切回全新生图）';
  } else {
    bar.classList.add('hidden');
  }
}

document.getElementById('btnPickBananaRef')?.addEventListener('click', () => {
  post('gemini_pick_ref', { target: 'banana' });
});
document.getElementById('btnClearBananaContext')?.addEventListener('click', () => {
  geminiStudio.bananaRefPath = '';
  geminiStudio.bananaEditPrevId = '';
  renderBananaContextBar();
});

function renderBananaStage(item, extraText) {
  const stage = document.getElementById('bananaPreviewArea');
  if (!stage) return;
  if (!item || !item.file_path) return;
  geminiStudio.bananaActiveItem = item;
  const src = mediaUrl(item.file_path);
  const note = extraText || item.prompt || '';
  stage.innerHTML = `
    <div class="gs-banana-img-wrap">
      <img src="${escapeHtml(src)}" alt="${escapeHtml(item.prompt || 'Nano Banana')}" />
    </div>
    ${note ? `<div class="gs-banana-note" title="${escapeHtml(note)}">${escapeHtml(note)}</div>` : ''}
    <div class="gs-banana-actions">
      <button class="gs-mini-btn" id="btnBananaCopy">📋 复制图片</button>
      <button class="gs-mini-btn accent" id="btnBananaWallpaper">🖼️ 设为桌面壁纸</button>
      ${item.interaction_id ? `<button class="gs-mini-btn" id="btnBananaContinueEdit">✏️ 基于此图改图</button>` : ''}
      <button class="gs-mini-btn" id="btnBananaReveal">📁 定位文件</button>
    </div>
  `;
  document.getElementById('btnBananaCopy')?.addEventListener('click', () => {
    post('gemini_copy_image', { path: item.file_path });
  });
  document.getElementById('btnBananaWallpaper')?.addEventListener('click', () => {
    post('gemini_set_wallpaper', { path: item.file_path });
  });
  document.getElementById('btnBananaContinueEdit')?.addEventListener('click', () => {
    geminiStudio.bananaRefPath = '';
    geminiStudio.bananaEditPrevId = item.interaction_id;
    renderBananaContextBar();
    document.getElementById('bananaPromptInput')?.focus();
    showToast('已进入连续修图模式，直接输入修改指令即可');
  });
  document.getElementById('btnBananaReveal')?.addEventListener('click', () => {
    post('fh_reveal', { path: item.file_path });
  });
}

function renderBananaGallery() {
  const listEl = document.getElementById('bananaGalleryList');
  if (!listEl) return;
  const items = (geminiStudio.history || []).filter(x => x.kind === 'banana');
  if (items.length === 0) {
    listEl.innerHTML = `<div class="gs-gallery-empty">暂无作品</div>`;
    return;
  }
  if (!geminiStudio.bananaActiveItem) {
    renderBananaStage(items[0], '');
  }
  const activeId = geminiStudio.bananaActiveItem?.id || '';
  listEl.innerHTML = items.map(it => `
    <div class="gs-gal-card ${it.id === activeId ? 'active' : ''}" data-gal-id="${escapeHtml(it.id)}" title="${escapeHtml(it.prompt)}">
      <img src="${escapeHtml(mediaUrl(it.file_path))}" alt="" />
      <div class="gs-gal-cap">${escapeHtml(it.prompt || it.meta || '作品')}</div>
      <button class="gs-gal-del" data-gal-del="${escapeHtml(it.id)}" title="删除作品">×</button>
    </div>
  `).join('');
}

document.getElementById('bananaGalleryList')?.addEventListener('click', (e) => {
  const del = e.target.closest('[data-gal-del]');
  if (del) {
    e.stopPropagation();
    post('gemini_delete_history', { id: del.dataset.galDel });
    return;
  }
  const card = e.target.closest('[data-gal-id]');
  if (!card) return;
  const hit = (geminiStudio.history || []).find(x => x.id === card.dataset.galId);
  if (hit) {
    renderBananaStage(hit, '');
    renderBananaGallery();
  }
});

function submitBananaRun() {
  if (geminiStudio.bananaBusy) return;
  const inp = document.getElementById('bananaPromptInput');
  const prompt = String(inp?.value || '').trim();
  if (!prompt) return;
  if (!geminiStudio.hasKey) {
    document.getElementById('geminiKeyEditor')?.classList.remove('hidden');
    showToast('请先在左侧配置你的 Google Gemini API Key');
    return;
  }
  const model = document.getElementById('bananaModel')?.value || 'gemini-nano-banana-2.1';
  geminiStudio.bananaBusy = true;
  const btn = document.getElementById('btnBananaRun');
  if (btn) { btn.disabled = true; btn.textContent = '绘制中…'; }
  const stage = document.getElementById('bananaPreviewArea');
  if (stage) {
    stage.innerHTML = `<div class="gs-spinner-bar">🍌 ${escapeHtml(model)} 正在绘制 ${escapeHtml(geminiStudio.bananaRatio)} · ${escapeHtml(geminiStudio.bananaSize)} 画面，请稍候…</div>`;
  }
  post('gemini_banana_run', {
    req_id: String(Date.now()),
    model,
    prompt,
    aspect_ratio: geminiStudio.bananaRatio,
    image_size: geminiStudio.bananaSize,
    ref_image: geminiStudio.bananaRefPath,
    previous_interaction_id: geminiStudio.bananaEditPrevId,
  });
}

function handleGeminiBananaResult(msg) {
  geminiStudio.bananaBusy = false;
  const btn = document.getElementById('btnBananaRun');
  if (btn) { btn.disabled = false; btn.textContent = '🍌 生成'; }

  if (msg.ok && msg.item) {
    if (Array.isArray(msg.history)) geminiStudio.history = msg.history;
    geminiStudio.bananaActiveItem = msg.item;
    geminiStudio.bananaRefPath = '';
    if (msg.interaction_id) geminiStudio.bananaEditPrevId = msg.interaction_id;
    renderBananaContextBar();
    renderBananaStage(msg.item, msg.text || '');
    renderBananaGallery();
    showToast('🍌 Nano Banana 画面已生成并自动保存到本机');
  } else {
    const stage = document.getElementById('bananaPreviewArea');
    if (stage) {
      stage.innerHTML = `<div class="gs-empty-state">
        <div class="gs-empty-ico">⚠️</div>
        <div class="gs-empty-title">生成未成功</div>
        <div class="gs-empty-sub">${escapeHtml(msg.error || '未知错误')}</div>
      </div>`;
    }
  }
}

document.getElementById('btnBananaRun')?.addEventListener('click', submitBananaRun);
document.getElementById('bananaPromptInput')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    submitBananaRun();
  }
});

// --- Tab 3: Gemini 3.8 TTS ---
document.getElementById('ttsStylePresets')?.addEventListener('click', (e) => {
  const b = e.target.closest('[data-tts-style]');
  if (!b) return;
  const inp = document.getElementById('ttsStyleInput');
  if (inp) inp.value = b.dataset.ttsStyle || '';
  document.querySelectorAll('#ttsStylePresets .gs-pill').forEach(p => p.classList.toggle('active', p === b));
});

function renderTtsHistory() {
  const listEl = document.getElementById('ttsHistoryList');
  if (!listEl) return;
  const items = (geminiStudio.history || []).filter(x => x.kind === 'tts');
  if (items.length === 0) {
    listEl.innerHTML = `<div class="gs-gallery-empty">生成后的配音会显示在这里，支持直接试听与文件台定位</div>`;
    return;
  }
  listEl.innerHTML = items.map(it => `
    <div class="gs-tts-card">
      <div class="gs-tts-card-top">
        <div class="gs-tts-text" title="${escapeHtml(it.prompt)}">${escapeHtml(it.prompt)}</div>
        <span class="gs-tts-meta">${escapeHtml(it.meta || it.model)}</span>
      </div>
      <div class="gs-tts-player-row">
        <audio controls preload="metadata" src="${escapeHtml(mediaUrl(it.file_path))}"></audio>
        <button class="gs-mini-btn" data-tts-reveal="${escapeHtml(it.file_path)}" title="在文件管理器中定位">📁</button>
        <button class="gs-mini-btn" data-tts-del="${escapeHtml(it.id)}" title="删除">×</button>
      </div>
    </div>
  `).join('');
}

document.getElementById('ttsHistoryList')?.addEventListener('click', (e) => {
  const rev = e.target.closest('[data-tts-reveal]');
  if (rev) {
    post('fh_reveal', { path: rev.dataset.ttsReveal });
    return;
  }
  const del = e.target.closest('[data-tts-del]');
  if (del) {
    post('gemini_delete_history', { id: del.dataset.ttsDel });
  }
});

function submitGeminiTts() {
  if (geminiStudio.ttsBusy) return;
  const inp = document.getElementById('geminiTtsText');
  const text = String(inp?.value || '').trim();
  if (!text) return;
  if (!geminiStudio.hasKey) {
    document.getElementById('geminiKeyEditor')?.classList.remove('hidden');
    showToast('请先在左侧配置你的 Google Gemini API Key');
    return;
  }
  const model = document.getElementById('ttsModel')?.value || 'gemini-3.8-flash-tts';
  const voice = document.getElementById('ttsVoice')?.value || 'Kore';
  const style = String(document.getElementById('ttsStyleInput')?.value || '').trim();

  geminiStudio.ttsBusy = true;
  const btn = document.getElementById('btnGeminiTtsRun');
  if (btn) { btn.disabled = true; btn.textContent = '合成中…'; }

  post('gemini_tts_run', {
    req_id: String(Date.now()),
    model,
    text,
    voice,
    style,
  });
}

function handleGeminiTtsResult(msg) {
  geminiStudio.ttsBusy = false;
  const btn = document.getElementById('btnGeminiTtsRun');
  if (btn) { btn.disabled = false; btn.textContent = '🎙️ 合成配音'; }

  if (msg.ok) {
    if (Array.isArray(msg.history)) geminiStudio.history = msg.history;
    renderTtsHistory();
    showToast('🎙️ Gemini 3.8 配音已合成，可直接试听');
  } else {
    showToast(`⚠ 配音合成失败: ${msg.error || '未知错误'}`);
  }
}

document.getElementById('btnGeminiTtsRun')?.addEventListener('click', submitGeminiTts);

// =========================================================================
// VisionOS Lunar Calendar & ID-Card Birthday Studio
// =========================================================================
const calState = {
  year: new Date().getFullYear(),
  month: new Date().getMonth() + 1,
  selectedIso: '',
  view: null,
  editingId: '',
  inputCalendar: 'solar',
  celebrateMode: 'lunar',
  previewTimer: 0,
};

function initCalendarSelects() {
  const ySel = document.getElementById('calYearSelect');
  const mSel = document.getElementById('calMonthSelect');
  if (ySel && ySel.options.length === 0) {
    for (let y = 1950; y <= 2060; y++) {
      const opt = document.createElement('option');
      opt.value = String(y);
      opt.textContent = `${y}年`;
      ySel.appendChild(opt);
    }
  }
  if (mSel && mSel.options.length === 0) {
    for (let m = 1; m <= 12; m++) {
      const opt = document.createElement('option');
      opt.value = String(m);
      opt.textContent = `${m}月`;
      mSel.appendChild(opt);
    }
  }
}

function openCalendarModal(year, month, focusIso) {
  initCalendarSelects();
  closeAllFloatingModals('calendarModal');
  const now = new Date();
  calState.year = Number(year) || now.getFullYear();
  calState.month = Number(month) || (now.getMonth() + 1);
  if (focusIso) calState.selectedIso = focusIso;
  document.getElementById('calendarModal')?.classList.add('open');
  requestCalendarMonth(calState.year, calState.month);
}

function closeCalendarModal() {
  document.getElementById('calendarModal')?.classList.remove('open');
}

function requestCalendarMonth(year, month) {
  calState.year = Math.max(1900, Math.min(2100, Number(year) || new Date().getFullYear()));
  calState.month = Math.max(1, Math.min(12, Number(month) || 1));
  post('calendar_get_month', { year: calState.year, month: calState.month });
}

function setCalSegValue(containerId, val) {
  document.querySelectorAll(`#${containerId} .cal-seg-btn`).forEach(btn => {
    btn.classList.toggle('active', btn.dataset.val === val);
  });
}

function resetCalendarForm() {
  calState.editingId = '';
  calState.inputCalendar = 'solar';
  calState.celebrateMode = 'lunar';
  const h = document.getElementById('calFormHeading');
  if (h) h.textContent = '✨ 添加生日 / 纪念日';
  document.getElementById('btnCalCancelEdit')?.classList.add('hidden');
  const nameEl = document.getElementById('calInputName');
  const dateEl = document.getElementById('calInputDate');
  const kindEl = document.getElementById('calInputKind');
  const leapEl = document.getElementById('calInputLeap');
  const remEl = document.getElementById('calInputRemind');
  if (nameEl) nameEl.value = '';
  if (dateEl) dateEl.value = '';
  if (kindEl) kindEl.value = 'birthday';
  if (leapEl) leapEl.checked = false;
  if (remEl) remEl.value = '3';
  setCalSegValue('calSegInputCal', 'solar');
  setCalSegValue('calSegCelebrate', 'lunar');
  document.getElementById('calLeapWrap')?.classList.add('hidden');
  const prev = document.getElementById('calPreviewBox');
  if (prev) {
    prev.classList.remove('is-err');
    prev.textContent = '输入出生日期或身份证号，立即自动换算出生公历/农历与今年的对应日期';
  }
}

function triggerCalendarPreview() {
  clearTimeout(calState.previewTimer);
  calState.previewTimer = setTimeout(() => {
    const dateEl = document.getElementById('calInputDate');
    const raw = (dateEl?.value || '').trim();
    const prev = document.getElementById('calPreviewBox');
    if (!raw) {
      if (prev) {
        prev.classList.remove('is-err');
        prev.textContent = '输入出生日期或身份证号，立即自动换算出生公历/农历与今年的对应日期';
      }
      return;
    }
    post('calendar_preview_input', {
      raw_date: raw,
      input_calendar: calState.inputCalendar,
      celebrate_mode: calState.celebrateMode,
      orig_is_leap: Boolean(document.getElementById('calInputLeap')?.checked),
      kind: document.getElementById('calInputKind')?.value || 'birthday',
    });
  }, 120);
}

function handleCalendarPreviewResult(msg) {
  const prev = document.getElementById('calPreviewBox');
  if (!prev) return;
  if (!msg.ok) {
    prev.classList.add('is-err');
    prev.textContent = msg.error || '无法识别该日期';
    return;
  }
  prev.classList.remove('is-err');
  // Privacy shield: if user pasted an 18-digit ID card, immediately replace input with YYYY-MM-DD so the ID number is wiped!
  if (msg.is_id_card) {
    const dateEl = document.getElementById('calInputDate');
    if (dateEl) {
      const cleanDate = `${String(msg.parsed_year).padStart(4, '0')}-${String(msg.parsed_month).padStart(2, '0')}-${String(msg.parsed_day).padStart(2, '0')}`;
      dateEl.value = cleanDate;
    }
  }
  const orig = msg.origin || {};
  const lines = [];
  if (msg.is_id_card) {
    lines.push(`<div style="color:#6ee7b7;margin-bottom:3px;">🔒 已自动提取出生日并抹除身份证号原文本</div>`);
  }
  lines.push(`<div>出生对照：公历 <b>${escapeHtml(orig.birth_solar_str || '')}</b> ⇄ 农历 <b>${escapeHtml(orig.birth_lunar_str || '')}</b></div>`);
  if (msg.next_lunar) {
    const nl = msg.next_lunar;
    const dTxt = nl.days_until === 0 ? '今天！' : `还有 ${nl.days_until} 天`;
    const ageTxt = nl.age_turning > 0 ? ` · ${nl.age_turning}周岁` : '';
    lines.push(`<div>下次农历：<b>${escapeHtml(nl.solar_iso)}</b>（农历 ${escapeHtml(nl.lunar_md)} · ${dTxt}${ageTxt}）${nl.fallback_note ? ` <span style="color:#fcd34d;">(${escapeHtml(nl.fallback_note)})</span>` : ''}</div>`);
  }
  if (msg.next_solar) {
    const ns = msg.next_solar;
    const dTxt = ns.days_until === 0 ? '今天！' : `还有 ${ns.days_until} 天`;
    lines.push(`<div>下次公历：<b>${escapeHtml(ns.solar_iso)}</b>（农历 ${escapeHtml(ns.lunar_md)} · ${dTxt}）</div>`);
  }
  prev.innerHTML = lines.join('');
}

function handleCalendarMonthResult(view) {
  if (!view) return;
  calState.view = view;
  calState.year = view.year;
  calState.month = view.month;
  if (Array.isArray(view.upcoming)) {
    state.calendarUpcoming = view.upcoming;
  }
  const titleEl = document.getElementById('calMonthTitle');
  const gzEl = document.getElementById('calGanzhiPill');
  const subEl = document.getElementById('calModalSub');
  const ySel = document.getElementById('calYearSelect');
  const mSel = document.getElementById('calMonthSelect');
  if (titleEl) titleEl.textContent = `${view.year}年 ${view.month}月`;
  if (gzEl) gzEl.textContent = view.header_ganzhi || '';
  if (subEl) subEl.textContent = `今日 ${view.today_iso} · ${view.today_lunar_full} · 填身份证日期自动换算今年公历/农历双标注`;
  if (ySel) ySel.value = String(view.year);
  if (mSel) mSel.value = String(view.month);

  const cells = Array.isArray(view.cells) ? view.cells : [];
  if (!calState.selectedIso || !cells.some(c => c.iso === calState.selectedIso)) {
    const todayCell = cells.find(c => c.is_today) || cells.find(c => c.in_month) || cells[0];
    calState.selectedIso = todayCell ? todayCell.iso : '';
  }

  const grid = document.getElementById('calGrid');
  if (grid) {
    grid.innerHTML = cells.map(c => {
      const subText = c.festival || c.solar_term || c.lunar_short || '';
      const subCls = c.festival ? 'is-fest' : c.solar_term ? 'is-term' : '';
      const tags = (c.events || []).slice(0, 2).map(ev => {
        const cls = ev.kind === 'anniversary' ? 'is-anniv' : ev.occ_calendar === 'solar' ? 'is-solar' : '';
        const icon = ev.kind === 'anniversary' ? '💍' : ev.kind === 'event' ? '📌' : '🎂';
        const suffix = ev.occ_calendar === 'lunar' ? '农' : '公';
        return `<span class="cal-ev-tag ${cls}" title="${escapeHtml(ev.name)} (${ev.occ_calendar === 'lunar' ? '农历' : '公历'})">${icon}${escapeHtml(ev.name)}·${suffix}</span>`;
      }).join('');
      return `
        <div class="cal-cell ${c.in_month ? '' : 'is-out'} ${c.is_today ? 'is-today' : ''} ${c.is_weekend ? 'is-wk' : ''} ${c.iso === calState.selectedIso ? 'is-selected' : ''}" data-cal-iso="${escapeHtml(c.iso)}">
          <div class="cal-cell-top">
            <span class="cal-day-num">${c.day}</span>
            <span class="cal-lunar-lbl ${subCls}">${escapeHtml(subText)}</span>
          </div>
          <div class="cal-cell-tags">${tags}</div>
        </div>`;
    }).join('');
  }

  renderCalendarDayDetail();
  renderCalendarUpcoming(view.upcoming || []);
}

function renderCalendarDayDetail() {
  const cells = calState.view?.cells || [];
  const cell = cells.find(c => c.iso === calState.selectedIso);
  const sEl = document.getElementById('calDetailSolar');
  const lEl = document.getElementById('calDetailLunar');
  const evEl = document.getElementById('calDetailEvents');
  if (!cell || !sEl || !lEl || !evEl) return;
  const extras = [cell.festival, cell.solar_term].filter(Boolean).join(' · ');
  sEl.textContent = `${cell.year}年${cell.month}月${cell.day}日${extras ? `（${extras}）` : ''}`;
  lEl.textContent = cell.lunar_full || '';
  if (cell.events && cell.events.length > 0) {
    evEl.innerHTML = cell.events.map(ev => {
      const calLabel = ev.occ_calendar === 'lunar' ? '农历' : '公历';
      const ageTxt = ev.kind === 'birthday' && ev.age_turning > 0 ? ` · ${ev.age_turning}周岁` : '';
      const cls = ev.kind === 'anniversary' ? 'is-anniv' : ev.occ_calendar === 'solar' ? 'is-solar' : '';
      return `<span class="cal-ev-tag ${cls}" style="font-size:11.5px;padding:3px 9px;">🎂 ${escapeHtml(ev.name)}（${calLabel}${ageTxt} · 原出生 ${escapeHtml(ev.birth_solar_str)} / ${escapeHtml(ev.birth_lunar_str)}）</span>`;
    }).join('');
  } else {
    evEl.innerHTML = `<span style="font-size:11.5px;color:rgba(203,213,225,0.52);">这一天暂无生日或纪念日</span>`;
  }
}

function renderCalendarUpcoming(list) {
  const box = document.getElementById('calUpcomingList');
  const cnt = document.getElementById('calUpcomingCount');
  if (cnt) cnt.textContent = String(list.length);
  if (!box) return;
  if (!list.length) {
    box.innerHTML = `<div class="sm-empty">还没有添加生日或纪念日，在下方输入姓名与出生日期（或身份证号）即可自动双历标注</div>`;
    return;
  }
  box.innerHTML = list.map(o => {
    const calLabel = o.occ_calendar === 'lunar' ? '农历' : '公历';
    const origLabel = o.input_calendar === 'lunar' ? '原登记农历' : '原登记公历';
    const kindLabel = o.kind === 'anniversary' ? '纪念日' : o.kind === 'event' ? '日程' : '生日';
    const ageTxt = o.kind === 'birthday' && o.age_turning > 0 ? ` · ${o.age_turning}周岁` : '';
    const dBadge = o.days_until === 0 ? '🎉 今天过生！' : o.days_until === 1 ? '明天' : `还有 ${o.days_until} 天`;
    const isSoon = o.days_until <= (o.remind_days ?? 3);
    return `
      <div class="cal-up-item ${isSoon ? 'is-soon' : ''}" data-cal-jump-y="${o.solar_date?.year}" data-cal-jump-m="${o.solar_date?.month}" data-cal-jump-iso="${escapeHtml(o.solar_iso)}">
        <div class="cal-up-info">
          <div class="cal-up-title">
            <span>${o.kind === 'anniversary' ? '💍' : o.kind === 'event' ? '📌' : '🎂'} ${escapeHtml(o.name)}</span>
            <span class="sm-badge">${calLabel}${kindLabel}${ageTxt}</span>
          </div>
          <div class="cal-up-sub">
            今年公历 <b>${escapeHtml(o.solar_iso)}</b> · 农历 ${escapeHtml(o.lunar_md)}<br/>
            ${origLabel} · 出生 ${escapeHtml(o.birth_solar_str)}（${escapeHtml(o.zodiac)}）
          </div>
        </div>
        <div class="cal-up-right">
          <span class="cal-days-badge ${o.days_until === 0 ? 'is-today' : ''}">${dBadge}</span>
          <div class="cal-up-actions">
            <button type="button" class="cal-up-act" data-cal-edit="${escapeHtml(o.event_id)}" title="编辑">✎</button>
            <button type="button" class="cal-up-act del" data-cal-del="${escapeHtml(o.event_id)}" title="删除">×</button>
          </div>
        </div>
      </div>`;
  }).join('');
}

document.getElementById('hudClock')?.addEventListener('click', (e) => {
  e.stopPropagation();
  openCalendarModal();
});
document.getElementById('btnQuickCalendar')?.addEventListener('click', () => {
  closeHudToolsPopover?.();
  openCalendarModal();
});
document.getElementById('btnCloseCalendar')?.addEventListener('click', closeCalendarModal);
document.getElementById('calendarModal')?.addEventListener('click', (e) => {
  if (e.target.id === 'calendarModal') closeCalendarModal();
});
document.getElementById('btnCalToday')?.addEventListener('click', () => {
  const now = new Date();
  calState.selectedIso = '';
  requestCalendarMonth(now.getFullYear(), now.getMonth() + 1);
});
document.getElementById('btnCalPrevMonth')?.addEventListener('click', () => {
  let y = calState.year, m = calState.month - 1;
  if (m < 1) { m = 12; y -= 1; }
  requestCalendarMonth(y, m);
});
document.getElementById('btnCalNextMonth')?.addEventListener('click', () => {
  let y = calState.year, m = calState.month + 1;
  if (m > 12) { m = 1; y += 1; }
  requestCalendarMonth(y, m);
});
document.getElementById('calYearSelect')?.addEventListener('change', (e) => {
  requestCalendarMonth(Number(e.target.value), calState.month);
});
document.getElementById('calMonthSelect')?.addEventListener('change', (e) => {
  requestCalendarMonth(calState.year, Number(e.target.value));
});
document.getElementById('calGrid')?.addEventListener('click', (e) => {
  const cell = e.target.closest('[data-cal-iso]');
  if (!cell) return;
  calState.selectedIso = cell.dataset.calIso || '';
  document.querySelectorAll('#calGrid .cal-cell').forEach(el => {
    el.classList.toggle('is-selected', el.dataset.calIso === calState.selectedIso);
  });
  renderCalendarDayDetail();
});
document.getElementById('calUpcomingList')?.addEventListener('click', (e) => {
  const delBtn = e.target.closest('[data-cal-del]');
  if (delBtn) {
    e.stopPropagation();
    const id = delBtn.dataset.calDel;
    post('calendar_delete_event', { id, view_year: calState.year, view_month: calState.month });
    if (calState.editingId === id) resetCalendarForm();
    return;
  }
  const editBtn = e.target.closest('[data-cal-edit]');
  if (editBtn) {
    e.stopPropagation();
    const id = editBtn.dataset.calEdit;
    const ev = (state.config?.calendar_events || []).find(x => x.id === id);
    if (ev) {
      calState.editingId = ev.id;
      calState.inputCalendar = ev.input_calendar || 'solar';
      calState.celebrateMode = ev.celebrate_mode || 'lunar';
      const h = document.getElementById('calFormHeading');
      if (h) h.textContent = `✎ 编辑「${ev.name}」`;
      document.getElementById('btnCalCancelEdit')?.classList.remove('hidden');
      const nameEl = document.getElementById('calInputName');
      const dateEl = document.getElementById('calInputDate');
      const kindEl = document.getElementById('calInputKind');
      const leapEl = document.getElementById('calInputLeap');
      const remEl = document.getElementById('calInputRemind');
      if (nameEl) nameEl.value = ev.name || '';
      if (dateEl) {
        dateEl.value = `${String(ev.orig_year).padStart(4, '0')}-${String(ev.orig_month).padStart(2, '0')}-${String(ev.orig_day).padStart(2, '0')}`;
      }
      if (kindEl) kindEl.value = ev.kind || 'birthday';
      if (leapEl) leapEl.checked = Boolean(ev.orig_is_leap);
      if (remEl) remEl.value = String(ev.remind_days ?? 3);
      setCalSegValue('calSegInputCal', calState.inputCalendar);
      setCalSegValue('calSegCelebrate', calState.celebrateMode);
      document.getElementById('calLeapWrap')?.classList.toggle('hidden', calState.inputCalendar !== 'lunar');
      triggerCalendarPreview();
    }
    return;
  }
  const row = e.target.closest('[data-cal-jump-iso]');
  if (row) {
    calState.selectedIso = row.dataset.calJumpIso || '';
    requestCalendarMonth(Number(row.dataset.calJumpY), Number(row.dataset.calJumpM));
  }
});
document.getElementById('calSegInputCal')?.addEventListener('click', (e) => {
  const btn = e.target.closest('.cal-seg-btn');
  if (!btn) return;
  calState.inputCalendar = btn.dataset.val || 'solar';
  setCalSegValue('calSegInputCal', calState.inputCalendar);
  document.getElementById('calLeapWrap')?.classList.toggle('hidden', calState.inputCalendar !== 'lunar');
  triggerCalendarPreview();
});
document.getElementById('calSegCelebrate')?.addEventListener('click', (e) => {
  const btn = e.target.closest('.cal-seg-btn');
  if (!btn) return;
  calState.celebrateMode = btn.dataset.val || 'lunar';
  setCalSegValue('calSegCelebrate', calState.celebrateMode);
  triggerCalendarPreview();
});
document.getElementById('calInputDate')?.addEventListener('input', triggerCalendarPreview);
document.getElementById('calInputLeap')?.addEventListener('change', triggerCalendarPreview);
document.getElementById('calInputKind')?.addEventListener('change', triggerCalendarPreview);
document.getElementById('btnCalCancelEdit')?.addEventListener('click', resetCalendarForm);
document.getElementById('btnCalSaveEvent')?.addEventListener('click', () => {
  const name = (document.getElementById('calInputName')?.value || '').trim();
  const raw_date = (document.getElementById('calInputDate')?.value || '').trim();
  if (!name) {
    showToast('请填写姓名或纪念日名称');
    document.getElementById('calInputName')?.focus();
    return;
  }
  if (!raw_date) {
    showToast('请填写出生日期或粘贴身份证号');
    document.getElementById('calInputDate')?.focus();
    return;
  }
  post('calendar_upsert_event', {
    id: calState.editingId || '',
    name,
    kind: document.getElementById('calInputKind')?.value || 'birthday',
    raw_date,
    input_calendar: calState.inputCalendar,
    celebrate_mode: calState.celebrateMode,
    orig_is_leap: Boolean(document.getElementById('calInputLeap')?.checked),
    remind_days: Number(document.getElementById('calInputRemind')?.value ?? 3),
    note: '',
    view_year: calState.year,
    view_month: calState.month,
  });
  resetCalendarForm();
});

// Background warm-up: pre-index all installed Start Menu & Desktop apps so Win Spotlight finds WeChat/QQ/Chrome/etc. in 0ms!
setTimeout(() => {
  if (!state._appsScanRequested) {
    state._appsScanRequested = true;
    post('scan_apps');
  }
}, 1800);
