// One-line Rust calls for the landing page, e.g. `container(player).tw(tw!("p-6 rounded-3xl"))`.
// Used at build time and in the browser, so the first paint and every update match.

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** A class string with one span per class, so a line breaks between classes, never inside one. */
export function classSpans(classes: string, bad: Set<string> = new Set()): string {
  return classes
    .split(/\s+/)
    .filter(Boolean)
    .map((t) => {
      const m = t.match(/^([a-z-]+:)(.+)$/);
      const inner = m ? `<span class="t-var">${esc(m[1])}</span>${esc(m[2])}` : esc(t);
      return `<span class="cls${bad.has(t) ? ' t-bad' : ''}">${inner}</span>`;
    })
    .join(' ');
}

/** `widget.tw(tw!("classes"))` with Rust token colors. */
export function receiptHtml(widget: string, classes: string): string {
  const m = widget.match(/^([a-z_]+)(.*)$/);
  const head = m ? `<span class="t-fn">${esc(m[1])}</span>${esc(m[2])}` : esc(widget);
  return `${head}.<span class="t-fn">tw</span>(<span class="t-mac">tw!</span>(<span class="t-str">"${classSpans(classes)}"</span>))`;
}
