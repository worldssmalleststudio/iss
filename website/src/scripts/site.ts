// Home page behaviour. Every preview is regenerated from its class string with twCss, and
// every snippet from the same string, so the code and the preview can never disagree.
//
//   looks     five @theme looks, switched with an ordered-dither wipe (shared with the docs)
//   toggles   the hero's class pills turn their class off on the card and back on
//   curtain   drag between raw Iced and ISS; hover a widget to read its tw! string
//   sandbox   type classes; typos get iss_core's own diagnostic and a one-click fix

import { heroClasses, looks, presets, sandboxAccept, themeBlock, type Look, type LookId } from '../data/landing';
import { twCss, supports, splitVariant, decl } from '../lib/tw-preview';
import { classSpans } from '../lib/receipt';
import { highlightRust } from '../lib/highlight-rust';
import { typedChain } from '../lib/typed-builder';
import { suggestClassFix, unknownDiagnostic, suggestedFix } from '../lib/iss-suggest';

const root = document.documentElement;
const $ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) => el.querySelector<T>(sel);
const $$ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) =>
  Array.from(el.querySelectorAll<T>(sel));
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const plain = () => root.dataset.plain === 'true';
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const params = new URLSearchParams(location.search);

/* ---------------- Looks + dither wipe ---------------- */

const LOOK = Object.fromEntries(looks.map((l) => [l.id, l])) as Record<LookId, Look>;
const WIPE_EDGE: Record<LookId, string> = {
  cream: '#7CC4FA',
  roki: '#A1A6B3',
  carbon: '#F5E027',
  swiss: '#D63A24',
  paper: '#B45309',
};

function bayer(size: number): Float32Array {
  let m: number[][] = [[0]];
  while (m.length < size) {
    const n = m.length;
    const next = Array.from({ length: n * 2 }, () => new Array<number>(n * 2).fill(0));
    for (let y = 0; y < n; y++)
      for (let x = 0; x < n; x++) {
        const v = m[y][x] * 4;
        next[y][x] = v;
        next[y][x + n] = v + 2;
        next[y + n][x] = v + 3;
        next[y + n][x + n] = v + 1;
      }
    m = next;
  }
  const out = new Float32Array(size * size);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) out[y * size + x] = (m[y][x] + 0.5) / (size * size);
  return out;
}
const BAYER8 = bayer(8);
const easeInOut = (t: number) => (t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2);

/** Ordered-dither wipe: cells of the new ground grow out from the control, the look swaps under full cover, then the cover dissolves. */
function ditherWipe(ground: string, edgeColor: string, origin: { x: number; y: number } | undefined, swap: () => void): Promise<void> {
  return new Promise((resolve) => {
    const cell = 8;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const canvas = document.createElement('canvas');
    canvas.setAttribute('aria-hidden', 'true');
    Object.assign(canvas.style, { position: 'fixed', inset: '0', width: `${vw}px`, height: `${vh}px`, pointerEvents: 'none', zIndex: '400' });
    canvas.width = vw;
    canvas.height = vh;
    document.body.appendChild(canvas);
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      canvas.remove();
      swap();
      resolve();
      return;
    }
    const cols = Math.ceil(vw / cell);
    const rows = Math.ceil(vh / cell);
    const ox = (origin?.x ?? vw / 2) / cell;
    const oy = (origin?.y ?? vh / 2) / cell;
    const maxD = Math.hypot(Math.max(ox, cols - ox), Math.max(oy, rows - oy));
    const dist = new Float32Array(cols * rows);
    const thr = new Float32Array(cols * rows);
    for (let y = 0; y < rows; y++)
      for (let x = 0; x < cols; x++) {
        dist[y * cols + x] = Math.hypot(x - ox, y - oy) / maxD;
        thr[y * cols + x] = BAYER8[(y & 7) * 8 + (x & 7)];
      }
    const spread = 0.7;
    const front = 0.06;
    const draw = (p: number, covering: boolean) => {
      ctx.clearRect(0, 0, vw, vh);
      const body = new Path2D();
      const edge = new Path2D();
      for (let i = 0; i < cols * rows; i++) {
        const f = p * (1 + spread) - dist[i] * spread;
        const on = covering ? thr[i] < f : thr[i] >= f;
        if (!on) continue;
        const x = (i % cols) * cell;
        const y = Math.floor(i / cols) * cell;
        if (Math.abs(thr[i] - f) < front) edge.rect(x + 1, y + 1, cell - 2, cell - 2);
        else body.rect(x, y, cell, cell);
      }
      ctx.fillStyle = ground;
      ctx.fill(body);
      ctx.fillStyle = edgeColor;
      ctx.fill(edge);
    };
    const coverMs = 300;
    const revealMs = 360;
    const t0 = performance.now();
    let swapped = false;
    const tick = (now: number) => {
      const t = now - t0;
      if (t < coverMs) draw(easeInOut(t / coverMs), true);
      else if (t < coverMs + revealMs) {
        if (!swapped) {
          swapped = true;
          swap();
        }
        draw(easeInOut((t - coverMs) / revealMs), false);
      } else {
        if (!swapped) swap();
        canvas.remove();
        resolve();
        return;
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}

const currentLook = (): LookId => ((root.dataset.look as LookId) in LOOK ? (root.dataset.look as LookId) : 'cream');

function applyLook(id: LookId) {
  const look = LOOK[id];
  root.dataset.look = id;
  root.dataset.theme = look.scheme;
  root.style.colorScheme = look.scheme;
  try {
    localStorage.setItem('iss-look', id);
    localStorage.setItem('starlight-theme', look.scheme);
  } catch {
    // Storage can be blocked in private windows; the look still applies for this visit.
  }
  $('meta[data-theme-color]')?.setAttribute('content', look.ground);
  $$<HTMLButtonElement>('[data-look-pick]').forEach((b) => {
    const on = b.dataset.lookPick === id;
    b.setAttribute('aria-checked', on ? 'true' : 'false');
    b.tabIndex = on ? 0 : -1;
  });
  const block = $('[data-theme-block]');
  if (block) block.innerHTML = highlightRust(themeBlock(look));
  $$('[data-theme-toggle]').forEach((b) =>
    b.setAttribute('aria-label', look.scheme === 'dark' ? 'Switch to the light theme' : 'Switch to the dark theme'),
  );
  document.dispatchEvent(new CustomEvent('iss-look-sync'));
}

let wiping = false;

function setLook(id: LookId, from?: Element | null) {
  if (id === currentLook() || wiping) return;
  if (reduced()) {
    applyLook(id);
    return;
  }
  const r = from?.getBoundingClientRect();
  const origin = r ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : undefined;
  wiping = true;
  ditherWipe(LOOK[id].ground, WIPE_EDGE[id], origin, () => applyLook(id)).finally(() => {
    wiping = false;
  });
}

function initLooks() {
  applyLook(currentLook());
  $$<HTMLButtonElement>('[data-look-pick]').forEach((b) => b.addEventListener('click', () => setLook(b.dataset.lookPick as LookId, b)));
  $$('[data-theme-toggle]').forEach((b) =>
    b.addEventListener('click', () => setLook(LOOK[currentLook()].scheme === 'dark' ? 'cream' : 'roki', b)),
  );
}

/* ---------------- Radio groups: arrow keys ---------------- */

function initRadioKeys() {
  $$('[role="radiogroup"]').forEach((group) => {
    group.addEventListener('keydown', (e) => {
      const items = $$<HTMLButtonElement>('[role="radio"]', group);
      const i = items.indexOf(document.activeElement as HTMLButtonElement);
      if (i < 0) return;
      let n = -1;
      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') n = (i + 1) % items.length;
      if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') n = (i - 1 + items.length) % items.length;
      if (n < 0) return;
      e.preventDefault();
      items[n].focus();
      items[n].click();
    });
  });
}

/* ---------------- ?plain=true ---------------- */

function setPlain(on: boolean) {
  if (on) root.dataset.plain = 'true';
  else delete root.dataset.plain;
  const url = new URL(location.href);
  url.searchParams.delete('minimal');
  url.searchParams.delete('uwu');
  if (on) url.searchParams.set('plain', 'true');
  else url.searchParams.delete('plain');
  history.replaceState(null, '', url);
  syncPlain();
}

function syncPlain() {
  $$<HTMLAnchorElement>('[data-plain-toggle]').forEach((a) => (a.href = plain() ? '/' : '/?plain=true'));
}

function initPlain() {
  syncPlain();
  $$('[data-plain-toggle]').forEach((a) =>
    a.addEventListener('click', (e) => {
      e.preventDefault();
      setPlain(!plain());
      window.scrollTo({ top: 0, behavior: reduced() ? 'auto' : 'smooth' });
    }),
  );
}

/* ---------------- Copy ---------------- */

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // Older browsers and some embedded views block the async clipboard; try the legacy path.
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    Object.assign(ta.style, { position: 'fixed', opacity: '0', pointerEvents: 'none' });
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try {
      ok = document.execCommand('copy');
    } catch {
      ok = false;
    }
    ta.remove();
    return ok;
  }
}

function initCopy() {
  $$<HTMLButtonElement>('[data-copy]').forEach((b) => {
    let t = 0;
    const label = b.getAttribute('aria-label') ?? '';
    b.addEventListener('click', async () => {
      const ok = await copyText(b.dataset.copy ?? '');
      b.classList.toggle('is-copied', ok);
      b.setAttribute('aria-label', ok ? 'Copied' : 'Copy failed. Select the command and copy it by hand.');
      clearTimeout(t);
      t = window.setTimeout(() => {
        b.classList.remove('is-copied');
        b.setAttribute('aria-label', label);
      }, 1600);
    });
  });
}

/* ---------------- Moment 1: class toggles ---------------- */

function initTokens() {
  const style = $('style[data-tw-style="hero"]');
  if (!style) return;
  const off = new Set<string>();
  $$<HTMLButtonElement>('[data-tok]').forEach((b) =>
    b.addEventListener('click', () => {
      const tw = b.dataset.tok!;
      const turningOff = !off.has(tw);
      if (turningOff) off.add(tw);
      else off.delete(tw);
      b.setAttribute('aria-pressed', turningOff ? 'false' : 'true');
      style.textContent = twCss('[data-tw-id="hero-card"]', heroClasses(off));
    }),
  );
}

/* ---------------- Moment 1b: 9-component bespoke tactile bento interactions ---------------- */

function initBento() {
  const rootEl = $('[data-bento]');
  if (!rootEl) return;

  // 1. Frosted Glass Player: favorite, play/pause + EQ animation, seekable scrubber.
  const playerCard = $('[data-player-card]', rootEl);
  if (playerCard) {
    const likeBtn = $<HTMLButtonElement>('[data-like-btn]', playerCard);
    likeBtn?.addEventListener('click', () => {
      const on = likeBtn.getAttribute('aria-pressed') !== 'true';
      likeBtn.setAttribute('aria-pressed', on ? 'true' : 'false');
    });
    const playBtn = $<HTMLButtonElement>('[data-play-btn]', playerCard);
    const eq = $('[data-player-eq]', playerCard);
    playBtn?.addEventListener('click', () => {
      const on = playBtn.getAttribute('aria-pressed') !== 'true';
      playBtn.setAttribute('aria-pressed', on ? 'true' : 'false');
      playBtn.setAttribute('aria-label', on ? 'Pause track' : 'Play track');
      eq?.classList.toggle('is-playing', on);
    });
    const seekBtn = $<HTMLButtonElement>('[data-player-seek]', playerCard);
    const fill = $<HTMLElement>('[data-player-fill]', playerCard);
    const curTxt = $('[data-player-cur]', playerCard);
    const totalSec = 174; // 2:54
    let curSec = 108; // 1:48
    const setSec = (sec: number) => {
      curSec = Math.max(0, Math.min(totalSec, Math.round(sec)));
      const m = Math.floor(curSec / 60);
      const s = String(curSec % 60).padStart(2, '0');
      if (fill) fill.style.width = `${(curSec / totalSec) * 100}%`;
      if (curTxt) curTxt.textContent = `${m}:${s}`;
    };
    seekBtn?.addEventListener('click', (e) => {
      const r = seekBtn.getBoundingClientRect();
      const pct = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
      setSec(pct * totalSec);
    });
    $$<HTMLButtonElement>('[data-player-step]', playerCard).forEach((b) =>
      b.addEventListener('click', () => setSec(curSec + Number(b.dataset.playerStep ?? 0))),
    );
  }

  // 2. PipeWire Precision Rotary Dial + Custom Per-App Track Bars.
  const dialEl = $<HTMLElement>('[data-dial]', rootEl);
  if (dialEl) {
    const valEl = $('[data-dial-val]', rootEl);
    const dbEl = $('[data-dial-db]', rootEl);
    const ticks = $$<SVGLineElement>('[data-dial-tick]', dialEl);
    let vol = 68;

    const setVol = (v: number) => {
      vol = Math.max(0, Math.min(100, Math.round(v)));
      const deg = -135 + (vol / 100) * 270;
      dialEl.style.setProperty('--dial-deg', `${deg.toFixed(1)}deg`);
      dialEl.setAttribute('aria-valuenow', String(vol));
      if (valEl) valEl.textContent = String(vol);
      if (dbEl) {
        const db = vol === 0 ? '-inf dB' : `${((vol / 100 - 1) * 20).toFixed(1)} dB`;
        dbEl.textContent = `${db} · Drag dial`;
      }
      const litCount = Math.round((vol / 100) * (ticks.length - 1));
      ticks.forEach((t, idx) => t.classList.toggle('is-lit', vol > 0 && idx <= litCount));
    };
    setVol(vol);

    const fromPointer = (clientX: number, clientY: number) => {
      const r = dialEl.getBoundingClientRect();
      const dx = clientX - (r.left + r.width / 2);
      const dy = clientY - (r.top + r.height / 2);
      let deg = (Math.atan2(dy, dx) * 180) / Math.PI + 90;
      if (deg > 180) deg -= 360;
      const clamped = Math.max(-135, Math.min(135, deg));
      setVol(((clamped + 135) / 270) * 100);
    };

    let dragId: number | null = null;
    dialEl.addEventListener('pointerdown', (e) => {
      dragId = e.pointerId;
      dialEl.setPointerCapture(e.pointerId);
      dialEl.classList.add('is-dragging');
      fromPointer(e.clientX, e.clientY);
      e.preventDefault();
    });
    dialEl.addEventListener('pointermove', (e) => {
      if (e.pointerId === dragId) fromPointer(e.clientX, e.clientY);
    });
    const endDial = (e: PointerEvent) => {
      if (e.pointerId !== dragId) return;
      dragId = null;
      dialEl.classList.remove('is-dragging');
    };
    dialEl.addEventListener('pointerup', endDial);
    dialEl.addEventListener('pointercancel', endDial);
    dialEl.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowUp') { e.preventDefault(); setVol(vol + 5); }
      if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') { e.preventDefault(); setVol(vol - 5); }
    });
    $$<HTMLButtonElement>('[data-dial-nudge]', rootEl).forEach((b) =>
      b.addEventListener('click', () => setVol(vol + Number(b.dataset.dialNudge ?? 0))),
    );

    // Per-app interactive PipeWire track bars.
    $$<HTMLElement>('[data-ch-row]', rootEl).forEach((row) => {
      const track = $<HTMLElement>('[data-ch-track]', row);
      const fill = $<HTMLElement>('[data-ch-fill]', row);
      const thumb = $<HTMLElement>('[data-ch-thumb]', row);
      const num = $('[data-ch-num]', row);
      if (!track || !fill || !thumb || !num) return;
      let cur = Number(track.getAttribute('aria-valuenow') ?? 60);
      const setCh = (v: number) => {
        cur = Math.max(0, Math.min(100, Math.round(v)));
        track.setAttribute('aria-valuenow', String(cur));
        fill.style.width = `${cur}%`;
        thumb.style.left = `${cur}%`;
        num.textContent = `${cur}%`;
      };
      let pid: number | null = null;
      const move = (cx: number) => {
        const r = track.getBoundingClientRect();
        setCh(((cx - r.left) / r.width) * 100);
      };
      track.addEventListener('pointerdown', (e) => {
        pid = e.pointerId;
        track.setPointerCapture(e.pointerId);
        move(e.clientX);
        e.preventDefault();
      });
      track.addEventListener('pointermove', (e) => {
        if (e.pointerId === pid) move(e.clientX);
      });
      const stop = (e: PointerEvent) => {
        if (e.pointerId === pid) pid = null;
      };
      track.addEventListener('pointerup', stop);
      track.addEventListener('pointercancel', stop);
      track.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowRight') { e.preventDefault(); setCh(cur + 5); }
        if (e.key === 'ArrowLeft') { e.preventDefault(); setCh(cur - 5); }
      });
    });
  }

  // 3. Tactile Swipe-to-Publish Capsule.
  const swipeCard = $<HTMLElement>('[data-swipe-card]', rootEl);
  if (swipeCard) {
    const track = $<HTMLElement>('[data-swipe-track]', swipeCard);
    const knob = $<HTMLButtonElement>('[data-swipe-knob]', swipeCard);
    const status = $('[data-swipe-status]', swipeCard);
    const reset = $<HTMLButtonElement>('[data-swipe-reset]', swipeCard);
    if (track && knob && status && reset) {
      let done = false;
      let dragId: number | null = null;
      let startX = 0;
      let maxTravel = 1;
      let progress = 0;

      const setP = (p: number) => {
        progress = Math.max(0, Math.min(1, p));
        track.style.setProperty('--swipe-p', progress.toFixed(4));
      };
      const confirm = () => {
        done = true;
        track.classList.remove('is-dragging');
        track.classList.add('is-done');
        setP(1);
        status.textContent = 'iss 0.2.0 verified and published';
        reset.hidden = false;
      };
      const replay = () => {
        done = false;
        track.classList.remove('is-done', 'is-dragging');
        setP(0);
        status.textContent = 'Drag knob to end or press Enter to confirm';
        reset.hidden = true;
      };

      knob.addEventListener('pointerdown', (e) => {
        if (done) return;
        dragId = e.pointerId;
        knob.setPointerCapture(e.pointerId);
        startX = e.clientX;
        maxTravel = Math.max(1, track.clientWidth - knob.offsetWidth - 8);
        track.classList.add('is-dragging');
        e.preventDefault();
      });
      knob.addEventListener('pointermove', (e) => {
        if (e.pointerId !== dragId || done) return;
        setP((e.clientX - startX) / maxTravel);
      });
      const finish = (e: PointerEvent) => {
        if (e.pointerId !== dragId) return;
        dragId = null;
        track.classList.remove('is-dragging');
        if (progress >= 0.82) confirm();
        else setP(0);
      };
      knob.addEventListener('pointerup', finish);
      knob.addEventListener('pointercancel', finish);
      knob.addEventListener('keydown', (e) => {
        if (!done && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault();
          confirm();
        }
      });
      reset.addEventListener('click', replay);
    }
  }

  // 4. Interactive 3D Stacked Glass Notification Deck.
  const stackRoot = $<HTMLElement>('[data-stack-root]', rootEl);
  if (stackRoot) {
    const cards = $$<HTMLButtonElement>('[data-stack-card]', stackRoot);
    const toggle = $<HTMLButtonElement>('[data-stack-toggle]', stackRoot);
    const count = $('[data-stack-count]', stackRoot);
    let order = cards.map((_, i) => i);
    let expanded = false;

    const syncDeck = () => {
      order.forEach((cardIdx, pos) => {
        cards[cardIdx].dataset.pos = String(pos);
      });
      if (count) count.textContent = `${order[0] + 1} of ${cards.length}`;
      stackRoot.classList.toggle('is-expanded', expanded);
      if (toggle) {
        toggle.setAttribute('aria-expanded', expanded ? 'true' : 'false');
        toggle.textContent = expanded ? 'Stack deck' : 'Expand deck';
      }
    };
    cards.forEach((c, idx) =>
      c.addEventListener('click', () => {
        if (expanded) {
          order = [idx, ...order.filter((x) => x !== idx)];
          expanded = false;
        } else if (order[0] === idx) {
          order = [...order.slice(1), order[0]];
        } else {
          order = [idx, ...order.filter((x) => x !== idx)];
        }
        syncDeck();
      }),
    );
    toggle?.addEventListener('click', () => {
      expanded = !expanded;
      syncDeck();
    });
    syncDeck();
  }

  // 6. Paper-Plane Send button + Tactile SVG Checklist with Radial Progress Ring.
  const sendBox = $<HTMLElement>('[data-send-box]', rootEl);
  if (sendBox) {
    const btn = $<HTMLButtonElement>('[data-plane-btn]', sendBox);
    const lbl = $('[data-plane-lbl]', sendBox);
    const sub = $('[data-send-sub]', sendBox);
    let sent = false;
    let busy = false;
    btn?.addEventListener('click', () => {
      if (busy) return;
      if (sent) {
        sent = false;
        btn.classList.remove('is-sent', 'is-launching');
        if (lbl) lbl.textContent = 'Send note';
        if (sub) sub.textContent = 'Instant native delivery';
        return;
      }
      busy = true;
      btn.classList.add('is-launching');
      window.setTimeout(() => {
        btn.classList.remove('is-launching');
        btn.classList.add('is-sent');
        sent = true;
        busy = false;
        if (lbl) lbl.textContent = 'Sent';
        if (sub) sub.textContent = 'Delivered in 0.1s · Click to reset';
      }, reduced() ? 20 : 380);
    });
  }

  const checkRoot = $<HTMLElement>('[data-check-root]', rootEl);
  if (checkRoot) {
    const items = $$<HTMLButtonElement>('[role="checkbox"]', checkRoot);
    const count = $('[data-check-count]', checkRoot);
    const pct = $('[data-check-pct]', checkRoot);
    const ring = $<SVGCircleElement>('[data-check-ring]', checkRoot);
    const circ = 2 * Math.PI * 14;
    const syncChecks = () => {
      const done = items.filter((i) => i.getAttribute('aria-checked') === 'true').length;
      const ratio = done / items.length;
      if (count) count.textContent = `${done} of ${items.length} complete`;
      if (pct) pct.textContent = `${Math.round(ratio * 100)}%`;
      if (ring) ring.style.strokeDashoffset = (circ * (1 - ratio)).toFixed(2);
    };
    items.forEach((item) =>
      item.addEventListener('click', () => {
        const on = item.getAttribute('aria-checked') !== 'true';
        item.setAttribute('aria-checked', on ? 'true' : 'false');
        syncChecks();
      }),
    );
    syncChecks();
  }

  // 8. Pointer-Tracked 3D Specular Glass Pass + Custom Optical Blur Scrubber.
  const depthStage = $<HTMLElement>('[data-depth-stage]', rootEl);
  const depthCard = $<HTMLElement>('[data-depth-card]', rootEl);
  if (depthStage && depthCard && !reduced()) {
    depthStage.addEventListener('pointermove', (e) => {
      const r = depthStage.getBoundingClientRect();
      const nx = (e.clientX - r.left) / r.width;
      const ny = (e.clientY - r.top) / r.height;
      const ry = (nx - 0.5) * 16;
      const rx = (0.5 - ny) * 14;
      depthCard.style.setProperty('--rx', `${rx.toFixed(2)}deg`);
      depthCard.style.setProperty('--ry', `${ry.toFixed(2)}deg`);
      depthCard.style.setProperty('--gx', `${(nx * 100).toFixed(1)}%`);
      depthCard.style.setProperty('--gy', `${(ny * 100).toFixed(1)}%`);
    });
    depthStage.addEventListener('pointerleave', () => {
      depthCard.style.setProperty('--rx', '0deg');
      depthCard.style.setProperty('--ry', '0deg');
      depthCard.style.setProperty('--gx', '50%');
      depthCard.style.setProperty('--gy', '30%');
    });
  }

  const blurCtrl = $<HTMLElement>('[data-blur-ctrl]', rootEl);
  if (blurCtrl && depthCard) {
    const track = $<HTMLElement>('[data-blur-track]', blurCtrl);
    const fill = $<HTMLElement>('[data-blur-fill]', blurCtrl);
    const thumb = $<HTMLElement>('[data-blur-thumb]', blurCtrl);
    const valEl = $('[data-blur-val]', blurCtrl);
    const tokEl = $('[data-blur-tok]', blurCtrl);
    if (track && fill && thumb && valEl && tokEl) {
      let px = 20;
      const tokenFor = (n: number) =>
        n <= 1 ? 'backdrop-blur-none' : n <= 5 ? 'backdrop-blur-xs' : n <= 9 ? 'backdrop-blur-sm' : n <= 14 ? 'backdrop-blur-md' : n <= 18 ? 'backdrop-blur-lg' : n <= 26 ? 'backdrop-blur-xl' : 'backdrop-blur-2xl';
      const setPx = (v: number) => {
        px = Math.max(0, Math.min(32, Math.round(v)));
        const pct = (px / 32) * 100;
        track.setAttribute('aria-valuenow', String(px));
        fill.style.width = `${pct}%`;
        thumb.style.left = `${pct}%`;
        valEl.textContent = `${px}px`;
        tokEl.textContent = tokenFor(px);
        depthCard.style.setProperty('--blur-px', `${px}px`);
      };
      let pid: number | null = null;
      const move = (cx: number) => {
        const r = track.getBoundingClientRect();
        setPx(((cx - r.left) / r.width) * 32);
      };
      track.addEventListener('pointerdown', (e) => {
        pid = e.pointerId;
        track.setPointerCapture(e.pointerId);
        move(e.clientX);
        e.preventDefault();
      });
      track.addEventListener('pointermove', (e) => {
        if (e.pointerId === pid) move(e.clientX);
      });
      const stop = (e: PointerEvent) => {
        if (e.pointerId === pid) pid = null;
      };
      track.addEventListener('pointerup', stop);
      track.addEventListener('pointercancel', stop);
      track.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowRight') { e.preventDefault(); setPx(px + 2); }
        if (e.key === 'ArrowLeft') { e.preventDefault(); setPx(px - 2); }
      });
    }
  }

  // 9. Interactive 60fps Download Progress Ring + Smooth Pipeline Curve Tabs.
  const dlRoot = $<HTMLElement>('[data-dl-root]', rootEl);
  if (dlRoot) {
    const btn = $<HTMLButtonElement>('[data-dl-btn]', dlRoot);
    const arc = $<SVGCircleElement>('[data-dl-arc]', dlRoot);
    const pct = $('[data-dl-pct]', dlRoot);
    const sub = $('[data-dl-sub]', dlRoot);
    const circ = 2 * Math.PI * 22;
    let state: 'idle' | 'run' | 'done' = 'idle';

    btn?.addEventListener('click', () => {
      if (state === 'run') return;
      if (state === 'done') {
        state = 'idle';
        btn.classList.remove('is-running', 'is-done');
        if (arc) arc.style.strokeDashoffset = circ.toFixed(2);
        if (pct) pct.textContent = '0%';
        if (sub) sub.textContent = '48.2 KB · Ready to fetch';
        return;
      }
      state = 'run';
      btn.classList.add('is-running');
      if (sub) sub.textContent = 'Fetching from crates.io...';
      const t0 = performance.now();
      const dur = reduced() ? 40 : 900;
      const step = (now: number) => {
        const p = Math.min(1, (now - t0) / dur);
        const eased = 1 - Math.pow(1 - p, 3);
        if (arc) arc.style.strokeDashoffset = (circ * (1 - eased)).toFixed(2);
        if (pct) pct.textContent = `${Math.round(eased * 100)}%`;
        if (p < 1) {
          requestAnimationFrame(step);
        } else {
          state = 'done';
          btn.classList.remove('is-running');
          btn.classList.add('is-done');
          if (sub) sub.textContent = '48.2 KB · Verified · Click to replay';
        }
      };
      requestAnimationFrame(step);
    });
  }

  const curveRoot = $<HTMLElement>('[data-curve-root]', rootEl);
  if (curveRoot) {
    const val = $('[data-curve-val]', curveRoot);
    const lbl = $('[data-curve-lbl]', curveRoot);
    const tabs = $$<HTMLButtonElement>('[data-curve-tab]', curveRoot);
    const dots = $$<SVGCircleElement>('[data-curve-dot]', curveRoot);
    const pickStage = (idx: number) => {
      tabs.forEach((t, i) => t.classList.toggle('is-on', i === idx));
      dots.forEach((d, i) => d.classList.toggle('is-hi', i === idx));
      const t = tabs[idx];
      if (t && val && lbl) {
        val.textContent = t.dataset.curveMs ?? '0.42 ms';
        lbl.textContent = t.dataset.curveName ?? 'Total style resolve';
      }
    };
    tabs.forEach((t, idx) => {
      t.addEventListener('pointerenter', () => pickStage(idx));
      t.addEventListener('click', () => pickStage(idx));
    });
    curveRoot.addEventListener('pointerleave', () => {
      if (val && lbl) {
        val.textContent = '0.42 ms';
        lbl.textContent = 'Total style resolve';
      }
      tabs.forEach((t, i) => t.classList.toggle('is-on', i === 2));
      dots.forEach((d, i) => d.classList.toggle('is-hi', i === 2));
    });
  }
}

/* ---------------- Moment 2: honest UI x-ray inspector ---------------- */

function initXray() {
  const stage = $('[data-xray-stage]');
  const xroot = stage && $('[data-xray-root]');
  const tag = stage && $('[data-xray-tag]', stage);
  const tagWidget = tag && $('[data-xray-widget]', tag);
  const tagCode = tag && $('[data-xray-code]', tag);
  if (!stage || !xroot || !tag || !tagWidget || !tagCode) return;
  let current: HTMLElement | null = null;

  const hide = () => {
    current?.classList.remove('is-xray');
    current = null;
    tag.classList.remove('is-on');
  };
  const show = (el: HTMLElement) => {
    if (el === current) return;
    const fresh = !current;
    current?.classList.remove('is-xray');
    current = el;
    el.classList.add('is-xray');
    tagWidget.textContent = el.dataset.xWidget ?? '';
    tagCode.innerHTML = `<span class="t-mac">tw!</span>(<span class="t-str">"${classSpans(el.dataset.xTw ?? '')}"</span>)`;
    const c = stage.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    const w = tag.offsetWidth;
    const h = tag.offsetHeight;
    let x = r.left - c.left;
    let y = r.top - c.top - h - 12;
    if (y < 10) y = r.bottom - c.top + 12;
    x = Math.max(12, Math.min(x, c.width - w - 12));
    y = Math.max(12, Math.min(y, c.height - h - 12));
    tag.classList.toggle('is-fresh', fresh);
    tag.style.translate = `${x}px ${y}px`;
    tag.classList.add('is-on');
  };
  const pick = (e: PointerEvent) => {
    const el = (e.target as Element | null)?.closest<HTMLElement>('[data-x]');
    if (el && xroot.contains(el)) show(el);
    else hide();
  };
  xroot.addEventListener('pointermove', pick);
  xroot.addEventListener('pointerdown', pick);
  xroot.addEventListener('pointerleave', hide);

  const xr = params.get('xray');
  const target = xr && $<HTMLElement>(`[data-x="${CSS.escape(xr)}"]`, xroot);
  if (target) requestAnimationFrame(() => show(target));
}

function initCompareTabs() {
  const rootEl = $('[data-cmp-tabs]');
  if (!rootEl) return;
  const bar = $('[data-tab-bar]', rootEl);
  const glide = $<HTMLElement>('[data-tab-glide]', rootEl);
  const tabs = $$<HTMLButtonElement>('[data-tab-btn]', rootEl);
  const panels = $$<HTMLElement>('[data-tab-panel]', rootEl);
  const copyBtn = $<HTMLButtonElement>('[data-cmp-copy]', rootEl);
  if (!tabs.length) return;

  let active = tabs[0].dataset.tabBtn ?? 'iss';

  const moveGlide = (tab: HTMLButtonElement | undefined) => {
    if (!glide || !tab) return;
    glide.style.opacity = '1';
    glide.style.width = `${tab.offsetWidth}px`;
    glide.style.transform = `translateX(${tab.offsetLeft}px)`;
  };

  const setTab = (id: string) => {
    active = id;
    let activeBtn: HTMLButtonElement | undefined;
    tabs.forEach((btn) => {
      const on = btn.dataset.tabBtn === id;
      btn.classList.toggle('is-active', on);
      btn.setAttribute('aria-selected', on ? 'true' : 'false');
      if (on) activeBtn = btn;
    });
    panels.forEach((p) => {
      const on = p.dataset.tabPanel === id;
      p.classList.toggle('is-active', on);
      p.setAttribute('aria-hidden', on ? 'false' : 'true');
    });
    moveGlide(activeBtn);
  };

  tabs.forEach((btn, idx) => {
    btn.addEventListener('click', () => setTab(btn.dataset.tabBtn ?? 'iss'));
    btn.addEventListener('keydown', (e) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
      e.preventDefault();
      const next = tabs[(idx + (e.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length];
      setTab(next.dataset.tabBtn ?? 'iss');
      next.focus();
    });
  });

  if (bar) {
    const resync = () => moveGlide(tabs.find((b) => b.dataset.tabBtn === active) ?? tabs[0]);
    requestAnimationFrame(resync);
    document.fonts?.ready.then(resync);
    window.addEventListener('resize', resync);
  }

  if (copyBtn) {
    let copyTimer = 0;
    copyBtn.addEventListener('click', () => {
      const activePanel = panels.find((p) => p.dataset.tabPanel === active);
      const src = activePanel?.querySelector<HTMLElement>('[data-copy-src]')?.dataset.copySrc ?? '';
      const finish = () => {
        copyBtn.classList.add('is-copied');
        clearTimeout(copyTimer);
        copyTimer = window.setTimeout(() => copyBtn.classList.remove('is-copied'), 1600);
      };
      navigator.clipboard?.writeText(src).then(finish, finish);
    });
  }
}

/* ---------------- Moment 3: the tw! sandbox ---------------- */

type Verdict = { token: string; kind: 'ok' | 'error' | 'note'; message?: string; fix?: string | null };

const PRESETS = new Map(presets.map((p) => [p.tw, p]));

/** What tw! would make of one class: drawn here, a typo with iss_core's message, or outside this page's preview. */
function judge(token: string): Verdict {
  if (supports(token)) return { token, kind: 'ok' };
  const p = PRESETS.get(token);
  if (p?.message) return { token, kind: 'error', message: p.message, fix: p.fix ?? null };
  if (suggestClassFix(token)) {
    const message = unknownDiagnostic(token);
    return { token, kind: 'error', message, fix: suggestedFix(message) };
  }
  return { token, kind: 'note' };
}

/** Classes that set the same property under the same variant replace each other. */
function conflicts(a: string, b: string): boolean {
  const va = splitVariant(a);
  const vb = splitVariant(b);
  if (!va || !vb || va.variant !== vb.variant) return false;
  const da = decl(va.cls);
  const db = decl(vb.cls);
  if (!da || !db) return false;
  const keys = Object.keys(db);
  return Object.keys(da).some((k) => keys.includes(k));
}

function initSandbox() {
  const box = $('[data-sandbox]');
  if (!box) return;
  const input = $<HTMLTextAreaElement>('[data-sb-input]', box);
  const mirror = $('[data-sb-mirror]', box);
  const style = $('style[data-tw-style="sandbox"]', box);
  const statusPill = $<HTMLButtonElement>('[data-sb-diag]', box);
  const statusBadge = $('[data-diag-badge]', box);
  const diagBox = $('[data-wb-diag]', box);
  const diagTag = $('[data-diag-tag]', box);
  const msg = $('[data-diag-msg]', box);
  const fixBtn = $<HTMLButtonElement>('[data-diag-fix]', box);
  const typedPanel = $('[data-sb-typed]', box);
  const typedCode = typedPanel && $('code', typedPanel);
  const reset = $<HTMLButtonElement>('[data-sb-reset]', box);
  const copyBtn = $<HTMLButtonElement>('[data-wb-copy]', box);
  const chips = $$<HTMLButtonElement>('[data-chip]', box);
  const tabBar = $('[data-wb-tabs]', box);
  const glide = $<HTMLElement>('[data-wb-glide]', box);
  const tabs = $$<HTMLButtonElement>('[data-wb-tab]', box);
  const panels = $$<HTMLElement>('[data-wb-panel]', box);
  const start = box.dataset.start ?? '';
  if (!input || !mirror || !style || !statusPill || !statusBadge || !diagBox || !diagTag || !msg || !fixBtn || !typedPanel || !typedCode || !reset) return;

  let activeTab = 'tw';
  let pendingFix: { from: string; to: string } | null = null;

  const moveGlide = (tab: HTMLButtonElement | undefined) => {
    if (!glide || !tab) return;
    glide.style.opacity = '1';
    glide.style.width = `${tab.offsetWidth}px`;
    glide.style.transform = `translateX(${tab.offsetLeft}px)`;
  };

  const setTab = (id: string) => {
    activeTab = id;
    let activeBtn: HTMLButtonElement | undefined;
    tabs.forEach((btn) => {
      const on = btn.dataset.wbTab === id;
      btn.classList.toggle('is-active', on);
      btn.setAttribute('aria-selected', on ? 'true' : 'false');
      if (on) activeBtn = btn;
    });
    panels.forEach((p) => {
      const on = p.dataset.wbPanel === id;
      p.classList.toggle('is-active', on);
      p.setAttribute('aria-hidden', on ? 'false' : 'true');
    });
    moveGlide(activeBtn);
    if (id === 'typed') render();
  };

  tabs.forEach((btn, idx) => {
    btn.addEventListener('click', () => setTab(btn.dataset.wbTab ?? 'tw'));
    btn.addEventListener('keydown', (e) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
      e.preventDefault();
      const next = tabs[(idx + (e.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length];
      setTab(next.dataset.wbTab ?? 'tw');
      next.focus();
    });
  });

  statusPill.addEventListener('click', () => {
    if (activeTab !== 'tw') setTab('tw');
    input.focus();
  });

  if (tabBar) {
    const resync = () => moveGlide(tabs.find((b) => b.dataset.wbTab === activeTab) ?? tabs[0]);
    requestAnimationFrame(resync);
    document.fonts?.ready.then(resync);
    window.addEventListener('resize', resync);
  }

  const tokens = () => input.value.split(/\s+/).filter(Boolean);

  const render = () => {
    const cleanVal = input.value.replace(/[\r\n]+/g, ' ');
    if (cleanVal !== input.value) input.value = cleanVal;

    const toks = tokens();
    const verdicts = toks.map(judge);
    const good = verdicts.filter((v) => v.kind === 'ok').map((v) => v.token);
    style.textContent = `${twCss('[data-tw-id="sb-card"]', good.join(' '))}\n${twCss('[data-tw-id="sb-accept"]', sandboxAccept)}`;

    const bad = new Set(verdicts.filter((v) => v.kind !== 'ok').map((v) => v.token));
    mirror.innerHTML =
      input.value
        .split(/(\s+)/)
        .map((part) => (part.trim() ? `<span${bad.has(part) ? ' class="t-bad"' : ''}>${esc(part)}</span>` : esc(part)))
        .join('') + '\u200b';

    const err = verdicts.find((v) => v.kind === 'error');
    const note = verdicts.find((v) => v.kind === 'note');
    let state: 'ok' | 'error' | 'note' = 'ok';
    pendingFix = null;
    if (err) {
      state = 'error';
      statusBadge.textContent = '1 error';
      diagTag.textContent = 'error';
      msg.innerHTML = esc(err.message ?? '').replace(`'${esc(err.token)}'`, `'<b>${esc(err.token)}</b>'`);
      if (err.fix) pendingFix = { from: err.token, to: err.fix };
    } else if (note) {
      state = 'note';
      statusBadge.textContent = 'cargo check';
      diagTag.textContent = 'note';
      msg.textContent = `Preview skips '${note.token}'; cargo check validates all 184 utilities.`;
    } else {
      statusBadge.textContent = toks.length ? `${toks.length} ${toks.length === 1 ? 'class' : 'classes'} ok` : 'ready';
      diagTag.textContent = 'ok';
      msg.textContent = toks.length
        ? `All ${toks.length} classes parse at compile time.`
        : 'Type a class like rounded-full or p-10.';
    }
    statusPill.dataset.state = state;
    diagBox.dataset.state = state;
    fixBtn.hidden = !pendingFix;
    if (pendingFix) fixBtn.textContent = `Use ${pendingFix.to}`;

    chips.forEach((c) => c.setAttribute('aria-pressed', toks.includes(c.dataset.chip!) ? 'true' : 'false'));

    const left = toks.length - good.length;
    const note2 = left ? `\n// ${left} ${left === 1 ? 'class waits' : 'classes wait'} until ${left === 1 ? 'it parses' : 'they parse'}` : '';
    typedCode.innerHTML = highlightRust(`use iss::typed::*;\n\nlet card = ${typedChain(good.join(' '))};${note2}`);
  };

  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') e.preventDefault();
  });
  input.addEventListener('input', render);

  chips.forEach((c) =>
    c.addEventListener('click', () => {
      const t = c.dataset.chip!;
      let toks = tokens();
      if (toks.includes(t)) toks = toks.filter((x) => x !== t);
      else toks = [...toks.filter((x) => !conflicts(x, t)), t];
      input.value = toks.join(' ');
      render();
    }),
  );

  fixBtn.addEventListener('click', () => {
    if (!pendingFix) return;
    const { from, to } = pendingFix;
    input.value = tokens()
      .map((x) => (x === from ? to : x))
      .join(' ');
    render();
    input.focus();
  });

  reset.addEventListener('click', () => {
    input.value = start;
    render();
  });

  const laterBtn = $<HTMLButtonElement>('[data-sb-later]', box);
  const reviewBtn = $<HTMLButtonElement>('[data-sb-review]', box);
  if (laterBtn) {
    let t = 0;
    laterBtn.addEventListener('click', () => {
      laterBtn.textContent = 'Snoozed';
      clearTimeout(t);
      t = window.setTimeout(() => {
        laterBtn.textContent = 'Later';
      }, 1500);
    });
  }
  if (reviewBtn) {
    let t = 0;
    reviewBtn.addEventListener('click', () => {
      reviewBtn.textContent = 'Reviewed';
      clearTimeout(t);
      t = window.setTimeout(() => {
        reviewBtn.textContent = 'Review';
      }, 1500);
    });
  }

  if (copyBtn) {
    let copyTimer = 0;
    copyBtn.addEventListener('click', () => {
      let snippet = `let card = container(body).tw(tw!(\n    "${input.value.trim()}"\n));`;
      if (activeTab === 'theme') {
        snippet = themeBlock(LOOK[currentLook()]);
      } else if (activeTab === 'typed') {
        snippet = typedCode.textContent ?? '';
      }
      const finish = () => {
        copyBtn.classList.add('is-copied');
        clearTimeout(copyTimer);
        copyTimer = window.setTimeout(() => copyBtn.classList.remove('is-copied'), 1600);
      };
      navigator.clipboard?.writeText(snippet).then(finish, finish);
    });
  }

  // Deep links: ?sb=<classes> opens the sandbox with that string, ?typed=1 selects the Typed tab.
  const sb = params.get('sb');
  if (sb) input.value = sb;
  if (params.get('typed') === '1') setTab('typed');
  render();
}

/* ---------------- Moment 4: Kibby waves ---------------- */

function initCta() {
  const cta = $('[data-cta]');
  if (!cta || reduced()) return;
  const wave = () => {
    if (cta.classList.contains('is-waving')) return;
    cta.classList.add('is-waving');
  };
  cta.addEventListener('animationend', () => cta.classList.remove('is-waving'));
  cta.addEventListener('pointerenter', wave);
  // One hello when the card first comes into view.
  const io = new IntersectionObserver(
    (entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        wave();
        io.disconnect();
      }
    },
    { threshold: 0.6 },
  );
  io.observe(cta);
}

/* ---------------- Live GitHub stars pill ---------------- */

function initGitHubStars() {
  const countEls = $$<HTMLElement>('[data-gh-stars]');
  const links = $$<HTMLAnchorElement>('[data-gh-stars-link]');
  if (!countEls.length) return;

  const CACHE_KEY = 'iss:gh-stars:v1';
  const TTL_MS = 15 * 60 * 1000;
  const fmt = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1).replace(/\.0$/, '')}k` : String(n));
  const apply = (count: number) => {
    const label = fmt(count);
    countEls.forEach((el) => (el.textContent = label));
    links.forEach((el) => el.setAttribute('aria-label', `Star us on GitHub (${count} stars)`));
  };

  try {
    const raw = sessionStorage.getItem(CACHE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as { count?: number; ts?: number };
      if (typeof parsed.count === 'number' && typeof parsed.ts === 'number' && Date.now() - parsed.ts < TTL_MS) {
        apply(parsed.count);
        return;
      }
    }
  } catch {
    // Ignore storage access errors.
  }

  fetch('https://api.github.com/repos/worldssmalleststudio/iss', {
    headers: { Accept: 'application/vnd.github+json' },
  })
    .then((res) => (res.ok ? res.json() : null))
    .then((data: { stargazers_count?: unknown } | null) => {
      if (data && typeof data.stargazers_count === 'number' && Number.isFinite(data.stargazers_count)) {
        apply(data.stargazers_count);
        try {
          sessionStorage.setItem(CACHE_KEY, JSON.stringify({ count: data.stargazers_count, ts: Date.now() }));
        } catch {
          // Ignore storage quota errors.
        }
      }
    })
    .catch(() => {
      // Keep build-time star count when offline or rate-limited.
    });
}

/* ---------------- Nav scroll blend ---------------- */

function initNavScroll() {
  const nav = $<HTMLElement>('[data-site-nav]') ?? $<HTMLElement>('.nav');
  if (!nav) return;
  let scrolled: boolean | null = null;
  const sync = () => {
    const next = window.scrollY > 12;
    if (next === scrolled) return;
    scrolled = next;
    nav.classList.toggle('is-scrolled', next);
  };
  sync();
  window.addEventListener('scroll', sync, { passive: true });
  window.addEventListener('pageshow', sync, { passive: true });
}

/* ---------------- Boot ---------------- */

export function boot() {
  initNavScroll();
  initLooks();
  initRadioKeys();
  initPlain();
  initCopy();
  initTokens();
  initBento();
  initXray();
  initCompareTabs();
  initSandbox();
  initCta();
  initGitHubStars();
}
