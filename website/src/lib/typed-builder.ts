// Writes the iss::typed builder chain for a class string, one call per class, so the sandbox
// can show both ways of writing the same style. The verifier compiles a call for every
// sample in grammarSamples() against iss_core, so every method shown here exists.

import { splitVariant } from './tw-preview';

const SIMPLE = new Set([
  'flex', 'flex-row', 'flex-col', 'flex-wrap', 'items-start', 'items-center', 'items-end', 'justify-start',
  'justify-center', 'justify-end', 'justify-between', 'overflow-hidden', 'w-full', 'border', 'border-0', 'border-2',
  'border-4', 'border-8', 'border-t', 'border-b', 'border-dashed', 'border-dotted', 'bg-transparent', 'italic', 'uppercase', 'underline',
  'text-left', 'text-center', 'text-right', 'transition', 'grayscale', 'sepia', 'invert', 'rounded',
]);

const snake = (s: string) => s.replace(/-/g, '_');
const num = (s: string) => s; // 2.5 stays 2.5: TwUnit takes f32 too.

/** `zinc-900/75` as an IssColor expression, or a theme variable binding. */
function colorExpr(token: string): { kind: 'color'; expr: string } | { kind: 'var'; name: string; alpha?: number } | null {
  const slash = token.lastIndexOf('/');
  const hasAlpha = slash > -1 && !token.slice(slash).includes(')') && !token.slice(slash).includes(']');
  const name = hasAlpha ? token.slice(0, slash) : token;
  const alpha = hasAlpha ? Number(token.slice(slash + 1)) : undefined;
  const v = name.match(/^\((--[a-z][a-z0-9-]*)\)$/);
  if (v) return { kind: 'var', name: v[1], alpha };
  let base: string | null = null;
  if (name === 'white' || name === 'black') base = `palette::${name.toUpperCase()}`;
  else if (/^\[#[0-9a-fA-F]{6}\]$/.test(name)) base = `IssColor::hex(0x${name.slice(2, -1).toUpperCase()})`;
  else if (/^[a-z]+-\d+$/.test(name)) base = `palette::${name.toUpperCase().replace('-', '_')}`;
  if (!base) return null;
  return { kind: 'color', expr: alpha === undefined ? base : `${base}.alpha(${alpha})` };
}

/** The builder call for one class without a variant, e.g. `.rounded_3xl()`, or null. */
export function typedCall(cls: string): string | null {
  if (SIMPLE.has(cls)) return `.${snake(cls)}()`;
  let m: RegExpMatchArray | null;
  if ((m = cls.match(/^(p|px|py|pt|pb|pl|pr|gap|w|h|size)-(\d+(?:\.5)?)$/))) return `.${m[1]}(${num(m[2])})`;
  if ((m = cls.match(/^(w|h)-\[(\d+)px\]$/))) return `.${m[1]}_px(${m[2]})`;
  if ((m = cls.match(/^rounded-\[(\d+)px\]$/))) return `.rounded_px(${m[1]})`;
  if ((m = cls.match(/^text-\[(\d+)px\]$/))) return `.text_px(${m[1]})`;
  if ((m = cls.match(/^scale-\[([\d.]+)\]$/))) return `.scale_factor(${m[1]})`;
  if ((m = cls.match(/^(rounded|shadow|blur|backdrop-blur)-([a-z0-9]+)$/))) return `.${snake(m[1])}_${m[2]}()`;
  if ((m = cls.match(/^(opacity|scale)-(\d+)$/))) return `.${m[1]}(${m[2]})`;
  if ((m = cls.match(/^(-?)rotate-(\d+)$/))) return `.rotate(${m[1]}${m[2]})`;
  if ((m = cls.match(/^ring-(\d)$/))) return `.ring_w(${m[1]})`;
  if ((m = cls.match(/^text-(xs|sm|base|lg|xl|2xl|3xl|4xl)$/))) return `.text_${m[1]}()`;
  if ((m = cls.match(/^font-([a-z]+)$/))) return `.font_${m[1]}()`;
  if ((m = cls.match(/^(bg|text|border|ring)-(.+)$/))) {
    const c = colorExpr(m[2]);
    if (!c) return null;
    if (c.kind === 'var') {
      const fn = { bg: 'bg_var', text: 'text_color_var', border: 'border_color_var', ring: 'ring_color_var' }[m[1]]!;
      if (c.alpha === undefined) return `.${fn}("${c.name}")`;
      return `.${fn}_alpha("${c.name}", ${(c.alpha / 100).toFixed(2).replace(/0$/, '')})`;
    }
    const fn = { bg: 'bg', text: 'text_color', border: 'border_color', ring: 'ring_color' }[m[1]]!;
    return `.${fn}(${c.expr})`;
  }
  return null;
}

/** The call for a token with its variant wrapped, e.g. `.hover(|s| s.bg(palette::ZINC_800))`. */
export function typedToken(token: string): string | null {
  const v = splitVariant(token);
  if (!v) return null;
  const call = typedCall(v.cls);
  if (!call) return null;
  if (v.variant === 'base') return call;
  return `.${snake(v.variant)}(|s| s${call})`;
}

/** The whole chain for a class string, one call per line. Unknown classes become comments. */
export function typedChain(classes: string, indent = '    '): string {
  const lines = ['IssStyle::new()'];
  for (const t of classes.split(/\s+/).filter(Boolean)) {
    const call = typedToken(t);
    lines.push(call ? `${indent}${call}` : `${indent}// '${t}' is not drawn by this page's preview`);
  }
  return lines.join('\n');
}
