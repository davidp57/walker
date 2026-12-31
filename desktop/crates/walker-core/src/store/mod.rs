//! SQLite storage of the native version: its own schema, one user, no Organization (ADR-0017).
//!
//! Every write goes through [`Store`]; the UI never issues SQL. Times are passed in by the caller
//! (`now`), so behaviour is deterministic under test.

mod checklist;
mod codes;
mod entries;
mod import;
mod reference;
mod settings;
mod tasks;

use std::path::Path;

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

pub use checklist::{ChecklistItem, ChecklistMark, ChecklistView};
pub use codes::{Activity, BlockingEntries, Code, CodeInput, VirtualCodeInput};
pub use entries::{Entry, EntryPatch, NewEntry, TimerTarget};
pub use import::{ImportSummary, backup_server_db};
pub use reference::{ImportOutcome, RefActivity, ReferenceCode, parse_catalog_csv};
pub use settings::{Settings, Theme, WorkLocation, default_view_preferences};
pub use tasks::{Priority, Task, TaskInput};

/// Errors of the storage layer.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Validation(String),
    #[error("{0} not found")]
    NotFound(String),
    #[error("import failed: {0}")]
    Import(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Validation(message.into()))
}

/// Schema migrations, applied in order; `PRAGMA user_version` records how many ran.
const MIGRATIONS: &[&str] =
    &[include_str!("migrations/001_initial.sql"), include_str!("migrations/002_work_location.sql")];

/// The native database.
pub struct Store {
    pub(crate) conn: Connection,
}

pub(crate) fn date_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub(crate) fn parse_date(s: &str) -> rusqlite::Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

impl Store {
    /// Open (or create) the database at `path` and bring its schema up to date.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    /// An in-memory database, for tests.
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;")?;
        let mut store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<()> {
        let version = self.conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// The schema version (number of migrations applied).
    pub fn schema_version(&self) -> Result<usize> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize)
    }

    /// Whether the database holds no user data yet (no code, no entry, no task).
    pub fn is_empty(&self) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT (SELECT COUNT(*) FROM codes) + (SELECT COUNT(*) FROM entries) + (SELECT COUNT(*) FROM tasks)",
            [],
            |r| r.get(0),
        )?;
        Ok(n == 0)
    }

    /// The last import from the server version, if any: (when, source, backup, summary).
    pub fn last_import(&self) -> Result<Option<(String, String, String, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT imported_at, source, backup, summary FROM import_log ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?)
    }

    pub(crate) fn log_import(&self, at: &str, source: &str, backup: &str, summary: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO import_log (imported_at, source, backup, summary) VALUES (?1, ?2, ?3, ?4)",
            params![at, source, backup, summary],
        )?;
        Ok(())
    }

    /// Run `f` inside one transaction: all of it is stored, or none of it.
    pub(crate) fn atomic<T>(&mut self, f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}
