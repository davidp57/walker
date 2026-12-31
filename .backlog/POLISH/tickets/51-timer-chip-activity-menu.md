# BIZ-094 — Changing only the activity of the running Timer is hard

ID: BIZ-094
Status: ✅ done
Type: UX
Priority: P2

## Parent

Lot POLISH — `.backlog/POLISH/PRD.md`. Builds on **BIZ-058** (a code change on the Timer edits the
running Entry in place) and reuses the split rule of **BIZ-093** (Switch blocks).

## Problem

Reported by David: when only the activity of the running work changes, Walker makes it awkward. The
task chip opens the full Code picker, and the current code is just one row among a couple of hundred,
name-sorted. To change the activity, the user has to search for the code they are already on.

## Solution

1. **Activity menu on the chip.** When the current code has more than one activity, the chip's
   activity line is a separate target. It opens a small menu with only that code's activities, the
   current one checked. A pick changes the activity in place (same Entry, same start). The code name
   keeps opening the Code picker. Keyboard: arrows, Home/End, Enter, Escape. ARIA `menu` /
   `menuitemradio`.
2. **Current code first in the Code picker.** Opened from the Timer, the picker shows a
   **Current code** section above the likely band, with its activities expanded and the current one
   marked. Hidden as soon as a query is typed, like the likely band.
3. **"from now".** While the Timer runs, each non-current activity in the menu has a second action
   that closes the running segment and opens a new one on the same code, with the new activity, the
   same description and the same Task link. Same mechanism as a Switch block, except that the
   description is kept: the work is the same, only its activity changed.

## Acceptance

- [x] The menu lists only the current code's activities, the current one checked.
- [x] A pick edits the running Entry in place; no new segment, no Code picker.
- [x] No menu when the code has a single activity or none.
- [x] The code name still opens the Code picker, which shows the current code first.
- [x] "from now" closes the segment and continues on the same code with the new activity and the
      same description; not offered for the current activity, nor while stopped.
- [x] The menu is keyboard-operable and exposes ARIA menu roles.
