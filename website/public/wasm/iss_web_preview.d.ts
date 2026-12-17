/* tslint:disable */
/* eslint-disable */

/**
 * Interactive Iced + ISS preview instance mounted onto a single HTML5 `<canvas>`.
 */
export class PreviewApp {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Returns the CSS cursor name from the most recent rendered/checked frame.
     */
    cursor(): string;
    dirty_h(): number;
    dirty_w(): number;
    /**
     * Dirty physical sub-rectangle written by the last `render_frame()` call.
     */
    dirty_x(): number;
    dirty_y(): number;
    /**
     * Alias of [`Self::needs_animation`] for clarity at JS bridge call sites.
     */
    has_active_motion(): boolean;
    is_dirty(): boolean;
    key_down(key_name: string, text: string, ctrl: boolean, shift: boolean, alt: boolean, meta: boolean): void;
    logical_height(): number;
    logical_width(): number;
    /**
     * Returns `true` while 60fps active motion (CSS transitions, springs, 3D tilt, EQ) is running.
     */
    needs_animation(): boolean;
    /**
     * Returns `true` while any CSS transition/animation, Rust spring, or scheduled timer is active.
     */
    needs_tick(): boolean;
    /**
     * Creates a new live interactive Iced + ISS preview for `demo_id`.
     */
    constructor(demo_id: string, logical_width: number, logical_height: number, dpr: number);
    /**
     * Suggested delay before the next tick in milliseconds:
     * - `0`: run on the next rAF (60fps+ for springs, 3D tilt, `IssBox` CSS transitions, EQ)
     * - `> 0` and `< u32::MAX`: low-frequency wakeup (e.g. 1Hz playback clock or 1500ms timer)
     * - `u32::MAX`: fully idle (cancel rAF and timers -> 0.0% CPU)
     */
    next_tick_ms(): number;
    physical_height(): number;
    physical_width(): number;
    pointer_down(x: number, y: number, button: number): void;
    pointer_leave(): void;
    pointer_move(x: number, y: number): void;
    pointer_up(x: number, y: number, button: number): void;
    pointer_wheel(x: number, y: number, dx: number, dy: number): void;
    /**
     * Renders into the persistent `rgba_buf` ONLY if hovered bounds, cursor, widget state, or
     * drawn primitives actually changed since the previous paint. Returns `true` if new pixels
     * were written and JS should blit `rgba_ptr()`/`rgba_len()` via `putImageData`.
     */
    render_frame(): boolean;
    /**
     * Resizes the logical viewport and physical backing buffer from integer logical dimensions.
     */
    resize(logical_width: number, logical_height: number, dpr: number): void;
    /**
     * Resizes directly to exact 1:1 physical display pixels `(phys_width, phys_height)` at
     * `dpr` (supporting fractional HiDPI such as `1.25` / `1.5` with zero CSS resampling).
     */
    resize_physical(phys_width: number, phys_height: number, dpr: number): void;
    /**
     * Byte length of the persistent RGBA8 buffer (`physical_width * physical_height * 4`).
     */
    rgba_len(): number;
    /**
     * Pointer to the persistent RGBA8 buffer in WASM linear memory (zero-copy view in JS).
     */
    rgba_ptr(): number;
    /**
     * Updates the live backdrop blur radius (`0..=32` px) on `landing-glass-pass`.
     */
    set_blur_px(blur_px: number): void;
    /**
     * Switches the active demo on this canvas (e.g. Hero tab switch).
     */
    set_demo(demo_id: string): void;
    /**
     * Switches the active landing look (`0..=4`: Daylight Glass, Midnight, WSS Carbon,
     * Swiss Vermilion, Archival Paper) without rebuilding the canvas.
     */
    set_look(look_idx: number): void;
    /**
     * Updates demo-specific runtime parameters (hero toggle mask, blur radius, deck state).
     */
    set_params(a: number, b: number): void;
    /**
     * Configures the universal `util-preset` stage from a preset spec (see
     * `demos::util_preset`). Returns `true` when every preset class parses cleanly; otherwise
     * the first diagnostic is readable via `tw_diagnostic()`.
     */
    set_preset_spec(spec: string): boolean;
    /**
     * Forwards the host `prefers-reduced-motion: reduce` setting to active demos.
     */
    set_reduced_motion(reduced: boolean): void;
    /**
     * Applies a live `tw!()` class override to `landing-soft-static` or `landing-kibby-review`.
     * Returns `true` when all classes parse cleanly, or `false` when a diagnostic is recorded
     * (readable via `tw_diagnostic()`).
     */
    set_tw_classes(classes: string): boolean;
    /**
     * Lightweight bitmask describing live interactive widget states.
     */
    state_mask(): number;
    /**
     * Advances running Rust springs/timers AND flags repaint for active `IssBox` CSS transitions.
     */
    tick(dt_ms: number): boolean;
    /**
     * Returns the most recent `iss::parse_classes` diagnostic message (empty string when valid).
     */
    tw_diagnostic(): string;
}

/**
 * Registers font bytes (Inter / Liberation Mono) into `iced_graphics`'s global `FontSystem`.
 */
export function load_font(bytes: Uint8Array | number[]): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_previewapp_free: (a: number, b: number) => void;
    readonly load_font: (a: number, b: number) => void;
    readonly previewapp_cursor: (a: number) => [number, number];
    readonly previewapp_dirty_h: (a: number) => number;
    readonly previewapp_dirty_w: (a: number) => number;
    readonly previewapp_dirty_x: (a: number) => number;
    readonly previewapp_dirty_y: (a: number) => number;
    readonly previewapp_has_active_motion: (a: number) => number;
    readonly previewapp_is_dirty: (a: number) => number;
    readonly previewapp_key_down: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly previewapp_logical_height: (a: number) => number;
    readonly previewapp_logical_width: (a: number) => number;
    readonly previewapp_needs_animation: (a: number) => number;
    readonly previewapp_needs_tick: (a: number) => number;
    readonly previewapp_new: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly previewapp_next_tick_ms: (a: number) => number;
    readonly previewapp_physical_height: (a: number) => number;
    readonly previewapp_physical_width: (a: number) => number;
    readonly previewapp_pointer_down: (a: number, b: number, c: number, d: number) => void;
    readonly previewapp_pointer_leave: (a: number) => void;
    readonly previewapp_pointer_move: (a: number, b: number, c: number) => void;
    readonly previewapp_pointer_up: (a: number, b: number, c: number, d: number) => void;
    readonly previewapp_pointer_wheel: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly previewapp_render_frame: (a: number) => number;
    readonly previewapp_resize: (a: number, b: number, c: number, d: number) => void;
    readonly previewapp_resize_physical: (a: number, b: number, c: number, d: number) => void;
    readonly previewapp_rgba_len: (a: number) => number;
    readonly previewapp_rgba_ptr: (a: number) => number;
    readonly previewapp_set_blur_px: (a: number, b: number) => void;
    readonly previewapp_set_demo: (a: number, b: number, c: number) => [number, number];
    readonly previewapp_set_look: (a: number, b: number) => void;
    readonly previewapp_set_params: (a: number, b: number, c: number) => void;
    readonly previewapp_set_preset_spec: (a: number, b: number, c: number) => number;
    readonly previewapp_set_reduced_motion: (a: number, b: number) => void;
    readonly previewapp_set_tw_classes: (a: number, b: number, c: number) => number;
    readonly previewapp_state_mask: (a: number) => number;
    readonly previewapp_tick: (a: number, b: number) => number;
    readonly previewapp_tw_diagnostic: (a: number) => [number, number];
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
