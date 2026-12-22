// Interstellar / Gargantua Warp Boot Animation (Boot & Windows Unlock only)
// + Pure 4K Wallpaper Immersive Lock Screen with VisionOS Floating Glass PIN Capsule.

export function createInterstellarSystem({ post, getMediaUrl, getConfig, resolveEffectiveWallpaper, showToast }) {
  const bootEl = document.getElementById('interstellarBootOverlay');
  const bootCanvas = document.getElementById('interstellarBootCanvas');
  const bootTitleEl = document.getElementById('interstellarBootTitle');
  const bootSubEl = document.getElementById('interstellarBootSub');

  const lockEl = document.getElementById('interstellarLockOverlay');
  const lockBgVideo = document.getElementById('interstellarLockVideo');
  const lockBgImg = document.getElementById('interstellarLockImg');
  const lockClockEl = document.getElementById('interstellarLockClock');
  const lockDateEl = document.getElementById('interstellarLockDate');
  const lockMusicEl = document.getElementById('interstellarLockMusic');
  const lockPillWrap = document.getElementById('lockCapsuleWrap');
  const lockPinForm = document.getElementById('lockPinForm');
  const lockPinInput = document.getElementById('lockPinInput');
  const lockPinSubmitBtn = document.getElementById('btnLockPinSubmit');
  const lockPinStatus = document.getElementById('interstellarPinStatus');
  const lockQuickUnlockWrap = document.getElementById('interstellarQuickUnlockWrap');
  const lockStandbyHint = document.getElementById('interstellarStandbyHint');

  const reducedMotionMq = window.matchMedia('(prefers-reduced-motion: reduce)');

  let bootRaf = 0;
  let bootActive = false;
  let lockActive = false;
  let lockHasPin = false;
  let lockSettingPinMode = false;
  let lockUiHidden = false;
  let lockPinPending = false;
  let lockClockTimer = 0;
  let lastMusicTitle = '';
  let lastMusicArtist = '';

  // ==================== INTERSTELLAR / GARGANTUA BOOT WARP (BOOT & UNLOCK ONLY) ====================
  function makeStars(count) {
    const stars = [];
    for (let i = 0; i < count; i++) {
      const angle = Math.random() * Math.PI * 2;
      const paletteRoll = Math.random();
      const color =
        paletteRoll < 0.56
          ? [246, 241, 229]
          : paletteRoll < 0.84
          ? [232, 168, 85]
          : [124, 196, 255];
      stars.push({
        angle,
        z: Math.random(),
        speed: 0.45 + Math.random() * 1.15,
        size: 0.7 + Math.random() * 1.8,
        color,
      });
    }
    return stars;
  }

  function drawGargantua(ctx, cx, cy, baseR, energy, timeSec) {
    ctx.save();
    ctx.translate(cx, cy);

    const outerGlow = ctx.createRadialGradient(0, 0, baseR * 0.68, 0, 0, baseR * 3.1);
    outerGlow.addColorStop(0, `rgba(2, 3, 7, ${0.95 * energy})`);
    outerGlow.addColorStop(0.32, `rgba(232, 168, 85, ${0.26 * energy})`);
    outerGlow.addColorStop(0.55, `rgba(124, 196, 255, ${0.09 * energy})`);
    outerGlow.addColorStop(1, 'rgba(2, 3, 7, 0)');
    ctx.fillStyle = outerGlow;
    ctx.beginPath();
    ctx.arc(0, 0, baseR * 3.1, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.rotate(-0.14 + Math.sin(timeSec * 0.7) * 0.015);

    const drawLensedArc = (flipY, alphaScale) => {
      ctx.save();
      ctx.scale(1, flipY);
      const grad = ctx.createLinearGradient(-baseR * 1.6, -baseR, baseR * 1.6, 0);
      grad.addColorStop(0, 'rgba(232, 168, 85, 0)');
      grad.addColorStop(0.24, `rgba(232, 168, 85, ${0.42 * energy * alphaScale})`);
      grad.addColorStop(0.5, `rgba(246, 241, 229, ${0.78 * energy * alphaScale})`);
      grad.addColorStop(0.76, `rgba(124, 196, 255, ${0.36 * energy * alphaScale})`);
      grad.addColorStop(1, 'rgba(124, 196, 255, 0)');
      ctx.strokeStyle = grad;
      ctx.lineWidth = Math.max(2, baseR * 0.14);
      ctx.beginPath();
      ctx.arc(0, 0, baseR * 1.07, Math.PI * 1.06, Math.PI * 1.94);
      ctx.stroke();
      ctx.restore();
    };
    drawLensedArc(1, 1.0);
    drawLensedArc(-1, 0.58);

    ctx.fillStyle = '#020307';
    ctx.beginPath();
    ctx.arc(0, 0, baseR * 0.94, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = `rgba(246, 241, 229, ${0.65 * energy})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(0, 0, baseR * 0.955, 0, Math.PI * 2);
    ctx.stroke();

    const diskRx = baseR * 2.55;
    const diskRy = baseR * 0.24;
    const diskGrad = ctx.createLinearGradient(-diskRx, 0, diskRx, 0);
    diskGrad.addColorStop(0, 'rgba(232, 168, 85, 0)');
    diskGrad.addColorStop(0.18, `rgba(232, 168, 85, ${0.52 * energy})`);
    diskGrad.addColorStop(0.45, `rgba(246, 241, 229, ${0.92 * energy})`);
    diskGrad.addColorStop(0.62, `rgba(232, 168, 85, ${0.78 * energy})`);
    diskGrad.addColorStop(0.84, `rgba(124, 196, 255, ${0.28 * energy})`);
    diskGrad.addColorStop(1, 'rgba(124, 196, 255, 0)');

    ctx.strokeStyle = diskGrad;
    ctx.lineWidth = Math.max(2.5, baseR * 0.13);
    ctx.beginPath();
    ctx.ellipse(0, 0, diskRx, diskRy, 0, -0.04, Math.PI + 0.04);
    ctx.stroke();

    ctx.strokeStyle = `rgba(246, 241, 229, ${0.75 * energy})`;
    ctx.lineWidth = Math.max(1.2, baseR * 0.036);
    ctx.beginPath();
    ctx.ellipse(0, 0, diskRx * 0.92, diskRy * 0.72, 0, 0.05, Math.PI - 0.05);
    ctx.stroke();

    ctx.restore();
    ctx.restore();
  }

  function stopBootWarp() {
    if (bootRaf) {
      cancelAnimationFrame(bootRaf);
      bootRaf = 0;
    }
    bootActive = false;
    if (bootCanvas && (bootCanvas.width > 1 || bootCanvas.height > 1)) {
      bootCanvas.width = 1;
      bootCanvas.height = 1;
    }
    if (bootEl) {
      bootEl.classList.remove('active');
      bootEl.classList.add('hidden');
      bootEl.style.opacity = '';
    }
  }

  function playBootWarp(mode = 'boot', onComplete = null) {
    if (!bootEl || !bootCanvas) {
      onComplete?.();
      return;
    }
    stopBootWarp();
    bootActive = true;

    const cfg = getConfig();
    const userTitle = cfg?.settings?.ai?.user_title || '主人';
    const isUnlock = mode === 'unlock';

    if (bootTitleEl) {
      bootTitleEl.textContent = isUnlock ? '欢迎回来' : '星际主舱';
    }
    if (bootSubEl) {
      bootSubEl.textContent = isUnlock
        ? `你好，${userTitle}`
        : `你好，${userTitle} · 正在进入主舱`;
    }

    bootEl.classList.remove('hidden');
    bootEl.classList.add('active');
    bootEl.style.opacity = '1';

    if (reducedMotionMq.matches) {
      setTimeout(() => {
        if (!bootActive) return;
        bootEl.style.opacity = '0';
        setTimeout(() => {
          stopBootWarp();
          onComplete?.();
        }, 320);
      }, 420);
      return;
    }

    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    const w = Math.max(640, window.innerWidth);
    const h = Math.max(360, window.innerHeight);
    bootCanvas.width = Math.round(w * dpr);
    bootCanvas.height = Math.round(h * dpr);
    const ctx = bootCanvas.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const cx = w * 0.5;
    const cy = h * 0.5;
    const maxDiag = Math.hypot(cx, cy);
    const stars = makeStars(220);
    const durationMs = isUnlock ? 1750 : 2200;
    const startTs = performance.now();
    const textWrap = bootEl.querySelector('.interstellar-boot-copy');
    let lastStepTs = 0;

    const step = (now) => {
      if (!bootActive) return;
      const elapsed = now - startTs;
      const t = Math.min(1, elapsed / durationMs);
      if (t < 1 && lastStepTs && (now - lastStepTs) < 15.5) {
        bootRaf = requestAnimationFrame(step);
        return;
      }
      const frameDt = lastStepTs ? Math.min(2.2, Math.max(0.5, (now - lastStepTs) / 16.67)) : 1.0;
      lastStepTs = now;
      const timeSec = elapsed * 0.001;

      ctx.fillStyle = t < 0.72 ? 'rgba(2, 3, 7, 0.34)' : 'rgba(2, 3, 7, 0.52)';
      ctx.fillRect(0, 0, w, h);

      const warpFactor =
        t < 0.38
          ? 0.25 + Math.pow(t / 0.38, 2) * 2.4
          : t < 0.76
          ? 2.65
          : 2.65 * (1 - (t - 0.76) / 0.24) + 0.3;

      for (let i = 0; i < stars.length; i++) {
        const s = stars[i];
        const prevZ = s.z;
        s.z -= 0.0095 * s.speed * warpFactor * frameDt;
        if (s.z <= 0.02) {
          s.z = 1.0;
          s.angle = Math.random() * Math.PI * 2;
          continue;
        }
        const currDist = ((1 - s.z) / Math.max(0.06, s.z)) * maxDiag * 0.22;
        const prevDist = ((1 - prevZ) / Math.max(0.06, prevZ)) * maxDiag * 0.22;
        if (prevDist > maxDiag * 1.15) continue;

        const x1 = cx + Math.cos(s.angle) * prevDist;
        const y1 = cy + Math.sin(s.angle) * prevDist;
        const x2 = cx + Math.cos(s.angle) * currDist;
        const y2 = cy + Math.sin(s.angle) * currDist;

        const alpha = Math.min(0.92, (1 - s.z) * 1.25) * (t > 0.78 ? 1 - (t - 0.78) / 0.22 : 1);
        const [r, g, b] = s.color;
        ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
        ctx.lineWidth = s.size * (0.65 + (1 - s.z) * 1.15);
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }

      const ringEnergy =
        t < 0.22 ? t / 0.22 : t < 0.76 ? 1.0 : Math.max(0, 1 - (t - 0.76) / 0.24);
      const ringRadius = Math.min(w, h) * (0.115 + t * 0.045);
      drawGargantua(ctx, cx, cy, ringRadius, ringEnergy, timeSec);

      if (textWrap) {
        const textAlpha =
          t < 0.2
            ? 0
            : t < 0.36
            ? (t - 0.2) / 0.16
            : t < 0.72
            ? 1
            : Math.max(0, 1 - (t - 0.72) / 0.16);
        textWrap.style.opacity = textAlpha.toFixed(3);
        const scale = 0.96 + Math.min(1, t) * 0.06;
        textWrap.style.transform = `scale(${scale.toFixed(4)})`;
      }

      if (t >= 0.76) {
        const outP = (t - 0.76) / 0.24;
        const eased = 1 - Math.pow(1 - outP, 3);
        bootEl.style.opacity = (1 - eased).toFixed(3);
      }

      if (t < 1) {
        bootRaf = requestAnimationFrame(step);
      } else {
        stopBootWarp();
        onComplete?.();
      }
    };

    ctx.fillStyle = '#020307';
    ctx.fillRect(0, 0, w, h);
    bootRaf = requestAnimationFrame(step);
  }

  bootEl?.addEventListener('click', () => {
    if (bootActive) stopBootWarp();
  });

  // ==================== PURE 4K WALLPAPER LOCK SCREEN + FLOATING GLASS PIN CAPSULE ====================
  function resolveLockMedia() {
    const s = getConfig()?.settings || {};
    if (s.lock_wallpaper_path) {
      const kind =
        s.lock_wallpaper_kind ||
        (/\.(mp4|webm|mov|mkv)$/i.test(s.lock_wallpaper_path) ? 'video' : 'image');
      return { path: s.lock_wallpaper_path, kind };
    }
    const eff = resolveEffectiveWallpaper();
    if (eff && eff.path && (eff.kind === 'video' || eff.kind === 'image')) {
      return eff;
    }
    return { path: '', kind: '' };
  }

  function applyLockWallpaper() {
    if (!lockBgVideo || !lockBgImg || !lockEl) return;
    const s = getConfig()?.settings || {};
    const dedicatedPath = (s.lock_wallpaper_path || '').trim();
    const homeBgVid = document.getElementById('bgMediaVideo');

    if (!dedicatedPath) {
      // Reuse the ALREADY-playing 4K desktop backdrop directly behind a transparent lock layer:
      // 0ms instant, zero black screen, zero duplicate 4K hardware video decoder!
      lockEl.classList.add('follow-desktop-wp');
      lockBgVideo.pause();
      lockBgVideo.removeAttribute('src');
      lockBgVideo.classList.remove('visible');
      lockBgImg.classList.remove('visible');
      if (homeBgVid && homeBgVid.classList.contains('visible') && homeBgVid.src) {
        homeBgVid.play().catch(() => {});
      }
      return;
    }

    // Dedicated custom lock screen wallpaper: pause underlying home 4K video so decoder is 100% dedicated
    lockEl.classList.remove('follow-desktop-wp');
    if (homeBgVid && !homeBgVid.paused) {
      try { homeBgVid.pause(); } catch (_) {}
    }
    const kind =
      s.lock_wallpaper_kind ||
      (/\.(mp4|webm|mov|mkv)$/i.test(dedicatedPath) ? 'video' : 'image');
    const url = getMediaUrl(dedicatedPath);
    if (kind === 'video') {
      lockBgImg.classList.remove('visible');
      if (lockBgVideo.src !== url) {
        lockBgVideo.src = url;
        lockBgVideo.load();
      }
      lockBgVideo.muted = true;
      lockBgVideo.classList.add('visible');
      lockBgVideo.play().catch(() => {});
    } else {
      lockBgVideo.pause();
      lockBgVideo.removeAttribute('src');
      lockBgVideo.classList.remove('visible');
      if (lockBgImg.src !== url) lockBgImg.src = url;
      lockBgImg.classList.add('visible');
    }
  }

  function updateLockClock() {
    if (!lockClockEl || !lockDateEl) return;
    const now = new Date();
    const hh = String(now.getHours()).padStart(2, '0');
    const mm = String(now.getMinutes()).padStart(2, '0');
    lockClockEl.textContent = `${hh}:${mm}`;
    const weekdays = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];
    lockDateEl.textContent = `${now.getMonth() + 1}月${now.getDate()}日  ${weekdays[now.getDay()]}`;
  }

  function updateLockMusicWhisper(title, artist) {
    lastMusicTitle = title || '';
    lastMusicArtist = artist || '';
    if (!lockMusicEl) return;
    if (lastMusicTitle) {
      lockMusicEl.textContent = lastMusicArtist ? `♪ ${lastMusicTitle} · ${lastMusicArtist}` : `♪ ${lastMusicTitle}`;
      lockMusicEl.classList.remove('hidden');
    } else {
      lockMusicEl.classList.add('hidden');
    }
  }

  function setPinStatus(text, isError = false) {
    if (!lockPinStatus) return;
    lockPinStatus.textContent = text || '';
    lockPinStatus.classList.toggle('is-error', !!isError);
  }

  function syncPinSubmitState() {
    if (!lockPinInput || !lockPinSubmitBtn) return;
    const len = lockPinInput.value.length;
    lockPinSubmitBtn.classList.toggle('ready', len >= 4);
  }

  function setCapsuleVisible(visible) {
    lockUiHidden = !visible;
    lockPillWrap?.classList.toggle('hidden', !visible);
    lockStandbyHint?.classList.toggle('hidden', visible);
    if (visible && lockHasPin && lockPinInput) {
      setTimeout(() => lockPinInput.focus(), 30);
    }
  }

  function enterLock(hasPinFlag) {
    if (!lockEl) return;
    stopBootWarp();
    lockActive = true;
    lockHasPin = typeof hasPinFlag === 'boolean' ? hasPinFlag : !!getConfig()?.settings?.lock_pin_hash;
    lockSettingPinMode = false;
    lockPinPending = false;
    if (lockPinInput) lockPinInput.placeholder = '输入密码';
    document.body.classList.add('interstellar-locked');
    lockEl.classList.remove('hidden', 'closing');
    lockEl.classList.add('active');
    applyLockWallpaper();
    updateLockClock();
    updateLockMusicWhisper(lastMusicTitle, lastMusicArtist);

    if (lockPinInput) lockPinInput.value = '';
    syncPinSubmitState();
    setPinStatus('');

    if (lockHasPin) {
      lockPinForm?.classList.remove('hidden');
      lockQuickUnlockWrap?.classList.add('hidden');
    } else {
      lockPinForm?.classList.add('hidden');
      lockQuickUnlockWrap?.classList.remove('hidden');
    }
    setCapsuleVisible(true);

    clearInterval(lockClockTimer);
    lockClockTimer = setInterval(updateLockClock, 1000);
  }

  function exitLockCleanly() {
    lockActive = false;
    lockPinPending = false;
    clearInterval(lockClockTimer);
    lockClockTimer = 0;
    if (lockEl) {
      lockEl.classList.add('closing');
      lockEl.classList.remove('active');
      setTimeout(() => {
        if (lockActive) return;
        if (lockBgVideo) {
          lockBgVideo.pause();
          lockBgVideo.removeAttribute('src');
          lockBgVideo.classList.remove('visible');
          lockBgVideo.load();
        }
        lockEl.classList.remove('closing', 'follow-desktop-wp');
        lockEl.classList.add('hidden');
        document.body.classList.remove('interstellar-locked');
        const homeBgVid = document.getElementById('bgMediaVideo');
        if (homeBgVid && homeBgVid.classList.contains('visible') && homeBgVid.src && !window.__isWpVideoHardPaused?.()) {
          homeBgVid.play().catch(() => {});
        }
      }, 280);
    } else {
      document.body.classList.remove('interstellar-locked');
    }
  }

  function submitPinAttempt() {
    if (!lockActive || lockPinPending) return;
    if (lockSettingPinMode) {
      const pin = (lockPinInput?.value || '').trim();
      if (!/^\d{4,8}$/.test(pin)) {
        setPinStatus('请输入 4~8 位纯数字密码', true);
        lockPinForm?.classList.remove('shake');
        void lockPinForm?.offsetWidth;
        lockPinForm?.classList.add('shake');
        lockPinInput?.focus();
        return;
      }
      post('set_lock_pin', { pin });
      lockSettingPinMode = false;
      lockHasPin = true;
      if (lockPinInput) {
        lockPinInput.value = '';
        lockPinInput.placeholder = '输入密码';
        lockPinInput.focus();
      }
      syncPinSubmitState();
      setPinStatus('密码已保存 · 现在输入刚才的密码即可解锁');
      return;
    }
    if (!lockHasPin) {
      lockPinPending = true;
      post('unlock_interstellar_lock', { pin: '' });
      return;
    }
    const pin = (lockPinInput?.value || '').trim();
    if (pin.length < 4) {
      setPinStatus('请输入至少 4 位数字密码', true);
      lockPinForm?.classList.remove('shake');
      void lockPinForm?.offsetWidth;
      lockPinForm?.classList.add('shake');
      lockPinInput?.focus();
      return;
    }
    lockPinPending = true;
    setPinStatus('');
    post('unlock_interstellar_lock', { pin });
  }

  function onUnlockResult(ok, errMsg) {
    if (!lockActive) return;
    lockPinPending = false;
    if (ok) {
      exitLockCleanly();
    } else {
      if (lockPinInput) {
        lockPinInput.value = '';
        lockPinInput.focus();
      }
      syncPinSubmitState();
      setPinStatus(errMsg || '密码错误，请重试', true);
      lockPinForm?.classList.remove('shake');
      void lockPinForm?.offsetWidth;
      lockPinForm?.classList.add('shake');
    }
  }

  lockPinInput?.addEventListener('input', () => {
    const cleaned = lockPinInput.value.replace(/\D/g, '').slice(0, 8);
    if (lockPinInput.value !== cleaned) lockPinInput.value = cleaned;
    setPinStatus('');
    syncPinSubmitState();
  });

  lockPinForm?.addEventListener('submit', (e) => {
    e.preventDefault();
    submitPinAttempt();
  });

  document.getElementById('btnInterstellarQuickUnlock')?.addEventListener('click', () => {
    submitPinAttempt();
  });

  document.getElementById('btnLockInlineSetPin')?.addEventListener('click', () => {
    lockSettingPinMode = true;
    lockQuickUnlockWrap?.classList.add('hidden');
    lockPinForm?.classList.remove('hidden');
    if (lockPinInput) {
      lockPinInput.value = '';
      lockPinInput.placeholder = '设置 4~8 位数字密码';
      lockPinInput.focus();
    }
    syncPinSubmitState();
    setPinStatus('输入 4~8 位数字后按回车保存');
  });

  document.getElementById('btnInterstellarWinLock')?.addEventListener('click', () => {
    post('open_system_action', { action: 'lock' });
  });

  lockEl?.addEventListener('click', (e) => {
    if (!lockActive) return;
    if (e.target.closest('button') || e.target.closest('input') || e.target.closest('form')) return;
    if (lockUiHidden) {
      setCapsuleVisible(true);
    } else if (lockHasPin) {
      lockPinInput?.focus();
    }
  });

  window.addEventListener(
    'keydown',
    (e) => {
      if (bootActive) {
        if (e.key === 'Escape' || e.key === ' ' || e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          stopBootWarp();
        }
        return;
      }
      if (!lockActive) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        setCapsuleVisible(lockUiHidden);
        return;
      }
      if (lockUiHidden) {
        setCapsuleVisible(true);
        if (lockHasPin && /^\d$/.test(e.key) && lockPinInput) {
          e.preventDefault();
          e.stopPropagation();
          lockPinInput.value = (lockPinInput.value + e.key).slice(0, 8);
          syncPinSubmitState();
          lockPinInput.focus();
        }
        return;
      }
      if (!lockHasPin && (e.key === 'Enter' || e.key === ' ')) {
        e.preventDefault();
        e.stopPropagation();
        submitPinAttempt();
        return;
      }
      if (lockHasPin && document.activeElement !== lockPinInput) {
        if (/^\d$/.test(e.key) && lockPinInput) {
          e.preventDefault();
          e.stopPropagation();
          lockPinInput.value = (lockPinInput.value + e.key).slice(0, 8);
          syncPinSubmitState();
          lockPinInput.focus();
        } else if (e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          submitPinAttempt();
        }
      }
    },
    true
  );

  function syncSettingsControls() {
    const s = getConfig()?.settings || {};
    const bootChk = document.getElementById('btnToggleBootWarp');
    if (bootChk) {
      const on = s.boot_warp_enabled !== false;
      bootChk.classList.toggle('active', on);
      bootChk.textContent = on ? '开机星际动画：开' : '开机星际动画：关';
    }
    const unlockChk = document.getElementById('btnToggleUnlockWarp');
    if (unlockChk) {
      const on = s.unlock_warp_enabled !== false;
      unlockChk.classList.toggle('active', on);
      unlockChk.textContent = on ? '系统解锁动画：开' : '系统解锁动画：关';
    }
    const pinBadge = document.getElementById('interstellarPinStateText');
    const clearBtn = document.getElementById('btnClearInterstellarPin');
    const hasPin = !!s.lock_pin_hash;
    if (pinBadge) {
      pinBadge.textContent = hasPin ? '已启用 4~8 位锁屏密码' : '未设密码（点击或回车解锁）';
    }
    if (clearBtn) {
      clearBtn.classList.toggle('hidden', !hasPin);
    }
    const wpLabel = document.getElementById('interstellarLockWpLabel');
    if (wpLabel) {
      if (s.lock_wallpaper_path) {
        const name = s.lock_wallpaper_path.split(/[\\/]/).pop();
        wpLabel.textContent = `专属锁屏壁纸：${name}`;
      } else {
        wpLabel.textContent = '专属锁屏壁纸：跟随当前桌面 4K 壁纸';
      }
    }
  }

  return {
    playBootWarp,
    stopBootWarp,
    enterLock,
    onUnlockResult,
    updateLockMusicWhisper,
    syncSettingsControls,
    isLocked: () => lockActive,
    isBooting: () => bootActive,
  };
}
