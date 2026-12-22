# Project Rules

## Local instructions and project guides

If `AGENTS.local.md` exists next to this file, read and follow it as additional local machine/worktree instructions.

Read [`CONTRIBUTING.md`](CONTRIBUTING.md) before making code changes. It documents the 11-crate workspace layout, core principles, Rust and Win32 code style rules (`unsafe` safety notes, Windows 10 1809 import compatibility, no panics on external input), commit style, and verification checks.

For UI changes, read [`docs/architecture/ui.md`](docs/architecture/ui.md) first: build views from `crate::kit` and `crate::theme`, wrap all user-visible text in `t!` ([`docs/translating.md`](docs/translating.md)), keep accessibility and RTL working, and keep I/O off the UI thread.

## Single build and restarting Glint

This checkout maintains **one release build** (`target\ui\release\Glint.exe`) that the user runs directly as their live file manager.

- Whenever you need to build `Glint.exe`, run:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\rebuild.ps1
  ```
- What it does:
  1. Checks whether `Glint.exe` is currently running.
  2. If running, renames `Glint.exe` to `Glint.prev.exe` in place so your live window stays open and usable during the entire build while Cargo writes the new `Glint.exe` with no file-lock error.
  3. Builds `cargo build --release -p glint -p glint-index` in place (updating `target\ui\release\Glint.exe` and `target\ui\release\glint-index.exe` next to it for Instant Search).
  4. Once the build succeeds, closes the old instance gracefully (`CloseMainWindow()`) so it flushes open tabs, panes, and window placement to `%APPDATA%\com.shado.shadui-ripgrep\state.json` and `window.json`, deletes `Glint.prev.exe`, and immediately launches the new `target\ui\release\Glint.exe` with no folder arguments to restore the previous session. If the build fails, `Glint.prev.exe` is renamed back and the live window is never closed.
- Never force-kill `Glint.exe` without attempting a graceful close first, and never modify or delete `%APPDATA%\com.shado.shadui-ripgrep\state.json` or `window.json`.
- End-to-end tests (`tests\e2e\run.ps1`, see [`tests/e2e/README.md`](tests/e2e/README.md)) refuse to run while another `Glint.exe` is open and drive real mouse/keyboard input. Only run them when explicitly needed, close the running Glint gracefully first, and relaunch `target\ui\release\Glint.exe` afterward so the user's open tabs come back.

## Temporary files

Put temporary worktrees, scratch files, and disposable test output under `.tmp/` (gitignored), never `tmp/`.

## Showcase screenshot

After GUI changes, regenerate `screenshots/showcase.png` with:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\showcase.ps1
```

Pass `-SkipBuild` to re-capture/re-composite without rebuilding the debug binary, or `-Refetch` to re-download the curated Creative Commons photos cached in `.tmp\showcase\demo\Media\`. The script runs isolated Light and Dark debug captures on a separate virtual desktop (never touching your live `Glint.exe` or `%APPDATA%`) using temporary demo folders under `.tmp\showcase\demo\`.

## Fork workflow (downstream sync only)

- `origin` is `PLyczkowski/slate-files` (this fork, branded as **Slate Files**); `upstream` is `shadijhade/glint` (the original project).
- Sync **downstream only**: pull updates from `upstream/master` into `master` and push to `origin/master`. Do not open PRs against `upstream` unless explicitly asked.
- Track upstream reviews in the local-only (gitignored) `.upstream-sync.md` file at the repository root: check it first when looking for new upstream commits so already-decided commits are not re-evaluated, and update it with newly pulled, skipped, or deferred commits.
- Keep fork-specific additions self-contained (prefer separate files over editing upstream-owned files) so downstream merges stay conflict-free.
- Do not mention unrelated third-party file manager names anywhere in the codebase, UI text, settings, documentation, or commit messages (crediting Glint as the upstream fork source is fine).

## Verification

Run the checks relevant to your change (see [`CONTRIBUTING.md#checks`](CONTRIBUTING.md#checks)):
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings` (and `cargo clippy --workspace -- -D warnings` for shipped code)
- Clippy is only clean on the current stable Rust, which CI uses; an older one reports hundreds of false or since-dropped lints. If `rustup check` says stable is behind, lint with a newer toolchain installed beside it, in its own target folder: `cargo +1.100.1 clippy --target-dir .tmp/target-lint ...`
- `cargo test` for the affected crates (or `--workspace`)
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items` when changing docs/comments
- `node scripts/check-imports.mjs` when adding or changing Win32 API calls
