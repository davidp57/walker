//! Timesheet periods and their aggregation into the Code × Activity × Day grid
//! (BIZ-004, BIZ-065, BIZ-070, ADR-0005, ADR-0008, ADR-0009).
//!
//! No rounding and no target: cells are exact summed minutes. Days are keyed by day-of-month,
//! which stays unambiguous for every scheme (a week crosses at most one month boundary).

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// The three fixed Timesheet period schemes (ADR-0009).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodScheme {
    Weekly,
    #[default]
    SemiMonthly,
    Monthly,
}

impl PeriodScheme {
    /// Parse the stored value; anything unknown falls back to the default (semi-monthly).
    pub fn parse(value: &str) -> Self {
        match value {
            "weekly" => Self::Weekly,
            "monthly" => Self::Monthly,
            _ => Self::SemiMonthly,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::SemiMonthly => "semi_monthly",
            Self::Monthly => "monthly",
        }
    }
}

/// The last day of `on`'s month.
pub fn month_end(on: NaiveDate) -> NaiveDate {
    let (y, m) = if on.month() == 12 { (on.year() + 1, 1) } else { (on.year(), on.month() + 1) };
    NaiveDate::from_ymd_opt(y, m, 1).expect("valid first of month") - Duration::days(1)
}

/// The first day of `on`'s month.
pub fn month_start(on: NaiveDate) -> NaiveDate {
    on.with_day(1).expect("day 1 exists")
}

/// The (start, end) of the Timesheet period containing `on`.
pub fn period_bounds(scheme: PeriodScheme, on: NaiveDate) -> (NaiveDate, NaiveDate) {
    match scheme {
        PeriodScheme::Weekly => {
            let start = on - Duration::days(i64::from(on.weekday().num_days_from_monday()));
            (start, start + Duration::days(6))
        }
        PeriodScheme::Monthly => (month_start(on), month_end(on)),
        PeriodScheme::SemiMonthly => {
            if on.day() <= 15 {
                (month_start(on), on.with_day(15).expect("day 15 exists"))
            } else {
                (on.with_day(16).expect("day 16 exists"), month_end(on))
            }
        }
    }
}

/// Every date of `[start, end]`.
pub fn days(start: NaiveDate, end: NaiveDate) -> Vec<NaiveDate> {
    start.iter_days().take_while(|d| *d <= end).collect()
}

/// The slice of an Entry the aggregation needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntrySpan {
    pub date: NaiveDate,
    pub start: i32,
    /// `None` for the running Entry.
    pub end: Option<i32>,
    pub code_id: Option<i64>,
    pub activity: Option<String>,
    /// `true` when the Entry was added by hand rather than tracked by the Timer (BIZ-065).
    pub manual: bool,
}

/// One Code × Activity row: minutes summed per day-of-month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodRow {
    pub code_id: i64,
    pub activity: String,
    pub minutes_by_day: BTreeMap<u32, i32>,
    /// Per day: the cell aggregates at least one manual Entry (BIZ-065).
    pub manual_by_day: BTreeMap<u32, bool>,
}

impl PeriodRow {
    pub fn total(&self) -> i32 {
        self.minutes_by_day.values().sum()
    }
}

/// The aggregated grid of one Timesheet period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodGrid {
    pub start: NaiveDate,
    pub end: NaiveDate,
    /// Sorted by (code id, activity).
    pub rows: Vec<PeriodRow>,
    /// Per day: completed minutes left out of the matrix for lack of a code or an activity (BIZ-070).
    pub uncategorized_by_day: BTreeMap<u32, i32>,
}

type Cells = BTreeMap<(i64, String), (BTreeMap<u32, i32>, BTreeMap<u32, bool>)>;

fn rows_from(cells: Cells) -> Vec<PeriodRow> {
    cells
        .into_iter()
        .map(|((code_id, activity), (minutes_by_day, manual_by_day))| PeriodRow {
            code_id,
            activity,
            minutes_by_day,
            manual_by_day,
        })
        .collect()
}

/// Aggregate the completed Entries of `on`'s period. Entries outside the period and the running
/// Entry are ignored; Entries missing a code or an activity go to `uncategorized_by_day`.
pub fn aggregate(entries: &[EntrySpan], scheme: PeriodScheme, on: NaiveDate) -> PeriodGrid {
    let (start, end) = period_bounds(scheme, on);
    let mut cells: Cells = BTreeMap::new();
    let mut uncategorized = BTreeMap::new();
    for entry in entries.iter().filter(|e| e.date >= start && e.date <= end) {
        let Some(end_minute) = entry.end else { continue };
        let minutes = (end_minute - entry.start).max(0);
        let day = entry.date.day();
        match (entry.code_id, entry.activity.as_deref()) {
            (Some(code_id), Some(activity)) if !activity.is_empty() => {
                let (by_day, manual) = cells.entry((code_id, activity.to_owned())).or_default();
                *by_day.entry(day).or_default() += minutes;
                *manual.entry(day).or_default() |= entry.manual;
            }
            _ => *uncategorized.entry(day).or_default() += minutes,
        }
    }
    PeriodGrid { start, end, rows: rows_from(cells), uncategorized_by_day: uncategorized }
}

/// Collapse virtual-code rows into their real code (ADR-0008): several virtual codes sharing one
/// real code merge into one `(real code, activity)` row with exact summed minutes.
/// `real_code_of` returns the real code an id resolves to (itself for a real code).
pub fn resolve_to_real_codes(grid: &PeriodGrid, real_code_of: impl Fn(i64) -> i64) -> PeriodGrid {
    let mut cells: Cells = BTreeMap::new();
    for row in &grid.rows {
        let (by_day, manual) = cells.entry((real_code_of(row.code_id), row.activity.clone())).or_default();
        for (day, minutes) in &row.minutes_by_day {
            *by_day.entry(*day).or_default() += minutes;
        }
        for (day, flag) in &row.manual_by_day {
            *manual.entry(*day).or_default() |= flag;
        }
    }
    PeriodGrid {
        start: grid.start,
        end: grid.end,
        rows: rows_from(cells),
        uncategorized_by_day: grid.uncategorized_by_day.clone(),
    }
}
