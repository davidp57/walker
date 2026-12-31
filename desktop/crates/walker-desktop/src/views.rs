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

use crate::{DayGroup, EntryRow, GridCell, GridDay, GridRow, PickRow, SwitchBlock};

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
    pub has_more: bool,
}

/// How many days that hold entries one page of the Activity history adds.
pub const HISTORY_PAGE: usize = 14;

/// The days the Activity history shows: the anchor (today, or the date jumped to) even when empty,
/// then the days holding entries, newest first.
pub fn history_days(anchor: NaiveDate, entry_days: &[NaiveDate]) -> Vec<NaiveDate> {
    let mut days: Vec<NaiveDate> =
        std::iter::once(anchor).chain(entry_days.iter().copied().filter(|d| *d <= anchor)).collect();
    days.sort_unstable_by(|a, b| b.cmp(a));
    days.dedup();
    days
}

/// The Activity history from `anchor` back, `day_count` days with entries; newest day first,
/// newest entry first within a day (BIZ-060).
pub fn activity(
    store: &Store,
    anchor: NaiveDate,
    day_count: usize,
    now: NaiveDateTime,
) -> walker_core::store::Result<ActivityView> {
    let shown = history_days(anchor, &store.entry_days(anchor, day_count)?);
    let oldest = *shown.last().unwrap_or(&anchor);
    let has_more = !store.entry_days(oldest - Duration::days(1), 1)?.is_empty();
    let codes: HashMap<i64, Code> = store.codes()?.into_iter().map(|c| (c.id, c)).collect();
    let tasks: HashMap<i64, String> = store.tasks()?.into_iter().map(|t| (t.id, t.title)).collect();
    let settings = store.settings()?;
    let explicit: HashMap<NaiveDate, WorkLocation> = store.work_locations(oldest, anchor)?.into_iter().collect();
    let entries = store.entries_between(oldest, anchor)?;
    let today = now.date();
    let mut days = Vec::new();
    for day in shown.iter().copied() {
        let mut list: Vec<_> = entries.iter().filter(|e| e.date == day).cloned().collect();
        if day > today && list.is_empty() {
            continue;
        }
        let live = |e: &walker_core::store::Entry| -> i32 {
            if e.is_running() && e.date == today { (minute_of(now) - e.start).max(0) } else { e.minutes() }
        };
        let total: i32 = list.iter().map(live).sum();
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
    let range_label = if oldest == anchor {
        anchor.format("%a %d %b %Y").to_string()
    } else {
        format!("{} – {}", oldest.format("%d %b %Y"), anchor.format("%d %b %Y"))
    };
    Ok(ActivityView { days, range_label, has_more })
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
    real_only: bool,
) -> walker_core::store::Result<Vec<PickRow>> {
    let q = normalize_for_search(query);
    let codes: Vec<Code> =
        store.codes()?.into_iter().filter(|c| c.is_pickable() && !(real_only && c.is_virtual())).collect();
    let mut rows = Vec::new();
    if q.is_empty() && !real_only {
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

pub struct PeriodView {
    pub label: String,
    pub days: Vec<GridDay>,
    pub rows: Vec<GridRow>,
    pub total: String,
    pub uncategorized: String,
    pub entered: i32,
    pub count: i32,
}

/// The Timesheet period grid: Review (own codes, to the minute) or Enter (resolved to real codes,
/// in the Timesheet system's order, with ticks and optional quarter-hour rounding).
pub fn period(
    store: &Store,
    on: NaiveDate,
    enter: bool,
    rounding: bool,
    today: NaiveDate,
) -> walker_core::store::Result<PeriodView> {
    use walker_core::enter_order::{OrderKey, compare_timesheet_order};
    use walker_core::rounding::round_quarter_hour_carry;

    let settings = store.settings()?;
    let (grid, resolved) = store.period_grid(on)?;
    let codes: HashMap<i64, Code> = store.codes()?.into_iter().map(|c| (c.id, c)).collect();
    let dates = walker_core::period::days(grid.start, grid.end);
    let explicit: HashMap<NaiveDate, WorkLocation> = store.work_locations(grid.start, grid.end)?.into_iter().collect();
    let checklist = if enter { Some(store.checklist(on)?) } else { None };

    let mut rows = if enter { resolved.rows } else { grid.rows };
    let key = |r: &walker_core::period::PeriodRow| codes.get(&r.code_id);
    if enter {
        rows.sort_by(|a, b| {
            let (ca, cb) = (key(a), key(b));
            let k = |c: Option<&Code>, r: &walker_core::period::PeriodRow| {
                (
                    c.and_then(|c| c.code_type.clone()),
                    c.and_then(|c| c.customer.clone()),
                    c.map(|c| c.label.clone()).unwrap_or_default(),
                    r.activity.clone(),
                )
            };
            let (ka, kb) = (k(ca, a), k(cb, b));
            compare_timesheet_order(
                &OrderKey { code_type: ka.0.as_deref(), customer: ka.1.as_deref(), label: &ka.2, activity: &ka.3 },
                &OrderKey { code_type: kb.0.as_deref(), customer: kb.1.as_deref(), label: &kb.2, activity: &kb.3 },
            )
        });
    } else {
        rows.sort_by(|a, b| {
            let name = |r: &walker_core::period::PeriodRow| key(r).map(|c| c.name.to_lowercase()).unwrap_or_default();
            name(a).cmp(&name(b)).then(a.activity.cmp(&b.activity))
        });
    }

    // Per day, the displayed value of each row (rounded with carry in Enter, if asked).
    let real = |r: &walker_core::period::PeriodRow, d: NaiveDate| r.minutes_by_day.get(&d.day()).copied().unwrap_or(0);
    let mut shown: Vec<Vec<i32>> = rows.iter().map(|r| dates.iter().map(|d| real(r, *d)).collect()).collect();
    if enter && rounding {
        for (j, d) in dates.iter().enumerate() {
            let column: Vec<i32> = rows.iter().map(|r| real(r, *d)).collect();
            for (i, v) in round_quarter_hour_carry(&column).into_iter().enumerate() {
                shown[i][j] = v;
            }
        }
    }

    let mut grid_rows = Vec::new();
    let (mut entered, mut count) = (0, 0);
    for (i, r) in rows.iter().enumerate() {
        let code = key(r);
        let mut cells = Vec::new();
        let (mut row_entered, mut row_count) = (0, 0);
        for (j, d) in dates.iter().enumerate() {
            let minutes = real(r, *d);
            let ticked = checklist.as_ref().is_some_and(|c| {
                c.items
                    .iter()
                    .any(|it| it.code_id == r.code_id && it.activity == r.activity && it.day == d.day() && it.entered)
            });
            if minutes > 0 {
                row_count += 1;
                if ticked {
                    row_entered += 1;
                }
            }
            cells.push(GridCell {
                text: ss(walker_core::time::format_cell(shown[i][j])),
                real: ss(walker_core::time::format_cell(minutes)),
                has: minutes > 0,
                entered: ticked,
                manual: r.manual_by_day.get(&d.day()).copied().unwrap_or(false),
            });
        }
        entered += row_entered;
        count += row_count;
        grid_rows.push(GridRow {
            code_id: r.code_id as i32,
            activity: ss(&r.activity),
            name: ss(code.map(|c| c.name.as_str()).unwrap_or("(deleted code)")),
            number: ss(code.map(|c| c.number.as_str()).unwrap_or("")),
            label: ss(code.map(|c| c.label.as_str()).unwrap_or("")),
            color: code.map_or(Color::default(), |c| color(&c.color)),
            total: ss(format_duration(shown[i].iter().sum())),
            entered: row_entered,
            count: row_count,
            cells: model(cells),
        });
    }

    let days = dates
        .iter()
        .enumerate()
        .map(|(j, d)| {
            let real_total: i32 = rows.iter().map(|r| real(r, *d)).sum();
            let shown_total: i32 = shown.iter().map(|s| s[j]).sum();
            let rostered = settings.workdays[d.weekday().num_days_from_sunday() as usize];
            GridDay {
                date: ss(d.format("%Y-%m-%d").to_string()),
                num: ss(format!("{:02}", d.day())),
                wd: ss(d.format("%a").to_string().to_uppercase()),
                worked: rostered || real_total > 0,
                absence: ss(settings.absences.iter().find(|(a, _)| a == d).map(|(_, r)| r.as_str()).unwrap_or("")),
                today: *d == today,
                total: ss(walker_core::time::format_cell(shown_total)),
                real_total: ss(walker_core::time::format_cell(real_total)),
                location: ss(location_of(*d, &settings, &explicit).map_or("", |l| l.as_str())),
            }
        })
        .collect();
    let unc: i32 = grid.uncategorized_by_day.values().sum();
    let uncategorized = if unc > 0 {
        let list: Vec<String> = grid.uncategorized_by_day.keys().map(|d| d.to_string()).collect();
        format!(
            "{} tracked without a code or an activity is left out of this grid (days {}). Categorize it in Activity.",
            format_duration(unc),
            list.join(", ")
        )
    } else {
        String::new()
    };
    let grand: i32 = shown.iter().flatten().sum();
    Ok(PeriodView {
        label: format!("{} – {}", grid.start.format("%d %b"), grid.end.format("%d %b %Y")),
        days,
        rows: grid_rows,
        total: format_duration(grand),
        uncategorized,
        entered,
        count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn history_shows_the_anchor_then_days_with_entries_newest_first() {
        let shown = history_days(d("2026-12-31"), &[d("2026-12-30"), d("2026-12-15"), d("2026-12-31")]);
        assert_eq!(shown, vec![d("2026-12-31"), d("2026-12-30"), d("2026-12-15")]);
        assert_eq!(history_days(d("2026-12-20"), &[d("2026-12-15")]), vec![d("2026-12-20"), d("2026-12-15")]);
    }
}
