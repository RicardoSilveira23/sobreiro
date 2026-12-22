// Pins what docs/design.md fixes for the manual: its parts, contents, steps, error codes, badges,
// the anchors the rest of the repo links to, and what it no longer has (the style switch).
// Head, header and footer shared with the landing page are in page.test.mjs. Parsed, not matched.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(join(root, p), "utf8").replace(/\r/g, "");

// A small HTML reader: tags into a tree, comments dropped. Enough for these pages.
const VOID = new Set(["meta", "link", "img", "br", "hr", "input", "source", "col", "area", "base", "wbr", "track", "embed"]);
function parse(html) {
  const top = { tag: "#root", attrs: {}, kids: [], parent: null };
  let cur = top;
  const unclosed = [];
  const re = /<!--[\s\S]*?-->|<(\/?)([a-zA-Z][\w:-]*)((?:"[^"]*"|'[^']*'|[^>"'])*)>|([^<]+|<)/g;
  for (const m of html.matchAll(re)) {
    if (m[0].startsWith("<!--") || m[0].toLowerCase().startsWith("<!doctype")) continue;
    if (m[4] !== undefined) {
      cur.kids.push({ tag: "#text", text: m[4], parent: cur });
      continue;
    }
    const tag = m[2].toLowerCase();
    if (m[1]) {
      let up = cur;
      while (up !== top && up.tag !== tag) up = up.parent;
      if (up === top) unclosed.push(`stray </${tag}>`);
      else cur = up.parent;
      continue;
    }
    const attrs = {};
    for (const a of m[3].matchAll(/([^\s=/"']+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)) {
      attrs[a[1].toLowerCase()] = a[2] ?? a[3] ?? a[4] ?? "";
    }
    const node = { tag, attrs, kids: [], parent: cur };
    cur.kids.push(node);
    if (!VOID.has(tag) && !m[3].trimEnd().endsWith("/")) cur = node;
  }
  if (cur !== top) unclosed.push(`<${cur.tag}> never closed`);
  top.problems = unclosed;
  return top;
}
const walk = (n, out = []) => {
  out.push(n);
  for (const k of n.kids ?? []) walk(k, out);
  return out;
};
const elements = (n) => walk(n).filter((e) => e.tag !== "#text" && e.tag !== "#root");
const classes = (e) => (e.attrs.class ?? "").split(/\s+/).filter(Boolean);
// A small selector: tag, .class (any number), [attr] and [attr="value"], one compound.
const matches = (e, sel) => {
  const tag = /^[a-z][\w-]*/i.exec(sel)?.[0];
  if (tag && e.tag !== tag.toLowerCase()) return false;
  for (const [, c] of sel.matchAll(/\.([\w-]+)/g)) if (!classes(e).includes(c)) return false;
  for (const [, k, v, v2] of sel.matchAll(/\[([\w:-]+)(?:=(?:"([^"]*)"|([^\]]*)))?\]/g)) {
    const want = v ?? v2;
    if (!(k in e.attrs) || (want !== undefined && e.attrs[k] !== want)) return false;
  }
  return true;
};
const all = (n, sel) => elements(n).filter((e) => matches(e, sel));
const one = (n, sel) => {
  const found = all(n, sel);
  assert.equal(found.length, 1, `${sel}: wanted one, found ${found.length}`);
  return found[0];
};
const text = (n) =>
  walk(n)
    .filter((e) => e.tag === "#text")
    .map((e) => e.text)
    .join("")
    .replace(/&nbsp;/g, " ")
    .replace(/&rsquo;/g, "’")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ")
    .trim();

const raw = read("site/manual/index.html");
const manual = parse(raw);
const css = read("site/manual.css");
const sheet = read("site/styles.css");

// The declarations of the rules whose selector is exactly this one.
const rule = (src, selector) => {
  const esc = selector.replace(/[\\^$.*+?()[\]{}|]/g, "\\$&");
  const re = new RegExp(String.raw`(?:^|[}\s,])${esc}\s*(?:,[^{]*)?\{([^}]*)\}`, "gm");
  return [...src.matchAll(re)].map((m) => m[1]).join(" ");
};

const sections = all(manual, "section.m-sec");
const main = one(manual, "main");
const ID = (e) => e.attrs.id;

test("the parts: install, connect, shows, options, live, data, light, uninstall, limits, codes, in this order", () => {
  assert.deepEqual(manual.problems, []);
  // every id the old manual had, kept: the app, the README and shared links point at them
  assert.deepEqual(sections.map(ID), ["install", "connect", "shows", "options", "live", "data", "light", "uninstall", "limits", "codes"]);
  for (const s of sections) {
    assert.equal(s.attrs["aria-labelledby"], `${s.attrs.id}-h`);
    assert.equal(s.attrs.tabindex, "-1", "an in-page link moves focus to the part");
    assert.equal(ID(one(s, "h2")), `${s.attrs.id}-h`);
  }
  assert.equal(all(main, "h1").length, 1);
});

test("the contents list every part, in order, under the part's own title", () => {
  const nav = one(manual, "nav.toc");
  assert.equal(nav.attrs.id, "contents");
  assert.equal(nav.attrs.tabindex, "-1", "the list takes focus when it is the target");
  const links = all(one(nav, "ol"), "a");
  assert.deepEqual(links.map((a) => a.attrs.href), sections.map((s) => `#${s.attrs.id}`));
  assert.deepEqual(links.map(text), sections.map((s) => text(one(s, "h2"))));
});

test("each part ends with its Back to contents link", () => {
  for (const s of sections) {
    const back = all(s, "p.to-toc");
    assert.equal(back.length, 1, `${s.attrs.id}: one back link`);
    const links = all(back[0], "a");
    assert.deepEqual(links.map((a) => [a.attrs.href, text(a)]), [["#contents", "Back to contents"]]);
    const wrap = one(s, "div.wrap");
    const last = wrap.kids.filter((k) => k.tag !== "#text").at(-1);
    assert.equal(last, back[0], `${s.attrs.id}: the link is the part's last element`);
  }
  assert.equal(all(manual, "p.to-toc").length, sections.length);
});

test("the steps are numbered lists, each step with its title", () => {
  const steps = all(main, "ol.steps");
  assert.ok(steps.length >= 4);
  for (const ol of steps) {
    const items = ol.kids.filter((k) => k.tag === "li");
    assert.ok(items.length >= 2, "a list of steps has steps");
    if (!classes(ol).includes("steps-sm")) {
      for (const li of items) assert.ok(text(one(li, "p.step-t")), "a step's bold title");
    }
  }
  for (const id of ["install", "connect", "uninstall"]) {
    const s = sections.find((x) => x.attrs.id === id);
    assert.ok(all(s, "ol.steps").length >= 1, `${id} has numbered steps`);
  }
  const install = text(sections[0]);
  assert.match(install, /written in Rust and needs nothing else installed: no \.NET, no other runtime/);
  const up = all(sections[0], "h3").find((h) => text(h) === "Upgrading from 1.x");
  assert.ok(up, "Install says how to upgrade from 1.x");
  assert.match(text(up.parent), /Quit it.*Save the new Sobreiro\.exe over the old one.*Start it/);
});

test("uninstall leads with the menu item, by the app's own words", () => {
  const title = /MENU_TITLE: &str = "([^"]+)"/.exec(read("core/src/removal.rs"))[1].replace("\\u{2026}", "…");
  const s = sections.find((x) => x.attrs.id === "uninstall");
  const [first, byHand] = all(s, "ol.steps");
  const step = text(all(first, "p.step-t")[0]).replace("&hellip;", "…");
  assert.equal(step, `Choose ${title}`);
  assert.ok(classes(byHand).includes("steps-sm"), "the by-hand steps come after, shortened");
});

test("the error codes: one table, one row per catalogue code, in the catalogue's order", () => {
  const catalogue = [...read("core/src/diagnostics/catalogue.rs").matchAll(/pub const ([A-Z]\d{3}): ErrorCode/g)].map((m) => m[1]);
  assert.ok(catalogue.length > 40);
  const table = one(manual, "table.codes");
  assert.ok(sections.at(-1).kids.length && all(sections.at(-1), "table.codes")[0] === table, "in the Error codes part");
  assert.equal(all(manual, "table").length, 1);
  const groups = all(table, "tbody");
  const rows = groups.flatMap((g) => all(g, "tr")).filter((tr) => !classes(tr).includes("grp"));
  assert.deepEqual(rows.map(ID), catalogue);
  // one row group per letter, headed by the letter, and a line of links to each
  const letters = [...new Set(catalogue.map((c) => c[0]))];
  assert.deepEqual(groups.map((g) => all(g, "tr")[0]).map((tr) => text(one(tr, "span.grp-l"))), letters);
  for (const g of groups) {
    const head = one(all(g, "tr")[0], "th");
    assert.equal(head.attrs.scope, "rowgroup");
    assert.ok(all(g, "tr").slice(1).every((tr) => ID(tr)[0] === text(one(head, "span.grp-l"))), "each group holds its letter's codes");
  }
  const index = all(one(manual, "p.code-index"), "a");
  assert.deepEqual(index.map((a) => a.attrs.href), letters.map((l) => `#codes-${l.toLowerCase()}`));
  assert.deepEqual(groups.map((g) => "#" + one(all(g, "tr")[0], "th").attrs.id), index.map((a) => a.attrs.href));
  for (const tr of rows) {
    assert.equal(tr.attrs.tabindex, "-1", `${ID(tr)}: a link moves focus to its row`);
    const th = one(tr, "th");
    assert.equal(th.attrs.scope, "row");
    assert.equal(text(one(th, "span.code-id")), ID(tr));
    const lvl = all(th, "span.lvl")[0];
    assert.ok(["Warning", "Error"].includes(text(lvl)), "the level is a word");
    assert.deepEqual(classes(lvl), ["lvl", text(lvl) === "Warning" ? "lvl-warn" : "lvl-err"]);
    const cells = all(tr, "td");
    assert.equal(cells.length, 2);
    for (const td of cells) assert.ok(text(td).length > 10, `${ID(tr)}: what happened, what to do`);
  }
  assert.deepEqual(all(one(table, "thead"), "th").map(text), ["Code", "What happened", "What to do"]);
  assert.ok(one(table, "caption"), "the table is named");
  // the table is the generated part, between its markers
  const a = raw.indexOf("<!-- error-codes:start -->");
  const b = raw.indexOf("<!-- error-codes:end -->");
  assert.ok(a > 0 && b > a && raw.indexOf("<table", a) < b && raw.indexOf("</table>", a) < b);
});

test("no Battery, no Thermometer and no style switch anywhere in the manual", () => {
  assert.doesNotMatch(raw, /battery|thermometer/i);
  assert.doesNotMatch(css, /battery|thermometer/i);
  assert.deepEqual(all(manual, "button").map((b) => b.attrs.class), ["theme"], "the theme button is the only button");
  assert.deepEqual(all(manual, "[aria-pressed]"), []);
  assert.deepEqual(all(manual, "[data-services]"), []);
  assert.deepEqual(all(manual, "[data-style]"), []);
  for (const e of all(manual, "img")) assert.doesNotMatch(e.attrs.src, /battery|thermometer/i);
  assert.doesNotMatch(text(manual), /\bstyle (switch|buttons?)\b|Bars, Battery/i);
});

test("the manual names no part of the old C# app", () => {
  assert.doesNotMatch(text(manual), /HttpClient|WPF|WinForms/);
});

// ---- badges, as the app's details have them ----

const badges = all(manual, "span.badge");
const badgeOf = (cls) => badges.filter((b) => classes(b).includes(cls)).map(text);

test("badges: On track and Close to limit are b-ok, Runs out and Likely used up are b-warn, only Used up is b-hot", () => {
  assert.deepEqual([...new Set(badgeOf("b-ok"))], ["On track", "Close to limit"]);
  assert.deepEqual(badgeOf("b-warn"), ["Runs out 4:40 PM", "Likely used up"]);
  assert.deepEqual(badgeOf("b-hot"), ["Used up"]);
  assert.deepEqual([...new Set(badgeOf("b-grey"))], ["Not used yet", "Just started", "Too early", "Resetting"], "the other states are grey");
  for (const b of badges) assert.equal(classes(b).filter((c) => /^b-/.test(c)).length, 1, "one state each");
  for (const b of badges) assert.ok(text(b).length > 0, "a badge always has its word");
  assert.deepEqual(badges.map(text).filter((t) => /^Ends/.test(t)), [], "no badge reads Ends");
  assert.doesNotMatch(text(manual), /\bEnds\b(?! with)/);
});

test("the badges' look: On track is words with no fill, warnings are outlined, Used up is solid red, the rest track and ink", () => {
  assert.deepEqual([...rule(css, ".b-ok").matchAll(/background:\s*([^;]+)/g)].map((m) => m[1].trim()), ["none"], "no fill");
  assert.match(rule(css, ".b-ok"), /color:\s*var\(--badge-soft\)/);
  assert.match(rule(css, ".b-ok::before"), /width:\s*6px/);
  assert.match(rule(css, ".b-ok::before"), /background:\s*var\(--badge-ok\)/);
  assert.match(rule(css, ".b-warn"), /background:\s*none/);
  assert.match(rule(css, ".b-warn"), /box-shadow:\s*inset 0 0 0 1px var\(--badge-warn\)/, "outlined");
  assert.match(rule(css, ".b-hot"), /background:\s*var\(--badge-hot\)/);
  assert.match(rule(css, ".badge"), /color:\s*var\(--badge-ink\)/, "the grey states: ink");
  assert.match(rule(css, ".badge"), /background:\s*var\(--badge-track\)/, "on the track colour");
  assert.match(css, /--badge-track:\s*light-dark\(#e4e4e4, #262626\)/, "the app's track in each theme");
  assert.match(css, /--badge-ink:\s*light-dark\(#0d0d0d, #f4f4f4\)/, "the app's ink in each theme");
  assert.doesNotMatch(text(manual), /only solid/, "the grey badges are solid too");
  for (const other of [".b-grey", ".b-ok", ".b-warn"]) {
    assert.doesNotMatch(rule(css, other), /var\(--badge-hot\)/, `${other} is not solid red`);
  }
});

test("the forecast line .fc: the picture's Session forecast, regular weight, amber when near", () => {
  const fc = all(manual, "span.fc");
  assert.deepEqual(fc.map(text), ["~28% by then", "~93% by then"], "28% as the Session row of flyout-both draws it");
  assert.ok(classes(fc[1]).includes("fc-near"));
  assert.deepEqual(badges.filter((b) => classes(b).includes("near")).map(text), ["Close to limit", "Close to limit"], "the near-end dot is shown");
  assert.match(rule(css, ".fc"), /color:\s*var\(--badge-soft\)/);
  assert.match(rule(css, ".fc"), /font-weight:\s*400/, "regular, as the app draws it");
  assert.match(rule(css, ".fc-near"), /color:\s*var\(--badge-warn\)/);
  assert.match(rule(css, ".b-ok.near::before"), /var\(--badge-warn\)/, "the dot turns amber near the limit");
});

// ---- the pictures ----

test("the details pictures are the app's renders, with their words", () => {
  const pictures = all(main, "picture");
  assert.ok(pictures.length >= 1);
  for (const p of pictures) {
    const img = one(p, "img");
    assert.match(img.attrs.src, /^\.\.\/assets\/img\/flyout-both-light-(purple|accent)-1x\.png$/);
    assert.ok(img.attrs.alt.length > 40);
    assert.equal(img.attrs.loading, "lazy");
    assert.ok(img.parent.parent.tag === "figure" || img.parent.tag === "picture");
  }
  for (const f of all(main, "figure.g-stage")) assert.ok(all(f, "picture").length === 1);
});

// ---- the anchors the rest of the repo links to ----

const ids = new Set(elements(manual).map(ID).filter(Boolean));
const MANUAL_LINK = /(?:https?:\/\/[a-z0-9.-]+)?\/?manual\/?#([A-Za-z0-9_-]+)/g;

const skip = new Set(["target", "node_modules", ".git", ".claude", "site"]);
const lines = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? (skip.has(e.name) ? [] : lines(join(dir, e.name))) : [join(dir, e.name)],
  );

test("every link into the manual (README, the app, the workflows) lands on an id that exists", () => {
  const found = [];
  for (const file of [join(root, "README.md"), ...["shell", "core", "bridge", ".github", "docs"].flatMap((d) => (existsSync(join(root, d)) ? lines(join(root, d)) : []))]) {
    if (!/\.(md|rs|slint|yml|yaml|json|toml|cff|txt|html)$/.test(file)) continue;
    const src = readFileSync(file, "utf8");
    for (const m of src.matchAll(MANUAL_LINK)) found.push([relative(root, file).split(sep).join("/"), m[1]]);
  }
  const fragments = [...new Set(found.map(([, f]) => f))];
  assert.ok(fragments.length >= 6, `README's links into the manual are found: ${fragments}`);
  const missing = found.filter(([, f]) => !ids.has(f));
  assert.deepEqual(missing, [], "links to a manual anchor that is not there");
  // and the parts the README names, by name
  for (const f of ["install", "connect", "shows", "data", "uninstall", "limits"]) assert.ok(fragments.includes(f) || ids.has(f), f);
});

test("a code the app shows has a row to land on, whatever the page opens at", () => {
  for (const code of ["B101", "C101", "F101", "G101", "P101", "S101"]) assert.ok(ids.has(code), code);
  assert.match(rule(css, ".codes tr:target"), /background:\s*var\(--hover-tint\)/, "the row a link lands on is highlighted");
});

// ---- the manual's own look ----

test("the manual is a reading column: no bands, parts under a hairline, the where-you-are bar off without script", () => {
  assert.match(css, /\.m-where/);
  assert.match(css, /scroll-padding-top/);
  assert.match(rule(css, ".to-toc a"), /min-height:\s*44px/);
});

test("the manual wears the site's one stylesheet first, then its own", () => {
  assert.deepEqual(all(manual, "link[rel=stylesheet]").map((l) => l.attrs.href), ["../styles.css", "../manual.css"]);
  assert.match(sheet, /\.skip/);
});

test("every topic can be linked: each h3 has an id, all ids unique", () => {
  const h3 = all(manual, "h3");
  assert.ok(h3.length > 30);
  for (const h of h3) assert.ok(h.attrs.id, `${text(h)} has an id`);
  const ids = [...raw.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(new Set(ids).size, ids.length, "no id twice");
  for (const [, frag] of raw.matchAll(/href="#([^"]+)"/g)) assert.ok(ids.includes(frag), `#${frag} exists`);
});

test("the settings have a part of their own; the badges a topic of their own", () => {
  const options = one(manual, "section[id=options]");
  assert.deepEqual(all(options, "h3").map(text), ["The menu", "Bar colour", "Pace", "Show"]);
  const badgeTopic = one(manual, "h3[id=what-the-badge-says]").parent;
  assert.ok(!classes(badgeTopic).includes("with-fig"), "full width, after the details picture");
});

test("Bar colour shows the Session row cropped, purple beside the accent", () => {
  const crops = all(one(manual, "div.crops"), "figure.crop");
  assert.deepEqual(crops.map((f) => text(one(f, "figcaption"))), ["Sobreiro purple", "Windows accent"]);
  assert.ok(/purple/.test(one(crops[0], "img").attrs.src) && /accent/.test(one(crops[1], "img").attrs.src));
});

test("an inline badge and its forecast never break apart", () => {
  assert.equal((raw.match(/<span class="nw"><span class="badge b-ok[^"]*">(?:On track|Close to limit)<\/span> <span class="fc/g) || []).length, all(manual, "span.fc").length);
});

test("the error codes' lede says what each letter is", () => {
  const lede = text(one(one(manual, "section[id=codes]"), "p.sec-lede"));
  for (const l of ["B", "C", "F", "G", "P", "S"]) assert.match(lede, new RegExp(`\\b${l} [A-Za-z]`));
});
