// Pins what SignPath Foundation requires of a project it signs, and the release workflow's signing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(join(root, p), "utf8");

test("the policy page carries SignPath's attribution, roles and privacy", () => {
  const html = read("site/code-signing/index.html");
  assert.match(html, /Free code signing provided by <a href="https:\/\/about\.signpath\.io\/">SignPath\.io<\/a>, certificate by <a href="https:\/\/signpath\.org\/">SignPath Foundation<\/a>/);
  for (const id of ["signing", "roles", "privacy"]) assert.match(html, new RegExp(`<section class="section" id="${id}"`));
  assert.equal((html.match(/<script/g) || []).length, 0);
});

test("every page links the policy as 'Code signing policy'", () => {
  for (const [f, href] of [["site/index.html", "code-signing/"], ["site/manual/index.html", "../code-signing/"], ["site/code-signing/index.html", "./"]]) {
    assert.ok(read(f).includes(`<a href="${href}">Code signing policy</a>`), f);
  }
});

test("the signing job runs only when configured, from a pinned action, on code it did not build", () => {
  const wf = read(".github/workflows/release.yml");
  const job = wf.slice(wf.indexOf("\n  sign:"), wf.indexOf("\n  # Publishes the signed exe"));
  assert.match(job, /vars\.SIGNPATH_ORGANIZATION_ID != ''/);
  assert.match(job, /vars\.SIGNPATH_PROJECT_SLUG != ''/);
  assert.match(job, /signpath\/github-action-submit-signing-request@[0-9a-f]{40} # v3/);
  assert.match(job, /runs-on: windows-latest/);
  assert.ok(!/actions\/checkout|npm|cargo/.test(job), "no checkout, install or build in the signing job");
  assert.ok(!/contents: write/.test(job));
  assert.equal((wf.match(/secrets\.SIGNPATH_API_TOKEN/g) || []).length, 1);
  assert.match(wf, /needs\.sign\.result == 'skipped'/, "an unconfigured sign job still publishes the unsigned exe");
});
