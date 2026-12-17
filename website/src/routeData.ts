import { defineRouteMiddleware } from '@astrojs/starlight/route-data';

// Starlight writes og:title and og:description for each docs page but no twitter:title or
// twitter:description. Mirror the page's own og: values so X shows the same title and summary.
const MIRRORS = [
  ['twitter:title', 'og:title'],
  ['twitter:description', 'og:description'],
] as const;

export const onRequest = defineRouteMiddleware((context) => {
  const { head } = context.locals.starlightRoute;
  const metaContent = (key: 'name' | 'property', value: string) =>
    head.find((entry) => entry.tag === 'meta' && entry.attrs?.[key] === value)?.attrs?.content;

  for (const [name, property] of MIRRORS) {
    const content = metaContent('property', property);
    if (typeof content !== 'string' || content === '') continue;
    if (metaContent('name', name) !== undefined) continue;
    head.push({ tag: 'meta', attrs: { name, content }, content: '' });
  }
});
