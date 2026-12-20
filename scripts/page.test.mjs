// Pins what docs/design.md fixes for the landing page and for what both pages share: the head
// (policy, theme script, fonts, share card), the header and footer, the files the site holds.
// The pages are parsed, not matched as text; the manual's own parts are in manual.test.mjs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, posix, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { COUNTER_ORIGIN, COUNTER_SCRIPT, CSP } from "./check-site.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const site = join(root, "site");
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

const PAGES = { "index.html": "site/index.html", "manual/index.html": "site/manual/index.html" };
const raw = Object.fromEntries(Object.entries(PAGES).map(([k, p]) => [k, read(p)]));
const doc = Object.fromEntries(Object.entries(raw).map(([k, h]) => [k, parse(h)]));
const home = doc["index.html"];
const manual = doc["manual/index.html"];
const pageDir = (name) => posix.dirname(name);

const HEADLINE = "Your Claude Code and Copilot limits, beside the clock.";
const DOWNLOAD = "https://github.com/RicardoSilveira23/sobreiro/releases/latest/download/Sobreiro.exe";

// A PNG's own size, from its header.
const pngSize = (file) => {
  const b = readFileSync(file);
  assert.equal(b.subarray(1, 4).toString(), "PNG", `${file} is a PNG`);
  return [b.readUInt32BE(16), b.readUInt32BE(20)];
};
const imgFile = (name, ref) => join(site, pageDir(name), ref.split("?")[0]);

for (const [name, d] of Object.entries(doc)) {
  test(`${name}: well-formed, one h1, one language, ids unique, labelled sections exist`, () => {
    assert.deepEqual(d.problems, []);
    assert.equal(all(d, "h1").length, 1);
    assert.ok(one(d, "html").attrs.lang);
    const ids = elements(d).map((e) => e.attrs.id).filter(Boolean);
    assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), [], "duplicate ids");
    for (const e of all(d, "[aria-labelledby]")) {
      for (const id of e.attrs["aria-labelledby"].split(/\s+/)) assert.ok(ids.includes(id), `${id} labels ${e.tag}`);
    }
    const skip = one(d, "a.skip");
    assert.ok(ids.includes(skip.attrs.href.slice(1)), "the skip link lands on the main");
    assert.equal(one(d, "main").attrs.id, skip.attrs.href.slice(1));
  });

  test(`${name}: the policy, the theme script before the styles, nothing inline`, () => {
    const head = one(d, "head");
    const csp = all(head, "meta[http-equiv]").filter((m) => /^content-security-policy$/i.test(m.attrs["http-equiv"]));
    assert.deepEqual(csp.map((m) => m.attrs.content), [CSP]);
    const order = head.kids.filter((k) => k.tag === "script" || (k.tag === "link" && k.attrs.rel === "stylesheet"));
    const theme = order.findIndex((k) => k.tag === "script" && k.attrs.src?.endsWith("theme.js"));
    const firstSheet = order.findIndex((k) => k.tag === "link");
    assert.ok(theme >= 0, "theme.js is in the head");
    assert.ok(theme < firstSheet, "theme.js comes before the first stylesheet");
    assert.equal(order[theme].attrs.defer, undefined, "theme.js runs before the first paint");
    assert.deepEqual(all(d, "style"), [], "no <style> element");
    assert.deepEqual(all(d, "script").filter((s) => !s.attrs.src), [], "no inline script");
    for (const e of elements(d)) {
      assert.equal(e.attrs.style, undefined, `no style attribute on <${e.tag}>`);
      assert.deepEqual(Object.keys(e.attrs).filter((a) => /^on/.test(a)), [], `no handler on <${e.tag}>`);
    }
  });

  test(`${name}: a theme colour per scheme and the scheme declared`, () => {
    const colours = all(d, "meta[name=theme-color]").map((m) => m.attrs.media);
    assert.deepEqual(colours.sort(), ["(prefers-color-scheme: dark)", "(prefers-color-scheme: light)"]);
    assert.equal(one(d, "meta[name=color-scheme]").attrs.content, "light dark");
  });

  test(`${name}: fonts are preloaded from the site only, display and text faces, and nothing else`, () => {
    const preloads = all(d, "link[rel=preload]");
    assert.deepEqual(
      preloads.map((l) => [l.attrs.as, l.attrs.type, "crossorigin" in l.attrs, posix.basename(l.attrs.href)]),
      [
        ["font", "font/woff2", true, "bricolage-grotesque-text-opsz-wght.woff2"],
        ["font", "font/woff2", true, "atkinson-hyperlegible-next-text-wght.woff2"],
      ],
    );
    for (const l of preloads) {
      assert.equal(posix.normalize(posix.join(pageDir(name), l.attrs.href)).replace(/[^/]+$/, ""), "assets/fonts/");
      assert.ok(existsSync(imgFile(name, l.attrs.href)), l.attrs.href);
    }
  });

  test(`${name}: the share card's picture is assets/img/og-<n>.png and its alt names the headline`, () => {
    const meta = (key) => all(d, "meta").find((m) => (m.attrs.property ?? m.attrs.name) === key)?.attrs.content;
    const image = meta("og:image");
    const at = /^(https:\/\/[^/]+\/)assets\/img\/og-\d+\.png$/.exec(image ?? "");
    assert.ok(at, `og:image ${image}`);
    assert.ok(existsSync(join(site, image.slice(at[1].length))));
    const [w, h] = pngSize(join(site, image.slice(at[1].length)));
    assert.deepEqual([meta("og:image:width"), meta("og:image:height")], [String(w), String(h)]);
    assert.ok(meta("og:image:alt").includes(HEADLINE), "alt names the headline");
    assert.equal(meta("twitter:image:alt"), meta("og:image:alt"));
    assert.equal(meta("twitter:card"), "summary_large_image");
  });

  test(`${name}: every local png's width and height are its own size`, () => {
    const imgs = all(d, "img").filter((i) => /\.png(\?|$)/.test(i.attrs.src ?? ""));
    assert.ok(imgs.length > 0 || name === "index.html");
    for (const i of imgs) {
      const [w, h] = pngSize(imgFile(name, i.attrs.src));
      assert.deepEqual([i.attrs.width, i.attrs.height], [String(w), String(h)], i.attrs.src);
    }
  });
}

test("both pages share the one og:image and the one alt", () => {
  const og = (d, key) => all(d, "meta").find((m) => (m.attrs.property ?? m.attrs.name) === key).attrs.content;
  for (const key of ["og:image", "og:image:alt", "og:image:width", "og:image:height"]) {
    assert.equal(og(home, key), og(manual, key), key);
  }
});

// The header and the footer, as a reader meets them: tags, classes, words, and links as the site's
// own paths, so the two pages' relative links compare.
const sig = (n, name) =>
  walk(n)
    .map((e) => {
      if (e.tag === "#text") return e.text.replace(/\s+/g, " ").trim();
      const a = { ...e.attrs };
      delete a["aria-current"];
      for (const k of ["href", "src"]) {
        if (a[k] && !/^[a-z][a-z0-9+.-]*:/i.test(a[k]) && !a[k].startsWith("#")) a[k] = posix.join(pageDir(name), a[k]);
      }
      return `<${e.tag} ${JSON.stringify(a)}>`;
    })
    .filter((s) => s !== "")
    .join("");

test("the header: brand home, Manual, GitHub, the theme button", () => {
  for (const [name, d] of Object.entries(doc)) {
    const nav = one(d, "nav.top");
    assert.equal(nav.attrs["aria-label"], "Main");
    const brand = one(nav, "a.brand");
    assert.equal(posix.join(pageDir(name), brand.attrs.href), "./", `${name}: the brand goes home`);
    assert.equal(brand.attrs["aria-label"], "Sobreiro, home");
    assert.equal(text(brand), "Sobreiro");
    const links = all(one(nav, "ul"), "a");
    assert.deepEqual(
      links.map((a) => text(a) || a.attrs["aria-label"]),
      ["Manual", "Sobreiro on GitHub"],
    );
    assert.equal(posix.join(pageDir(name), links[0].attrs.href), "manual/");
    assert.equal(links[0].attrs["aria-current"], name === "manual/index.html" ? "page" : undefined);
    assert.equal(links[1].attrs.href, "https://github.com/RicardoSilveira23/sobreiro");
    assert.ok(links[1].attrs.title, "the GitHub mark has its name as a tooltip");
    const theme = one(nav, "button.theme");
    assert.equal(theme.attrs.type, "button");
    assert.ok(theme.attrs["aria-label"]);
    assert.equal(all(nav, "button").length, 1);
  }
});

test("the header and the footer are the same on both pages", () => {
  const part = (d, sel) => sig(one(d, sel), d === home ? "index.html" : "manual/index.html");
  assert.equal(part(manual, "nav.top"), part(home, "nav.top"));
  assert.equal(part(manual, "footer.foot"), part(home, "footer.foot"));
});

test("the landing page's one h1 is the headline", () => {
  assert.equal(text(one(home, "h1")), HEADLINE);
  assert.ok(one(home, "h1").parent.attrs.class.includes("hero-copy"));
});

test("the download: the release file, in the hero and in the footer", () => {
  const buttons = all(home, "a.paint-btn");
  assert.equal(buttons.length, 2);
  for (const b of buttons) {
    assert.equal(b.attrs.href, DOWNLOAD);
    assert.equal(text(b), "Download Sobreiro.exe");
  }
  assert.ok(buttons[0].parent.attrs.class.includes("hero-copy"));
  assert.deepEqual(all(one(home, "footer.foot"), "a.paint-btn"), [buttons[1]]);
  assert.equal(all(one(manual, "footer.foot"), "a.paint-btn")[0].attrs.href, DOWNLOAD, "and the manual's footer");
  assert.ok(all(one(home, "footer.foot"), "a").some((a) => /\/releases\/latest$/.test(a.attrs.href)));
  assert.match(text(all(home, "p.req")[0]), /about 12 MB/);
  assert.equal(all(home, "p.req").length, 1, "one small line under the hero's button");
});

test("the footer names the manual and the source", () => {
  const links = all(one(home, "footer.foot"), "a").map((a) => [text(a), a.attrs.href]);
  assert.ok(links.some(([t, h]) => t === "Manual" && h === "manual/"));
  assert.ok(links.some(([t, h]) => t === "Source" && h === "https://github.com/RicardoSilveira23/sobreiro"));
});

// The pill's words: lines of text, as drawn.
const pillLines = (p) => all(p, "span.pl-line").map(text);

test("the drawn pill's sample figures: 5h 15%, 7d 45%, AI 17%, resetting 1 Jan", () => {
  const live = all(home, "div.pill[data-pill]");
  assert.equal(live.length, 2, "the hero chip's and the taskbar's");
  for (const p of live) {
    assert.deepEqual(pillLines(p), ["5h 15%", "7d 45%", "AI 17%"]);
    assert.equal(text(one(p, "span.pl-date")), "1 Jan");
    assert.equal(one(p, "i[data-bar]").attrs["data-fill"], "17");
    assert.equal(all(p, "circle.pl-arc").length, 2, "two rings");
  }
  assert.match(live[0].attrs["aria-label"], /session 15%, week 45%.*AI credits 17%.*1 Jan/);
  assert.equal(live[1].attrs["aria-hidden"], "true", "the taskbar's pill is named by the taskbar");
  assert.match(one(home, "div.tb").attrs["aria-label"], /taskbar/);
});

test("the pill's states, each with a word, in the order of a limit coming closer", () => {
  const states = all(one(home, "ul.states"), "li");
  assert.equal(states.length, 4);
  const words = states.map((li) => li.kids.find((k) => k.tag === "b"));
  assert.deepEqual(words.map(text), ["Plenty left", "Getting close", "Nearly out", "Not updating"]);
  assert.deepEqual(words.map(classes), [[], ["w-warn"], ["w-hot"], ["w-stale"]]);
  const levels = ["purple", "warn", "hot", "stale"];
  states.forEach((li, i) => {
    const lines = pillLines(one(li, "span.pill")).map((l) => l.replace(/\*/g, ""));
    const figures = lines.map((l) => Number(/(\d+)%/.exec(l)[1]));
    // a state's colour is a function of the figures: purple below 70, amber from 70, red from 90
    if (levels[i] === "purple") assert.ok(figures.every((f) => f < 70), "purple below 70%");
    if (levels[i] === "warn") assert.ok(figures.every((f) => f >= 70 && f < 90), "amber from 70%");
    if (levels[i] === "hot") assert.ok(figures.every((f) => f >= 90), "red from 90%");
    const marks = all(li, "[data-level]").map((e) => e.attrs["data-level"]);
    assert.ok(marks.every((m) => m === levels[i]), `${levels[i]}: ${marks}`);
    assert.equal(all(li, "span.pl-star").length, levels[i] === "stale" ? 3 : 0, "a last reading's * on each figure");
    assert.equal(one(li, "span.pill").attrs["aria-hidden"], "true");
    // the screen reader's line names the figures, and the colour in words
    const said = text(one(li, "span.vh"));
    for (const f of lines) assert.ok(said.includes(f.replace(/ (\d+)%/, " $1%")), `${said} names ${f}`);
  });
  assert.equal(classes(one(states[3], "span.pill")).includes("stale"), true);
  assert.match(text(states[0]), /below 70%/);
  assert.match(text(states[1]), /from 70%/);
  assert.match(text(states[2]), /from 90%/);
  assert.match(text(states[3]), /marked \*/);
});

test("the details: a picture, dark source and light img from the app's own renders, with their real size", () => {
  const stage = one(home, "figure.g-stage");
  const picture = one(stage, "picture");
  const source = one(picture, "source");
  const img = one(picture, "img");
  assert.equal(picture.kids.filter((k) => k.tag !== "#text")[0], source, "the source comes first");
  assert.match(source.attrs.media, /prefers-color-scheme: dark/);
  assert.ok("data-theme-source" in source.attrs);
  assert.equal(img.attrs.loading, "lazy");
  assert.ok(img.attrs.alt.length > 40, "the alt text says what is drawn");
  const set = (theme, e, attr) =>
    Object.fromEntries(
      e.attrs[attr].split(",").map((c) => c.trim().split(/\s+/)).map(([url, d]) => [d, url]),
    );
  for (const [theme, e] of [["dark", source], ["light", img]]) {
    const srcset = set(theme, e, "srcset");
    assert.deepEqual(srcset, {
      "1x": `assets/img/flyout-both-${theme}-purple-1x.png`,
      "2x": `assets/img/flyout-both-${theme}-purple-2x.png`,
    });
    const [w, h] = pngSize(join(site, srcset["1x"]));
    assert.deepEqual(pngSize(join(site, srcset["2x"])), [2 * w, 2 * h], "the 2x render is twice the 1x");
    assert.deepEqual([e.attrs.width, e.attrs.height], [String(w), String(h)], `${theme} width and height`);
  }
  assert.equal(img.attrs.src, "assets/img/flyout-both-light-purple-1x.png");
  assert.match(img.attrs.alt, /Session 15%.*Weekly 45%.*AI credits 17%/);
});

test("the sections come in the design's order", () => {
  const main = one(home, "main");
  const positions = ["ul.states", "figure.g-stage", "section.sends"].map((sel) => {
    const el = one(main, sel);
    return walk(home).indexOf(el);
  });
  assert.deepEqual(positions, [...positions].sort((a, b) => a - b));
  assert.ok(walk(home).indexOf(one(home, "footer.foot")) > positions[2]);
});

test("the comparison sits between its markers in the manual, whole and once, and not on the landing page", () => {
  const html = raw["manual/index.html"];
  const open = [...html.matchAll(/<!-- comparison: [^>]*-->/g)];
  const close = [...html.matchAll(/<!-- \/comparison -->/g)];
  assert.equal(open.length, 1);
  assert.equal(close.length, 1);
  assert.ok(open[0].index < close[0].index);
  const between = html.slice(open[0].index + open[0][0].length, close[0].index);
  const d = parse(between);
  assert.deepEqual(d.problems, []);
  const cmp = one(d, "div.cmp");
  assert.equal(all(d, "section").length, 0, "the manual part around it is the section");
  assert.equal(text(one(cmp, "h2")), "How light it is");
  assert.equal(all(cmp, "figure.m").length, 4);
  assert.equal(all(manual, "div.cmp").length, 1, "once in the manual");
  assert.equal(all(home, ".cmp").length, 0, "not on the landing page");
  assert.doesNotMatch(raw["index.html"], /<!-- comparison/);
  for (const f of all(cmp, "figure.m")) {
    assert.equal(all(f, "i[data-w]").length, 2, "1.1 and 2.0, one bar each");
    assert.equal(all(f, "i[data-w]")[0].attrs["data-w"], "1", "the longer bar is the whole scale");
  }
});

test("the sends section names both addresses and nothing else", () => {
  const flow = one(home, "figure.flow");
  const t = text(one(flow, "figcaption"));
  assert.match(t, /api\.anthropic\.com\/api\/oauth\/usage/);
  assert.match(t, /api\.github\.com\/copilot_internal\/user/);
  assert.equal(one(flow, "div.flow-map").attrs["aria-hidden"], "true");
  assert.match(text(one(home, "div.caveat")), /Before you install:.*If Windows warns:/);
  assert.match(text(one(home, "div.flow-map")), /Nothing else/);
});

test("the landing page and the README say GitHub is asked once for each sign-in, not once", () => {
  const said = [
    text(one(home, "div.sends-head")),
    text(one(one(home, "figure.flow"), "figcaption")),
    sectionOf("What it reads and sends").replace(/\s+/g, " "),
  ];
  for (const t of said) {
    assert.doesNotMatch(t, /one request to each/i);
    assert.match(t, /up to five (to GitHub|times), one sign-in at a time, until one has a credit budget/);
  }
});

test("the landing page has no flyout style switch and names no removed style", () => {
  assert.doesNotMatch(text(home) + raw["index.html"], /battery|thermometer/i);
  assert.deepEqual(all(home, "button").map((b) => b.attrs.class), ["theme", "play"]);
});

// ---- the files the site holds ----

const files = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)]));
const siteFiles = files(site).map((f) => relative(site, f).split(sep).join("/"));

test("every woff2 has its OFL text beside it", () => {
  const norm = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, "");
  const fonts = siteFiles.filter((f) => f.startsWith("assets/fonts/"));
  const licences = fonts.filter((f) => /\/OFL-[^/]+\.txt$/.test(f)).map((f) => norm(f.replace(/.*OFL-|\.txt$/g, "")));
  const faces = fonts.filter((f) => f.endsWith(".woff2"));
  assert.ok(faces.length > 0);
  for (const f of faces) {
    const stem = norm(posix.basename(f, ".woff2"));
    assert.ok(licences.some((l) => stem.startsWith(l)), `${f} has no OFL-<Face>.txt`);
  }
  for (const f of fonts) assert.match(f, /\.(woff2|txt)$/, `${f}: a face is woff2, a licence is txt`);
});

test("every font the stylesheets load is on the site, from assets/fonts", () => {
  for (const sheet of ["site/styles.css", "site/manual.css"]) {
    for (const [, url] of read(sheet).matchAll(/@font-face[^}]*?url\(\s*["']?([^"')]+)/g)) {
      assert.match(url, /^assets\/fonts\/[^/]+\.woff2$/, `${sheet}: ${url}`);
      assert.ok(existsSync(join(site, url)), url);
    }
  }
});

// What references what: html (src, href, srcset), css (url, @import) and the scripts' own paths.
function referenced() {
  const out = new Set(["favicon.ico"]);
  const add = (from, ref) => {
    if (!ref || /^([a-z][a-z0-9+.-]*:|#|\/\/)/i.test(ref)) return;
    let p = posix.normalize(posix.join(pageDir(from), ref.split("#")[0].split("?")[0]));
    if (p === "." || p.endsWith("/")) p = posix.join(p === "." ? "" : p, "index.html");
    out.add(p);
  };
  for (const f of siteFiles) {
    const src = read(`site/${f}`.replace(/\\/g, "/"));
    if (f.endsWith(".html")) {
      for (const e of elements(parse(src))) {
        for (const a of ["src", "href", "poster", "data"]) add(f, e.attrs[a]);
        // the share card's picture is named by its address on the site
        if (e.tag === "meta" && e.attrs.property === "og:image") add("index.html", e.attrs.content.replace(/^https:\/\/[^/]+\//, ""));
        for (const c of (e.attrs.srcset ?? "").split(",")) add(f, c.trim().split(/\s+/)[0]);
      }
    } else if (f.endsWith(".css")) {
      for (const [, u] of src.matchAll(/url\(\s*["']?([^"')]+)/g)) add(f, u);
      for (const [, u] of src.matchAll(/@import\s+["']([^"']+)/g)) add(f, u);
    } else if (f.endsWith(".js")) {
      // A path a script builds from a literal prefix ("assets/img/flyout-both-" + theme): a prefix.
      for (const [, u] of src.matchAll(/["'](assets\/[\w./-]+)["']?/g)) out.add(`${u}*`);
    }
  }
  return out;
}

test("no file under site/ that nothing references (the favicon apart)", () => {
  const refs = referenced();
  const prefixes = [...refs].filter((r) => r.endsWith("*")).map((r) => r.slice(0, -1));
  const unused = siteFiles.filter((f) => !refs.has(f) && !prefixes.some((p) => f.startsWith(p)) && !/\/OFL-[^/]+\.txt$/.test(f));
  assert.deepEqual(unused, []);
  const missing = [...refs].filter((r) => !r.endsWith("*") && !siteFiles.includes(r));
  assert.deepEqual(missing, [], "referenced and not there");
});

test("every page loads the visit counter, deferred, and the policy lets it reach its own host only", () => {
  for (const [name, d] of Object.entries(doc)) {
    const counter = all(d, "script").filter((s) => s.attrs.src === COUNTER_SCRIPT);
    assert.equal(counter.length, 1, `${name}: one counter script`);
    assert.ok("defer" in counter[0].attrs, `${name}: the counter is deferred`);
    const csp = all(one(d, "head"), "meta[http-equiv]").find((m) => /^content-security-policy$/i.test(m.attrs["http-equiv"])).attrs.content;
    const directive = (n) => csp.split(";").map((x) => x.trim().split(/\s+/)).find(([k]) => k === n).slice(1);
    for (const n of ["script-src", "connect-src", "img-src"]) assert.ok(directive(n).includes(COUNTER_ORIGIN), `${name}: ${n} allows the counter`);
    assert.deepEqual(directive("default-src"), ["'none'"]);
    assert.ok(!/cloudflareinsights/i.test(csp), `${name}: no Cloudflare Web Analytics in the policy`);
    assert.ok(!/cloudflareinsights/i.test(read(PAGES[name])), `${name}: no Cloudflare beacon in the page`);
  }
});

test("the manual links the stylesheet and script the design names", () => {
  const sheets = all(manual, "link[rel=stylesheet]").map((l) => l.attrs.href);
  assert.deepEqual(sheets, ["../styles.css", "../manual.css"]);
  assert.deepEqual(all(home, "link[rel=stylesheet]").map((l) => l.attrs.href), ["styles.css"]);
  assert.deepEqual(all(manual, "script").map((s) => s.attrs.src), ["../theme.js", "../manual.js", COUNTER_SCRIPT]);
  assert.deepEqual(all(home, "script").map((s) => s.attrs.src), ["theme.js", "main.js", COUNTER_SCRIPT]);
  assert.ok("defer" in all(home, "script")[1].attrs && "defer" in all(manual, "script")[1].attrs);
});

test("the stylesheet's themes come from tokens: light-dark(), and a switch for each theme", () => {
  const css = read("site/styles.css");
  assert.match(css, /color-scheme:\s*light dark/);
  assert.match(css, /:root\[data-theme="light"\]/);
  assert.match(css, /:root\[data-theme="dark"\]/);
  assert.match(css, /--g-close:\s*light-dark\(/);
});

test("the ending names the plans, the Copilot ones as the key does", () => {
  assert.match(text(one(one(home, "footer.foot"), "p.note")), /Needs Windows 11 and either Claude Code on Pro, Max or Ultra, or GitHub Copilot Pro, Business or Enterprise\./);
  assert.match(text(one(home, "dl.key")), /Pro, Business or Enterprise/);
});

test("the details' words come before the picture in reading order", () => {
  const details = one(home, ".details");
  const kids = details.kids.filter((k) => k.tag !== "#text");
  assert.ok(classes(kids[0]).includes("details-copy"));
  assert.ok(classes(kids[1]).includes("g-stage"));
});

test("the key names the plans for each row; the hero says lightweight", () => {
  const rows = all(one(home, "dl.key"), "dd").map(text);
  assert.match(rows[0], /session, with Pro, Max or Ultra/);
  assert.match(rows[1], /week, with Pro, Max or Ultra/);
  assert.match(rows[2], /with Pro, Business or Enterprise/);
  assert.match(text(one(home, "p.lede")), /^A lightweight tray app/);
});

test("the lede takes the hero column, not its own text width, so Safari keeps its first line whole", () => {
  assert.match(read("site/styles.css"), /^\.lede \{ justify-self: stretch;/m);
});

test("the caveat says how to take it off, linking the manual", () => {
  const cav = one(home, "div.caveat");
  assert.match(text(cav), /Disconnect from Claude Code puts your status line back/);
  assert.match(text(cav), /untick Start with Windows, quit, and delete the file and its data folder/);
  assert.ok(all(cav, "a").some((a) => a.attrs.href === "manual/#uninstall"));
});

test("the bands alternate: states, details, sends", () => {
  const bands = all(home, "section").filter((s) => classes(s).includes("band")).map((s) => classes(s).find((c) => /^band-/.test(c)));
  for (let i = 1; i < bands.length; i++) assert.notEqual(bands[i], bands[i - 1], "two bands in a row share a ground");
});

test("links in running text are padded to a 44px target", () => {
  assert.match(read("site/styles.css"), /\.req a, \.foot \.note a, \.fine a, \.caveat a \{ padding-block: 12px; margin-block: -12px; \}/);
  assert.match(read("site/manual.css"), /\.manual p a, \.manual li a, \.manual dd a, \.manual td a \{ padding-block: 12px; margin-block: -12px; \}/);
});

// ---- the README: the same face as the landing page, in GitHub's form ----

const readme = read("README.md");
const readmeDoc = parse(readme);
const sections = [...readme.matchAll(/^## (.+)$/gm)].map((m) => m[1]);
const sectionOf = (title) => readme.split(/^## /m).find((s) => s.startsWith(`${title}\n`)) ?? "";

test("the README opens with the landing page's headline, lede and requirement line", () => {
  const lead = all(readmeDoc, "p").find((p) => all(p, "b").some((b) => text(b) === HEADLINE));
  assert.ok(lead, "the headline, in bold, under the name");
  const lines = lead.kids.filter((k) => k.tag !== "br").map(text).filter(Boolean);
  // The lede's line break is a space in the README's one line; its Rust logo is the landing page's alone.
  const lede = one(home, "p.lede");
  const ledeLine = text({ ...lede, kids: lede.kids.map((k) => (k.tag === "br" ? { tag: "#text", text: " ", kids: [] } : k)) });
  assert.deepEqual(lines, [text(one(home, "h1")), ledeLine, text(one(home, "p.req"))]);
  assert.ok(all(readmeDoc, "a").some((a) => a.attrs.href === DOWNLOAD && text(a) === "Download Sobreiro.exe"), "the same download");
});

test("the README's parts come in their order, and its links land on its headings", () => {
  const order = ["Run it", "What it shows", "What it reads and sends", "Why Sobreiro", "How light it is", "Known limits", "Building from source", "Layout"];
  assert.deepEqual(sections.filter((s) => order.includes(s)), order);
  assert.ok(readme.indexOf("> [!NOTE]") < readme.indexOf("## Run it"), "the caveat comes first");
  const slug = (h) => h.toLowerCase().replace(/[^\w\s-]/g, "").replace(/\s/g, "-");
  const anchors = new Set(sections.map(slug));
  for (const [, f] of readme.matchAll(/href="#([^"]+)"/g)) assert.ok(anchors.has(f), `#${f}`);
  assert.match(read("SECURITY.md"), /\(README\.md#what-it-reads-and-sends\)/, "SECURITY.md points at the section");
});

test("the README's pictures are files in the repo, each with words for what it shows", () => {
  const imgs = all(readmeDoc, "img").filter((i) => !/^https:/.test(i.attrs.src));
  assert.ok(imgs.length >= 6, "the mark, the details and the taskbar, and a row of three");
  for (const i of imgs) {
    assert.ok(existsSync(join(root, i.attrs.src)), i.attrs.src);
    assert.ok((i.attrs.alt ?? "").length > 20, `${i.attrs.src} says what it shows`);
  }
  for (const s of all(readmeDoc, "source")) assert.ok(existsSync(join(root, s.attrs.srcset)), s.attrs.srcset);
  for (const f of readdirSync(join(root, "docs/images"))) assert.ok(readme.includes(`docs/images/${f}`), `docs/images/${f} is used`);
  assert.ok(readme.includes(all(home, "img").find((i) => i.attrs.id === "panel-img").attrs.src.replace("-1x", "-2x").replace("assets/", "site/assets/")), "the hero is the landing page's details");
});

test("the README's pill reads as the site's, and Claude Code comes before Copilot", () => {
  const shows = sectionOf("What it shows");
  for (const f of ["5h 15%", "7d 45%", "AI 17%"]) assert.ok(shows.includes(`\`${f}\``), f);
  for (const [, dt, dd] of all(one(home, "dl.key"), "div").map((d) => [null, text(one(d, "dt")), text(one(d, "dd"))])) {
    assert.ok(shows.includes(`**${dt}:** ${dd.replace(/’/g, "'")}`), `the key's ${dt}`);
  }
  for (const [name, t] of [["README.md", readme], ...Object.entries(raw)]) assert.doesNotMatch(t, /Copilot(,| and| or) Claude Code/, name);
});

test("the README's summary of what it reads and sends keeps every fact on tokens and addresses", () => {
  const data = sectionOf("What it reads and sends");
  for (const want of [
    "`GET https://api.anthropic.com/api/oauth/usage`",
    "`GET https://api.github.com/copilot_internal/user`",
    "only the access token in `.credentials.json`",
    "`COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN`",
    "`gh auth token --hostname github.com`",
    "never stored, logged or renewed",
    "no telemetry, no update checks",
    "only the `rate_limits` fields and the time",
    "`settings.json`, `statusLine`",
    "](https://sobreiro.ricardosilveira.dev/manual/#data)",
  ]) assert.ok(data.includes(want), want);
  assert.equal([...data.matchAll(/https:\/\/api\.[\w.]+/g)].map((m) => m[0]).sort().join(" "), "https://api.anthropic.com https://api.github.com");
});
