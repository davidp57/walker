# Walker 1.16.1 — picking a code leaves your description alone

A small corrective release.

## Picking a code no longer brings back an old comment

Choosing a code + activity used to fill the description with the last comment you had used on that
pair. Clearing it did not help: the next time you picked the same code, the old comment came back,
because the entry you had just cleared was simply skipped.

Picking a code now leaves the description exactly as it is — on the running Timer, on a new entry and
on an existing one. Your past comments are still one click away in the Timer bar's comment
suggestions.

## Dependencies

Frontend dependencies are up to date, including the HTML sanitizer DOMPurify (3.4.11 → 3.4.17).

## Before you upgrade

**No migration, and nothing breaks.**
