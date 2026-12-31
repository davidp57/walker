//! Entries and the Timer (ADR-0005, ADR-0006, BIZ-058, BIZ-076, BIZ-077, BIZ-091).
//!
//! The Timer is the one Entry whose end is NULL (the schema allows at most one).

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use rusqlite::{OptionalExtension, Row, params};

use super::{Error, Result, Store, date_str, invalid, parse_date};
use crate::period::{EntrySpan, PeriodGrid, aggregate, period_bounds, resolve_to_real_codes};
use crate::states;
use crate::timer::close_minute;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    pub date: NaiveDate,
    pub start: i32,
    pub end: Option<i32>,
    pub code_id: Option<i64>,
    pub activity: Option<String>,
    pub description: Option<String>,
    pub task_id: Option<i64>,
    /// `timer`, `manual`, or `None` (unknown, older rows).
    pub source: Option<String>,
}

impl Entry {
    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    pub fn minutes(&self) -> i32 {
        self.end.map_or(0, |e| (e - self.start).max(0))
    }

    pub fn is_categorized(&self) -> bool {
        self.code_id.is_some() && self.activity.as_deref().is_some_and(|a| !a.is_empty())
    }

    pub fn span(&self) -> EntrySpan {
        EntrySpan {
            date: self.date,
            start: self.start,
            end: self.end,
            code_id: self.code_id,
            activity: self.activity.clone(),
            manual: self.source.as_deref() == Some("manual"),
        }
    }
}

/// A manual Entry to create.
#[derive(Debug, Clone, Default)]
pub struct NewEntry {
    pub date: Option<NaiveDate>,
    pub start: i32,
    pub end: Option<i32>,
    pub code_id: Option<i64>,
    pub activity: Option<String>,
    pub description: Option<String>,
    pub task_id: Option<i64>,
}

/// What a new Timer segment is about.
#[derive(Debug, Clone, Default)]
pub struct TimerTarget {
    pub code_id: Option<i64>,
    pub activity: Option<String>,
    pub description: Option<String>,
    pub task_id: Option<i64>,
}

/// A partial update; `Some(None)` clears a nullable field.
#[derive(Debug, Clone, Default)]
pub struct EntryPatch {
    pub date: Option<NaiveDate>,
    pub start: Option<i32>,
    pub end: Option<Option<i32>>,
    pub code_id: Option<Option<i64>>,
    pub activity: Option<Option<String>>,
    pub description: Option<Option<String>>,
}

const SELECT: &str =
    "SELECT id, date, start_minute, end_minute, code_id, activity, description, task_id, source FROM entries";

fn entry(r: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        date: parse_date(&r.get::<_, String>(1)?)?,
        start: r.get(2)?,
        end: r.get(3)?,
        code_id: r.get(4)?,
        activity: r.get(5)?,
        description: r.get(6)?,
        task_id: r.get(7)?,
        source: r.get(8)?,
    })
}

fn minute_of(now: NaiveDateTime) -> i32 {
    (now.hour() * 60 + now.minute()) as i32
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn check_span(start: i32, end: Option<i32>) -> Result<()> {
    if !(0..1440).contains(&start) || end.is_some_and(|e| !(0..=1440).contains(&e)) {
        return invalid("Times must fall within the day.");
    }
    if end.is_some_and(|e| e < start) {
        return invalid("An entry cannot end before it starts.");
    }
    Ok(())
}

impl Store {
    pub fn entry(&self, id: i64) -> Result<Entry> {
        self.conn
            .query_row(&format!("{SELECT} WHERE id = ?1"), [id], entry)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("Entry {id}")))
    }

    /// The running Entry, if any.
    pub fn running(&self) -> Result<Option<Entry>> {
        Ok(self.conn.query_row(&format!("{SELECT} WHERE end_minute IS NULL"), [], entry).optional()?)
    }

    /// Entries of `[start, end]`, by day then start minute.
    pub fn entries_between(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<Entry>> {
        let mut stmt =
            self.conn.prepare(&format!("{SELECT} WHERE date BETWEEN ?1 AND ?2 ORDER BY date, start_minute, id"))?;
        Ok(stmt.query_map(params![date_str(start), date_str(end)], entry)?.collect::<rusqlite::Result<_>>()?)
    }

    /// The most recent `limit` days that hold at least one Entry, on or before `on_or_before`,
    /// newest first — the pages of the Activity history.
    pub fn entry_days(&self, on_or_before: NaiveDate, limit: usize) -> Result<Vec<NaiveDate>> {
        let mut stmt =
            self.conn.prepare("SELECT DISTINCT date FROM entries WHERE date <= ?1 ORDER BY date DESC LIMIT ?2")?;
        let rows =
            stmt.query_map(params![date_str(on_or_before), limit as i64], |r| parse_date(&r.get::<_, String>(0)?))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every Entry (for habit ranking and recency).
    pub fn all_entries(&self) -> Result<Vec<Entry>> {
        let mut stmt = self.conn.prepare(&format!("{SELECT} ORDER BY date, start_minute, id"))?;
        Ok(stmt.query_map([], entry)?.collect::<rusqlite::Result<_>>()?)
    }

    /// Recent distinct descriptions, newest first, for the description suggestions.
    pub fn recent_descriptions(&self, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT description FROM entries WHERE description IS NOT NULL AND description <> ''
             GROUP BY description ORDER BY MAX(date) DESC, MAX(start_minute) DESC LIMIT ?1",
        )?;
        Ok(stmt.query_map([limit as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn validate_refs(&self, code_id: Option<i64>, task_id: Option<i64>) -> Result<()> {
        if let Some(c) = code_id {
            self.code(c)?;
        }
        if let Some(t) = task_id {
            self.task(t)?;
        }
        Ok(())
    }

    fn insert(tx: &rusqlite::Connection, e: &Entry, keep_id: bool) -> Result<i64> {
        tx.execute(
            "INSERT INTO entries (id, date, start_minute, end_minute, code_id, activity, description, task_id, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                keep_id.then_some(e.id),
                date_str(e.date),
                e.start,
                e.end,
                e.code_id,
                e.activity,
                e.description,
                e.task_id,
                e.source
            ],
        )?;
        Ok(tx.last_insert_rowid())
    }

    /// Start an uncategorized Timer at `now` (capture-first). Refused if one is running.
    pub fn start_timer(&mut self, now: NaiveDateTime) -> Result<Entry> {
        self.switch_timer(now, &TimerTarget::default(), false)
    }

    /// Close the running Entry (if any) and open a new segment at `now`, in one transaction. With
    /// `replace_running = false`, a running Timer makes this fail instead.
    pub fn switch_timer(&mut self, now: NaiveDateTime, target: &TimerTarget, replace_running: bool) -> Result<Entry> {
        self.validate_refs(target.code_id, target.task_id)?;
        let running = self.running()?;
        if running.is_some() && !replace_running {
            return invalid("A timer is already running.");
        }
        let task_states = self.settings()?.task_states;
        let (today, at) = (now.date(), minute_of(now));
        let id = self.atomic(|tx| {
            if let Some(r) = &running {
                tx.execute(
                    "UPDATE entries SET end_minute = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                    params![r.id, close_minute(r.date, r.start, today, at)],
                )?;
            }
            if let Some(task) = target.task_id {
                // A Task in its initial state moves to the next one when its Timer starts (BIZ-023).
                tx.execute(
                    "UPDATE tasks SET status = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = ?3",
                    params![task, states::nudge_id(&task_states), states::initial_id(&task_states)],
                )?;
            }
            let e = Entry {
                id: 0,
                date: today,
                start: at,
                end: None,
                code_id: target.code_id,
                activity: non_empty(target.activity.clone()),
                description: non_empty(target.description.clone()),
                task_id: target.task_id,
                source: Some("timer".into()),
            };
            Self::insert(tx, &e, false)
        })?;
        self.entry(id)
    }

    /// Stop the Timer at `now` (a timer from an earlier day closes at zero minutes, BIZ-091).
    pub fn stop_timer(&mut self, now: NaiveDateTime) -> Result<Entry> {
        let r = self.running()?.ok_or_else(|| Error::Validation("No timer is running.".into()))?;
        self.conn.execute(
            "UPDATE entries SET end_minute = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![r.id, close_minute(r.date, r.start, now.date(), minute_of(now))],
        )?;
        self.entry(r.id)
    }

    /// Stop the Timer and mark its Task done (Stop | Complete, BIZ-023).
    pub fn complete_timer(&mut self, now: NaiveDateTime) -> Result<Entry> {
        let stopped = self.stop_timer(now)?;
        if let Some(task) = stopped.task_id {
            self.complete_task(task, now.date())?;
        }
        Ok(stopped)
    }

    /// Edit the running Entry in place (BIZ-058): same segment, same start.
    pub fn edit_running(&mut self, target: &TimerTarget) -> Result<Entry> {
        let r = self.running()?.ok_or_else(|| Error::Validation("No timer is running.".into()))?;
        self.validate_refs(target.code_id, target.task_id)?;
        self.conn.execute(
            "UPDATE entries SET code_id = ?2, activity = ?3, description = ?4, task_id = COALESCE(?5, task_id),
             updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![
                r.id,
                target.code_id,
                non_empty(target.activity.clone()),
                non_empty(target.description.clone()),
                target.task_id
            ],
        )?;
        self.entry(r.id)
    }

    /// Create a manual Entry (BIZ-065: source `manual`).
    pub fn create_entry(&mut self, new: &NewEntry, today: NaiveDate) -> Result<Entry> {
        check_span(new.start, new.end)?;
        self.validate_refs(new.code_id, new.task_id)?;
        if new.end.is_none() && self.running()?.is_some() {
            return invalid("A timer is already running.");
        }
        let e = Entry {
            id: 0,
            date: new.date.unwrap_or(today),
            start: new.start,
            end: new.end,
            code_id: new.code_id,
            activity: non_empty(new.activity.clone()),
            description: non_empty(new.description.clone()),
            task_id: new.task_id,
            source: Some("manual".into()),
        };
        let id = Self::insert(&self.conn, &e, false)?;
        self.entry(id)
    }

    /// Apply a partial update, validating the resulting span (BIZ-091).
    pub fn patch_entry(&mut self, id: i64, patch: &EntryPatch) -> Result<Entry> {
        let mut e = self.entry(id)?;
        if let Some(d) = patch.date {
            e.date = d;
        }
        if let Some(s) = patch.start {
            e.start = s;
        }
        if let Some(end) = patch.end {
            if end.is_none() && !e.is_running() {
                return invalid("A finished entry cannot be reopened.");
            }
            e.end = end;
        }
        if let Some(c) = patch.code_id {
            e.code_id = c;
        }
        if let Some(a) = &patch.activity {
            e.activity = non_empty(a.clone());
        }
        if let Some(d) = &patch.description {
            e.description = non_empty(d.clone());
        }
        check_span(e.start, e.end)?;
        self.validate_refs(e.code_id, None)?;
        self.conn.execute(
            "UPDATE entries SET date = ?2, start_minute = ?3, end_minute = ?4, code_id = ?5, activity = ?6,
             description = ?7, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, date_str(e.date), e.start, e.end, e.code_id, e.activity, e.description],
        )?;
        self.entry(id)
    }

    /// Delete an Entry and return it, so the caller can offer Undo (see [`Store::restore_entries`]).
    pub fn delete_entry(&mut self, id: i64) -> Result<Entry> {
        let e = self.entry(id)?;
        self.conn.execute("DELETE FROM entries WHERE id = ?1", [id])?;
        Ok(e)
    }

    /// Put deleted Entries back exactly as they were (same ids) — the Undo of a deletion, a
    /// discarded Timer, a merge or a break.
    pub fn restore_entries(&mut self, removed: &[Entry], created: &[i64], updated: &[Entry]) -> Result<()> {
        self.atomic(|tx| {
            for id in created {
                tx.execute("DELETE FROM entries WHERE id = ?1", [id])?;
            }
            for e in updated {
                tx.execute(
                    "UPDATE entries SET date = ?2, start_minute = ?3, end_minute = ?4, code_id = ?5, activity = ?6,
                     description = ?7, task_id = ?8, source = ?9 WHERE id = ?1",
                    params![
                        e.id,
                        date_str(e.date),
                        e.start,
                        e.end,
                        e.code_id,
                        e.activity,
                        e.description,
                        e.task_id,
                        e.source
                    ],
                )?;
            }
            for e in removed {
                Self::insert(tx, e, true)?;
            }
            Ok(())
        })
    }

    /// Merge two Entries with the same code and activity (BIZ-077). The running one survives (and
    /// keeps running, starting earlier); otherwise the earlier one, extended. Returns the survivor.
    pub fn merge_entries(&mut self, a: i64, b: i64) -> Result<Entry> {
        let (a, b) = (self.entry(a)?, self.entry(b)?);
        if a.id == b.id {
            return invalid("An entry cannot be merged with itself.");
        }
        if a.code_id != b.code_id || a.activity != b.activity {
            return invalid("Only entries with the same code and activity can be merged.");
        }
        if a.date != b.date {
            return invalid("Only entries of the same day can be merged.");
        }
        let start = a.start.min(b.start);
        let (mut survivor, other) = if a.is_running() {
            (a, b)
        } else if b.is_running() {
            (b, a)
        } else if a.start <= b.start {
            (a, b)
        } else {
            (b, a)
        };
        survivor.start = start;
        if let (Some(x), Some(y)) = (survivor.end, other.end) {
            survivor.end = Some(x.max(y));
        }
        if survivor.description.is_none() {
            survivor.description = other.description.clone();
        }
        let s = survivor.clone();
        self.atomic(|tx| {
            tx.execute("DELETE FROM entries WHERE id = ?1", [other.id])?;
            tx.execute(
                "UPDATE entries SET start_minute = ?2, end_minute = ?3, description = ?4, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?1",
                params![s.id, s.start, s.end, s.description],
            )?;
            Ok(())
        })?;
        self.entry(survivor.id)
    }

    /// Punch a break `[from, to]` into an Entry (BIZ-076); optionally fill it with its own Entry.
    /// Returns the ids of the Entries created.
    pub fn insert_break(
        &mut self,
        id: i64,
        from: i32,
        to: i32,
        now: NaiveDateTime,
        fill: Option<&TimerTarget>,
    ) -> Result<Vec<i64>> {
        let e = self.entry(id)?;
        let upper = e.end.unwrap_or_else(|| if e.date == now.date() { minute_of(now) } else { e.start });
        if !(e.start <= from && from < to && to <= upper) {
            return invalid("The break must fall inside the entry.");
        }
        self.atomic(|tx| {
            let mut created = Vec::new();
            let piece = |start: i32, end: Option<i32>| Entry { id: 0, start, end, ..e.clone() };
            if e.is_running() {
                if from > e.start {
                    created.push(Self::insert(tx, &piece(e.start, Some(from)), false)?);
                }
                tx.execute("UPDATE entries SET start_minute = ?2 WHERE id = ?1", params![e.id, to])?;
            } else {
                let end = upper;
                match (from > e.start, to < end) {
                    (true, true) => {
                        tx.execute("UPDATE entries SET end_minute = ?2 WHERE id = ?1", params![e.id, from])?;
                        created.push(Self::insert(tx, &piece(to, Some(end)), false)?);
                    }
                    (true, false) => {
                        tx.execute("UPDATE entries SET end_minute = ?2 WHERE id = ?1", params![e.id, from])?;
                    }
                    (false, true) => {
                        tx.execute("UPDATE entries SET start_minute = ?2 WHERE id = ?1", params![e.id, to])?;
                    }
                    (false, false) => {
                        tx.execute("DELETE FROM entries WHERE id = ?1", [e.id])?;
                    }
                }
            }
            if let Some(f) = fill {
                let hole = Entry {
                    id: 0,
                    date: e.date,
                    start: from,
                    end: Some(to),
                    code_id: f.code_id,
                    activity: non_empty(f.activity.clone()),
                    description: non_empty(f.description.clone()),
                    task_id: None,
                    source: Some("manual".into()),
                };
                created.push(Self::insert(tx, &hole, false)?);
            }
            Ok(created)
        })
    }

    /// The Timesheet period grid containing `on` (Review: per code), and the same grid resolved to
    /// real codes (Enter / checklist).
    pub fn period_grid(&self, on: NaiveDate) -> Result<(PeriodGrid, PeriodGrid)> {
        let scheme = self.settings()?.period_scheme;
        let (start, end) = period_bounds(scheme, on);
        let spans: Vec<EntrySpan> = self.entries_between(start, end)?.iter().map(Entry::span).collect();
        let grid = aggregate(&spans, scheme, on);
        let codes = self.codes()?;
        let real = |id: i64| codes.iter().find(|c| c.id == id).map_or(id, |c| c.real_id());
        let resolved = resolve_to_real_codes(&grid, real);
        Ok((grid, resolved))
    }
}
