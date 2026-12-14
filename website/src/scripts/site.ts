// Home page behaviour: theme toggle with the dither wipe, ?plain=true, copy buttons, and the
// interactive panels. Every preview is regenerated from its class string with twCss, and
// every snippet with renderTwCall, so the code and the preview can never disagree.

import { heroClasses, explorerTabs, explorerClasses, explorerCall } from '../data/landing';
import { twCss } from '../lib/tw-preview';
import { renderTwCall, renderCargoError, renderTypoSource } from '../lib/render-code';

type Theme = 'light' | 'dark';

const root = document.documentElement;
const $ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) => el.querySelector<T>(sel);
const $$ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) =>
  Array.from(el.querySelectorAll<T>(sel));
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const plain = () => root.dataset.plain === 'true';

/* ---------------- Theme + dither wipe ---------------- */

const GROUND: Record<Theme, string> = { light: '#FCF9F4', dark: '#16171F' };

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

/** Ordered-dither wipe: Bayer cells of the new ground grow out from the toggle, the theme swaps under full cover, then the cover dissolves. */
function ditherWipe(theme: Theme, origin: { x: number; y: number } | undefined, swap: () => void): Promise<void> {
  return new Promise((resolve) => {
    const ground = GROUND[theme];
    // The leading edge of the wipe wears a sticker pastel: sky going dark, peach going light.
    const edgeColor = theme === 'dark' ? '#7CC4FA' : '#F5A3AE';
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
    const ox = (origin?.x ?? vw) / cell;
    const oy = (origin?.y ?? 0) / cell;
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

const currentTheme = (): Theme => (root.dataset.theme === 'dark' ? 'dark' : 'light');

function setScheme(target: string, scheme: Theme) {
  $$(`[data-scheme-target="${target}"]`).forEach((el) => (el.dataset.scheme = scheme));
  $$<HTMLButtonElement>(`[data-scheme-switch="${target}"] [role="radio"]`).forEach((b) => {
    const on = b.dataset.value === scheme;
    b.setAttribute('aria-checked', on ? 'true' : 'false');
    b.tabIndex = on ? 0 : -1;
  });
}

function applyTheme(theme: Theme) {
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  try {
    localStorage.setItem('starlight-theme', theme);
  } catch {
    // Storage can be blocked in private windows; the theme still applies for this visit.
  }
  $('meta[data-theme-color]')?.setAttribute('content', GROUND[theme]);
  $$('[data-scheme-follow]').forEach((el) => (el.dataset.scheme = theme));
  $$('[data-scheme-switch]').forEach((g) => setScheme(g.dataset.schemeSwitch!, theme));
  $$('[data-theme-toggle]').forEach((b) =>
    b.setAttribute('aria-label', theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'),
  );
}

let wiping = false;

function setTheme(theme: Theme, from?: Element | null) {
  if (theme === currentTheme() || wiping) return;
  if (reduced()) {
    applyTheme(theme);
    return;
  }
  const r = from?.getBoundingClientRect();
  const origin = r ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : undefined;
  wiping = true;
  ditherWipe(theme, origin, () => applyTheme(theme)).finally(() => {
    wiping = false;
  });
}

function initTheme() {
  applyTheme(currentTheme());
  $$('[data-theme-toggle]').forEach((b) =>
    b.addEventListener('click', () => setTheme(currentTheme() === 'dark' ? 'light' : 'dark', b)),
  );
  $$('[data-scheme-switch]').forEach((group) => {
    const target = group.dataset.schemeSwitch!;
    $$<HTMLButtonElement>('[role="radio"]', group).forEach((b) =>
      b.addEventListener('click', () => setScheme(target, b.dataset.value as Theme)),
    );
  });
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

// The sticker is the default mark. ?plain=true (or ?minimal=true) swaps in the minimal ink
// lockup; ?uwu=true is still accepted and keeps the sticker.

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
      b.classList.toggle('is-failed', !ok);
      b.setAttribute('aria-label', ok ? 'Copied' : 'Copy failed. Select the command and copy it by hand.');
      clearTimeout(t);
      t = window.setTimeout(() => {
        b.classList.remove('is-copied', 'is-failed');
        b.setAttribute('aria-label', label);
      }, 1600);
    });
  });
}

/* ---------------- Code highlight helpers ---------------- */

function hotOn(code: Element, tokens: string[], on: boolean) {
  $$(`.cls`, code).forEach((s) => {
    if (tokens.includes(s.dataset.cls ?? '')) s.classList.toggle('is-hot', on);
  });
}

/* ---------------- Hero playground ---------------- */

function initHero() {
  const panel = $('[data-hero]');
  const style = $('style[data-tw-style="hero"]');
  const code = $('[data-hero-code]');
  if (!panel || !style || !code) return;
  const chips = $$<HTMLButtonElement>('[data-hero-chip]', panel);
  const on = new Set(chips.map((c) => c.dataset.heroChip!));

  const render = (hot: string[]) => {
    const classes = heroClasses(on);
    style.textContent = twCss('[data-tw-id="hero-card"]', classes);
    code.innerHTML = renderTwCall('container', 'mail', classes, hot);
  };

  chips.forEach((c) => {
    const tw = c.dataset.heroChip!;
    c.addEventListener('click', () => {
      if (on.has(tw)) on.delete(tw);
      else on.add(tw);
      c.setAttribute('aria-pressed', on.has(tw) ? 'true' : 'false');
      render(on.has(tw) ? [tw] : []);
    });
    const hover = (v: boolean) => hotOn(code, [tw], v);
    c.addEventListener('mouseenter', () => hover(true));
    c.addEventListener('mouseleave', () => hover(false));
    c.addEventListener('focus', () => hover(true));
    c.addEventListener('blur', () => hover(false));
  });
}

/* ---------------- Utility explorer ---------------- */

function initExplorer() {
  const box = $('[data-explorer]');
  if (!box) return;
  const tabs = $$<HTMLButtonElement>('[data-xp-tab]', box);

  const select = (tab: HTMLButtonElement, focus = false) => {
    tabs.forEach((t) => {
      const on = t === tab;
      t.setAttribute('aria-selected', on ? 'true' : 'false');
      t.tabIndex = on ? 0 : -1;
      const panel = $(`[data-xp-panel="${t.dataset.xpTab}"]`, box);
      if (panel) panel.hidden = !on;
    });
    if (focus) tab.focus();
  };

  tabs.forEach((t, i) => {
    t.addEventListener('click', () => select(t));
    t.addEventListener('keydown', (e) => {
      let n = -1;
      if (e.key === 'ArrowRight') n = (i + 1) % tabs.length;
      if (e.key === 'ArrowLeft') n = (i - 1 + tabs.length) % tabs.length;
      if (e.key === 'Home') n = 0;
      if (e.key === 'End') n = tabs.length - 1;
      if (n < 0) return;
      e.preventDefault();
      select(tabs[n], true);
    });
  });

  for (const tab of explorerTabs) {
    const panel = $(`[data-xp-panel="${tab.id}"]`, box);
    const style = $(`style[data-tw-style="x-${tab.id}"]`, box);
    const code = panel && $('[data-xp-code]', panel);
    if (!panel || !style || !code) continue;
    const picks = tab.groups.map((g) => g.initial);

    const render = (hot: string[]) => {
      const classes = explorerClasses(tab, picks);
      style.textContent = twCss(`[data-tw-id="x-${tab.id}"]`, classes);
      code.innerHTML = renderTwCall(explorerCall(tab, picks), tab.child, classes, hot);
    };

    $$<HTMLButtonElement>('[data-xp-group]', panel).forEach((b) => {
      const gi = Number(b.dataset.xpGroup);
      const group = tab.groups[gi];
      b.addEventListener('click', () => {
        if (group.kind === 'toggle') {
          picks[gi] = picks[gi] === 1 ? 0 : 1;
          b.setAttribute('aria-pressed', picks[gi] === 1 ? 'true' : 'false');
          render(picks[gi] === 1 ? group.options[0].tw.split(' ') : []);
        } else {
          picks[gi] = Number(b.dataset.xpPick);
          $$<HTMLButtonElement>(`[data-xp-group="${gi}"]`, panel).forEach((x) =>
            x.setAttribute('aria-checked', x === b ? 'true' : 'false'),
          );
          render(group.options[picks[gi]].tw.split(' ').filter(Boolean));
        }
      });
    });
  }
}

/* ---------------- Compile-time checks ---------------- */

function initTypos() {
  const out = $('[data-typo-out]');
  const src = $('[data-typo-src]');
  const bad = $('[data-typo-bad]');
  const good = $('[data-typo-good]');
  if (!out) return;
  $$<HTMLButtonElement>('[data-typo]').forEach((b, _, all) =>
    b.addEventListener('click', () => {
      all.forEach((x) => {
        const on = x === b;
        x.setAttribute('aria-checked', on ? 'true' : 'false');
        x.tabIndex = on ? 0 : -1;
      });
      out.innerHTML = renderCargoError(b.dataset.classes!, b.dataset.bad!, b.dataset.message!);
      if (src) src.innerHTML = renderTypoSource(b.dataset.classes!, b.dataset.bad!);
      if (bad) bad.textContent = b.dataset.bad!;
      if (good) good.textContent = b.dataset.good!;
    }),
  );
}

function initApi() {
  const box = $('[data-api]');
  if (!box) return;
  $$<HTMLButtonElement>('[data-api-pick]', box).forEach((b, _, all) =>
    b.addEventListener('click', () => {
      const pick = b.dataset.apiPick;
      all.forEach((x) => {
        const on = x === b;
        x.setAttribute('aria-checked', on ? 'true' : 'false');
        x.tabIndex = on ? 0 : -1;
      });
      $$('[data-api-code]', box).forEach((p) => (p.hidden = p.dataset.apiCode !== pick));
    }),
  );
}

/* ---------------- Boot ---------------- */

export function boot() {
  initTheme();
  initRadioKeys();
  initPlain();
  initCopy();
  initHero();
  initExplorer();
  initTypos();
  initApi();
}
