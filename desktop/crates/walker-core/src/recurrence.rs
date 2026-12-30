//! Recurring Task due dates (BIZ-025, BIZ-086). Pure: every input is a plain value.
//!
//! `next_due_date` advances *past* a due date (roll-forward on completion); `first_due_date` gives
//! the first occurrence *at or after* a date (seeding a new rule). Reference:
//! `src/walker/services/recurrence.py`.

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::period::{PeriodScheme, month_end, period_bounds};

/// Which end of a Timesheet period a period-relative rule hangs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    Start,
    End,
}

/// A recurrence rule, stored as JSON with a `kind` tag (same shape as the server).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rule {
    EveryNDays {
        n: u32,
    },
    /// Weekdays are Monday = 0 … Sunday = 6.
    Weekly {
        weekdays: Vec<u32>,
    },
    Monthly {
        day: u32,
    },
    PeriodRelative {
        anchor: Anchor,
        offset_days: i32,
    },
}

impl Rule {
    /// Validate the rule's values (the JSON shape is checked by deserialization).
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::EveryNDays { n } if *n == 0 => Err("n must be positive".into()),
            Self::Weekly { weekdays } if weekdays.is_empty() => Err("weekdays must not be empty".into()),
            Self::Weekly { weekdays } if weekdays.iter().any(|d| *d > 6) => Err("weekdays must be within 0..6".into()),
            Self::Monthly { day } if !(1..=31).contains(day) => Err("day must be within 1..31".into()),
            _ => Ok(()),
        }
    }

    /// A short English description for the UI.
    pub fn describe(&self) -> String {
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        match self {
            Self::EveryNDays { n } => format!("Every {n} days"),
            Self::Weekly { weekdays } => {
                let names: Vec<&str> = weekdays.iter().filter_map(|d| NAMES.get(*d as usize).copied()).collect();
                format!("Weekly on {}", names.join(", "))
            }
            Self::Monthly { day } => format!("Monthly on day {day}"),
            Self::PeriodRelative { anchor, offset_days } => {
                let at = match anchor {
                    Anchor::Start => "period start",
                    Anchor::End => "period end",
                };
                match offset_days {
                    0 => format!("At {at}"),
                    n if *n > 0 => format!("{n} working days after {at}"),
                    n => format!("{} working days before {at}", -n),
                }
            }
        }
    }
}

/// The calendar of working days: a Sunday-first work rhythm plus Absence days.
#[derive(Debug, Clone, Copy)]
pub struct WorkCalendar<'a> {
    /// Index 0 = Sunday … 6 = Saturday.
    pub workdays: [bool; 7],
    pub absences: &'a [NaiveDate],
}

impl WorkCalendar<'_> {
    pub fn is_rostered(&self, on: NaiveDate) -> bool {
        self.workdays[on.weekday().num_days_from_sunday() as usize]
    }

    pub fn is_working_day(&self, on: NaiveDate) -> bool {
        self.is_rostered(on) && !self.absences.contains(&on)
    }

    fn shift_working_days(&self, start: NaiveDate, offset: i32) -> NaiveDate {
        let step = if offset >= 0 { 1 } else { -1 };
        let mut remaining = offset.abs();
        let mut current = start;
        // A calendar with no working day at all would loop for ever; a year of steps is the bound.
        let mut guard = 0;
        while remaining > 0 && guard < 3660 {
            current += Duration::days(step);
            if self.is_working_day(current) {
                remaining -= 1;
            }
            guard += 1;
        }
        if offset == 0 {
            while !self.is_working_day(current) && guard < 3660 {
                current -= Duration::days(1);
                guard += 1;
            }
        }
        current
    }
}

/// Parse a Sunday-first `"0111110"` work rhythm.
pub fn parse_workdays(value: &str) -> [bool; 7] {
    let mut out = [false, true, true, true, true, true, false];
    if value.chars().count() == 7 {
        for (i, c) in value.chars().enumerate() {
            out[i] = c == '1';
        }
    }
    out
}

/// Format a work rhythm back into its stored `"0111110"` form.
pub fn format_workdays(workdays: &[bool; 7]) -> String {
    workdays.iter().map(|w| if *w { '1' } else { '0' }).collect()
}

fn add_month(on: NaiveDate) -> NaiveDate {
    let (y, m) = if on.month() == 12 { (on.year() + 1, 1) } else { (on.year(), on.month() + 1) };
    NaiveDate::from_ymd_opt(y, m, 1).expect("valid first of month")
}

fn clamp_day(first_of_month: NaiveDate, day: u32) -> NaiveDate {
    let last = month_end(first_of_month).day();
    first_of_month.with_day(day.min(last)).expect("clamped day exists")
}

fn next_weekly(weekdays: &[u32], from: NaiveDate) -> NaiveDate {
    (1..=7)
        .map(|d| from + Duration::days(d))
        .find(|c| weekdays.contains(&c.weekday().num_days_from_monday()))
        .unwrap_or(from + Duration::days(7))
}

fn next_monthly(day: u32, from: NaiveDate) -> NaiveDate {
    clamp_day(add_month(from.with_day(1).expect("day 1")), day)
}

fn period_occurrence(
    anchor: Anchor,
    offset: i32,
    scheme: PeriodScheme,
    within: NaiveDate,
    cal: &WorkCalendar<'_>,
) -> NaiveDate {
    let (start, end) = period_bounds(scheme, within);
    cal.shift_working_days(if anchor == Anchor::Start { start } else { end }, offset)
}

fn next_period_relative(
    anchor: Anchor,
    offset: i32,
    scheme: PeriodScheme,
    current: NaiveDate,
    cal: &WorkCalendar<'_>,
) -> NaiveDate {
    let (_, end) = period_bounds(scheme, current);
    period_occurrence(anchor, offset, scheme, end + Duration::days(1), cal)
}

/// Advance a recurring Task past `current_due` — the roll-forward on completion.
pub fn next_due_date(rule: &Rule, scheme: PeriodScheme, current_due: NaiveDate, cal: &WorkCalendar<'_>) -> NaiveDate {
    match rule {
        Rule::EveryNDays { n } => current_due + Duration::days(i64::from(*n)),
        Rule::Weekly { weekdays } => next_weekly(weekdays, current_due),
        Rule::Monthly { day } => next_monthly(*day, current_due),
        Rule::PeriodRelative { anchor, offset_days } => {
            next_period_relative(*anchor, *offset_days, scheme, current_due, cal)
        }
    }
}

/// The rule's first occurrence at or after `on` — the due date to seed a new rule with.
pub fn first_due_date(rule: &Rule, scheme: PeriodScheme, on: NaiveDate, cal: &WorkCalendar<'_>) -> NaiveDate {
    match rule {
        Rule::EveryNDays { .. } => on,
        Rule::Weekly { weekdays } => {
            if weekdays.contains(&on.weekday().num_days_from_monday()) {
                on
            } else {
                next_weekly(weekdays, on)
            }
        }
        Rule::Monthly { day } => {
            let this_month = clamp_day(on.with_day(1).expect("day 1"), *day);
            if this_month >= on { this_month } else { next_monthly(*day, on) }
        }
        Rule::PeriodRelative { anchor, offset_days } => {
            let occurrence = period_occurrence(*anchor, *offset_days, scheme, on, cal);
            if occurrence >= on { occurrence } else { next_period_relative(*anchor, *offset_days, scheme, on, cal) }
        }
    }
}
