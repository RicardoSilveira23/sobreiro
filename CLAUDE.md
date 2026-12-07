# Sobreiro

Windows tray app (formerly claude-tray) showing Claude Code's session and weekly limits and
GitHub Copilot's monthly AI credits. Its parts, invariants and pins:
[docs/architecture.md](docs/architecture.md); plans and milestones live in GitHub issues. The
landing page's design: [docs/design.md](docs/design.md); read it before styling anything in
`site/`. What to check on a change, and bugs that got past review: [REVIEW.md](REVIEW.md).

## Build rules

- The app is Rust (2.0 on), one workspace at the root: logic goes in `core/` with its tests,
  the bridge's exe in `bridge/`, the Windows shell in `shell/windows/`. The compiler, the
  libraries and the toolkit stay pinned:
  [how it is built](docs/architecture.md#where-it-lives-and-how-it-is-built). Node, for the
  site's tools only, is pinned in `.nvmrc` and `engines`; confirm what the scripts use with
  `npm exec -c "node -p process.version"`.
- 1.x is C# / .NET 10 and ships from the branch `1.x`; its source and its fixes are there.
- Data comes from the status line JSON via the bridge and from `GET
  https://api.anthropic.com/api/oauth/usage`, which the tray asks every 5 minutes with Claude
  Code's access token. Copilot's numbers come from `GET https://api.github.com/copilot_internal/user`,
  every 5 minutes, with the sign-in the Copilot CLI would use, and from the CLI's cache file. No
  other network calls.
- Read only the access token from `.credentials.json` (in the Claude config dir), into memory,
  per request, and send it to that one address. The same goes for a GitHub token, sent only to
  `api.github.com`. Never renew either, and never log, print, store, cache or commit any token.
- The bridge writes only `rate_limits` fields and a timestamp. Never the rest of stdin.
- Edit the user's `settings.json` only through Connect/Disconnect, with a backup, and only the
  `statusLine` key.
- CI installs npm packages with `--ignore-scripts`; a step that holds a secret never runs code
  an install script could have changed.

## Checks

- A change's own tests: `cargo test -p <crate> <filter>`, or the one `node --test` file it
  touches. Running it for real: the project's `verify` skill.
- The full suite, once per review round and one at a time on the machine: `cargo test
  --workspace`, then `npm run check`.
- Before a push: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, the
  full suite, `npm run check:exposure`, and
  `node scripts/check-exposure.mjs --commits origin/main..HEAD`. Then read the diff
  yourself for anything that identifies a person or a machine, or describes infrastructure.
- The repo is public. `docs/` holds standing rules only; plans, specs, decisions and their
  history go in issues and pull requests.
