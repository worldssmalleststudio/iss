import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

function computeWasmVersion() {
  const hash = createHash('sha256');
  let hashedAny = false;
  for (const rel of ['./public/wasm/iss_web_preview.js', './public/wasm/iss_web_preview_bg.wasm']) {
    try {
      const path = fileURLToPath(new URL(rel, import.meta.url));
      hash.update(readFileSync(path));
      hashedAny = true;
    } catch {
      // Fall back to build timestamp if WASM has not been generated yet.
    }
  }
  return hashedAny ? hash.digest('hex').slice(0, 10) : Date.now().toString(36);
}

const wasmVersion = computeWasmVersion();

export default defineConfig({
  site: 'https://iss.worldssmalleststudio.com',
  base: '/',
  outDir: '../docs',
  trailingSlash: 'ignore',
  vite: {
    define: {
      __ISS_WASM_VERSION__: JSON.stringify(wasmVersion),
    },
  },
  integrations: [
    starlight({
      title: 'ISS',
      description: 'Compile-time Tailwind CSS v4 utility classes and typed Rust builders for Iced.',
      logo: {
        light: './src/assets/iss-logo-light.svg',
        dark: './src/assets/iss-logo-dark.svg',
        alt: 'ISS',
        replacesTitle: true,
      },
      favicon: '/favicon.svg',
      components: {
        ThemeSelect: './src/components/ThemeToggle.astro',
        ThemeProvider: './src/components/ThemeProvider.astro',
      },
      social: [
        {
          icon: 'github',
          label: 'GitHub',
          href: 'https://github.com/worldssmalleststudio/iss',
        },
      ],
      customCss: ['./src/styles/custom.css'],
      head: [
        {
          tag: 'link',
          attrs: { rel: 'icon', href: '/favicon.svg', type: 'image/svg+xml' },
        },
        {
          tag: 'link',
          attrs: { rel: 'icon', href: '/favicon.ico', sizes: 'any' },
        },
        {
          tag: 'link',
          attrs: { rel: 'preconnect', href: 'https://fonts.googleapis.com' },
        },
        {
          tag: 'link',
          attrs: { rel: 'preconnect', href: 'https://fonts.gstatic.com', crossorigin: '' },
        },
        {
          tag: 'link',
          attrs: {
            rel: 'stylesheet',
            href: 'https://fonts.googleapis.com/css2?family=Inter:opsz,wght@14..32,400..800&family=JetBrains+Mono:wght@400;500&display=swap',
          },
        },
        {
          tag: 'meta',
          attrs: { property: 'og:type', content: 'website' },
        },
        {
          tag: 'meta',
          attrs: { property: 'og:site_name', content: 'ISS' },
        },
        {
          tag: 'meta',
          attrs: {
            property: 'og:image',
            content: 'https://iss.worldssmalleststudio.com/assets/og-card.png',
          },
        },
        {
          tag: 'meta',
          attrs: { property: 'og:image:width', content: '1200' },
        },
        {
          tag: 'meta',
          attrs: { property: 'og:image:height', content: '630' },
        },
        {
          tag: 'meta',
          attrs: { name: 'twitter:card', content: 'summary_large_image' },
        },
        {
          tag: 'meta',
          attrs: {
            name: 'twitter:image',
            content: 'https://iss.worldssmalleststudio.com/assets/og-card.png',
          },
        },
      ],
      sidebar: [
  {
    "label": "Guides",
    "collapsed": false,
    "items": [
      {
        "label": "Getting Started",
        "slug": "guides/getting-started"
      },
      {
        "label": "Styling Native Widgets",
        "slug": "guides/native-tw"
      },
      {
        "label": "Reusable Styles & .mix()",
        "slug": "guides/reusable-styles"
      },
      {
        "label": "Arbitrary Values & Escape Hatches",
        "slug": "guides/arbitrary-values"
      },
      {
        "label": "Typed Rust Builders",
        "slug": "guides/typed-builders"
      },
      {
        "label": "Troubleshooting & Compiler Errors",
        "slug": "guides/troubleshooting"
      }
    ]
  },
  {
    "label": "Core Concepts",
    "collapsed": false,
    "items": [
      {
        "label": "Styling with Utilities",
        "slug": "core-concepts/styling-with-utilities"
      },
      {
        "label": "Hover, Focus & States",
        "slug": "core-concepts/hover-focus-and-other-states"
      },
      {
        "label": "Responsive & Container Queries",
        "slug": "core-concepts/responsive-design"
      },
      {
        "label": "Dark Mode",
        "slug": "core-concepts/dark-mode"
      },
      {
        "label": "Theme Variables",
        "slug": "core-concepts/theme-variables"
      }
    ]
  },
  {
    "label": "Utilities",
    "collapsed": false,
    "items": [
      {
        "label": "Overview",
        "slug": "utilities"
      },
      {
        "label": "Layout",
        "collapsed": false,
        "items": [
          {
            "label": "aspect-ratio",
            "slug": "utilities/aspect-ratio"
          },
          {
            "label": "columns",
            "slug": "utilities/columns"
          },
          {
            "label": "break-after",
            "slug": "utilities/break-after"
          },
          {
            "label": "break-before",
            "slug": "utilities/break-before"
          },
          {
            "label": "break-inside",
            "slug": "utilities/break-inside"
          },
          {
            "label": "box-decoration-break",
            "slug": "utilities/box-decoration-break"
          },
          {
            "label": "box-sizing",
            "slug": "utilities/box-sizing"
          },
          {
            "label": "display",
            "slug": "utilities/display"
          },
          {
            "label": "float",
            "slug": "utilities/float"
          },
          {
            "label": "clear",
            "slug": "utilities/clear"
          },
          {
            "label": "isolation",
            "slug": "utilities/isolation"
          },
          {
            "label": "object-fit",
            "slug": "utilities/object-fit"
          },
          {
            "label": "object-position",
            "slug": "utilities/object-position"
          },
          {
            "label": "overflow",
            "slug": "utilities/overflow"
          },
          {
            "label": "overscroll-behavior",
            "slug": "utilities/overscroll-behavior"
          },
          {
            "label": "position",
            "slug": "utilities/position"
          },
          {
            "label": "top / right / bottom / left",
            "slug": "utilities/top-right-bottom-left"
          },
          {
            "label": "visibility",
            "slug": "utilities/visibility"
          },
          {
            "label": "z-index",
            "slug": "utilities/z-index"
          }
        ]
      },
      {
        "label": "Flexbox & Grid",
        "collapsed": false,
        "items": [
          {
            "label": "flex-basis",
            "slug": "utilities/flex-basis"
          },
          {
            "label": "flex-direction",
            "slug": "utilities/flex-direction"
          },
          {
            "label": "flex-wrap",
            "slug": "utilities/flex-wrap"
          },
          {
            "label": "flex",
            "slug": "utilities/flex"
          },
          {
            "label": "flex-grow",
            "slug": "utilities/flex-grow"
          },
          {
            "label": "flex-shrink",
            "slug": "utilities/flex-shrink"
          },
          {
            "label": "order",
            "slug": "utilities/order"
          },
          {
            "label": "grid-template-columns",
            "slug": "utilities/grid-template-columns"
          },
          {
            "label": "grid-column",
            "slug": "utilities/grid-column"
          },
          {
            "label": "grid-template-rows",
            "slug": "utilities/grid-template-rows"
          },
          {
            "label": "grid-row",
            "slug": "utilities/grid-row"
          },
          {
            "label": "grid-auto-flow",
            "slug": "utilities/grid-auto-flow"
          },
          {
            "label": "grid-auto-columns",
            "slug": "utilities/grid-auto-columns"
          },
          {
            "label": "grid-auto-rows",
            "slug": "utilities/grid-auto-rows"
          },
          {
            "label": "gap",
            "slug": "utilities/gap"
          },
          {
            "label": "justify-content",
            "slug": "utilities/justify-content"
          },
          {
            "label": "justify-items",
            "slug": "utilities/justify-items"
          },
          {
            "label": "justify-self",
            "slug": "utilities/justify-self"
          },
          {
            "label": "align-content",
            "slug": "utilities/align-content"
          },
          {
            "label": "align-items",
            "slug": "utilities/align-items"
          },
          {
            "label": "align-self",
            "slug": "utilities/align-self"
          },
          {
            "label": "place-content",
            "slug": "utilities/place-content"
          },
          {
            "label": "place-items",
            "slug": "utilities/place-items"
          },
          {
            "label": "place-self",
            "slug": "utilities/place-self"
          }
        ]
      },
      {
        "label": "Spacing",
        "collapsed": false,
        "items": [
          {
            "label": "padding",
            "slug": "utilities/padding"
          },
          {
            "label": "margin",
            "slug": "utilities/margin"
          }
        ]
      },
      {
        "label": "Sizing",
        "collapsed": false,
        "items": [
          {
            "label": "width",
            "slug": "utilities/width"
          },
          {
            "label": "min-width",
            "slug": "utilities/min-width"
          },
          {
            "label": "max-width",
            "slug": "utilities/max-width"
          },
          {
            "label": "height",
            "slug": "utilities/height"
          },
          {
            "label": "min-height",
            "slug": "utilities/min-height"
          },
          {
            "label": "max-height",
            "slug": "utilities/max-height"
          },
          {
            "label": "inline-size",
            "slug": "utilities/inline-size"
          },
          {
            "label": "min-inline-size",
            "slug": "utilities/min-inline-size"
          },
          {
            "label": "max-inline-size",
            "slug": "utilities/max-inline-size"
          },
          {
            "label": "block-size",
            "slug": "utilities/block-size"
          },
          {
            "label": "min-block-size",
            "slug": "utilities/min-block-size"
          },
          {
            "label": "max-block-size",
            "slug": "utilities/max-block-size"
          }
        ]
      },
      {
        "label": "Typography",
        "collapsed": false,
        "items": [
          {
            "label": "font-family",
            "slug": "utilities/font-family"
          },
          {
            "label": "font-size",
            "slug": "utilities/font-size"
          },
          {
            "label": "font-smoothing",
            "slug": "utilities/font-smoothing"
          },
          {
            "label": "font-style",
            "slug": "utilities/font-style"
          },
          {
            "label": "font-weight",
            "slug": "utilities/font-weight"
          },
          {
            "label": "font-stretch",
            "slug": "utilities/font-stretch"
          },
          {
            "label": "font-variant-numeric",
            "slug": "utilities/font-variant-numeric"
          },
          {
            "label": "font-feature-settings",
            "slug": "utilities/font-feature-settings"
          },
          {
            "label": "letter-spacing",
            "slug": "utilities/letter-spacing"
          },
          {
            "label": "line-clamp",
            "slug": "utilities/line-clamp"
          },
          {
            "label": "line-height",
            "slug": "utilities/line-height"
          },
          {
            "label": "list-style-image",
            "slug": "utilities/list-style-image"
          },
          {
            "label": "list-style-position",
            "slug": "utilities/list-style-position"
          },
          {
            "label": "list-style-type",
            "slug": "utilities/list-style-type"
          },
          {
            "label": "text-align",
            "slug": "utilities/text-align"
          },
          {
            "label": "color",
            "slug": "utilities/color"
          },
          {
            "label": "text-decoration-line",
            "slug": "utilities/text-decoration-line"
          },
          {
            "label": "text-decoration-color",
            "slug": "utilities/text-decoration-color"
          },
          {
            "label": "text-decoration-style",
            "slug": "utilities/text-decoration-style"
          },
          {
            "label": "text-decoration-thickness",
            "slug": "utilities/text-decoration-thickness"
          },
          {
            "label": "text-underline-offset",
            "slug": "utilities/text-underline-offset"
          },
          {
            "label": "text-transform",
            "slug": "utilities/text-transform"
          },
          {
            "label": "text-overflow",
            "slug": "utilities/text-overflow"
          },
          {
            "label": "text-wrap",
            "slug": "utilities/text-wrap"
          },
          {
            "label": "text-indent",
            "slug": "utilities/text-indent"
          },
          {
            "label": "tab-size",
            "slug": "utilities/tab-size"
          },
          {
            "label": "vertical-align",
            "slug": "utilities/vertical-align"
          },
          {
            "label": "white-space",
            "slug": "utilities/white-space"
          },
          {
            "label": "word-break",
            "slug": "utilities/word-break"
          },
          {
            "label": "overflow-wrap",
            "slug": "utilities/overflow-wrap"
          },
          {
            "label": "hyphens",
            "slug": "utilities/hyphens"
          },
          {
            "label": "content",
            "slug": "utilities/content"
          }
        ]
      },
      {
        "label": "Backgrounds",
        "collapsed": false,
        "items": [
          {
            "label": "background-attachment",
            "slug": "utilities/background-attachment"
          },
          {
            "label": "background-clip",
            "slug": "utilities/background-clip"
          },
          {
            "label": "background-color",
            "slug": "utilities/background-color"
          },
          {
            "label": "background-image",
            "slug": "utilities/background-image"
          },
          {
            "label": "background-origin",
            "slug": "utilities/background-origin"
          },
          {
            "label": "background-position",
            "slug": "utilities/background-position"
          },
          {
            "label": "background-repeat",
            "slug": "utilities/background-repeat"
          },
          {
            "label": "background-size",
            "slug": "utilities/background-size"
          }
        ]
      },
      {
        "label": "Borders",
        "collapsed": false,
        "items": [
          {
            "label": "border-radius",
            "slug": "utilities/border-radius"
          },
          {
            "label": "border-width",
            "slug": "utilities/border-width"
          },
          {
            "label": "border-color",
            "slug": "utilities/border-color"
          },
          {
            "label": "border-style",
            "slug": "utilities/border-style"
          },
          {
            "label": "outline-width",
            "slug": "utilities/outline-width"
          },
          {
            "label": "outline-color",
            "slug": "utilities/outline-color"
          },
          {
            "label": "outline-style",
            "slug": "utilities/outline-style"
          },
          {
            "label": "outline-offset",
            "slug": "utilities/outline-offset"
          }
        ]
      },
      {
        "label": "Effects",
        "collapsed": false,
        "items": [
          {
            "label": "box-shadow",
            "slug": "utilities/box-shadow"
          },
          {
            "label": "text-shadow",
            "slug": "utilities/text-shadow"
          },
          {
            "label": "opacity",
            "slug": "utilities/opacity"
          },
          {
            "label": "mix-blend-mode",
            "slug": "utilities/mix-blend-mode"
          },
          {
            "label": "background-blend-mode",
            "slug": "utilities/background-blend-mode"
          },
          {
            "label": "mask-clip",
            "slug": "utilities/mask-clip"
          },
          {
            "label": "mask-composite",
            "slug": "utilities/mask-composite"
          },
          {
            "label": "mask-image",
            "slug": "utilities/mask-image"
          },
          {
            "label": "mask-mode",
            "slug": "utilities/mask-mode"
          },
          {
            "label": "mask-origin",
            "slug": "utilities/mask-origin"
          },
          {
            "label": "mask-position",
            "slug": "utilities/mask-position"
          },
          {
            "label": "mask-repeat",
            "slug": "utilities/mask-repeat"
          },
          {
            "label": "mask-size",
            "slug": "utilities/mask-size"
          },
          {
            "label": "mask-type",
            "slug": "utilities/mask-type"
          }
        ]
      },
      {
        "label": "Filters",
        "collapsed": false,
        "items": [
          {
            "label": "filter",
            "slug": "utilities/filter"
          },
          {
            "label": "blur",
            "slug": "utilities/filter-blur"
          },
          {
            "label": "brightness",
            "slug": "utilities/filter-brightness"
          },
          {
            "label": "contrast",
            "slug": "utilities/filter-contrast"
          },
          {
            "label": "drop-shadow",
            "slug": "utilities/filter-drop-shadow"
          },
          {
            "label": "grayscale",
            "slug": "utilities/filter-grayscale"
          },
          {
            "label": "hue-rotate",
            "slug": "utilities/filter-hue-rotate"
          },
          {
            "label": "invert",
            "slug": "utilities/filter-invert"
          },
          {
            "label": "saturate",
            "slug": "utilities/filter-saturate"
          },
          {
            "label": "sepia",
            "slug": "utilities/filter-sepia"
          },
          {
            "label": "backdrop-filter",
            "slug": "utilities/backdrop-filter"
          },
          {
            "label": "backdrop-blur",
            "slug": "utilities/backdrop-filter-blur"
          },
          {
            "label": "backdrop-brightness",
            "slug": "utilities/backdrop-filter-brightness"
          },
          {
            "label": "backdrop-contrast",
            "slug": "utilities/backdrop-filter-contrast"
          },
          {
            "label": "backdrop-grayscale",
            "slug": "utilities/backdrop-filter-grayscale"
          },
          {
            "label": "backdrop-hue-rotate",
            "slug": "utilities/backdrop-filter-hue-rotate"
          },
          {
            "label": "backdrop-invert",
            "slug": "utilities/backdrop-filter-invert"
          },
          {
            "label": "backdrop-opacity",
            "slug": "utilities/backdrop-filter-opacity"
          },
          {
            "label": "backdrop-saturate",
            "slug": "utilities/backdrop-filter-saturate"
          },
          {
            "label": "backdrop-sepia",
            "slug": "utilities/backdrop-filter-sepia"
          }
        ]
      },
      {
        "label": "Tables",
        "collapsed": false,
        "items": [
          {
            "label": "border-collapse",
            "slug": "utilities/border-collapse"
          },
          {
            "label": "border-spacing",
            "slug": "utilities/border-spacing"
          },
          {
            "label": "table-layout",
            "slug": "utilities/table-layout"
          },
          {
            "label": "caption-side",
            "slug": "utilities/caption-side"
          }
        ]
      },
      {
        "label": "Transitions & Animation",
        "collapsed": false,
        "items": [
          {
            "label": "transition-property",
            "slug": "utilities/transition-property"
          },
          {
            "label": "transition-behavior",
            "slug": "utilities/transition-behavior"
          },
          {
            "label": "transition-duration",
            "slug": "utilities/transition-duration"
          },
          {
            "label": "transition-timing-function",
            "slug": "utilities/transition-timing-function"
          },
          {
            "label": "transition-delay",
            "slug": "utilities/transition-delay"
          },
          {
            "label": "animation",
            "slug": "utilities/animation"
          }
        ]
      },
      {
        "label": "Transforms",
        "collapsed": false,
        "items": [
          {
            "label": "backface-visibility",
            "slug": "utilities/backface-visibility"
          },
          {
            "label": "perspective",
            "slug": "utilities/perspective"
          },
          {
            "label": "perspective-origin",
            "slug": "utilities/perspective-origin"
          },
          {
            "label": "rotate",
            "slug": "utilities/rotate"
          },
          {
            "label": "scale",
            "slug": "utilities/scale"
          },
          {
            "label": "skew",
            "slug": "utilities/skew"
          },
          {
            "label": "transform",
            "slug": "utilities/transform"
          },
          {
            "label": "transform-origin",
            "slug": "utilities/transform-origin"
          },
          {
            "label": "transform-style",
            "slug": "utilities/transform-style"
          },
          {
            "label": "translate",
            "slug": "utilities/translate"
          },
          {
            "label": "zoom",
            "slug": "utilities/zoom"
          }
        ]
      },
      {
        "label": "Interactivity",
        "collapsed": false,
        "items": [
          {
            "label": "accent-color",
            "slug": "utilities/accent-color"
          },
          {
            "label": "appearance",
            "slug": "utilities/appearance"
          },
          {
            "label": "caret-color",
            "slug": "utilities/caret-color"
          },
          {
            "label": "color-scheme",
            "slug": "utilities/color-scheme"
          },
          {
            "label": "cursor",
            "slug": "utilities/cursor"
          },
          {
            "label": "field-sizing",
            "slug": "utilities/field-sizing"
          },
          {
            "label": "pointer-events",
            "slug": "utilities/pointer-events"
          },
          {
            "label": "resize",
            "slug": "utilities/resize"
          },
          {
            "label": "scroll-behavior",
            "slug": "utilities/scroll-behavior"
          },
          {
            "label": "scrollbar-color",
            "slug": "utilities/scrollbar-color"
          },
          {
            "label": "scrollbar-width",
            "slug": "utilities/scrollbar-width"
          },
          {
            "label": "scrollbar-gutter",
            "slug": "utilities/scrollbar-gutter"
          },
          {
            "label": "scroll-margin",
            "slug": "utilities/scroll-margin"
          },
          {
            "label": "scroll-padding",
            "slug": "utilities/scroll-padding"
          },
          {
            "label": "scroll-snap-align",
            "slug": "utilities/scroll-snap-align"
          },
          {
            "label": "scroll-snap-stop",
            "slug": "utilities/scroll-snap-stop"
          },
          {
            "label": "scroll-snap-type",
            "slug": "utilities/scroll-snap-type"
          },
          {
            "label": "touch-action",
            "slug": "utilities/touch-action"
          },
          {
            "label": "user-select",
            "slug": "utilities/user-select"
          },
          {
            "label": "will-change",
            "slug": "utilities/will-change"
          }
        ]
      },
      {
        "label": "SVG",
        "collapsed": false,
        "items": [
          {
            "label": "fill",
            "slug": "utilities/fill"
          },
          {
            "label": "stroke",
            "slug": "utilities/stroke"
          },
          {
            "label": "stroke-width",
            "slug": "utilities/stroke-width"
          }
        ]
      },
      {
        "label": "Accessibility",
        "collapsed": false,
        "items": [
          {
            "label": "forced-color-adjust",
            "slug": "utilities/forced-color-adjust"
          }
        ]
      }
    ]
  }
],
    }),
  ],
});
