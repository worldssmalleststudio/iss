// Landing page behaviour. Plain DOM, no framework.

type Look = 'daylight' | 'midnight' | 'paper' | 'smoked';
const LOOKS: Look[] = ['daylight', 'midnight', 'paper', 'smoked'];
const LOOK_NAMES: Record<Look, string> = {
  daylight: 'Daylight',
  midnight: 'Midnight',
  paper: 'Paper',
  smoked: 'Smoked Glass',
};
const THEME_COLOR: Record<Look, string> = {
  daylight: '#DCEBF7',
  midnight: '#0D111C',
  paper: '#F3EFE7',
  smoked: '#111318',
};
const DARK: Record<Look, boolean> = { daylight: false, midnight: true, paper: false, smoked: true };

const root = document.documentElement;
const $ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) => el.querySelector<T>(sel);
const $$ = <T extends Element = HTMLElement>(sel: string, el: ParentNode = document) =>
  Array.from(el.querySelectorAll<T>(sel));
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

const listeners = new Set<() => void>();
const onStateChange = (fn: () => void) => listeners.add(fn);
const emit = () => listeners.forEach((fn) => fn());

function currentLook(): Look {
  const l = root.dataset.look as Look;
  return LOOKS.includes(l) ? l : 'daylight';
}

/* ---------------- Looks + dither wipe ---------------- */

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

function tokensFor(look: Look): { ground: string; accent: string } {
  const probe = document.createElement('span');
  probe.dataset.lookScope = look;
  probe.style.display = 'none';
  document.body.appendChild(probe);
  const cs = getComputedStyle(probe);
  const ground = cs.getPropertyValue('--bg').trim() || THEME_COLOR[look];
  const accent = cs.getPropertyValue('--accent').trim() || '#2f6bde';
  probe.remove();
  return { ground, accent };
}

/** Ordered-dither wipe: Bayer cells of the new ground grow out from the origin, the look swaps under full cover, then the cover dissolves. */
function ditherWipe(look: Look, origin: { x: number; y: number } | undefined, swap: () => void): Promise<void> {
  return new Promise((resolve) => {
    const { ground, accent } = tokensFor(look);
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
      ctx.fillStyle = accent;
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

let wiping = false;

function applyLook(look: Look) {
  root.dataset.look = look;
  try {
    localStorage.setItem('iss-look', look);
    localStorage.setItem('starlight-theme', DARK[look] ? 'dark' : 'light');
  } catch {
    // Storage can be blocked in private windows; the look still applies for this visit.
  }
  $('meta[data-theme-color]')?.setAttribute('content', THEME_COLOR[look]);
  syncLookControls();
  emit();
}

export function setLook(look: Look, from?: Element | null) {
  if (look === currentLook() || wiping) return;
  if (reduced()) {
    applyLook(look);
    return;
  }
  const r = from?.getBoundingClientRect();
  const origin = r ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : undefined;
  wiping = true;
  ditherWipe(look, origin, () => applyLook(look)).finally(() => {
    wiping = false;
  });
}

function placeThumb(animate = true) {
  const group = $('[data-looks]');
  const thumb = $('.looks-thumb', group ?? document);
  const on = group ? $<HTMLButtonElement>('.look-btn[aria-checked="true"]', group) : null;
  if (!group || !thumb || !on) return;
  if (!animate) thumb.style.transition = 'none';
  group.style.setProperty('--tx', `${on.offsetLeft}px`);
  group.style.setProperty('--tw', `${on.offsetWidth}px`);
  if (!animate) {
    void thumb.offsetWidth;
    thumb.style.transition = '';
  }
}

function syncLookControls() {
  const look = currentLook();
  $$<HTMLButtonElement>('[data-look-set]').forEach((b) => {
    const on = b.dataset.lookSet === look;
    b.setAttribute('aria-checked', on ? 'true' : 'false');
    if (b.classList.contains('look-btn')) b.tabIndex = on ? 0 : -1;
  });
  requestAnimationFrame(() => placeThumb(true));
}

function initLooks() {
  syncLookControls();
  placeThumb(false);
  document.fonts?.ready.then(() => placeThumb(false));
  window.addEventListener('resize', () => placeThumb(false));

  $$<HTMLButtonElement>('[data-look-set]').forEach((b) =>
    b.addEventListener('click', () => setLook(b.dataset.lookSet as Look, b)),
  );

  // Arrow keys move through the nav radiogroup and the gallery.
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

  document.addEventListener('keydown', (e) => {
    if (e.key !== 't' && e.key !== 'T') return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const t = e.target as HTMLElement;
    if (t.closest('input, textarea, [contenteditable="true"]')) return;
    const next = LOOKS[(LOOKS.indexOf(currentLook()) + 1) % LOOKS.length];
    setLook(next, $(`.look-btn[data-look-set="${next}"]`));
  });
}

/* ---------------- uwu ---------------- */

function setUwu(on: boolean) {
  if (on) root.dataset.uwu = 'true';
  else delete root.dataset.uwu;
  const url = new URL(location.href);
  if (on) url.searchParams.set('uwu', 'true');
  else url.searchParams.delete('uwu');
  history.replaceState(null, '', url);
  syncUwu();
  emit();
}

function syncUwu() {
  const on = root.dataset.uwu === 'true';
  $$<HTMLAnchorElement>('[data-uwu-toggle]').forEach((a) => {
    a.textContent = on ? '?uwu=false' : '?uwu=true';
    a.href = on ? '/' : '/?uwu=true';
  });
}

function initUwu() {
  syncUwu();
  $$('[data-uwu-toggle]').forEach((a) =>
    a.addEventListener('click', (e) => {
      e.preventDefault();
      setUwu(root.dataset.uwu !== 'true');
      if (root.dataset.uwu === 'true') window.scrollTo({ top: 0, behavior: reduced() ? 'auto' : 'smooth' });
    }),
  );
  $$('[data-uwu-off]').forEach((a) =>
    a.addEventListener('click', (e) => {
      e.preventDefault();
      setUwu(false);
    }),
  );
}

/* ---------------- Small shared bits ---------------- */

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    // Clipboard can be denied; the visual confirmation still plays so the control never looks dead.
  }
}

function initCopy() {
  $$<HTMLButtonElement>('[data-copy]').forEach((b) => {
    let t = 0;
    b.addEventListener('click', () => {
      copyText(b.dataset.copy ?? '');
      b.classList.add('is-copied');
      clearTimeout(t);
      t = window.setTimeout(() => b.classList.remove('is-copied'), 1400);
    });
  });
}

function initPeek() {
  $$<HTMLButtonElement>('[data-peek-for]').forEach((b) => {
    const target = $(`[data-peek="${b.dataset.peekFor}"]`);
    if (!target) return;
    b.addEventListener('click', () => {
      const on = !target.classList.contains('is-peek');
      target.classList.toggle('is-peek', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
    });
  });
}

function setRangeFill(input: HTMLInputElement) {
  const min = Number(input.min || 0);
  const max = Number(input.max || 100);
  input.style.setProperty('--p', `${((Number(input.value) - min) / (max - min)) * 100}%`);
}

/* ---------------- Desktop: bar, mail, player, quick settings ---------------- */

type Mail = {
  id: string;
  from: string;
  initials: string;
  av: string;
  subject: string;
  snippet: string;
  time: string;
  unread: boolean;
  starred: boolean;
  body: string[];
};

const desktop = { playing: false, night: false, vault: false };

function initClock() {
  const date = $('[data-clock] .date');
  const time = $('[data-clock-time]');
  const tick = () => {
    const d = new Date();
    if (time) time.textContent = d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
    if (date)
      date.innerHTML = `${d.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }).replace(',', '')}&nbsp;&nbsp;`;
  };
  tick();
  setInterval(tick, 15000);

  $$<HTMLButtonElement>('[data-ws]').forEach((b, _, all) =>
    b.addEventListener('click', () => all.forEach((x) => x.setAttribute('aria-current', x === b ? 'true' : 'false'))),
  );
}

function initMail() {
  const win = $('[data-mail]');
  const data = $('#mail-data');
  if (!win || !data) return;
  const mails: Mail[] = JSON.parse(data.textContent || '[]');
  const byId = new Map(mails.map((m) => [m.id, m]));
  const rowsHost = $('[data-mail-rows]', win)!;
  const toast = $('[data-toast]', win)!;
  const toastText = $('[data-toast-text]', win)!;
  const count = $('[data-unread-count]', win);
  const starBtn = $<HTMLButtonElement>('[data-reader-star]', win)!;
  const input = $<HTMLInputElement>('[data-compose-input]', win)!;
  const send = $<HTMLButtonElement>('[data-compose-send]', win)!;
  let current = mails[0].id;
  let toastTimer = 0;
  let undo: (() => void) | null = null;

  const rows = () => $$<HTMLButtonElement>('.row', rowsHost);
  const rowFor = (id: string) => $<HTMLButtonElement>(`.row[data-mail-id="${id}"]`, rowsHost);

  function showToast(text: string, action?: { label: string; run: () => void }) {
    toastText.textContent = text;
    $('.toast-action', toast)?.remove();
    undo = action?.run ?? null;
    if (action) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'toast-action';
      b.textContent = action.label;
      b.addEventListener('click', () => {
        undo?.();
        undo = null;
        toast.classList.remove('is-on');
      });
      toast.appendChild(b);
    }
    toast.classList.add('is-on');
    clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => toast.classList.remove('is-on'), action ? 4200 : 2200);
  }

  function updateCount() {
    const n = mails.filter((m) => m.unread && rowFor(m.id)).length;
    if (count) count.textContent = n ? `${n} unread` : 'All read';
  }

  function open(id: string, fromUser = true) {
    const m = byId.get(id);
    if (!m) return;
    current = id;
    rows().forEach((r) => r.setAttribute('aria-current', r.dataset.mailId === id ? 'true' : 'false'));
    m.unread = false;
    rowFor(id)?.classList.remove('is-unread');
    $('[data-reader-subj]', win)!.textContent = m.subject;
    $('[data-reader-name]', win)!.textContent = m.from;
    $('[data-reader-time]', win)!.textContent = m.time;
    const av = $('[data-reader-av]', win)!;
    av.textContent = m.initials;
    av.style.setProperty('--av', m.av);
    const body = $('[data-reader-body]', win)!;
    body.replaceChildren(
      ...m.body.map((t) => {
        const p = document.createElement('p');
        p.textContent = t;
        return p;
      }),
    );
    starBtn.setAttribute('aria-pressed', m.starred ? 'true' : 'false');
    input.placeholder = `Reply to ${m.from.split(' ')[0]}`;
    if (fromUser) win.classList.add('is-reading');
    updateCount();
  }

  rowsHost.addEventListener('click', (e) => {
    const r = (e.target as HTMLElement).closest<HTMLButtonElement>('.row');
    if (r?.dataset.mailId) open(r.dataset.mailId);
  });

  $('[data-reader-back]', win)?.addEventListener('click', () => win.classList.remove('is-reading'));

  starBtn.addEventListener('click', () => {
    const m = byId.get(current);
    if (!m) return;
    m.starred = !m.starred;
    starBtn.setAttribute('aria-pressed', m.starred ? 'true' : 'false');
    rowFor(current)?.classList.toggle('is-starred', m.starred);
  });

  $('[data-reader-archive]', win)?.addEventListener('click', () => {
    const row = rowFor(current);
    if (!row) return;
    const list = rows();
    const idx = list.indexOf(row);
    const next = list[idx + 1] ?? list[idx - 1];
    const placeholder = row.nextSibling;
    const archived = current;
    row.classList.add('is-leaving');
    window.setTimeout(
      () => {
        row.remove();
        if (next?.dataset.mailId) open(next.dataset.mailId, false);
        updateCount();
        showToast('Archived', {
          label: 'Undo',
          run: () => {
            row.classList.remove('is-leaving');
            rowsHost.insertBefore(row, placeholder && placeholder.parentNode === rowsHost ? placeholder : null);
            open(archived, false);
          },
        });
      },
      reduced() ? 0 : 200,
    );
  });

  $('[data-reader-reply]', win)?.addEventListener('click', () => input.focus());

  input.addEventListener('input', () => {
    send.disabled = input.value.trim().length === 0;
  });
  $('[data-compose]', win)?.addEventListener('submit', (e) => {
    e.preventDefault();
    if (!input.value.trim()) return;
    const m = byId.get(current);
    input.value = '';
    send.disabled = true;
    showToast(`Reply sent to ${m?.from.split(' ')[0] ?? 'them'}`);
  });

  const search = $<HTMLInputElement>('[data-mail-search]', win);
  search?.addEventListener('input', () => {
    const q = search.value.trim().toLowerCase();
    rows().forEach((r) => {
      const m = byId.get(r.dataset.mailId || '');
      const hay = m ? `${m.from} ${m.subject} ${m.snippet}`.toLowerCase() : '';
      r.hidden = q.length > 0 && !hay.includes(q);
    });
  });

  open(current, false);
}

function initPlayer() {
  const win = $('[data-player]');
  if (!win) return;
  const pos = $<HTMLInputElement>('[data-np-pos]', win)!;
  const cur = $('[data-np-cur]', win)!;
  const play = $<HTMLButtonElement>('[data-np-play]', win)!;
  const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
  let timer = 0;

  const render = () => {
    cur.textContent = fmt(Number(pos.value));
    setRangeFill(pos);
    win.classList.toggle('is-playing', desktop.playing);
    play.setAttribute('aria-label', desktop.playing ? 'Pause' : 'Play');
  };

  const setPlaying = (on: boolean) => {
    desktop.playing = on;
    clearInterval(timer);
    if (on)
      timer = window.setInterval(() => {
        const v = Number(pos.value) + 1;
        pos.value = String(v > Number(pos.max) ? 0 : v);
        render();
      }, 1000);
    render();
    emit();
  };

  play.addEventListener('click', () => setPlaying(!desktop.playing));
  pos.addEventListener('input', render);
  $('[data-np-prev]', win)?.addEventListener('click', () => {
    pos.value = '0';
    render();
  });
  $('[data-np-next]', win)?.addEventListener('click', () => {
    pos.value = '0';
    render();
  });
  render();
  musicToggle = () => setPlaying(!desktop.playing);
}

let musicToggle: () => void = () => {};
let nightToggle: () => void = () => {};
let vaultToggle: () => void = () => {};

function initQuickSettings() {
  const desk = $('[data-desk]');
  $$<HTMLButtonElement>('[data-qt]').forEach((b) => {
    const set = (on: boolean) => {
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      const state = $('.qt-state', b);
      if (state) state.textContent = on ? b.dataset.on ?? 'On' : b.dataset.off ?? 'Off';
      if (b.dataset.qt === 'night') {
        desktop.night = on;
        if (desk) desk.dataset.nightlight = on ? 'true' : 'false';
        emit();
      }
      if (b.dataset.qt === 'wifi') {
        const tray = $('[data-tray-wifi]');
        if (tray) tray.style.opacity = on ? '1' : '0.35';
      }
    };
    b.addEventListener('click', () => set(b.getAttribute('aria-pressed') !== 'true'));
    if (b.dataset.qt === 'night') nightToggle = () => set(!desktop.night);
  });
  $$<HTMLInputElement>('[data-qs-range]').forEach((r) => {
    const val = r.parentElement ? $('[data-qs-val]', r.parentElement) : null;
    const render = () => {
      setRangeFill(r);
      if (val) val.textContent = r.value;
    };
    r.addEventListener('input', render);
    render();
  });
}

/* ---------------- Vault ---------------- */

function initVault() {
  const vault = $('[data-vault]');
  if (!vault) return;
  const btn = $<HTMLButtonElement>('[data-vault-btn]', vault)!;
  const state = $('[data-vault-state]', vault)!;
  const render = () => {
    vault.classList.toggle('is-open', desktop.vault);
    btn.textContent = desktop.vault ? 'Lock' : 'Unlock';
    btn.setAttribute('aria-pressed', desktop.vault ? 'true' : 'false');
    state.textContent = desktop.vault ? 'Unlocked · 48 items' : 'Locked · 48 items';
    $$<HTMLElement>('[data-secret]', vault).forEach((s) => {
      s.textContent = desktop.vault ? s.dataset.secret ?? '' : '••••••••';
    });
  };
  vaultToggle = () => {
    desktop.vault = !desktop.vault;
    render();
    emit();
  };
  btn.addEventListener('click', vaultToggle);
  $$<HTMLButtonElement>('[data-vault-copy]', vault).forEach((b) =>
    b.addEventListener('click', () => {
      copyText(b.dataset.vaultCopy ?? '');
      b.style.color = 'var(--accent)';
      window.setTimeout(() => (b.style.color = ''), 900);
    }),
  );
  render();
}

/* ---------------- Command palette ---------------- */

function initPalette() {
  const pal = $('[data-palette]');
  if (!pal) return;
  const input = $<HTMLInputElement>('[data-pal-input]', pal)!;
  const list = $('[data-pal-list]', pal)!;
  const status = $('[data-pal-status]', pal)!;
  const items = $$<HTMLButtonElement>('.pal-item', list);
  let active: HTMLButtonElement | null = items[0] ?? null;

  const empty = document.createElement('li');
  empty.className = 'pal-empty';
  empty.textContent = 'No commands match. Try "dark" or "vault".';
  empty.hidden = true;
  list.appendChild(empty);

  const labels = () => {
    const set = (id: string, text: string) => {
      const el = $(`[data-cmd="${id}"] [data-cmd-label]`, list);
      if (el) el.textContent = text;
    };
    set('vault', desktop.vault ? 'Lock the vault' : 'Unlock the vault');
    set('music', desktop.playing ? 'Pause Night Ferry' : 'Play Night Ferry');
    set('night', desktop.night ? 'Turn off Night light' : 'Turn on Night light');
    set('uwu', root.dataset.uwu === 'true' ? 'Turn off uwu mode' : 'Turn on uwu mode');
    const look = currentLook();
    LOOKS.forEach((l) => {
      const b = $(`[data-cmd="look-${l}"]`, list);
      if (!b) return;
      let hint = $('.hint', b);
      if (l === look) {
        if (!hint) {
          hint = document.createElement('span');
          hint.className = 'hint';
          b.appendChild(hint);
        }
        hint.textContent = 'Current';
      } else hint?.remove();
    });
  };
  onStateChange(labels);
  labels();

  const visible = () => items.filter((b) => !b.closest('li')!.hidden);

  const select = (b: HTMLButtonElement | null, scroll = true) => {
    active = b;
    items.forEach((x) => x.setAttribute('aria-selected', x === b ? 'true' : 'false'));
    if (b) {
      input.setAttribute('aria-activedescendant', b.id);
      if (scroll) b.scrollIntoView({ block: 'nearest' });
    } else input.removeAttribute('aria-activedescendant');
  };

  const filter = () => {
    const q = input.value.trim().toLowerCase();
    const words = q.split(/\s+/).filter(Boolean);
    items.forEach((b) => {
      const hay = `${b.textContent} ${b.closest('li')?.previousElementSibling?.textContent ?? ''}`.toLowerCase();
      b.closest('li')!.hidden = words.length > 0 && !words.every((w) => hay.includes(w));
    });
    $$('.pal-group', list).forEach((g) => {
      let n = g.nextElementSibling as HTMLElement | null;
      let any = false;
      while (n && !n.classList.contains('pal-group') && n !== empty) {
        if (!n.hidden) any = true;
        n = n.nextElementSibling as HTMLElement | null;
      }
      g.hidden = !any;
    });
    const vis = visible();
    empty.hidden = vis.length > 0;
    select(vis[0] ?? null, false);
    list.scrollTop = 0;
  };

  const say = (text: string) => {
    status.textContent = text;
  };

  const run = (b: HTMLButtonElement | null) => {
    if (!b) return;
    const id = b.dataset.cmd ?? '';
    if (id.startsWith('look-')) {
      const look = id.slice(5) as Look;
      setLook(look, b);
      say(`Switched to ${LOOK_NAMES[look]}`);
    } else if (id === 'vault') {
      vaultToggle();
      say(desktop.vault ? 'Vault unlocked' : 'Vault locked');
    } else if (id === 'music') {
      musicToggle();
      say(desktop.playing ? 'Playing Night Ferry' : 'Paused');
    } else if (id === 'night') {
      nightToggle();
      say(desktop.night ? 'Night light on' : 'Night light off');
    } else if (id === 'copy') {
      copyText('cargo add iced iss');
      say('Copied cargo add iced iss');
    } else if (id === 'uwu') {
      setUwu(root.dataset.uwu !== 'true');
      say(root.dataset.uwu === 'true' ? 'uwu mode on' : 'uwu mode off');
    } else if (b.dataset.href) {
      say(`Opening ${b.textContent?.trim()}`);
      window.location.href = b.dataset.href;
    }
  };

  input.addEventListener('input', filter);
  input.addEventListener('keydown', (e) => {
    const vis = visible();
    const i = active ? vis.indexOf(active) : -1;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      select(vis[(i + 1) % vis.length] ?? null);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      select(vis[(i - 1 + vis.length) % vis.length] ?? null);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      run(active);
    } else if (e.key === 'Escape') {
      input.value = '';
      filter();
    }
  });
  list.addEventListener('pointermove', (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.pal-item');
    if (b && b !== active) select(b, false);
  });
  list.addEventListener('click', (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.pal-item');
    if (b) {
      select(b, false);
      run(b);
    }
  });

  document.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'K')) {
      e.preventDefault();
      input.focus({ preventScroll: true });
      pal.scrollIntoView({ block: 'center', behavior: reduced() ? 'auto' : 'smooth' });
    }
  });
}

/* ---------------- Tactile tiles ---------------- */

function initSlide() {
  const slide = $('[data-slide]');
  if (!slide) return;
  const thumb = $<HTMLButtonElement>('[data-slide-thumb]', slide)!;
  const note = $('[data-slide-note]');
  const idle = note?.textContent ?? '';
  let max = 0;
  let x = 0;
  let startX = 0;
  let lastX = 0;
  let lastT = 0;
  let vel = 0;
  let dragging = false;
  let moved = false;
  let done = false;

  const set = (v: number) => {
    x = v;
    slide.style.setProperty('--x', `${v}px`);
    slide.style.setProperty('--k', String(max ? clamp(v / max, 0, 1) : 0));
  };

  const finish = () => {
    done = true;
    slide.classList.add('is-settling', 'is-done');
    set(max);
    if (note) note.textContent = 'Installing 3 updates';
    window.setTimeout(() => note && (note.textContent = 'Updates installed'), 1100);
    window.setTimeout(() => {
      slide.classList.remove('is-done');
      set(0);
      done = false;
      if (note) note.textContent = idle;
    }, 2800);
  };

  thumb.addEventListener('pointerdown', (e) => {
    if (done) return;
    max = slide.clientWidth - thumb.offsetWidth - 12;
    dragging = true;
    moved = false;
    startX = e.clientX - x;
    lastX = e.clientX;
    lastT = performance.now();
    vel = 0;
    thumb.setPointerCapture(e.pointerId);
    slide.classList.add('is-dragging');
    slide.classList.remove('is-settling');
  });
  thumb.addEventListener('pointermove', (e) => {
    if (!dragging) return;
    const now = performance.now();
    vel = (e.clientX - lastX) / Math.max(1, now - lastT);
    lastX = e.clientX;
    lastT = now;
    let v = e.clientX - startX;
    if (Math.abs(v) > 3) moved = true;
    if (v < 0) v = v * 0.2;
    if (v > max) v = max + (v - max) * 0.2;
    set(v);
  });
  const release = () => {
    if (!dragging) return;
    dragging = false;
    slide.classList.remove('is-dragging');
    slide.classList.add('is-settling');
    if (x > max * 0.86 || (vel > 0.9 && x > max * 0.3)) finish();
    else set(0);
  };
  thumb.addEventListener('pointerup', release);
  thumb.addEventListener('pointercancel', release);
  thumb.addEventListener('click', () => {
    if (moved || done) return;
    max = slide.clientWidth - thumb.offsetWidth - 12;
    finish();
  });
}

function initRing() {
  const ring = $('[data-ring]');
  const btn = $<HTMLButtonElement>('[data-ring-btn]');
  if (!ring || !btn) return;
  const pct = $('[data-ring-pct]', ring)!;
  const sub = $('[data-ring-sub]', ring)!;
  const label = $('[data-ring-btn-label]', btn)!;
  let v = 72;
  let running = false;
  let raf = 0;
  let last = 0;

  const render = () => {
    ring.style.setProperty('--v', v.toFixed(2));
    ring.setAttribute('aria-valuenow', String(Math.round(v)));
    pct.textContent = String(Math.round(v));
    sub.textContent = v >= 100 ? 'Done' : running ? 'Downloading' : 'Paused';
    label.textContent = v >= 100 ? 'Download again' : running ? 'Pause' : 'Resume download';
    btn.classList.toggle('is-running', running);
  };
  const step = (now: number) => {
    const dt = now - last;
    last = now;
    v = Math.min(100, v + dt * 0.022);
    if (v >= 100) running = false;
    render();
    if (running) raf = requestAnimationFrame(step);
  };
  btn.addEventListener('click', () => {
    if (v >= 100) v = 0;
    running = !running;
    cancelAnimationFrame(raf);
    if (running) {
      last = performance.now();
      raf = requestAnimationFrame(step);
    }
    render();
  });
  render();
}

function initStack() {
  const stack = $('[data-stack]');
  if (!stack) return;
  const note = $('[data-stack-note]');
  const idle = note?.textContent ?? '';
  const all = $$<HTMLElement>('[data-note]', stack);
  let dragMoved = false;

  const reindex = () => $$<HTMLElement>('[data-note]:not(.is-gone)', stack).forEach((n, i) => n.style.setProperty('--i', String(i)));

  const toggle = () => {
    const on = !stack.classList.contains('is-fanned');
    stack.classList.toggle('is-fanned', on);
    stack.setAttribute('aria-expanded', on ? 'true' : 'false');
  };
  stack.addEventListener('click', () => {
    if (dragMoved) {
      dragMoved = false;
      return;
    }
    toggle();
  });
  stack.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggle();
    }
  });

  all.forEach((n) => {
    let sx = 0;
    let dx = 0;
    let lastX = 0;
    let lastT = 0;
    let vel = 0;
    let down = false;
    n.addEventListener('pointerdown', (e) => {
      down = true;
      sx = e.clientX;
      dx = 0;
      lastX = e.clientX;
      lastT = performance.now();
      n.setPointerCapture(e.pointerId);
    });
    n.addEventListener('pointermove', (e) => {
      if (!down) return;
      const now = performance.now();
      vel = (e.clientX - lastX) / Math.max(1, now - lastT);
      lastX = e.clientX;
      lastT = now;
      dx = e.clientX - sx;
      if (Math.abs(dx) > 4) {
        dragMoved = true;
        n.classList.add('is-drag');
        n.style.setProperty('--dx', `${dx}px`);
      }
    });
    const up = () => {
      if (!down) return;
      down = false;
      n.classList.remove('is-drag');
      if (Math.abs(dx) > 90 || Math.abs(vel) > 0.6) {
        n.classList.add('is-gone');
        n.style.setProperty('--dx', `${Math.sign(dx || vel) * 420}px`);
        reindex();
        const left = $$('[data-note]:not(.is-gone)', stack).length;
        if (!left) {
          if (note) note.textContent = 'All clear';
          window.setTimeout(() => {
            all.forEach((x) => {
              x.classList.remove('is-gone');
              x.style.setProperty('--dx', '0px');
            });
            reindex();
            if (note) note.textContent = idle;
          }, 1600);
        }
      } else n.style.setProperty('--dx', '0px');
    };
    n.addEventListener('pointerup', up);
    n.addEventListener('pointercancel', up);
  });
}

function initSelection() {
  const host = $('[data-sel]');
  if (!host) return;
  const text = $('[data-sel-text]', host)!;
  const tool = $('[data-seltool]', host)!;
  const original = text.innerHTML;

  const hide = () => tool.classList.remove('is-on');
  const place = () => {
    const sel = getSelection();
    if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return hide();
    const range = sel.getRangeAt(0);
    if (!text.contains(range.commonAncestorContainer)) return hide();
    const r = range.getBoundingClientRect();
    const h = host.getBoundingClientRect();
    const tw = tool.offsetWidth;
    const th = tool.offsetHeight;
    const sx = clamp(r.left + r.width / 2 - h.left - tw / 2, -8, h.width - tw + 8);
    const sy = r.top - h.top - th - 10;
    tool.style.setProperty('--sx', `${sx}px`);
    tool.style.setProperty('--sy', `${sy}px`);
    tool.classList.add('is-on');
  };
  document.addEventListener('selectionchange', () => requestAnimationFrame(place));

  tool.addEventListener('mousedown', (e) => e.preventDefault());
  $$<HTMLButtonElement>('[data-fmt]', tool).forEach((b) =>
    b.addEventListener('click', () => {
      const kind = b.dataset.fmt;
      if (kind === 'clear') {
        text.innerHTML = original;
        getSelection()?.removeAllRanges();
        hide();
        return;
      }
      const sel = getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return;
      const range = sel.getRangeAt(0);
      const el = document.createElement(kind === 'lnk' ? 'span' : kind === 'em' ? 'em' : 'strong');
      if (kind === 'lnk') el.className = 'lnk';
      el.appendChild(range.extractContents());
      range.insertNode(el);
      sel.removeAllRanges();
      hide();
    }),
  );
}

function initRuler() {
  const ruler = $('[data-ruler]');
  const track = $('[data-ruler-track]');
  const card = $('[data-ruler-card]');
  const val = $('[data-ruler-val]');
  if (!ruler || !track || !card || !val) return;
  const MAX = 48;
  const STEP = 9.5;
  for (let i = 0; i <= MAX; i++) {
    const t = document.createElement('i');
    if (i % 4 === 0) t.className = 'maj';
    track.appendChild(t);
    if (i % 8 === 0) {
      const b = document.createElement('b');
      b.textContent = String(i);
      b.style.left = `${i * STEP + 0.75}px`;
      track.appendChild(b);
    }
  }
  let v = 18;
  const render = (raw: number, snap = false) => {
    v = raw;
    const shown = Math.round(clamp(v, 0, MAX));
    track.style.setProperty('--rx', `${-v * STEP - 0.75}px`);
    card.style.setProperty('--r', `${clamp(v, 0, MAX)}px`);
    val.textContent = String(shown);
    ruler.setAttribute('aria-valuenow', String(shown));
    ruler.setAttribute('aria-valuetext', `${shown} pixels`);
    if (snap) ruler.classList.add('is-settling');
  };
  render(v);

  let down = false;
  let sx = 0;
  let sv = 0;
  let lastX = 0;
  let lastT = 0;
  let vel = 0;
  ruler.addEventListener('pointerdown', (e) => {
    down = true;
    sx = e.clientX;
    sv = v;
    lastX = e.clientX;
    lastT = performance.now();
    vel = 0;
    ruler.classList.remove('is-settling');
    ruler.setPointerCapture(e.pointerId);
  });
  ruler.addEventListener('pointermove', (e) => {
    if (!down) return;
    const now = performance.now();
    vel = (e.clientX - lastX) / Math.max(1, now - lastT);
    lastX = e.clientX;
    lastT = now;
    let next = sv - (e.clientX - sx) / STEP;
    if (next < 0) next = next * 0.25;
    if (next > MAX) next = MAX + (next - MAX) * 0.25;
    render(next);
  });
  const up = () => {
    if (!down) return;
    down = false;
    const projected = v - (vel * 140) / STEP;
    render(Math.round(clamp(projected, 0, MAX)), true);
  };
  ruler.addEventListener('pointerup', up);
  ruler.addEventListener('pointercancel', up);
  ruler.addEventListener('keydown', (e) => {
    const d: Record<string, number> = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 4, PageDown: -4 };
    let next: number | null = null;
    if (e.key in d) next = Math.round(v) + d[e.key];
    if (e.key === 'Home') next = 0;
    if (e.key === 'End') next = MAX;
    if (next === null) return;
    e.preventDefault();
    render(clamp(next, 0, MAX), true);
  });
}

/* ---------------- Depth inspector ---------------- */

function initDepth() {
  const stage = $('[data-depth-stage]');
  const scene = $('[data-depth-scene]');
  const shadow = $('[data-depth-shadow]');
  const range = $<HTMLInputElement>('[data-depth-range]');
  const valEl = $('[data-depth-val]');
  if (!stage || !scene || !range) return;
  const ORDER = ['surface', 'glass', 'content'] as const;
  const Z: Record<string, number> = { surface: 0, glass: 1, content: 2 };
  const layers = Object.fromEntries(ORDER.map((id) => [id, $(`[data-layer="${id}"]`, scene)!]));
  const zLabels = Object.fromEntries(ORDER.map((id) => [id, $(`[data-layer-z="${id}"]`)]));
  const rows = $$<HTMLButtonElement>('[data-layer-row]');
  const s = { e: 0.7, ev: 0, tx: 0, ty: 0, x: 0, y: 0, vx: 0, vy: 0, hover: false };
  let target = 0.7;
  let pinned: string | null = null;
  let inView = false;
  let raf = 0;
  let last = 0;
  let t0 = performance.now();

  const spring = (pos: number, vel: number, to: number, dt: number, k: number, c: number): [number, number] => {
    const a = -k * (pos - to) - c * vel;
    vel += a * dt;
    pos += vel * dt;
    return [pos, vel];
  };

  const hot = (id: string | null) => {
    ORDER.forEach((l) => {
      layers[l].classList.toggle('is-hot', id === l);
      layers[l].classList.toggle('is-dim', !!id && id !== l);
    });
    rows.forEach((r) => r.setAttribute('aria-pressed', r.dataset.layerRow === pinned ? 'true' : 'false'));
  };

  const frame = (now: number) => {
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    const t = (now - t0) / 1000;
    if (!s.hover) {
      s.tx = reduced() ? 0 : Math.sin(t * 0.4) * 0.35;
      s.ty = reduced() ? 0 : Math.cos(t * 0.31) * 0.25;
    }
    [s.e, s.ev] = spring(s.e, s.ev, target, dt, 120, 18);
    [s.x, s.vx] = spring(s.x, s.vx, s.tx, dt, 80, 14);
    [s.y, s.vy] = spring(s.y, s.vy, s.ty, dt, 80, 14);
    const e = clamp(s.e, 0, 1.05);
    const rx = lerp(0, 54, e) - s.y * 14;
    const rz = lerp(0, -32, e) + s.x * 12;
    const ry = (1 - e) * s.x * 16;
    scene.style.transform = `rotateX(${rx.toFixed(2)}deg) rotateY(${ry.toFixed(2)}deg) rotateZ(${rz.toFixed(2)}deg)`;
    ORDER.forEach((id) => {
      const z = Z[id] * 64 * e;
      layers[id].style.transform = `translateZ(${z.toFixed(1)}px)`;
      const zl = zLabels[id];
      if (zl) zl.textContent = `z ${Math.round(z)}px`;
    });
    if (shadow) {
      shadow.style.transform = `translate3d(${(-s.x * 18).toFixed(1)}px, ${(s.y * 18 + 10 * e).toFixed(1)}px, -40px)`;
      shadow.style.opacity = (0.35 + 0.35 * e).toFixed(2);
    }
    const settled = Math.abs(s.e - target) < 0.001 && Math.abs(s.ev) < 0.001 && reduced();
    if (inView && !settled) raf = requestAnimationFrame(frame);
    else raf = 0;
  };
  const start = () => {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };

  new IntersectionObserver((entries) => {
    inView = entries.some((en) => en.isIntersecting);
    if (inView) start();
  }).observe(stage);

  stage.addEventListener('pointermove', (e) => {
    const r = stage.getBoundingClientRect();
    s.hover = true;
    s.tx = ((e.clientX - r.left) / r.width - 0.5) * 2;
    s.ty = ((e.clientY - r.top) / r.height - 0.5) * 2;
    start();
  });
  stage.addEventListener('pointerleave', () => {
    s.hover = false;
    hot(pinned);
  });
  ORDER.forEach((id) => {
    layers[id].addEventListener('pointerenter', () => hot(id));
    layers[id].addEventListener('pointerleave', () => hot(pinned));
  });
  rows.forEach((r) => {
    const id = r.dataset.layerRow!;
    r.addEventListener('pointerenter', () => hot(id));
    r.addEventListener('pointerleave', () => hot(pinned));
    r.addEventListener('focus', () => hot(id));
    r.addEventListener('blur', () => hot(pinned));
    r.addEventListener('click', () => {
      pinned = pinned === id ? null : id;
      hot(pinned ?? id);
    });
  });

  const onRange = () => {
    target = Number(range.value) / 100;
    if (valEl) valEl.textContent = `${range.value}%`;
    setRangeFill(range);
    start();
  };
  range.addEventListener('input', onRange);
  onRange();
}

/* ---------------- Typo check ---------------- */

function initTypos() {
  const data = $('#typo-data');
  const term = $('[data-term] code');
  const label = $('[data-typo-label]');
  if (!data || !term) return;
  const { out, labels } = JSON.parse(data.textContent || '{}') as { out: Record<string, string>; labels: Record<string, string> };
  $$<HTMLButtonElement>('[data-typo]').forEach((b, _, all) =>
    b.addEventListener('click', () => {
      const id = b.dataset.typo!;
      all.forEach((x) => x.setAttribute('aria-checked', x === b ? 'true' : 'false'));
      term.innerHTML = out[id] ?? '';
      if (label) label.textContent = labels[id] ?? '';
    }),
  );
}

/* ---------------- Boot ---------------- */

export function boot() {
  initLooks();
  initUwu();
  initCopy();
  initPeek();
  initClock();
  initMail();
  initPlayer();
  initQuickSettings();
  initVault();
  initPalette();
  initSlide();
  initRing();
  initStack();
  initSelection();
  initRuler();
  initDepth();
  initTypos();
}
