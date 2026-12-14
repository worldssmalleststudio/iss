//! End-to-end Tailwind CSS v4 glass desktop app parity suite (WSS Mail token corpus).

use iss_core::{parse_classes, parse_classes_with_theme, IssTheme};

const WSS_MAIL_THEME_CSS: &str = r#"
@theme {
    --text-meta: 0.8125rem;
    --text-meta--line-height: 1.1875rem;
    --text-title: 1.375rem;
    --text-title--line-height: 1.27;
    --text-iata: 2.375rem;
    --text-iata--line-height: 1;
    --tracking-ui: -0.006em;
    --tracking-body: -0.011em;
    --tracking-title: -0.02em;
    --radius-window: 22px;
    --blur-smoke: 24px;
    --blur-frost: 26px;
    --ease-out-quint: cubic-bezier(0.23, 1, 0.32, 1);
    --ease-drawer: cubic-bezier(0.32, 0.72, 0, 1);
    --color-frost-shell: #f8f8f69e;
    --color-frost-side: #ffffff6b;
    --color-frost-work: #ffffff8a;
    --color-frost-pop: #fafaf9d1;
    --color-ink: #141416;
    --color-ink-2: #26262b;
    --color-ink-3: #36363c;
    --color-ink-4: #45454c;
    --color-ink-5: #63636b;
    --color-hair: #14141a14;
    --color-fill-1: #14141e0b;
    --color-fill-2: #14141e14;
    --color-fill-3: #14141e0e;
    --color-card: #ffffffa8;
    --color-raised: #ffffffeb;
    --color-sheet: #fcfcfbe6;
    --color-smoke-shell: #1011158f;
    --color-smoke-side: #16171c80;
    --color-smoke-work: #1a1b2170;
    --color-smoke-pop: #1e1f25cc;
    --color-snow: #f8f8fa;
    --color-snow-2: #ececf0;
    --color-snow-3: #dedee3;
    --color-snow-4: #cfcfd6;
    --color-snow-5: #a3a3ad;
    --color-hair-d: #ffffff12;
    --color-fill-1d: #ffffff0d;
    --color-fill-2d: #ffffff17;
    --color-fill-3d: #ffffff0e;
    --color-card-d: #ffffff0a;
    --color-raised-d: #ffffff1c;
    --color-sheet-d: #202127e6;
    --color-diff-add: #38bdf824;
    --color-diff-add-ink: #0c4a6e;
    --color-diff-add-ink-d: #b8e4ff;
    --color-diff-del: #f59e0b24;
    --color-diff-del-ink: #78350f;
    --color-diff-del-ink-d: #fcdba6;
    --color-diff-add-d: #38bdf81a;
    --color-diff-del-d: #f59e0b1a;
    --color-meter-cool: #0ea5e9;
    --color-meter-warm: #f59e0b;
    --color-meter-hot: #ef4444;
    --color-accent: #2563eb;
    --color-accent-fill: #2563eb1f;
    --color-on-accent: #ffffff;
    --color-signal: #e11d48;
    --shadow-window-frost: 0 28px 70px -28px #1c1c2259;
    --shadow-window-smoke: 0 32px 76px -28px #00000099;
    --shadow-pop-frost: 0 18px 44px -14px #1e1e2c52;
    --shadow-pop-smoke: 0 22px 52px -14px #00000099;
    --shadow-card-frost: 0 12px 30px -18px #1e1e2c47;
    --shadow-card-smoke: 0 14px 34px -18px #00000080;
    --shadow-seg: 0 1px 2px #14141e1f;
    --shadow-seg-d: 0 1px 2px #00000066;
    --inset-shadow-edge-frost: inset 0 1px 0 #ffffffd9;
    --inset-shadow-edge-smoke: inset 0 1px 0 #ffffff24;
    --inset-shadow-lip-frost: inset 0 1px 0 #ffffffb3;
    --inset-shadow-lip-smoke: inset 0 1px 0 #ffffff1c;
    --animate-fade-up: fade-up 0.22s var(--ease-out-quint);
}
"#;

const WSS_MAIL_TOKENS: &[&str] = &[
    "-bottom-0.5",
    "-bottom-1",
    "-end-0.5",
    "-end-1",
    "-rotate-90",
    "-top-16",
    "-translate-x-1/2",
    "-translate-y-1",
    "-translate-y-1/2",
    "2xl:inset-6",
    "[&::-webkit-search-cancel-button]:hidden",
    "[&>*>strong]:font-semibold",
    "[&>*>strong]:text-ink",
    "[&>ol>li]:mb-1.5",
    "[&>ol>li]:ps-0.5",
    "[&>ol]:list-decimal",
    "[&>ol]:mb-[0.9em]",
    "[&>ol]:ps-5",
    "[&>p]:mb-[0.7em]",
    "[&>p]:mb-[0.9em]",
    "[&>p]:text-pretty",
    "[&>p_a]:decoration-hair",
    "[&>p_a]:text-ink",
    "[&>p_a]:underline",
    "[&>p_a]:underline-offset-[3px]",
    "[&>p_code]:bg-fill-3",
    "[&>p_code]:font-mono",
    "[&>p_code]:px-1.5",
    "[&>p_code]:py-px",
    "[&>p_code]:rounded-[5px]",
    "[&>p_code]:text-[0.86em]",
    "[&>p_code]:text-ink",
    "[&>ul>li]:mb-1.5",
    "[&>ul>li]:ps-0.5",
    "[&>ul]:list-disc",
    "[&>ul]:mb-[0.9em]",
    "[&>ul]:ps-5",
    "[--list-w:384px]",
    "[--pad:clamp(24px,3.4vw,56px)]",
    "[--pass:rgb(255_255_255/0.74)]",
    "[--side-w:216px]",
    "[scrollbar-color:var(--color-hair)_transparent]",
    "[scrollbar-width:thin]",
    "absolute",
    "active:scale-95",
    "active:scale-96",
    "active:scale-97",
    "after:absolute",
    "after:bg-transparent",
    "after:duration-150",
    "after:inset-y-0",
    "after:start-[4.5px]",
    "after:transition-colors",
    "after:w-px",
    "animate-fade-up",
    "antialiased",
    "aria-[current=page]:bg-fill-2",
    "aria-[current=page]:text-ink",
    "aria-checked:bg-accent/10",
    "aria-checked:bg-ink",
    "aria-checked:bg-raised",
    "aria-checked:inset-ring-0",
    "aria-checked:opacity-100",
    "aria-checked:shadow-seg",
    "aria-checked:text-ink",
    "aria-checked:text-snow",
    "aria-expanded:bg-fill-2",
    "aria-expanded:text-ink",
    "aria-pressed:[&_svg]:fill-current",
    "aria-pressed:bg-accent-fill",
    "aria-pressed:bg-fill-2",
    "aria-pressed:text-accent",
    "aria-pressed:text-ink",
    "aria-pressed:text-on-accent",
    "aria-selected:bg-fill-2",
    "aria-selected:bg-raised",
    "aria-selected:grow-[2.4]",
    "aria-selected:shadow-seg",
    "aria-selected:text-ink",
    "aspect-[16/10]",
    "backdrop-blur-[6px]",
    "backdrop-blur-frost",
    "backdrop-blur-md",
    "backdrop-blur-xl",
    "backdrop-saturate-150",
    "backdrop-saturate-165",
    "basis-0",
    "before:-mt-5",
    "before:absolute",
    "before:bg-ink-5/50",
    "before:border-dashed",
    "before:border-ink/20",
    "before:border-s-[1.5px]",
    "before:duration-150",
    "before:h-10",
    "before:inset-y-4",
    "before:opacity-0",
    "before:rounded-full",
    "before:start-0",
    "before:start-[3px]",
    "before:top-1/2",
    "before:transition-opacity",
    "before:w-1",
    "bg-(--pass)",
    "bg-(image:--grain)",
    "bg-(image:--img)",
    "bg-(image:--thumb)",
    "bg-[#0c0c10]/25",
    "bg-[#1c1c21]/90",
    "bg-[#1c1c21]/92",
    "bg-[#2b2b30]",
    "bg-accent-fill",
    "bg-accent/12",
    "bg-accent/15",
    "bg-card",
    "bg-center",
    "bg-cover",
    "bg-fill-2",
    "bg-fill-3",
    "bg-frost-pop",
    "bg-frost-shell",
    "bg-frost-side",
    "bg-frost-work",
    "bg-linear-to-b",
    "bg-meter-cool",
    "bg-meter-hot",
    "bg-meter-warm",
    "bg-raised",
    "bg-sheet",
    "bg-signal/10",
    "bg-transparent",
    "bg-white/12",
    "block",
    "border-0",
    "border-[1.5px]",
    "border-accent",
    "border-b",
    "border-dashed",
    "border-e",
    "border-hair",
    "border-ink/15",
    "border-t",
    "border-transparent",
    "bottom-2",
    "bottom-4",
    "bottom-[18px]",
    "bottom-[2px]",
    "col-span-2",
    "col-start-1",
    "col-start-2",
    "col-start-3",
    "cursor-col-resize",
    "cursor-default",
    "dark:[&>*>strong]:text-snow",
    "dark:[&>p_a]:text-snow",
    "dark:[&>p_code]:bg-fill-3d",
    "dark:[&>p_code]:text-snow",
    "dark:[--pass:rgb(255_255_255/0.06)]",
    "dark:[--pass:rgb(255_255_255/0.075)]",
    "dark:[scrollbar-color:var(--color-hair-d)_transparent]",
    "dark:aria-[current=page]:bg-fill-2d",
    "dark:aria-[current=page]:text-snow",
    "dark:aria-checked:bg-accent/15",
    "dark:aria-checked:bg-raised-d",
    "dark:aria-checked:bg-snow",
    "dark:aria-checked:shadow-seg-d",
    "dark:aria-checked:text-ink",
    "dark:aria-checked:text-snow",
    "dark:aria-expanded:bg-fill-2d",
    "dark:aria-expanded:text-snow",
    "dark:aria-pressed:bg-fill-2d",
    "dark:aria-pressed:text-snow",
    "dark:aria-selected:bg-fill-2d",
    "dark:aria-selected:bg-raised-d",
    "dark:aria-selected:shadow-seg-d",
    "dark:aria-selected:text-snow",
    "dark:backdrop-blur-smoke",
    "dark:backdrop-saturate-155",
    "dark:before:bg-snow-5/50",
    "dark:before:border-snow/20",
    "dark:bg-[#06060a]/45",
    "dark:bg-[#2c2d33]/90",
    "dark:bg-[#2c2d33]/95",
    "dark:bg-[#34353c]",
    "dark:bg-[#3a3b42]",
    "dark:bg-accent/15",
    "dark:bg-card-d",
    "dark:bg-fill-2d",
    "dark:bg-fill-3d",
    "dark:bg-raised-d",
    "dark:bg-sheet-d",
    "dark:bg-smoke-pop",
    "dark:bg-smoke-shell",
    "dark:bg-smoke-side",
    "dark:bg-smoke-work",
    "dark:border-hair-d",
    "dark:border-snow/15",
    "dark:data-drag:after:bg-snow-5",
    "dark:data-scrolled:border-hair-d",
    "dark:drop-shadow-[0_18px_28px_rgb(0_0_0/0.42)]",
    "dark:fill-[#2c2d33]",
    "dark:fill-snow",
    "dark:focus-visible:bg-fill-2d",
    "dark:focus-visible:text-snow",
    "dark:focus-within:bg-fill-2d",
    "dark:from-neutral-50",
    "dark:from-neutral-500",
    "dark:group-aria-[current=page]/nav:text-accent",
    "dark:group-aria-checked/sw:ring-snow",
    "dark:group-data-done/task:text-snow-4",
    "dark:group-data-open/composer:text-snow-3",
    "dark:group-data-read/row:text-snow-3",
    "dark:group-hover/fold:text-snow",
    "dark:group-hover/mi:text-snow",
    "dark:group-hover/nav:text-snow",
    "dark:hover:after:bg-snow-5/40",
    "dark:hover:bg-fill-1d",
    "dark:hover:bg-fill-2d",
    "dark:hover:brightness-110",
    "dark:hover:inset-ring-snow-4",
    "dark:hover:text-snow",
    "dark:inset-ring-snow-5/60",
    "dark:inset-shadow-edge-smoke",
    "dark:inset-shadow-lip-smoke",
    "dark:placeholder:text-snow-4",
    "dark:placeholder:text-snow-5",
    "dark:scheme-dark",
    "dark:shadow-[inset_0_-1px_0_var(--color-hair-d)]",
    "dark:shadow-card-smoke",
    "dark:shadow-pop-smoke",
    "dark:shadow-seg-d",
    "dark:shadow-window-smoke",
    "dark:text-amber-300",
    "dark:text-diff-add-ink-d",
    "dark:text-diff-del-ink-d",
    "dark:text-neutral-900",
    "dark:text-sky-300",
    "dark:text-snow",
    "dark:text-snow-2",
    "dark:text-snow-3",
    "dark:text-snow-4",
    "dark:to-neutral-300",
    "dark:to-neutral-700",
    "data-collapsed:[--side-w:56px]",
    "data-drag:after:bg-ink-5",
    "data-drag:before:opacity-100",
    "data-instant:transition-none",
    "data-on:opacity-100",
    "data-on:scale-100",
    "data-open:duration-200",
    "data-open:duration-300",
    "data-open:duration-[180ms]",
    "data-open:duration-[260ms]",
    "data-open:ease-drawer",
    "data-open:grid-rows-[auto_1fr]",
    "data-open:opacity-100",
    "data-open:scale-100",
    "data-open:transition-[opacity,scale,translate]",
    "data-open:transition-[opacity]",
    "data-open:translate-y-0",
    "data-open:visible",
    "data-past:opacity-60",
    "data-scrolled:border-hair",
    "data-show:block",
    "data-wall-fade:duration-700",
    "data-wall-fade:ease-out-quint",
    "data-wall-fade:transition-[--wp-accent,--wp-accent-fill,--wp-on-accent,--wp-signal]",
    "decoration-ink-5",
    "disabled:opacity-40",
    "disabled:pointer-events-none",
    "drop-shadow-[0_16px_24px_rgb(40_30_60/0.16)]",
    "duration-100",
    "duration-150",
    "duration-200",
    "duration-300",
    "duration-700",
    "ease-drawer",
    "ease-out-quint",
    "end-0",
    "end-2",
    "end-4",
    "end-[9px]",
    "fill-[#f4f4f2]",
    "fill-accent",
    "fill-accent-fill",
    "fill-accent/20",
    "fill-current",
    "fill-ink",
    "fill-meter-hot",
    "fill-neutral-900",
    "fill-none",
    "fill-on-accent",
    "fill-white",
    "fixed",
    "flex",
    "flex-1",
    "flex-col",
    "flex-none",
    "flex-wrap",
    "focus-visible:-outline-offset-[1.5px]",
    "focus-visible:after:bg-accent",
    "focus-visible:after:start-1",
    "focus-visible:after:w-0.5",
    "focus-visible:bg-fill-2",
    "focus-visible:inset-ring-[1.5px]",
    "focus-visible:inset-ring-accent",
    "focus-visible:outline-[1.5px]",
    "focus-visible:outline-accent",
    "focus-visible:outline-offset-2",
    "focus-visible:outline-snow",
    "focus-visible:rounded",
    "focus-visible:rounded-lg",
    "focus-visible:text-ink",
    "focus-visible:top-3",
    "focus-within:bg-raised",
    "focus-within:ring-[3px]",
    "focus-within:ring-accent/25",
    "focus:ring-[3px]",
    "focus:ring-accent/25",
    "font-bold",
    "font-medium",
    "font-mono",
    "font-sans",
    "font-semibold",
    "from-amber-200",
    "from-blue-400",
    "from-neutral-200",
    "from-neutral-600",
    "from-orange-300",
    "from-orange-600",
    "from-red-200",
    "from-red-400",
    "from-sky-200",
    "from-sky-400",
    "from-slate-400",
    "gap-0.5",
    "gap-1",
    "gap-1.5",
    "gap-2",
    "gap-2.5",
    "gap-3",
    "gap-4",
    "gap-5",
    "gap-px",
    "gap-x-2",
    "gap-x-3",
    "gap-x-4",
    "gap-x-5",
    "gap-x-7",
    "gap-y-0.5",
    "gap-y-1",
    "gap-y-1.5",
    "gap-y-2",
    "grid",
    "grid-cols-2",
    "grid-cols-3",
    "grid-cols-[1.4fr_1fr_1fr_1.1fr]",
    "grid-cols-[36px_minmax(0,1fr)_auto]",
    "grid-cols-[44px_20px_minmax(0,1fr)]",
    "grid-cols-[auto_1fr]",
    "grid-cols-[auto_minmax(0,1fr)_auto]",
    "grid-cols-[var(--list-w)_minmax(0,1fr)]",
    "grid-cols-[var(--side-w)_minmax(0,1fr)]",
    "grid-rows-[20px_22px]",
    "grid-rows-[auto_0fr]",
    "group-aria-[current=page]/nav:text-accent",
    "group-aria-checked/mi:opacity-100",
    "group-aria-checked/row:opacity-100",
    "group-aria-checked/row:scale-100",
    "group-aria-checked/sw:ring-[1.5px]",
    "group-aria-checked/sw:ring-ink",
    "group-aria-selected/tab:max-w-28",
    "group-aria-selected/tab:ms-1.5",
    "group-aria-selected/tab:opacity-100",
    "group-data-batch/list:pb-24",
    "group-data-done/task:line-through",
    "group-data-done/task:text-ink-4",
    "group-data-open/composer:cursor-default",
    "group-data-open/composer:opacity-0",
    "group-data-open/composer:text-ink-3",
    "group-data-open/scrim:scale-100",
    "group-data-read/row:font-normal",
    "group-data-read/row:opacity-75",
    "group-data-read/row:saturate-[.55]",
    "group-data-read/row:text-ink-3",
    "group-focus-visible/row:opacity-0",
    "group-focus-visible/row:opacity-100",
    "group-focus-visible/row:pointer-events-auto",
    "group-focus-visible/row:translate-x-0",
    "group-focus-within/search:opacity-0",
    "group-hover/att:opacity-100",
    "group-hover/att:scale-[1.025]",
    "group-hover/fold:text-ink",
    "group-hover/mi:text-ink",
    "group-hover/nav:text-ink",
    "group/att",
    "group/composer",
    "group/fold",
    "group/list",
    "group/mi",
    "group/nav",
    "group/row",
    "group/rs",
    "group/scrim",
    "group/search",
    "group/sw",
    "group/tab",
    "group/task",
    "h-1.5",
    "h-10",
    "h-11",
    "h-5",
    "h-6",
    "h-7",
    "h-8",
    "h-9",
    "h-[18px]",
    "h-[220px]",
    "h-[22px]",
    "h-[30px]",
    "h-[34px]",
    "h-[46px]",
    "h-[52px]",
    "h-full",
    "has-[kbd]:pe-1.5",
    "hidden",
    "hover:after:bg-ink-5/40",
    "hover:before:opacity-100",
    "hover:bg-fill-1",
    "hover:bg-fill-2",
    "hover:bg-white/10",
    "hover:brightness-95",
    "hover:inset-ring-ink-4",
    "hover:opacity-100",
    "hover:text-ink",
    "in-data-collapsed:flex-col",
    "in-data-collapsed:gap-2.5",
    "in-data-collapsed:grid-cols-1",
    "in-data-collapsed:h-auto",
    "in-data-collapsed:hidden",
    "in-data-collapsed:justify-center",
    "in-data-collapsed:mb-3",
    "in-data-collapsed:ms-0",
    "in-data-collapsed:not-first:before:bottom-full",
    "in-data-collapsed:not-first:before:h-0.5",
    "in-data-collapsed:not-first:before:inset-x-0",
    "in-data-collapsed:not-first:before:inset-y-auto",
    "in-data-collapsed:not-first:before:w-auto",
    "in-data-collapsed:ps-0",
    "in-data-collapsed:pt-1",
    "in-data-collapsed:px-0",
    "in-data-collapsed:px-1",
    "in-data-collapsed:px-1.5",
    "in-data-collapsed:sr-only",
    "in-data-lens:-outline-offset-1",
    "in-data-lens:flex",
    "in-data-lens:not-first:before:bg-accent/30",
    "in-data-lens:outline",
    "in-data-lens:outline-accent/60",
    "in-data-lens:outline-dashed",
    "inline-flex",
    "inline-grid",
    "inset-0",
    "inset-3",
    "inset-ring-[1.5px]",
    "inset-ring-ink-5/60",
    "inset-shadow-[0_1px_0_rgb(255_255_255/0.32)]",
    "inset-shadow-edge-frost",
    "inset-shadow-lip-frost",
    "inset-x-0",
    "inset-x-2",
    "inset-y-0",
    "inset-y-0.5",
    "invisible",
    "items-baseline",
    "items-center",
    "items-start",
    "justify-between",
    "justify-center",
    "leading-4",
    "leading-5",
    "leading-[1.35]",
    "leading-[1.55]",
    "leading-[1.58]",
    "leading-[1.62]",
    "leading-[1.75]",
    "leading-[18px]",
    "leading-none",
    "leading-normal",
    "leading-tight",
    "m-auto",
    "mask-[radial-gradient(circle_at_0_0,transparent_10px,#000_10.5px),radial-gradient(circle_at_0_100%,transparent_10px,#000_10.5px)]",
    "mask-[radial-gradient(circle_at_100%_0,transparent_10px,#000_10.5px),radial-gradient(circle_at_100%_100%,transparent_10px,#000_10.5px)]",
    "mask-intersect",
    "max-h-[calc(100vh-64px)]",
    "max-w-0",
    "max-w-[260px]",
    "max-w-[34ch]",
    "max-w-[620px]",
    "max-w-[66ch]",
    "max-w-[820px]",
    "max-w-[calc(720px+2*var(--pad))]",
    "max-w-[min(480px,calc(100%-32px))]",
    "max-w-full",
    "mb-1",
    "mb-1.5",
    "mb-2.5",
    "mb-3",
    "mb-3.5",
    "mb-5.5",
    "mb-6",
    "mb-7",
    "mb-9",
    "min-h-0",
    "min-h-14",
    "min-h-28",
    "min-h-[140px]",
    "min-h-[42px]",
    "min-w-0",
    "min-w-3",
    "min-w-5",
    "min-w-6",
    "min-w-[18px]",
    "min-w-[232px]",
    "min-w-fit",
    "motion-reduce:scale-100",
    "motion-reduce:transition-none",
    "motion-reduce:translate-y-0",
    "ms-1",
    "ms-auto",
    "mt-0.5",
    "mt-1",
    "mt-1.5",
    "mt-2",
    "mt-2.5",
    "mt-3",
    "mt-3.5",
    "mt-4",
    "mt-5",
    "mt-6",
    "mt-[22vh]",
    "mt-auto",
    "mx-auto",
    "not-first:before:absolute",
    "not-first:before:bottom-full",
    "not-first:before:end-full",
    "not-first:before:h-0.5",
    "not-first:before:inset-x-0",
    "not-first:before:inset-y-0",
    "not-first:before:w-0.5",
    "not-first:before:w-2",
    "not-first:before:w-3",
    "opacity-0",
    "opacity-70",
    "origin-(--menu-origin)",
    "origin-bottom-right",
    "outline-none",
    "overflow-auto",
    "overflow-hidden",
    "overflow-x-auto",
    "overscroll-contain",
    "p-0.5",
    "p-1",
    "p-1.5",
    "p-3",
    "p-4",
    "p-5",
    "pb-1",
    "pb-12",
    "pb-14",
    "pb-2",
    "pb-3",
    "pb-3.5",
    "pb-4",
    "pb-5",
    "pb-5.5",
    "pe-1.5",
    "pe-10",
    "pe-2",
    "pe-2.5",
    "pe-3",
    "pe-3.5",
    "pe-4",
    "pe-5",
    "pe-[9px]",
    "place-items-center",
    "placeholder:text-ink-4",
    "placeholder:text-ink-5",
    "pointer-events-auto",
    "pointer-events-none",
    "pointer-fine:group-hover/row:opacity-0",
    "pointer-fine:group-hover/row:opacity-100",
    "pointer-fine:group-hover/row:pointer-events-auto",
    "pointer-fine:group-hover/row:translate-x-0",
    "pointer-fine:hover:scale-[1.06]",
    "ps-1.5",
    "ps-10",
    "ps-2",
    "ps-2.5",
    "ps-3",
    "ps-3.5",
    "ps-4",
    "ps-[30px]",
    "ps-[35px]",
    "ps-[78px]",
    "ps-[7px]",
    "ps-[9px]",
    "pt-0.5",
    "pt-1.5",
    "pt-10",
    "pt-2",
    "pt-3",
    "pt-3.5",
    "pt-4",
    "pt-5",
    "px-(--pad)",
    "px-1.5",
    "px-2",
    "px-2.5",
    "px-3",
    "px-3.5",
    "px-4",
    "px-5",
    "px-6",
    "px-[5px]",
    "py-0.5",
    "py-1.5",
    "py-12",
    "py-2",
    "py-2.5",
    "py-3",
    "py-3.5",
    "py-[5px]",
    "relative",
    "resize-none",
    "rotate-45",
    "rounded-2xl",
    "rounded-3xl",
    "rounded-[10px]",
    "rounded-[11px]",
    "rounded-[14px]",
    "rounded-[5px]",
    "rounded-[7px]",
    "rounded-[inherit]",
    "rounded-e-2xl",
    "rounded-full",
    "rounded-lg",
    "rounded-md",
    "rounded-s-2xl",
    "rounded-t-xl",
    "rounded-window",
    "rounded-xl",
    "row-span-2",
    "row-start-1",
    "row-start-2",
    "scale-0",
    "scale-75",
    "scale-97",
    "scale-98",
    "scale-[.98]",
    "scale-[0.985]",
    "scheme-light",
    "select-none",
    "self-start",
    "shadow-[0_0_0_1px_rgb(0_0_0/0.1)]",
    "shadow-[0_12px_32px_-12px_rgb(10_10_12/0.45)]",
    "shadow-[0_1px_1.5px_rgb(0_0_0/0.16),0_6px_14px_-8px_rgb(0_0_0/0.42)]",
    "shadow-[0_1px_2px_rgb(0_0_0/0.25)]",
    "shadow-[inset_0_-1px_0_var(--color-hair)]",
    "shadow-card-frost",
    "shadow-pop-frost",
    "shadow-seg",
    "shadow-window-frost",
    "size-10",
    "size-3.5",
    "size-4",
    "size-5",
    "size-6",
    "size-7",
    "size-8",
    "size-9",
    "size-[18px]",
    "size-[22px]",
    "size-[9px]",
    "size-full",
    "sr-only",
    "start-(--s)",
    "start-0",
    "start-0.5",
    "start-1/2",
    "start-3",
    "start-[11px]",
    "start-[calc(var(--list-w)-5px)]",
    "stroke-[1.65]",
    "stroke-[1.75]",
    "stroke-[2.2]",
    "stroke-[2.4]",
    "stroke-current",
    "stroke-meter-hot",
    "stroke-none",
    "tabular-nums",
    "text-[10px]",
    "text-[11.5px]",
    "text-[11px]",
    "text-[12.5px]",
    "text-[12px]",
    "text-[14px]",
    "text-[15px]",
    "text-[16px]",
    "text-[17px]",
    "text-[19px]",
    "text-[24px]",
    "text-[26px]",
    "text-[28px]",
    "text-[30px]",
    "text-[8px]",
    "text-accent",
    "text-amber-600",
    "text-amber-700",
    "text-amber-950",
    "text-balance",
    "text-base",
    "text-center",
    "text-diff-add-ink",
    "text-diff-del-ink",
    "text-end",
    "text-iata",
    "text-ink",
    "text-ink-2",
    "text-ink-3",
    "text-ink-4",
    "text-meta",
    "text-on-accent",
    "text-signal",
    "text-sky-700",
    "text-sm",
    "text-snow",
    "text-start",
    "text-title",
    "text-transparent",
    "text-white",
    "to-amber-400",
    "to-blue-600",
    "to-neutral-400",
    "to-neutral-900",
    "to-red-300",
    "to-red-400",
    "to-red-600",
    "to-red-800",
    "to-sky-400",
    "to-sky-600",
    "to-slate-600",
    "top-1/2",
    "top-1/4",
    "touch-none",
    "tracking-[-0.012em]",
    "tracking-[-0.014em]",
    "tracking-[-0.01em]",
    "tracking-[-0.02em]",
    "tracking-[-0.03em]",
    "tracking-[0.08em]",
    "tracking-body",
    "tracking-normal",
    "tracking-title",
    "tracking-ui",
    "transition",
    "transition-[background-color,box-shadow]",
    "transition-[flex-grow,background-color,color,box-shadow]",
    "transition-[grid-template-columns]",
    "transition-[grid-template-rows]",
    "transition-[max-width,opacity,margin]",
    "transition-[opacity,scale,translate,visibility]",
    "transition-[opacity,translate]",
    "transition-[opacity,visibility]",
    "transition-[scale,opacity,filter]",
    "transition-[scale,opacity]",
    "transition-[scale]",
    "transition-[translate,opacity]",
    "transition-colors",
    "transition-opacity",
    "transition-transform",
    "translate-x-1",
    "translate-x-[calc(var(--rsvp-i)*(100%+2px))]",
    "translate-y-0.5",
    "translate-y-2",
    "translate-y-3",
    "translate-y-3.5",
    "truncate",
    "uppercase",
    "w-(--add)",
    "w-(--p)",
    "w-(--w)",
    "w-14",
    "w-16",
    "w-2.5",
    "w-20",
    "w-40",
    "w-9",
    "w-[140px]",
    "w-[30px]",
    "w-[34px]",
    "w-[52px]",
    "w-[84px]",
    "w-[calc((100%-8px)/3)]",
    "w-[min(560px,calc(100%-32px))]",
    "w-[min(560px,calc(100vw-32px))]",
    "w-[min(880px,calc(100vw-96px))]",
    "w-full",
    "whitespace-nowrap",
    "whitespace-pre",
    "xl:inset-4",
    "z-10",
    "z-20",
    "z-30",
    "z-40",
    "z-50",
    "z-[1]",
    "z-[60]",
    "z-[70]",
];

#[test]
fn all_wss_mail_html_tokens_parse_with_theme() {
    let theme = IssTheme::from_css_vars(WSS_MAIL_THEME_CSS);
    let mut failed: Vec<&str> = Vec::new();
    for &tok in WSS_MAIL_TOKENS {
        if parse_classes_with_theme(tok, &theme).is_err() {
            failed.push(tok);
        }
    }
    assert!(
        failed.is_empty(),
        "{}/{} WSS Mail tokens failed to parse: {:?}",
        failed.len(),
        WSS_MAIL_TOKENS.len(),
        failed
    );
}

#[test]
fn unknown_tokens_still_fail_without_theme_registration() {
    let theme = IssTheme::from_css_vars(WSS_MAIL_THEME_CSS);
    assert!(parse_classes("bg-banana-500").is_err());
    assert!(parse_classes_with_theme("bg-banana-500", &theme).is_err());
    assert!(parse_classes("bg-frost-shell").is_err());
    assert!(parse_classes_with_theme("bg-frost-shell", &theme).is_ok());
    assert!(parse_classes("w-[calc(100%*2px)]").is_err());
    assert!(parse_classes("w-[calc(100%/0)]").is_err());
}

#[test]
fn seam2_missing_var_targets_and_viewport_calc_evaluation() {
    use iss_core::{
        BgCoord, GridTrack, IssLength, IssOffset, ViewportResolveCtx,
    };

    let theme = IssTheme::from_css_vars(WSS_MAIL_THEME_CSS)
        .var("--grain", "linear-gradient(180deg, #fff, #000)")
        .var("--menu-origin", "top right")
        .var("--pad", "clamp(24px, 3.4vw, 56px)")
        .var("--list-w", "384px")
        .var("--side-w", "216px")
        .var("--rsvp-i", "2");

    // 1. bg-(image:--*), backdrop-blur-(--*), inset-shadow-(--*), start-(--*), origin-(--*)
    let s = parse_classes_with_theme(
        "bg-(image:--grain) backdrop-blur-(--blur-frost) inset-shadow-(--inset-shadow-edge-frost) start-(--list-w) origin-(--menu-origin) shadow-[inset_0_-1px_0_var(--color-hair)] dark:shadow-[inset_0_-1px_0_var(--color-hair-d)]",
        &theme,
    )
    .expect("new var targets must parse");

    let light_vp = ViewportResolveCtx {
        width: 1280.0,
        height: 800.0,
        is_dark: false,
        ..ViewportResolveCtx::default()
    };
    let light_res = s.as_style_ref().resolve_theme_and_viewport(&[&theme], &light_vp);
    let lr = light_res.as_style_ref();
    let lc = light_res.compute_default();
    assert!(!lc.surface.background_layers.is_empty());
    let lc_ef = lc.effects.as_ref().expect("effects");
    assert!(lc_ef
        .backdrop_filters
        .iter()
        .any(|op| matches!(op, iss_core::values::FilterOp::Blur(v) if (*v - 26.0).abs() < 1e-3)));
    assert!(lc.surface.box_shadows.iter().any(|sh| sh.inset));
    assert_eq!(lr.pos_left(), Some(IssOffset::Px(384.0)));
    assert_eq!(lc_ef.transform_origin[0], iss_core::values::ResolvedLength::Percent(100.0));
    assert_eq!(lc_ef.transform_origin[1], iss_core::values::ResolvedLength::Percent(0.0));

    let dark_vp = ViewportResolveCtx {
        width: 1280.0,
        height: 800.0,
        is_dark: true,
        ..ViewportResolveCtx::default()
    };
    let dark_res = s.as_style_ref().resolve_theme_and_viewport(&[&theme], &dark_vp);
    let dc = dark_res.compute_default();
    assert_ne!(
        lc.surface.box_shadows,
        dc.surface.box_shadows,
        "dark:shadow-[inset_0_-1px_0_var(--color-hair-d)] must flip inset shadow color"
    );

    // 2. Deferred calc(... var(--*)) and viewport math across 1280x800 vs 400x600
    let calc_s = parse_classes_with_theme(
        "max-w-[calc(720px+2*var(--pad))] start-[calc(var(--list-w)-5px)] translate-x-[calc(var(--rsvp-i)*(100%+2px))] grid-cols-[var(--side-w)_minmax(0,1fr)] w-[min(560px,calc(100vw-32px))] max-h-[calc(100vh-64px)] mt-[22vh]",
        &theme,
    )
    .expect("deferred calc/viewport expressions must parse");

    let wide = calc_s.as_style_ref().resolve_theme_and_viewport(&[&theme], &light_vp);
    let wr = wide.as_style_ref();
    // At 1280px: 3.4vw = 43.52px -> 720 + 2 * 43.52 = 807.04px
    match wr.max_width() {
        Some(IssLength::Px(px)) => assert!((px - 807.04).abs() < 0.2, "got {px}"),
        other => panic!("expected Px max-width, got {other:?}"),
    }
    assert_eq!(wr.pos_left(), Some(IssOffset::Px(379.0)));
    assert_eq!(wr.width(), Some(IssLength::Px(560.0)));
    assert_eq!(wr.max_height(), Some(IssLength::Px(736.0)));
    assert!((wr.resolved_margin()[0] - 176.0).abs() < 0.1);
    let cols = wr.grid_template_columns().expect("grid-cols resolved");
    assert_eq!(cols.track_at(0), Some(GridTrack::Px(216.0)));

    let narrow_vp = ViewportResolveCtx {
        width: 400.0,
        height: 600.0,
        is_dark: false,
        ..ViewportResolveCtx::default()
    };
    let narrow = calc_s.as_style_ref().resolve_theme_and_viewport(&[&theme], &narrow_vp);
    let nr = narrow.as_style_ref();
    // At 400px: 3.4vw = 13.6px clamped to 24px -> 720 + 48 = 768px; min(560, 400-32) = 368px
    match nr.max_width() {
        Some(IssLength::Px(px)) => assert!((px - 768.0).abs() < 0.2, "got {px}"),
        other => panic!("expected Px max-width, got {other:?}"),
    }
    assert_eq!(nr.width(), Some(IssLength::Px(368.0)));
    assert_eq!(nr.max_height(), Some(IssLength::Px(536.0)));
    assert!((nr.resolved_margin()[0] - 132.0).abs() < 0.1);
}

#[test]
fn seam3_pointer_media_arbitrary_props_and_arbitrary_variants() {
    use iss_core::{
        GridTrack, IssPointerKind, ScrollbarWidth, SelectorEvalContext,
    };

    // 1. pointer-* and any-pointer-* media variants default to Fine on desktop
    let ptr = parse_classes(
        "pointer-fine:opacity-100 pointer-coarse:opacity-50 pointer-none:opacity-25 any-pointer-fine:z-10 any-pointer-coarse:z-20",
    )
    .expect("pointer-* variants must parse");

    let fine_res = ptr.resolve_with_selector_ctx(&SelectorEvalContext::default());
    assert_eq!(fine_res.as_style_ref().opacity(), Some(1.0));
    assert_eq!(fine_res.as_style_ref().z_index(), Some(iss_core::ZIndex::Value(10)));

    let coarse_ctx = SelectorEvalContext {
        pointer: IssPointerKind::Coarse,
        any_pointer: IssPointerKind::Coarse,
        ..SelectorEvalContext::default()
    };
    let coarse_res = ptr.resolve_with_selector_ctx(&coarse_ctx);
    assert_eq!(coarse_res.as_style_ref().opacity(), Some(0.5));
    assert_eq!(coarse_res.as_style_ref().z_index(), Some(iss_core::ZIndex::Value(20)));

    // 2. Scoped custom property declaration `[--side-w:216px]` + conditional override + same-node consumer
    let layout = parse_classes(
        "[--side-w:216px] [--color-hair:#14141a44] data-collapsed:[--side-w:56px] grid-cols-[var(--side-w)_minmax(0,1fr)] [scrollbar-width:thin] [scrollbar-color:var(--color-hair)_transparent]",
    )
    .expect("arbitrary CSS properties must parse");

    let expanded = layout.resolve_with_selector_ctx(&SelectorEvalContext::default());
    assert_eq!(
        expanded
            .as_style_ref()
            .grid_template_columns()
            .and_then(|g| g.track_at(0)),
        Some(GridTrack::Px(216.0))
    );
    assert_eq!(expanded.as_style_ref().scrollbar_width(), Some(ScrollbarWidth::Thin));
    assert_eq!(
        expanded.compute_default().interaction.scrollbar_color,
        iss_core::values::ResolvedScrollbarColors::Custom {
            thumb: iss_core::IssColor::rgba(0x14, 0x14, 0x1a, 0x44),
            track: iss_core::IssColor::TRANSPARENT,
        }
    );
    assert!(expanded.has_scoped_tokens());

    let mix_sb = parse_classes("[scrollbar-color:color-mix(in_srgb,#14141a_30%,transparent)_transparent]")
        .expect("complex scrollbar-color must parse");
    assert!(matches!(
        mix_sb.compute_default().interaction.scrollbar_color,
        iss_core::values::ResolvedScrollbarColors::Custom { .. }
    ));

    let collapsed = layout.resolve_with_selector_ctx(
        &SelectorEvalContext::default().with_data_flag("collapsed"),
    );
    assert_eq!(
        collapsed
            .as_style_ref()
            .grid_template_columns()
            .and_then(|g| g.track_at(0)),
        Some(GridTrack::Px(56.0))
    );

    // 3. Arbitrary selector variants `[&...]` parse into conditional rules
    let arb = parse_classes(
        "[&>p]:mb-[0.9em] aria-pressed:[&_svg]:fill-current [&::-webkit-search-cancel-button]:hidden",
    )
    .expect("arbitrary selector variants must parse");
    assert!(arb.rule_count() >= 3);
}
