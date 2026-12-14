// Content for the home page. Every class string here is checked against the real ISS
// parser (iss_core::parse_classes) and the preview mapping by scripts/verify-landing-snippets.mjs.

/* ---------------- Hero playground ---------------- */

export interface HeroToken {
  tw: string;
  /** Always on: shown in the snippet, not offered as a chip. */
  locked?: boolean;
}

export const heroTokens: HeroToken[] = [
  { tw: 'w-[340px]', locked: true },
  { tw: 'p-6' },
  { tw: 'rounded-2xl' },
  { tw: 'bg-white/70' },
  { tw: 'dark:bg-zinc-900/70' },
  { tw: 'backdrop-blur-xl' },
  { tw: 'border' },
  { tw: 'border-zinc-950/10', locked: true },
  { tw: 'dark:border-white/10', locked: true },
  { tw: 'shadow-lg' },
  { tw: 'hover:scale-[1.02]' },
  { tw: 'text-zinc-950', locked: true },
  { tw: 'dark:text-zinc-50', locked: true },
];

export const heroClasses = (on: Set<string> | null = null) =>
  heroTokens
    .filter((t) => t.locked || !on || on.has(t.tw))
    .map((t) => t.tw)
    .join(' ');

/* ---------------- Before and after ---------------- */

export const beforeCode = `use iced::widget::container;
use iced::{Background, Border, Color, Shadow, Theme, Vector};

let card = container(body)
    .padding(24)
    .style(|theme: &Theme| {
        let dark = theme.extended_palette().is_dark;
        container::Style {
            text_color: Some(if dark {
                Color::from_rgb8(0xfa, 0xfa, 0xfa)
            } else {
                Color::from_rgb8(0x09, 0x09, 0x0b)
            }),
            background: Some(Background::Color(if dark {
                Color::from_rgb8(0x18, 0x18, 0x1b)
            } else {
                Color::WHITE
            })),
            border: Border {
                color: if dark {
                    Color::from_rgba8(255, 255, 255, 0.1)
                } else {
                    Color::from_rgb8(0xe4, 0xe4, 0xe7)
                },
                width: 1.0,
                radius: 16.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.1),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 15.0,
            },
            ..container::Style::default()
        }
    });`;

export const afterClasses =
  'p-6 rounded-2xl border border-zinc-200 bg-white text-zinc-950 shadow-lg dark:bg-zinc-900 dark:border-white/10 dark:text-zinc-50';

export const afterCode = `use iss::{tw, TwExt};

let card = container(body).tw(tw!(
    "${afterClasses}"
));`;

/* ---------------- Utility explorer ---------------- */

export interface ExplorerOption {
  tw: string;
  /** Short label when the class fragment is long; defaults to the fragment. */
  label?: string;
  /** Overrides the tab's builder call, e.g. grid_tw for grid layouts. */
  call?: string;
}

export interface ExplorerGroup {
  name: string;
  /** one: pick exactly one option. toggle: options[0] switches on and off. */
  kind: 'one' | 'toggle';
  options: ExplorerOption[];
  /** Index picked at load (for toggle: 1 means on). */
  initial: number;
}

export interface ExplorerTab {
  id: 'layout' | 'spacing' | 'glass' | 'borders' | 'transforms' | 'states';
  label: string;
  blurb: string;
  call: string;
  child: string;
  base: string;
  groups: ExplorerGroup[];
}

export const explorerTabs: ExplorerTab[] = [
  {
    id: 'layout',
    label: 'Layout & Grid',
    blurb: 'Rows, columns and grids from the same flex and grid classes you use on the web.',
    call: 'flex_tw',
    child: 'apps',
    base: 'p-4 rounded-xl bg-zinc-100 dark:bg-zinc-800',
    groups: [
      {
        name: 'Display',
        kind: 'one',
        initial: 0,
        options: [
          { tw: 'flex flex-row' },
          { tw: 'flex flex-col' },
          { tw: 'grid grid-cols-2', call: 'grid_tw' },
          { tw: 'grid grid-cols-3', call: 'grid_tw' },
        ],
      },
      { name: 'Gap', kind: 'one', initial: 1, options: [{ tw: 'gap-2' }, { tw: 'gap-4' }, { tw: 'gap-6' }] },
      { name: 'Align', kind: 'one', initial: 1, options: [{ tw: 'items-start' }, { tw: 'items-center' }, { tw: 'items-end' }] },
    ],
  },
  {
    id: 'spacing',
    label: 'Spacing & Sizing',
    blurb: 'Padding and width on the spacing scale, or an exact value in brackets.',
    call: 'container',
    child: 'settings_row',
    base: 'rounded-xl border border-zinc-200 bg-white dark:bg-zinc-900 dark:border-zinc-700',
    groups: [
      { name: 'Padding', kind: 'one', initial: 1, options: [{ tw: 'p-2' }, { tw: 'p-4' }, { tw: 'p-8' }] },
      {
        name: 'Width',
        kind: 'one',
        initial: 2,
        options: [{ tw: 'w-48' }, { tw: 'w-64' }, { tw: 'w-[280px]' }, { tw: 'w-full' }],
      },
    ],
  },
  {
    id: 'glass',
    label: 'Glass & Blur',
    blurb: 'Translucent fills with backdrop blur, so the panel softens whatever sits behind it.',
    call: 'container',
    child: 'now_playing',
    base: 'w-[280px] p-5 rounded-2xl',
    groups: [
      {
        name: 'Fill',
        kind: 'one',
        initial: 0,
        options: [
          { tw: 'bg-white/40 text-zinc-950', label: 'bg-white/40' },
          { tw: 'bg-white/80 text-zinc-950', label: 'bg-white/80' },
          { tw: 'bg-[#141416]/80 text-white', label: 'bg-[#141416]/80' },
        ],
      },
      {
        name: 'Blur',
        kind: 'one',
        initial: 3,
        options: [
          { tw: 'backdrop-blur-none' },
          { tw: 'backdrop-blur-sm' },
          { tw: 'backdrop-blur-md' },
          { tw: 'backdrop-blur-xl' },
        ],
      },
      { name: 'Edge', kind: 'toggle', initial: 1, options: [{ tw: 'border border-white/20' }] },
    ],
  },
  {
    id: 'borders',
    label: 'Borders & Shadows',
    blurb: 'Radius, border width and color, and the full shadow scale.',
    call: 'container',
    child: 'badge',
    base: 'w-56 h-28 flex items-center justify-center bg-white text-zinc-950 dark:bg-zinc-900 dark:text-zinc-50',
    groups: [
      {
        name: 'Radius',
        kind: 'one',
        initial: 2,
        options: [{ tw: 'rounded-none' }, { tw: 'rounded-lg' }, { tw: 'rounded-2xl' }, { tw: 'rounded-full' }],
      },
      {
        name: 'Border',
        kind: 'one',
        initial: 0,
        options: [
          { tw: 'border border-zinc-300', label: 'border' },
          { tw: 'border-2 border-zinc-400', label: 'border-2' },
          { tw: 'border-4 border-sky-600', label: 'border-4 border-sky-600' },
        ],
      },
      { name: 'Shadow', kind: 'one', initial: 1, options: [{ tw: 'shadow-sm' }, { tw: 'shadow-lg' }, { tw: 'shadow-2xl' }] },
    ],
  },
  {
    id: 'transforms',
    label: 'Transforms & Filters',
    blurb: 'Scale, rotate and filter a widget without touching its layout.',
    call: 'container',
    child: 'cover',
    base: 'w-40 rounded-2xl overflow-hidden shadow-lg',
    groups: [
      { name: 'Scale', kind: 'one', initial: 1, options: [{ tw: 'scale-95' }, { tw: 'scale-100' }, { tw: 'scale-105' }] },
      { name: 'Rotate', kind: 'one', initial: 2, options: [{ tw: '-rotate-3' }, { tw: 'rotate-0' }, { tw: 'rotate-3' }] },
      {
        name: 'Filter',
        kind: 'one',
        initial: 0,
        options: [{ tw: '', label: 'none' }, { tw: 'grayscale' }, { tw: 'blur-sm' }, { tw: 'opacity-50' }],
      },
    ],
  },
  {
    id: 'states',
    label: 'States & Arbitrary',
    blurb: 'Hover, focus and press variants, plus exact values in brackets. Hover the button, then tab to it.',
    call: 'button',
    child: '"Deploy"',
    base: 'px-5 py-2.5 text-sm font-semibold transition',
    groups: [
      {
        name: 'Fill',
        kind: 'one',
        initial: 0,
        options: [
          { tw: 'bg-zinc-900 text-white', label: 'bg-zinc-900' },
          { tw: 'bg-sky-600 text-white', label: 'bg-sky-600' },
          { tw: 'bg-[#141416] text-white', label: 'bg-[#141416]' },
        ],
      },
      {
        name: 'Hover',
        kind: 'one',
        initial: 0,
        options: [{ tw: 'hover:bg-zinc-700' }, { tw: 'hover:scale-105' }, { tw: 'hover:-translate-y-0.5' }],
      },
      {
        name: 'Focus',
        kind: 'toggle',
        initial: 1,
        options: [{ tw: 'focus-visible:ring-2 focus-visible:ring-sky-600', label: 'focus-visible:ring-2' }],
      },
      { name: 'Press', kind: 'toggle', initial: 1, options: [{ tw: 'active:scale-95' }] },
      {
        name: 'Shape',
        kind: 'one',
        initial: 0,
        options: [{ tw: 'rounded-xl' }, { tw: 'rounded-[14px] w-[280px]', label: 'rounded-[14px] w-[280px]' }],
      },
    ],
  },
];

/** The class string for a tab given the picked index per group (toggle groups: 1 = on). */
export function explorerClasses(tab: ExplorerTab, picks: number[]): string {
  const parts = [tab.base];
  tab.groups.forEach((g, i) => {
    const pick = picks[i] ?? g.initial;
    if (g.kind === 'toggle') {
      if (pick === 1) parts.push(g.options[0].tw);
    } else parts.push(g.options[pick].tw);
  });
  return parts.filter(Boolean).join(' ');
}

export function explorerCall(tab: ExplorerTab, picks: number[]): string {
  let call = tab.call;
  tab.groups.forEach((g, i) => {
    const pick = picks[i] ?? g.initial;
    if (g.kind === 'one' && g.options[pick].call) call = g.options[pick].call!;
  });
  return call;
}

/** Every combination of picks for a tab; the verifier parses all of them. */
export function explorerCombos(tab: ExplorerTab): number[][] {
  let combos: number[][] = [[]];
  for (const g of tab.groups) {
    const n = g.kind === 'toggle' ? 2 : g.options.length;
    combos = combos.flatMap((c) => Array.from({ length: n }, (_, i) => [...c, i]));
  }
  return combos;
}

/* ---------------- Compile-time checks ---------------- */

export interface Typo {
  id: string;
  bad: string;
  good: string;
  /** Exact text of iss_core's ParseError::diagnostic() for this class string. */
  message: string;
}

export const typoBase = 'p-6 rounded-xl bg-zinc-900 backdrop-blur-md text-white';

export const typos: Typo[] = [
  {
    id: 'radius',
    bad: 'roundd-xl',
    good: 'rounded-xl',
    message: "tw! error: unknown Tailwind class 'roundd-xl' (did you mean 'rounded-xl'?)",
  },
  {
    id: 'color',
    bad: 'bg-znc-900',
    good: 'bg-zinc-900',
    message: "tw! error: unknown Tailwind class 'bg-znc-900' (did you mean 'bg-zinc-900'?)",
  },
  {
    id: 'blur',
    bad: 'backdrop-blru-md',
    good: 'backdrop-blur-md',
    message: "tw! error: unknown Tailwind class 'backdrop-blru-md' (did you mean 'backdrop-blur-md'?)",
  },
];

/* ---------------- Two APIs ---------------- */

export const apiClasses = 'px-4 py-2 rounded-xl bg-zinc-900 text-white hover:bg-zinc-800';

export const apiTwCode = `use iss::{tw, TwExt};

button("Deploy").tw(tw!(
    "${apiClasses}"
))`;

export const apiTypedCode = `use iss::typed::*;

button("Deploy").tw(
    IssStyle::new()
        .px(4)
        .py(2)
        .rounded_xl()
        .bg(palette::ZINC_900)
        .text_color(palette::WHITE)
        .hover(|s| s.bg(palette::ZINC_800)),
)`;

/* ---------------- Proof ---------------- */

export interface Stat {
  value: string;
  label: string;
}

// Figures from the project README (Benchmarks and parity), plus a source count of unsafe code.
export const stats: Stat[] = [
  { value: '184', label: 'of 184 Tailwind CSS v4 utility pages covered' },
  { value: '98.92%', label: 'mean pixel match with Tailwind in headless Chromium, over 63 runs' },
  { value: '0', label: 'lines of unsafe Rust in the ISS crates' },
  { value: 'Iced 0.14', label: 'supported by ISS 0.2, MIT licensed' },
];

export interface ProofCard {
  id: string;
  title: string;
  note: string;
  call: string;
  classes: string;
}

export const proofCards: ProofCard[] = [
  {
    id: 'mail',
    title: 'Mail notification',
    note: 'Glass card with a blurred backdrop',
    call: 'container(message)',
    classes:
      'w-full p-5 rounded-2xl bg-white/70 backdrop-blur-xl border border-zinc-950/10 shadow-lg dark:bg-zinc-900/70 dark:border-white/10',
  },
  {
    id: 'pill',
    title: 'Status bar pill',
    note: 'Rounded pill row for a panel or dock',
    call: 'row_tw(status)',
    classes: 'flex items-center gap-3 px-4 py-2 rounded-full bg-zinc-900 text-white text-sm font-medium dark:bg-white dark:text-zinc-950',
  },
  {
    id: 'setting',
    title: 'Settings row',
    note: 'Label, hint and a switch, on a hairline card',
    call: 'row_tw(setting)',
    classes:
      'w-full flex items-center justify-between gap-4 p-4 rounded-xl bg-zinc-50 border border-zinc-200 dark:bg-zinc-900 dark:border-zinc-800',
  },
];

// Fixed inner classes the proof cards use for their switch.
export const switchClasses = 'w-10 h-6 rounded-full bg-sky-600';

/** Every class string on the page, for the verifier. */
export function allClassStrings(): Map<string, string> {
  const out = new Map<string, string>();
  out.set(heroClasses(), 'hero (all chips on)');
  for (const t of heroTokens) out.set(t.tw, 'hero chip');
  out.set(afterClasses, 'before/after');
  for (const tab of explorerTabs) {
    for (const combo of explorerCombos(tab)) out.set(explorerClasses(tab, combo), `explorer ${tab.id}`);
  }
  out.set(typoBase, 'typo base');
  out.set(apiClasses, 'api');
  for (const c of proofCards) out.set(c.classes, `proof ${c.id}`);
  out.set(switchClasses, 'proof switch');
  return out;
}
