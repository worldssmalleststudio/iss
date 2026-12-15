/// <reference lib="webworker" />

// Dedicated Web Worker for Rust + Iced + ISS tiny-skia WASM rendering.
// Runs all WASM execution, font shaping, layout, backdrop blur, and pixel blitting
// off the JS main thread so scrolling, pointer input, and theme wipes stay at 60fps+.

interface IssWasmInitOutput {
  memory: WebAssembly.Memory;
}

interface IssWasmModule {
  default: (
    input?: { module_or_path: string | URL | Request | WebAssembly.Module } | string | URL | Request | WebAssembly.Module,
  ) => Promise<IssWasmInitOutput>;
  initSync?: (
    module: { module: WebAssembly.Module | BufferSource } | WebAssembly.Module | BufferSource,
  ) => IssWasmInitOutput;
  load_font: (bytes: Uint8Array) => void;
  PreviewApp: new (
    demoId: string,
    logicalWidth: number,
    logicalHeight: number,
    dpr: number,
  ) => IssPreviewInstance;
}

interface IssPreviewInstance {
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

type InMessage =
  | {
      type: 'init';
      jsUrl: string;
      wasmUrl: string;
      wasmModule?: WebAssembly.Module;
      fonts: ArrayBuffer[];
    }
  | {
      type: 'mount';
      id: number;
      demoId: string;
      physW: number;
      physH: number;
      icedScale: number;
      nativeDpr: number;
      lookIdx: number;
      reducedMotion: boolean;
      visible: boolean;
      wipePaused: boolean;
      canvas?: OffscreenCanvas;
      params?: [number, number] | null;
      blurPx?: number | null;
      twClasses?: string | null;
    }
  | {
      type: 'resize';
      id: number;
      physW: number;
      physH: number;
      icedScale: number;
      nativeDpr: number;
    }
  | { type: 'visibility'; id: number; visible: boolean }
  | { type: 'wipe_pause'; paused: boolean }
  | { type: 'set_look'; id: number; lookIdx: number }
  | { type: 'set_demo'; id: number; demoId: string; lookIdx: number }
  | { type: 'set_params'; id: number; a: number; b: number }
  | { type: 'set_blur_px'; id: number; blurPx: number }
  | { type: 'set_tw_classes'; id: number; classes: string; seq: number }
  | { type: 'set_reduced_motion'; id: number; reduced: boolean }
  | { type: 'pointer_move'; id: number; x: number; y: number }
  | { type: 'pointer_down'; id: number; x: number; y: number; button: number }
  | { type: 'pointer_up'; id: number; x: number; y: number; button: number }
  | { type: 'pointer_leave'; id: number }
  | {
      type: 'key_down';
      id: number;
      key: string;
      text: string;
      ctrl: boolean;
      shift: boolean;
      alt: boolean;
      meta: boolean;
    }
  | { type: 'destroy'; id: number };

interface CanvasEntry {
  id: number;
  demoId: string;
  app: IssPreviewInstance;
  offscreen: OffscreenCanvas | null;
  ctx: OffscreenCanvasRenderingContext2D | null;
  imgData: ImageData | null;
  nativePhysW: number;
  nativePhysH: number;
  nativeIcedScale: number;
  nativeDpr: number;
  currentQ: number;
  motionQ: number;
  minQ: number;
  smoothedRenderMs: number;
  lastScaleAdjustTs: number;
  lastNativeRenderMs: number;
  visible: boolean;
  lookIdx: number;
  pendingLook: number | null;
  paintedFrames: number;
  lastStateMask: number;
  lastCursor: string;
  tickRafId: number;
  tickTimerId: number;
  settleTimerId: number;
  lastTickTs: number;
  lastInteractionTs: number;
  hotMotionUntil: number;
  animActive: boolean;
}

// wasm-bindgen generated code checks `typeof window` for `performance.now()`.
// Aliasing globalThis ensures Worker performance.now() works without DOM access.
const g = globalThis as Record<string, unknown>;
if (typeof g.window === 'undefined') {
  g.window = globalThis;
}

const TARGET_FRAME_MS = 11.5;
const SLOW_FRAME_MS = 13.5;
const FAST_FRAME_MS = 6.5;
const SCALE_COOLDOWN_MS = 220;
const SETTLE_DELAY_MS = 160;

let wasmMod: IssWasmModule | null = null;
let wasmMemory: WebAssembly.Memory | null = null;
let initPromise: Promise<void> | null = null;
let globalWipePaused = false;
const entries = new Map<number, CanvasEntry>();

function quantizeQ(q: number): number {
  return Math.round(q * 20) / 20;
}

function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

function computeMinQ(nativeDpr: number, nativePhysW: number, nativePhysH: number): number {
  // 1.0x CSS pixels (or ~0.85x on large stages) gives a 2x-5x tiny-skia speedup on HiDPI
  // while keeping text crisp and avoiding sub-0.75x diminishing returns.
  const pixels = nativePhysW * nativePhysH;
  const pixelFactor = pixels > 750_000 ? 0.85 : 0.95;
  const floorByDpr = pixelFactor / Math.max(nativeDpr, 1);
  return quantizeQ(clamp(floorByDpr, 0.45, 0.9));
}

function computeInitialMotionQ(nativeDpr: number, nativePhysW: number, nativePhysH: number): number {
  const minQ = computeMinQ(nativeDpr, nativePhysW, nativePhysH);
  if (nativeDpr <= 1.1) return 1.0;
  // Start HiDPI motion at ~1.0x CSS pixels (4x fewer pixels, ~8x faster blur),
  // then let the closed-loop controller adapt up or down based on measured ms.
  return quantizeQ(clamp(1.0 / nativeDpr, minQ, 1.0));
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

function scheduleWorkerRaf(cb: (now: number) => void): number {
  if (typeof self.requestAnimationFrame === 'function') {
    return self.requestAnimationFrame(cb);
  }
  return self.setTimeout(() => cb(performance.now()), 16) as unknown as number;
}

function cancelWorkerRaf(id: number) {
  if (!id) return;
  if (typeof self.cancelAnimationFrame === 'function') {
    self.cancelAnimationFrame(id);
  } else {
    self.clearTimeout(id);
  }
}

function applyQuality(entry: CanvasEntry, targetQ: number): boolean {
  const q = targetQ >= 0.98 ? 1.0 : quantizeQ(clamp(targetQ, entry.minQ, 1.0));
  if (Math.abs(q - entry.currentQ) < 0.001) return false;
  const pw = q >= 0.999 ? entry.nativePhysW : Math.max(1, Math.round(entry.nativePhysW * q));
  const ph = q >= 0.999 ? entry.nativePhysH : Math.max(1, Math.round(entry.nativePhysH * q));
  const scale =
    q >= 0.999
      ? entry.nativeIcedScale
      : Math.max(0.25, entry.nativeIcedScale * (pw / Math.max(entry.nativePhysW, 1)));
  entry.currentQ = q;
  entry.app.resize_physical(pw, ph, scale);
  return true;
}

function adaptMotionQ(entry: CanvasEntry, renderMs: number) {
  entry.smoothedRenderMs =
    entry.smoothedRenderMs <= 0 ? renderMs : entry.smoothedRenderMs * 0.55 + renderMs * 0.45;
  const now = performance.now();
  if (now - entry.lastScaleAdjustTs < SCALE_COOLDOWN_MS) return;

  if (entry.smoothedRenderMs > SLOW_FRAME_MS && entry.motionQ > entry.minQ) {
    const ratio = clamp(Math.sqrt(TARGET_FRAME_MS / entry.smoothedRenderMs), 0.7, 0.92);
    const nextQ = quantizeQ(clamp(entry.motionQ * ratio, entry.minQ, 1.0));
    if (nextQ < entry.motionQ - 0.001) {
      entry.motionQ = nextQ;
      entry.lastScaleAdjustTs = now;
      entry.smoothedRenderMs = 0;
    }
  } else if (entry.smoothedRenderMs < FAST_FRAME_MS && entry.motionQ < 1.0) {
    const ratio = clamp(Math.sqrt((TARGET_FRAME_MS - 1.5) / Math.max(entry.smoothedRenderMs, 1)), 1.05, 1.18);
    const nextQ = quantizeQ(clamp(entry.motionQ * ratio, entry.minQ, 1.0));
    if (nextQ > entry.motionQ + 0.001) {
      entry.motionQ = nextQ;
      entry.lastScaleAdjustTs = now;
      entry.smoothedRenderMs = 0;
    }
  }
}

function cancelSettleTimer(entry: CanvasEntry) {
  if (entry.settleTimerId) {
    self.clearTimeout(entry.settleTimerId);
    entry.settleTimerId = 0;
  }
}

function scheduleSettle(entry: CanvasEntry) {
  cancelSettleTimer(entry);
  if (entry.currentQ >= 0.999) return;
  entry.settleTimerId = self.setTimeout(() => {
    entry.settleTimerId = 0;
    if (!entries.has(entry.id) || !entry.visible || globalWipePaused) return;
    if (hasActiveMotion(entry.app)) {
      scheduleSettle(entry);
      return;
    }
    if (entry.currentQ < 0.999) {
      applyQuality(entry, 1.0);
      renderAndPublish(entry, false, false);
    }
  }, SETTLE_DELAY_MS) as unknown as number;
}

function cancelScheduledTick(entry: CanvasEntry) {
  if (entry.tickRafId) {
    cancelWorkerRaf(entry.tickRafId);
    entry.tickRafId = 0;
  }
  if (entry.tickTimerId) {
    self.clearTimeout(entry.tickTimerId);
    entry.tickTimerId = 0;
  }
  if (entry.animActive) {
    entry.animActive = false;
    self.postMessage({ type: 'anim_state', id: entry.id, animActive: false });
  }
}

function renderAndPublish(
  entry: CanvasEntry,
  isMotion: boolean,
  ackMove: boolean,
  extra?: { twSeq?: number; twOk?: boolean; twDiagnostic?: string },
) {
  if (!wasmMemory) return;

  if (isMotion) {
    const now = performance.now();
    const activeMotion = hasActiveMotion(entry.app);
    const wantsMotionScale = entry.nativeDpr > 1.1 || entry.lastNativeRenderMs > SLOW_FRAME_MS;
    const isHotSweep = now < entry.hotMotionUntil;
    // Drop to motionQ when actual motion is running, during a hot hover sweep (e.g. X-ray inspector),
    // or already in motionQ; idle pointer_move over unchanged widgets keeps Rust's fast hit_hash skip!
    if (wantsMotionScale && (activeMotion || isHotSweep || entry.currentQ < 0.999)) {
      applyQuality(entry, entry.motionQ);
    }
  }

  const t0 = performance.now();
  const painted = entry.app.render_frame();
  const cursor = entry.app.cursor() || 'default';
  const stateMask = entry.app.state_mask() >>> 0;
  const pw = entry.app.physical_width();
  const ph = entry.app.physical_height();
  const lw = entry.app.logical_width();
  const lh = entry.app.logical_height();

  let transferBuf: ArrayBuffer | null = null;
  let blitRect: [number, number, number, number] | null = null;
  let fullBlit = false;

  if (painted) {
    const ptr = entry.app.rgba_ptr();
    const len = entry.app.rgba_len();

    if (entry.offscreen && entry.ctx) {
      if (entry.offscreen.width !== pw || entry.offscreen.height !== ph) {
        entry.offscreen.width = pw;
        entry.offscreen.height = ph;
        fullBlit = true;
      }
      if (!entry.imgData || entry.imgData.width !== pw || entry.imgData.height !== ph) {
        entry.imgData = entry.ctx.createImageData(pw, ph);
        fullBlit = true;
      }
      if (fullBlit) {
        entry.imgData.data.set(new Uint8ClampedArray(wasmMemory.buffer, ptr, len));
        entry.ctx.putImageData(entry.imgData, 0, 0);
      } else {
        const dx = entry.app.dirty_x();
        const dy = entry.app.dirty_y();
        const dw = entry.app.dirty_w();
        const dh = entry.app.dirty_h();
        if (dw > 0 && dh > 0) {
          const rowBytes = pw * 4;
          const startByte = dy * rowBytes;
          const sliceLen = dh * rowBytes;
          entry.imgData.data.set(
            new Uint8ClampedArray(wasmMemory.buffer, ptr + startByte, sliceLen),
            startByte,
          );
          entry.ctx.putImageData(entry.imgData, 0, 0, dx, dy, dw, dh);
        }
      }
    } else {
      // Transferable ArrayBuffer fallback when OffscreenCanvas is unavailable.
      const dx = entry.app.dirty_x();
      const dy = entry.app.dirty_y();
      const dw = entry.app.dirty_w();
      const dh = entry.app.dirty_h();
      fullBlit = !(dw > 0 && dh > 0 && (dw < pw || dh < ph));
      if (fullBlit) {
        const copy = new Uint8ClampedArray(len);
        copy.set(new Uint8ClampedArray(wasmMemory.buffer, ptr, len));
        transferBuf = copy.buffer;
        blitRect = [0, 0, pw, ph];
      } else {
        const rowBytes = pw * 4;
        const startByte = dy * rowBytes;
        const sliceLen = dh * rowBytes;
        const copy = new Uint8ClampedArray(sliceLen);
        copy.set(new Uint8ClampedArray(wasmMemory.buffer, ptr + startByte, sliceLen));
        transferBuf = copy.buffer;
        blitRect = [dx, dy, dw, dh];
      }
    }
    entry.paintedFrames += 1;
  }

  const renderMs = performance.now() - t0;

  if (painted) {
    if (entry.currentQ >= 0.999) {
      entry.lastNativeRenderMs = renderMs;
    }
    if (isMotion) {
      if (renderMs > SLOW_FRAME_MS) {
        entry.hotMotionUntil = performance.now() + 450;
      }
      adaptMotionQ(entry, renderMs);
      scheduleSettle(entry);
    } else {
      cancelSettleTimer(entry);
    }
  }

  const shouldPost =
    painted ||
    ackMove ||
    cursor !== entry.lastCursor ||
    stateMask !== entry.lastStateMask ||
    extra !== undefined;

  entry.lastCursor = cursor;
  entry.lastStateMask = stateMask;

  if (shouldPost) {
    const msg: Record<string, unknown> = {
      type: 'frame',
      id: entry.id,
      painted,
      ackMove,
      pw,
      ph,
      lw,
      lh,
      workerMs: Number(renderMs.toFixed(2)),
      frameCount: entry.paintedFrames,
      cursor,
      stateMask,
      animActive: entry.animActive,
      quality: entry.currentQ,
    };
    if (extra) {
      msg.twSeq = extra.twSeq;
      msg.twOk = extra.twOk;
      msg.twDiagnostic = extra.twDiagnostic;
    }
    if (transferBuf) {
      msg.rgbaBuf = transferBuf;
      msg.blitRect = blitRect;
      msg.fullBlit = fullBlit;
      self.postMessage(msg, [transferBuf]);
    } else {
      self.postMessage(msg);
    }
  }
}

function scheduleTick(entry: CanvasEntry, fromStep = false) {
  if (!entries.has(entry.id) || !entry.visible || globalWipePaused) {
    cancelScheduledTick(entry);
    return;
  }

  const fastMotion = hasActiveMotion(entry.app);
  const needsTick = entry.app.needs_tick();
  if (!needsTick && !fastMotion) {
    cancelScheduledTick(entry);
    if (entry.currentQ < 0.999) {
      scheduleSettle(entry);
    }
    return;
  }

  const delay = fastMotion
    ? 0
    : typeof entry.app.next_tick_ms === 'function'
      ? entry.app.next_tick_ms() >>> 0
      : 0;

  if (delay === 0xffffffff) {
    cancelScheduledTick(entry);
    if (entry.currentQ < 0.999) {
      scheduleSettle(entry);
    }
    return;
  }

  if (delay > 0) {
    if (entry.tickRafId || entry.tickTimerId) return;
    if (entry.animActive) {
      entry.animActive = false;
      self.postMessage({ type: 'anim_state', id: entry.id, animActive: false });
    }
    entry.lastTickTs = performance.now();
    entry.tickTimerId = self.setTimeout(() => {
      entry.tickTimerId = 0;
      if (!entries.has(entry.id) || !entry.visible || globalWipePaused) return;
      const now = performance.now();
      const dt = Math.max(0, now - entry.lastTickTs);
      entry.lastTickTs = now;
      if (entry.app.tick(dt)) {
        // Low-frequency clock ticks stay at full crisp native DPR.
        const slowTick = delay >= 200 && !hasActiveMotion(entry.app);
        if (slowTick && entry.currentQ < 0.999) {
          applyQuality(entry, 1.0);
        }
        renderAndPublish(entry, !slowTick, false);
      }
      scheduleTick(entry, false);
    }, delay) as unknown as number;
    return;
  }

  if (entry.tickTimerId) {
    self.clearTimeout(entry.tickTimerId);
    entry.tickTimerId = 0;
  }
  if (entry.tickRafId) return;

  if (!fromStep) {
    entry.lastTickTs = performance.now();
  }
  if (!entry.animActive) {
    entry.animActive = true;
    self.postMessage({ type: 'anim_state', id: entry.id, animActive: true });
  }

  entry.tickRafId = scheduleWorkerRaf((now: number) => {
    entry.tickRafId = 0;
    if (!entries.has(entry.id) || !entry.visible || globalWipePaused) {
      cancelScheduledTick(entry);
      return;
    }
    const dt = Math.max(0, now - entry.lastTickTs);
    const recentlyInteracted = now - entry.lastInteractionTs < 1200;
    // Full uncapped 60fps+ during user interaction or fast frames; gently pace pure ambient
    // background loops when CPU frames exceed 16ms so interactive sibling cards stay responsive.
    const minDt = recentlyInteracted || entry.smoothedRenderMs <= 16 ? 4 : 30;
    if (dt >= minDt) {
      entry.lastTickTs = now;
      if (entry.app.tick(dt)) {
        renderAndPublish(entry, true, false);
      }
    }
    scheduleTick(entry, true);
  });
}

async function ensureInit(
  jsUrl: string,
  wasmUrl: string,
  wasmModule: WebAssembly.Module | undefined,
  fonts: ArrayBuffer[],
) {
  if (wasmMod && wasmMemory) return;
  if (initPromise) return initPromise;
  initPromise = (async () => {
    const mod = (await import(/* @vite-ignore */ jsUrl)) as IssWasmModule;
    let initOut: IssWasmInitOutput;
    if (wasmModule && typeof mod.initSync === 'function') {
      initOut = mod.initSync({ module: wasmModule });
    } else if (wasmModule) {
      initOut = await mod.default({ module_or_path: wasmModule });
    } else {
      initOut = await mod.default({ module_or_path: wasmUrl });
    }
    for (const buf of fonts) {
      mod.load_font(new Uint8Array(buf));
    }
    wasmMod = mod;
    wasmMemory = initOut.memory;
  })();
  return initPromise;
}

self.onmessage = async (ev: MessageEvent<InMessage>) => {
  const msg = ev.data;
  try {
    if (msg.type === 'init') {
      await ensureInit(msg.jsUrl, msg.wasmUrl, msg.wasmModule, msg.fonts);
      self.postMessage({ type: 'ready' });
      return;
    }

    if (initPromise) await initPromise;
    if (!wasmMod || !wasmMemory) return;

    if (msg.type === 'wipe_pause') {
      globalWipePaused = msg.paused;
      for (const entry of entries.values()) {
        if (globalWipePaused) {
          cancelScheduledTick(entry);
          cancelSettleTimer(entry);
        } else if (entry.visible) {
          if (entry.pendingLook !== null && entry.pendingLook !== entry.lookIdx) {
            entry.lookIdx = entry.pendingLook;
            entry.pendingLook = null;
            entry.app.set_look(entry.lookIdx);
            const moving = hasActiveMotion(entry.app);
            if (!moving) applyQuality(entry, 1.0);
            renderAndPublish(entry, moving, false);
          } else if (entry.currentQ < 0.999 && !hasActiveMotion(entry.app)) {
            scheduleSettle(entry);
          }
          scheduleTick(entry);
        }
      }
      return;
    }

    if (msg.type === 'mount') {
      globalWipePaused = msg.wipePaused;
      const app = new wasmMod.PreviewApp(
        msg.demoId,
        Math.max(1, Math.round(msg.physW / msg.icedScale)),
        Math.max(1, Math.round(msg.physH / msg.icedScale)),
        msg.icedScale,
      );
      app.resize_physical(msg.physW, msg.physH, msg.icedScale);
      app.set_look(msg.lookIdx);
      app.set_reduced_motion?.(msg.reducedMotion);
      if (msg.params) {
        app.set_params(msg.params[0], msg.params[1]);
      }
      if (msg.blurPx !== undefined && msg.blurPx !== null && typeof app.set_blur_px === 'function') {
        app.set_blur_px(msg.blurPx);
      }
      if (msg.twClasses !== undefined && msg.twClasses !== null && typeof app.set_tw_classes === 'function') {
        app.set_tw_classes(msg.twClasses);
      }

      const offscreen = msg.canvas ?? null;
      const ctx = offscreen ? offscreen.getContext('2d', { alpha: false }) : null;
      const minQ = computeMinQ(msg.nativeDpr, msg.physW, msg.physH);
      const motionQ = computeInitialMotionQ(msg.nativeDpr, msg.physW, msg.physH);
      const entry: CanvasEntry = {
        id: msg.id,
        demoId: msg.demoId,
        app,
        offscreen,
        ctx,
        imgData: null,
        nativePhysW: msg.physW,
        nativePhysH: msg.physH,
        nativeIcedScale: msg.icedScale,
        nativeDpr: msg.nativeDpr,
        currentQ: 1.0,
        motionQ,
        minQ,
        smoothedRenderMs: 0,
        lastScaleAdjustTs: 0,
        lastNativeRenderMs: 0,
        visible: msg.visible,
        lookIdx: msg.lookIdx,
        pendingLook: null,
        paintedFrames: 0,
        lastStateMask: -1,
        lastCursor: '',
        tickRafId: 0,
        tickTimerId: 0,
        settleTimerId: 0,
        lastTickTs: 0,
        lastInteractionTs: 0,
        hotMotionUntil: 0,
        animActive: false,
      };
      entries.set(msg.id, entry);

      // Paint first frame at native DPR if idle, or adaptive motionQ if immediately animating.
      const initiallyAnimating = hasActiveMotion(app);
      if (initiallyAnimating && msg.nativeDpr > 1.1) {
        applyQuality(entry, entry.motionQ);
      }
      renderAndPublish(entry, initiallyAnimating, false);
      self.postMessage({
        type: 'mounted',
        id: msg.id,
        stateMask: app.state_mask() >>> 0,
        lw: app.logical_width(),
        lh: app.logical_height(),
      });
      if (entry.visible && !globalWipePaused) {
        scheduleTick(entry);
      }
      return;
    }

    const entry = entries.get(msg.id);
    if (!entry) return;

    switch (msg.type) {
      case 'destroy': {
        cancelScheduledTick(entry);
        cancelSettleTimer(entry);
        entry.app.free();
        entry.imgData = null;
        entry.ctx = null;
        entry.offscreen = null;
        entries.delete(msg.id);
        break;
      }

      case 'resize': {
        if (
          entry.nativePhysW === msg.physW &&
          entry.nativePhysH === msg.physH &&
          Math.abs(entry.nativeIcedScale - msg.icedScale) <= 0.001
        ) {
          break;
        }
        entry.nativePhysW = msg.physW;
        entry.nativePhysH = msg.physH;
        entry.nativeIcedScale = msg.icedScale;
        entry.nativeDpr = msg.nativeDpr;
        entry.minQ = computeMinQ(msg.nativeDpr, msg.physW, msg.physH);
        entry.motionQ = clamp(entry.motionQ, entry.minQ, 1.0);
        const targetQ = hasActiveMotion(entry.app) ? entry.motionQ : 1.0;
        entry.currentQ = -1; // Force resize_physical call
        applyQuality(entry, targetQ);
        renderAndPublish(entry, hasActiveMotion(entry.app), false);
        scheduleTick(entry);
        break;
      }

      case 'visibility': {
        entry.visible = msg.visible;
        if (entry.visible) {
          if (entry.pendingLook !== null && entry.pendingLook !== entry.lookIdx) {
            entry.lookIdx = entry.pendingLook;
            entry.pendingLook = null;
            entry.app.set_look(entry.lookIdx);
            const moving = hasActiveMotion(entry.app);
            if (!moving) applyQuality(entry, 1.0);
            renderAndPublish(entry, moving, false);
          }
          scheduleTick(entry);
        } else {
          cancelScheduledTick(entry);
          cancelSettleTimer(entry);
        }
        break;
      }

      case 'set_look': {
        if (!entry.visible) {
          // Defer off-screen canvases until they actually enter the viewport.
          entry.pendingLook = msg.lookIdx;
          break;
        }
        if (entry.lookIdx === msg.lookIdx && entry.pendingLook === null) break;
        entry.lookIdx = msg.lookIdx;
        entry.pendingLook = null;
        entry.app.set_look(msg.lookIdx);
        // During dither wipe, render one fast crisp frame right under the opaque cover,
        // then settle to full native DPR if scaled.
        const useFastLook = globalWipePaused && (entry.nativeDpr > 1.1 || entry.lastNativeRenderMs > SLOW_FRAME_MS);
        if (useFastLook) {
          applyQuality(entry, Math.max(entry.motionQ, Math.min(1.0, 1.0 / Math.max(entry.nativeDpr, 1))));
          renderAndPublish(entry, false, false);
          scheduleSettle(entry);
        } else {
          const moving = hasActiveMotion(entry.app);
          if (!moving) applyQuality(entry, 1.0);
          renderAndPublish(entry, moving, false);
        }
        if (!globalWipePaused) {
          scheduleTick(entry);
        }
        break;
      }

      case 'set_demo': {
        entry.demoId = msg.demoId;
        entry.lookIdx = msg.lookIdx;
        entry.pendingLook = null;
        entry.app.set_demo(msg.demoId);
        entry.app.set_look(msg.lookIdx);
        applyQuality(entry, 1.0);
        renderAndPublish(entry, hasActiveMotion(entry.app), false);
        scheduleTick(entry);
        break;
      }

      case 'set_params': {
        entry.lastInteractionTs = performance.now();
        entry.app.set_params(msg.a >>> 0, msg.b >>> 0);
        if (entry.nativeDpr > 1.1 || entry.lastNativeRenderMs > SLOW_FRAME_MS) {
          applyQuality(entry, entry.motionQ);
        }
        renderAndPublish(entry, true, false);
        scheduleTick(entry);
        break;
      }

      case 'set_blur_px': {
        if (typeof entry.app.set_blur_px === 'function') {
          entry.lastInteractionTs = performance.now();
          entry.app.set_blur_px(msg.blurPx);
          if (entry.nativeDpr > 1.1 || entry.lastNativeRenderMs > SLOW_FRAME_MS) {
            applyQuality(entry, entry.motionQ);
          }
          renderAndPublish(entry, true, false);
          scheduleTick(entry);
        }
        break;
      }

      case 'set_tw_classes': {
        if (typeof entry.app.set_tw_classes === 'function') {
          entry.lastInteractionTs = performance.now();
          const ok = Boolean(entry.app.set_tw_classes(msg.classes));
          const diagnostic = typeof entry.app.tw_diagnostic === 'function' ? entry.app.tw_diagnostic() : '';
          if (entry.nativeDpr > 1.1 || entry.lastNativeRenderMs > SLOW_FRAME_MS) {
            applyQuality(entry, entry.motionQ);
          }
          renderAndPublish(entry, true, false, { twSeq: msg.seq, twOk: ok, twDiagnostic: diagnostic });
          scheduleTick(entry);
        }
        break;
      }

      case 'set_reduced_motion': {
        entry.app.set_reduced_motion?.(msg.reduced);
        renderAndPublish(entry, false, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_move': {
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_move(msg.x, msg.y);
        renderAndPublish(entry, true, true);
        scheduleTick(entry);
        break;
      }

      case 'pointer_down': {
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_down(msg.x, msg.y, msg.button);
        renderAndPublish(entry, true, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_up': {
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_up(msg.x, msg.y, msg.button);
        renderAndPublish(entry, true, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_leave': {
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_leave();
        renderAndPublish(entry, true, true);
        scheduleTick(entry);
        break;
      }

      case 'key_down': {
        entry.lastInteractionTs = performance.now();
        entry.app.key_down(msg.key, msg.text, msg.ctrl, msg.shift, msg.alt, msg.meta);
        renderAndPublish(entry, true, false);
        scheduleTick(entry);
        break;
      }
    }
  } catch (err) {
    self.postMessage({
      type: 'error',
      id: 'id' in msg ? msg.id : -1,
      message: err instanceof Error ? err.message : String(err),
    });
  }
};
