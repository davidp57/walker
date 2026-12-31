# Walker 2.0.0 — Walker becomes a Windows app

Walker now runs as a **native Windows application**: one `walker.exe`, no browser, no local web
server to keep alive. It opens in about half a second, uses around 45 MB of memory, and sits in the
notification area when its window is closed. The web version stays available and receives fixes.

## Your data comes with you

On its first start, the native Walker imports the web version's data once — codes real and virtual,
activities, reference catalog, entries and the running Timer, tasks, absences, settings and checklist
ticks. It copies the old database first and reads only the copy; the original is never written.
After the import, the two versions are independent.

## The same daily loop, faster

- **Timer bar** — Start in one click; **Stop always stays visible**, however narrow the window.
  Discarding a Timer can be undone. The start time is editable.
- **Activity** — the week's entries, newest first. Edit times and descriptions in place, merge,
  insert a break, resume, delete with Undo.
- **Code picker** — fully keyboard-driven: type, ↑/↓, Enter, Esc. One gesture picks code and
  activity; likely codes come first.
- **Timesheet period** — Review by code, or Enter in the Timesheet system in its own order, with
  optional quarter-hour rounding, a tick per cell and visible, copyable code numbers. Clearing the
  ticks asks first and can be undone.
- **Notification area** — the icon shows the running Timer and offers Start/Stop, Open and Quit.
- **Keyboard** — Ctrl+Enter, Ctrl+K, Ctrl+1…6; F1 lists them all.

## New: where you work

Mark each working day as **office or home**: a weekly rhythm in Settings, changed for a single day
from Activity or the period grid. The **Home planner** shows the whole year; click a day to plan it,
and keep an eye on the balance — days done, days planned, and what is left of a yearly allowance you
set. Going over is shown, never prevented.

## Before you upgrade

- **Quit the web version before the first start of the native one**, so its last changes are in the
  database the import reads.
- **The downloads changed names.** `walker.exe` is the native version. The web version's standalone
  program is now `walker-server-2.0.0.exe` and `walker-server-2.0.0-windows.zip`.
- **Scripts using the local API keep working.** The native version answers the period, checklist and
  codes routes on `127.0.0.1:8000` with the same JSON (configurable in Settings).
- **What the native version does not do yet:** several users and sign-in, the Markdown task editor,
  drag and drop on the task board, moving an entry to another day. The full list is in
  `desktop/README.md`.
