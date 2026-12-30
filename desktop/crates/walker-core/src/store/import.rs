//! One-time import of the server version's database (ADR-0017).
//!
//! The original is opened **read-only** and copied once with `VACUUM INTO` to a backup file; every
//! read then happens on that backup, never on the original. Ids are kept, so references between
//! codes, entries, tasks and checklist ticks survive unchanged.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};
use serde_json::Value;

use super::{Error, Result, Store};

/// What the import brought over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub codes: usize,
    pub activities: usize,
    pub reference_codes: usize,
    pub entries: usize,
    pub running_timer: bool,
    pub tasks: usize,
    pub absences: usize,
    pub checklist_marks: usize,
}

impl std::fmt::Display for ImportSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} codes, {} activities, {} reference codes, {} entries{}, {} tasks, {} absences, {} checklist ticks",
            self.codes,
            self.activities,
            self.reference_codes,
            self.entries,
            if self.running_timer { " (Timer running)" } else { "" },
            self.tasks,
            self.absences,
            self.checklist_marks
        )
    }
}

/// Copy the server database to `backup` without ever writing to it.
pub fn backup_server_db(source: &Path, backup: &Path) -> Result<()> {
    if backup.exists() {
        std::fs::remove_file(backup)?;
    }
    if let Some(dir) = backup.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let src = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    src.execute("VACUUM INTO ?1", [backup.to_string_lossy()])?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(names.iter().any(|n| n == column))
}

impl Store {
    /// Import the server database at `source`, once, into an empty native database. A backup copy is
    /// written next to `backup_dir` first; returns what was imported and the backup's path.
    pub fn import_server_db(
        &mut self,
        source: &Path,
        backup_dir: &Path,
        now: &str,
    ) -> Result<(ImportSummary, PathBuf)> {
        if !self.is_empty()? {
            return Err(Error::Import("The native database already holds data; the import runs only once.".into()));
        }
        let stamp: String = now.chars().filter(char::is_ascii_digit).take(14).collect();
        let backup = backup_dir.join(format!("walker-server-backup-{stamp}.db"));
        backup_server_db(source, &backup)?;
        let src = Connection::open_with_flags(&backup, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

        // The single user: the one owning the settings row, else the first.
        let user: i64 = src
            .query_row("SELECT user_id FROM settings ORDER BY id LIMIT 1", [], |r| r.get(0))
            .or_else(|_| src.query_row("SELECT id FROM users ORDER BY id LIMIT 1", [], |r| r.get(0)))
            .map_err(|_| Error::Import("The server database has no user.".into()))?;

        let mut summary = ImportSummary::default();
        let opt = |table: &str, col: &str| -> Result<String> {
            Ok(if has_column(&src, table, col)? { col.to_owned() } else { "NULL".to_owned() })
        };
        let code_cols = format!(
            "id, number, label, name, color, {}, {}, real_code_id, {}, {}, {}",
            opt("timesheet_codes", "customer")?,
            opt("timesheet_codes", "code_type")?,
            opt("timesheet_codes", "backing_only")?,
            opt("timesheet_codes", "obsolete")?,
            opt("timesheet_codes", "missing_from_catalog_at")?,
        );
        let ref_cols = format!(
            "number, label, name, {}, {}, activities, {}",
            opt("reference_codes", "customer")?,
            opt("reference_codes", "code_type")?,
            opt("reference_codes", "search_blob")?,
        );
        let entry_source = opt("entries", "source")?;
        let entry_task = opt("entries", "task_id")?;
        let task_rule = opt("tasks", "recurrence_rule")?;

        self.atomic(|tx| {
            // Real codes first, so virtual codes can reference them.
            let mut stmt = src.prepare(&format!("SELECT {code_cols} FROM timesheet_codes ORDER BY real_code_id IS NOT NULL, id"))?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT INTO codes (id, number, label, name, color, customer, code_type, real_code_id, backing_only,
                     obsolete, missing_from_catalog_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, COALESCE(?9, 0), COALESCE(?10, 0), ?11)",
                    params![
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, Option<bool>>(8)?,
                        r.get::<_, Option<bool>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                    ],
                )?;
                summary.codes += 1;
            }

            let mut stmt = src.prepare("SELECT timesheet_code_id, code, label FROM activities ORDER BY id")?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT INTO activities (code_id, code, label) VALUES (?1, ?2, ?3)",
                    params![r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?],
                )?;
                summary.activities += 1;
            }

            let mut stmt = src.prepare(&format!("SELECT {ref_cols} FROM reference_codes WHERE user_id = ?1"))?;
            let mut rows = stmt.query([user])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT OR REPLACE INTO reference_codes (number, label, name, customer, code_type, activities, search_blob)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, ''))",
                    params![
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, Option<String>>(6)?,
                    ],
                )?;
                summary.reference_codes += 1;
            }

            let mut stmt = src.prepare(&format!(
                "SELECT id, title, description, status, priority, due_date, tags, timesheet_code_id, {task_rule}
                 FROM tasks WHERE user_id = ?1"
            ))?;
            let mut rows = stmt.query([user])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT INTO tasks (id, title, description, status, priority, due_date, tags, code_id, recurrence_rule)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, '[]'), ?8, ?9)",
                    params![
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, Option<String>>(8)?,
                    ],
                )?;
                summary.tasks += 1;
            }

            let mut stmt = src.prepare(&format!(
                "SELECT id, date, start_minute, end_minute, timesheet_code_id, activity, description, {entry_task},
                 {entry_source} FROM entries WHERE user_id = ?1 ORDER BY id"
            ))?;
            let mut rows = stmt.query([user])?;
            while let Some(r) = rows.next()? {
                let end: Option<i64> = r.get(3)?;
                tx.execute(
                    "INSERT INTO entries (id, date, start_minute, end_minute, code_id, activity, description, task_id, source)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        end,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, Option<String>>(8)?,
                    ],
                )?;
                summary.entries += 1;
                summary.running_timer |= end.is_none();
            }

            let mut stmt = src.prepare("SELECT date, reason FROM absences WHERE user_id = ?1")?;
            let mut rows = stmt.query([user])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT OR REPLACE INTO absences (date, reason) VALUES (?1, ?2)",
                    params![r.get::<_, String>(0)?, r.get::<_, String>(1)?],
                )?;
                summary.absences += 1;
            }

            let mut stmt = src.prepare(
                "SELECT period_start, timesheet_code_id, activity, day, entered FROM checklist_marks WHERE user_id = ?1",
            )?;
            let mut rows = stmt.query([user])?;
            while let Some(r) = rows.next()? {
                tx.execute(
                    "INSERT OR REPLACE INTO checklist_marks (period_start, code_id, activity, day, entered)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, bool>(4)?,
                    ],
                )?;
                summary.checklist_marks += 1;
            }

            let mut stmt = src.prepare(&format!(
                "SELECT workdays, density, {}, {}, {}, {} FROM settings WHERE user_id = ?1",
                opt("settings", "period_scheme")?,
                opt("settings", "theme")?,
                opt("settings", "view_preferences")?,
                opt("settings", "task_states")?,
            ))?;
            let mut rows = stmt.query([user])?;
            if let Some(r) = rows.next()? {
                let put = |key: &str, value: Value| -> Result<()> {
                    tx.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value.to_string()])?;
                    Ok(())
                };
                for (i, key) in ["workdays", "density", "period_scheme", "theme"].iter().enumerate() {
                    if let Some(v) = r.get::<_, Option<String>>(i)? {
                        put(key, Value::String(v))?;
                    }
                }
                for (i, key) in [(4, "view_preferences"), (5, "task_states")] {
                    if let Some(v) = r.get::<_, Option<String>>(i)?.and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                        put(key, v)?;
                    }
                }
            }
            Ok(())
        })?;
        self.log_import(now, &source.to_string_lossy(), &backup.to_string_lossy(), &summary.to_string())?;
        Ok((summary, backup))
    }
}
