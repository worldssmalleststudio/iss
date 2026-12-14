// Turns the Tailwind v4 class strings shown on the home page into CSS, so every HTML
// preview is driven by the exact string in its Rust snippet. It covers only the classes
// the page uses; scripts/verify-landing-snippets.mjs fails the build check if a class on
// the page has no mapping here or does not parse with iss_core.

export type Decl = Record<string, string>;

const ZINC: Record<string, string> = {
  '50': '#fafafa', '100': '#f4f4f5', '200': '#e4e4e7', '300': '#d4d4d8', '400': '#a1a1aa', '500': '#71717a',
  '600': '#52525b', '700': '#3f3f46', '800': '#27272a', '900': '#18181b', '950': '#09090b',
};
const SKY: Record<string, string> = {
  '50': '#f0f9ff', '100': '#e0f2fe', '200': '#bae6fd', '300': '#7dd3fc', '400': '#38bdf8', '500': '#0ea5e9',
  '600': '#0284c7', '700': '#0369a1', '800': '#075985', '900': '#0c4a6e', '950': '#082f49',
};
const AMBER: Record<string, string> = { '300': '#fcd34d', '400': '#fbbf24', '500': '#f59e0b' };
const RAMPS: Record<string, Record<string, string>> = { zinc: ZINC, sky: SKY, amber: AMBER };

const RADIUS: Record<string, string> = {
  none: '0px', xs: '2px', sm: '4px', md: '6px', lg: '8px', xl: '12px', '2xl': '16px', '3xl': '24px', full: '9999px',
};

const SHADOW: Record<string, string> = {
  '2xs': '0 1px rgb(0 0 0 / 0.05)',
  xs: '0 1px 2px 0 rgb(0 0 0 / 0.05)',
  sm: '0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)',
  md: '0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)',
  lg: '0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)',
  xl: '0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)',
  '2xl': '0 25px 50px -12px rgb(0 0 0 / 0.25)',
};

const BLUR: Record<string, string> = {
  none: '0px', xs: '4px', sm: '8px', md: '12px', lg: '16px', xl: '24px', '2xl': '40px', '3xl': '64px',
};

const TEXT: Record<string, [string, string]> = {
  xs: ['12px', '16px'], sm: ['14px', '20px'], base: ['16px', '24px'], lg: ['18px', '28px'], xl: ['20px', '28px'],
};

const WEIGHT: Record<string, string> = { normal: '400', medium: '500', semibold: '600', bold: '700' };

const MAX_W: Record<string, string> = { xs: '320px', sm: '384px', md: '448px', lg: '512px' };

const FIXED: Record<string, Decl> = {
  flex: { display: 'flex' },
  grid: { display: 'grid' },
  'flex-row': { 'flex-direction': 'row' },
  'flex-col': { 'flex-direction': 'column' },
  'flex-wrap': { 'flex-wrap': 'wrap' },
  'flex-1': { flex: '1 1 0%' },
  'items-start': { 'align-items': 'flex-start' },
  'items-center': { 'align-items': 'center' },
  'items-end': { 'align-items': 'flex-end' },
  'items-stretch': { 'align-items': 'stretch' },
  'justify-start': { 'justify-content': 'flex-start' },
  'justify-center': { 'justify-content': 'center' },
  'justify-end': { 'justify-content': 'flex-end' },
  'justify-between': { 'justify-content': 'space-between' },
  'self-end': { 'align-self': 'flex-end' },
  'overflow-hidden': { overflow: 'hidden' },
  'w-full': { width: '100%' },
  'w-auto': { width: 'auto' },
  'h-full': { height: '100%' },
  'aspect-square': { 'aspect-ratio': '1 / 1' },
  'col-span-2': { 'grid-column': 'span 2 / span 2' },
  border: { 'border-width': '1px', 'border-style': 'solid' },
  'border-2': { 'border-width': '2px', 'border-style': 'solid' },
  'border-4': { 'border-width': '4px', 'border-style': 'solid' },
  'border-dashed': { 'border-style': 'dashed' },
  'font-mono': {},
  'tabular-nums': { 'font-variant-numeric': 'tabular-nums' },
  transition: {
    'transition-property':
      'color, background-color, border-color, box-shadow, scale, translate, rotate, opacity, filter, backdrop-filter',
    'transition-timing-function': 'cubic-bezier(0.4, 0, 0.2, 1)',
    'transition-duration': '150ms',
  },
  grayscale: { '--tw-grayscale': 'grayscale(100%)' },
  'grayscale-0': { '--tw-grayscale': 'grayscale(0%)' },
  sepia: { '--tw-sepia': 'sepia(100%)' },
  'ring-2': { '--tw-ring': '0 0 0 2px var(--tw-ring-color, currentColor)' },
  'ring-1': { '--tw-ring': '0 0 0 1px var(--tw-ring-color, currentColor)' },
  'outline-2': { 'outline-width': '2px', 'outline-style': 'solid' },
};

const space = (n: string) => `${parseFloat(n) * 4}px`;
const arbitrary = (v: string) => v.slice(1, -1).replace(/_/g, ' ');

function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace('#', '');
  const full = h.length === 3 ? h.split('').map((c) => c + c).join('') : h;
  return [parseInt(full.slice(0, 2), 16), parseInt(full.slice(2, 4), 16), parseInt(full.slice(4, 6), 16)];
}

/** `zinc-900`, `white`, `[#141416]`, each with an optional `/NN` alpha. */
export function color(token: string): string | null {
  const [name, alphaRaw] = token.split('/');
  let hex: string | null = null;
  if (name === 'white') hex = '#ffffff';
  else if (name === 'black') hex = '#000000';
  else if (name === 'transparent') return 'transparent';
  else if (name === 'current') return 'currentColor';
  else if (/^\[#[0-9a-fA-F]{3,6}\]$/.test(name)) hex = name.slice(1, -1);
  else {
    const m = name.match(/^([a-z]+)-(\d+)$/);
    if (m && RAMPS[m[1]]?.[m[2]]) hex = RAMPS[m[1]][m[2]];
  }
  if (!hex) return null;
  if (alphaRaw === undefined) return hex;
  const a = parseFloat(alphaRaw) / 100;
  if (!(a >= 0 && a <= 1)) return null;
  const [r, g, b] = hexToRgb(hex);
  return `rgb(${r} ${g} ${b} / ${a})`;
}

/** Declarations for one class without its variant prefix, or null when the page has no mapping. */
export function decl(cls: string): Decl | null {
  if (FIXED[cls]) return FIXED[cls];
  let m: RegExpMatchArray | null;

  if ((m = cls.match(/^(p|px|py|pt|pb|pl|pr)-(\d+(?:\.5)?)$/))) {
    const v = space(m[2]);
    const map: Record<string, Decl> = {
      p: { padding: v }, px: { 'padding-left': v, 'padding-right': v }, py: { 'padding-top': v, 'padding-bottom': v },
      pt: { 'padding-top': v }, pb: { 'padding-bottom': v }, pl: { 'padding-left': v }, pr: { 'padding-right': v },
    };
    return map[m[1]];
  }
  if ((m = cls.match(/^gap-(\d+(?:\.5)?)$/))) return { gap: space(m[1]) };
  if ((m = cls.match(/^(w|h|size)-(\d+(?:\.5)?)$/))) {
    const v = space(m[2]);
    return m[1] === 'size' ? { width: v, height: v } : { [m[1] === 'w' ? 'width' : 'height']: v };
  }
  if ((m = cls.match(/^(w|h|min-w|max-w)-(\[[^\]]+\])$/))) {
    const prop = { w: 'width', h: 'height', 'min-w': 'min-width', 'max-w': 'max-width' }[m[1]]!;
    return { [prop]: arbitrary(m[2]) };
  }
  if ((m = cls.match(/^max-w-([a-z]+)$/)) && MAX_W[m[1]]) return { 'max-width': MAX_W[m[1]] };
  if ((m = cls.match(/^grid-cols-(\d+)$/))) return { 'grid-template-columns': `repeat(${m[1]}, minmax(0, 1fr))` };
  if ((m = cls.match(/^grid-cols-(\[[^\]]+\])$/))) return { 'grid-template-columns': arbitrary(m[1]) };

  if ((m = cls.match(/^rounded-(\[[^\]]+\])$/))) return { 'border-radius': arbitrary(m[1]) };
  if ((m = cls.match(/^rounded(?:-([a-z0-9]+))?$/))) {
    const v = RADIUS[m[1] ?? 'sm'];
    return v ? { 'border-radius': v } : null;
  }
  if ((m = cls.match(/^shadow-([a-z0-9]+)$/)) && SHADOW[m[1]]) return { '--tw-shadow': SHADOW[m[1]] };
  if (cls === 'shadow-none') return { '--tw-shadow': '0 0 #0000' };

  if ((m = cls.match(/^backdrop-blur-([a-z0-9]+)$/)) && BLUR[m[1]]) return { '--tw-backdrop-blur': `blur(${BLUR[m[1]]})` };
  if ((m = cls.match(/^backdrop-saturate-(\d+)$/))) return { '--tw-backdrop-saturate': `saturate(${+m[1] / 100})` };
  if ((m = cls.match(/^blur-([a-z0-9]+)$/)) && BLUR[m[1]]) return { '--tw-blur': `blur(${BLUR[m[1]]})` };
  if ((m = cls.match(/^brightness-(\d+)$/))) return { '--tw-brightness': `brightness(${+m[1] / 100})` };
  if ((m = cls.match(/^contrast-(\d+)$/))) return { '--tw-contrast': `contrast(${+m[1] / 100})` };
  if ((m = cls.match(/^saturate-(\d+)$/))) return { '--tw-saturate': `saturate(${+m[1] / 100})` };
  if ((m = cls.match(/^opacity-(\d+)$/))) return { opacity: `${+m[1] / 100}` };

  if ((m = cls.match(/^(-?)scale-(\d+)$/))) return { scale: `${(m[1] ? -1 : 1) * (+m[2] / 100)}` };
  if ((m = cls.match(/^scale-\[([\d.]+)\]$/))) return { scale: m[1] };
  if ((m = cls.match(/^(-?)rotate-(\d+)$/))) return { rotate: `${m[1]}${m[2]}deg` };
  if ((m = cls.match(/^(-?)translate-y-(\d+(?:\.5)?)$/))) return { translate: `0 ${m[1]}${space(m[2])}` };
  if ((m = cls.match(/^(-?)translate-x-(\d+(?:\.5)?)$/))) return { translate: `${m[1]}${space(m[2])} 0` };
  if ((m = cls.match(/^duration-(\d+)$/))) return { 'transition-duration': `${m[1]}ms` };

  if ((m = cls.match(/^text-(\[[^\]]+\])$/))) {
    const v = arbitrary(m[1]);
    return /^#/.test(v) ? { color: v } : { 'font-size': v };
  }
  if ((m = cls.match(/^text-([a-z]+)$/)) && TEXT[m[1]]) return { 'font-size': TEXT[m[1]][0], 'line-height': TEXT[m[1]][1] };
  if ((m = cls.match(/^font-([a-z]+)$/)) && WEIGHT[m[1]]) return { 'font-weight': WEIGHT[m[1]] };

  if ((m = cls.match(/^(bg|text|border|ring)-(.+)$/))) {
    const c = color(m[2]);
    if (!c) return null;
    const prop = { bg: 'background-color', text: 'color', border: 'border-color', ring: '--tw-ring-color' }[m[1]]!;
    return { [prop]: c };
  }
  return null;
}

const VARIANTS = ['dark', 'hover', 'focus-visible', 'focus', 'active', 'disabled'] as const;
type Variant = (typeof VARIANTS)[number] | 'base';

/** Splits `dark:hover:bg-x` style tokens. Only one variant per class is used on the page. */
export function splitVariant(token: string): { variant: Variant; cls: string } | null {
  const parts = token.split(':');
  if (parts.length === 1) return { variant: 'base', cls: token };
  if (parts.length === 2 && (VARIANTS as readonly string[]).includes(parts[0])) {
    return { variant: parts[0] as Variant, cls: parts[1] };
  }
  return null;
}

/** True when the page can preview this class. */
export function supports(token: string): boolean {
  const v = splitVariant(token);
  return !!v && decl(v.cls) !== null;
}

const COMPOSE = {
  shadow: ['--tw-shadow', '--tw-ring'],
  filter: ['--tw-blur', '--tw-brightness', '--tw-contrast', '--tw-grayscale', '--tw-saturate', '--tw-sepia'],
  backdrop: ['--tw-backdrop-blur', '--tw-backdrop-saturate'],
};

const toCss = (d: Decl) =>
  Object.entries(d)
    .map(([k, v]) => `${k}:${v}`)
    .join(';');

/**
 * CSS for `selector` from a class string. `dark:` rules apply under an ancestor with
 * `data-scheme="dark"`; state variants map to the matching pseudo-classes.
 */
export function twCss(selector: string, classes: string): string {
  const groups: Record<Variant, Decl> = {
    base: {}, dark: {}, hover: {}, 'focus-visible': {}, focus: {}, active: {}, disabled: {},
  };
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
    const v = COMPOSE.backdrop.map((k) => `var(${k},)`).join(' ');
    base['backdrop-filter'] = v;
    base['-webkit-backdrop-filter'] = v;
  }

  const rules: string[] = [`${selector}{${toCss(base)}}`];
  const add = (sel: string, d: Decl) => {
    if (Object.keys(d).length) rules.push(`${sel}{${toCss(d)}}`);
  };
  add(`[data-scheme="dark"] ${selector}`, groups.dark);
  add(`${selector}:hover`, groups.hover);
  add(`${selector}:focus`, groups.focus);
  add(`${selector}:focus-visible`, groups['focus-visible']);
  add(`${selector}:active`, groups.active);
  add(`${selector}:disabled`, groups.disabled);
  return rules.join('\n');
}
