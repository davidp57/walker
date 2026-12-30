//! Timer rules (ADR-0006, BIZ-091).

use chrono::NaiveDate;

/// The minute a running Entry must be closed at.
///
/// A timer left running since an earlier day closes at **zero minutes** (Walker never invents a
/// duration, ADR-0005) and is left for the user to correct; a same-day close is clamped to the
/// start, against a clock that went backwards.
pub fn close_minute(entry_date: NaiveDate, start: i32, today: NaiveDate, at_minute: i32) -> i32 {
    if entry_date != today { start } else { at_minute.max(start) }
}

/// Elapsed seconds of a running Entry, anchored on its own date (correct across midnight).
pub fn elapsed_seconds(entry_date: NaiveDate, start: i32, now: chrono::NaiveDateTime) -> i64 {
    let started =
        entry_date.and_hms_opt(0, 0, 0).expect("midnight exists") + chrono::Duration::minutes(i64::from(start));
    (now - started).num_seconds().max(0)
}
