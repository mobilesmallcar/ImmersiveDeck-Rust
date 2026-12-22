// 120fps Spring Physics Deck Engine supporting B1 (Cover-Flow) & B3 (Arc Rail)
// and switchable Infinite Loop / Bounded modes.

export function effectiveScrollMode(len, requested) {
  if (len < 4) return 'bounded';
  return requested === 'loop' ? 'loop' : 'bounded';
}

export function stepIndex(current, delta, len, requestedMode) {
  if (len <= 0) return 0;
  const eff = effectiveScrollMode(len, requestedMode);
  if (eff === 'loop') {
    return ((current + delta) % len + len) % len;
  }
  return Math.max(0, Math.min(len - 1, current + delta));
}

export function signedOffset(itemIdx, animPos, len, requestedMode) {
  if (len <= 0) return 0;
  const eff = effectiveScrollMode(len, requestedMode);
  let d = itemIdx - animPos;
  if (eff === 'loop') {
    d = ((d % len) + len) % len;
    if (d > len * 0.5) d -= len;
  }
  return d;
}

// Frame-rate-independent damped spring step (identical velvet feel at 60Hz, 120Hz, 160Hz, 240Hz)
export function stepSpring(pos, vel, target, dtSec, omega = 8.4, zeta = 0.88) {
  const dt = Math.min(0.032, Math.max(0.001, dtSec));
  // Semi-implicit Euler in 2 micro-steps for unconditional stability & silky motion
  const h = dt * 0.5;
  let p = pos;
  let v = vel;
  for (let s = 0; s < 2; s++) {
    const accel = (target - p) * (omega * omega) - 2 * zeta * omega * v;
    v += accel * h;
    p += v * h;
  }
  return { pos: p, vel: v };
}

export class SpringDeck {
  constructor(trackEl, onFocusChange, onActivate) {
    this.trackEl = trackEl;
    this.onFocusChange = onFocusChange;
    this.onActivate = onActivate;
    this.items = [];
    this.cards = [];
    this.deckStyle = 'coverflow'; // 'coverflow' | 'arc'
    this.scrollMode = 'loop';     // 'loop' | 'bounded'
    this.targetPos = 0;           // continuous virtual position for infinite loop
    this.animPos = 0;
    this.velocity = 0;
    this.paused = false;
    this.rafId = null;
    this.lastTime = 0;
    this.lastFocusedIdx = -1;
    this.lastItemsSig = '';
    this.trackWidth = (trackEl && trackEl.clientWidth) || 1600;
    if (trackEl && typeof ResizeObserver !== 'undefined') {
      this._ro = new ResizeObserver((entries) => {
        for (const e of entries) {
          const w = e.contentRect?.width || trackEl.clientWidth;
          if (w > 0) this.trackWidth = w;
        }
      });
      this._ro.observe(trackEl);
    }
  }

  setConfig(deckStyle, scrollMode) {
    const prevEff = effectiveScrollMode(this.items.length, this.scrollMode);
    this.deckStyle = deckStyle === 'arc' ? 'arc' : 'coverflow';
    this.scrollMode = scrollMode === 'bounded' ? 'bounded' : 'loop';
    const nextEff = effectiveScrollMode(this.items.length, this.scrollMode);
    if (prevEff !== nextEff && this.items.length > 0) {
      const idx = this.focusedIndex();
      this.targetPos = idx;
      this.animPos = idx;
      this.velocity = 0;
    }
    this.kick();
  }

  setPaused(paused) {
    this.paused = !!paused;
    if (this.paused && this.rafId) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    } else if (!this.paused) {
      this.kick();
    }
  }

  setItems(items, renderCardHtml, preserveId) {
    const nextItems = items || [];
    const nextSig = nextItems
      .map((i) => `${i.id}|${i.title}|${i.subtitle || ''}|${i.cover_path || ''}|${i.icon_path || ''}|${i.accent_color || ''}|${i.kind || ''}`)
      .join(';;');
    if (nextSig === this.lastItemsSig && this.cards.length === nextItems.length) {
      this.items = nextItems;
      if (preserveId) {
        const found = this.items.findIndex((i) => i.id === preserveId);
        if (found >= 0 && found !== this.focusedIndex()) {
          this.focusIndex(found);
        }
      }
      return;
    }
    this.lastItemsSig = nextSig;
    this.items = nextItems;
    let startIdx = 0;
    if (preserveId) {
      const found = this.items.findIndex(i => i.id === preserveId);
      if (found >= 0) startIdx = found;
    }
    this.targetPos = startIdx;
    this.animPos = startIdx;
    this.velocity = 0;
    this.lastFocusedIdx = -1;

    this.trackWidth = this.trackEl.clientWidth || this.trackWidth || 1600;
    this.trackEl.innerHTML = '';
    this.cards = this.items.map((item, idx) => {
      const el = document.createElement('div');
      el.className = 'poster-card';
      el.dataset.idx = String(idx);
      el._culled = false;
      el.innerHTML = renderCardHtml(item, idx);
      el.addEventListener('click', () => {
        if (this.focusedIndex() === idx) {
          this.onActivate(this.items[idx]);
        } else {
          this.focusIndex(idx);
        }
      });
      el.addEventListener('dblclick', () => {
        this.onActivate(this.items[idx]);
      });
      this.trackEl.appendChild(el);
      return el;
    });

    this.notifyFocus(true);
    this.layoutFrame();
    this.kick();
  }

  focusedIndex() {
    const n = this.items.length;
    if (n === 0) return 0;
    const rounded = Math.round(this.targetPos);
    return ((rounded % n) + n) % n;
  }

  focusedItem() {
    if (this.items.length === 0) return null;
    return this.items[this.focusedIndex()];
  }

  step(delta) {
    const n = this.items.length;
    if (n === 0) return;
    this.paused = false;
    const eff = effectiveScrollMode(n, this.scrollMode);
    if (eff === 'loop') {
      this.targetPos += delta;
    } else {
      const next = Math.max(0, Math.min(n - 1, Math.round(this.targetPos) + delta));
      this.targetPos = next;
    }
    this.notifyFocus(false);
    this.kick();
  }

  focusIndex(idx) {
    const n = this.items.length;
    if (n === 0) return;
    this.paused = false;
    const eff = effectiveScrollMode(n, this.scrollMode);
    if (eff === 'loop') {
      const cur = this.focusedIndex();
      let diff = idx - cur;
      if (diff > n / 2) diff -= n;
      if (diff < -n / 2) diff += n;
      this.targetPos = Math.round(this.targetPos) + diff;
    } else {
      this.targetPos = Math.max(0, Math.min(n - 1, idx));
    }
    this.notifyFocus(false);
    this.kick();
  }

  notifyFocus(force) {
    const idx = this.focusedIndex();
    if (force || idx !== this.lastFocusedIdx) {
      this.lastFocusedIdx = idx;
      if (this.items[idx]) {
        this.onFocusChange(this.items[idx], idx);
      } else {
        this.onFocusChange(null, -1);
      }
    }
  }

  kick() {
    if (this.paused || this.rafId) return;
    this.lastTime = performance.now();
    this.rafId = requestAnimationFrame((now) => this.tick(now));
  }

  tick(now) {
    this.rafId = null;
    if (this.paused) return;

    const dtSec = this.lastTime ? (now - this.lastTime) / 1000 : 1 / 60;
    this.lastTime = now;

    const next = stepSpring(this.animPos, this.velocity, this.targetPos, dtSec, 8.4, 0.88);
    this.animPos = next.pos;
    this.velocity = next.vel;

    const settled = Math.abs(this.targetPos - this.animPos) < 0.0006 && Math.abs(this.velocity) < 0.002;
    if (settled) {
      this.animPos = this.targetPos;
      this.velocity = 0;
    }

    this.layoutFrame();
    if (!settled) {
      this.rafId = requestAnimationFrame((t) => this.tick(t));
    }
  }

  layoutFrame() {
    const n = this.items.length;
    if (n === 0) return;
    const eff = effectiveScrollMode(n, this.scrollMode);
    const width = this.trackWidth || this.trackEl.clientWidth || 1600;
    const cardSpacing = Math.max(210, Math.min(315, width * 0.175));

    for (let i = 0; i < n; i++) {
      const card = this.cards[i];
      const d = signedOffset(i, this.animPos, n, eff);
      const absD = Math.abs(d);

      if (absD > 3.6) {
        if (!card._culled) {
          card._culled = true;
          card.style.opacity = '0';
          card.style.visibility = 'hidden';
          card.style.pointerEvents = 'none';
        }
        continue;
      }
      if (card._culled) {
        card._culled = false;
        card.style.visibility = 'visible';
      }

      const isFocus = absD < 0.45;
      card.classList.toggle('is-focus', isFocus);
      card.style.pointerEvents = absD < 2.8 ? 'auto' : 'none';
      card.style.zIndex = String(80 - Math.round(absD * 14));

      // Dynamic fade horizon prevents 4–5 item loops from popping visibly across the wrap seam
      const fadeSpan = eff === 'loop' ? Math.min(2.85, Math.max(1.85, n * 0.48)) : 2.85;

      if (this.deckStyle === 'coverflow') {
        // B1: Overlapping Cover-Flow + progressive radial fade-out
        const overlapPull = Math.sign(d) * Math.min(absD, 1) * (cardSpacing * 0.1);
        const x = d * (cardSpacing * 0.92) - overlapPull;
        const scale = Math.max(0.68, 1.1 - absD * 0.15);
        const rotY = Math.max(-24, Math.min(24, -d * 10.5));
        const y = absD * 12 - (isFocus ? 10 : 0);
        const z = -absD * 62;
        const opacity = Math.max(0, 1 - Math.pow(absD / fadeSpan, 1.55));
        card.style.opacity = opacity.toFixed(3);
        card.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, ${z.toFixed(1)}px) rotateY(${rotY.toFixed(1)}deg) scale(${scale.toFixed(3)})`;
      } else {
        // B3: Arc Rail cinema reel
        const x = d * (cardSpacing * 1.06);
        const y = Math.pow(absD, 1.72) * 30 - 12;
        const rotZ = d * 4.4;
        const scale = Math.max(0.72, 1.12 - absD * 0.13);
        const opacity = Math.max(0, 1 - Math.pow(absD / fadeSpan, 1.6));
        card.style.opacity = opacity.toFixed(3);
        card.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) rotateZ(${rotZ.toFixed(1)}deg) scale(${scale.toFixed(3)})`;
      }
    }
  }
}
