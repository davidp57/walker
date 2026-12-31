# Walker — native Windows version

The primary version of Walker (ADR-0017): a single `walker.exe`, written in Rust with
[Slint](https://slint.dev) in software rendering — no browser, no WebView, no GPU dependency.

| Crate | Role |
|---|---|
| `crates/walker-core` | Domain rules and storage. No UI. |
| `crates/walker-desktop` | The application (`walker.exe`): window, notification-area icon, local HTTP API. |

## Build and run

Requires Rust (stable, MSVC toolchain).

```powershell
cd desktop
cargo run -p walker-desktop            # debug build
cargo build --release -p walker-desktop # target\release\walker.exe
```

`walker.exe --snapshot out.png` renders one frame of the window to a PNG and exits (used for visual
checks and documentation). Options: `--screen activity|period|tasks|codes|settings`,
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
