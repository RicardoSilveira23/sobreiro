// The comparison of the releases: generated from docs/baseline.md, and the same there and on the page.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { comparison, cssBlock, docsBlock, METRICS, multiple, outputs, pageSection, readmeBlock, releaseRows, svg } from "./comparison.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const md = readFileSync(join(root, "docs/baseline.md"), "utf8").replace(/\r/g, "");
const page = readFileSync(join(root, "site/index.html"), "utf8").replace(/\r/g, "");
const sheet = readFileSync(join(root, "site/styles.css"), "utf8").replace(/\r/g, "");

// The shares a page's bars name, and the shares the stylesheet gives a length to.
const barShares = (html) => [...new Set([...html.matchAll(/<i data-w="([^"]+)"><\/i>/g)].map((m) => m[1]))];
const ruleShares = (css) => [...css.matchAll(/\.pair i\[data-w="([^"]+)"\]\s*\{\s*--w:\s*([^;]+);\s*\}/g)].map((m) => [m[1], m[2]]);

// A made-up 2.0.0 row, only for building the page as it will look: not 2.0's figures, which come
// from its release row. The date is far off so it can never pass for a measured one.
const ROW_20 = "| 2.0.0 | 2099-01-01 | 7 MB | 29 MB | 1.7 s | 0.06 s | 0.06 s | 9.3 MB | 2.2 MB | 9 ms |";
const without20 = md.replace(/^\| 2\.0\.0 \|.*\n/m, "");
const with20 = without20.replace(/^(\| 1\.1\.0 \| \d{4}-.*\n)/m, `$1${ROW_20}\n`);

// The figures read back: [{ id, slight, title, big, rows: [[label, w, figure], ...] }].
const cards = (html) =>
  [...html.matchAll(/<figure class="m( slight)?" aria-labelledby="([^"]+)"><figcaption id="\2">(.*?)<\/figcaption><p class="big"><b>(.*?)<\/b> (.*?)<\/p><div class="pair">(.*?)<\/div><\/figure>/g)].map(
    ([, slight, id, title, x, word, pair]) => ({
      id,
      slight: Boolean(slight),
      title,
      big: `${x} ${word}`,
      rows: [...pair.matchAll(/<p(?: class="new")?><span>(.*?)<\/span><i data-w="(.*?)"><\/i><em>(.*?)<\/em><\/p>/g)].map((m) => m.slice(1)),
    }),
  );

test("the page and the docs are what docs/baseline.md gives", () => {
  for (const [path, want, have] of outputs()) {
    assert.equal(have, want, `${path} is stale: run node scripts/comparison.mjs`);
  }
});

test("the section sits in main, before the footer", () => {
  const at = ['<main', '<section class="cmp', "</main>", 'class="foot"'].map((s) => page.indexOf(s));
  assert.ok(at.every((n) => n > 0));
  assert.deepEqual(at, [...at].sort((a, b) => a - b));
});

test("the lead carries the table's figures, each in a .n span", () => {
  const rows = releaseRows(md);
  const [mem, cpu] = METRICS.map((m) => (b) => rows.get(b)[m.column].split(" "));
  const n = ([v, u]) => `<span class="n">${v}</span>&nbsp;${u}`;
  assert.ok(
    page.includes(
      `Sobreiro <span class="n">v1.1</span> had already cut idle CPU from ${n(cpu("1.0.0"))} to ${n(cpu("1.1.0"))} an hour; the Rust rewrite, <span class="n">v2.0</span>, took private memory from ${n(mem("1.1.0"))} to ${n(mem("2.0.0"))}.`,
    ),
  );
});

test("the note's machine sentence is what docs/baseline.md says", () => {
  assert.match(md, /measured on one desktop PC running Windows 11 at 100% display scale/);
  assert.match(page, /on one desktop PC with Windows&nbsp;11 at <span class="n">100%<\/span> scale/);
  assert.match(page, /Measured on <span class="n">v2\.0\.0<\/span> against <span class="n">v1\.1<\/span>/);
});

test("without a 2.0 row it builds: the lead on 1.1, no charts, no picture", () => {
  const c = comparison(without20);
  const html = pageSection(c);
  assert.equal(cards(html).length, 0);
  assert.doesNotMatch(html, /class="charts"|v2\.0|Measured on|Bars start at zero/);
  assert.match(html, /<h2 id="cmp">Light on the PC it watches\.<\/h2>/);
  assert.match(html, /<p class="lead">Sobreiro <span class="n">v1\.1<\/span> had already cut idle CPU from <span class="n">14\.9<\/span>&nbsp;s to <span class="n">2\.0<\/span>&nbsp;s an hour\.<\/p>/);
  assert.match(html, /<a class="how" href="[^"]+docs\/baseline\.md">How it is measured<\/a>/);
  assert.equal(svg(c), null);
  assert.match(docsBlock(c), /2\.0\.0, rewritten in Rust, is set against 1\.1 here once its release row is in\./);
});

test("with a 2.0 row: a figure per metric, every figure the table's own, 2.0 against 1.1", () => {
  const c = comparison(with20);
  const rows = releaseRows(with20);
  const shown = cards(pageSection(c));
  assert.deepEqual(
    shown.map((s) => [s.id, s.title]),
    METRICS.map((m) => [m.id, m.title]),
  );
  assert.deepEqual(
    shown.map((s) => s.id),
    ["m-mem", "m-cpu", "m-start", "m-exe"],
  );
  for (const [i, m] of METRICS.entries()) {
    assert.deepEqual(
      shown[i].rows.map((r) => [r[0], r[2]]),
      [
        ["v1.1", rows.get("1.1.0")[m.column]],
        ["v2.0", rows.get("2.0.0")[m.column]],
      ],
      m.title,
    );
  }
  assert.deepEqual(
    shown.map((s) => s.big),
    ["14× less", "1.2× less", "7.8× faster", "18× smaller"],
  );
  assert.match(docsBlock(c), /^\| Private memory \| 96 MB \| 7 MB, 14× less \|$/m);
  assert.match(svg(c), />7 MB<tspan class="x" dx="8">14× less</);
});

test("the bars: data-w shares of the larger, no inline style", () => {
  const html = pageSection(comparison(with20));
  assert.deepEqual(
    cards(html).map((s) => s.rows.map((r) => r[1])),
    [["1", "0.073"], ["1", "0.85"], ["1", "0.128"], ["1", "0.055"]],
  );
  assert.doesNotMatch(html, /style=/);
});

test("slight: a change under 2x, either way, or none", () => {
  const slight = (html) => cards(html).map((s) => s.slight);
  assert.deepEqual(slight(pageSection(comparison(with20))), [false, true, false, false]);
  const slower = with20.replace(/^(\| 2\.0\.0 \| [^|]+\| 7 MB \| [^|]+\| [^|]+\| [^|]+\| )[^|]+/m, "$10.60 s ");
  assert.equal(slight(pageSection(comparison(slower)))[2], true, "1.3x slower");
  const same = with20.replace(/^(\| 2\.0\.0 \| [^|]+\| )7 MB/m, "$196 MB");
  assert.equal(slight(pageSection(comparison(same)))[0], true, "about the same");
  const rows = releaseRows(with20);
  const cpu = METRICS[1].column;
  const zero = with20
    .split("\n")
    .map((l) => (/^\| (1\.1\.0|2\.0\.0) \|/.test(l) ? l.replace(rows.get(l.split("|")[1].trim())[cpu], "0.0 s") : l))
    .join("\n");
  assert.equal(slight(pageSection(comparison(zero)))[1], true, "both zero");
});

test("a 2.0 bar longer than 1.1's scrolls in from 1.1's length", () => {
  assert.doesNotMatch(pageSection(comparison(with20)), /data-from/, "1.1 is the full width today");
  const larger = with20.replace(/^(\| 2\.0\.0 \| [^|]+\| )7 MB/m, "$1192 MB");
  const html = pageSection(comparison(larger));
  assert.match(html, /<p class="new"><span>v2\.0<\/span><i data-w="1" data-from="0\.5"><\/i>/);
  assert.match(cssBlock(comparison(larger)), /\.pair \.new i\[data-from="0\.5"\] \{ --from: 0\.5; \}/);
});

test("the page holds no download button and no mark", () => {
  const html = pageSection(comparison(with20));
  assert.doesNotMatch(html, /class="mn"|Download|rmark|<svg/);
});

test("titles are escaped", () => {
  const c = comparison(with20);
  c.metrics[0] = { ...c.metrics[0], title: 'A <b> & "q"' };
  assert.match(pageSection(c), /<figcaption id="m-mem">A &lt;b&gt; &amp; &quot;q&quot;<\/figcaption>/);
});

test("multiples read as the metric reads", () => {
  const [mem, cpu, start] = METRICS;
  assert.equal(multiple(2.0, 14.9, cpu), "7.5× less");
  assert.equal(multiple(7, 96, mem), "14× less");
  assert.equal(multiple(0.47, 0.4, start), "1.2× slower");
  assert.equal(multiple(96, 97, mem), "about the same");
});

test("a cell that is not a figure stops the build", () => {
  const bad = without20.replace(/^(\| 1\.1\.0 \| [^|]+\| )96 MB/m, "$1not measured");
  assert.doesNotThrow(() => comparison(bad), "memory is not read before 2.0 exists");
  const bad2 = with20.replace(/^(\| 2\.0\.0 \| [^|]+\| )7 MB/m, "$1not measured");
  assert.throws(() => comparison(bad2), /2\.0\.0, Private memory: "not measured"/);
});


test("the README says the same, and shows the picture and table once 2.0 has a row", () => {
  assert.doesNotMatch(readmeBlock(comparison(without20)), /comparison\.svg|\| 2\.0\.0/);
  const r = readmeBlock(comparison(with20));
  assert.match(r, /<img src="docs\/images\/comparison\.svg" width="760" alt="Private memory: 1\.1 96 MB, 2\.0 7 MB\./);
  assert.match(r, /^\| Sobreiro\.exe \| 168\.9 MB \| 9\.3 MB, 18× smaller \|$/m);
  assert.match(r, /^## Why 2\.0 moved to Rust$/m);
});

test("every bar on the page has its rule in the stylesheet, and no rule is left without a bar", () => {
  const rules = ruleShares(sheet);
  assert.ok(rules.length > 0, "site/styles.css holds the generated rules");
  assert.deepEqual([...new Set(rules.map(([w]) => w))].sort(), barShares(page).sort());
  for (const [w, value] of rules) assert.equal(value, w, `a bar's length is its share: ${w}`);
});

test("the rules are one per distinct share, from the same figures as the bars", () => {
  for (const md2 of [with20, without20]) {
    const c = comparison(md2);
    const wanted = barShares(pageSection(c));
    const rules = ruleShares(cssBlock(c)).map(([w]) => w);
    assert.deepEqual(rules.sort(), wanted.sort());
    assert.equal(new Set(rules).size, rules.length, "no share twice");
  }
  assert.deepEqual(ruleShares(cssBlock(comparison(with20))).map(([w]) => w).sort(), ["0.055", "0.073", "0.128", "0.85", "1"].sort());
});

test("the block states no lengths inline: no style attribute reaches the page", () => {
  assert.doesNotMatch(page, /<i [^>]*style=/);
});

test("outputs() covers the stylesheet, and the stylesheet is what the table gives", () => {
  const all = outputs();
  const css = all.find(([path]) => path === "site/styles.css");
  assert.ok(css, "site/styles.css is one of the outputs");
  assert.equal(css[2], css[1], "site/styles.css is stale: run node scripts/comparison.mjs");
  assert.ok(css[1].includes(cssBlock(comparison(md))));
});
