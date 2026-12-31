# Changelog

All notable changes to Walker are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); this project uses semantic-ish versioning.

## [Unreleased]

## [2.0.1] - 2026-12-31

### Fixed

- **Native version: Activity shows your whole history again.** It showed only the current week, so
  the days before looked lost after the switch from the web version (the data was there). Activity
  now lists every day that holds entries, newest first; earlier days load as you scroll down (or with
  **Load earlier days**), and **Go to** jumps to any date, with **Today** to come back.

## [2.0.0] - 2026-12-31

### Added

- **Native Windows version, groundwork** (ADR-0017). A new `desktop/` Cargo workspace starts the
  native version of Walker — Rust + Slint in software rendering, one `.exe`, no browser. This first
  step brings the domain rules (Timesheet periods and aggregation, virtual-code resolution,
  quarter-hour rounding, Enter view order, recurrence, task states, likely codes, time input) and a
  **shared domain case suite**: data files in `tests/fixtures/domain_cases/` that the Rust tests, the
  pytest suite and the Vitest suite all check, so the two versions cannot drift apart. A new CI
  workflow builds and tests it on Windows and publishes `walker.exe` as an artifact.
- **Native version: storage and import of your data.** The native version has its own SQLite database
  in `%APPDATA%\Walker Native` (schema migrations, one Timer at most, enforced by the database). On
  first launch it imports the server version's `%APPDATA%\Walker\walker.db` once — codes real and
  virtual, activities, reference catalog, entries and the running Timer, tasks, absences, settings and
  checklist ticks — from a backup copy made first; the original is only ever read.
- **Native version: Timer, Activity and the notification area.** The window has the Timer bar (one-click
  Start, Stop always visible, discard with Undo, editable start time, Switch blocks that hide rather
  than squeeze when space runs out), the Activity list by week (inline times and descriptions,
  overlaps flagged, merge with the previous entry, breaks, resume, delete with Undo, per-day add and
  work location), and a code picker driven by the keyboard (type, ↑/↓, Enter, Esc) whose rows pick
  code and activity in one gesture, with likely codes first and the reference catalog after.
  Closing the window keeps Walker in the notification area, whose icon shows the Timer and offers
  Start/Stop, Open and Quit. Ctrl+Enter, Ctrl+K, Ctrl+1…5 and F1 (the shortcut list) work everywhere.
- **Native version: the Timesheet period and the T&E script.** Review by code (to the minute, virtual
  codes kept) and Enter in the Timesheet system (virtual codes merged into their real code, in the
  T&E grid order, optional quarter-hour rounding with the real value on hover, a tick per cell, the
  code number visible and copyable, progress, and Clear ticks that asks first and can be undone).
  Off days shrink to a thin bar, absences are hatched, day totals show at top and bottom, and time
  left uncategorized is named rather than silently missing. An optional local API on `127.0.0.1`
  (port 8000 by default) answers the four routes the T&E filling script calls, with the same JSON,
  so the script works unchanged against the native version.
- **Native version: Code catalog, Tasks, Settings.** The catalog lists your codes with their time to
  date, filters them, edits real and virtual codes (a palette of 64 colours, activities typed one per
  line), retires and restores them, and deletes them only once their entries are moved to another
  code or deleted with them; importing the Timesheet system's catalog says which file is expected and
  can treat it as complete. Tasks come as a list (finished ones hidden by default) or a board whose
  cards move between states with buttons, start a Timer in one click, roll recurring tasks forward on
  completion, and use a plain-text description. Settings cover the work rhythm, period scheme, theme,
  density, likely-code and Switch-block counts, task states, absences, the home-working days and
  yearly allowance, start with Windows, the local API, and where the data lives.
- **Work location and home-working planner** (#184). Each working day is worked at the office or from
  home: a weekly rhythm in Settings, changed for a single day from Activity or from the period grid's
  day header. The **Home planner** shows the calendar year, twelve months at once; a click switches a
  working day between home and office, days already done are solid and planned ones outlined, and the
  balance — done, planned, total, and what is left of a yearly allowance you set — stays in view.
  Going over the allowance is shown, never prevented. The local API's period also reports each
  working day's location (`work_location_by_day`).
- **Native version: packaging.** `walker.exe` carries Walker's icon and file description; it starts
  in about half a second, uses around 45 MB of memory and no measurable CPU at rest. `desktop/README.md`
  explains how to install it and lists what the server version does that the native one does not.

- **Change only the activity from the Timer chip** (BIZ-094). Changing the activity of the running
  work meant opening the full code picker and finding, among a couple of hundred codes, the one you
  were already on. The chip's activity line now opens a small menu with only that code's activities,
  the current one ticked: a click corrects the running entry in place. A **from now** action next to
  each activity closes the running entry instead and continues on the same code with the new activity
  and the same description. The code picker, opened from the Timer, also lists your current code
  first.

### Changed

- **Release downloads renamed.** The Release's `walker.exe` is now the native Windows version. The
  server version's standalone program is published as `walker-server-<version>.exe` and
  `walker-server-<version>-windows.zip`.

### Fixed

- **Discarding the Timer and clearing the checklist can be undone** (BIZ-095). The ✕ next to the
  Timer clock deleted the running entry at once, and **Reset** on the Enter-in-Timesheet-system
  checklist wiped every tick of the period — both in one click, with no way back. Discarding the
  Timer now shows an **Undo** that brings it back with its original start, code, activity and
  description. Reset moved next to the "lines entered" counter, away from the rounding toggle; it
  asks "Clear N ticks?" first, and its **Undo** re-ticks exactly what was ticked.

## [1.16.2] - 2026-12-03

### Fixed

- **Enter saves the comment of the running Timer.** Typing a comment on the Timer bar while the Timer
  ran and pressing Enter did nothing: the comment reached the entry only at Stop, and the Activity list
  kept showing "—" until then. Enter now saves it onto the running entry straight away, and so does
  leaving the field; the list shows it. With the Timer stopped, Enter still starts a Timer carrying
  the comment.

## [1.16.1] - 2026-12-02

### Fixed

- **Picking a code no longer brings back an old comment.** Choosing a code + activity used to fill
  the description with the last comment used on that pair. Clear it, and it came back the next time
  you picked the same code, because the cleared entry was simply skipped. Picking a code now leaves
  the description as it is; your past comments stay one click away in the Timer bar's comment
  suggestions.

### Security

- **Frontend dependencies updated**, including the HTML sanitizer DOMPurify (3.4.11 → 3.4.17), Vite and
  Vitest. No behavior change.

## [1.16.0] - 2026-09-03

### Added

- **One-click blocks on the Timer bar to switch charge code** (BIZ-093). Changing what you're working
  on was the app's most frequent gesture and its most expensive one: Stop, then a modal, then a search
  through a couple of hundred codes — for a destination that, most days, is one of the same four
  projects. Those projects now sit on the bar as **Switch blocks**, one click away. Walker fills them
  from your own past entries — what you usually work on around this hour, on this kind of day, topped
  up with what you worked on last so the row is never half-empty — and keeps them in alphabetical
  order, so the contents follow the clock but nothing ever moves under your cursor. A code with several
  Activities offers them on hover; the code you're already tracking gets no block, since it's already
  on the bar as the task chip. Set how many you want, or turn them off, in Settings.

## [1.15.0] - 2026-09-02

### Added

- **A complete-catalog import now tells you which of your own codes it just orphaned** (BIZ-092).
  Pruning the catalog never touches the codes you charge to — the time booked to them is real — so a
  charge line closed in the Timesheet system stayed live in Walker, offered in every picker, with
  nothing on screen saying it was dead. The worst version was invisible: when one of your codes
  charges through a hidden underlying code, that code can be locked for months while yours looks
  perfectly healthy. Walker now names them after the import, names the codes that depend on them, and
  offers the two things worth doing — **retire** it, or **repoint** every dependent code onto a
  replacement in one step. Nothing happens on its own: a code can be missing simply because your
  export covered part of the catalog, and retiring one you still book to would be worse than saying
  nothing. The note stays on the code in the Code catalog, so a decision you postpone doesn't quietly
  disappear.
- **The standalone Windows build now ships in two shapes, so an antivirus can't leave you with
  nothing** (TEC-021). `walker.exe` unpacks itself in memory when it starts — very convenient, and
  indistinguishable from how real malware hides, which is why Defender quarantined the 1.14.0
  executable minutes after it was published, killing the running server mid-request. Releases now
  also carry `walker-<version>-windows.zip`: the same program, with its dependencies in a folder
  beside it instead of hidden inside it, so nothing self-extracts at startup. Start with the `.exe`;
  if it is blocked or disappears, take the zip. Both keep your data in the same place, so switching
  costs you nothing. The download page explains all of this, in English and French, along with what
  to do when an antivirus objects.

## [1.14.0] - 2026-09-02

### Added

- **A catalog import can now be declared complete, and clears out what the file no longer contains**
  (TEC-019). Import only ever added and refreshed, so a charge code closed in the Timesheet system
  since your last export stayed in Walker's reference catalog for good — struck through and
  padlocked over there, perfectly live here, and still offered every time you looked for a code.
  Ticking *"This file is my complete catalog"* on the import dialog now removes the reference codes
  the file omits. Only the reference catalog is pruned: codes already in your own list stay, and so
  does every minute booked to them. It stays off by default, because a file covering just part of
  your catalog would otherwise wipe the rest.

### Fixed

- **A catalog export that lost its header line is now refused instead of silently importing
  nonsense** (TEC-017). Most SQL clients only emit column names if you ask them to, and the five- and
  seven-column layouts have no way to be recognised without them. Walker used to fall back to the
  four-column headerless layout, which shifts every field one to the left: the project name was read
  as the activity number and everything after it collapsed into a single activity label. Nothing
  failed — the import reported success and the catalog filled up with entries like a code labelled
  with a country and an activity named after a customer. Such a file is now rejected with a message
  naming the header line to add. A file whose rows are *ragged* is still accepted: that is the real
  headerless layout, with unquoted commas in its labels.
- **A long import no longer makes a concurrent request fail with "database is locked"** (TEC-018).
  SQLite allows a single writer at a time, and a bulk catalog import holds the write lock far longer
  than the five seconds the driver waits by default, so anything else touching the database at that
  moment gave up rather than waiting its turn. Walker now waits thirty seconds.

## [1.13.0] - 2026-08-21

### Added

- **The standalone `.exe` can be told not to open a browser** (CHR-015) — `--no-browser` (or `-B`).
  Opening one is what you want from a double-click and a nuisance everywhere else: from a shell, from
  a scheduled task, or when restarting Walker while it is already open in a tab. The address it
  serves on is still printed, so there is something to click when you want it.

### Changed

- **The standalone `.exe` now carries Walker's own ranger star** (CHR-015) instead of PyInstaller's
  generic icon — the same mark as the browser tab and the sidebar badge, at every size Windows asks
  for, so a pinned shortcut is recognisable at a glance.

## [1.12.0] - 2026-08-21

### Fixed

- **A Timer left running overnight no longer destroys the day it was tracking** (BIZ-091). Forget to
  stop the Timer, press Stop the next morning, and the entry was closed with *that morning's* time
  written onto *yesterday's* row — an end before its start, which every duration read as `0:00`. The
  work simply vanished, without a warning, and the day total counted it as nothing. Walker now knows
  which day the Timer belongs to: it can no longer stamp a minute from another day onto it, an entry
  that ends before it starts has become unrepresentable (database constraint, plus a clear rejection
  on the API instead of a silently corrupted row), and — since Walker records real minutes and
  invents none — it **asks** when you stopped, as a time on the day the Timer was tracking, rather
  than guessing. You can also discard the entry outright, or answer later; until it is settled the
  entry is flagged "no duration" in the Activity view instead of quietly reading `0:00`.
- **The app left open across midnight now notices the new day** (BIZ-091). "Today" was read once, when
  the page loaded, so a Walker left open overnight went on believing it was yesterday: it kept loading
  yesterday's window of entries, labelled `Today` / `Yesterday` one day off, and a day's `+ Add` filed
  new entries under the wrong date. The day now rolls over on its own, without a reload.

## [1.11.0] - 2026-08-07

### Added

- **A code can be retired instead of deleted** (BIZ-090). A closed project or a charge line replaced
  by its successor could not be deleted — its entries are real captured time — so it stayed in the
  catalog forever and kept turning up in every picker, as easy to click as the live one. Retiring it
  takes it out of the catalog (behind a `Retired (N)` toggle) and out of every picker, including the
  likely-codes band, while everything it already carries goes on reading exactly as before. When you
  retire it you can optionally move the **current period's** entries onto a replacement code and
  activity; earlier periods are left alone, since they have already been keyed into the Timesheet
  system. Retiring a shared code says so first — it hides it for everyone in your organization.
- **"How much time did you spend on X?"** (BIZ-089) — per-code totals over any date range, reachable
  from the Code catalog: total, per-activity breakdown, entry count and days worked. Presets for all
  time (the default — the question usually needs no dates), the current period, this month, this
  year, plus a custom range. Every other aggregation in Walker is bound to a Timesheet period; this
  one is not. A virtual code reports its own time, and a real code also shows a roll-up including its
  virtual codes — the two side by side, never merged.
- **A blocked code deletion now tells you what is in the way, and how to clear it** (BIZ-088). It
  used to refuse with a bare "referenced by entries" — and the ✕ was greyed out, so you could not even
  reach the refusal. You now see how many entries hold the code, over what dates, for how long, and
  can either reassign them to another code + activity or delete them deliberately. Once nothing
  blocks, the deletion completes on its own.
- **The number of likely codes shown in the picker is configurable** (BIZ-084) — a Settings control,
  0 to 10, where `0` hides the band entirely.

### Fixed

- **The Delete button no longer disappears from the code editors for the wrong reason** (TEC-016).
  Whether a code was "in use" was guessed from the entries currently loaded — roughly a fortnight —
  so a code used last month looked free while one used last week silently lost its Delete button with
  no explanation. The server decides now, and the only client-side block left (virtual codes pointing
  at this one) says so instead of just removing the control.

### Changed

- `ROADMAP.md` no longer restates which version was released — that lives here — and a test now fails
  if its open-ticket list disagrees with `.backlog/` (CHR-014).

## [1.10.0] - 2026-07-31

### Fixed

- **Tasks that recur relative to the Timesheet period now actually come due** (BIZ-086) — the feature
  was inert: setting such a rule never gave the Task a due date, and since the recurrence only advanced
  when a Task was completed, a Task that never came due was never completed. It now gets its first due
  date the moment the rule is set, landing **in the current period** when that date is still ahead
  (including today) instead of always skipping to the next one. Two further corrections: the date is
  computed against **your** Timesheet-period scheme rather than always the semi-monthly one, and adding
  a rule to an existing Task seeds a date too. Offsets still snap to working days, stepping over
  weekends and Absences; an explicit due date is never overwritten.

- **Setting the code of the running entry from the Activity list no longer gets lost** (BIZ-085,
  reported by Julien) — the Timer chip stayed on "Uncategorized" and pressing Stop wiped the code back
  to nothing, so tracked work silently vanished from the Timesheet period matrix. The running entry is
  now the single source of truth for its own categorization, so every surface that can set it (Activity
  list, cell drill-down, entry editor) reaches the Timer chip, and closing the segment can no longer
  overwrite it. **Complete** was affected the same way and is fixed with it. A code picked *before*
  Start is now applied to the new entry straight away, and a failure to do so is reported instead of
  passing silently. The description keeps its own rule: what you type on the bar wins, but a comment
  written from another surface is no longer blanked.

### Added

- **The Tasks list keeps finished work out of the way** (BIZ-087) — Tasks in the final state no longer
  sit in the middle of what still has to be done. A `✓ Done (N)` toggle on the toolbar brings them
  back, and the count means nothing ever looks as though it vanished; when everything is finished, the
  list says so and reports how many are hidden. The choice is remembered per user. The kanban is
  unchanged — there the Done column collapses instead.

- **Likely codes in the code picker** (BIZ-083, ADR-0015) — a "Likely at this time" band above the
  picker's list offers the (Timesheet code, Activity) pairs you usually work on *at this hour, on this
  kind of day*, scored from your own past Entries. The list below it keeps its name ordering: the band
  is a layer on top, never a re-sort, so a wrong guess costs a glance instead of hiding the code you
  came for. It stays silent when nothing looks like a habit, disappears as soon as you type a search,
  and the moment it ranks against follows the context — "now" from the Timer, the start time you just
  typed when adding or editing an entry. The day being categorized is excluded from its own evidence,
  so what you just finished never sits at the top. New endpoint `GET /api/codes/likely`; no migration.

## [1.9.0] - 2026-07-24

### Removed

- **The one-time "N tasks due" startup toast** (BIZ-062): it duplicated the always-visible Tasks nav
  badge and popped up bottom-right on every load. The nav badge remains as the single, well-placed
  due-tasks indicator.

### Changed

- **Core tracking surfaces redesign** — the timer bar, code picker, Activity list, and the Timesheet
  period view, brought in line with the "Texas Ledger" design system:
  - **Timer bar** — while running, the readout reads as a lit, breathing instrument panel with a
    live pulse from the status dot, and a larger clock.
  - **Activity list** — every entry leads with its code-colour bar; the per-row actions (edit /
    break / resume / delete) reveal on hover and are keyboard-focusable (with an always-visible
    fallback on touch); the Merge control is a quiet circular join-node on the seam that expands into
    a labelled "⇕ Merge" pill bracketing both rows.
  - **Code picker** — a command-palette list: one-line rows (name + code inline), activities
    revealed on hover, the hovered row lifting into an accent-bordered box.
  - **Timesheet period** — the header puts the title on its own line, Review / Enter become underline
    tabs, and the rest of the controls sit on a raised toolbar (quarter-hour rounding highlighted
    while active); the grid collapses non-working-day columns into a continuous greyed strip, adds
    zebra striping and row-hover, echoes the daily total at the top, hides the code number behind
    copy-on-hover, shows the rounded value with the exact value on hover, and keeps a constant row
    height. The checklist cells are now keyboard-toggleable.

- **Tasks, Code catalog, and Settings refinement pass** (BIZ-080/081/082), driven by `impeccable`
  design critiques:
  - **Tasks** — a transient "⚑ Focus" filter surfaces overdue / due-today / high-priority tasks in
    both List and Board without changing the saved view; task delete now asks for an inline confirm;
    kanban column tools reveal on hover and "+ column" is an inline field (no more `window.prompt`);
    the start-timer action wears the interactive accent; bigger table headers and a warmer empty
    state.
  - **Code catalog** — deleting a code requires an inline confirm (card and editors); virtual codes
    are visually distinct and every row leads with its code-colour bar; rows hover-highlight; the
    editors close on Escape and a disabled Save names the missing fields; the one-time Import is
    demoted to a quiet utility.
  - **Settings** — the segmented controls and day toggles are now accessible (labelled radiogroups
    with `aria-checked`/`aria-pressed`, Arrow-key nav, focus rings, non-colour selected cue) and the
    screen has a real heading outline; changes flash a "✓ Saved" acknowledgement; the screen no
    longer overflows on mobile; multi-day absences show and remove as a single range.

## [1.8.2] - 2026-07-22

### Changed

- **Merge control moved onto the seam between the two entries** (BIZ-079): the Merge action left the
  overlap-note line and is now a compact "⇕ Merge" pill rendered between the two mergeable rows, so
  its position identifies the pair. Hovering it highlights both affected entries; nothing is shown
  the rest of the time. Merge eligibility and behavior are unchanged.

## [1.8.1] - 2026-07-22

### Fixed

- **Merge now works on back-to-back entries** (BIZ-078): two completed entries of the same code and
  activity sitting directly adjacent (touching, no overlap) now offer the **Merge** button on the
  earlier one. Previously it appeared only for overlapping entries or an entry directly followed by
  the running timer, so the most common case — two consecutive segments of the same work — was
  missed. Frontend-only; the merge endpoint already supported it.

## [1.8.0] - 2026-07-22

### Added

- **Insert a break in an entry** (BIZ-076): carve non-worked time out of a recorded stretch — e.g. a
  lunch break inside an entry left running or stopped too late. Pick the break window (start +
  duration + end, linked) and the entry splits into the worked segments around the hole, exact to the
  minute (ADR-0005). On a **running** entry the elapsed part before the break is closed and the timer
  keeps running from the break end. The hole is untracked by default, or filled with its own entry
  when categorized. Reachable from the entry editor, an Activity row, and the running timer. New
  additive endpoint `POST /api/entries/{id}/break`.
- **Merge two overlapping/adjacent entries** (BIZ-077): the inverse of a break — combine two entries
  of the **same code and activity** into one spanning both. Also joins a finished entry with the
  **running timer** that continued it (the timer survives, started earlier). A **Merge** button sits
  in the overlap note next to **Trim**. New additive endpoint `POST /api/entries/{id}/merge`.
- **Hidden backing codes for virtual codes** (BIZ-075, ADR-0014): backing a virtual code on a
  reference code that isn't in your catalog no longer opens a second look-alike editor or leaves an
  extra real code cluttering the catalog. The backing real code is created automatically and hidden
  (it only resolves the Timesheet export), and is garbage-collected when its last virtual code is
  deleted; adding it explicitly later un-hides it. New additive API: `backing_only` on
  `GET /api/codes`, `as_backing` on `POST /api/codes/from-reference`.

### Fixed

- **Code catalog search no longer covers your codes** (BIZ-074): typing in the search box used to
  float the reference-catalog suggestions over your filtered codes, blocking access. The box now
  filters your codes in place, and matching reference codes render as a distinct section below the
  list.

### Migrations

- Adds `timesheet_codes.backing_only` — a flag for hidden backing-only real codes — defaulting
  existing rows to `false` (BIZ-075, revision `d7a1b2c3e4f5`). Run `alembic upgrade head`; the
  standalone `walker.exe` applies it automatically on startup. Reversible (the downgrade drops the
  column).

## [1.7.0] - 2026-07-16

### Added

- **Fuzzy code search** (BIZ-073): code search now matches on a normalized key — case, accents,
  spaces, and punctuation are ignored, so `HRHUB` finds "HR Hub" and `developpement` finds
  "Développement". Applies to your own codes across the Code catalog screen and every code picker.
  The Code catalog screen also filters its displayed list of codes in place (not just the reference
  suggestions) and lists codes alphabetically.
- **Fuzzy reference-catalog search with add-able-only suggestions** (TEC-011): the reference search
  matches on the same normalized key, and excludes codes already active in your catalog **server-side**
  so the result limit returns codes you can actually add (rather than being spent on ones the client
  would hide).
- **Uncategorized time surfaced in the Timesheet period** (BIZ-070): the by-code matrix only counts
  fully-categorized entries (code + activity), so its total could silently fall below the captured
  total. The Review grid now shows an amber "Uncategorized" footer row (per day and for the period) so
  matrix total + uncategorized = captured total; entries with a code but no activity are flagged
  ("pick an activity") and included in the incomplete-entry count. New additive API field
  `uncategorized_by_day` on `GET /api/period/{date}`.
- **Overlap detection includes the running timer** (BIZ-072): a completed entry that crosses the
  running timer's start is flagged, with a one-click trim on the completed entry; the running timer
  itself stays read-only.

### Changed

- **Edit the running timer's start time by clicking the whole clock widget** (BIZ-071) — the entire
  running-clock area is now the click target, not just the small "since HH:MM" line.

### Migrations

- Adds `reference_codes.search_blob` — a precomputed, normalized fuzzy-search key — and backfills
  existing rows (TEC-011, revision `c2d3e4f5a6b7`). Run `alembic upgrade head`; the standalone
  `walker.exe` applies it automatically on startup. Reversible (the downgrade drops the column).

## [1.6.0] - 2026-07-15

### Added

- **Enter view ordered like the Timesheet system's grid** (BIZ-068): the *Enter in Timesheet system*
  view sorts its rows to match the Timesheet system's weekly grid — by type block (Chargeable →
  Non-chargeable → Absence), then customer, then code label, then activity (case-sensitive, no locale
  normalization). Codes gain nullable `customer` and `code_type` keys, populated from an enriched
  catalog import; codes without them still show, ordered by label.
- **Add a task from a project section** (BIZ-067): when tasks are grouped by project, each list
  section header and each kanban swimlane gets an "Add" button that opens the new-task panel with
  that project's code prefilled ("No project" adds an orphan task).

### Fixed

- **Deleting a code referenced by a task or checklist tick** no longer errors (BIZ/TEC-008): tasks are
  orphaned (code cleared), stale checklist ticks removed; codes referenced by tracked entries or
  virtual codes still block deletion.
- **Code selector stacked beneath the cell drill-down** in the Timesheet-period view — now opens above
  it (TEC-009).
- **Task description placeholder** stayed visible after pasting text — now clears (TEC-010).
- **Double vertical scrollbar** removed (BIZ-069).
- **Standalone `.exe` startup** — a packaging issue kept the frozen executable from running its
  on-startup migration; fixed so a rebuilt `.exe` boots and migrates (CHR-012).

### Migrations

- Adds nullable `customer` and `code_type` columns to `timesheet_codes` and `reference_codes`
  (BIZ-068, revision `b1c2d3e4f5a6`). Run `alembic upgrade head`. Existing codes keep `NULL` (sorted
  last); the catalog import gains an optional 7-column layout carrying these keys, with the previous
  layouts still accepted.

## [1.5.0] - 2026-07-10

### Added

- **Global Help link to the documentation** (BIZ-061): a Help entry in the navigation (desktop
  sidebar + phone tab bar) opens the documentation-site root in a new tab, alongside the existing
  in-context links.
- **Visible, alerting task due dates** (BIZ-062): due dates render as glanceable relative labels
  (`Today`, `Tomorrow`, `in 3d`, `3d overdue`) in the task list and on the kanban cards (which had
  none), with the exact date on hover. A count badge on the Tasks nav item (sidebar + phone tab bar)
  shows overdue/due-today tasks, and a once-per-load startup toast summarises them; tasks in the
  terminal (done) state are never flagged.
- **Optional quarter-hour rounding in the Enter view** (BIZ-063; ADR-0013): an opt-in "Round to ¼h"
  toggle rounds each day's durations to the quarter-hour with error-carry, so the day total stays
  closest to the real total. Display-only and non-destructive — the real minutes are kept and shown
  greyed beside the rounded value; off by default. Relaxes ADR-0005's "no rounding" consequence.
- **Per-day "Add" buttons** (BIZ-064, BIZ-066): add an entry straight to a given day, with the date
  prefilled — in the Activity list (today's is always visible, other days reveal on hover/focus) and
  on each working day column of the Timesheet period grid. The former global "+ Add entry" buttons
  are replaced by these.
- **Manual vs timer entry marking** (BIZ-065): each entry records its origin (timer-started vs
  manually added) and manual ones get a subtle ✎ marker in the Activity, Timesheet period, and Enter
  views (a period/Enter cell is marked when it contains any manually-added time).

### Migrations

- Adds a nullable `source` column to `entries` (BIZ-065). Run `alembic upgrade head`. Existing rows
  stay `NULL` (origin unknown) and render unmarked; new entries are tagged `timer`/`manual`.

## [1.4.0] - 2026-07-09

### Added

- **Automatic code colour + rich colour picker** (BIZ-048): one curated 64-colour palette (mirrored
  backend/frontend, contract-tested) replaces the old modulo palette and the two divergent frontend
  palettes. New codes open on a colour picked at random from the least-used palette colours (so
  siblings stay distinct, degrading gracefully once all 64 are in use); a rich picker offers a 🎲
  re-roll, a hue-ordered swatch grid marking used colours with a tooltip naming the code(s), and the
  native analog colour input.
- **Unified tiered code search** (BIZ-049): every code-selection surface (categorize entry, switch
  task, task code, catalog search, and the new virtual-code backing selector) uses one search,
  results grouped by tier (your codes, then the reference catalog) and sorted by name. The
  virtual-code backing `<select>` is replaced by the shared searchable picker, and activating a
  reference code now routes through the code editor (with the colour picker) instead of a one-click
  add.
- **User-defined task states / kanban columns** (BIZ-056, BIZ-057; ADR-0011): task statuses become a
  per-user, ordered list (opaque id + editable label) with positional roles — the first state is
  initial (new-task default, recurrence reset), the last is terminal (Complete, roll-forward). Add,
  rename, reorder, and delete columns from within the kanban; add inserts before the terminal, a
  2-state minimum is enforced, and deleting a non-empty column reassigns its tasks to a chosen
  target. The first/last columns are marked start/done.
- **One-click start-timer from a task** (BIZ-050): a play action on each task (list + board) starts a
  timer immediately, carrying the task title as the entry description.
- **Persisted per-user view preferences** (BIZ-053): task view/group/sort, period mode, and the
  collapsed-Done state are remembered per user across sessions.
- **Overlapping-entry detection + one-click trim** (BIZ-052): entries that overlap in time are
  flagged, with a one-click action to trim the overlap.
- **Cmd/Ctrl+click to open links in a task description** (BIZ-055).

### Changed

- **Grouped task list as a single aligned table** (BIZ-051): grouped views render as one table with
  per-group section rows, so columns stay aligned across groups.
- **Edit the running entry inline; Timer description looks like a field** (BIZ-054).
- **Changing the running Timer's code edits the entry in place** (BIZ-058) rather than starting a new
  one.
- **Form modals no longer dismiss on an outside click** (BIZ-059): a form modal closes only via
  ✕ / Cancel / Save.
- **A day's Activity entries are listed newest-first** (BIZ-060).

### Fixed

- **Broken documentation-site URLs** (TEC-007): corrected `/Walker/` → `/walker/`.

## [1.3.0] - 2026-07-08

### Added

- **Running Timer shown in the Activity view** (BIZ-038): the in-progress entry now appears as a
  live, read-only row pinned to the top of Today (not only in the Timer bar and period grid), and
  the day's total folds in its live minutes.
- **Add an absence over a date range** (BIZ-039): the Settings absence form takes an optional "to"
  date and fans out to one absence per day across the inclusive range (weekends included); the API
  accepts an optional `end` and validates it.
- **Time-proportion bars in the Activity list** (BIZ-042): each entry row shows a thin bar in the
  code's color, proportional to the longest entry that day, for an at-a-glance sense of where time
  went.
- **Change a task's status inline from the list** (BIZ-043): the Tasks list status cell is now a
  selector — retriage without opening the board or the panel.
- **Review vs Enter explainer** (BIZ-047): the Timesheet period toggle now explains that Review is
  by the code you tracked on (virtual codes as their own rows) while Enter resolves to the real code.

### Changed

- **Tidier Activity descriptions** (BIZ-040): an entry with no description shows a discreet `—` at
  rest; the "Add a description…" invite reveals on hover/focus.
- **Tasks list: priority & due as inline pills** (BIZ-041): the always-empty Priority/Due columns are
  gone; priority and due render as inline pills only when set.
- **Kanban Done column is collapsible** (BIZ-044): collapse Done to a slim rail (count kept visible)
  to tame the horizontal scroll; columns are slightly tighter.
- **Code catalog activities collapse behind a count** (BIZ-045): a code with several activities shows
  "N activities ▸", expandable — so more codes fit on screen.
- **Guided first-run empty states** (BIZ-046): the Code catalog empty state explains the
  reference/active two-tier model and links the docs; the period view notes it fills in as you track.
- Removed the remaining employer-specific references (and the app's naming-origin note) from the
  README, docs, ADRs, and internal notes, so the repository reads as a generic, shareable product.
  Added a link to the published documentation site from the README.

## [1.2.0] - 2026-07-08

### Added

- **Group tasks by project (code)** (BIZ-036): the Tasks list gains a "Project (code)" option in its
  "Group by" control (ordered by code name, "No project" last), and the kanban board splits into one
  swimlane per project (plus a "No project" lane) when grouped by project. Drag-and-drop stays
  status-only within a lane — a task's code is changed in the task panel, not by moving cards
  between lanes.
- **Searchable, creatable code picker on the Task editor** (BIZ-037): the task's code field is now
  the same rich picker used when categorizing an entry — search your codes, add one from the
  reference catalog on the fly, or create a new real/virtual code — instead of a plain dropdown of
  active codes. The picker runs in a code-only mode (a task has no activity): one click picks the
  code. "No code (orphan task)" stays available.
- **French documentation** (CHR-010): the published docs site is now bilingual — English primary
  (the default, served at the site root, and the fallback), French a fully-translated secondary —
  with a language switcher in the header, via the `mkdocs-static-i18n` plugin.
- **Catalog-import documentation page** (CHR-011): a user-facing "Importing your code catalog" page
  (EN/FR) on the docs site — the two-tier reference/active model, the accepted CSV layouts, and how
  to import — linked from the day-to-day guide.

## [1.1.0] - 2026-07-08

### Added

- **Per-user theme (dark / light / system)** (BIZ-031, BIZ-032): a theme preference persisted
  server-side per user, defaulting to the OS `prefers-color-scheme`, wired through the SPA with a
  full light palette alongside the original dark one.
- **Responsive phone layout** (ADAPTIVE lot): a bottom tab bar for portrait navigation (BIZ-033),
  the Timesheet period grid reflowed into day cards instead of a wide matrix (BIZ-034), and
  touch-capable timer, entry editing, and kanban drag-and-drop (BIZ-035).

### Fixed

- **Dark-mode rendering defect**: the dark background is now painted on `html`/`body` with the
  correct `color-scheme`, removing a rendering defect at the page edges.

## [1.0.2] - 2026-07-04

### Added

- **A real sign-in screen for SSO deployments** (BIZ-029 gap): `GET /api/health` now reports
  `auth_mode` and which SSO providers have both a client id and secret configured. The SPA checks
  this on boot and, when a sign-in is needed, renders provider buttons (real page navigations to
  `/api/auth/login/{provider}`) instead of the app — previously SSO was backend-only, with no way
  to actually sign in short of typing a login URL by hand.
- **Rolling `:develop` Docker image + `.exe` build artifact**: both CD workflows now also run on
  every push to `develop` (image tag `:develop`; the `.exe` as a downloadable workflow artifact,
  not a release), so a fix can be smoke-tested before it's actually released.

### Fixed

- **Missing `httpx` runtime dependency**: `authlib`'s Starlette OAuth client hard-imports it, but
  it was only declared under the `dev` extra — any deployment with `WALKER_AUTH_MODE=sso` crashed
  on startup with `ModuleNotFoundError`, including the Docker image.
- **SSO `redirect_uri_mismatch` behind a reverse proxy**: uvicorn only trusted
  `X-Forwarded-Proto`/`X-Forwarded-Host` from `127.0.0.1` by default, so behind a reverse proxy
  terminating TLS, Walker built the OAuth `redirect_uri` as `http://...` instead of `https://...`,
  which Google (correctly) rejected. The hosted entry point now trusts forwarded headers from any
  peer (`forwarded_allow_ips="*"`), safe since Walker is meant to sit behind exactly one trusted
  proxy.
- **Get-or-create races on first launch**: a brand-new database's first few parallel boot requests
  (`/api/user`, `/api/settings`, `/api/codes`, ...) could all race to create the implicit default
  user, a User's Settings row, or (SSO) an Organization/User — the losing request hit a unique
  constraint and 500'd instead of just using the winner's row. Affected the very first launch of
  every standalone Docker/`.exe` deployment, and any user's first SSO sign-in.

## [1.0.1] - 2026-07-04

### Fixed

- **Free-mail domains no longer auto-join a shared Organization**: `resolve_organization_for_email`
  had no exclusion at all — two strangers signing in via SSO with personal `@gmail.com` (or
  `outlook.com`, `icloud.com`, and other free-mail providers) accounts would land in the same
  Organization and share a real-code catalog. Free-mail domains now resolve to no Organization,
  matching the existing `organization_id=None` fallback (private, self-only catalog) that a
  standalone single-user deployment already had.

### Added

- **Portainer self-hosting guide**: deploying the published `ghcr.io/davidp57/walker` image as a
  Portainer stack, including the GitHub Container Registry private-by-default gotcha and optional
  SSO env vars.
- **SSO configuration guide**: step-by-step Google Cloud Console setup (OAuth consent screen,
  client ID, the exact redirect URI Walker expects), the HTTPS-is-mandatory requirement for the
  session cookie to persist, and a pointer for Apple/Microsoft following the same shape.

## [1.0.0] - 2026-07-04

### Added

- **Timesheet period rename + configurable period scheme** (BIZ-027): "Fortnight" is retired in favor
  of **Timesheet period** across the backend (`services/period.py`'s `period_bounds`/`aggregate_period`,
  `/api/period/*` routes), frontend (`PeriodGrid`/`PeriodScreen` components, UI strings), and docs. A
  new `period_scheme` field on `Settings` (`weekly | semi_monthly | monthly`, default `semi_monthly`)
  lets a User pick their Timesheet period's shape in Settings; `period_bounds(scheme, on_date)` is a
  pure function with no database dependency, and changing the scheme reshapes the Timesheet period view
  immediately (no reload). Existing users on the default scheme see byte-for-byte identical boundaries
  (1st–15th / 16th–end of month). See ADR-0009.
- **Remove employer branding; optional User display name** (CHR-004): the shell footer no longer
  hardcodes a role/employer line — it shows the `User`'s optional `name` when set, falling back to
  `username`, with no role/employer line at all. `User` gains a nullable `name` column, surfaced via a
  new `GET /api/user` endpoint. Remaining standalone employer mentions in docs and code comments (not
  part of the timesheet-system wording handled separately) are also gone.
- **Old timesheet-system name → "Timesheet system" rename** (CHR-003): mechanical rename across code,
  API strings/labels, UI copy, and docs, completing the vocabulary shift started by BIZ-027. No
  behavior change.
- **Organization model + domain-based auto-join** (BIZ-028): a new `Organization` entity groups Users
  who will share one real-code catalog. A User is auto-joined to the Organization matching their
  email's domain on first login (creating it if none exists yet); free-mail domains (gmail.com,
  outlook.com, etc.) never auto-join or auto-create an Organization, keeping today's implicit
  single-user behavior for anyone not on a shared company domain. See ADR-0010.
- **SSO login (Google/Apple/Microsoft) for the hosted instance** (BIZ-029): OAuth2/OIDC sign-in via
  `authlib`, session cookies via `joserfc`. Gated by a new `auth_mode` setting (`sso` / `none`,
  default `none`) so standalone Docker/`.exe` deployments keep ADR-0007's no-login implicit-user
  behavior unchanged — SSO only activates for the hosted deployment.
- **Real-code catalog becomes Organization-scoped** (BIZ-030): real Timesheet codes move from
  `user_id` to `organization_id` scoping (BIZ-028), so every member of an Organization sees and
  imputes against the same catalog. Virtual codes, Entries, and Tasks stay `user_id`-scoped. Users
  with no Organization keep a catalog visible only to themselves. See ADR-0010.
- **SQLite WAL mode for the hosted deployment** (TEC-005): enables Write-Ahead Logging and foreign-key
  enforcement at startup (same PRAGMAs already proven by the author's Solde app), improving
  concurrent-access behavior now that a hosted instance can have several Organization members reading
  and writing at once. Fully sync, no change to `db.py`'s engine model.
- **Docs site (MkDocs + Material) on GitHub Pages** (CHR-005): a public, user-facing documentation site
  under `docs-site/`, mirroring the shape of VMCT v6's `mkdocs.yml` (theme, nav, built-in search),
  separate from the internal `docs/adr/`. Deploys from `main` to
  <https://davidp57.github.io/walker/>.
- **CI: backend + frontend quality gates on every PR** (CHR-006): a GitHub Actions workflow
  (`ci.yml`) running on every pull request — backend (`ruff check`, `ruff format --check`, `mypy`,
  `pytest` with the ≥80% coverage gate) and frontend (`eslint`, `prettier --check`, `vitest`,
  `vite build`).
- **Branch protection requires CI to pass before merge** (CHR-007): `develop` and `main` both require
  CHR-006's `Backend quality gate`/`Frontend quality gate` checks to pass, with `enforce_admins`
  enabled, before a pull request can merge.
- **CD: publish the Docker image to GHCR on version tags** (CHR-008): a `v*`-tag-triggered workflow
  builds and pushes the existing self-migrating `Dockerfile` image to `ghcr.io/davidp57/walker`.
- **Standalone `.exe` (PyInstaller) + CD to GitHub Releases** (CHR-009): packages the FastAPI backend,
  the built frontend, and the Alembic migration chain into one Windows `.exe`
  (`src/walker/standalone.py`, `walker.spec`) — no Python/Node install required. Resolves its SQLite
  file under `%APPDATA%\Walker`, runs migrations on boot, and opens the default browser. A `v*`-tag
  CD workflow attaches `walker.exe` to the GitHub Release.
- **Kanban drag-and-drop** (BIZ-026): Tasks board columns support a real keyboard-and-mouse
  drag-and-drop move (via `@dnd-kit`), persisted through the existing `PUT /api/tasks/{id}`, replacing
  click-to-move as the primary way to change a Task's status.
- **UX lot shipped**: post-MVP UX improvements surfaced by a review of the running app — frontend-only,
  no API/schema/domain change (durations still recorded and aggregated exactly as before, ADR-0005).
  - **Unified Fortnight grid** (BIZ-007): Fortnight and "Enter in the timesheet system" merged into one
    screen with a Review / Enter header toggle (default Review); the standalone "Enter in the timesheet
    system" nav item and route are gone (nav 5 → 4). Same grid — Review groups by code (virtual codes as
    their own rows), Enter resolves to the real code (ADR-0008) — sharing day columns, the Total column
    (row/daily/grand), weekend/absence styling, and the tinted read-only running-Timer cell; switching
    modes keeps period and data in place.
  - **Enter checkbox affordance** (BIZ-008): each filled working cell shows a checkbox beside its
    duration at rest; ticked turns green with a check, matching the existing tick/shift-click/⌘-click/
    row-badge interactions.
  - **Keyboard-driven timer loop** (BIZ-009): Enter in the description field starts a Timer with that
    description; Ctrl/Cmd+Enter toggles start/stop, Ctrl/Cmd+K opens the task switcher — ignored while
    typing elsewhere. The capture-first empty Start is unchanged.
  - **Uncategorized-Entry count** (BIZ-010): a live, client-derived badge on the Activity nav item shows
    how many Entries still lack a Timesheet code; hidden at zero.
  - **Entry mutation safety** (BIZ-011): deleting an Entry is now undoable (6s window, recreates via the
    existing create endpoint); "+ Add entry" persists nothing until Save; row actions (edit/resume/
    delete) have clearer icons and larger click targets.
  - **Copy the timesheet code** (BIZ-016): a copy icon beside the row header's timesheet code number in
    the Fortnight grid copies it to the clipboard with visible confirmation.
  - **Timer midnight fix** (TEC-001): the running Timer's elapsed time is derived from the Entry's real
    start instead of local midnight, so it stays correct across a midnight boundary.
  - **Visible API errors + loading feedback** (TEC-002): a toast surfaces failed saves/loads instead of
    swallowing them silently; screens show loading feedback so the empty state no longer flashes before
    first data.
  - **WCAG-AA contrast + minimum text sizes** (TEC-003): the secondary-text token went from ~3.2:1 to
    4.68–5.38:1 against dark-theme surfaces; functional text (headers, totals, meta) floored at 11px.
  - **Label consistency + Activity dedup** (CHR-001): nav labels now match their screen titles; a Code's
    Activity line is hidden in grid/Entry rows when it merely repeats the project name.
  - See `.backlog/archive/UX.md` for the full ticket list and implementation notes.
- **Virtual-code resolution contract test** (TEC-004): the backend's `resolve_to_real_codes`
  (`services/fortnight.py`) and the frontend's `resolveChecklistRows` (`lib/checklist.ts`) both resolve
  virtual codes to their real code (ADR-0008) but stayed independent implementations — the frontend
  also folds in the live running-timer cell, which the server can't know about, so eliminating it in
  favor of server-resolved data would have meant polling every second. Instead, both are now asserted
  against a shared fixture (`tests/fixtures/virtual_code_resolution.json`) via a pytest test and a
  Vitest test, so a change to one rule that isn't mirrored in the other fails a test. No behavior
  change.
- **VCODE lot shipped**: virtual codes (ADR-0008) — user-created codes backed by exactly one real
  timesheet code, for finer classification than the timesheet system offers.
  - A virtual code borrows its real code's number, technical label, and Activities, and owns its own
    name and colour; `POST/PUT /api/codes/virtual` (create/edit), reusing `DELETE /api/codes/{id}`.
  - Two-level aggregation: the Fortnight/Review grid shows a virtual code as its own row; the
    Enter checklist resolves virtual codes to their real code, collapsing several virtual codes
    sharing one real code into a single timesheet line.
  - Code catalog: virtual codes listed among real ones with a "virtual" badge and backing real code;
    "New virtual code" and per-card edit/delete (delete guard when an Entry or a virtual code depends
    on it).
  - Code picker: lists virtual codes, supports creating one on the fly (picks the real code + name,
    reopens the picker to use it immediately), and prefills the description from the last comment used
    on that code + activity.
- **CORE lot shipped**: the SPA now runs entirely off the real `/api`, mock store removed.
  - Code catalog: `GET/POST/PUT/DELETE /api/codes`, `POST /api/codes/from-reference`, CSV import
    (`POST /api/catalog/import`, upsert by `code_number`); delete blocked while a code is in use.
  - Timer & entries: `POST /api/timer/start|switch|stop` (at most one running Entry per user, atomic
    switch), full CRUD on `/api/entries`; real to-the-minute durations, no rounding (ADR-0005).
  - Fortnight view: `GET /api/fortnight/{date}` aggregates Entries into the Code × Activity × Day
    timesheet-shaped matrix (1st–15th / 16th–end boundaries).
  - Entry checklist: `GET/PATCH/DELETE /api/fortnight/{date}/checklist`, derived from the fortnight
    grid, idempotent toggling, progress tracking.
  - Settings: `GET/PUT /api/settings` (work rhythm, density) and `POST/DELETE /api/settings/absences`,
    driving the fortnight grid's greying/striping.
  - Alembic migrations for all of the above (catalog, entries, checklist marks, settings & absences,
    reference codes).
- Project scaffold: `src/` layout, `pyproject.toml` (ruff / mypy strict / pytest, coverage ≥ 80%).
- FastAPI JSON API skeleton (`/api/health`) with the app factory serving the built SPA (ADR-0003).
- SQLAlchemy + Alembic setup, engine-agnostic; `User` model (ADR-0004, ADR-0007).
- React + Vite + TypeScript frontend shell (proxies `/api` in dev).
- Frontend: integrated the Claude Design UI — design tokens + global CSS, presentational components
  (AppShell, TimerBar, EntryRow, FortnightGrid, CodePicker, EntryEditor) and the Tracker / Fortnight /
  Checklist / Code catalog / Settings screens. Runs on an in-memory mock store pending the `/api` layer
  (see `docs/design/DESIGN_SPEC.md`).
- Frontend: made the Code catalog **editable** (create/edit/delete codes + their activities, via a
  `CodeEditor` modal; create-from-picker; delete blocked when a code is in use) and Settings
  **functional** (work rhythm, density, manual absences — driving the Fortnight grid).
- Modeled activities hierarchically: each Timesheet code owns its `Activity[]` (`{ sub-code, label }`),
  per code (replaces the fixed global activity list). Import CSV spec captured in ticket BIZ-002.
- Docker: multi-stage image (build SPA → Python runtime serving it) + `docker-compose.yml`.
- Governance: `CLAUDE.md`, `CONTRIBUTING.md`, `README.md`, `ROADMAP.md`, `CONTEXT.md`,
  `docs/adr/0001`–`0007`, `docs/design/handoff.md`, and the `.backlog/` structure.
