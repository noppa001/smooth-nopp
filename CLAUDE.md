# Smooth nopp

A personal, modified fork of [fursonek/smooth](https://github.com/fursonek/smooth), a taskbar and Start replacement for Windows 11 in Rust.
Read `docs/DESIGN.md` for how it works. Its rules hold here, too.

## Rules

- Nothing goes to the original: no pull requests, issues or comments there.
- Work on the branch `dev`, also when a session starts on a `claude/...` branch of its own. Nothing is built from it, and it is never deleted.
- `nopp` is what versions are built from. Move `dev` there only when the owner says to release. `main` stays a clean copy of the original and
  the default branch.
- Commits are in the name of the owner, without lines about Claude: `feat:`, `fix:`, `docs:`, `test:` or `chore:`, a plain summary, then short
  bullets if needed.
- When the original has a feature as good as ours, use theirs and drop ours.
- Keep the changelog short and only about what differs from the original. Keep the readme simple.
- The owner does not write the code. Explain in short, simple words, give ready PowerShell to copy, and ask before big changes.

## Where it comes from

Smooth Light 0.6.1-light.9 (RuslanAdyghe/smooth-liquid-glass, itself on 123gg456atonix/smooth 0.6.0-fork.3.3), plus the changes of
Smooth 0.7.0 that fitted, plus ours. `git remote add original https://github.com/fursonek/smooth` and
`git remote add light https://github.com/RuslanAdyghe/smooth-liquid-glass` to compare.

Missing from 0.7.0, because they clashed: the bar upright at the left or right, languages from right to left, ejecting drives, recent files
in the menu of an app, the encrypted clipboard list, some of the AI limits. 0.7.1 is all in: its two fixes for notifications
(e5fe98ae, ffea01f3) were mostly here already, in the form of Smooth Light (`notify.rs`: `TURN`, `click`; `toast.rs`: `words`). Smooth Light usually takes over the original within days, so merging that is often easier.

## What is ours

- `platform/src/load.rs`: load of the graphics card. NVML first, then `D3DKMTQueryStatistics`, then the counters of Windows. Those counters
  jump between 0 and 100 % in a focused full-screen game, so they come last.
- `platform/src/heat.rs`: temperatures. The one of the processor needs Core Temp running.
- `platform/src/stats.rs` (`Lights`), `shell/src/jobs.rs` (`Watch`): the disk lights.
- `core/src/config.rs`: `Level` and the `*_percent` fields, `Graph`, `CpuShows`, `DiskShows::Lights`, `Blink`, `keep_settings`.
- `shell/src/views/bar.rs`: the processor island with the graphics card in it (`gpu_on`, `gpu_fade`, `Tick::Fade`), `lamps`.
- `shell/src/overlay.rs`: `relight` paints only what blinks or fades. `Shown::under` and `sink` keep the settings behind another panel.
- `compose/src/glass.rs` (`pop_away`): how an island leaves the row.
- `shell/src/ui.rs` (`spinner`), `Tick::Spin`: Bluetooth and VPN while they connect.
- `core/src/release.rs`: updates come from `noppa001/smooth-nopp`, versions are `0.7.1-nopp.N`.

Mind: one value in `[bar]` that cannot be read resets that whole section, so new kinds of values need a new name or a lenient reader.

## Building and testing

Rust and the Visual Studio C++ build tools.

    cargo build -p smooth-shell --profile fast
    target\fast\smooth.exe --try        # beside the taskbar, changes nothing
    cargo test --workspace

`everything_has_a_translation` and `catalogs_are_whole` fail: some texts of Smooth Light and ours are English only.
A picture of a view: `smooth --render settings-general out.png`.

## Publishing

Raise the version in `Cargo.toml` (and `Cargo.lock`, by building), add a `## 0.7.1-nopp.N` part to `CHANGELOG.md`, commit on `dev`, then push `dev` to `nopp`.
GitHub builds it and leaves it as a draft under Releases. The owner tries it and clicks Publish release; only then does Smooth offer it.
Until then every push builds the draft anew. Failed tests do not stop a draft, so read their results and tell the owner before publishing.
Once a version is out, a push without a new number builds nothing.
Only raise the number when the owner says to release. The number in front follows the original.

## Not tried on a real PC yet

Everything was made on Linux, so look at these first: Settings behind the pill and Start, folders in Start while Settings is open, the
spinner, islands fading out, GPU load in a full-screen game.
