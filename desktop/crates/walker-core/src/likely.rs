//! Likely codes (BIZ-083, ADR-0015) and Switch targets (BIZ-093, ADR-0016).
//!
//! Each past day casts one vote per (code, activity) pair, worth that day's best-matching Entry: a
//! Gaussian on the distance between start minutes times a weekday factor. Scores only order the
//! list and are never shown. Reference: `src/walker/services/likely_codes.py` and
//! `switch_targets.py`.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

use crate::period::EntrySpan;

const HOUR_SIGMA_MINUTES: f64 = 90.0;
const HOUR_CUTOFF_MINUTES: f64 = 3.0 * HOUR_SIGMA_MINUTES;
const OTHER_WORKDAY_WEIGHT: f64 = 0.35;
const WINDOW_DAYS: i64 = 8 * 7;
const MIN_SCORE: f64 = 1.0;

pub const DEFAULT_LIKELY_COUNT: u32 = 5;
pub const MAX_LIKELY_COUNT: u32 = 10;
pub const DEFAULT_SWITCH_COUNT: u32 = 4;
pub const MAX_SWITCH_COUNT: u32 = 10;

/// A code as the ranking sees it: activities are already resolved (borrowed for a virtual code).
#[derive(Debug, Clone)]
pub struct RankableCode {
    pub id: i64,
    pub name: String,
    pub activities: Vec<String>,
    /// Hidden from every picker: `backing_only` or `obsolete` codes are never proposed.
    pub hidden: bool,
}

fn hour_weight(minutes_apart: i32) -> f64 {
    let d = f64::from(minutes_apart);
    if d >= HOUR_CUTOFF_MINUTES {
        return 0.0;
    }
    (-(d * d) / (2.0 * HOUR_SIGMA_MINUTES * HOUR_SIGMA_MINUTES)).exp()
}

fn is_workday(on: NaiveDate, workdays: &[bool; 7]) -> bool {
    workdays[on.weekday().num_days_from_sunday() as usize]
}

/// Rank the (code id, activity) pairs by habit at `at`, best first, at most `limit`.
pub fn likely_codes(
    codes: &[RankableCode],
    entries: &[EntrySpan],
    workdays: &[bool; 7],
    at: NaiveDateTime,
    limit: usize,
) -> Vec<(i64, String)> {
    if limit == 0 {
        return Vec::new();
    }
    let context_day = at.date();
    let context_minute = (at.hour() * 60 + at.minute()) as i32;
    let context_is_workday = is_workday(context_day, workdays);
    let since = context_day - Duration::days(WINDOW_DAYS);

    let names: HashMap<i64, &str> = codes.iter().filter(|c| !c.hidden).map(|c| (c.id, c.name.as_str())).collect();
    let proposable: HashSet<(i64, &str)> =
        codes.iter().filter(|c| !c.hidden).flat_map(|c| c.activities.iter().map(move |a| (c.id, a.as_str()))).collect();

    let mut best_vote: HashMap<(i64, &str, NaiveDate), f64> = HashMap::new();
    for entry in entries {
        let (Some(code_id), Some(activity), Some(_)) = (entry.code_id, entry.activity.as_deref(), entry.end) else {
            continue;
        };
        if entry.date < since || entry.date >= context_day || !proposable.contains(&(code_id, activity)) {
            continue;
        }
        if is_workday(entry.date, workdays) != context_is_workday {
            continue;
        }
        let day_weight = if entry.date.weekday() == context_day.weekday() { 1.0 } else { OTHER_WORKDAY_WEIGHT };
        let vote = hour_weight((entry.start - context_minute).abs()) * day_weight;
        if vote <= 0.0 {
            continue;
        }
        let slot = best_vote.entry((code_id, activity, entry.date)).or_insert(0.0);
        if vote > *slot {
            *slot = vote;
        }
    }

    // Sum the day votes in date order so the floating-point result does not depend on hashing.
    let mut by_day: Vec<_> = best_vote.into_iter().collect();
    by_day.sort_by(|a, b| a.0.cmp(&b.0));
    let mut scores: BTreeMap<(i64, &str), f64> = BTreeMap::new();
    for ((code_id, activity, _), vote) in by_day {
        *scores.entry((code_id, activity)).or_insert(0.0) += vote;
    }

    let mut ranked: Vec<(i64, &str, f64)> =
        scores.into_iter().filter(|(_, s)| *s >= MIN_SCORE).map(|((c, a), s)| (c, a, s)).collect();
    ranked.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| names[&a.0].cmp(names[&b.0])).then_with(|| a.1.cmp(b.1)));
    ranked.into_iter().take(limit).map(|(c, a, _)| (c, a.to_owned())).collect()
}

/// One Switch block: a code, the activity a plain click starts, and the activities of its menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchTarget {
    pub code_id: i64,
    pub activity: String,
    pub activities: Vec<String>,
}

/// The codes the Switch blocks offer at `at`: habit picks first, recency fills the rest, then
/// sorted by code name (positions must not shuffle with the hour).
pub fn switch_targets(
    codes: &[RankableCode],
    entries: &[EntrySpan],
    workdays: &[bool; 7],
    at: NaiveDateTime,
    limit: usize,
    exclude_code_id: Option<i64>,
) -> Vec<SwitchTarget> {
    if limit == 0 {
        return Vec::new();
    }
    let visible: HashMap<i64, &RankableCode> = codes.iter().filter(|c| !c.hidden).map(|c| (c.id, c)).collect();
    let usable = |code_id: i64, activity: &str| {
        Some(code_id) != exclude_code_id
            && visible.get(&code_id).is_some_and(|c| c.activities.iter().any(|a| a == activity))
    };

    let mut chosen: Vec<(i64, String)> = Vec::new();
    for (code_id, activity) in likely_codes(codes, entries, workdays, at, 4 * MAX_SWITCH_COUNT as usize) {
        if chosen.len() >= limit {
            break;
        }
        if usable(code_id, &activity) && !chosen.iter().any(|(c, _)| *c == code_id) {
            chosen.push((code_id, activity));
        }
    }
    if chosen.len() < limit {
        let mut recent: Vec<&EntrySpan> =
            entries.iter().filter(|e| e.end.is_some() && e.code_id.is_some() && e.activity.is_some()).collect();
        recent.sort_by_key(|e| std::cmp::Reverse((e.date, e.start)));
        for entry in recent {
            if chosen.len() >= limit {
                break;
            }
            let (code_id, activity) = (entry.code_id.unwrap_or_default(), entry.activity.as_deref().unwrap_or(""));
            if usable(code_id, activity) && !chosen.iter().any(|(c, _)| *c == code_id) {
                chosen.push((code_id, activity.to_owned()));
            }
        }
    }
    let mut targets: Vec<SwitchTarget> = chosen
        .into_iter()
        .map(|(code_id, activity)| SwitchTarget { code_id, activity, activities: visible[&code_id].activities.clone() })
        .collect();
    targets.sort_by(|a, b| {
        visible[&a.code_id]
            .name
            .to_lowercase()
            .cmp(&visible[&b.code_id].name.to_lowercase())
            .then(a.code_id.cmp(&b.code_id))
    });
    targets
}
