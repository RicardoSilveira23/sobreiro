# Architecture

Sobreiro is a Windows tray app that shows Claude Code's session and weekly limits and GitHub
Copilot's monthly AI credits on the taskbar: a pill beside the clock and one tray icon per
service. The name is the Portuguese one for the cork oak, whose trunk in section is the tray's
two rings. Licence: GPL-3.0-or-later.

## Parts

```text
core/             sobreiro-core: providers, polling, limits, config, file formats, with its tests
bridge/           sobreiro-bridge: the status line bridge, sobreiro-bridge.exe
shell/windows/    sobreiro: the tray icons, pill, flyout and menu; builds Sobreiro.exe
site/             the landing page and the manual: plain HTML, CSS and a little script
tools/baseline/   measures a release build for baseline.md; not shipped
scripts/          packaging, the site's checks, the comparison generator
```

- **Core** has no UI and no OS calls beyond files and HTTP; it never prints and holds no unsafe
  code. Every provider sits behind one interface, and the polling loop they share is in Core.
- **The shell** is the part that knows Windows. A shell for another system would be a new folder
  under `shell/` over the same Core.
- **The bridge** is also built inside `Sobreiro.exe`, which copies it to the data folder on
  Connect and keeps that copy current.
- 1.x is C# and ships from the branch `1.x`; this branch is the Rust app.

## Data sources

| Source | What it gives | When |
|---|---|---|
| The status line bridge | `rate_limits` from Claude Code's status line JSON, written to `usage.json` | Each status line refresh in the terminal CLI |
| `GET https://api.anthropic.com/api/oauth/usage` | Session and weekly windows, and each model's weekly one ("Live usage") | Every 5 minutes, and when the flyout opens on a reading over a minute old |
| `GET https://api.github.com/copilot_internal/user` | Copilot's monthly AI credits | Every 5 minutes, with the sign-in the Copilot CLI would use |
| The Copilot CLI's cache file | The same figure when no sign-in is usable | Read from disk |

Both addresses are undocumented and can change, so every parsed field is optional and a missing
one shows "no data" rather than an error. Copilot Free has no credit budget and is not shown.
The bridge uses only documented data; the status line fires in the terminal CLI only, so Live
usage covers work done elsewhere while it can fetch.

`gh`, the last place a GitHub token is looked for, is started for it. When it gave nothing to show
(no token, a refused one or a plan with no budget) it is not started again for 30 minutes, unless
`gh.exe` or the time of its `hosts.yml` changed. The live Copilot reading is dropped only when
every place was searched and none holds a sign-in; `gh` has to say so twice, as it ends the same way
when it cannot read the sign-in it has.

Failure behaviour, one state and one sentence in the flyout per cause: an endpoint that changes
or refuses, an expired Claude Code token, no sign-in at all. On a 429 the poll waits 5 minutes
(or `Retry-After`), doubling up to 30; any other failure waits 2 minutes; a refused sign-in (401)
is not sent again until Claude Code saves a new one (one that names no expiry, and any refused
with a 403, which may be passing, is tried again after 30 minutes). A clock set back ends a wait.
The last reading stays on screen, and the pill keeps its figures, marked with `*` on a grey fill,
once two polls in a row brought nothing and the figures are over 15 minutes old (a day for
Copilot).

Readings merge by window: from the status line, the higher used percentage stays within one
reset period, and a new period replaces the old one. Live usage replaces the session and weekly
windows whatever their reset. A new spend cap always replaces the old one. Several sessions
all write `usage.json`.

A model's own weekly limit comes from Live usage alone. It is held in memory, replaced by each
answer that brings a reading and dropped on sign-out, and is never in `usage.json`. `alerts.json`
keeps its alert mark under `model:` and its label.

## Invariants

- **Two network endpoints only,** the two addresses above. No telemetry, no update checks.
- **Tokens.** Only the access token is read from `.credentials.json` (in the Claude config
  dir), into memory, per request, and sent to `api.anthropic.com` only. A GitHub token is
  likewise sent only to `api.github.com`. Never renew either, and never log, print, store, cache
  or commit any token. Renewing would rotate the refresh token and sign Claude Code out.
- **The bridge writes only `rate_limits` fields and a timestamp** (`observed_at`), atomically,
  and skips the write when stdin has none. Never the rest of stdin, which holds paths, the
  session id and the transcript path. It runs a previously configured status line command with
  the same stdin and passes its output through; one that hangs is stopped after 5 seconds.
- **`settings.json` is edited only through Connect/Disconnect,** with a backup, after showing
  what will change, and only the `statusLine` key. Connect saves an existing
  `statusLine.command` as the chained command; Disconnect restores the previous `statusLine`
  exactly.
- **Remove Sobreiro…** asks first and disconnects before it deletes: while the status line
  still runs a bridge, wherever it lies, nothing is deleted. It deletes only files with the
  names Sobreiro writes there, follows no link, and removes the folder only when it is empty.
- **Data stays under `%LOCALAPPDATA%\Sobreiro\`** (`usage.json`, `config.json`, `alerts.json`,
  `log.txt`). A log line is `<time> pid=<n> <LEVEL> [<code>] <words>`: the level is `INFO`,
  `WARN` or `ERROR`, and a warn or error line carries a code from the catalogue in
  `core/src/diagnostics/catalogue.rs` (an info line has none). Info is for start, exit, session
  end and a change of a service's state; a source does not write the same state twice in a row.
  The log records times, the version, exit codes and the kind or place of an error; never
  messages, usage figures, file contents, paths or tokens. It rolls at 256 KiB, and each of a run's
  log writers writes at most 500 lines, the lines on how the run ended aside.
- **The pill never takes focus,** is owned by the taskbar window, finds the tray icons through
  UI Automation so it never covers them, and hides while a full-screen app runs. The tray icon
  always stays as the fallback. The UI thread must never block: its input is tied to
  Explorer's.
- **Names.** "Claude" and "Copilot" are kept out of the product name and appear only as plain
  text, with no logos.

## Where it lives and how it is built

- **Branches.** `1.x` ships the C# app and its `v1.*` tags. `main` is the Rust app.
- **Workspace.** One Cargo workspace at the root: `core/` is `sobreiro-core`, `bridge/` is
  `sobreiro-bridge`, `shell/windows/` is `sobreiro`. The fonts and the icon are in
  `shell/windows/fonts/` and `shell/windows/assets/`.
- **Pins.** The compiler is pinned in `rust-toolchain.toml` and every library in `Cargo.lock`,
  which CI does not let move. The UI toolkit is pinned to one exact version in
  `shell/windows/Cargo.toml` on top of that, because the pill's window leans on how that
  version makes and shows a window; a bump is checked against the pill on a real taskbar
  first. It is drawn in software, with none of the toolkit's unstable features. Node, for the
  site's tools only, is pinned in `.nvmrc`.
- **CI** has one job for the workspace, on Windows, on every push and pull request: format,
  lint with warnings as errors, the tests, and the release build kept as an artifact.
- **The release is one exe with nothing beside it.** The fonts and the C runtime are inside,
  and so is the bridge (a debug build looks for it beside the exe). It carries the icon and
  version details, the version taken from `Cargo.toml`. A test takes the exe apart to check
  this and runs a copy alone in an empty folder.
- **Rules the build holds the code to.** No `unwrap`, `expect` or `panic` outside tests, since
  a panic ends the app; no `todo` or debugging aid; unsafe code only in the shell and bridge
  files that call Windows and say so, and none in Core; Core never prints. The toolkit's
  generated code is exempt from the rule on panics. A breach stops CI.
- **Licences.** A test asks the build for every library it takes on Windows, those of the
  tests and build scripts included, and fails on a licence not yet read against
  GPL-3.0-or-later. The toolkit is taken under GPL version 3 only, so the exe as shipped is
  under version 3 while Sobreiro's own files stay "or later". The exe carries the libraries'
  notices, generated by a test into `shell/windows/notices.txt`, with Sobreiro's licence and the
  two font licences.
- **Compatibility.** `config.json`, `usage.json`, `alerts.json`, the bridge's name and the
  `statusLine` entry keep their formats across releases; the JSON fixtures are shared by the
  tests.
- **Weight.** Each release's memory, idle CPU, start time and file sizes go in
  [baseline.md](baseline.md), measured the same way every time. The pill is the product:
  a change is judged on it first.
- **The site** is plain HTML, CSS and a little script with no build step, served as it is by a
  Worker. It loads nothing from other hosts but the visit counter's script
  (`https://count.ricardosilveira.dev/count.js`); the CSP allows that host for the script, its
  report and its fallback pixel, and nothing else. `scripts/check-site.mjs` checks it, and
  [design.md](design.md) is its look. The README holds what it is, what it reads and sends,
  building from source and the licence, with a short "Run it"; the manual has every step in full.
