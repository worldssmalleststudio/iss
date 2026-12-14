// Renders a `tw!("...")` call with one span per class, so the page can highlight the class
// a reader just toggled. Used at build time and in the browser, so both always match.

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const FN_CALLS = new Set(['flex_tw', 'grid_tw', 'row_tw', 'col_tw']);

function classSpan(token: string, hot: Set<string>): string {
  const m = token.match(/^([a-z-]+:)(.+)$/);
  const inner = m ? `<span class="t-var">${esc(m[1])}</span>${esc(m[2])}` : esc(token);
  return `<span class="cls${hot.has(token) ? ' is-hot' : ''}" data-cls="${esc(token)}">${inner}</span>`;
}

function childHtml(child: string): string {
  return /^"/.test(child) ? `<span class="t-str">${esc(child)}</span>` : esc(child);
}

/**
 * What `cargo check` prints for a tw! typo. The layout matches a real run on
 * `let card = container(body)\n        .tw(tw!("..."));` at line 5: the macro emits
 * compile_error! at the call site, so the carets cover the whole tw!(...) call.
 */
export function renderCargoError(classes: string, bad: string, message: string): string {
  const call = `tw!("${classes}")`;
  const i = classes.split(' ').indexOf(bad);
  const tokens = classes.split(' ').map((t, n) => (n === i ? `<span class="t-bad">${esc(t)}</span>` : esc(t)));
  const src = `        .tw(<span class="t-mac">tw!</span>(<span class="t-str">"${tokens.join(' ')}"</span>));`;
  const msg = esc(message).replace(/(\(did you mean )(&#39;|')(.+?)(&#39;|')\?\)/, '$1<span class="t-fix">\'$3\'</span>?)');
  const g = (s: string) => `<span class="t-gut">${s}</span>`;
  return [
    `<span class="t-prompt">$</span> cargo check`,
    `<span class="t-err">error</span><b>: ${msg}</b>`,
    ` ${g('-->')} src/main.rs:5:13`,
    `  ${g('|')}`,
    `${g('5 |')} ${src}`,
    `  ${g('|')}             <span class="t-err">${'^'.repeat(call.length)}</span>`,
    `  ${g('|')}`,
    `  ${g('=')} <b>note</b>: this error originates in the macro \`tw\` (in Nightly builds, run with -Z macro-backtrace for more info)`,
    ``,
    `<span class="t-err">error</span><b>: could not compile \`settings\` (bin "settings") due to 1 previous error</b>`,
  ].join('\n');
}

/** The checked file for the typo panel; line 5 is the line `cargo check` points at. */
export function renderTypoSource(classes: string, bad: string): string {
  const tokens = classes.split(' ').map((t) => (t === bad ? `<span class="t-bad">${esc(t)}</span>` : esc(t)));
  const lines = [
    `<span class="t-kw">use</span> iss::{tw, <span class="t-ty">TwExt</span>};`,
    ``,
    `<span class="t-kw">fn</span> <span class="t-fn">main</span>() {`,
    `    <span class="t-kw">let</span> card = <span class="t-fn">container</span>(body)`,
    `        .<span class="t-fn">tw</span>(<span class="t-mac">tw!</span>(<span class="t-str">"${tokens.join(' ')}"</span>));`,
    `}`,
  ];
  return lines.map((l, i) => `<span class="ln">${i + 1}</span>${l}`).join('\n');
}

/** `container(card).tw(tw!(` or `flex_tw(apps, tw!(` followed by the class string on its own line. */
export function renderTwCall(call: string, child: string, classes: string, hot: Iterable<string> = []): string {
  const hotSet = new Set(hot);
  const body = classes
    .split(/\s+/)
    .filter(Boolean)
    .map((t) => classSpan(t, hotSet))
    .join(' ');
  const head = FN_CALLS.has(call)
    ? `<span class="t-fn">${call}</span>(${childHtml(child)}, <span class="t-mac">tw!</span>(`
    : `<span class="t-fn">${call}</span>(${childHtml(child)}).<span class="t-fn">tw</span>(<span class="t-mac">tw!</span>(`;
  return `${head}\n    <span class="t-str">"${body}"</span>\n))`;
}
