// Tiny build-time Rust highlighter for the landing page code panes.
// It knows just enough Rust to color the snippets in src/data/landing.ts.

const KEYWORDS = new Set([
  'use', 'let', 'fn', 'if', 'else', 'match', 'pub', 'const', 'mut', 'move', 'return', 'impl',
  'struct', 'enum', 'for', 'in', 'as', 'self', 'Self', 'true', 'false', 'mod', 'crate', 'ref',
]);

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** Colors variant prefixes such as `hover:` or `dark:` inside a class string. */
function classString(body: string): string {
  return body
    .split(/(\s+)/)
    .map((tok) => {
      if (!tok.trim()) return tok;
      // One span per class so wrapped code breaks between classes, never inside one.
      const m = tok.match(/^((?:[a-z0-9-]+(?:\/[a-z]+)?(?:-\[[^\]]+\])?:)+)(.*)$/);
      if (!m) return `<span class="nw">${esc(tok)}</span>`;
      return `<span class="nw"><span class="t-var">${esc(m[1])}</span>${esc(m[2])}</span>`;
    })
    .join('');
}

export function highlightRust(src: string): string {
  const re =
    /(\/\/[^\n]*)|("(?:[^"\\]|\\.)*")|\b([a-z_][a-z0-9_]*!)|\b([A-Z][A-Za-z0-9_]*)\b|\b(0x[0-9a-fA-F]+|\d+(?:\.\d+)?(?:px|f32)?)\b|\b([a-z_][a-z0-9_]*)(?=\s*\()|\b([a-z_][a-z0-9_]*)\b/g;
  let out = '';
  let last = 0;
  for (const m of src.matchAll(re)) {
    const i = m.index ?? 0;
    out += esc(src.slice(last, i));
    last = i + m[0].length;
    const [all, com, str, mac, ty, num, fn, word] = m;
    if (com) out += `<span class="t-com">${esc(com)}</span>`;
    else if (str) {
      const inner = str.slice(1, -1);
      const looksLikeClasses = /[a-z]-|^[a-z]+(\s|$)/.test(inner) && !/[A-Z]/.test(inner.charAt(0));
      out += `<span class="t-str">"${looksLikeClasses ? classString(inner) : esc(inner)}"</span>`;
    } else if (mac) out += `<span class="t-mac">${esc(mac)}</span>`;
    else if (ty) out += KEYWORDS.has(ty) ? `<span class="t-kw">${ty}</span>` : `<span class="t-ty">${ty}</span>`;
    else if (num) out += `<span class="t-num">${num}</span>`;
    else if (fn) out += KEYWORDS.has(fn) ? `<span class="t-kw">${fn}</span>` : `<span class="t-fn">${fn}</span>`;
    else if (word) out += KEYWORDS.has(word) ? `<span class="t-kw">${word}</span>` : esc(word);
    else out += esc(all);
  }
  out += esc(src.slice(last));
  return out;
}
