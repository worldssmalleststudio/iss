// Home page behaviour. Every preview is regenerated from its class string with twCss, and
// every snippet from the same string, so the code and the preview can never disagree.
//
//   looks     five @theme looks, switched with an ordered-dither wipe (shared with the docs)
//   toggles   the hero's class pills turn their class off on the card and back on
//   curtain   drag between raw Iced and ISS; hover a widget to read its tw! string
//   sandbox   type classes; typos get iss_core's own diagnostic and a one-click fix

import { looks, presets, themeBlock, type Look, type LookId } from '../data/landing';
import { supports, splitVariant, decl } from '../lib/tw-preview';
import { highlightRust } from '../lib/highlight-rust';
import { typedChain } from '../lib/typed-builder';
import { suggestClassFix, unknownDiagnostic, suggestedFix } from '../lib/iss-suggest';
import { mountIssCanvas, setIssWipePaused, type MountedController, type TwClassResult } from '../lib/iss-wasm-client';

const homeWasm = new Map<string, MountedController>();
const homeWasmReadyCbs = new Map<string, Array<(ctrl: MountedController) => void>>();

function onHomeWasmReady(demoId: string, cb: (ctrl: MountedController) => void) {
  const existing = homeWasm.get(demoId);
  if (existing?.isLive()) {
    cb(existing);
    return;
  }
  const list = homeWasmReadyCbs.get(demoId) ?? [];
  list.push(cb);
  homeWasmReadyCbs.set(demoId, list);
}

function syncBlurPresetButtons(blurPx: number) {
  const btns = $$<HTMLButtonElement>('[data-blur-presets] [data-blur-px]');
  if (!btns.length) return;
  const targetPx =
    blurPx <= 1 ? 0 : blurPx <= 12 ? 8 : blurPx <= 18 ? 16 : blurPx <= 26 ? 24 : 32;
  let best: HTMLButtonElement | null = null;
  let bestDist = Infinity;
  for (const b of btns) {
    const px = Number(b.dataset.blurPx ?? '0');
    const dist = Math.abs(px - targetPx);
    if (dist < bestDist) {
      bestDist = dist;
      best = b;
    }
  }
  for (const b of btns) {
    b.setAttribute('aria-pressed', b === best ? 'true' : 'false');
  }
}

function initHomeWasm() {
  $$<HTMLElement>('[data-home-wasm]').forEach((host) => {
    if (host.dataset.bound === '1') return;
    host.dataset.bound = '1';
    const demoId = host.dataset.homeWasm;
    const canvas = $<HTMLCanvasElement>('[data-iss-canvas]', host);
    if (!demoId || !canvas) return;
    const ctrl = mountIssCanvas({
      host,
      canvas,
      demoId,
      logicalWidth: Number(host.dataset.wasmW || '480'),
      logicalHeight: Number(host.dataset.wasmH || '320'),
      minLogicalWidth: Number(host.dataset.wasmMinW || '340'),
      baseUrl: host.dataset.base ?? '',
      eager: host.dataset.wasmEager === '1',
      onStateChange:
        demoId === 'landing-glass-pass'
          ? (mask) => syncBlurPresetButtons(mask & 0xff)
          : undefined,
      onHydrated: (readyCtrl) => {
        if (demoId === 'landing-glass-pass') {
          syncBlurPresetButtons(readyCtrl.getStateMask() & 0xff);
        }
        const cbs = homeWasmReadyCbs.get(demoId);
        if (cbs) {
          homeWasmReadyCbs.delete(demoId);
          for (const cb of cbs) cb(readyCtrl);
        }
      },
    });
    homeWasm.set(demoId, ctrl);
  });
}

const root = document.documentElement;
const $ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) => el.querySelector<T>(sel);
const $$ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) =>
  Array.from(el.querySelectorAll<T>(sel));
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const uwu = () => root.dataset.uwu === 'true';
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

const IS_LITTLE_ENDIAN = new Uint32Array(new Uint8Array([1, 2, 3, 4]).buffer)[0] === 0x04030201;

function hexToU32(hex: string): number {
  const clean = hex.startsWith('#') ? hex.slice(1) : hex;
  const r = parseInt(clean.slice(0, 2), 16) & 0xff;
  const g = parseInt(clean.slice(2, 4), 16) & 0xff;
  const b = parseInt(clean.slice(4, 6), 16) & 0xff;
  return IS_LITTLE_ENDIAN
    ? ((0xff << 24) | (b << 16) | (g << 8) | r) >>> 0
    : ((r << 24) | (g << 16) | (b << 8) | 0xff) >>> 0;
}

/** Ordered-dither wipe: cells of the new ground grow out from the control, the look swaps under full cover, then the cover dissolves. */
function ditherWipe(ground: string, edgeColor: string, origin: { x: number; y: number } | undefined, swap: () => void): Promise<void> {
  return new Promise((resolve) => {
    const cell = 8;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const cols = Math.ceil(vw / cell);
    const rows = Math.ceil(vh / cell);
    const total = cols * rows;

    const canvas = document.createElement('canvas');
    canvas.setAttribute('aria-hidden', 'true');
    Object.assign(canvas.style, {
      position: 'fixed',
      inset: '0',
      width: `${cols * cell}px`,
      height: `${rows * cell}px`,
      pointerEvents: 'none',
      zIndex: '400',
      imageRendering: 'pixelated',
      contain: 'strict',
      transform: 'translateZ(0)',
      willChange: 'transform',
    });
    canvas.width = cols;
    canvas.height = rows;
    document.body.appendChild(canvas);

    const ctx = canvas.getContext('2d');
    if (!ctx) {
      canvas.remove();
      swap();
      resolve();
      return;
    }

    const ox = (origin?.x ?? vw / 2) / cell;
    const oy = (origin?.y ?? vh / 2) / cell;
    const maxD = Math.max(1e-4, Math.hypot(Math.max(ox, cols - ox), Math.max(oy, rows - oy)));
    const dist = new Float32Array(total);
    const thr = new Float32Array(total);
    for (let y = 0; y < rows; y++) {
      const bayerRow = (y & 7) * 8;
      const rowOff = y * cols;
      const dy = y - oy;
      for (let x = 0; x < cols; x++) {
        const idx = rowOff + x;
        dist[idx] = Math.hypot(x - ox, dy) / maxD;
        thr[idx] = BAYER8[bayerRow + (x & 7)];
      }
    }

    const groundU32 = hexToU32(ground);
    const edgeU32 = hexToU32(edgeColor);
    const img = ctx.createImageData(cols, rows);
    const pixels = new Uint32Array(img.data.buffer);
    const spread = 0.7;
    const front = 0.06;

    const draw = (p: number, covering: boolean) => {
      const base = p * (1 + spread);
      if (covering) {
        for (let i = 0; i < total; i++) {
          const f = base - dist[i] * spread;
          const t = thr[i];
          if (t < f) {
            const diff = f - t;
            pixels[i] = diff < front ? edgeU32 : groundU32;
          } else {
            pixels[i] = 0;
          }
        }
      } else {
        for (let i = 0; i < total; i++) {
          const f = base - dist[i] * spread;
          const t = thr[i];
          if (t >= f) {
            const diff = t - f;
            pixels[i] = diff < front ? edgeU32 : groundU32;
          } else {
            pixels[i] = 0;
          }
        }
      }
      ctx.putImageData(img, 0, 0);
    };

    setIssWipePaused(true);
    root.classList.add('is-wiping');
    const coverMs = 300;
    const revealMs = 360;
    const t0 = performance.now();
    let swapped = false;
    let revealStart = 0;

    const finish = () => {
      if (!swapped) {
        swapped = true;
        swap();
      }
      canvas.remove();
      root.classList.remove('is-wiping');
      setIssWipePaused(false);
      resolve();
    };

    const tick = (now: number) => {
      if (!swapped) {
        const t = now - t0;
        if (t < coverMs) {
          draw(easeInOut(t / coverMs), true);
          requestAnimationFrame(tick);
          return;
        }
        // Paint full opaque cover, swap theme tokens underneath with transitions frozen,
        // then start the reveal cleanly on the next frame so zero jump or flash occurs.
        draw(1, true);
        swapped = true;
        swap();
        revealStart = performance.now();
        requestAnimationFrame(tick);
        return;
      }

      const rt = now - revealStart;
      if (rt < revealMs) {
        draw(easeInOut(rt / revealMs), false);
        requestAnimationFrame(tick);
      } else {
        finish();
      }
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
  homeWasm.forEach((ctrl) => ctrl.syncLook());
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

/* ---------------- ?uwu=true easter egg ---------------- */

function setUwu(on: boolean) {
  if (on) root.dataset.uwu = 'true';
  else delete root.dataset.uwu;
  const url = new URL(location.href);
  url.searchParams.delete('minimal');
  url.searchParams.delete('plain');
  if (on) url.searchParams.set('uwu', 'true');
  else url.searchParams.delete('uwu');
  history.replaceState(null, '', url);
  syncUwu();
}

function syncUwu() {
  $$<HTMLAnchorElement>('[data-uwu-toggle]').forEach((a) => (a.href = uwu() ? '/' : '/?uwu=true'));
}

function initUwu() {
  syncUwu();
  $$('[data-uwu-toggle]').forEach((a) =>
    a.addEventListener('click', (e) => {
      e.preventDefault();
      setUwu(!uwu());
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

/* ---------------- Moment 1: live Rust WASM hero toggles ---------------- */

function initTokens() {
  const btns = $$<HTMLButtonElement>('[data-tok][data-tok-bit]');
  if (!btns.length) return;
  let mask = 0x3f;
  const pushMask = () => {
    homeWasm.get('landing-soft-static')?.setParams(mask, 0);
  };
  btns.forEach((b) => {
    const bit = Number(b.dataset.tokBit ?? '-1');
    if (bit < 0 || bit > 5) return;
    b.addEventListener('click', () => {
      mask ^= 1 << bit;
      const on = (mask & (1 << bit)) !== 0;
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      pushMask();
    });
  });
  onHomeWasmReady('landing-soft-static', () => {
    if (mask !== 0x3f) pushMask();
  });
}

/* ---------------- Moment 1b: live Rust WASM glass blur presets ---------------- */

function initBento() {
  const blurPresets = $<HTMLElement>('[data-blur-presets]');
  if (!blurPresets) return;
  const btns = $$<HTMLButtonElement>('[data-blur-px]', blurPresets);
  btns.forEach((btn) => {
    btn.addEventListener('click', () => {
      const px = Number(btn.dataset.blurPx ?? '24');
      syncBlurPresetButtons(px);
      homeWasm.get('landing-glass-pass')?.setBlurPx(px);
    });
  });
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
  if (!input || !mirror || !statusPill || !statusBadge || !diagBox || !diagTag || !msg || !fixBtn || !typedPanel || !typedCode || !reset) return;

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

  const applySandboxUi = (toks: string[], wasmRes: TwClassResult | null) => {
    let bad = new Set<string>();
    let good: string[] = toks;
    let state: 'ok' | 'error' | 'note' = 'ok';
    pendingFix = null;

    if (wasmRes !== null) {
      if (!wasmRes.ok && wasmRes.diagnostic) {
        state = 'error';
        const diag = wasmRes.diagnostic;
        const badMatch = diag.match(/unknown Tailwind class '([^']+)'/) ?? diag.match(/'([^']+)'/);
        const badTok = badMatch?.[1] ?? '';
        if (badTok) bad.add(badTok);
        good = toks.filter((t) => !bad.has(t));
        statusBadge.textContent = '1 error';
        diagTag.textContent = 'error';
        msg.innerHTML = badTok
          ? esc(diag).replace(`'${esc(badTok)}'`, `'<b>${esc(badTok)}</b>'`)
          : esc(diag);
        const fix = suggestedFix(diag);
        if (badTok && fix) pendingFix = { from: badTok, to: fix };
      } else {
        statusBadge.textContent = toks.length ? `${toks.length} ${toks.length === 1 ? 'class' : 'classes'} ok` : 'ready';
        diagTag.textContent = 'ok';
        msg.textContent = toks.length
          ? `All ${toks.length} classes parsed by Rust iss::parse_classes.`
          : 'Type a class like rounded-full or p-10.';
      }
    } else {
      const verdicts = toks.map(judge);
      good = verdicts.filter((v) => v.kind === 'ok').map((v) => v.token);
      bad = new Set(verdicts.filter((v) => v.kind !== 'ok').map((v) => v.token));
      const err = verdicts.find((v) => v.kind === 'error');
      const note = verdicts.find((v) => v.kind === 'note');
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
        msg.textContent = `Waiting for Rust WASM parser for '${note.token}'.`;
      } else {
        statusBadge.textContent = toks.length ? `${toks.length} ${toks.length === 1 ? 'class' : 'classes'} ok` : 'ready';
        diagTag.textContent = 'ok';
        msg.textContent = toks.length
          ? `All ${toks.length} classes parse at compile time.`
          : 'Type a class like rounded-full or p-10.';
      }
    }

    mirror.innerHTML =
      input.value
        .split(/(\s+)/)
        .map((part) => (part.trim() ? `<span${bad.has(part) ? ' class="t-bad"' : ''}>${esc(part)}</span>` : esc(part)))
        .join('') + '\u200b';

    statusPill.dataset.state = state;
    diagBox.dataset.state = state;
    fixBtn.hidden = !pendingFix;
    if (pendingFix) fixBtn.textContent = `Use ${pendingFix.to}`;

    chips.forEach((c) => c.setAttribute('aria-pressed', toks.includes(c.dataset.chip!) ? 'true' : 'false'));

    const left = toks.length - good.length;
    const note2 = left ? `\n// ${left} ${left === 1 ? 'class waits' : 'classes wait'} until ${left === 1 ? 'it parses' : 'they parse'}` : '';
    typedCode.innerHTML = highlightRust(`use iss::typed::*;\n\nlet card = ${typedChain(good.join(' '))};${note2}`);
  };

  const render = () => {
    const cleanVal = input.value.replace(/[\r\n]+/g, ' ');
    if (cleanVal !== input.value) input.value = cleanVal;

    const toks = tokens();
    applySandboxUi(toks, null);

    const kibby = homeWasm.get('landing-kibby-review');
    if (kibby) {
      kibby.setTwClasses(cleanVal, (wasmRes) => {
        if (input.value.replace(/[\r\n]+/g, ' ') === cleanVal) {
          applySandboxUi(tokens(), wasmRes);
        }
      });
    }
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
  onHomeWasmReady('landing-kibby-review', () => render());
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
  initHomeWasm();
  initLooks();
  initRadioKeys();
  initUwu();
  initCopy();
  initTokens();
  initBento();
  initCompareTabs();
  initSandbox();
  initCta();
  initGitHubStars();
}
