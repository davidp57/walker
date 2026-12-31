//! Building the UI models from the store.

use std::collections::HashMap;
use std::rc::Rc;

use slint::{Color, ModelRc, SharedString, VecModel};
use walker_core::chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use walker_core::likely::{likely_codes, switch_targets};
use walker_core::overlaps::{Interval, detect_overlaps};
use walker_core::period::EntrySpan;
use walker_core::search::normalize_for_search;
use walker_core::store::{Code, Settings, Store, WorkLocation};
use walker_core::time::{format_clock, format_duration};

use crate::{DayGroup, EntryRow, PickRow, SwitchBlock};

pub fn color(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    match (h.len(), u32::from_str_radix(h, 16)) {
        (6, Ok(v)) => Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8),
        _ => Color::from_rgb_u8(0x86, 0x8d, 0x9b),
    }
}

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

pub fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

pub fn minute_of(now: NaiveDateTime) -> i32 {
    (now.hour() * 60 + now.minute()) as i32
}

/// Monday of `on`'s week.
pub fn week_start(on: NaiveDate) -> NaiveDate {
    on - Duration::days(i64::from(on.weekday().num_days_from_monday()))
}

/// The effective work location of a day: an explicit choice, else the weekly rhythm. `None` for a
/// day that is not worked (off day or Absence).
pub fn location_of(
    day: NaiveDate,
    settings: &Settings,
    explicit: &HashMap<NaiveDate, WorkLocation>,
) -> Option<WorkLocation> {
    let idx = day.weekday().num_days_from_sunday() as usize;
    if !settings.workdays[idx] || settings.absences.iter().any(|(d, _)| *d == day) {
        return explicit.get(&day).copied();
    }
    Some(explicit.get(&day).copied().unwrap_or(if settings.home_weekdays[idx] {
        WorkLocation::Home
    } else {
        WorkLocation::Office
    }))
}

pub struct ActivityView {
    pub days: Vec<DayGroup>,
    pub range_label: String,
    pub week_total: String,
}

/// The visible week, newest day first, newest entry first within a day (BIZ-060).
pub fn activity(store: &Store, week: NaiveDate, now: NaiveDateTime) -> walker_core::store::Result<ActivityView> {
    let end = week + Duration::days(6);
    let codes: HashMap<i64, Code> = store.codes()?.into_iter().map(|c| (c.id, c)).collect();
    let tasks: HashMap<i64, String> = store.tasks()?.into_iter().map(|t| (t.id, t.title)).collect();
    let settings = store.settings()?;
    let explicit: HashMap<NaiveDate, WorkLocation> = store.work_locations(week, end)?.into_iter().collect();
    let entries = store.entries_between(week, end)?;
    let today = now.date();
    let mut week_minutes = 0;
    let mut days = Vec::new();
    for offset in (0..7).rev() {
        let day = week + Duration::days(offset);
        let mut list: Vec<_> = entries.iter().filter(|e| e.date == day).cloned().collect();
        if day > today && list.is_empty() {
            continue;
        }
        let live = |e: &walker_core::store::Entry| -> i32 {
            if e.is_running() && e.date == today { (minute_of(now) - e.start).max(0) } else { e.minutes() }
        };
        let total: i32 = list.iter().map(live).sum();
        week_minutes += total;
        let overlaps = detect_overlaps(
            &list.iter().map(|e| Interval { id: e.id, start: e.start, end: e.end }).collect::<Vec<_>>(),
        );
        list.sort_by_key(|e| (e.start, e.id));
        let mut rows = Vec::new();
        for (i, e) in list.iter().enumerate() {
            let code = e.code_id.and_then(|c| codes.get(&c));
            let prev = i.checked_sub(1).map(|p| &list[p]);
            rows.push(EntryRow {
                id: e.id as i32,
                start: ss(format_clock(e.start)),
                end: ss(e.end.map(format_clock).unwrap_or_default()),
                duration: ss(format_duration(live(e))),
                running: e.is_running(),
                code_name: ss(code.map(|c| c.name.as_str()).unwrap_or("")),
                code_number: ss(code.map(|c| c.number.as_str()).unwrap_or("")),
                activity: ss(e.activity.as_deref().unwrap_or("")),
                color: code.map_or(Color::default(), |c| color(&c.color)),
                has_code: code.is_some(),
                categorized: e.is_categorized() || e.is_running(),
                description: ss(e.description.as_deref().unwrap_or("")),
                manual: e.source.as_deref() == Some("manual"),
                overlap: overlaps.get(&e.id).is_some_and(|o| !o.partners.is_empty()),
                can_merge_prev: prev
                    .is_some_and(|p| p.code_id == e.code_id && p.activity == e.activity && e.code_id.is_some()),
                task: ss(e.task_id.and_then(|t| tasks.get(&t)).map(String::as_str).unwrap_or("")),
            });
        }
        rows.reverse();
        let label = if day == today {
            format!("Today · {}", day.format("%a %d %b"))
        } else if day == today - Duration::days(1) {
            format!("Yesterday · {}", day.format("%a %d %b"))
        } else {
            day.format("%A %d %b").to_string()
        };
        days.push(DayGroup {
            date: ss(day.format("%Y-%m-%d").to_string()),
            label: ss(label),
            total: ss(format_duration(total)),
            today: day == today,
            location: ss(location_of(day, &settings, &explicit).map_or("", |l| l.as_str())),
            entries: model(rows),
        });
    }
    Ok(ActivityView {
        days,
        range_label: format!("{} – {}", week.format("%d %b"), end.format("%d %b %Y")),
        week_total: format_duration(week_minutes),
    })
}

/// Completed Entries of the last 31 days still missing a code or an activity.
pub fn uncategorized_count(store: &Store, today: NaiveDate) -> walker_core::store::Result<i32> {
    Ok(store
        .entries_between(today - Duration::days(31), today)?
        .iter()
        .filter(|e| !e.is_running() && !e.is_categorized())
        .count() as i32)
}

fn spans(store: &Store) -> walker_core::store::Result<Vec<EntrySpan>> {
    Ok(store.all_entries()?.iter().map(|e| e.span()).collect())
}

pub fn switch_blocks(store: &Store, now: NaiveDateTime) -> walker_core::store::Result<Vec<SwitchBlock>> {
    let settings = store.settings()?;
    let running_code = store.running()?.and_then(|e| e.code_id);
    let codes = store.codes()?;
    let targets = switch_targets(
        &store.rankable_codes()?,
        &spans(store)?,
        &settings.workdays,
        now,
        settings.pref_u32("switch_count") as usize,
        running_code,
    );
    Ok(targets
        .into_iter()
        .filter_map(|t| {
            let c = codes.iter().find(|c| c.id == t.code_id)?;
            Some(SwitchBlock {
                code_id: c.id as i32,
                name: ss(&c.name),
                activity: ss(&t.activity),
                color: color(&c.color),
            })
        })
        .collect())
}

fn header(name: &str) -> PickRow {
    PickRow { header: true, name: ss(name), ..Default::default() }
}

fn pair(c: &Code, activity: &str) -> PickRow {
    PickRow {
        code_id: c.id as i32,
        activity: ss(activity),
        name: ss(&c.name),
        number: ss(&c.number),
        color: color(&c.color),
        header: false,
        reference: false,
    }
}

/// The code picker's rows: likely pairs first (empty query), then the user's codes by name, then
/// the reference catalog (non-empty query). `first` puts a code first (the Timer's current code).
pub fn pick_rows(
    store: &Store,
    query: &str,
    now: NaiveDateTime,
    first: Option<i64>,
) -> walker_core::store::Result<Vec<PickRow>> {
    let q = normalize_for_search(query);
    let codes: Vec<Code> = store.codes()?.into_iter().filter(Code::is_pickable).collect();
    let mut rows = Vec::new();
    if q.is_empty() {
        let settings = store.settings()?;
        let likely = likely_codes(
            &store.rankable_codes()?,
            &spans(store)?,
            &settings.workdays,
            now,
            settings.pref_u32("likely_count") as usize,
        );
        if !likely.is_empty() {
            rows.push(header("Likely now"));
            for (id, activity) in likely {
                if let Some(c) = codes.iter().find(|c| c.id == id) {
                    rows.push(pair(c, &activity));
                }
            }
        }
    }
    let mut mine = Vec::new();
    let mut ordered: Vec<&Code> = codes.iter().collect();
    if let Some(f) = first {
        ordered.sort_by_key(|c| c.id != f);
    }
    for c in ordered {
        let code_match =
            q.is_empty() || normalize_for_search(&format!("{} {} {}", c.number, c.name, c.label)).contains(&q);
        if c.activities.is_empty() {
            if code_match {
                mine.push(pair(c, ""));
            }
            continue;
        }
        for a in &c.activities {
            if code_match || normalize_for_search(&a.label).contains(&q) {
                mine.push(pair(c, &a.label));
            }
        }
    }
    if !mine.is_empty() {
        rows.push(header("Your codes"));
        rows.extend(mine);
    }
    if !q.is_empty() {
        let refs = store.search_reference(query, 20)?;
        if !refs.is_empty() {
            rows.push(header("Reference catalog — Enter adds the code"));
            for r in refs {
                rows.push(PickRow {
                    code_id: 0,
                    activity: ss(format!("{} activities", r.activities.len())),
                    name: ss(&r.name),
                    number: ss(&r.number),
                    color: Color::default(),
                    header: false,
                    reference: true,
                });
            }
        }
    }
    Ok(rows)
}
