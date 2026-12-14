// Every class pill on the home page wears one of the three sticker colors, by what the
// class does: sky for layout, spacing, sizing and shape, peach for color, butter for
// effects, transforms and anything behind a variant (hover:, dark:, focus-visible:).

export type Tone = 'sky' | 'peach' | 'butter';

const EFFECT = /^(shadow|blur|backdrop|scale|rotate|translate|skew|opacity|grayscale|invert|sepia|brightness|contrast|saturate|hue|drop-shadow|transition|duration|ease|ring|outline|animate)(-|$)/;
const COLOR = /^(bg|from|via|to|fill|stroke|accent|caret|decoration)-/;
const TEXT_COLOR = /^text-(white|black|transparent|current|inherit|\[#|[a-z]+-\d)/;
const BORDER_COLOR = /^border(-[xytrblse])?-(white|black|transparent|current|\[#|[a-z]+-\d)/;

/** The tone of a class string, read from its first class. */
export function toneFor(classes: string): Tone {
  const first = classes.trim().split(/\s+/)[0] ?? '';
  if (first.includes(':')) return 'butter';
  const u = first.replace(/^-/, '');
  if (EFFECT.test(u)) return 'butter';
  if (COLOR.test(u) || TEXT_COLOR.test(u) || BORDER_COLOR.test(u)) return 'peach';
  return 'sky';
}

/** Tab and section accents cycle through the trio in this order. */
export const TONES: Tone[] = ['sky', 'peach', 'butter'];
