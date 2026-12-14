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
  roki: '#C46C88',
  carbon: '#F5E027',
  porcelain: '#C5D8EB',
  paper: '#B86B14',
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

/* ---------------- Moment 1b: 12-component hero bento interactions ---------------- */

function initBento() {
  const rootEl = $('[data-bento]');
  if (!rootEl) return;

  // Live tw!() inspector readout when hovering or focusing any bento card.
  const labelEl = $('[data-bento-label]', rootEl);
  const codeEl = $('[data-bento-code]', rootEl);
  if (labelEl && codeEl) {
    $$<HTMLElement>('[data-bento-card]', rootEl).forEach((card) => {
      const showCard = () => {
        labelEl.textContent = card.dataset.bentoLabel ?? '';
        codeEl.textContent = `tw!("${card.dataset.bentoTw ?? ''}")`;
      };
      card.addEventListener('pointerenter', showCard);
      card.addEventListener('focusin', showCard);
    });
  }

  // Player favorite + play/pause buttons.
  const likeBtn = $<HTMLButtonElement>('[data-like-btn]', rootEl);
  likeBtn?.addEventListener('click', () => {
    const on = likeBtn.getAttribute('aria-pressed') !== 'true';
    likeBtn.setAttribute('aria-pressed', on ? 'true' : 'false');
  });
  const playBtn = $<HTMLButtonElement>('[data-play-btn]', rootEl);
  playBtn?.addEventListener('click', () => {
    const on = playBtn.getAttribute('aria-pressed') !== 'true';
    playBtn.setAttribute('aria-pressed', on ? 'true' : 'false');
    playBtn.setAttribute('aria-label', on ? 'Pause track' : 'Play track');
  });

  // Linux Quick Settings tiles + Volume range.
  $$<HTMLButtonElement>('[data-toggle-tile]', rootEl).forEach((b) =>
    b.addEventListener('click', () => {
      const on = b.getAttribute('aria-pressed') !== 'true';
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
    }),
  );
  const volRange = $<HTMLInputElement>('[data-vol-range]', rootEl);
  const volVal = $('[data-vol-val]', rootEl);
  if (volRange && volVal) {
    volRange.addEventListener('input', () => {
      volVal.textContent = `${volRange.value}%`;
    });
  }

  // Preference switches.
  $$<HTMLButtonElement>('[data-switch]', rootEl).forEach((b) =>
    b.addEventListener('click', () => {
      const on = b.getAttribute('aria-checked') !== 'true';
      b.setAttribute('aria-checked', on ? 'true' : 'false');
    }),
  );

  // Junco inbox selection.
  const mailRows = $$<HTMLButtonElement>('[data-mail-row]', rootEl);
  mailRows.forEach((row) =>
    row.addEventListener('click', () => {
      mailRows.forEach((r) => {
        const on = r === row;
        r.classList.toggle('is-selected', on);
        r.setAttribute('aria-selected', on ? 'true' : 'false');
      });
    }),
  );

  // Command palette live search + real actions.
  const palInput = $<HTMLInputElement>('[data-pal-input]', rootEl);
  const palItems = $$<HTMLElement>('[data-pal-text]', rootEl);
  palInput?.addEventListener('input', () => {
    const q = palInput.value.trim().toLowerCase();
    palItems.forEach((item) => {
      const match = !q || (item.dataset.palText ?? '').includes(q) || (item.textContent ?? '').toLowerCase().includes(q);
      item.hidden = !match;
    });
  });
  $$<HTMLButtonElement>('[data-pal-action]', rootEl).forEach((btn) =>
    btn.addEventListener('click', () => {
      const act = btn.dataset.palAction;
      if (act === 'toggle-theme') setLook(LOOK[currentLook()].scheme === 'dark' ? 'cream' : 'roki', btn);
      if (act === 'copy-install') copyText('cargo add iced iss');
      if (act === 'toggle-plain') setPlain(!plain());
    }),
  );

  // Segmented control groups.
  $$('[data-seg-group]', rootEl).forEach((group) => {
    const btns = $$<HTMLButtonElement>('[role="radio"]', group);
    btns.forEach((b) =>
      b.addEventListener('click', () => {
        btns.forEach((o) => o.setAttribute('aria-checked', o === b ? 'true' : 'false'));
      }),
    );
  });

  // Release checklist with dynamic counter + progress bar.
  const checkList = $('[data-check-list]', rootEl);
  const checkCount = $('[data-check-count]', rootEl);
  const checkBar = $<HTMLElement>('[data-check-bar]', rootEl);
  if (checkList && checkCount && checkBar) {
    const items = $$<HTMLButtonElement>('[role="checkbox"]', checkList);
    const syncChecks = () => {
      const done = items.filter((i) => i.getAttribute('aria-checked') === 'true').length;
      checkCount.textContent = `${done} / ${items.length} ready`;
      checkBar.style.width = `${Math.round((done / items.length) * 100)}%`;
    };
    items.forEach((item) =>
      item.addEventListener('click', () => {
        const on = item.getAttribute('aria-checked') !== 'true';
        item.setAttribute('aria-checked', on ? 'true' : 'false');
        syncChecks();
      }),
    );
  }

  // Mini calendar date selection.
  const calGrid = $('[data-cal-grid]', rootEl);
  if (calGrid) {
    const days = $$<HTMLButtonElement>('.cal-day', calGrid);
    days.forEach((d) =>
      d.addEventListener('click', () => {
        days.forEach((o) => {
          const on = o === d;
          o.classList.toggle('is-active', on);
          o.setAttribute('aria-pressed', on ? 'true' : 'false');
        });
      }),
    );
  }

  // Maintainer role cycling pills.
  const roles = ['Owner', 'Maintainer', 'Reviewer'];
  $$<HTMLButtonElement>('[data-role-btn]', rootEl).forEach((b) =>
    b.addEventListener('click', () => {
      const idx = roles.indexOf(b.textContent?.trim() ?? '');
      b.textContent = roles[(idx + 1) % roles.length];
    }),
  );

  // Live backdrop-blur range tuner.
  const blurRange = $<HTMLInputElement>('[data-blur-range]', rootEl);
  const blurVal = $('[data-blur-val]', rootEl);
  const blurGlass = $<HTMLElement>('[data-blur-glass]', rootEl);
  if (blurRange && blurVal && blurGlass) {
    blurRange.addEventListener('input', () => {
      const px = `${blurRange.value}px`;
      blurVal.textContent = px;
      blurGlass.style.backdropFilter = `blur(${px}) saturate(155%)`;
      blurGlass.style.setProperty('-webkit-backdrop-filter', `blur(${px}) saturate(155%)`);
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
  const input = $<HTMLInputElement>('[data-sb-input]', box);
  const mirror = $('[data-sb-mirror]', box);
  const style = $('style[data-tw-style="sandbox"]', box);
  const diag = $('[data-sb-diag]', box);
  const badge = $('[data-diag-badge]', box);
  const msg = $('[data-diag-msg]', box);
  const fixBtn = $<HTMLButtonElement>('[data-diag-fix]', box);
  const typed = $('[data-sb-typed]', box);
  const typedCode = typed && $('code', typed);
  const typedToggle = $<HTMLButtonElement>('[data-typed-toggle]', box);
  const reset = $<HTMLButtonElement>('[data-sb-reset]', box);
  const chips = $$<HTMLButtonElement>('[data-chip]', box);
  const start = box.dataset.start ?? '';
  if (!input || !mirror || !style || !diag || !badge || !msg || !fixBtn || !typed || !typedCode || !typedToggle || !reset) return;

  let pendingFix: { from: string; to: string } | null = null;
  let lastState = 'ok';
  const tokens = () => input.value.split(/\s+/).filter(Boolean);

  const render = () => {
    const toks = tokens();
    const verdicts = toks.map(judge);
    const good = verdicts.filter((v) => v.kind === 'ok').map((v) => v.token);
    style.textContent = `${twCss('[data-tw-id="sb-card"]', good.join(' '))}\n${twCss('[data-tw-id="sb-accept"]', sandboxAccept)}`;

    const bad = new Set(verdicts.filter((v) => v.kind !== 'ok').map((v) => v.token));
    mirror.innerHTML = input.value
      .split(/(\s+)/)
      .map((part) => (part.trim() ? `<span${bad.has(part) ? ' class="t-bad"' : ''}>${esc(part)}</span>` : esc(part)))
      .join('');
    syncScroll();

    const err = verdicts.find((v) => v.kind === 'error');
    const note = verdicts.find((v) => v.kind === 'note');
    let state: 'ok' | 'error' | 'note' = 'ok';
    pendingFix = null;
    if (err) {
      state = 'error';
      badge.textContent = 'error';
      msg.innerHTML = esc(err.message ?? '').replace(`'${esc(err.token)}'`, `'<b>${esc(err.token)}</b>'`);
      if (err.fix) pendingFix = { from: err.token, to: err.fix };
    } else if (note) {
      state = 'note';
      badge.textContent = 'note';
      msg.textContent = `This preview doesn't draw '${note.token}'. ISS covers all 184 utility pages, so cargo check has the final word.`;
    } else {
      badge.textContent = 'ok';
      msg.textContent = toks.length
        ? `All ${toks.length} classes parse. tw! checks this exact string when your app compiles.`
        : 'Type a class, for example rounded-full or bg-sky-300.';
    }
    diag.dataset.state = state;
    fixBtn.hidden = !pendingFix;
    if (pendingFix) fixBtn.textContent = `Use ${pendingFix.to}`;
    if (state !== lastState && !reduced()) {
      diag.classList.remove('is-pop');
      void diag.offsetWidth;
      diag.classList.add('is-pop');
    }
    lastState = state;

    chips.forEach((c) => c.setAttribute('aria-pressed', toks.includes(c.dataset.chip!) ? 'true' : 'false'));

    if (!typed.hidden) {
      const left = toks.length - good.length;
      const note2 = left ? `\n// ${left} ${left === 1 ? 'class waits' : 'classes wait'} until ${left === 1 ? 'it parses' : 'they parse'}` : '';
      typedCode.innerHTML = highlightRust(`use iss::typed::*;\n\nlet card = ${typedChain(good.join(' '))};${note2}`);
    }
  };

  const syncScroll = () => {
    const wrapEl = mirror.parentElement;
    if (wrapEl) wrapEl.scrollLeft = input.scrollLeft;
  };

  input.addEventListener('input', render);
  input.addEventListener('scroll', syncScroll);
  input.addEventListener('keyup', syncScroll);
  input.addEventListener('select', syncScroll);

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

  typedToggle.addEventListener('click', () => {
    const on = typedToggle.getAttribute('aria-pressed') !== 'true';
    typedToggle.setAttribute('aria-pressed', on ? 'true' : 'false');
    typed.hidden = !on;
    render();
  });

  // Deep links: ?sb=<classes> opens the sandbox with that string, ?typed=1 with the builder shown.
  const sb = params.get('sb');
  if (sb) input.value = sb;
  if (params.get('typed') === '1') {
    typedToggle.setAttribute('aria-pressed', 'true');
    typed.hidden = false;
  }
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

/* ---------------- Boot ---------------- */

export function boot() {
  initLooks();
  initRadioKeys();
  initPlain();
  initCopy();
  initTokens();
  initBento();
  initXray();
  initSandbox();
  initCta();
}
