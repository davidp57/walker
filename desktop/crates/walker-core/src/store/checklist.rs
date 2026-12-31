//! Entry checklist (BIZ-005, ADR-0005, ADR-0008): one line per non-empty (real code, activity, day)
//! cell of the period grid, each with an "entered into the Timesheet system" tick.

use chrono::NaiveDate;
use rusqlite::params;

use super::{Result, Store, date_str};
use crate::period::period_bounds;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistItem {
    pub code_id: i64,
    pub activity: String,
    /// Day of month.
    pub day: u32,
    pub minutes: i32,
    pub entered: bool,
}

/// One tick, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistMark {
    pub code_id: i64,
    pub activity: String,
    pub day: u32,
    pub entered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistView {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub items: Vec<ChecklistItem>,
    pub entered: usize,
    pub total: usize,
}

impl Store {
    fn marks(&self, period_start: NaiveDate) -> Result<Vec<ChecklistMark>> {
        let mut stmt =
            self.conn.prepare("SELECT code_id, activity, day, entered FROM checklist_marks WHERE period_start = ?1")?;
        Ok(stmt
            .query_map([date_str(period_start)], |r| {
                Ok(ChecklistMark { code_id: r.get(0)?, activity: r.get(1)?, day: r.get(2)?, entered: r.get(3)? })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// The checklist of the period containing `on`.
    pub fn checklist(&self, on: NaiveDate) -> Result<ChecklistView> {
        let (_, resolved) = self.period_grid(on)?;
        let marks = self.marks(resolved.start)?;
        let mut items = Vec::new();
        for row in &resolved.rows {
            for (day, minutes) in &row.minutes_by_day {
                if *minutes <= 0 {
                    continue;
                }
                let entered = marks
                    .iter()
                    .any(|m| m.code_id == row.code_id && m.activity == row.activity && m.day == *day && m.entered);
                items.push(ChecklistItem {
                    code_id: row.code_id,
                    activity: row.activity.clone(),
                    day: *day,
                    minutes: *minutes,
                    entered,
                });
            }
        }
        let entered = items.iter().filter(|i| i.entered).count();
        Ok(ChecklistView { start: resolved.start, end: resolved.end, total: items.len(), entered, items })
    }

    /// Set one cell's tick (idempotent).
    pub fn set_mark(&self, on: NaiveDate, code_id: i64, activity: &str, day: u32, entered: bool) -> Result<()> {
        let (start, _) = period_bounds(self.settings()?.period_scheme, on);
        self.conn.execute(
            "INSERT INTO checklist_marks (period_start, code_id, activity, day, entered) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (period_start, code_id, activity, day) DO UPDATE SET entered = excluded.entered",
            params![date_str(start), code_id, activity, day, entered],
        )?;
        Ok(())
    }

    /// Clear every tick of the period; returns the ticks removed, so the caller can offer Undo.
    pub fn reset_checklist(&self, on: NaiveDate) -> Result<Vec<ChecklistMark>> {
        let (start, _) = period_bounds(self.settings()?.period_scheme, on);
        let removed: Vec<ChecklistMark> = self.marks(start)?.into_iter().filter(|m| m.entered).collect();
        self.conn.execute("DELETE FROM checklist_marks WHERE period_start = ?1", [date_str(start)])?;
        Ok(removed)
    }

    /// Re-apply ticks (Undo of a reset).
    pub fn restore_marks(&self, on: NaiveDate, marks: &[ChecklistMark]) -> Result<()> {
        for m in marks {
            self.set_mark(on, m.code_id, &m.activity, m.day, m.entered)?;
        }
        Ok(())
    }
}
