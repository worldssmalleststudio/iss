// Content for the home page. Every class string here is checked against the real ISS
// parser (iss_core::parse_classes), the preview mapping and the typed builder by
// scripts/verify-landing-snippets.mjs.

/* ---------------- Moment 1: the class toggle bar ---------------- */

export interface HeroToggle {
  tw: string;
  /** Pill colour by kind: sky for layout and size, peach for colour, butter for effects. */
  tone: 'a1' | 'a2' | 'a3';
}

/** The card's class string, in order. Toggles can turn a class off; the rest stays. */
export const heroOrder = ['w-full', 'p-5', 'rounded-3xl', 'bg-white/75', 'backdrop-blur-xl', 'shadow-xl', 'scale-105', 'text-zinc-950'];

export const heroToggles: HeroToggle[] = [
  { tw: 'p-5', tone: 'a1' },
  { tw: 'rounded-3xl', tone: 'a1' },
  { tw: 'bg-white/75', tone: 'a2' },
  { tw: 'backdrop-blur-xl', tone: 'a3' },
  { tw: 'shadow-xl', tone: 'a3' },
  { tw: 'scale-105', tone: 'a1' },
];

export interface BentoSnippet {
  id: string;
  label: string;
  widget: string;
  tw: string;
}

/** Real tw!() strings powering the 12 hero bento components (all checked by verify-landing-snippets). */
export const bentoSnippets: BentoSnippet[] = [
  { id: 'player', label: 'Glass media player', widget: 'container(player)', tw: 'w-full p-5 rounded-3xl bg-white/75 backdrop-blur-xl shadow-xl text-zinc-950' },
  { id: 'quick', label: 'Linux quick settings', widget: 'container(quick_tiles)', tw: 'p-5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-zinc-950/10 shadow-md' },
  { id: 'switches', label: 'Preference switches', widget: 'column![switches]', tw: 'flex flex-col gap-3 p-5 rounded-2xl bg-(--color-card)/80 border border-zinc-950/10 shadow-sm' },
  { id: 'buttons', label: 'Buttons & badges', widget: 'row![actions]', tw: 'flex flex-wrap items-center gap-2 p-5 rounded-2xl bg-(--color-card)/80 border border-zinc-950/10' },
  { id: 'inbox', label: 'Junco mail inbox', widget: 'column![threads]', tw: 'flex flex-col gap-2 p-5 rounded-2xl bg-(--color-card)/85 backdrop-blur-xl border border-zinc-950/10 shadow-md' },
  { id: 'palette', label: 'Command palette', widget: 'container(palette)', tw: 'p-4 rounded-2xl bg-(--color-card)/90 backdrop-blur-xl border border-zinc-950/10 shadow-lg' },
  { id: 'workspace', label: 'Create crate form', widget: 'column![form]', tw: 'flex flex-col gap-4 p-5 rounded-2xl bg-(--color-card)/85 border border-zinc-950/10 shadow-md' },
  { id: 'checklist', label: 'Release checklist', widget: 'column![tasks]', tw: 'flex flex-col gap-3 p-5 rounded-2xl bg-(--color-card)/80 border border-zinc-950/10 shadow-sm' },
  { id: 'metrics', label: 'Frame budget telemetry', widget: 'container(metrics)', tw: 'p-5 rounded-2xl bg-(--color-card)/85 border border-zinc-950/10 shadow-md' },
  { id: 'calendar', label: 'Schedule calendar', widget: 'container(calendar)', tw: 'p-5 rounded-2xl bg-(--color-card)/85 border border-zinc-950/10 shadow-md' },
  { id: 'members', label: 'Workspace members', widget: 'column![members]', tw: 'flex flex-col gap-3 p-5 rounded-2xl bg-(--color-card)/80 border border-zinc-950/10 shadow-sm' },
  { id: 'surface', label: 'Toast & surface tuner', widget: 'container(tuner)', tw: 'p-5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-zinc-950/10 shadow-md' },
];

const toggleable = new Set(heroToggles.map((t) => t.tw));

/** Each class of the card in order, and whether a visitor can turn it off. */
export const heroTokens = heroOrder.map((tw) => ({ tw, toggle: toggleable.has(tw), tone: heroToggles.find((t) => t.tw === tw)?.tone }));

export const heroClasses = (off: Set<string> = new Set()) => heroOrder.filter((t) => !off.has(t)).join(' ');

/* ---------------- Moment 2: raw Iced versus ISS ---------------- */

export interface XrayTarget {
  id: string;
  /** The Iced widget call this string styles, shown on the x-ray tag. */
  widget: string;
  tw: string;
}

// One widget tree, styled once per widget. The curtain draws the same tree twice:
// stock Iced styles on the left, these strings on the right.
export const xray: XrayTarget[] = [
  { id: 'window', widget: 'column![..]', tw: 'w-[600px] p-2 rounded-3xl bg-white/60 backdrop-blur-xl border border-white/70 shadow-2xl' },
  { id: 'head', widget: 'row![..]', tw: 'flex items-center justify-between px-4 pt-3 pb-4' },
  { id: 'title', widget: 'text("Releases")', tw: 'text-xl font-semibold text-zinc-950' },
  { id: 'pill', widget: 'container(text("3 ready"))', tw: 'px-3 py-1 rounded-full bg-[#F7D37A] text-sm font-semibold text-zinc-950' },
  { id: 'card', widget: 'container(crates)', tw: 'p-5 rounded-2xl bg-white shadow-sm' },
  { id: 'row', widget: 'row![name, size]', tw: 'flex items-center justify-between py-3 border-b border-zinc-100' },
  { id: 'meta', widget: 'text(size)', tw: 'text-sm text-zinc-500' },
  { id: 'actions', widget: 'row![cancel, publish]', tw: 'flex justify-end gap-2 pt-5' },
  { id: 'cancel', widget: 'button("Cancel")', tw: 'px-4 py-2 rounded-xl text-sm font-semibold text-zinc-600 hover:bg-zinc-100' },
  { id: 'publish', widget: 'button("Publish")', tw: 'px-5 py-2 rounded-xl bg-zinc-950 text-white text-sm font-semibold shadow-md hover:bg-zinc-800 active:scale-95' },
];

export const crates = [
  { name: 'iss', size: '0.2.0' },
  { name: 'iss-core', size: '0.2.0' },
  { name: 'iss-macros', size: '0.2.0' },
];

// What the right half costs in plain Iced: style closures for the pill, the card and the
// publish button. The count on the page is read from this string.
export const rawIcedCode = `use iced::widget::{button, container, text};
use iced::{border, Background, Color, Shadow, Theme, Vector};

let pill = container(text("3 ready").size(14))
    .padding([4, 12])
    .style(|_: &Theme| container::Style {
        background: Some(Color::from_rgb8(0xF7, 0xD3, 0x7A).into()),
        border: border::rounded(999),
        ..container::Style::default()
    });

let card = container(crates)
    .padding(20)
    .style(|_: &Theme| container::Style {
        background: Some(Color::WHITE.into()),
        border: border::rounded(16),
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.1),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        },
        ..container::Style::default()
    });

let publish = button(text("Publish").size(14))
    .padding([8, 20])
    .style(|_: &Theme, status| {
        let bg = match status {
            button::Status::Hovered => Color::from_rgb8(0x27, 0x27, 0x2A),
            _ => Color::from_rgb8(0x09, 0x09, 0x0B),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::WHITE,
            border: border::rounded(12),
            ..button::Style::default()
        }
    });
// The glass panel has no stock equivalent: container::Style has no backdrop blur.`;

export const rawIcedLines = rawIcedCode.split('\n').length;

/* ---------------- Moment 3: looks and the tw! sandbox ---------------- */

export type LookId = 'cream' | 'roki' | 'carbon' | 'porcelain' | 'paper';

export interface Look {
  id: LookId;
  name: string;
  scheme: 'light' | 'dark';
  /** The tokens the sandbox widget reads through bg-(--color-card) and friends. */
  tokens: { card: string; ink: string; brand: string; onBrand: string };
  /** Swatch dots on the theme pill: ground, ink, accent. */
  swatch: [string, string, string];
  /** Browser chrome color. */
  ground: string;
}

export const looks: Look[] = [
  {
    id: 'cream',
    name: 'Daylight Glass',
    scheme: 'light',
    tokens: { card: '#FFFFFF', ink: '#111622', brand: '#1E78B8', onBrand: '#FFFFFF' },
    swatch: ['#F6F9FC', '#1E78B8', '#111622'],
    ground: '#F6F9FC',
  },
  {
    id: 'roki',
    name: 'Roki Midnight',
    scheme: 'dark',
    tokens: { card: '#141926', ink: '#F0F3F9', brand: '#C46C88', onBrand: '#FFF5F8' },
    swatch: ['#0B0E16', '#C46C88', '#F0F3F9'],
    ground: '#0B0E16',
  },
  {
    id: 'carbon',
    name: 'WSS Carbon',
    scheme: 'dark',
    tokens: { card: '#18181B', ink: '#F4F4F6', brand: '#F5E027', onBrand: '#111113' },
    swatch: ['#111113', '#F5E027', '#F4F4F6'],
    ground: '#111113',
  },
  {
    id: 'porcelain',
    name: 'Porcelain',
    scheme: 'light',
    tokens: { card: '#FFFFFF', ink: '#141926', brand: '#141926', onBrand: '#FFFFFF' },
    swatch: ['#FFFFFF', '#141926', '#C5D8EB'],
    ground: '#FFFFFF',
  },
  {
    id: 'paper',
    name: 'Archival Paper',
    scheme: 'light',
    tokens: { card: '#FCFBF8', ink: '#1E1B18', brand: '#B86B14', onBrand: '#FFF9F2' },
    swatch: ['#F4F2EC', '#B86B14', '#1E1B18'],
    ground: '#F4F2EC',
  },
];

/** The @theme block for a look, as theme!() takes it. */
export function themeBlock(look: Look): string {
  const t = look.tokens;
  return [
    `theme!(r#"@theme {`,
    `    --color-card: ${t.card};`,
    `    --color-ink: ${t.ink};`,
    `    --color-brand: ${t.brand};`,
    `    --color-on-brand: ${t.onBrand};`,
    `}"#)`,
  ].join('\n');
}

/** The sandbox starts from this string; visitors edit it. */
export const sandboxStart = 'w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl text-(--color-ink) shadow-xl';

/** Fixed classes inside the sandbox widget, themed through the same tokens. */
export const sandboxAccept = 'px-4 py-2 rounded-xl bg-(--color-brand) text-(--color-on-brand) text-sm font-semibold';

export interface Preset {
  tw: string;
  /** Present on typos: the exact text of iss_core's ParseError::diagnostic(). */
  message?: string;
  /** The replacement the diagnostic suggests, offered as a one-click fix. */
  fix?: string;
}

export const presets: Preset[] = [
  { tw: 'rounded-none' },
  { tw: 'p-10' },
  { tw: 'rotate-2' },
  { tw: 'shadow-none' },
  { tw: 'scale-110' },
  { tw: 'border-4' },
  { tw: 'backdrop-blur-none' },
  { tw: 'roundd-xl', message: "tw! error: unknown Tailwind class 'roundd-xl' (did you mean 'rounded-xl'?)", fix: 'rounded-xl' },
  { tw: 'bg-znc-900', message: "tw! error: unknown Tailwind class 'bg-znc-900' (did you mean 'bg-zinc-900'?)", fix: 'bg-zinc-900' },
  { tw: 'blur-mega', message: "tw! error: unknown Tailwind class 'blur-mega' (hint: check Tailwind CSS v4 utility spelling or use arbitrary syntax like 'prop-[value]')" },
  { tw: 'hovr:scale-105', message: "tw! error: unknown Tailwind class 'hovr:scale-105' (did you mean 'hover:scale-105'?)", fix: 'hover:scale-105' },
];

/* ---------------- Moment 4: proof ---------------- */

export interface Stat {
  value: string;
  /** Small text set before the value on the same baseline, e.g. "Iced". */
  lead?: string;
  /** Small unit after the value on the same baseline, e.g. "%". */
  unit?: string;
  label: string;
}

// Figures from the project README (Benchmarks and parity) and its no-unsafe note.
export const stats: Stat[] = [
  { value: '184', label: 'of 184 Tailwind CSS v4 utility pages covered' },
  { value: '98.92', unit: '%', label: 'mean pixel match with headless Chromium, over 63 runs' },
  { value: '0', label: 'lines of unsafe Rust in the workspace' },
  { value: '0.14', lead: 'Iced', label: 'supported by ISS 0.2, MIT licensed' },
];

/** Every class string on the page, for the verifier. */
export function allClassStrings(): Map<string, string> {
  const out = new Map<string, string>();
  out.set(heroClasses(), 'hero card (all stickers on)');
  // Every on and off combination of the six toggles.
  for (let mask = 1; mask < 1 << heroToggles.length; mask++) {
    const off = new Set(heroToggles.filter((_, i) => mask & (1 << i)).map((t) => t.tw));
    out.set(heroClasses(off), `hero card without ${[...off].join(', ')}`);
  }
  for (const b of bentoSnippets) out.set(b.tw, `hero bento ${b.id}`);
  for (const x of xray) out.set(x.tw, `compare ${x.id}`);
  out.set(sandboxStart, 'sandbox start');
  out.set(sandboxAccept, 'sandbox accept button');
  for (const p of presets) if (!p.message) out.set(`${sandboxStart} ${p.tw}`, `sandbox preset ${p.tw}`);
  for (const p of presets) if (p.fix) out.set(p.fix, `sandbox fix for ${p.tw}`);
  return out;
}
