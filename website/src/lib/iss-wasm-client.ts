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

interface LoadedWasm {
  mod: IssWasmModule;
  memory: WebAssembly.Memory;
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

let wasmPromise: Promise<LoadedWasm> | null = null;

export function loadIssWasm(baseUrl: string): Promise<LoadedWasm> {
  if (wasmPromise) return wasmPromise;
  const cleanBase = baseUrl.replace(/\/$/, '');
  const versionQuery = `?v=${encodeURIComponent(WASM_VERSION)}`;
  wasmPromise = (async () => {
    const jsUrl = `${cleanBase}/wasm/iss_web_preview.js${versionQuery}`;
    const wasmUrl = `${cleanBase}/wasm/iss_web_preview_bg.wasm${versionQuery}`;
    const mod = (await import(/* @vite-ignore */ jsUrl)) as IssWasmModule;
    const [initOut, fontBufs] = await Promise.all([
      mod.default({ module_or_path: wasmUrl }),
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
    return { mod, memory: initOut.memory };
  })();
  return wasmPromise;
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
  enableTabFocus?: boolean;
}

export interface TwClassResult {
  ok: boolean;
  diagnostic: string;
}

export interface MountedController {
  setDemo(nextId: string): void;
  setParams(a: number, b?: number): void;
  setTwClasses(classes: string): TwClassResult | null;
  getTwDiagnostic(): string;
  setBlurPx(blurPx: number): void;
  syncLook(): void;
  isLive(): boolean;
  getStateMask(): number;
  destroy(): void;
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
    enableTabFocus,
  } = opts;
  const measureTarget = canvas.parentElement ?? canvas;
  let currentDemo = opts.demoId;
  let currentLook = -1;
  let app: IssPreviewInstance | null = null;
  let memory: WebAssembly.Memory | null = null;
  let ctx: CanvasRenderingContext2D | null = null;
  let imgData: ImageData | null = null;
  let visible = Boolean(eager);
  let destroyed = false;
  let hydrating = false;
  let tickRafId = 0;
  let tickTimerId = 0;
  let moveRafId = 0;
  let resizeRafId = 0;
  let ro: ResizeObserver | null = null;
  let lookMo: MutationObserver | null = null;
  let reducedMotionMql: MediaQueryList | null = null;
  let observedDevicePx: { w: number; h: number } | null = null;
  let lastIcedScale = 0;
  let pendingMove: [number, number] | null = null;
  let pendingParams: [number, number] | null = null;
  let pendingTwClasses: string | null = null;
  let pendingBlurPx: number | null = null;
  let lastStateMask = -1;
  let lastTickTs = 0;
  let paintedFrames = 0;
  let pointerFocusing = false;
  let activePointerId: number | null = null;

  function computeSurfaceSize(): { physW: number; physH: number; icedScale: number } {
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
    return { physW, physH, icedScale };
  }

  function syncSurfaceSize() {
    if (!app || destroyed) return;
    const { physW, physH, icedScale } = computeSurfaceSize();
    if (
      app.physical_width() !== physW ||
      app.physical_height() !== physH ||
      Math.abs(icedScale - lastIcedScale) > 0.001
    ) {
      lastIcedScale = icedScale;
      app.resize_physical(physW, physH, icedScale);
      renderAndBlit();
      scheduleTick();
    }
  }

  function scheduleResize() {
    if (resizeRafId || destroyed || !app) return;
    resizeRafId = requestAnimationFrame(() => {
      resizeRafId = 0;
      syncSurfaceSize();
    });
  }

  function syncLook() {
    if (!app || destroyed) return;
    const nextLook = getActiveLookIdx();
    if (nextLook !== currentLook) {
      currentLook = nextLook;
      app.set_look(nextLook);
      renderAndBlit();
      scheduleTick();
    }
  }

  function syncStateMask() {
    if (!app || destroyed) return;
    const mask = app.state_mask() >>> 0;
    if (mask !== lastStateMask) {
      lastStateMask = mask;
      canvas.dataset.stateMask = String(mask);
      onStateChange?.(mask);
    }
  }

  function applyCursor(cursor: string) {
    const resolved = cursor || 'default';
    if (canvas.style.cursor !== resolved) {
      canvas.style.cursor = resolved;
    }
  }

  function renderAndBlit() {
    if (!app || !ctx || !memory || destroyed) return;
    const t0 = performance.now();
    const painted = app.render_frame();
    applyCursor(app.cursor());
    if (painted) {
      const pw = app.physical_width();
      const ph = app.physical_height();
      let fullBlit = false;
      if (canvas.width !== pw || canvas.height !== ph) {
        canvas.width = pw;
        canvas.height = ph;
        fullBlit = true;
      }
      if (!imgData || imgData.width !== pw || imgData.height !== ph) {
        imgData = ctx.createImageData(pw, ph);
        fullBlit = true;
      }
      const ptr = app.rgba_ptr();
      const len = app.rgba_len();
      if (fullBlit) {
        imgData.data.set(new Uint8ClampedArray(memory.buffer, ptr, len));
        ctx.putImageData(imgData, 0, 0);
      } else {
        const dx = app.dirty_x();
        const dy = app.dirty_y();
        const dw = app.dirty_w();
        const dh = app.dirty_h();
        if (dw > 0 && dh > 0) {
          const rowBytes = pw * 4;
          const startByte = dy * rowBytes;
          const sliceLen = dh * rowBytes;
          imgData.data.set(
            new Uint8ClampedArray(memory.buffer, ptr + startByte, sliceLen),
            startByte,
          );
          ctx.putImageData(imgData, 0, 0, dx, dy, dw, dh);
        }
      }
      paintedFrames += 1;
    }
    const elapsed = performance.now() - t0;
    canvas.dataset.lastFrameMs = elapsed.toFixed(2);
    canvas.dataset.lastPainted = painted ? '1' : '0';
    canvas.dataset.frameCount = String(paintedFrames);
    syncStateMask();
  }

  function flushPendingMove() {
    if (moveRafId) {
      cancelAnimationFrame(moveRafId);
      moveRafId = 0;
    }
    if (!app || !pendingMove) return;
    const [x, y] = pendingMove;
    pendingMove = null;
    app.pointer_move(x, y);
  }

  function scheduleMoveFrame() {
    if (moveRafId || destroyed || !app) return;
    moveRafId = requestAnimationFrame(() => {
      moveRafId = 0;
      if (destroyed || !app) return;
      if (pendingMove) {
        const [x, y] = pendingMove;
        pendingMove = null;
        app.pointer_move(x, y);
        renderAndBlit();
        scheduleTick();
      }
    });
  }

  function cancelScheduledTick() {
    if (tickRafId) {
      cancelAnimationFrame(tickRafId);
      tickRafId = 0;
    }
    if (tickTimerId) {
      window.clearTimeout(tickTimerId);
      tickTimerId = 0;
    }
    canvas.dataset.animActive = '0';
  }

  function hasActiveMotion(inst: IssPreviewInstance): boolean {
    if (typeof inst.has_active_motion === 'function') {
      return Boolean(inst.has_active_motion());
    }
    if (typeof inst.needs_animation === 'function') {
      return Boolean(inst.needs_animation());
    }
    return false;
  }

  function scheduleTick(fromStep = false) {
    if (destroyed || !app || !visible || document.hidden) return;
    const fastMotion = hasActiveMotion(app);
    const needsTick = app.needs_tick();
    if (!needsTick && !fastMotion) {
      cancelScheduledTick();
      return;
    }
    const delay = fastMotion
      ? 0
      : typeof app.next_tick_ms === 'function'
        ? app.next_tick_ms() >>> 0
        : 0;
    if (delay === 0xffffffff) {
      cancelScheduledTick();
      return;
    }
    if (delay > 0) {
      if (tickRafId || tickTimerId) return;
      canvas.dataset.animActive = '0';
      lastTickTs = performance.now();
      tickTimerId = window.setTimeout(() => {
        tickTimerId = 0;
        if (destroyed || !app || !visible || document.hidden) return;
        const now = performance.now();
        const dt = Math.max(0, now - lastTickTs);
        lastTickTs = now;
        if (app.tick(dt)) {
          renderAndBlit();
        }
        scheduleTick(false);
      }, delay);
      return;
    }
    // Full 60fps+ adaptive animation loop (no 30fps cap; sleeps at 0% idle CPU when settled).
    if (tickTimerId) {
      window.clearTimeout(tickTimerId);
      tickTimerId = 0;
    }
    if (tickRafId) return;
    if (!fromStep) {
      lastTickTs = performance.now();
    }
    canvas.dataset.animActive = '1';
    const step = (now: number) => {
      tickRafId = 0;
      if (destroyed || !app || !visible || document.hidden) {
        canvas.dataset.animActive = '0';
        return;
      }
      const dt = now - lastTickTs;
      if (dt >= 4) {
        lastTickTs = now;
        if (app.tick(dt)) {
          renderAndBlit();
        }
      }
      scheduleTick(true);
    };
    tickRafId = requestAnimationFrame(step);
  }

  function toLogical(e: PointerEvent): [number, number] {
    const rect = canvas.getBoundingClientRect();
    const lw = app ? app.logical_width() : logicalWidth;
    const lh = app ? app.logical_height() : logicalHeight;
    const sx = lw / Math.max(rect.width, 1);
    const sy = lh / Math.max(rect.height, 1);
    return [(e.clientX - rect.left) * sx, (e.clientY - rect.top) * sy];
  }

  // Coalesce high-frequency pointermove events to at most 1 render per display frame (rAF).
  const onPointerMove = (e: PointerEvent) => {
    if (!app) return;
    pendingMove = toLogical(e);
    scheduleMoveFrame();
  };

  const onPointerDown = (e: PointerEvent) => {
    if (!app) return;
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
    app.pointer_down(x, y, e.button);
    renderAndBlit();
    scheduleTick();
  };

  const onPointerUp = (e: PointerEvent) => {
    if (!app) return;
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
    app.pointer_up(x, y, e.button);
    renderAndBlit();
    scheduleTick();
  };

  const onPointerCancel = (e: PointerEvent) => {
    if (activePointerId === e.pointerId) {
      activePointerId = null;
    }
    if (!app) return;
    flushPendingMove();
    const [x, y] = toLogical(e);
    app.pointer_up(x, y, e.button);
    app.pointer_leave();
    renderAndBlit();
    applyCursor('default');
    scheduleTick();
  };

  const onPointerLeave = () => {
    if (!app) return;
    pendingMove = null;
    if (moveRafId) {
      cancelAnimationFrame(moveRafId);
      moveRafId = 0;
    }
    app.pointer_leave();
    renderAndBlit();
    applyCursor('default');
    scheduleTick();
  };

  const onFocus = () => {
    if (!app || !enableTabFocus || pointerFocusing) return;
    app.set_params(1, 0);
    renderAndBlit();
    scheduleTick();
  };

  const onBlur = () => {
    if (!app || !enableTabFocus) return;
    app.set_params(0, 0);
    renderAndBlit();
    scheduleTick();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!app) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (enableTabFocus && e.key === 'Tab') {
      e.preventDefault();
      app.key_down('Tab', '', false, e.shiftKey, false, false);
      renderAndBlit();
      scheduleTick();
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
    app.key_down(e.key, text, e.ctrlKey, e.shiftKey, e.altKey, e.metaKey);
    renderAndBlit();
    scheduleTick();
  };

  const onReducedMotionChange = (e: MediaQueryListEvent) => {
    if (!app || destroyed) return;
    app.set_reduced_motion?.(e.matches);
    renderAndBlit();
    scheduleTick();
  };

  const onVisibility = () => {
    if (!document.hidden && visible) {
      scheduleTick();
    } else {
      cancelScheduledTick();
    }
  };

  async function hydrate() {
    if (hydrating || app || destroyed) return;
    hydrating = true;
    try {
      const loaded = await loadIssWasm(baseUrl);
      if (destroyed) return;
      memory = loaded.memory;
      const { physW, physH, icedScale } = computeSurfaceSize();
      lastIcedScale = icedScale;
      ctx = canvas.getContext('2d', { alpha: false });
      app = new loaded.mod.PreviewApp(
        currentDemo,
        Math.max(1, Math.round(physW / icedScale)),
        Math.max(1, Math.round(physH / icedScale)),
        icedScale,
      );
      app.resize_physical(physW, physH, icedScale);
      currentLook = getActiveLookIdx();
      app.set_look(currentLook);
      if (typeof window.matchMedia === 'function') {
        reducedMotionMql = window.matchMedia('(prefers-reduced-motion: reduce)');
        app.set_reduced_motion?.(reducedMotionMql.matches);
        reducedMotionMql.addEventListener('change', onReducedMotionChange);
      }
      if (pendingParams) {
        app.set_params(pendingParams[0], pendingParams[1]);
        pendingParams = null;
      }
      if (pendingBlurPx !== null && typeof app.set_blur_px === 'function') {
        app.set_blur_px(pendingBlurPx);
        pendingBlurPx = null;
      }
      if (pendingTwClasses !== null && typeof app.set_tw_classes === 'function') {
        app.set_tw_classes(pendingTwClasses);
        pendingTwClasses = null;
      }
      renderAndBlit();
      host.classList.add('is-live');
      host.dataset.issLive = '1';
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
      onHydrated?.(controller);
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
        } else {
          cancelScheduledTick();
        }
      }
    },
    { rootMargin: '240px' },
  );
  io.observe(host);

  const controller: MountedController = {
    setDemo(nextId: string) {
      currentDemo = nextId;
      pendingMove = null;
      if (moveRafId) {
        cancelAnimationFrame(moveRafId);
        moveRafId = 0;
      }
      if (app) {
        app.set_demo(nextId);
        app.set_look(getActiveLookIdx());
        renderAndBlit();
        scheduleTick();
      }
    },
    setParams(a: number, b = 0) {
      if (app) {
        app.set_params(a >>> 0, b >>> 0);
        renderAndBlit();
        scheduleTick();
      } else {
        pendingParams = [a >>> 0, b >>> 0];
      }
    },
    setTwClasses(classes: string): TwClassResult | null {
      if (app && typeof app.set_tw_classes === 'function') {
        const ok = Boolean(app.set_tw_classes(classes));
        const diagnostic = typeof app.tw_diagnostic === 'function' ? app.tw_diagnostic() : '';
        renderAndBlit();
        scheduleTick();
        return { ok, diagnostic };
      }
      pendingTwClasses = classes;
      return null;
    },
    getTwDiagnostic(): string {
      if (app && typeof app.tw_diagnostic === 'function') {
        return app.tw_diagnostic();
      }
      return '';
    },
    setBlurPx(blurPx: number) {
      const clamped = Math.max(0, Math.min(32, Math.round(blurPx)));
      if (app && typeof app.set_blur_px === 'function') {
        app.set_blur_px(clamped);
        renderAndBlit();
        scheduleTick();
      } else {
        pendingBlurPx = clamped;
      }
    },
    syncLook() {
      syncLook();
    },
    isLive() {
      return app !== null && !destroyed;
    },
    getStateMask() {
      return app ? app.state_mask() >>> 0 : 0;
    },
    destroy() {
      destroyed = true;
      io.disconnect();
      ro?.disconnect();
      ro = null;
      lookMo?.disconnect();
      lookMo = null;
      reducedMotionMql?.removeEventListener('change', onReducedMotionChange);
      reducedMotionMql = null;
      cancelScheduledTick();
      if (moveRafId) cancelAnimationFrame(moveRafId);
      if (resizeRafId) cancelAnimationFrame(resizeRafId);
      moveRafId = 0;
      resizeRafId = 0;
      pendingMove = null;
      pendingParams = null;
      pendingTwClasses = null;
      pendingBlurPx = null;
      activePointerId = null;
      imgData = null;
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
      window.removeEventListener('resize', scheduleResize);
      if (app) {
        app.free();
        app = null;
      }
      memory = null;
    },
  };

  if (eager) {
    void hydrate();
  }

  return controller;
}
