# BIZ-095 — Two one-click gestures lose data for good

ID: BIZ-095
Status: ✅ done
Type: UX
Priority: P1

## Parent

Lot POLISH — `.backlog/POLISH/PRD.md`. Extends the undo of **BIZ-011** (deleting an Entry offers an
Undo) to the two destructive gestures it did not cover. Found by the UI/UX review of 2026-12-30
(findings C01 and C19).

## Problem

- The ✕ next to the Timer clock deletes the running Entry at once: no confirmation, no undo. After
  three hours of tracking, one misclick beside the clock loses three hours. Deleting a *finished*
  Entry from the list, by contrast, has offered an Undo since BIZ-011.
- **Reset** on the Enter-in-Timesheet-system checklist clears every tick of the period at once, with
  no confirmation and no undo. It sat right next to the ¼h rounding toggle, in the same style. It is
  the costliest moment to lose the ticks: the user no longer knows what is already keyed into the
  Timesheet system.

## Outcome

- Discarding the Timer shows an **Undo** toast ("Timer discarded."). Undo restarts a Timer and sets
  it back to the discarded Entry's date, start, code, activity, description and Task. If another
  Timer was started in the meantime, the server refuses and the user is told so.
- **Reset** moved next to the "lines entered" counter, away from the rounding toggle. It is disabled
  while nothing is ticked, asks "Clear N ticks?" first, and offers an **Undo** that re-ticks exactly
  the cells that were ticked.
- The undo toast is now generic: one pending undo at a time, whatever the action.
- The ✕ has an accessible name ("Discard timer") and a tooltip that mentions the Undo.

## Acceptance

- [x] Discarding the running Timer can be undone; the restored Timer keeps its original start.
- [x] Reset asks for confirmation, names the number of ticks, and can be undone.
- [x] Reset is disabled when the period has no tick.
- [x] Deleting an Entry still offers its Undo (BIZ-011).
