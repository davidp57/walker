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
checks and documentation).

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
