# Walker — native Windows version

The primary version of Walker (ADR-0017): a single `walker.exe`, written in Rust with
[Slint](https://slint.dev) in software rendering — no browser, no WebView, no GPU dependency.

| Crate | Role |
|---|---|
| `crates/walker-core` | Domain rules and storage. No UI. |
| `crates/walker-desktop` | The application (`walker.exe`): window, notification-area icon, local HTTP API. |

## Install on your machine

1. Take `walker.exe` from the **Desktop** CI run's artifact (`walker-desktop-<sha>`), or build it
   (below): `desktop\target\release\walker.exe`.
2. Put it anywhere, for example `%LOCALAPPDATA%\Programs\Walker\walker.exe`, and start it.
3. On the first start it imports the server version's data once (see **Data**). Quit the server
   version first if you want the T&E script to reach the native API on port 8000.
4. Settings → **Start Walker when Windows starts** adds it to your Windows start-up, in the
   notification area.

## Screens

| Screen | Shortcut | What it does |
|---|---|---|
| Activity | Ctrl+1 | Your whole history, newest day first, loaded as you scroll; Go to a date: edit times and descriptions inline, pick codes, merge, break, resume, delete with Undo, set the day's work location. |
| Timesheet period | Ctrl+2 | Review by code, or Enter in the Timesheet system with ticks and optional quarter-hour rounding. |
| Tasks | Ctrl+3 | List or board; start a Timer on a task; recurring tasks roll forward. |
| Code catalog | Ctrl+4 | Real and virtual codes, retire, guarded delete, catalog import. |
| Home planner | Ctrl+5 | The year's home-working days against an allowance (issue #184). |
| Settings | Ctrl+6 | Rhythm, period, theme, density, task states, absences, home days, start-up, local API. |

Ctrl+Enter starts or stops the Timer, Ctrl+K picks its code, F1 lists the shortcuts.

## Build and run

Requires Rust (stable, MSVC toolchain).

```powershell
cd desktop
cargo run -p walker-desktop            # debug build
cargo build --release -p walker-desktop # target\release\walker.exe
```

`walker.exe --snapshot out.png` renders one frame of the window to a PNG and exits (used for visual
checks and documentation). Options: `--screen activity|period|tasks|codes|planner|settings`,
`--dialog picker|shortcuts`, `--size 1000x700`. `--hidden` starts in the notification area only.

Only one Walker runs at a time (a lock file in the data folder); a second launch exits. Closing the
window keeps Walker in the notification area; **Quit Walker** in the icon's menu exits.

## Data

| Path | Content |
|---|---|
| `%APPDATA%\Walker Native\walker.db` | The native database (override the folder with `WALKER_DATA_DIR`). |
| `%APPDATA%\Walker Native\backups\` | The backup copy of the server database taken before the import. |

On first launch, when the native database is empty, Walker imports the server version's
`%APPDATA%\Walker\walker.db` **once**. It opens it read-only, copies it with `VACUUM INTO` to the
backups folder, and reads only that copy. `WALKER_IMPORT_SOURCE` points the import elsewhere
(`none` disables it). To check an import against a copy of a real database:

```powershell
$env:WALKER_IMPORT_TEST_DB = "C:\path\to\a\copy\walker.db"
cargo test -p walker-core --test store -- --ignored --nocapture
```

## Local API (for the T&E script)

When enabled (default), Walker serves a small JSON API on `127.0.0.1` only, port 8000 by default
(Settings). It answers what the T&E filling script calls, with the server version's JSON:

| Route | Use |
|---|---|
| `GET /api/period/{date}` | The period grid by code |
| `GET /api/period/{date}/checklist` | The checklist, resolved to real codes |
| `PATCH /api/period/{date}/checklist` | Tick or untick one cell |
| `DELETE /api/period/{date}/checklist` | Clear the period's ticks |
| `GET /api/codes` | The codes, with resolved number, label and activities |
| `GET /api/health` | Liveness |

If the server version already runs on the same port, the native API does not start and Walker says so.
`cargo run -p walker-core --example serve -- <db> <port>` serves a database without the window.

## Quality gate

Run before every push — all clean (CI: `.github/workflows/desktop.yml`):

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Shared domain cases

The domain rules are specified once, as data, in `tests/fixtures/domain_cases/` at the repository root.
Each file holds inputs and expected results; three suites read them:

| Suite | Rules it checks |
|---|---|
| `desktop/crates/walker-core/tests/domain_cases.rs` | all of them |
| `tests/test_domain_cases_contract.py` | period bounds and aggregation, recurrence, task states, likely codes, timer close, palette |
| `frontend/src/lib/domainCases.contract.test.ts` | quarter-hour rounding, Enter view order, time parsing |

To change a rule, change its case file first; every suite that implements the rule must then agree.

## Corporate proxy

Two settings may be needed behind a TLS-inspecting proxy. Put them in your **user** Cargo config
(`%USERPROFILE%\.cargo\config.toml`), not in the repository — CI does not need them:

```toml
[http]
check-revoke = false
multiplexing = false
```

The `libloading 0.8.9` crate archive is truncated by one such proxy. `desktop/Cargo.toml` therefore
takes it from its official Git tag (`[patch.crates-io]`), which works everywhere; it is only reachable
through Slint's optional GPU renderers and is never compiled into Walker.

## Differences from the server version

The native version covers the daily loop end to end. These server features are absent or simpler:

| Area | Server version | Native version |
|---|---|---|
| Users | Organizations, SSO, several users | One user, no sign-in (by design, ADR-0017) |
| Access | Browser, phone layout, Docker | This PC only; the local API answers the T&E script's routes only |
| Data | Its own database | Its own database, imported once; nothing flows back |
| Task description | Markdown editor, clickable links | Plain text |
| Task board | Drag and drop | Buttons ‹ › on each card |
| Task list | Group-by and sort options, tag autocomplete | Sorted by due date, then title |
| Due dates | Badge in the navigation, start-up reminder | Relative labels in the list and on cards |
| Entry editing | Editor dialog (date, times, code, description) | Inline times and description; an entry cannot move to another day |
| Breaks | The hole can be filled with another code | The hole stays untracked |
| Overnight Timer | Asks for the real end time | Closes at zero minutes, to correct by hand |
| Period grid | Live running cell, cell entry list, per-day add | Completed entries only; add entries from Activity |
| Code totals | Per date range and activity | All-time total per code |
| Retiring a code | Can move the open period's entries | Retire or restore only |
| Catalog import | Orphaned-codes dialog with actions | The orphaned codes are named in the import result |
| Work location (#184) | — | Per day, weekly rhythm, yearly planner and allowance |