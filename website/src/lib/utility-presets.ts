import presetData from '../data/utility-presets.json';

/** Stage templates implemented by `crates/iss-web-preview/src/demos/util_preset.rs`. */
export type UtilityPresetKind =
  | 'flex-item'
  | 'flex-box'
  | 'grid-box'
  | 'grid-item'
  | 'box'
  | 'ghost'
  | 'type'
  | 'type-long'
  | 'type-word'
  | 'type-num'
  | 'filter'
  | 'backdrop'
  | 'blend'
  | 'isolate'
  | 'bg-blend'
  | 'mask'
  | 'list'
  | 'table'
  | 'table-caption'
  | 'image'
  | 'svg'
  | 'position'
  | 'stack'
  | 'columns'
  | 'clip'
  | 'persp'
  | 'float'
  | 'clear'
  | 'note';

export interface UtilityPreset {
  /** Pill text. */
  label: string;
  /** Tailwind classes applied to the stage target through `iss::parse_classes`. */
  classes: string;
  /** Behavior sentence for `note` stages. */
  note?: string;
}

export interface UtilityPresetPage {
  kind: UtilityPresetKind;
  /** Extra classes appended to the stage frame or container. */
  frame?: string;
  /** Extra classes appended to the target element base. */
  item?: string;
  /** Extra classes for the non-target flex items. */
  siblings?: string;
  /** Number of cells or items for grid and flex stages. */
  count?: number;
  presets: UtilityPreset[];
}

interface UtilityPresetManifest {
  version: number;
  width: number;
  height: number;
  pages: Record<string, UtilityPresetPage>;
}

const manifest = presetData as unknown as UtilityPresetManifest;

/** Logical canvas size shared by every universal preset stage. */
export const UTILITY_PRESET_SIZE = { width: manifest.width, height: manifest.height } as const;

export const UTILITY_PRESETS: Readonly<Record<string, UtilityPresetPage>> = manifest.pages;

/** Demo id the Rust runtime registers for the universal preset stage. */
export const UTILITY_PRESET_DEMO_ID = 'util-preset';

/** Returns the preset page for a render poster name such as `util-flex-basis.webp`. */
export function presetPageForPoster(poster: string): { slug: string; page: UtilityPresetPage } | null {
  const stem = poster
    .trim()
    .replace(/^\/+/, '')
    .replace(/^renders\/(light|dark)\//, '')
    .replace(/^renders\//, '')
    .replace(/\.webp$/, '');
  if (!stem.startsWith('util-')) return null;
  const slug = stem.slice('util-'.length);
  const page = UTILITY_PRESETS[slug];
  return page ? { slug, page } : null;
}

/**
 * Serializes a page into the plain-text spec read by `PreviewApp::set_preset_spec`. Mirrors
 * `build_spec` in `util_preset.rs`: kind, optional `@frame` / `@item` / `@siblings` / `@count`
 * directives, then one tab-separated `label, classes[, note]` line per preset.
 */
export function buildPresetSpec(page: UtilityPresetPage): string {
  const lines: string[] = [page.kind];
  if (page.frame) lines.push(`@frame ${page.frame}`);
  if (page.item) lines.push(`@item ${page.item}`);
  if (page.siblings) lines.push(`@siblings ${page.siblings}`);
  if (page.count) lines.push(`@count ${page.count}`);
  for (const p of page.presets) {
    const cols = [p.label, p.classes];
    if (p.note) cols.push(p.note);
    lines.push(cols.join('\t'));
  }
  return lines.join('\n');
}
