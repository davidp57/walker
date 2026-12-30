# Roadmap — Walker

Sequencing source of truth: **what order, with which hard dependencies**. Scope and status live in
[`.backlog/`](.backlog/README.md). Priorities: **P1** blocker · **P2** useful · **P3** nice-to-have.

## Done

- **CORE** (MVP tracker) — the design UI wired end-to-end to a real FastAPI `/api`: catalog, timer/entries,
  fortnight aggregation, entry checklist, settings. See `.backlog/archive/CORE.md`.
- **VCODE** (virtual codes) — user-created codes resolving to a real timesheet code, two-level
  aggregation (Review by code, Enter in the timesheet system resolved to the real code). See
  `.backlog/archive/VCODE.md`.
- **UX** (post-MVP UX improvements) — keyboard-first daily loop, uncategorized count, delete undo,
  WCAG-AA contrast, label consistency, visible error/loading feedback, unified Fortnight grid (Review /
  Enter in the timesheet system). See `.backlog/archive/UX.md`.
- **TASKS** (task manager) — Tasks (markdown, status, priority, due, tags, optional code), list + kanban
  views (with drag-and-drop), start-timer-from-task, Stop\|Complete, recurrence. See
  `.backlog/archive/TASKS.md`.
- **SHIP** (professionalize Walker into a shareable app) — generic vocabulary ("Timesheet system",
  configurable Timesheet period), Organization-scoped catalog + SSO for a hosted deployment, SQLite WAL
  mode, MkDocs docs site on GitHub Pages, blocking CI + branch protection, Docker CD to GHCR, standalone
  `.exe` CD to GitHub Releases. See `.backlog/archive/SHIP.md`, ADR-0009, ADR-0010.
- **ADAPTIVE** (theme toggle + responsive phone layout) — dark-mode rendering fix, a real per-user
  dark/light/system theme (server-persisted, defaults to `prefers-color-scheme`), and a
  fully-functional phone layout (bottom tab bar, day-card Timesheet period grid, touch-capable
  Timer/entry-editing/kanban drag-and-drop). See `.backlog/archive/ADAPTIVE.md`.
- **PROJECTS** (project/code-centric tasks) — group tasks by their Timesheet code: a "Project (code)"
  group-by in the list and per-project swimlanes on the kanban, plus the searchable/creatable
  `CodePicker` on the Task editor (code-only mode). See `.backlog/archive/PROJECTS.md`.
- **I18N** (bilingual user-facing docs) — the published MkDocs site is bilingual: English primary
  (default/root/fallback), French secondary with full parity and a language switcher, via
  `mkdocs-static-i18n`; scope was `docs-site/` only. See `.backlog/archive/I18N.md`, CHR-010.
- **CODEUX** (code colour automation + unified code-selection UX) — a single 64-colour palette
  (mirrored back/front, contract-tested) with a least-used-first random suggestion and a rich colour
  picker (BIZ-048), then a unified tiered code search (grouped by tier, sorted by name) applied to
  every picker, replacing the virtual-code backing `<select>` and routing reference activation through
  `CodeEditor` (BIZ-049). See `.backlog/archive/CODEUX.md`.
- **STATES** (user-defined task states) — task statuses / kanban columns became a per-user ordered
  list (opaque id + editable label) with positional roles (first = initial, last = terminal);
  add/rename/move/delete edited in the kanban, `Task.status` migrated enum → string. Backend
  (BIZ-056) + the in-kanban editing UI (BIZ-057). See `.backlog/archive/STATES.md`, ADR-0011.

## Now — the living lots

Four living lots stay open as containers for future work, each holding what has shipped in its area.
Whether a given version has been cut is **not** recorded here — that is `CHANGELOG.md`'s job, and
`/release` is deliberately instructed not to touch this file (CHR-014). What is open sits under
**Next**, and a test keeps that list honest (`tests/test_roadmap_matches_backlog.py`).

- **POLISH** (living lot of small UX improvements) — shipped: BIZ-038…047 (running Timer in
  Activity, absence date range, description de-noise, task priority/due pills + inline status,
  time-proportion bars, kanban collapsible Done, catalog activity collapse, guided empty states,
  Review/Enter explainer), then BIZ-050…055 (one-click start-timer arrow, grouped task list as a
  single aligned table, overlapping-entry flag + trim, persisted per-user view preferences, inline
  edit of the running entry + Timer description, Cmd/Ctrl+click links in task descriptions), plus
  BIZ-058 (Timer code change edits in place), BIZ-059 (modals no outside-click dismiss), BIZ-060
  (Activity newest-first within a day), BIZ-061 (global Help link to the docs-site root in the
  sidebar + phone tab bar), BIZ-062 (task due dates: relative labels in the list, a due pill on
  the kanban card, an overdue/due-today nav badge, and a once-per-load startup toast), BIZ-063
  (optional quarter-hour rounding in the Enter view — ADR-0013), BIZ-064 + BIZ-066 (per-day Add
  buttons in the Activity list and the period-grid columns), BIZ-065 (mark manual vs timer entries),
  and the three that closed v1.10.0: BIZ-085 (the running entry is now the single source of truth for
  its own categorization — the bug reported by Julien), BIZ-086 (period-relative recurring Tasks were
  inert: no initial due date, the scheme hardcoded despite ADR-0009), BIZ-087 (the Tasks list hides
  terminal-state Tasks behind a persisted `✓ Done (N)` toggle), then BIZ-088 (a blocked code deletion
  now reports what is in the way and offers reassign-or-delete) and BIZ-089 (per-code totals over an
  arbitrary date range) and BIZ-090 (a code can be retired rather than deleted: hidden from the
  catalog behind a counted toggle and from every picker, still resolving everywhere past work
  references it, with an optional sweep of the open period onto a replacement), then BIZ-094 (the
  Timer chip's activity line opens a menu of the current code's activities — in place, or "from
  now" — and the picker lists the current code first), then BIZ-095 (discarding the Timer and
  clearing the checklist can be undone; Reset asks first).
  See `.backlog/POLISH/PRD.md`.
- **HABITS** (likely codes) — rank (Timesheet code, Activity) pairs by a contextual habit score over
  the user's own past Entries (time of day + day of week, 8-week window) and surface the top ones in a
  band **above** the picker's name-sorted Tier 1, which is left untouched. BIZ-083 shipped (PR #144):
  the slice end-to-end — `services/likely_codes.py`, `GET /api/codes/likely`, and the band wired to the
  Timer, entry categorization and manual add; BIZ-084 then turned the row cap into the `likely_count`
  view preference (0–10, `0` disabling the band). Lot closed — see `.backlog/archive/HABITS.md`,
  ADR-0015.
- **SWITCH** (switch blocks) — reuse that ranking on the Timer bar itself: a row of one-click blocks,
  one per code, so changing task no longer opens the picker. BIZ-093 shipped (PR #167). The band
  departs from ADR-0015 on two points that only matter for a surface which is *clicked by position*
  rather than read — it is always full (recency tops it up below the habit threshold) and sorted by
  name rather than by score. Lot closed — see `.backlog/archive/SWITCH.md`, ADR-0016.
- **DOCS** (living lot, bilingual docs-site content) — CHR-011 (catalog-import page) shipped. See
  `.backlog/DOCS/PRD.md`.
- **TECH** (living lot, cross-cutting tech debt) — TEC-007 (doc URL casing) shipped; TEC-015
  (layout-property animations) reviewed and closed 🚫 wontfix; TEC-016 retired `isCodeInUse`, the
  loaded-window guess that hid the editors' Delete button; CHR-014 stopped this file restating release
  status and pinned its open-ticket list with a test. See `.backlog/TECH/PRD.md`.

## Next — the open tickets, in the order I'd take them

One `- **ID** (priority, LOT) — …` entry per open ticket. The shape is load-bearing: the drift guard
reads exactly these lines, so prose elsewhere may cite a closed ticket without being mistaken for a
claim that it is open.

- **TEC-020** (P3, TECH) — Walker never reclaims SQLite space after a bulk delete: a
  complete-catalog import can now drop hundreds of thousands of rows, and the file keeps its
  high-water mark for ever.
- **TEC-021** (P2, TECH) — ship the standalone build as both onefile and onedir and document the
  antivirus risk where people download: Defender quarantined the v1.14.0 `.exe` on a behavioural ML
  verdict, and every release re-tosses that coin.

Further work comes from triaging `IDEAS.md` into new tickets.

## Forward-looking (not scheduled)

- **Docs chatbot**: parked for now, but the target architecture is scoped — copy VMCT v6's
  `poc/doc-chatbot/` model verbatim: a free-tier Cloudflare Worker holding the Gemini API key (Origin
  allow-list + per-IP KV rate-limit), RAG over a KV-stored vector index built from the new user-facing
  docs (not the dev docs), `gemini-2.5-flash-lite` streaming answers, CI job to rebuild the index on doc
  changes. Zero cost (free tiers only, no paid vector DB) — see `VEAF/VEAF-Mission-Creation-Tools`
  (`develop-v6` branch) lot DOC-CHATBOT for the reference implementation.
- Shared TS types generated from the OpenAPI spec (ADR-0003).
- "Tracked vs theoretical hours" visual cue (default 8h, customizable) — nice-to-have.
- Multi-user: add an auth layer over the already user-scoped data (ADR-0007).
- Hosted multi-user catalog re-scope — reference per-Organization, activated codes per-User (ADR-0012,
  deferred; a functional no-op until a real multi-user instance exists).
- Switch SQLite → external DBMS (PostgreSQL / SQL Server) when hosted (ADR-0004).
