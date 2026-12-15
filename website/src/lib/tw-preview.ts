// Turns the Tailwind v4 class strings on the home page into CSS, so every HTML preview is
// driven by the exact string in its Rust snippet. It covers a broad, common subset of
// Tailwind; scripts/verify-landing-snippets.mjs checks that every sample this grammar
// accepts also parses with iss_core and has a typed builder call that compiles.

import { PALETTE } from './tw-colors';

export type Decl = Record<string, string>;

const RADIUS: Record<string, string> = {
  none: '0px', xs: '2px', sm: '4px', md: '6px', lg: '8px', xl: '12px', '2xl': '16px', '3xl': '24px', '4xl': '32px', full: '9999px',
};

const SHADOW: Record<string, string> = {
  '2xs': '0 1px rgb(0 0 0 / 0.05)',
  xs: '0 1px 2px 0 rgb(0 0 0 / 0.05)',
  sm: '0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)',
  md: '0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)',
  lg: '0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)',
  xl: '0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)',
  '2xl': '0 25px 50px -12px rgb(0 0 0 / 0.25)',
  none: '0 0 #0000',
};

const BLUR: Record<string, string> = {
  none: '0px', xs: '4px', sm: '8px', md: '12px', lg: '16px', xl: '24px', '2xl': '40px', '3xl': '64px',
};

const TEXT: Record<string, [string, string]> = {
  xs: ['12px', '16px'], sm: ['14px', '20px'], base: ['16px', '24px'], lg: ['18px', '28px'], xl: ['20px', '28px'],
  '2xl': ['24px', '32px'], '3xl': ['30px', '36px'], '4xl': ['36px', '40px'],
};

const WEIGHT: Record<string, string> = {
  light: '300', normal: '400', medium: '500', semibold: '600', bold: '700', extrabold: '800', black: '900',
};

const SCALES = ['0', '50', '75', '90', '95', '100', '105', '110', '125', '150'];
const ROTATES = ['0', '1', '2', '3', '6', '12', '45', '90', '180'];
const OPACITIES = ['0', '5', '10', '20', '25', '30', '40', '50', '60', '70', '75', '80', '90', '95', '100'];
const SPACES = ['0', '0.5', '1', '1.5', '2', '2.5', '3', '3.5', '4', '5', '6', '7', '8', '9', '10', '11', '12', '14', '16', '20', '24'];
const SIZES = ['4', '6', '8', '10', '12', '16', '20', '24', '32', '40', '48', '56', '64', '72', '80', '96'];

const FIXED: Record<string, Decl> = {
  flex: { display: 'flex' },
  'flex-row': { 'flex-direction': 'row' },
  'flex-col': { 'flex-direction': 'column' },
  'flex-wrap': { 'flex-wrap': 'wrap' },
  'items-start': { 'align-items': 'flex-start' },
  'items-center': { 'align-items': 'center' },
  'items-end': { 'align-items': 'flex-end' },
  'justify-start': { 'justify-content': 'flex-start' },
  'justify-center': { 'justify-content': 'center' },
  'justify-end': { 'justify-content': 'flex-end' },
  'justify-between': { 'justify-content': 'space-between' },
  'overflow-hidden': { overflow: 'hidden' },
  'w-full': { width: '100%' },
  border: { 'border-width': '1px', 'border-style': 'solid' },
  'border-0': { 'border-width': '0px', 'border-style': 'solid' },
  'border-2': { 'border-width': '2px', 'border-style': 'solid' },
  'border-4': { 'border-width': '4px', 'border-style': 'solid' },
  'border-8': { 'border-width': '8px', 'border-style': 'solid' },
  'border-t': { 'border-top-width': '1px', 'border-top-style': 'solid' },
  'border-b': { 'border-bottom-width': '1px', 'border-bottom-style': 'solid' },
  'border-dashed': { 'border-style': 'dashed' },
  'border-dotted': { 'border-style': 'dotted' },
  'bg-transparent': { 'background-color': 'transparent' },
  italic: { 'font-style': 'italic' },
  uppercase: { 'text-transform': 'uppercase' },
  underline: { 'text-decoration-line': 'underline' },
  'text-left': { 'text-align': 'left' },
  'text-center': { 'text-align': 'center' },
  'text-right': { 'text-align': 'right' },
  transition: {
    'transition-property':
      'color, background-color, border-color, box-shadow, scale, translate, rotate, opacity, filter, backdrop-filter',
    'transition-timing-function': 'cubic-bezier(0.4, 0, 0.2, 1)',
    'transition-duration': '150ms',
  },
  grayscale: { '--tw-grayscale': 'grayscale(100%)' },
  sepia: { '--tw-sepia': 'sepia(100%)' },
  invert: { '--tw-invert': 'invert(100%)' },
  'ring-1': { '--tw-ring': '0 0 0 1px var(--tw-ring-color, currentColor)' },
  'ring-2': { '--tw-ring': '0 0 0 2px var(--tw-ring-color, currentColor)' },
  'ring-4': { '--tw-ring': '0 0 0 4px var(--tw-ring-color, currentColor)' },
};

const space = (n: string) => `${parseFloat(n) * 4}px`;
const arbitrary = (v: string) => v.slice(1, -1).replace(/_/g, ' ');

function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace('#', '');
  const full = h.length === 3 ? h.split('').map((c) => c + c).join('') : h;
  return [parseInt(full.slice(0, 2), 16), parseInt(full.slice(2, 4), 16), parseInt(full.slice(4, 6), 16)];
}

/** Splits `zinc-900/75` into the color and its alpha, keeping slashes inside brackets. */
function splitAlpha(token: string): [string, string | undefined] {
  const i = token.lastIndexOf('/');
  if (i < 0 || token.indexOf(']', i) > -1 || token.indexOf(')', i) > -1) return [token, undefined];
  return [token.slice(0, i), token.slice(i + 1)];
}

const THEME_VAR = /^\((--[a-z][a-z0-9-]*)\)$/;

/** `zinc-900`, `white`, `[#141416]`, `(--color-card)`, each with an optional `/NN` alpha. */
export function color(token: string): string | null {
  const [name, alphaRaw] = splitAlpha(token);
  let a = 1;
  if (alphaRaw !== undefined) {
    if (!/^\d{1,3}$/.test(alphaRaw)) return null;
    a = parseInt(alphaRaw, 10) / 100;
    if (a > 1) return null;
  }
  const v = name.match(THEME_VAR);
  if (v) return alphaRaw === undefined ? `var(${v[1]})` : `color-mix(in srgb, var(${v[1]}) ${Math.round(a * 100)}%, transparent)`;
  let hex: string | null = null;
  if (name === 'white') hex = '#ffffff';
  else if (name === 'black') hex = '#000000';
  else if (/^\[#[0-9a-fA-F]{6}\]$/.test(name)) hex = name.slice(1, -1);
  else {
    const m = name.match(/^([a-z]+)-(\d+)$/);
    if (m && PALETTE[m[1]]?.[m[2]]) hex = PALETTE[m[1]][m[2]];
  }
  if (!hex) return null;
  if (alphaRaw === undefined) return hex;
  const [r, g, b] = hexToRgb(hex);
  return `rgb(${r} ${g} ${b} / ${a})`;
}

/** Declarations for one class without its variant prefix, or null when the page has no mapping. */
export function decl(cls: string): Decl | null {
  if (FIXED[cls]) return FIXED[cls];
  let m: RegExpMatchArray | null;

  if ((m = cls.match(/^(p|px|py|pt|pb|pl|pr)-(\d+(?:\.5)?)$/)) && SPACES.includes(m[2])) {
    const v = space(m[2]);
    const map: Record<string, Decl> = {
      p: { padding: v }, px: { 'padding-left': v, 'padding-right': v }, py: { 'padding-top': v, 'padding-bottom': v },
      pt: { 'padding-top': v }, pb: { 'padding-bottom': v }, pl: { 'padding-left': v }, pr: { 'padding-right': v },
    };
    return map[m[1]];
  }
  if ((m = cls.match(/^gap-(\d+(?:\.5)?)$/)) && SPACES.includes(m[1])) return { gap: space(m[1]) };
  if ((m = cls.match(/^(w|h|size)-(\d+)$/)) && SIZES.includes(m[2])) {
    const v = space(m[2]);
    return m[1] === 'size' ? { width: v, height: v } : { [m[1] === 'w' ? 'width' : 'height']: v };
  }
  if ((m = cls.match(/^(w|h)-\[(\d{1,4})px\]$/))) return { [m[1] === 'w' ? 'width' : 'height']: `${m[2]}px` };

  if ((m = cls.match(/^rounded-\[(\d{1,3})px\]$/))) return { 'border-radius': `${m[1]}px` };
  if ((m = cls.match(/^rounded(?:-([a-z0-9]+))?$/))) {
    const v = RADIUS[m[1] ?? 'sm'];
    return v ? { 'border-radius': v } : null;
  }
  if ((m = cls.match(/^shadow-([a-z0-9]+)$/)) && SHADOW[m[1]]) return { '--tw-shadow': SHADOW[m[1]] };

  if ((m = cls.match(/^backdrop-blur-([a-z0-9]+)$/)) && BLUR[m[1]]) return { '--tw-backdrop-blur': `blur(${BLUR[m[1]]})` };
  if ((m = cls.match(/^blur-([a-z0-9]+)$/)) && BLUR[m[1]]) return { '--tw-blur': `blur(${BLUR[m[1]]})` };
  if ((m = cls.match(/^opacity-(\d+)$/)) && OPACITIES.includes(m[1])) return { opacity: `${+m[1] / 100}` };

  if ((m = cls.match(/^scale-(\d+)$/)) && SCALES.includes(m[1])) return { scale: `${+m[1] / 100}` };
  if ((m = cls.match(/^scale-\[(\d\.\d{1,2})\]$/))) return { scale: m[1] };
  if ((m = cls.match(/^(-?)rotate-(\d+)$/)) && ROTATES.includes(m[2])) return { rotate: `${m[1]}${m[2]}deg` };

  if ((m = cls.match(/^text-\[(\d{1,3})px\]$/))) return { 'font-size': `${m[1]}px` };
  if ((m = cls.match(/^text-([a-z0-9]+)$/)) && TEXT[m[1]]) return { 'font-size': TEXT[m[1]][0], 'line-height': TEXT[m[1]][1] };
  if ((m = cls.match(/^font-([a-z]+)$/)) && WEIGHT[m[1]]) return { 'font-weight': WEIGHT[m[1]] };

  if ((m = cls.match(/^(bg|text|border|ring)-(.+)$/))) {
    // iss_core has no alpha form of a theme variable ring color.
    if (m[1] === 'ring' && m[2].startsWith('(') && m[2].includes('/')) return null;
    const c = color(m[2]);
    if (!c) return null;
    const prop = { bg: 'background-color', text: 'color', border: 'border-color', ring: '--tw-ring-color' }[m[1]]!;
    return { [prop]: c };
  }
  return null;
}

export const VARIANTS = ['dark', 'hover', 'focus-visible', 'active'] as const;
type Variant = (typeof VARIANTS)[number] | 'base';

/** Splits `hover:bg-x` style tokens. One variant per class. */
export function splitVariant(token: string): { variant: Variant; cls: string } | null {
  const i = token.indexOf(':');
  if (i < 0) return { variant: 'base', cls: token };
  const v = token.slice(0, i);
  const cls = token.slice(i + 1);
  if ((VARIANTS as readonly string[]).includes(v) && !cls.includes(':')) return { variant: v as Variant, cls };
  return null;
}

/** True when the page can preview this class. */
export function supports(token: string): boolean {
  const v = splitVariant(token);
  return !!v && decl(v.cls) !== null;
}

const COMPOSE = {
  shadow: ['--tw-shadow', '--tw-ring'],
  filter: ['--tw-blur', '--tw-grayscale', '--tw-sepia', '--tw-invert'],
  backdrop: ['--tw-backdrop-blur'],
};

const toCss = (d: Decl) =>
  Object.entries(d)
    .map(([k, v]) => `${k}:${v}`)
    .join(';');

/**
 * CSS for `selector` from a class string. `dark:` rules apply under an ancestor with
 * `data-scheme="dark"`; state variants map to the matching pseudo-classes. Later classes
 * win over earlier ones, the same order rule tw! follows.
 */
export function twCss(selector: string, classes: string): string {
  const groups: Record<Variant, Decl> = { base: {}, dark: {}, hover: {}, 'focus-visible': {}, active: {} };
  const used = new Set<string>();
  for (const token of classes.split(/\s+/).filter(Boolean)) {
    const v = splitVariant(token);
    const d = v && decl(v.cls);
    if (!v || !d) continue;
    Object.assign(groups[v.variant], d);
    Object.keys(d).forEach((k) => used.add(k));
  }

  // Composite properties read custom properties so variants can change one part.
  const base = { ...groups.base };
  if (COMPOSE.shadow.some((k) => used.has(k))) {
    base['box-shadow'] = 'var(--tw-ring, 0 0 #0000), var(--tw-shadow, 0 0 #0000)';
  }
  if (COMPOSE.filter.some((k) => used.has(k))) {
    base.filter = COMPOSE.filter.map((k) => `var(${k},)`).join(' ');
  }
  if (COMPOSE.backdrop.some((k) => used.has(k))) {
    base['backdrop-filter'] = 'var(--tw-backdrop-blur,)';
    base['-webkit-backdrop-filter'] = 'var(--tw-backdrop-blur,)';
  }

  const rules: string[] = [`${selector}{${toCss(base)}}`];
  const add = (sel: string, d: Decl) => {
    if (Object.keys(d).length) rules.push(`${sel}{${toCss(d)}}`);
  };
  add(`[data-scheme="dark"] ${selector}`, groups.dark);
  add(`${selector}:hover`, groups.hover);
  add(`${selector}:focus-visible`, groups['focus-visible']);
  add(`${selector}:active`, groups.active);
  return rules.join('\n');
}

/**
 * One sample of every pattern the grammar accepts. The verifier parses each with iss_core
 * and compiles its typed builder call, so nothing the sandbox accepts is made up.
 */
export function grammarSamples(): string[] {
  const out = new Set<string>(Object.keys(FIXED));
  for (const s of SPACES) for (const p of ['p', 'px', 'py', 'pt', 'pb', 'pl', 'pr', 'gap']) out.add(`${p}-${s}`);
  for (const s of SIZES) for (const p of ['w', 'h', 'size']) out.add(`${p}-${s}`);
  out.add('w-[360px]').add('h-[120px]').add('rounded-[14px]').add('text-[18px]').add('scale-[1.02]');
  for (const r of Object.keys(RADIUS)) out.add(`rounded-${r}`);
  out.add('rounded');
  for (const s of Object.keys(SHADOW)) out.add(`shadow-${s}`);
  for (const b of Object.keys(BLUR)) out.add(`blur-${b}`).add(`backdrop-blur-${b}`);
  for (const o of OPACITIES) out.add(`opacity-${o}`);
  for (const s of SCALES) out.add(`scale-${s}`);
  for (const r of ROTATES) out.add(`rotate-${r}`).add(`-rotate-${r}`);
  for (const t of Object.keys(TEXT)) out.add(`text-${t}`);
  for (const w of Object.keys(WEIGHT)) out.add(`font-${w}`);
  for (const [fam, shades] of Object.entries(PALETTE))
    for (const s of Object.keys(shades)) for (const p of ['bg', 'text', 'border', 'ring']) out.add(`${p}-${fam}-${s}`);
  for (const p of ['bg', 'text', 'border', 'ring']) {
    out.add(`${p}-white`).add(`${p}-black`).add(`${p}-white/70`).add(`${p}-zinc-950/10`).add(`${p}-[#F7D37A]`);
    out.add(`${p}-(--color-brand)`);
    if (p !== 'ring') out.add(`${p}-(--color-card)/80`);
  }
  for (const v of VARIANTS) out.add(`${v}:bg-zinc-800`).add(`${v}:scale-105`).add(`${v}:shadow-lg`);
  return [...out];
}
