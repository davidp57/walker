# A native Windows version, primary, beside the server version

Walker runs today as a FastAPI server plus a React SPA, packaged for a single user as a `.exe` that
starts the server and opens a browser tab. For the one person who uses it all day, that is a web stack
doing a desktop app's job: a browser tab to keep open, a local server to keep alive, and a timer that
lives in a page rather than in the notification area.

**Decision.** Walker gains a **native Windows version**, written in **Rust** with the **Slint** UI
toolkit in **software rendering** (no browser, no WebView, no GPU dependency), shipped as **one
`.exe`** with a notification-area icon (`tray-icon`). It lives in `desktop/` of this repository as a
Cargo workspace: `walker-core` (domain rules and storage, no UI) and `walker-desktop` (the app).

- The native version is the **primary** version. The server version (Python + React) stays in the
  repository, maintained for **fixes only**.
- The two versions keep **separate databases**. The native one has its own SQLite schema, single user,
  without Organization or SSO. On first launch it **imports once** the server version's
  `%APPDATA%\Walker\walker.db`, after backing it up, and never writes to it.
- The domain rules are **specified once, as data**: `tests/fixtures/domain_cases/` holds inputs and
  expected results that the Rust tests, the pytest suite and the Vitest suite all read. A rule cannot
  change on one side only.
- The local HTTP API survives only where an external tool needs it: an **optional** server bound to
  `127.0.0.1` serves the routes the T&E filling script uses (`/api/period/{date}`,
  `/api/period/{date}/checklist` GET + PATCH, `/api/codes`), with the same JSON.

## Why

The criteria were efficiency, speed, resources consumed and UI/UX capability; implementation
complexity was explicitly not one. A prototype measured the trade-off on the real database: the
software-rendered Slint window draws its first frame about 0.4 s after launch with about 30 MB of
working set and no measurable idle CPU, where the GPU-rendered variant of the same window needed about
1 s and 115 MB. The browser-based version is far above both.

## Considered options

- **Keep the SPA, wrap it in a WebView (Tauri, WebView2).** Fastest to ship, but it is still a
  browser engine in memory, and the request was explicitly for a native interface without one.
- **WinUI / WPF (.NET).** Native and capable, but a second language and runtime next to the Python
  server, a larger footprint, and no reuse of a single domain core.
- **egui / iced (Rust).** Immediate-mode or Elm-style toolkits; workable, but Slint's declarative
  markup, built-in accessibility tree and software renderer matched the dense, keyboard-first ledger
  design with the smallest runtime.

## Consequences

- Domain rules exist twice (Python and Rust) plus a few in TypeScript; the shared case files are the
  guard against drift, and any change to a rule starts by changing a case.
- Data does not flow back from the native version to the server version: after the import they are
  two independent stores.
- The Rust toolchain joins the repository's quality gate (`.github/workflows/desktop.yml`: `cargo fmt`,
  `clippy -D warnings`, `cargo test`, release build).
- Work-location tracking (issue #184) and the home-working planner are built only in the native
  version. Recording where a day was worked, with a yearly allowance, is a deliberate exception to
  ADR-0005's "no targets": it counts days, not hours, and it never blocks.
