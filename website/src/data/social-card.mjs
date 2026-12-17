// The one social card shared by the landing page and every docs page.
// Rendered by scripts/og/render-og-card.mjs from scripts/og/og-card.html.
// X and Cloudflare cache cards by image URL, so a redesigned card ships under a new
// filename (og-v04.png, and so on) and only this file changes to point at it.
export const SITE_URL = 'https://iss.worldssmalleststudio.com';

export const SOCIAL_CARD = {
  url: `${SITE_URL}/og-v03.png`,
  width: 1200,
  height: 630,
  type: 'image/png',
  alt: 'ISS v0.3: Tailwind CSS for native Rust. A frosted Iced music player widget styled with Tailwind classes, floating over a daylight sky.',
};

/** OG and Twitter image tags in Starlight head-entry form. */
export const socialCardHead = [
  { tag: 'meta', attrs: { property: 'og:image', content: SOCIAL_CARD.url } },
  { tag: 'meta', attrs: { property: 'og:image:type', content: SOCIAL_CARD.type } },
  { tag: 'meta', attrs: { property: 'og:image:width', content: String(SOCIAL_CARD.width) } },
  { tag: 'meta', attrs: { property: 'og:image:height', content: String(SOCIAL_CARD.height) } },
  { tag: 'meta', attrs: { property: 'og:image:alt', content: SOCIAL_CARD.alt } },
  { tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' } },
  { tag: 'meta', attrs: { name: 'twitter:image', content: SOCIAL_CARD.url } },
  { tag: 'meta', attrs: { name: 'twitter:image:alt', content: SOCIAL_CARD.alt } },
];
