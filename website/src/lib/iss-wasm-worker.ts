/// <reference lib="webworker" />

// Dedicated Web Worker for Rust + Iced + ISS tiny-skia WASM rendering.
// Runs all WASM execution, font shaping, layout, backdrop blur, and pixel blitting
// off the JS main thread at full crisp native DPR (never downscaled).

interface IssWasmInitOutput {
  memory: WebAssembly.Memory;
}

interface IssWasmModule {
  default: (
    input?:
      | { module_or_path: string | URL | Request | WebAssembly.Module }
      | string
      | URL
      | Request
      | WebAssembly.Module,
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
  set_preset_spec?(spec: string): boolean;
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
  pointer_wheel?(x: number, y: number, dx: number, dy: number): void;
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
      lookIdx: number;
      reducedMotion: boolean;
      visible: boolean;
      wipePaused: boolean;
      canvas?: OffscreenCanvas;
      params?: [number, number] | null;
      blurPx?: number | null;
      twClasses?: string | null;
      presetSpec?: string | null;
    }
  | {
      type: 'resize';
      id: number;
      physW: number;
      physH: number;
      icedScale: number;
    }
  | { type: 'visibility'; id: number; visible: boolean }
  | { type: 'hover'; id: number; hovered: boolean }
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
  | { type: 'pointer_wheel'; id: number; x: number; y: number; dx: number; dy: number }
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
  physW: number;
  physH: number;
  icedScale: number;
  visible: boolean;
  hovered: boolean;
  lookIdx: number;
  pendingLook: number | null;
  paintedFrames: number;
  lastStateMask: number;
  lastCursor: string;
  lastRenderMs: number;
  tickRafId: number;
  tickTimerId: number;
  lastTickTs: number;
  lastInteractionTs: number;
  animActive: boolean;
}

// wasm-bindgen generated code checks `typeof window` for `performance.now()`.
// Aliasing globalThis ensures Worker performance.now() works without DOM access.
const g = globalThis as Record<string, unknown>;
if (typeof g.window === 'undefined') {
  g.window = globalThis;
}

const INTERACTIVE_GRACE_MS = 1500;
const SIBLING_PRIORITY_MS = 1200;
const SIBLING_YIELD_POLL_MS = 250;

let wasmMod: IssWasmModule | null = null;
let wasmMemory: WebAssembly.Memory | null = null;
let initPromise: Promise<void> | null = null;
let globalWipePaused = false;
const entries = new Map<number, CanvasEntry>();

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

function setAnimActive(entry: CanvasEntry, active: boolean) {
  if (entry.animActive === active) return;
  entry.animActive = active;
  self.postMessage({ type: 'anim_state', id: entry.id, animActive: active });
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
  setAnimActive(entry, false);
}

function hasBusySibling(selfId: number, now: number): boolean {
  for (const other of entries.values()) {
    if (other.id === selfId || !other.visible) continue;
    if (other.hovered) return true;
    if (hasActiveMotion(other.app) && now - other.lastInteractionTs < SIBLING_PRIORITY_MS) {
      return true;
    }
    if (now - other.lastInteractionTs < 350) {
      return true;
    }
  }
  return false;
}

function computeAmbientGapMs(lastRenderMs: number): number {
  // Keep unhovered ambient loops (e.g. Soft Static EQ) smooth without pegging a CPU core.
  // Fast frames run near 30fps; heavier blur frames rest ~2x their render duration (capped at 260ms)
  // so the worker stays mostly idle and ready for instant interactive input on any card.
  if (lastRenderMs <= 16) return 33;
  return Math.min(260, Math.max(80, Math.round(lastRenderMs * 2)));
}

function wakeAmbientEntries(excludeId: number) {
  if (globalWipePaused) return;
  for (const other of entries.values()) {
    if (other.id === excludeId || !other.visible) continue;
    if (!other.tickRafId && !other.tickTimerId) {
      scheduleTick(other);
    }
  }
}

function renderAndPublish(
  entry: CanvasEntry,
  ackMove: boolean,
  extra?: { twSeq?: number; twOk?: boolean; twDiagnostic?: string },
) {
  if (!wasmMemory) return;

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
      if (!entry.imgData || entry.imgData.width !== pw || entry.imgData.height !== ph) {
        if (entry.offscreen.width !== pw || entry.offscreen.height !== ph) {
          entry.offscreen.width = pw;
          entry.offscreen.height = ph;
        }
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
    entry.lastRenderMs = renderMs;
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
      quality: 1.0,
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
    return;
  }

  const delay = fastMotion
    ? 0
    : typeof entry.app.next_tick_ms === 'function'
      ? entry.app.next_tick_ms() >>> 0
      : 0;

  if (delay === 0xffffffff) {
    cancelScheduledTick(entry);
    return;
  }

  const now = performance.now();

  if (delay > 0) {
    if (entry.tickRafId || entry.tickTimerId) return;
    setAnimActive(entry, false);
    entry.lastTickTs = now;
    entry.tickTimerId = self.setTimeout(() => {
      entry.tickTimerId = 0;
      if (!entries.has(entry.id) || !entry.visible || globalWipePaused) return;
      const tickNow = performance.now();
      const interactiveNow = entry.hovered || tickNow - entry.lastInteractionTs < INTERACTIVE_GRACE_MS;
      if (!interactiveNow && hasBusySibling(entry.id, tickNow)) {
        entry.lastTickTs = tickNow;
        scheduleTick(entry, true);
        return;
      }
      const dt = Math.max(0, tickNow - entry.lastTickTs);
      entry.lastTickTs = tickNow;
      if (entry.app.tick(dt)) {
        renderAndPublish(entry, false);
      }
      scheduleTick(entry, false);
    }, delay) as unknown as number;
    return;
  }

  const isInteractive = entry.hovered || now - entry.lastInteractionTs < INTERACTIVE_GRACE_MS;

  if (!isInteractive) {
    // Pure background ambient loop (e.g. Soft Static EQ when unhovered):
    // yield to any interactive sibling card and self-pace to avoid CPU saturation.
    if (entry.tickRafId) {
      cancelWorkerRaf(entry.tickRafId);
      entry.tickRafId = 0;
    }
    if (entry.tickTimerId) return;
    setAnimActive(entry, true);
    if (!fromStep || entry.lastTickTs === 0) {
      entry.lastTickTs = now;
    }
    const waitMs = hasBusySibling(entry.id, now)
      ? SIBLING_YIELD_POLL_MS
      : computeAmbientGapMs(entry.lastRenderMs);
    entry.tickTimerId = self.setTimeout(() => {
      entry.tickTimerId = 0;
      if (!entries.has(entry.id) || !entry.visible || globalWipePaused) {
        cancelScheduledTick(entry);
        return;
      }
      const tickNow = performance.now();
      const interactiveNow = entry.hovered || tickNow - entry.lastInteractionTs < INTERACTIVE_GRACE_MS;
      if (!interactiveNow && hasBusySibling(entry.id, tickNow)) {
        entry.lastTickTs = tickNow;
        scheduleTick(entry, true);
        return;
      }
      const dt = Math.max(0, tickNow - entry.lastTickTs);
      entry.lastTickTs = tickNow;
      if (entry.app.tick(dt)) {
        renderAndPublish(entry, false);
      }
      scheduleTick(entry, true);
    }, waitMs) as unknown as number;
    return;
  }

  // Interactive / hovered card: full responsive rAF priority.
  if (entry.tickTimerId) {
    self.clearTimeout(entry.tickTimerId);
    entry.tickTimerId = 0;
  }
  if (entry.tickRafId) return;

  if (!fromStep) {
    entry.lastTickTs = now;
  }
  setAnimActive(entry, true);

  entry.tickRafId = scheduleWorkerRaf((rafNow: number) => {
    entry.tickRafId = 0;
    if (!entries.has(entry.id) || !entry.visible || globalWipePaused) {
      cancelScheduledTick(entry);
      return;
    }
    const dt = Math.max(0, rafNow - entry.lastTickTs);
    if (dt >= 4) {
      entry.lastTickTs = rafNow;
      if (entry.app.tick(dt)) {
        renderAndPublish(entry, false);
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
        } else if (entry.visible) {
          if (entry.pendingLook !== null && entry.pendingLook !== entry.lookIdx) {
            entry.lookIdx = entry.pendingLook;
            entry.pendingLook = null;
            entry.app.set_look(entry.lookIdx);
            renderAndPublish(entry, false);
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
      if (msg.presetSpec && typeof app.set_preset_spec === 'function') {
        app.set_preset_spec(msg.presetSpec);
      }

      const offscreen = msg.canvas ?? null;
      if (offscreen && (offscreen.width !== msg.physW || offscreen.height !== msg.physH)) {
        offscreen.width = msg.physW;
        offscreen.height = msg.physH;
      }
      const ctx = offscreen ? offscreen.getContext('2d', { alpha: false }) : null;
      const entry: CanvasEntry = {
        id: msg.id,
        demoId: msg.demoId,
        app,
        offscreen,
        ctx,
        imgData: null,
        physW: msg.physW,
        physH: msg.physH,
        icedScale: msg.icedScale,
        visible: msg.visible,
        hovered: false,
        lookIdx: msg.lookIdx,
        pendingLook: null,
        paintedFrames: 0,
        lastStateMask: -1,
        lastCursor: '',
        lastRenderMs: 0,
        tickRafId: 0,
        tickTimerId: 0,
        lastTickTs: 0,
        lastInteractionTs: 0,
        animActive: false,
      };
      entries.set(msg.id, entry);

      // Always paint the first frame at crisp 100% native DPR.
      renderAndPublish(entry, false);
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
        entry.app.free();
        entry.imgData = null;
        entry.ctx = null;
        entry.offscreen = null;
        entries.delete(msg.id);
        break;
      }

      case 'resize': {
        if (
          entry.physW === msg.physW &&
          entry.physH === msg.physH &&
          Math.abs(entry.icedScale - msg.icedScale) <= 0.001
        ) {
          break;
        }
        entry.physW = msg.physW;
        entry.physH = msg.physH;
        entry.icedScale = msg.icedScale;
        entry.app.resize_physical(msg.physW, msg.physH, msg.icedScale);
        if (entry.offscreen) {
          entry.offscreen.width = msg.physW;
          entry.offscreen.height = msg.physH;
          entry.imgData = null;
        }
        renderAndPublish(entry, false);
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
            renderAndPublish(entry, false);
          }
          scheduleTick(entry);
        } else {
          entry.hovered = false;
          cancelScheduledTick(entry);
          wakeAmbientEntries(entry.id);
        }
        break;
      }

      case 'hover': {
        entry.hovered = msg.hovered;
        if (msg.hovered) {
          entry.lastInteractionTs = performance.now();
          // Upgrade immediately to interactive rAF if this card is already animating.
          if (entry.tickTimerId && hasActiveMotion(entry.app)) {
            self.clearTimeout(entry.tickTimerId);
            entry.tickTimerId = 0;
            scheduleTick(entry, true);
          }
        } else {
          wakeAmbientEntries(entry.id);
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
        renderAndPublish(entry, false);
        if (!globalWipePaused) {
          scheduleTick(entry);
        }
        break;
      }

      case 'set_demo': {
        entry.demoId = msg.demoId;
        entry.lookIdx = msg.lookIdx;
        entry.pendingLook = null;
        entry.lastInteractionTs = performance.now();
        entry.app.set_demo(msg.demoId);
        entry.app.set_look(msg.lookIdx);
        renderAndPublish(entry, false);
        scheduleTick(entry);
        break;
      }

      case 'set_params': {
        entry.lastInteractionTs = performance.now();
        entry.app.set_params(msg.a >>> 0, msg.b >>> 0);
        renderAndPublish(entry, false);
        scheduleTick(entry);
        break;
      }

      case 'set_blur_px': {
        if (typeof entry.app.set_blur_px === 'function') {
          entry.lastInteractionTs = performance.now();
          entry.app.set_blur_px(msg.blurPx);
          renderAndPublish(entry, false);
          scheduleTick(entry);
        }
        break;
      }

      case 'set_tw_classes': {
        if (typeof entry.app.set_tw_classes === 'function') {
          entry.lastInteractionTs = performance.now();
          const ok = Boolean(entry.app.set_tw_classes(msg.classes));
          const diagnostic = typeof entry.app.tw_diagnostic === 'function' ? entry.app.tw_diagnostic() : '';
          renderAndPublish(entry, false, { twSeq: msg.seq, twOk: ok, twDiagnostic: diagnostic });
          scheduleTick(entry);
        }
        break;
      }

      case 'set_reduced_motion': {
        entry.app.set_reduced_motion?.(msg.reduced);
        renderAndPublish(entry, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_move': {
        entry.hovered = true;
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_move(msg.x, msg.y);
        renderAndPublish(entry, true);
        scheduleTick(entry);
        break;
      }

      case 'pointer_down': {
        entry.hovered = true;
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_down(msg.x, msg.y, msg.button);
        renderAndPublish(entry, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_up': {
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_up(msg.x, msg.y, msg.button);
        renderAndPublish(entry, false);
        scheduleTick(entry);
        break;
      }

      case 'pointer_leave': {
        entry.hovered = false;
        entry.lastInteractionTs = performance.now();
        entry.app.pointer_leave();
        renderAndPublish(entry, true);
        scheduleTick(entry);
        wakeAmbientEntries(entry.id);
        break;
      }

      case 'pointer_wheel': {
        if (typeof entry.app.pointer_wheel === 'function') {
          entry.hovered = true;
          entry.lastInteractionTs = performance.now();
          entry.app.pointer_wheel(msg.x, msg.y, msg.dx, msg.dy);
          renderAndPublish(entry, false);
          scheduleTick(entry);
        }
        break;
      }

      case 'key_down': {
        entry.lastInteractionTs = performance.now();
        entry.app.key_down(msg.key, msg.text, msg.ctrl, msg.shift, msg.alt, msg.meta);
        renderAndPublish(entry, false);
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
