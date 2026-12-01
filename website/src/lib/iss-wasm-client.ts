export interface IssWasmModule {
  default: (input?: string | URL | Request) => Promise<unknown>;
  load_font: (bytes: Uint8Array) => void;
  PreviewApp: new (
    demoId: string,
    logicalWidth: number,
    logicalHeight: number,
    dpr: number,
  ) => IssPreviewInstance;
}

export interface IssPreviewInstance {
  set_demo(demoId: string): void;
  resize(logicalWidth: number, logicalHeight: number, dpr: number): void;
  physical_width(): number;
  physical_height(): number;
  is_dirty(): boolean;
  needs_tick(): boolean;
  pointer_move(x: number, y: number): string;
  pointer_down(x: number, y: number, button: number): string;
  pointer_up(x: number, y: number, button: number): string;
  pointer_leave(): string;
  key_down(
    key: string,
    text: string,
    ctrl: boolean,
    shift: boolean,
    alt: boolean,
    meta: boolean,
  ): string;
  tick(dtMs: number): boolean;
  render_rgba(): Uint8Array;
  free(): void;
}

const FONT_FILES = [
  'Inter-Regular.otf',
  'Inter-Medium.otf',
  'Inter-SemiBold.otf',
  'Inter-Bold.otf',
  'LiberationMono-Regular.ttf',
];

let wasmPromise: Promise<IssWasmModule> | null = null;

export function loadIssWasm(baseUrl: string): Promise<IssWasmModule> {
  if (wasmPromise) return wasmPromise;
  const cleanBase = baseUrl.replace(/\/$/, '');
  wasmPromise = (async () => {
    const jsUrl = `${cleanBase}/wasm/iss_web_preview.js`;
    const wasmUrl = `${cleanBase}/wasm/iss_web_preview_bg.wasm`;
    const mod = (await import(/* @vite-ignore */ jsUrl)) as IssWasmModule;
    const [, fontBufs] = await Promise.all([
      mod.default(wasmUrl),
      Promise.all(
        FONT_FILES.map(async (f) => {
          const resp = await fetch(`${cleanBase}/fonts/${f}`);
          if (!resp.ok) throw new Error(`Failed to fetch font ${f}: ${resp.status}`);
          return new Uint8Array(await resp.arrayBuffer());
        }),
      ),
    ]);
    for (const buf of fontBufs) {
      mod.load_font(buf);
    }
    return mod;
  })();
  return wasmPromise;
}

export interface MountOptions {
  host: HTMLElement;
  canvas: HTMLCanvasElement;
  demoId: string;
  logicalWidth: number;
  logicalHeight: number;
  baseUrl: string;
  onHydrated?: () => void;
}

export interface MountedController {
  setDemo(nextId: string): void;
  destroy(): void;
}

export function mountIssCanvas(opts: MountOptions): MountedController {
  const { host, canvas, logicalWidth, logicalHeight, baseUrl, onHydrated } = opts;
  let currentDemo = opts.demoId;
  let app: IssPreviewInstance | null = null;
  let ctx: CanvasRenderingContext2D | null = null;
  let visible = false;
  let destroyed = false;
  let hydrating = false;
  let rafId = 0;
  let lastTickTs = 0;

  function drawFrame() {
    if (!app || !ctx || destroyed) return;
    const pw = app.physical_width();
    const ph = app.physical_height();
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    const bytes = app.render_rgba();
    const imgData = new ImageData(
      new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, bytes.byteLength),
      pw,
      ph,
    );
    ctx.putImageData(imgData, 0, 0);
  }

  function scheduleTick() {
    if (rafId || destroyed || !app || !visible || document.hidden) return;
    if (!app.needs_tick()) return;
    lastTickTs = performance.now();
    const step = (now: number) => {
      rafId = 0;
      if (destroyed || !app || !visible || document.hidden) return;
      const dt = now - lastTickTs;
      if (dt >= 33) {
        lastTickTs = now;
        if (app.tick(dt)) {
          drawFrame();
        }
      }
      if (app.needs_tick()) {
        rafId = requestAnimationFrame(step);
      }
    };
    rafId = requestAnimationFrame(step);
  }

  function toLogical(e: PointerEvent): [number, number] {
    const rect = canvas.getBoundingClientRect();
    const sx = logicalWidth / Math.max(rect.width, 1);
    const sy = logicalHeight / Math.max(rect.height, 1);
    return [(e.clientX - rect.left) * sx, (e.clientY - rect.top) * sy];
  }

  function applyCursor(cursor: string) {
    if (canvas.style.cursor !== cursor) {
      canvas.style.cursor = cursor;
    }
  }

  const onPointerMove = (e: PointerEvent) => {
    if (!app) return;
    const [x, y] = toLogical(e);
    applyCursor(app.pointer_move(x, y));
    if (app.is_dirty()) drawFrame();
  };

  const onPointerDown = (e: PointerEvent) => {
    if (!app) return;
    if (e.button === 0) {
      canvas.focus({ preventScroll: true });
    }
    const [x, y] = toLogical(e);
    applyCursor(app.pointer_down(x, y, e.button));
    if (app.is_dirty()) drawFrame();
    scheduleTick();
  };

  const onPointerUp = (e: PointerEvent) => {
    if (!app) return;
    const [x, y] = toLogical(e);
    applyCursor(app.pointer_up(x, y, e.button));
    if (app.is_dirty()) drawFrame();
    scheduleTick();
  };

  const onPointerLeave = () => {
    if (!app) return;
    applyCursor(app.pointer_leave());
    if (app.is_dirty()) drawFrame();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!app) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const text = e.key.length === 1 ? e.key : '';
    const handledKey =
      text.length === 1 ||
      e.key === 'Backspace' ||
      e.key === 'Delete' ||
      e.key === 'Enter' ||
      e.key === 'ArrowLeft' ||
      e.key === 'ArrowRight' ||
      e.key === 'Home' ||
      e.key === 'End';
    if (!handledKey) return;
    e.preventDefault();
    applyCursor(app.key_down(e.key, text, e.ctrlKey, e.shiftKey, e.altKey, e.metaKey));
    if (app.is_dirty()) drawFrame();
  };

  const onVisibility = () => {
    if (!document.hidden && visible) {
      scheduleTick();
    } else if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
  };

  async function hydrate() {
    if (hydrating || app || destroyed) return;
    hydrating = true;
    try {
      const mod = await loadIssWasm(baseUrl);
      if (destroyed) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      ctx = canvas.getContext('2d', { alpha: false });
      app = new mod.PreviewApp(currentDemo, logicalWidth, logicalHeight, dpr);
      drawFrame();
      host.classList.add('is-live');
      host.dataset.issLive = '1';
      canvas.addEventListener('pointermove', onPointerMove);
      canvas.addEventListener('pointerdown', onPointerDown);
      canvas.addEventListener('pointerup', onPointerUp);
      canvas.addEventListener('pointerleave', onPointerLeave);
      canvas.addEventListener('keydown', onKeyDown);
      document.addEventListener('visibilitychange', onVisibility);
      onHydrated?.();
      scheduleTick();
    } catch (err) {
      console.error('ISS WASM preview hydration failed:', err);
    } finally {
      hydrating = false;
    }
  }

  const io = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        visible = entry.isIntersecting;
        if (visible) {
          if (!app) {
            void hydrate();
          } else {
            scheduleTick();
          }
        } else if (rafId) {
          cancelAnimationFrame(rafId);
          rafId = 0;
        }
      }
    },
    { rootMargin: '140px' },
  );
  io.observe(host);

  return {
    setDemo(nextId: string) {
      currentDemo = nextId;
      if (app) {
        app.set_demo(nextId);
        drawFrame();
        scheduleTick();
      }
    },
    destroy() {
      destroyed = true;
      io.disconnect();
      if (rafId) cancelAnimationFrame(rafId);
      canvas.removeEventListener('pointermove', onPointerMove);
      canvas.removeEventListener('pointerdown', onPointerDown);
      canvas.removeEventListener('pointerup', onPointerUp);
      canvas.removeEventListener('pointerleave', onPointerLeave);
      canvas.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('visibilitychange', onVisibility);
      if (app) {
        app.free();
        app = null;
      }
    },
  };
}
