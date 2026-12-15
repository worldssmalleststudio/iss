export interface IssWasmInitOutput {
  memory: WebAssembly.Memory;
}

export interface IssWasmModule {
  default: (
    input?: { module_or_path: string | URL | Request } | string | URL | Request,
  ) => Promise<IssWasmInitOutput>;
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
  set_look(lookIdx: number): void;
  resize(logicalWidth: number, logicalHeight: number, dpr: number): void;
  resize_physical(physWidth: number, physHeight: number, dpr: number): void;
  physical_width(): number;
  physical_height(): number;
  logical_width(): number;
  logical_height(): number;
  is_dirty(): boolean;
  needs_tick(): boolean;
  needs_animation?(): boolean;
  has_active_motion?(): boolean;
  next_tick_ms?(): number;
  set_reduced_motion?(reduced: boolean): void;
  state_mask(): number;
  set_params(a: number, b: number): void;
  set_tw_classes?(classes: string): boolean;
  tw_diagnostic?(): string;
  set_blur_px?(blurPx: number): void;
  cursor(): string;
  rgba_ptr(): number;
  rgba_len(): number;
  dirty_x(): number;
  dirty_y(): number;
  dirty_w(): number;
  dirty_h(): number;
  pointer_move(x: number, y: number): void;
  pointer_down(x: number, y: number, button: number): void;
  pointer_up(x: number, y: number, button: number): void;
  pointer_leave(): void;
  key_down(
    key: string,
    text: string,
    ctrl: boolean,
    shift: boolean,
    alt: boolean,
    meta: boolean,
  ): void;
  tick(dtMs: number): boolean;
  render_frame(): boolean;
  free(): void;
}

export interface MountOptions {
  host: HTMLElement;
  canvas: HTMLCanvasElement;
  demoId: string;
  logicalWidth: number;
  logicalHeight: number;
  /** Minimum logical CSS width before proportional downscaling on narrow mobile viewports */
  minLogicalWidth?: number;
  baseUrl: string;
  /** Hydrate immediately without waiting for IntersectionObserver */
  eager?: boolean;
  onHydrated?: (controller: MountedController) => void;
  onStateChange?: (mask: number) => void;
  onTwResult?: (result: TwClassResult) => void;
  enableTabFocus?: boolean;
}

export interface TwClassResult {
  ok: boolean;
  diagnostic: string;
}

export interface MountedController {
  setDemo(nextId: string): void;
  setParams(a: number, b?: number): void;
  setTwClasses(classes: string, onResult?: (res: TwClassResult) => void): TwClassResult | null;
  getTwDiagnostic(): string;
  setBlurPx(blurPx: number): void;
  syncLook(): void;
  isLive(): boolean;
  getStateMask(): number;
  destroy(): void;
}

interface WorkerFrameMsg {
  type: 'frame';
  id: number;
  painted: boolean;
  ackMove: boolean;
  pw: number;
  ph: number;
  lw: number;
  lh: number;
  workerMs: number;
  frameCount: number;
  cursor: string;
  stateMask: number;
  animActive: boolean;
  quality: number;
  twSeq?: number;
  twOk?: boolean;
  twDiagnostic?: string;
  rgbaBuf?: ArrayBuffer;
  blitRect?: [number, number, number, number];
  fullBlit?: boolean;
}

type WorkerOutMsg =
  | { type: 'ready' }
  | { type: 'mounted'; id: number; stateMask: number; lw: number; lh: number }
  | { type: 'anim_state'; id: number; animActive: boolean }
  | { type: 'error'; id: number; message: string }
  | WorkerFrameMsg;

interface SharedAssets {
  jsUrl: string;
  wasmUrl: string;
  wasmModule?: WebAssembly.Module;
  fonts: ArrayBuffer[];
}

interface CanvasClientHooks {
  onMounted: (stateMask: number, lw: number, lh: number) => void;
  onFrame: (msg: WorkerFrameMsg) => void;
  onAnimState: (active: boolean) => void;
  onError: (message: string) => void;
  isAnimating: () => boolean;
  isVisible: () => boolean;
}

interface WorkerSlot {
  worker: Worker;
  ready: Promise<void>;
  clients: Map<number, CanvasClientHooks>;
}

const FONT_FILES = [
  'Inter-Regular.otf',
  'Inter-Medium.otf',
  'Inter-SemiBold.otf',
  'Inter-Bold.otf',
  'LiberationMono-Regular.ttf',
  'LiberationMono-Bold.ttf',
];

const LOOK_INDEX: Record<string, number> = {
  cream: 0,
  roki: 1,
  carbon: 2,
  swiss: 3,
  paper: 4,
};

function getActiveLookIdx(): number {
  const root = document.documentElement;
  const look = root.dataset.look;
  if (look && Object.prototype.hasOwnProperty.call(LOOK_INDEX, look)) {
    return LOOK_INDEX[look];
  }
  return root.dataset.theme === 'dark' ? 1 : 0;
}

declare const __ISS_WASM_VERSION__: string | undefined;

const WASM_VERSION =
  typeof __ISS_WASM_VERSION__ === 'string' && __ISS_WASM_VERSION__.length > 0
    ? __ISS_WASM_VERSION__
    : 'dev';

let sharedAssetsPromise: Promise<SharedAssets> | null = null;
let sharedAssetsBase = '';
const workerPool: WorkerSlot[] = [];
let nextCanvasId = 1;
let globalWipePaused = false;

function getMaxWorkers(): number {
  const cores = typeof navigator !== 'undefined' ? navigator.hardwareConcurrency || 4 : 4;
  return Math.min(3, Math.max(1, cores >= 4 ? 3 : 2));
}

function resolveAbsUrl(pathStr: string): string {
  return new URL(pathStr, window.location.href).href;
}

function preloadSharedAssets(baseUrl: string): Promise<SharedAssets> {
  if (sharedAssetsPromise && sharedAssetsBase === baseUrl) {
    return sharedAssetsPromise;
  }
  sharedAssetsBase = baseUrl;
  const cleanBase = baseUrl.replace(/\/$/, '');
  const versionQuery = `?v=${encodeURIComponent(WASM_VERSION)}`;
  const jsUrl = resolveAbsUrl(`${cleanBase}/wasm/iss_web_preview.js${versionQuery}`);
  const wasmUrl = resolveAbsUrl(`${cleanBase}/wasm/iss_web_preview_bg.wasm${versionQuery}`);

  sharedAssetsPromise = (async () => {
    const wasmModPromise = (async (): Promise<WebAssembly.Module | undefined> => {
      try {
        const resp = await fetch(wasmUrl);
        if (!resp.ok) throw new Error(`Failed to fetch WASM: ${resp.status}`);
        if (typeof WebAssembly.compileStreaming === 'function') {
          try {
            return await WebAssembly.compileStreaming(resp.clone());
          } catch {
            // Fall back to ArrayBuffer compile if server MIME type is non-standard.
          }
        }
        return await WebAssembly.compile(await resp.arrayBuffer());
      } catch {
        return undefined;
      }
    })();

    const fontsPromise = Promise.all(
      FONT_FILES.map(async (f) => {
        const resp = await fetch(resolveAbsUrl(`${cleanBase}/fonts/${f}`));
        if (!resp.ok) throw new Error(`Failed to fetch font ${f}: ${resp.status}`);
        return resp.arrayBuffer();
      }),
    );

    const [wasmModule, fonts] = await Promise.all([wasmModPromise, fontsPromise]);
    return { jsUrl, wasmUrl, wasmModule, fonts };
  })();

  return sharedAssetsPromise;
}

function spawnWorkerSlot(assets: SharedAssets): WorkerSlot {
  const worker = new Worker(new URL('./iss-wasm-worker.ts', import.meta.url), {
    type: 'module',
  });
  const clients = new Map<number, CanvasClientHooks>();

  let resolveReady!: () => void;
  let rejectReady!: (err: Error) => void;
  const ready = new Promise<void>((res, rej) => {
    resolveReady = res;
    rejectReady = rej;
  });

  worker.onmessage = (ev: MessageEvent<WorkerOutMsg>) => {
    const msg = ev.data;
    if (msg.type === 'ready') {
      resolveReady();
      return;
    }
    if (msg.type === 'error') {
      if (msg.id < 0) {
        rejectReady(new Error(msg.message));
      } else {
        clients.get(msg.id)?.onError(msg.message);
      }
      return;
    }
    const client = clients.get(msg.id);
    if (!client) return;
    if (msg.type === 'mounted') {
      client.onMounted(msg.stateMask, msg.lw, msg.lh);
    } else if (msg.type === 'frame') {
      client.onFrame(msg);
    } else if (msg.type === 'anim_state') {
      client.onAnimState(msg.animActive);
    }
  };

  worker.onerror = (ev) => {
    const err = new Error(ev.message || 'ISS WASM worker error');
    rejectReady(err);
    for (const c of clients.values()) {
      c.onError(err.message);
    }
  };

  worker.postMessage({
    type: 'init',
    jsUrl: assets.jsUrl,
    wasmUrl: assets.wasmUrl,
    wasmModule: assets.wasmModule,
    fonts: assets.fonts,
  });

  const slot: WorkerSlot = { worker, ready, clients };
  workerPool.push(slot);
  return slot;
}

function pickWorkerSlot(assets: SharedAssets): WorkerSlot {
  const maxWorkers = getMaxWorkers();
  if (workerPool.length < maxWorkers) {
    return spawnWorkerSlot(assets);
  }
  // Pick the least-busy worker, strongly avoiding workers with continuously animating cards.
  let best = workerPool[0];
  let bestScore = Infinity;
  for (const slot of workerPool) {
    let score = slot.clients.size;
    for (const c of slot.clients.values()) {
      if (c.isAnimating()) score += 100;
      else if (c.isVisible()) score += 10;
    }
    if (score < bestScore) {
      bestScore = score;
      best = slot;
    }
  }
  return best;
}

/**
 * Pause or resume background WASM animation ticks across all workers while
 * the full-screen Bayer theme dither wipe is running.
 */
export function setIssWipePaused(paused: boolean) {
  if (globalWipePaused === paused) return;
  globalWipePaused = paused;
  for (const slot of workerPool) {
    slot.worker.postMessage({ type: 'wipe_pause', paused });
  }
}

export function mountIssCanvas(opts: MountOptions): MountedController {
  const {
    host,
    canvas,
    logicalWidth,
    logicalHeight,
    minLogicalWidth,
    baseUrl,
    eager,
    onHydrated,
    onStateChange,
    onTwResult,
    enableTabFocus,
  } = opts;

  const id = nextCanvasId++;
  const measureTarget = canvas.parentElement ?? canvas;
  let currentDemo = opts.demoId;
  let currentLook = -1;
  let slot: WorkerSlot | null = null;
  let fallbackCtx: CanvasRenderingContext2D | null = null;
  let fallbackImgData: ImageData | null = null;
  let usingOffscreen = false;
  let live = false;
  let visible = Boolean(eager);
  let destroyed = false;
  let hydrateStarted = false;
  let animActive = false;
  let resizeRafId = 0;
  let ro: ResizeObserver | null = null;
  let lookMo: MutationObserver | null = null;
  let reducedMotionMql: MediaQueryList | null = null;
  let observedDevicePx: { w: number; h: number } | null = null;
  let lastPhysW = 0;
  let lastPhysH = 0;
  let lastIcedScale = 0;
  let logicalW = logicalWidth;
  let logicalH = logicalHeight;
  let cachedRect: DOMRect | null = null;
  let cachedRectTs = 0;

  // Input coalescing state: at most 1 pointer_move in flight to the worker at any time.
  let moveInFlight = false;
  let latestMove: [number, number] | null = null;

  let pendingParams: [number, number] | null = null;
  let pendingTwClasses: string | null = null;
  let pendingTwCb: ((res: TwClassResult) => void) | null = null;
  let pendingBlurPx: number | null = null;
  let twSeq = 0;
  const twCallbacks = new Map<number, (res: TwClassResult) => void>();
  let lastTwDiagnostic = '';
  let lastStateMask = -1;
  let pointerFocusing = false;
  let activePointerId: number | null = null;

  function invalidateRect() {
    cachedRect = null;
  }

  function getCanvasRect(): DOMRect {
    const now = performance.now();
    if (!cachedRect || now - cachedRectTs > 200) {
      cachedRect = canvas.getBoundingClientRect();
      cachedRectTs = now;
    }
    return cachedRect;
  }

  function computeSurfaceSize(): {
    physW: number;
    physH: number;
    icedScale: number;
    nativeDpr: number;
  } {
    const rawDpr = Math.min(Math.max(window.devicePixelRatio || 1, 0.5), 3);
    const minLogW = minLogicalWidth ?? logicalWidth;
    const rect = measureTarget.getBoundingClientRect();
    const cssW = rect.width > 1 ? rect.width : logicalWidth;
    const cssH = rect.height > 1 ? rect.height : logicalHeight;
    const expectedPhysW = Math.max(1, Math.round(cssW * rawDpr));
    const expectedPhysH = Math.max(1, Math.round(cssH * rawDpr));

    // Only trust devicePixelContentBoxSize when it agrees with CSS size * DPR;
    // some browsers and emulated HiDPI modes report unscaled 1x values here.
    const useObserved =
      observedDevicePx !== null &&
      observedDevicePx.w > 1 &&
      observedDevicePx.h > 1 &&
      Math.abs(observedDevicePx.w - expectedPhysW) <= 2 &&
      Math.abs(observedDevicePx.h - expectedPhysH) <= 2;

    const physW = useObserved ? Math.max(1, Math.round(observedDevicePx!.w)) : expectedPhysW;
    const physH = useObserved ? Math.max(1, Math.round(observedDevicePx!.h)) : expectedPhysH;
    if (canvas.style.width) canvas.style.width = '';
    if (canvas.style.height) canvas.style.height = '';

    const effectiveCssW = physW / rawDpr;
    const icedScale =
      effectiveCssW >= minLogW - 0.5 ? rawDpr : Math.max(0.25, physW / minLogW);
    return { physW, physH, icedScale, nativeDpr: rawDpr };
  }

  function post(msg: Record<string, unknown>, transfer?: Transferable[]) {
    if (!slot || destroyed) return;
    if (transfer && transfer.length > 0) {
      slot.worker.postMessage(msg, transfer);
    } else {
      slot.worker.postMessage(msg);
    }
  }

  function syncSurfaceSize() {
    if (!slot || !live || destroyed) return;
    invalidateRect();
    const { physW, physH, icedScale, nativeDpr } = computeSurfaceSize();
    if (
      physW !== lastPhysW ||
      physH !== lastPhysH ||
      Math.abs(icedScale - lastIcedScale) > 0.001
    ) {
      lastPhysW = physW;
      lastPhysH = physH;
      lastIcedScale = icedScale;
      post({ type: 'resize', id, physW, physH, icedScale, nativeDpr });
    }
  }

  function scheduleResize() {
    if (resizeRafId || destroyed || !live) return;
    resizeRafId = requestAnimationFrame(() => {
      resizeRafId = 0;
      syncSurfaceSize();
    });
  }

  function syncLook() {
    if (!slot || !live || destroyed) return;
    const nextLook = getActiveLookIdx();
    if (nextLook !== currentLook) {
      currentLook = nextLook;
      post({ type: 'set_look', id, lookIdx: nextLook });
    }
  }

  function applyCursor(cursor: string) {
    const resolved = cursor || 'default';
    if (canvas.style.cursor !== resolved) {
      canvas.style.cursor = resolved;
    }
  }

  function applyStateMask(mask: number) {
    const u = mask >>> 0;
    if (u !== lastStateMask) {
      lastStateMask = u;
      canvas.dataset.stateMask = String(u);
      onStateChange?.(u);
    }
  }

  function sendNextCoalescedMove() {
    if (!slot || !live || destroyed || moveInFlight || !latestMove) return;
    const [x, y] = latestMove;
    latestMove = null;
    moveInFlight = true;
    post({ type: 'pointer_move', id, x, y });
  }

  function flushPendingMove() {
    if (!slot || !live || destroyed || !latestMove) return;
    const [x, y] = latestMove;
    latestMove = null;
    post({ type: 'pointer_move', id, x, y });
  }

  function toLogical(e: PointerEvent): [number, number] {
    const rect = getCanvasRect();
    const sx = logicalW / Math.max(rect.width, 1);
    const sy = logicalH / Math.max(rect.height, 1);
    return [(e.clientX - rect.left) * sx, (e.clientY - rect.top) * sy];
  }

  const onPointerEnter = () => {
    invalidateRect();
  };

  // Coalesce high-frequency pointermove events: keep only latest coords while a frame is in flight.
  const onPointerMove = (e: PointerEvent) => {
    if (!live) return;
    latestMove = toLogical(e);
    if (!moveInFlight) {
      sendNextCoalescedMove();
    }
  };

  const onPointerDown = (e: PointerEvent) => {
    if (!live) return;
    invalidateRect();
    if (e.button === 0) {
      pointerFocusing = true;
      canvas.focus({ preventScroll: true });
      pointerFocusing = false;
      activePointerId = e.pointerId;
      try {
        canvas.setPointerCapture(e.pointerId);
      } catch {
        // Synthetic pointer events in tests may not have an active pointerId to capture.
      }
    }
    flushPendingMove();
    const [x, y] = toLogical(e);
    post({ type: 'pointer_down', id, x, y, button: e.button });
  };

  const onPointerUp = (e: PointerEvent) => {
    if (!live) return;
    if (activePointerId === e.pointerId) {
      activePointerId = null;
      try {
        if (canvas.hasPointerCapture(e.pointerId)) {
          canvas.releasePointerCapture(e.pointerId);
        }
      } catch {
        // Ignore capture release errors on synthetic events.
      }
    }
    flushPendingMove();
    const [x, y] = toLogical(e);
    post({ type: 'pointer_up', id, x, y, button: e.button });
  };

  const onPointerCancel = (e: PointerEvent) => {
    if (activePointerId === e.pointerId) {
      activePointerId = null;
    }
    if (!live) return;
    flushPendingMove();
    const [x, y] = toLogical(e);
    post({ type: 'pointer_up', id, x, y, button: e.button });
    post({ type: 'pointer_leave', id });
    applyCursor('default');
  };

  const onPointerLeave = () => {
    if (!live) return;
    latestMove = null;
    moveInFlight = false;
    post({ type: 'pointer_leave', id });
    applyCursor('default');
  };

  const onFocus = () => {
    if (!live || !enableTabFocus || pointerFocusing) return;
    post({ type: 'set_params', id, a: 1, b: 0 });
  };

  const onBlur = () => {
    if (!live || !enableTabFocus) return;
    post({ type: 'set_params', id, a: 0, b: 0 });
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!live) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (enableTabFocus && e.key === 'Tab') {
      e.preventDefault();
      post({
        type: 'key_down',
        id,
        key: 'Tab',
        text: '',
        ctrl: false,
        shift: e.shiftKey,
        alt: false,
        meta: false,
      });
      return;
    }
    const text = e.key.length === 1 ? e.key : '';
    const handledKey =
      text.length === 1 ||
      e.key === 'Backspace' ||
      e.key === 'Delete' ||
      e.key === 'Enter' ||
      e.key === 'Escape' ||
      e.key === 'ArrowLeft' ||
      e.key === 'ArrowRight' ||
      e.key === 'Home' ||
      e.key === 'End';
    if (!handledKey) return;
    e.preventDefault();
    post({
      type: 'key_down',
      id,
      key: e.key,
      text,
      ctrl: e.ctrlKey,
      shift: e.shiftKey,
      alt: e.altKey,
      meta: e.metaKey,
    });
  };

  const onReducedMotionChange = (e: MediaQueryListEvent) => {
    if (!live || destroyed) return;
    post({ type: 'set_reduced_motion', id, reduced: e.matches });
  };

  const onVisibility = () => {
    if (!live || destroyed) return;
    post({ type: 'visibility', id, visible: visible && !document.hidden });
  };

  const onScroll = () => {
    invalidateRect();
  };

  async function hydrate() {
    if (hydrateStarted || live || destroyed) return;
    hydrateStarted = true;
    try {
      const assets = await preloadSharedAssets(baseUrl);
      if (destroyed) return;
      const chosenSlot = pickWorkerSlot(assets);
      await chosenSlot.ready;
      if (destroyed) return;

      slot = chosenSlot;
      const { physW, physH, icedScale, nativeDpr } = computeSurfaceSize();
      lastPhysW = physW;
      lastPhysH = physH;
      lastIcedScale = icedScale;
      currentLook = getActiveLookIdx();
      const reducedMotion =
        typeof window.matchMedia === 'function'
          ? window.matchMedia('(prefers-reduced-motion: reduce)').matches
          : false;

      let offscreen: OffscreenCanvas | undefined;
      if (typeof canvas.transferControlToOffscreen === 'function') {
        try {
          canvas.width = physW;
          canvas.height = physH;
          offscreen = canvas.transferControlToOffscreen();
          usingOffscreen = true;
        } catch {
          usingOffscreen = false;
        }
      }
      if (!usingOffscreen) {
        fallbackCtx = canvas.getContext('2d', { alpha: false });
      }

      const hooks: CanvasClientHooks = {
        onMounted(stateMask, lw, lh) {
          if (destroyed) return;
          logicalW = lw || logicalWidth;
          logicalH = lh || logicalHeight;
          live = true;
          host.classList.add('is-live');
          host.dataset.issLive = '1';
          applyStateMask(stateMask);

          if (pendingTwClasses !== null) {
            const cls = pendingTwClasses;
            const cb = pendingTwCb;
            pendingTwClasses = null;
            pendingTwCb = null;
            controller.setTwClasses(cls, cb ?? undefined);
          }
          if (pendingParams) {
            const [a, b] = pendingParams;
            pendingParams = null;
            post({ type: 'set_params', id, a, b });
          }
          if (pendingBlurPx !== null) {
            const px = pendingBlurPx;
            pendingBlurPx = null;
            post({ type: 'set_blur_px', id, blurPx: px });
          }
          onHydrated?.(controller);
        },

        onFrame(msg) {
          if (destroyed) return;
          const t0 = performance.now();
          logicalW = msg.lw || logicalW;
          logicalH = msg.lh || logicalH;
          applyCursor(msg.cursor);

          if (!usingOffscreen && msg.painted && msg.rgbaBuf && fallbackCtx) {
            if (canvas.width !== msg.pw || canvas.height !== msg.ph) {
              canvas.width = msg.pw;
              canvas.height = msg.ph;
            }
            if (!fallbackImgData || fallbackImgData.width !== msg.pw || fallbackImgData.height !== msg.ph) {
              fallbackImgData = fallbackCtx.createImageData(msg.pw, msg.ph);
            }
            const src = new Uint8ClampedArray(msg.rgbaBuf);
            if (msg.fullBlit || !msg.blitRect) {
              fallbackImgData.data.set(src);
              fallbackCtx.putImageData(fallbackImgData, 0, 0);
            } else {
              const [dx, dy, dw, dh] = msg.blitRect;
              const startByte = dy * msg.pw * 4;
              fallbackImgData.data.set(src, startByte);
              fallbackCtx.putImageData(fallbackImgData, 0, 0, dx, dy, dw, dh);
            }
          }

          const mainMs = performance.now() - t0;
          canvas.dataset.lastFrameMs = mainMs.toFixed(2);
          canvas.dataset.workerFrameMs = msg.workerMs.toFixed(2);
          canvas.dataset.lastPainted = msg.painted ? '1' : '0';
          canvas.dataset.frameCount = String(msg.frameCount);
          canvas.dataset.physW = String(msg.pw);
          canvas.dataset.physH = String(msg.ph);
          canvas.dataset.quality = msg.quality.toFixed(2);
          animActive = msg.animActive;
          canvas.dataset.animActive = animActive ? '1' : '0';
          applyStateMask(msg.stateMask);

          if (msg.twSeq !== undefined) {
            const res: TwClassResult = {
              ok: Boolean(msg.twOk),
              diagnostic: msg.twDiagnostic ?? '',
            };
            lastTwDiagnostic = res.diagnostic;
            const cb = twCallbacks.get(msg.twSeq);
            twCallbacks.delete(msg.twSeq);
            // Only forward the latest sequence to avoid stale typing races.
            if (msg.twSeq === twSeq) {
              cb?.(res);
              onTwResult?.(res);
            }
          }

          if (msg.ackMove) {
            moveInFlight = false;
            if (latestMove) {
              sendNextCoalescedMove();
            }
          }
        },

        onAnimState(active) {
          if (destroyed) return;
          animActive = active;
          canvas.dataset.animActive = active ? '1' : '0';
        },

        onError(message) {
          console.error(`ISS WASM worker error (${currentDemo}):`, message);
        },

        isAnimating() {
          return animActive;
        },

        isVisible() {
          return visible;
        },
      };

      slot.clients.set(id, hooks);

      const mountMsg: Record<string, unknown> = {
        type: 'mount',
        id,
        demoId: currentDemo,
        physW,
        physH,
        icedScale,
        nativeDpr,
        lookIdx: currentLook,
        reducedMotion,
        visible: visible && !document.hidden,
        wipePaused: globalWipePaused,
        params: pendingParams,
        blurPx: pendingBlurPx,
        twClasses: pendingTwClasses,
      };
      pendingParams = null;
      pendingBlurPx = null;

      if (offscreen) {
        mountMsg.canvas = offscreen;
        slot.worker.postMessage(mountMsg, [offscreen]);
      } else {
        slot.worker.postMessage(mountMsg);
      }

      if (typeof window.matchMedia === 'function') {
        reducedMotionMql = window.matchMedia('(prefers-reduced-motion: reduce)');
        reducedMotionMql.addEventListener('change', onReducedMotionChange);
      }

      canvas.addEventListener('pointerenter', onPointerEnter, { passive: true });
      canvas.addEventListener('pointermove', onPointerMove, { passive: true });
      canvas.addEventListener('pointerdown', onPointerDown);
      canvas.addEventListener('pointerup', onPointerUp);
      canvas.addEventListener('pointercancel', onPointerCancel);
      canvas.addEventListener('pointerleave', onPointerLeave, { passive: true });
      canvas.addEventListener('keydown', onKeyDown);
      if (enableTabFocus) {
        canvas.addEventListener('focus', onFocus);
        canvas.addEventListener('blur', onBlur);
      }
      document.addEventListener('visibilitychange', onVisibility);
      document.addEventListener('iss-look-sync', syncLook);
      window.addEventListener('scroll', onScroll, { passive: true });

      if (typeof MutationObserver !== 'undefined') {
        lookMo = new MutationObserver(syncLook);
        lookMo.observe(document.documentElement, {
          attributes: true,
          attributeFilter: ['data-look', 'data-theme'],
        });
      }
      window.addEventListener('resize', scheduleResize, { passive: true });
      if (typeof ResizeObserver !== 'undefined') {
        ro = new ResizeObserver((entries) => {
          for (const entry of entries) {
            const dp = entry.devicePixelContentBoxSize?.[0];
            if (dp && dp.inlineSize > 0 && dp.blockSize > 0) {
              observedDevicePx = {
                w: Math.round(dp.inlineSize),
                h: Math.round(dp.blockSize),
              };
            }
          }
          scheduleResize();
        });
        try {
          ro.observe(measureTarget, { box: 'device-pixel-content-box' });
        } catch {
          ro.observe(measureTarget);
        }
      }
    } catch (err) {
      hydrateStarted = false;
      console.error('ISS WASM preview hydration failed:', err);
    }
  }

  // Pre-hydrate below-fold canvases slightly before they enter the viewport (0ms main-thread hitch).
  const hydrateIo = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          hydrateIo.disconnect();
          void hydrate();
          break;
        }
      }
    },
    { rootMargin: '260px' },
  );
  hydrateIo.observe(host);

  // Tight viewport visibility observer: immediately pause off-screen canvases at 0% CPU.
  const visIo = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const nextVis = entry.isIntersecting;
        if (nextVis !== visible) {
          visible = nextVis;
          if (live) {
            post({ type: 'visibility', id, visible: visible && !document.hidden });
          } else if (visible && !hydrateStarted) {
            void hydrate();
          }
        }
      }
    },
    { rootMargin: '0px' },
  );
  visIo.observe(host);

  const controller: MountedController = {
    setDemo(nextId: string) {
      currentDemo = nextId;
      latestMove = null;
      moveInFlight = false;
      if (live) {
        currentLook = getActiveLookIdx();
        post({ type: 'set_demo', id, demoId: nextId, lookIdx: currentLook });
      }
    },
    setParams(a: number, b = 0) {
      if (live) {
        post({ type: 'set_params', id, a: a >>> 0, b: b >>> 0 });
      } else {
        pendingParams = [a >>> 0, b >>> 0];
      }
    },
    setTwClasses(classes: string, onResult?: (res: TwClassResult) => void): TwClassResult | null {
      if (live) {
        const seq = ++twSeq;
        if (onResult) {
          twCallbacks.clear();
          twCallbacks.set(seq, onResult);
        }
        post({ type: 'set_tw_classes', id, classes, seq });
        return null;
      }
      pendingTwClasses = classes;
      pendingTwCb = onResult ?? null;
      return null;
    },
    getTwDiagnostic(): string {
      return lastTwDiagnostic;
    },
    setBlurPx(blurPx: number) {
      const clamped = Math.max(0, Math.min(32, Math.round(blurPx)));
      if (live) {
        post({ type: 'set_blur_px', id, blurPx: clamped });
      } else {
        pendingBlurPx = clamped;
      }
    },
    syncLook() {
      syncLook();
    },
    isLive() {
      return live && !destroyed;
    },
    getStateMask() {
      return lastStateMask >= 0 ? lastStateMask : 0;
    },
    destroy() {
      destroyed = true;
      live = false;
      hydrateIo.disconnect();
      visIo.disconnect();
      ro?.disconnect();
      ro = null;
      lookMo?.disconnect();
      lookMo = null;
      reducedMotionMql?.removeEventListener('change', onReducedMotionChange);
      reducedMotionMql = null;
      if (resizeRafId) cancelAnimationFrame(resizeRafId);
      resizeRafId = 0;
      latestMove = null;
      moveInFlight = false;
      pendingParams = null;
      pendingTwClasses = null;
      pendingTwCb = null;
      pendingBlurPx = null;
      twCallbacks.clear();
      activePointerId = null;
      fallbackImgData = null;
      fallbackCtx = null;
      canvas.removeEventListener('pointerenter', onPointerEnter);
      canvas.removeEventListener('pointermove', onPointerMove);
      canvas.removeEventListener('pointerdown', onPointerDown);
      canvas.removeEventListener('pointerup', onPointerUp);
      canvas.removeEventListener('pointercancel', onPointerCancel);
      canvas.removeEventListener('pointerleave', onPointerLeave);
      canvas.removeEventListener('keydown', onKeyDown);
      if (enableTabFocus) {
        canvas.removeEventListener('focus', onFocus);
        canvas.removeEventListener('blur', onBlur);
      }
      document.removeEventListener('visibilitychange', onVisibility);
      document.removeEventListener('iss-look-sync', syncLook);
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', scheduleResize);
      if (slot) {
        slot.worker.postMessage({ type: 'destroy', id });
        slot.clients.delete(id);
        slot = null;
      }
    },
  };

  if (eager) {
    void hydrate();
  }

  return controller;
}
