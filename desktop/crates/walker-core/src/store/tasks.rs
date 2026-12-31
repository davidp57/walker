//! Tasks (BIZ-021, BIZ-023, BIZ-025, BIZ-056, BIZ-086). The description is plain text.

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Row, params};

use super::{Error, Result, Store, date_str, invalid, parse_date};
use crate::recurrence::{Rule, WorkCalendar, first_due_date, next_due_date};
use crate::states;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Low,
    Medium,
    High,
}

impl Priority {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: Option<Priority>,
    pub due_date: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub code_id: Option<i64>,
    pub recurrence: Option<Rule>,
}

/// Every editable field of a Task.
#[derive(Debug, Clone, Default)]
pub struct TaskInput {
    pub title: String,
    pub description: Option<String>,
    /// `None` = the initial state.
    pub status: Option<String>,
    pub priority: Option<Priority>,
    pub due_date: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub code_id: Option<i64>,
    pub recurrence: Option<Rule>,
}

const SELECT: &str =
    "SELECT id, title, description, status, priority, due_date, tags, code_id, recurrence_rule FROM tasks";

fn task(r: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        description: r.get(2)?,
        status: r.get(3)?,
        priority: r.get::<_, Option<String>>(4)?.and_then(|p| Priority::parse(&p)),
        due_date: r.get::<_, Option<String>>(5)?.map(|d| parse_date(&d)).transpose()?,
        tags: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(),
        code_id: r.get(7)?,
        recurrence: r.get::<_, Option<String>>(8)?.and_then(|s| serde_json::from_str(&s).ok()),
    })
}

impl Store {
    /// Every Task, most recently updated first.
    pub fn tasks(&self) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(&format!("{SELECT} ORDER BY updated_at DESC, id DESC"))?;
        Ok(stmt.query_map([], task)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn task(&self, id: i64) -> Result<Task> {
        self.conn
            .query_row(&format!("{SELECT} WHERE id = ?1"), [id], task)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("Task {id}")))
    }

    fn checked(&self, input: &TaskInput, today: NaiveDate) -> Result<(String, Option<NaiveDate>)> {
        if input.title.trim().is_empty() {
            return invalid("A task needs a title.");
        }
        if let Some(c) = input.code_id {
            self.code(c)?;
        }
        let settings = self.settings()?;
        let status = match &input.status {
            None => states::initial_id(&settings.task_states).to_owned(),
            Some(s) if settings.task_states.iter().any(|t| &t.id == s) => s.clone(),
            Some(s) => return invalid(format!("Unknown status: {s}")),
        };
        if let Some(rule) = &input.recurrence {
            rule.validate().map_err(Error::Validation)?;
        }
        // A new rule without a due date is seeded with its first occurrence (BIZ-086).
        let due = match (&input.recurrence, input.due_date) {
            (Some(rule), None) => {
                let absences = settings.absence_dates();
                let cal = WorkCalendar { workdays: settings.workdays, absences: &absences };
                Some(first_due_date(rule, settings.period_scheme, today, &cal))
            }
            (_, due) => due,
        };
        Ok((status, due))
    }

    fn write(&self, id: Option<i64>, input: &TaskInput, status: &str, due: Option<NaiveDate>) -> Result<i64> {
        let tags =
            serde_json::to_string(&input.tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>())
                .unwrap_or_else(|_| "[]".into());
        let rule = input.recurrence.as_ref().and_then(|r| serde_json::to_string(r).ok());
        let desc = input.description.as_ref().map(|d| d.trim().to_owned()).filter(|d| !d.is_empty());
        let values = params![
            id,
            input.title.trim(),
            desc,
            status,
            input.priority.map(Priority::as_str),
            due.map(date_str),
            tags,
            input.code_id,
            rule
        ];
        match id {
            None => {
                self.conn.execute(
                    "INSERT INTO tasks (id, title, description, status, priority, due_date, tags, code_id, recurrence_rule)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    values,
                )?;
                Ok(self.conn.last_insert_rowid())
            }
            Some(i) => {
                self.conn.execute(
                    "UPDATE tasks SET title = ?2, description = ?3, status = ?4, priority = ?5, due_date = ?6, tags = ?7,
                     code_id = ?8, recurrence_rule = ?9, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                    values,
                )?;
                Ok(i)
            }
        }
    }

    pub fn create_task(&mut self, input: &TaskInput, today: NaiveDate) -> Result<Task> {
        let (status, due) = self.checked(input, today)?;
        let id = self.write(None, input, &status, due)?;
        self.task(id)
    }

    pub fn update_task(&mut self, id: i64, input: &TaskInput, today: NaiveDate) -> Result<Task> {
        self.task(id)?;
        let (status, due) = self.checked(input, today)?;
        self.write(Some(id), input, &status, due)?;
        self.task(id)
    }

    pub fn set_task_status(&mut self, id: i64, status: &str) -> Result<Task> {
        if !self.settings()?.task_states.iter().any(|s| s.id == status) {
            return invalid(format!("Unknown status: {status}"));
        }
        self.conn.execute(
            "UPDATE tasks SET status = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, status],
        )?;
        self.task(id)
    }

    /// Complete a Task: the terminal state, or — for a recurring Task — roll forward to the next due
    /// date and back to the initial state (BIZ-025).
    pub fn complete_task(&mut self, id: i64, today: NaiveDate) -> Result<Task> {
        let t = self.task(id)?;
        let settings = self.settings()?;
        match &t.recurrence {
            None => self.set_task_status(id, states::terminal_id(&settings.task_states)),
            Some(rule) => {
                let absences = settings.absence_dates();
                let cal = WorkCalendar { workdays: settings.workdays, absences: &absences };
                let next = next_due_date(rule, settings.period_scheme, t.due_date.unwrap_or(today), &cal);
                self.conn.execute(
                    "UPDATE tasks SET status = ?2, due_date = ?3, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                    params![id, states::initial_id(&settings.task_states), date_str(next)],
                )?;
                self.task(id)
            }
        }
    }

    /// Delete a Task and return it for Undo (see [`Store::restore_task`]).
    pub fn delete_task(&mut self, id: i64) -> Result<Task> {
        let t = self.task(id)?;
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(t)
    }

    /// Put a deleted Task back with its id.
    pub fn restore_task(&mut self, t: &Task) -> Result<()> {
        let input = TaskInput {
            title: t.title.clone(),
            description: t.description.clone(),
            status: Some(t.status.clone()),
            priority: t.priority,
            due_date: t.due_date,
            tags: t.tags.clone(),
            code_id: t.code_id,
            recurrence: t.recurrence.clone(),
        };
        self.conn
            .execute("INSERT INTO tasks (id, title, status) VALUES (?1, ?2, ?3)", params![t.id, t.title, t.status])?;
        self.write(Some(t.id), &input, &t.status, t.due_date)?;
        Ok(())
    }

    /// Every tag used, sorted.
    pub fn tags(&self) -> Result<Vec<String>> {
        let mut out: Vec<String> = self.tasks()?.into_iter().flat_map(|t| t.tags).collect();
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Delete a state; its Tasks move to `reassign_to` (required when the state is in use).
    pub fn delete_task_state(&mut self, id: &str, reassign_to: Option<&str>) -> Result<()> {
        let current = self.settings()?.task_states;
        let remaining = states::delete_state(&current, id).map_err(Error::Validation)?;
        let used: i64 = self.conn.query_row("SELECT COUNT(*) FROM tasks WHERE status = ?1", [id], |r| r.get(0))?;
        if used > 0 {
            let Some(target) = reassign_to.filter(|t| remaining.iter().any(|s| s.id == *t)) else {
                return invalid("Deleting a non-empty state requires a valid target state.");
            };
            self.conn.execute("UPDATE tasks SET status = ?2 WHERE status = ?1", params![id, target])?;
        }
        self.set_task_states(&remaining)
    }
}
