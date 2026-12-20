// Guards the static site: local links and files exist, fragments exist, nothing loads from
// another host, every page carries the strict CSP and no inline script, style or handler, images carry alt/width/height, pages have the basics, and each page's canonical
// link is its own address on the Worker's custom domain (wrangler.jsonc), with the tags a shared
// link's card is made from.
// Usage: node scripts/check-site.mjs [dir]   (default: site)
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, posix, relative, sep } from "node:path";
import { pathToFileURL } from "node:url";

// Vigia's visit counter: the one script this site loads from another host. Its beacon posts to
// the same host (connect-src) or, if the browser refuses that, asks for a pixel (img-src).
export const COUNTER_ORIGIN = "https://count.ricardosilveira.dev";
export const COUNTER_SCRIPT = `${COUNTER_ORIGIN}/count.js`;
export const COUNTER_TAG = `<script defer src="${COUNTER_SCRIPT}"></script>`;

// The policy every page carries: nothing loads from another host but the counter; no inline
// script or style.
export const CSP =
  `default-src 'none'; script-src 'self' ${COUNTER_ORIGIN}; style-src 'self'; img-src 'self' ${COUNTER_ORIGIN}; font-src 'self'; connect-src 'self' ${COUNTER_ORIGIN}; base-uri 'none'; form-action 'none'`;

const OTHER_HOST = /^(https?:)?\/\//i;
const OTHER_SCHEME = /^[a-z][a-z0-9+.-]*:/i;

function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)],
  );
}

const attr = (tag, name) => {
  const m = new RegExp(String.raw`\s${name}\s*=\s*(?:"([^"]*)"|'([^']*)')`, "i").exec(tag);
  return m ? (m[1] ?? m[2]) : null;
};

// True when the file exists with exactly this case in every path segment: Windows and macOS
// match names case-insensitively, the Worker serving the site does not.
function isFileExact(root, target) {
  if (!existsSync(target) || !statSync(target).isFile()) return false;
  let dir = root;
  for (const segment of relative(root, target).split(sep)) {
    if (!readdirSync(dir).includes(segment)) return false;
    dir = join(dir, segment);
  }
  return true;
}

// The file a reference points at (a directory means its index.html), or null when missing.
function resolve(root, fromFile, path) {
  let target = join(dirname(fromFile), path);
  if (path.endsWith("/") || (existsSync(target) && statSync(target).isDirectory())) {
    target = join(target, "index.html");
  }
  return isFileExact(root, target) ? target : null;
}

// Which attributes of which elements make a request.
const REF_ATTRS = {
  link: ["href"],
  a: ["href"],
  script: ["src"],
  img: ["src", "srcset"],
  source: ["src", "srcset"],
  iframe: ["src"],
  video: ["src", "poster"],
  audio: ["src"],
  track: ["src"],
  embed: ["src"],
  object: ["data"],
};

function checkRef(root, file, name, ref, { skipExternal = false } = {}) {
  if (ref === COUNTER_SCRIPT) return [];
  if (OTHER_HOST.test(ref)) return skipExternal ? [] : [`${name}: other host ${ref}`];
  if (OTHER_SCHEME.test(ref)) return []; // mailto:, tel:, data:
  const [withoutFragment, fragment] = ref.split("#");
  const path = withoutFragment.split("?")[0];
  // Relative links keep the pages working from any folder, opened as files too.
  if (path.startsWith("/")) return [`${name}: root-absolute link ${ref}`];
  let target = file;
  if (path) {
    target = resolve(root, file, path);
    if (!target) return [`${name}: missing file ${path}`];
  }
  if (fragment && target.endsWith(".html")) {
    const ids = [...readFileSync(target, "utf8").matchAll(/\sid\s*=\s*["']([^"']+)["']/gi)];
    if (!ids.some((m) => m[1] === fragment)) return [`${name}: missing anchor ${path}#${fragment}`];
  }
  return [];
}

const isCanonical = (tag, rest) => tag === "link" && /^canonical$/i.test(attr(rest, "rel") ?? "");

// The page's own address: index.html is its folder's address.
function checkCanonical(html, name, address) {
  const want = new URL(name.replace(/(^|\/)index\.html$/, "$1"), address).href;
  const found = [...html.matchAll(/<link\b([^>]*)>/gi)]
    .filter(([, rest]) => isCanonical("link", rest))
    .map(([, rest]) => attr(rest, "href"));
  if (!found.length) return [`${name}: missing <link rel="canonical" href="${want}">`];
  return found.filter((href) => href !== want).map((href) => `${name}: canonical ${href}, wanted ${want}`);
}

// The card a pasted link shows: a title, a sentence, the page's own address and a picture this
// site serves. The picture's address is absolute, as the services that draw the card need.
function checkShare(root, html, name, address) {
  const metas = [...html.matchAll(/<meta\b([^>]*)>/gi)].map(([, rest]) => ({
    key: attr(rest, "property") ?? attr(rest, "name"),
    content: attr(rest, "content"),
  }));
  const value = (key) => metas.find((m) => m.key === key)?.content ?? null;
  const problems = [];
  for (const key of ["og:title", "og:description", "og:url", "og:image", "twitter:card"]) {
    if (!value(key)) problems.push(`${name}: missing <meta ${key.startsWith("og:") ? "property" : "name"}="${key}">`);
  }
  const want = new URL(name.replace(/(^|\/)index\.html$/, "$1"), address).href;
  const url = value("og:url");
  if (url && url !== want) problems.push(`${name}: og:url ${url}, wanted ${want}`);
  const image = value("og:image");
  if (image && !(image.startsWith(address) && isFileExact(root, join(root, image.slice(address.length))))) {
    problems.push(`${name}: og:image ${image} is not a file of this site`);
  }
  return problems;
}

// The card's picture needs a description, on the Open Graph tag and the Twitter one.
function checkImageAlt(html, name) {
  const metas = [...html.matchAll(/<meta\b([^>]*)>/gi)].map(([, rest]) => ({
    key: attr(rest, "property") ?? attr(rest, "name"),
    content: attr(rest, "content"),
  }));
  if (!metas.some((m) => m.key === "og:image" && m.content)) return [];
  return ["og:image:alt", "twitter:image:alt"]
    .filter((key) => !metas.some((m) => m.key === key && m.content?.trim()))
    .map((key) => `${name}: missing <meta ${key.startsWith("og:") ? "property" : "name"}="${key}"> (the card's picture needs a description)`);
}

// The strict policy's other half: the page itself holds no inline code or style.
function checkCsp(html, name) {
  const policies = [...html.matchAll(/<meta\b([^>]*)>/gi)]
    .filter(([, rest]) => /^content-security-policy$/i.test(attr(rest, "http-equiv") ?? ""))
    .map(([, rest]) => attr(rest, "content"));
  const problems = [];
  if (!policies.length) problems.push(`${name}: missing <meta http-equiv="Content-Security-Policy" content="${CSP}">`);
  if (!html.includes(COUNTER_TAG)) problems.push(`${name}: missing ${COUNTER_TAG}`);
  for (const p of policies.filter((p) => p !== CSP)) problems.push(`${name}: Content-Security-Policy is "${p}", wanted "${CSP}"`);
  for (const [, tagName, rest] of html.matchAll(/<([a-z][a-z0-9]*)\b([^>]*)>/gi)) {
    const tag = tagName.toLowerCase();
    if (tag === "style") problems.push(`${name}: <style> element: the policy allows only stylesheets from this site`);
    if (tag === "script" && attr(rest, "src") === null) problems.push(`${name}: inline <script>: the policy allows only scripts from this site`);
    const bare = rest.replace(/"[^"]*"|'[^']*'/g, '""');
    for (const [, handler] of bare.matchAll(/\s(on[a-z]+)\s*=/gi)) problems.push(`${name}: inline handler ${handler.toLowerCase()}=`);
    if (attr(rest, "style") !== null) problems.push(`${name}: style attribute: the policy allows no inline style`);
  }
  return problems;
}

// The page without its comments, each cut where a browser ends it: at "-->" or "--!>", at once
// for "<!-->" and "<!--->", and at the end of the file for one that is never closed. One walk
// from the start: what is kept is never searched again, so the text either side of a comment
// stays text, as it does in a browser, even where the two halves read "<!--" together.
function withoutComments(html) {
  let kept = "";
  let at = 0;
  for (;;) {
    const start = html.indexOf("<!--", at);
    if (start < 0) return kept + html.slice(at);
    kept += html.slice(at, start);
    const body = start + 4;
    if (html.startsWith(">", body)) at = body + 1;
    else if (html.startsWith("->", body)) at = body + 2;
    else {
      const end = /--!?>/g;
      end.lastIndex = body;
      const close = end.exec(html);
      if (!close) return kept;
      at = close.index + close[0].length;
    }
  }
}

function checkPage(root, file, name, address) {
  const html = withoutComments(readFileSync(file, "utf8"));
  const problems = [];
  if (address) problems.push(...checkCanonical(html, name, address), ...checkShare(root, html, name, address));
  if (!/<html\b[^>]*\slang\s*=/i.test(html)) problems.push(`${name}: missing <html lang>`);
  if (!/<title\b[^>]*>\s*\S/i.test(html)) problems.push(`${name}: missing <title>`);
  for (const meta of ["viewport", "description"]) {
    if (!new RegExp(String.raw`<meta\b[^>]*\sname\s*=\s*["']${meta}["']`, "i").test(html)) {
      problems.push(`${name}: missing <meta name="${meta}">`);
    }
  }
  problems.push(...checkCsp(html, name), ...checkImageAlt(html, name));
  for (const [, css] of html.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/gi)) {
    problems.push(...checkCssText(root, file, name, css));
  }
  for (const [, tagName, rest] of html.matchAll(/<([a-z][a-z0-9]*)\b([^>]*)>/gi)) {
    const tag = tagName.toLowerCase();
    if (isCanonical(tag, rest)) continue; // an address, not a request: checkCanonical has it
    const refs = [];
    for (const a of REF_ATTRS[tag] ?? []) {
      const value = attr(rest, a);
      if (value === null) continue;
      // srcset is "url 2x, url 1x"; the others are a single url
      refs.push(...(a === "srcset" ? value.split(",").map((c) => c.trim().split(/\s+/)[0]) : [value]));
    }
    for (const ref of refs.filter(Boolean)) {
      problems.push(...checkRef(root, file, name, ref, { skipExternal: tag === "a" }));
    }
    const style = attr(rest, "style");
    if (style) problems.push(...checkCssText(root, file, name, style));
    if (tag === "img") {
      for (const a of ["alt", "width", "height"]) {
        if (attr(rest, a) === null) problems.push(`${name}: img ${attr(rest, "src") ?? "(no src)"} needs ${a}`);
      }
    }
  }
  return problems;
}

// Every reference in a piece of CSS: @import "x" and url(x).
function checkCssText(root, file, name, css) {
  const refs = [
    ...[...css.matchAll(/@import\s+(['"])(.*?)\1/g)].map((m) => m[2]),
    ...[...css.matchAll(/url\(\s*(['"]?)(.*?)\1\s*\)/g)].map((m) => m[2]),
  ];
  return refs
    .filter((ref) => ref && !ref.startsWith("data:"))
    .flatMap((ref) => checkRef(root, file, name, ref));
}

// The site's public address, from the Worker's custom-domain route. wrangler.jsonc keeps its
// comments on lines of their own.
export function siteAddress(config = new URL("../wrangler.jsonc", import.meta.url)) {
  const lines = readFileSync(config, "utf8").split(/\r?\n/).filter((l) => !l.trim().startsWith("//"));
  const domains = (JSON.parse(lines.join("\n")).routes ?? []).filter((r) => r.custom_domain);
  if (domains.length !== 1) throw new Error(`${config}: wanted one custom domain in routes, found ${domains.length}`);
  return `https://${domains[0].pattern}/`;
}

// address: when given, each page must name its own address there as canonical.
export function checkSite(dir, { address } = {}) {
  const files = walk(dir).sort();
  const name = (f) => relative(dir, f).split(sep).join(posix.sep);
  const pages = files.filter((f) => f.endsWith(".html"));
  const sheets = files.filter((f) => f.endsWith(".css"));
  return [
    ...pages.flatMap((f) => checkPage(dir, f, name(f), address)),
    ...sheets.flatMap((f) => checkCssText(dir, f, name(f), readFileSync(f, "utf8"))),
  ];
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const dir = process.argv[2] ?? "site";
  const problems = checkSite(dir, { address: siteAddress() });
  if (problems.length) {
    console.log(problems.join("\n"));
    process.exit(1);
  }
  const pages = walk(dir).filter((f) => f.endsWith(".html")).length;
  console.log(`site ok: ${pages} pages`);
}
