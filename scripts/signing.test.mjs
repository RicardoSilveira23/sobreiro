// Pins what SignPath Foundation requires of a project it signs, and the release workflow's signing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(join(root, p), "utf8");

const POLICY = "https://sobreiro.ricardosilveira.dev/code-signing/";
const wf = read(".github/workflows/release.yml");
// A job's text: from its key to the next job's key.
const job = (name) => {
  const from = wf.indexOf(`\n  ${name}:\n`);
  assert.notEqual(from, -1, `no job ${name}`);
  const next = wf.slice(from + 1).search(/\n  [a-z-]+:\n/);
  return next === -1 ? wf.slice(from) : wf.slice(from, from + 1 + next);
};

test("the policy page carries SignPath's attribution, roles and privacy", () => {
  const html = read("site/code-signing/index.html");
  assert.match(html, /Free code signing provided by <a href="https:\/\/about\.signpath\.io\/">SignPath\.io<\/a>, certificate by <a href="https:\/\/signpath\.org\/">SignPath Foundation<\/a>/);
  for (const id of ["signing", "roles", "privacy"]) assert.match(html, new RegExp(`<section class="section" id="${id}"`));
  assert.equal((html.match(/<script/g) || []).length, 0);
});

test("the home, download and README pages name the 'Code signing policy'", () => {
  for (const [f, href] of [["site/index.html", "code-signing/"], ["site/manual/index.html", "../code-signing/"], ["site/code-signing/index.html", "./"]]) {
    assert.ok(read(f).includes(`<a href="${href}">Code signing policy</a>`), f);
  }
  assert.ok(read("README.md").includes(`[code signing policy](${POLICY})`));
  assert.ok(job("publish").includes(`Code signing policy: ${POLICY}`), "release notes");
});

test("the sign job runs only when configured, from a pinned action, on code it did not build", () => {
  const sign = job("sign");
  assert.match(sign, /vars\.SIGNPATH_ORGANIZATION_ID != ''/);
  assert.match(sign, /vars\.SIGNPATH_PROJECT_SLUG != ''/);
  assert.match(sign, /github\.ref_type == 'tag'/);
  assert.match(sign, /signpath\/github-action-submit-signing-request@[0-9a-f]{40} # v3/);
  assert.match(sign, /runs-on: windows-latest/);
  assert.ok(!/actions\/checkout|npm|cargo|contents: write/.test(sign));
  assert.equal((wf.match(/secrets\.SIGNPATH_API_TOKEN/g) || []).length, 1);
  assert.match(sign, /secrets\.SIGNPATH_API_TOKEN/);
});

test("the signed exe flows from build to sign to publish", () => {
  const build = job("build");
  const id = /\n\s+id: (\w+)\n\s+uses: actions\/upload-artifact@/.exec(build)?.[1];
  assert.ok(id, "the upload step has an id");
  assert.match(build, new RegExp(String.raw`artifact-id: \$\{\{ steps\.${id}\.outputs\.artifact-id \}\}`));
  const sign = job("sign");
  assert.match(sign, /github-artifact-id: \$\{\{ needs\.build\.outputs\.artifact-id \}\}/);
  assert.match(sign, /output-artifact-directory: signed\n/);
  assert.match(sign, /path: signed\/Sobreiro\.exe/);
  assert.match(sign, /name: Sobreiro-signed/);
  const publish = job("publish");
  assert.match(publish, /needs: \[build, sign\]/);
  assert.match(publish, /needs\.build\.result == 'success'/);
  assert.match(publish, /needs\.sign\.result == 'success' \|\| needs\.sign\.result == 'skipped'/);
  assert.match(publish, /name: \$\{\{ needs\.sign\.result == 'success' && 'Sobreiro-signed' \|\| 'Sobreiro-release' \}\}/);
});

test("the sign job waits as long as a hand approval may take, and passes the version", () => {
  const sign = job("sign");
  const wait = Number(/wait-for-completion-timeout-in-seconds: (\d+)/.exec(sign)?.[1]);
  const minutes = Number(/timeout-minutes: (\d+)/.exec(sign)?.[1]);
  assert.ok(wait >= 3600, "the action's default of 10 minutes is too short for an approval");
  assert.ok(minutes * 60 > wait, "the job outlives the wait");
  assert.match(sign, /version: \$\{\{ toJSON\(needs\.build\.outputs\.version\) \}\}/);
  const config = read(".signpath/artifact-configuration.xml");
  assert.match(config, /<parameter name="version" required="true" \/>/);
  assert.match(config, /<pe-file path="Sobreiro\.exe" product-name="Sobreiro" product-version="\$\{version\}">/);
});
