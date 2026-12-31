//! The home-working planner (issue #184, L9/L9b): where each working day of a calendar year is (or
//! will be) worked, and the balance against a yearly allowance.
//!
//! A deliberate exception to ADR-0005's "no targets", decided by the user: it counts **days**, not
//! hours, and it never blocks anything — going over the allowance is only signalled.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};

use crate::store::WorkLocation;

/// What a calendar day is, for the planner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayKind {
    /// Not a rostered workday (weekend, part-time day).
    Off,
    Absence,
    Office,
    Home,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannerDay {
    pub date: NaiveDate,
    pub kind: DayKind,
    /// Today or earlier: realised rather than planned.
    pub past: bool,
    /// Set explicitly for that day, rather than following the weekly rhythm.
    pub explicit: bool,
}

/// The year's balance of home-working days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Balance {
    pub realised: u32,
    pub planned: u32,
    pub allowance: Option<u32>,
}

impl Balance {
    pub fn total(&self) -> u32 {
        self.realised + self.planned
    }

    /// Days left in the allowance; negative when it is exceeded.
    pub fn remaining(&self) -> Option<i64> {
        self.allowance.map(|a| i64::from(a) - i64::from(self.total()))
    }
}

/// The inputs: work rhythm and home rhythm (Sunday-first), Absences, explicit per-day choices.
pub struct PlannerInput<'a> {
    pub workdays: [bool; 7],
    pub home_weekdays: [bool; 7],
    pub absences: &'a [NaiveDate],
    pub explicit: &'a BTreeMap<NaiveDate, WorkLocation>,
    pub allowance: Option<u32>,
}

/// Classify one day. An explicit choice wins on a working day; an Absence wins over the rhythm.
pub fn classify(day: NaiveDate, today: NaiveDate, input: &PlannerInput<'_>) -> PlannerDay {
    let idx = day.weekday().num_days_from_sunday() as usize;
    let explicit = input.explicit.get(&day).copied();
    let kind = if input.absences.contains(&day) {
        DayKind::Absence
    } else if !input.workdays[idx] {
        DayKind::Off
    } else {
        match explicit {
            Some(WorkLocation::Home) => DayKind::Home,
            Some(WorkLocation::Office) => DayKind::Office,
            None if input.home_weekdays[idx] => DayKind::Home,
            None => DayKind::Office,
        }
    };
    PlannerDay { date: day, kind, past: day <= today, explicit: explicit.is_some() }
}

/// Every day of `year`, classified, and the year's balance.
pub fn year(year: i32, today: NaiveDate, input: &PlannerInput<'_>) -> (Vec<PlannerDay>, Balance) {
    let start = NaiveDate::from_ymd_opt(year, 1, 1).expect("1 January exists");
    let end = NaiveDate::from_ymd_opt(year, 12, 31).expect("31 December exists");
    let days: Vec<PlannerDay> =
        crate::period::days(start, end).into_iter().map(|d| classify(d, today, input)).collect();
    let mut balance = Balance { allowance: input.allowance, ..Balance::default() };
    for d in days.iter().filter(|d| d.kind == DayKind::Home) {
        if d.past {
            balance.realised += 1;
        } else {
            balance.planned += 1;
        }
    }
    (days, balance)
}

/// The explicit value to store when the user flips a working day: `None` when the new location is
/// what the weekly rhythm gives anyway, so the day follows later rhythm changes.
pub fn toggle(day: NaiveDate, current: DayKind, home_weekdays: &[bool; 7]) -> Option<WorkLocation> {
    let next = if current == DayKind::Home { WorkLocation::Office } else { WorkLocation::Home };
    let rhythm = if home_weekdays[day.weekday().num_days_from_sunday() as usize] {
        WorkLocation::Home
    } else {
        WorkLocation::Office
    };
    (next != rhythm).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    const WEEKDAYS: [bool; 7] = [false, true, true, true, true, true, false];
    // Home on Mondays and Fridays by default.
    const MON_FRI: [bool; 7] = [false, true, false, false, false, true, false];

    #[test]
    fn rhythm_absences_and_explicit_days_make_the_balance() {
        let absences = [d("2027-01-01")];
        let mut explicit = BTreeMap::new();
        explicit.insert(d("2027-01-05"), WorkLocation::Home); // a Tuesday at home
        explicit.insert(d("2027-01-08"), WorkLocation::Office); // a Friday at the office
        explicit.insert(d("2027-01-09"), WorkLocation::Home); // a Saturday: not a working day
        let input = PlannerInput {
            workdays: WEEKDAYS,
            home_weekdays: MON_FRI,
            absences: &absences,
            explicit: &explicit,
            allowance: Some(100),
        };
        let (days, balance) = year(2027, d("2027-01-06"), &input);
        assert_eq!(days.len(), 365);
        let kind = |s: &str| days.iter().find(|x| x.date == d(s)).unwrap().kind;
        assert_eq!(kind("2027-01-01"), DayKind::Absence, "an absence wins over the Friday rhythm");
        assert_eq!(kind("2027-01-04"), DayKind::Home);
        assert_eq!(kind("2027-01-05"), DayKind::Home);
        assert_eq!(kind("2027-01-08"), DayKind::Office);
        assert_eq!(kind("2027-01-09"), DayKind::Off);
        // Realised by 6 January: Mon 4 and Tue 5.
        assert_eq!(balance.realised, 2);
        // 52 Mondays + 53 Fridays in 2027 = 105 rhythm days; minus Fri 1 (absence), Mon 4 (past),
        // Fri 8 (office) = 102 planned.
        assert_eq!(balance.planned, 102);
        assert_eq!(balance.remaining(), Some(-4), "over the allowance is reported, not prevented");
    }

    #[test]
    fn no_allowance_means_no_remaining() {
        let explicit = BTreeMap::new();
        let input = PlannerInput {
            workdays: WEEKDAYS,
            home_weekdays: [false; 7],
            absences: &[],
            explicit: &explicit,
            allowance: None,
        };
        let (_, balance) = year(2027, d("2027-06-01"), &input);
        assert_eq!((balance.total(), balance.remaining()), (0, None));
    }

    #[test]
    fn toggling_back_to_the_rhythm_clears_the_override() {
        assert_eq!(toggle(d("2027-01-05"), DayKind::Office, &MON_FRI), Some(WorkLocation::Home));
        assert_eq!(toggle(d("2027-01-04"), DayKind::Office, &MON_FRI), None, "Monday is home by rhythm");
        assert_eq!(toggle(d("2027-01-04"), DayKind::Home, &MON_FRI), Some(WorkLocation::Office));
    }
}
