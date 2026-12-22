<p align="center">
  <img src="site/assets/img/sobreiro-mark.svg" alt="The Sobreiro mark: two white rings on purple, a cross-section of a cork oak's trunk" width="96" height="96">
</p>

<h1 align="center">Sobreiro</h1>

<p align="center">
  <b>Your Claude Code and Copilot limits, beside the clock.</b><br>
  A lightweight tray app for Windows 11. Built with Rust.<br>
  Free and open source, about 12 MB.
</p>

<p align="center">
  <a href="https://github.com/RicardoSilveira23/sobreiro/actions/workflows/ci.yml"><img src="https://github.com/RicardoSilveira23/sobreiro/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-6f4df6" alt="GPL-3.0 licence"></a>
</p>

<p align="center">
  <a href="https://github.com/RicardoSilveira23/sobreiro/releases/latest/download/Sobreiro.exe"><b>Download Sobreiro.exe</b></a> ·
  <a href="https://sobreiro.ricardosilveira.dev/">Site</a> ·
  <a href="https://sobreiro.ricardosilveira.dev/manual/">Manual</a> ·
  <a href="#what-it-reads-and-sends">What it sends</a> ·
  <a href="#building-from-source">Building</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/img/flyout-both-dark-purple-2x.png">
    <img src="site/assets/img/flyout-both-light-purple-2x.png" width="330" height="512" alt="The details, as the app draws them: Session 15% used, on track, about 28% by then; Weekly 45% used, on track, about 80% by then; AI credits 17% used, on track, about 53% by then, 2,550 of 15,000 credits.">
  </picture>
  <br>
  <img src="site/assets/img/taskbar-tray-and-pill.png" width="441" height="48" alt="The right end of a dark taskbar: the pill with 5h 15%, 7d 45% and AI 17%, then the tray icons and the clock.">
</p>

> [!NOTE]
> Before you install: both addresses Sobreiro asks are undocumented and can change, and
> Anthropic's terms don't allow third-party apps to use Claude sign-ins. If that matters to you,
> don't install it. When something breaks or reads wrong, please
> [open an issue](https://github.com/RicardoSilveira23/sobreiro/issues).

## Run it

Download it, open it. The pill appears beside the clock.

1. **Download** [`Sobreiro.exe`](https://github.com/RicardoSilveira23/sobreiro/releases/latest/download/Sobreiro.exe),
   one file, from the [latest release](https://github.com/RicardoSilveira23/sobreiro/releases/latest).
2. **Run Sobreiro.exe.** The pill appears beside the clock and fills in within seconds while the
   Copilot CLI, `gh` or Claude Code is signed in.
3. **Keep the tray icon in view.** On Windows 11 a new tray icon starts in the overflow (`^`).
   Drag it onto the taskbar.

Needs Windows 11 and either Claude Code on Pro, Max or Ultra, or GitHub Copilot Pro, Business
or Enterprise. For Copilot, sign in with the Copilot CLI or `gh auth login`: Sobreiro doesn't read
the sign-in VS Code or Visual Studio keeps.

If Windows warns: until the app is signed, Windows may name an unknown publisher. Choose More
info, then Run anyway. The manual's [Install](https://sobreiro.ricardosilveira.dev/manual/#install)
has the rest, upgrades included, and [Uninstall](https://sobreiro.ricardosilveira.dev/manual/#uninstall)
takes it off again.

## What it shows

Three numbers, never behind a hover.

- **5h:** Claude Code's session, with Pro, Max or Ultra. The outer ring.
- **7d:** Claude Code's week, with Pro, Max or Ultra. The inner ring.
- **AI:** Copilot's monthly AI credits, with Pro, Business or Enterprise. Above the reset date,
  with a small level bar.

The pill is a block for each service, just left of the tray icons: Claude Code's `5h 15%` above
`7d 45%`, then two rings; Copilot's `AI 17%` above the reset date, then the bar. A ring or the bar
is purple below 70% (plenty left), amber from 70% (getting close) and red from 90% (nearly out). When
a service's numbers have stopped, its block keeps its last figures, each followed by `*`, and turns
grey. Each service also has a tray icon: two rings for Claude Code, one for Copilot.

**Click for the details.** A click on the pill shows what's used and whether you're on track. Each
bar fills with what is used, and a badge says how it is going:

- **On track** means the limit lasts until it resets, at this rate. The line under it is how much
  you'll have used by then, and a grey tick on the bar marks the same place.
- **Close to limit** takes its place when that forecast reaches 90% or more, and the line and the
  badge's dot turn amber.
- **Runs out 9:15 PM** means it would run out first, at that time; an amber mark at the bar's end
  takes the tick's place. Other badges are Likely used up, Used up, Not used yet, Just started, Too
  early and Resetting.
- With Live usage, a model that has a weekly limit of its own gets a row under Weekly, such as
  **Weekly · Fable**.
- When Copilot's reading isn't live, a line says where it comes from, such as the Copilot CLI's
  cache.

<table>
  <tr>
    <td valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/readme-near-end-dark-2x.png"><img src="docs/images/readme-near-end-light-2x.png" width="250" height="249" alt="Claude Code's details: Session 15% used, on track, about 28% by then; Weekly 62% used, close to limit, about 93% by then, the forecast and the badge's dot in amber."></picture></td>
    <td valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/readme-badge-runs-out-dark-2x.png"><img src="docs/images/readme-badge-runs-out-light-2x.png" width="250" height="234" alt="Claude Code's details: Session 70% used, an amber bar with a mark at its end and the badge Runs out 9:15 PM; Weekly 45% used, on track, about 80% by then."></picture></td>
    <td valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/readme-copilot-note-dark-2x.png"><img src="docs/images/readme-copilot-note-light-2x.png" width="250" height="199" alt="GitHub Copilot's details: AI credits 17% used, on track, about 53% by then, 2,550 of 15,000 credits, from the Copilot CLI as of 9:25 AM."></picture></td>
  </tr>
  <tr>
    <td align="center">A forecast near the limit</td>
    <td align="center">Running out first</td>
    <td align="center">From the Copilot CLI's cache</td>
  </tr>
</table>

Right-click the pill or a tray icon for the menu: Bar colour, Pace, Show and Connect to Claude
Code. All the options are in the [manual](https://sobreiro.ricardosilveira.dev/manual/#options).

## What it reads and sends

Two addresses, every 5 minutes and whenever the details open on a reading over a minute old,
using sign-ins already on this PC: one request to Anthropic, and up to five to GitHub, one
sign-in at a time, until one has a credit budget. Each access token is read into memory for
its request: never stored, logged or renewed.

- **Claude Code:** only the access token in `.credentials.json`, in the Claude config folder
  (`%USERPROFILE%\.claude`, or `CLAUDE_CONFIG_DIR`), sent only to
  `GET https://api.anthropic.com/api/oauth/usage`.
- **GitHub Copilot:** a GitHub sign-in, sent only to
  `GET https://api.github.com/copilot_internal/user`. Sobreiro tries these in order, one request
  each, until GitHub accepts one with a credit budget: the
  `COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN` variables, the Copilot CLI's sign-in in
  Windows Credential Manager, then `gh auth token --hostname github.com`. To find the Copilot
  CLI's sign-in it may list the Credential Manager entries, but only on a PC where the Copilot
  CLI has been used, and it uses only that one entry.
- **Nothing else:** no telemetry, no update checks, no other calls. No redirects are followed and
  no cookies are kept. The last access token can stay in the app's memory after its request,
  until that memory is used again; the app holds no refresh token.
- **On the PC** it also reads the Copilot CLI's cache file, which holds no tokens, and, once
  connected to Claude Code, the usage figures Claude Code shows in its status line. The status line bridge saves
  only the `rate_limits` fields and the time, never the rest of what Claude Code passes it.
- **Connect to Claude Code** changes one key in Claude Code's `settings.json`, `statusLine`, after
  asking and with a backup beside it; Disconnect from Claude Code puts it back. The manual's
  [Connect](https://sobreiro.ricardosilveira.dev/manual/#connect) shows what changes.
- **Sign in to Claude Code** and **Sign out of Claude Code** run Claude Code's own commands. Sobreiro renews and
  removes nothing itself.
- **`log.txt`**, in `%LOCALAPPDATA%\Sobreiro`, never leaves the machine. It holds times, the
  version and exit codes, an error by a fixed name and a crash by the file, line and column it
  happened at, and one line each time Copilot's poll changes: which sources had a token and
  what GitHub answered. No error messages, usage numbers, file contents or tokens.

Every sign-in, file and retry: the manual's
[What it reads and sends](https://sobreiro.ricardosilveira.dev/manual/#data).

## Why Sobreiro

Claude Code shows its session and weekly limits when you ask for `/status`, and GitHub Copilot
shows its monthly AI credits on github.com and in the editors' Copilot menus. Sobreiro keeps
those numbers on the taskbar for whichever you use, or both, with a forecast of where each will
be at its reset. The idea came from
[luisg0nc/claude-pill](https://github.com/luisg0nc/claude-pill).

<!-- comparison: generated by scripts/comparison.mjs from docs/baseline.md -->
## How light it is

The Rust rewrite, v2.0, took private memory from 96 MB to 7 MB.

<p align="center"><img src="docs/images/comparison.svg" width="760" alt="Private memory: v1.1 96 MB, v2.0 7 MB. CPU per idle hour: v1.1 2.0 s, v2.0 1.7 s. Start to the pill: v1.1 0.47 s, v2.0 0.05 s. Sobreiro.exe: v1.1 168.9 MB, v2.0 11.6 MB."></p>

| | v1.1 | v2.0 |
|---|---|---|
| Private memory | 96 MB | 7 MB, 14× less |
| CPU per idle hour | 2.0 s | 1.7 s, 1.2× less |
| Start to the pill | 0.47 s | 0.05 s, 9.4× faster |
| Sobreiro.exe | 168.9 MB | 11.6 MB, 15× smaller |

Measured on v2.0 against v1.1, on one desktop PC with Windows 11 at 100% scale. Every figure, and how it is measured: [docs/baseline.md](docs/baseline.md).
<!-- /comparison -->

## Known limits

- **Terminal only, when Live usage can't fetch.** Then, if you connected it, the numbers update
  only through the status line, and only the terminal runs it. The VS Code extension and the
  desktop app don't.
- **The pill** depends on the taskbar's undocumented layout, which Windows updates can change. If
  it can't find the tray icons it hides, and the tray icon carries on. It shows on the primary
  monitor's taskbar only, with the taskbar at the bottom.

All six are in the manual's [Known limits](https://sobreiro.ricardosilveira.dev/manual/#limits).

## Building from source

Needs the Rust toolchain (`rustup`; `rust-toolchain.toml` pins 1.100.0 and rustup installs it),
the MSVC build tools (the "Desktop development with C++" workload of Visual Studio or its Build
Tools) and Git for Windows.

```bash
cargo build
cargo test --workspace
cargo build --release --locked
```

The release build writes `target\release\Sobreiro.exe`, one file with the bridge, the fonts and
the C runtime inside. The debug build looks for `sobreiro-bridge.exe` beside the exe.

- `Sobreiro.exe --pill-pictures <folder>`, `--icon-pictures <folder>` and
  `--flyout-pictures <folder>` draw the pill, the tray icon and the details in every state, theme
  and scale, as PNGs, without a window. The details in this README and on the site come from
  `--flyout-pictures`.
- `powershell -ExecutionPolicy Bypass -File scripts\baseline.ps1` measures a release build into
  [docs/baseline.md](docs/baseline.md).
- To try it without touching your real data folder, set `SOBREIRO_DATA_DIR` to the full path of
  another folder for both the bridge and the tray app.

To release: raise `version` under `[workspace.package]` in `Cargo.toml`, merge to `main`, then tag
`v<version>` on `main` and push the tag. The release workflow tests, builds `Sobreiro.exe` and
creates the GitHub Release with it. The tag must equal `v` plus that version, or the workflow
fails; a tag with a suffix, like `v0.6.0-rc.1`, makes a prerelease. CI builds the same file on
every pull request and push to `main`, kept for 14 days as the artifact `Sobreiro-rust-win-x64`.
1.x ships from the branch `1.x`, which holds its C# source.

The site is plain HTML and CSS in `site/`, with no build step. Preview it with
`python -m http.server` from `site/`, or with `npm ci` then `npm run dev` to serve it as
Cloudflare does, and check it with `npm run check`. The site loads nothing from other hosts but
the visit counter's script, which sets no cookies. A
Cloudflare Worker serves it: `main` at
<https://sobreiro.ricardosilveira.dev>, with a staging copy and each pull request's preview
kept private.

## Layout

```text
core/                  the logic: providers, polling, limits, config and file formats, with its tests
bridge/                status line bridge, sobreiro-bridge.exe
shell/windows/         the tray icon, pill and details: Sobreiro.exe, with its fonts and icon
tools/baseline/        measures a release build for docs/baseline.md; not shipped
site/                  the website: home page and manual, at sobreiro.ricardosilveira.dev
scripts/               build-icon.py, tabular-fonts.py, baseline.ps1 (measurements), check-site.mjs and smoke.mjs (site checks), comparison.mjs (the releases compared, from docs/baseline.md)
media/                 a few of 1.x's pictures, which the drawing tests compare against
.github/workflows/     CI, release and site
wrangler.jsonc         the site's Worker and its domain; package.json pins wrangler
docs/                  architecture, design and baseline; images/ holds the README's pictures and the comparison chart
```

## Issues and security

Sobreiro is a one-person project: bugs and ideas go in
[Issues](https://github.com/RicardoSilveira23/sobreiro/issues/new/choose), and pull requests
are open to collaborators only. [CONTRIBUTING.md](CONTRIBUTING.md) says more. Report a
security problem privately, as [SECURITY.md](SECURITY.md) says.

## Licence

Copyright 2026 Ricardo Silveira. Sobreiro is free software under the
[GNU General Public License v3.0 or later](LICENSE): you may use it, change it and share it,
and any copy you hand out, changed or not, stays under the same licence, with its source.

The bundled fonts, Inter and Unbounded, are under the SIL Open Font License; their licence files
are in `shell/windows/fonts/`, and the fonts and licences are inside `Sobreiro.exe`; About Sobreiro
shows the licences. The details draw their figures, badge texts, resets-in texts and detail lines
with copies of Inter and Unbounded that have tabular digits as their default;
`scripts/tabular-fonts.py` makes them from the originals into `shell/windows/fonts/`, with the
licence files and a note of what is changed. The site, in `site/assets/fonts/`, carries subsets of
Inter and Unbounded for its drawn pill, and Bricolage Grotesque and Atkinson Hyperlegible Next for
its text, each under the same licence with its licence file beside it. The Rust logo on the site
is the Rust Foundation's, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
drawn in one colour.

Sobreiro is Portuguese for cork oak. A cross-section of its trunk gives the tray icon its two
rings. Not affiliated with or endorsed by Microsoft, GitHub, Anthropic or the Rust Foundation.
