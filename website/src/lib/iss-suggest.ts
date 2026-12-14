// A line-for-line port of iss_core's typo hints (crates/iss-core/src/parser/helpers.rs:
// levenshtein_bounded, suggest_class_fix and ParseError::diagnostic), so the sandbox prints
// the same words `cargo check` would. scripts/verify-landing-snippets.mjs runs a set of probe
// tokens through both and fails if they ever disagree.

const VARIANTS = [
  'sm', 'md', 'lg', 'xl', '2xl', 'max-sm', 'max-md', 'max-lg', 'max-xl', 'max-2xl',
  '@3xs', '@2xs', '@xs', '@sm', '@md', '@lg', '@xl', '@2xl', '@3xl', '@4xl', '@5xl',
  '@6xl', '@7xl', '@max-3xs', '@max-2xs', '@max-xs', '@max-sm', '@max-md', '@max-lg',
  '@max-xl', '@max-2xl', 'dark', 'hover', 'active', 'focus', 'focus-visible',
  'disabled', 'first', 'last', 'only', 'odd', 'even', 'empty', 'first-of-type',
  'last-of-type', 'only-of-type', 'group-hover', 'group-focus', 'group-active',
  'group-disabled', 'group-checked', 'peer-hover', 'peer-focus', 'peer-checked',
  'peer-invalid', 'peer-disabled', 'has-checked', 'has-focus', 'has-hover',
  'not-first', 'not-last', 'not-hover', 'not-disabled', 'in-focus', 'in-hover',
];
const COLOR_FAMILIES = [
  'slate', 'gray', 'zinc', 'neutral', 'stone', 'red', 'orange', 'amber', 'yellow', 'lime',
  'green', 'emerald', 'teal', 'cyan', 'sky', 'blue', 'indigo', 'violet', 'purple',
  'fuchsia', 'pink', 'rose',
];
const COLOR_PREFIXES = [
  'bg-', 'text-', 'border-t-', 'border-r-', 'border-b-', 'border-l-', 'border-x-',
  'border-y-', 'border-s-', 'border-e-', 'border-', 'divide-', 'inset-ring-', 'ring-',
  'outline-', 'decoration-', 'from-', 'via-', 'to-', 'inset-shadow-', 'text-shadow-',
  'drop-shadow-', 'shadow-', 'fill-', 'stroke-', 'accent-', 'caret-',
  'scrollbar-thumb-', 'scrollbar-track-',
];
const COMMON_CLASSES = [
  '@container', '@container-normal',
  'block', 'inline', 'inline-block', 'flex', 'inline-flex', 'grid', 'inline-grid', 'hidden',
  'contents', 'table', 'relative', 'absolute', 'fixed', 'sticky', 'static',
  'flex-row', 'flex-col', 'flex-row-reverse', 'flex-col-reverse', 'flex-wrap', 'flex-nowrap',
  'flex-1', 'flex-auto', 'flex-initial', 'flex-none', 'grow', 'grow-0', 'shrink', 'shrink-0',
  'items-start', 'items-center', 'items-end', 'items-stretch', 'items-baseline',
  'justify-start', 'justify-center', 'justify-end', 'justify-between', 'justify-around',
  'justify-evenly', 'justify-stretch', 'place-items-center', 'place-content-center',
  'self-auto', 'self-start', 'self-center', 'self-end', 'self-stretch',
  'overflow-hidden', 'overflow-clip', 'overflow-auto', 'overflow-scroll', 'overflow-visible',
  'w-full', 'w-auto', 'w-fit', 'w-min', 'w-max', 'w-screen',
  'h-full', 'h-auto', 'h-fit', 'h-min', 'h-max', 'h-screen',
  'rounded', 'rounded-none', 'rounded-xs', 'rounded-sm', 'rounded-md', 'rounded-lg',
  'rounded-xl', 'rounded-2xl', 'rounded-3xl', 'rounded-full',
  'border', 'border-solid', 'border-dashed', 'border-dotted', 'border-double', 'border-none',
  'outline', 'outline-none', 'outline-hidden', 'outline-solid', 'outline-dashed',
  'shadow-2xs', 'shadow-xs', 'shadow-sm', 'shadow-md', 'shadow-lg', 'shadow-xl',
  'shadow-2xl', 'shadow-none',
  'opacity-0', 'opacity-25', 'opacity-50', 'opacity-75', 'opacity-100',
  'font-thin', 'font-light', 'font-normal', 'font-medium', 'font-semibold', 'font-bold',
  'font-extrabold', 'font-black', 'font-sans', 'font-serif', 'font-mono',
  'italic', 'not-italic', 'underline', 'overline', 'line-through', 'no-underline',
  'uppercase', 'lowercase', 'capitalize', 'normal-case', 'truncate', 'whitespace-nowrap',
  'text-left', 'text-center', 'text-right', 'text-justify', 'text-xs', 'text-sm',
  'text-base', 'text-lg', 'text-xl', 'text-2xl', 'text-3xl',
  'leading-none', 'leading-tight', 'leading-snug', 'leading-normal', 'leading-relaxed',
  'leading-loose', 'tracking-tighter', 'tracking-tight', 'tracking-normal', 'tracking-wide',
  'tracking-wider', 'tracking-widest',
  'cursor-pointer', 'cursor-default', 'cursor-not-allowed', 'cursor-text', 'cursor-grab',
  'pointer-events-none', 'pointer-events-auto', 'select-none', 'select-text', 'select-all',
  'sr-only', 'not-sr-only', 'visible', 'invisible', 'collapse', 'isolate',
  'transition', 'transition-all', 'transition-colors', 'transition-opacity',
  'transition-transform', 'transition-none', 'animate-spin', 'animate-ping',
  'animate-pulse', 'animate-bounce', 'animate-none',
  'backdrop-blur-sm', 'backdrop-blur-md', 'backdrop-blur-lg', 'backdrop-blur-xl',
];
const SHADES = ['50', '100', '200', '300', '400', '500', '600', '700', '800', '900', '950'];

// The parser's own list of variant prefixes it accepts (is_known_variant_prefix). The sandbox
// only needs the common ones: an unknown prefix is what triggers the variant hint.
const KNOWN_PREFIXES = new Set([
  ...VARIANTS, 'focus-within', 'checked', 'invalid', 'required', 'placeholder', 'before', 'after',
  'motion-safe', 'motion-reduce', 'print', 'rtl', 'ltr', 'group', 'peer', 'visited', 'target',
]);

/** Byte-wise bounded Levenshtein distance, as in iss_core (ASCII class names only). */
function levenshteinBounded(a: string, b: string, maxDist: number): number | null {
  if (Math.abs(a.length - b.length) > maxDist) return null;
  const m = b.length;
  let prev = Array.from({ length: m + 1 }, (_, i) => i);
  let curr = new Array<number>(m + 1).fill(0);
  for (let i = 0; i < a.length; i++) {
    curr[0] = i + 1;
    let rowMin = curr[0];
    for (let j = 0; j < m; j++) {
      const cost = a.charCodeAt(i) !== b.charCodeAt(j) ? 1 : 0;
      const val = Math.min(prev[j + 1] + 1, curr[j] + 1, prev[j] + cost);
      curr[j + 1] = val;
      if (val < rowMin) rowMin = val;
    }
    if (rowMin > maxDist) return null;
    [prev, curr] = [curr, prev];
  }
  const d = prev[m];
  return d <= maxDist ? d : null;
}

/** split_variant_colon: the first top-level colon, outside brackets and parentheses. */
function splitVariantColon(s: string): [string, string] | null {
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '[' || c === '(') depth++;
    else if (c === ']' || c === ')') depth = Math.max(0, depth - 1);
    else if (c === ':' && depth === 0) return [s.slice(0, i), s.slice(i + 1)];
  }
  return null;
}

/** split_top_level_slash, simplified for color tokens: the last slash outside brackets. */
function splitTopLevelSlash(s: string): [string, string] | null {
  let depth = 0;
  let at = -1;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '[' || c === '(') depth++;
    else if (c === ']' || c === ')') depth = Math.max(0, depth - 1);
    else if (c === '/' && depth === 0) at = i;
  }
  return at < 0 ? null : [s.slice(0, at), s.slice(at + 1)];
}

function best(list: string[], target: string, maxD: number): string | null {
  let found: [string, number] | null = null;
  for (const cand of list) {
    const d = levenshteinBounded(target, cand, maxD);
    if (d !== null && (found === null || d < found[1])) found = [cand, d];
  }
  return found ? found[0] : null;
}

/** suggest_class_fix: a "did you mean" or a hint for an unknown class, or null. */
export function suggestClassFix(raw: string): string | null {
  let prefixAcc = '';
  let rest = raw;
  let split: [string, string] | null;
  while ((split = splitVariantColon(rest))) {
    const [p, next] = split;
    if (!KNOWN_PREFIXES.has(p)) {
      const v = best(VARIANTS, p, 2);
      return v ? `did you mean '${prefixAcc}${v}:${next}'?` : null;
    }
    prefixAcc += `${p}:`;
    rest = next;
  }

  let impPrefix = '';
  let impSuffix = '';
  let core = rest;
  if (rest.endsWith('!')) {
    core = rest.slice(0, -1);
    impSuffix = '!';
  } else if (rest.startsWith('!')) {
    core = rest.slice(1);
    impPrefix = '!';
  }

  for (const k of ['bg', 'text', 'border', 'ring']) {
    if (core.startsWith(`${k}-opacity-`)) return `hint: Tailwind v4 uses color opacity modifiers like '${k}-<color>/50'`;
  }
  const rename: Record<string, string> = {
    'flex-grow': 'grow', 'flex-grow-1': 'grow', 'flex-grow-0': 'grow-0',
    'flex-shrink': 'shrink', 'flex-shrink-1': 'shrink', 'flex-shrink-0': 'shrink-0',
    'overflow-ellipsis': 'text-ellipsis',
  };
  if (rename[core]) return `did you mean '${prefixAcc}${impPrefix}${rename[core]}${impSuffix}'?`;

  for (const cp of COLOR_PREFIXES) {
    if (!core.startsWith(cp)) continue;
    const colRest = core.slice(cp.length);
    const parts = splitTopLevelSlash(colRest);
    const baseCol = parts ? parts[0] : colRest;
    const alpha = parts ? parts[1] : null;
    const dash = baseCol.lastIndexOf('-');
    if (dash > -1) {
      const fam = baseCol.slice(0, dash);
      const shade = baseCol.slice(dash + 1);
      if (COLOR_FAMILIES.includes(fam) && !SHADES.includes(shade)) return 'hint: valid Tailwind color shades are 50, 100..900, 950';
      if (SHADES.includes(shade)) {
        const cf = best(COLOR_FAMILIES, fam, fam.length <= 3 ? 1 : 2);
        if (cf) return `did you mean '${prefixAcc}${impPrefix}${cp}${cf}-${shade}${alpha !== null ? `/${alpha}` : ''}${impSuffix}'?`;
      }
    }
    break;
  }

  const cand = best(COMMON_CLASSES, core, core.length <= 4 ? 1 : 2);
  return cand ? `did you mean '${prefixAcc}${impPrefix}${cand}${impSuffix}'?` : null;
}

/** ParseError::unknown(token).diagnostic(), word for word. */
export function unknownDiagnostic(token: string): string {
  const hint = suggestClassFix(token);
  const message = hint ? `unknown Tailwind class '${token}' (${hint})` : `unknown Tailwind class '${token}'`;
  return hint
    ? `tw! error: ${message}`
    : `tw! error: ${message} (hint: check Tailwind CSS v4 utility spelling or use arbitrary syntax like 'prop-[value]')`;
}

/** The class a "did you mean" points at, for the one-click fix. */
export function suggestedFix(diagnostic: string): string | null {
  const m = diagnostic.match(/did you mean '([^']+)'\?/);
  return m ? m[1] : null;
}
