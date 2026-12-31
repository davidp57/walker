//! Timesheet codes (real and virtual) and their Activities (ADR-0008, ADR-0014, BIZ-088, BIZ-090).

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Row, params};

use super::{Error, Result, Store, invalid, parse_date};
use crate::likely::RankableCode;
use crate::palette::suggest_color;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub code: String,
    pub label: String,
}

/// A code with its **resolved** number, label, customer, type and Activities: its own for a real
/// code, borrowed from the real code for a virtual one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub id: i64,
    pub number: String,
    pub label: String,
    pub name: String,
    pub color: String,
    pub customer: Option<String>,
    pub code_type: Option<String>,
    pub real_code_id: Option<i64>,
    pub backing_only: bool,
    pub obsolete: bool,
    pub missing_from_catalog: bool,
    pub activities: Vec<Activity>,
}

impl Code {
    pub fn is_virtual(&self) -> bool {
        self.real_code_id.is_some()
    }

    /// Offered by pickers: neither a hidden backing code nor a retired one.
    pub fn is_pickable(&self) -> bool {
        !self.backing_only && !self.obsolete
    }

    /// The id this code resolves to in the Timesheet system.
    pub fn real_id(&self) -> i64 {
        self.real_code_id.unwrap_or(self.id)
    }
}

/// The editable fields of a real code.
#[derive(Debug, Clone, Default)]
pub struct CodeInput {
    pub number: String,
    pub label: String,
    pub name: String,
    pub color: Option<String>,
    pub customer: Option<String>,
    pub code_type: Option<String>,
    pub activities: Vec<Activity>,
}

/// The editable fields of a virtual code.
#[derive(Debug, Clone)]
pub struct VirtualCodeInput {
    pub real_code_id: i64,
    pub name: String,
    pub color: Option<String>,
}

/// What stands between a code and its deletion (BIZ-088).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockingEntries {
    pub total: i64,
    pub first_date: Option<NaiveDate>,
    pub last_date: Option<NaiveDate>,
    pub minutes: i64,
}

struct RawCode {
    id: i64,
    number: String,
    label: String,
    name: String,
    color: String,
    customer: Option<String>,
    code_type: Option<String>,
    real_code_id: Option<i64>,
    backing_only: bool,
    obsolete: bool,
    missing: bool,
}

fn raw(r: &Row<'_>) -> rusqlite::Result<RawCode> {
    Ok(RawCode {
        id: r.get(0)?,
        number: r.get(1)?,
        label: r.get(2)?,
        name: r.get(3)?,
        color: r.get(4)?,
        customer: r.get(5)?,
        code_type: r.get(6)?,
        real_code_id: r.get(7)?,
        backing_only: r.get(8)?,
        obsolete: r.get(9)?,
        missing: r.get::<_, Option<String>>(10)?.is_some(),
    })
}

const SELECT: &str = "SELECT id, number, label, name, color, customer, code_type, real_code_id, backing_only, obsolete,
    missing_from_catalog_at FROM codes";

fn clean(s: &str) -> String {
    s.trim().to_owned()
}

impl Store {
    /// Every code, resolved, sorted by name (case-insensitive).
    pub fn codes(&self) -> Result<Vec<Code>> {
        let mut stmt = self.conn.prepare(SELECT)?;
        let raws = stmt.query_map([], raw)?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut acts = self.conn.prepare("SELECT code_id, code, label FROM activities ORDER BY code_id, code, id")?;
        let mut by_code: std::collections::HashMap<i64, Vec<Activity>> = std::collections::HashMap::new();
        for row in acts.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?)))? {
            let (id, code, label) = row?;
            by_code.entry(id).or_default().push(Activity { code, label });
        }
        let real: std::collections::HashMap<i64, &RawCode> =
            raws.iter().filter(|c| c.real_code_id.is_none()).map(|c| (c.id, c)).collect();
        let mut out: Vec<Code> = raws
            .iter()
            .map(|c| {
                let source = c.real_code_id.and_then(|id| real.get(&id).copied()).unwrap_or(c);
                Code {
                    id: c.id,
                    number: source.number.clone(),
                    label: source.label.clone(),
                    name: c.name.clone(),
                    color: c.color.clone(),
                    customer: source.customer.clone(),
                    code_type: source.code_type.clone(),
                    real_code_id: c.real_code_id,
                    backing_only: c.backing_only,
                    obsolete: c.obsolete,
                    missing_from_catalog: c.missing,
                    activities: by_code.get(&source.id).cloned().unwrap_or_default(),
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn code(&self, id: i64) -> Result<Code> {
        self.codes()?.into_iter().find(|c| c.id == id).ok_or_else(|| Error::NotFound(format!("Code {id}")))
    }

    /// All-time completed minutes per code (the code itself, virtual codes apart).
    pub fn code_minutes(&self) -> Result<std::collections::HashMap<i64, i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT code_id, SUM(end_minute - start_minute) FROM entries WHERE code_id IS NOT NULL AND end_minute IS NOT NULL GROUP BY code_id",
        )?;
        Ok(stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// The codes as the habit ranking sees them.
    pub fn rankable_codes(&self) -> Result<Vec<RankableCode>> {
        Ok(self
            .codes()?
            .into_iter()
            .map(|c| RankableCode {
                id: c.id,
                hidden: !c.is_pickable(),
                name: c.name,
                activities: c.activities.into_iter().map(|a| a.label).collect(),
            })
            .collect())
    }

    fn suggested_color(&self) -> Result<String> {
        let mut stmt = self.conn.prepare("SELECT color FROM codes")?;
        let used = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(suggest_color(used.iter().map(String::as_str)).to_owned())
    }

    fn replace_activities(tx: &rusqlite::Transaction<'_>, code_id: i64, activities: &[Activity]) -> Result<()> {
        tx.execute("DELETE FROM activities WHERE code_id = ?1", [code_id])?;
        for a in activities.iter().filter(|a| !a.code.trim().is_empty() || !a.label.trim().is_empty()) {
            tx.execute(
                "INSERT INTO activities (code_id, code, label) VALUES (?1, ?2, ?3)",
                params![code_id, clean(&a.code), clean(&a.label)],
            )?;
        }
        Ok(())
    }

    fn real_id_by_number(&self, number: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row("SELECT id FROM codes WHERE number = ?1 AND real_code_id IS NULL", [number], |r| r.get(0))
            .optional()?)
    }

    /// Create a real code. Its number must be unique among real codes.
    pub fn create_code(&mut self, input: &CodeInput, backing_only: bool) -> Result<i64> {
        let number = clean(&input.number);
        if number.is_empty() {
            return invalid("A code needs a number.");
        }
        if self.real_id_by_number(&number)?.is_some() {
            return invalid(format!("A code with number {number} already exists."));
        }
        let color = match &input.color {
            Some(c) if !c.trim().is_empty() => c.trim().to_owned(),
            _ => self.suggested_color()?,
        };
        let label = clean(&input.label);
        let name = if input.name.trim().is_empty() { label.clone() } else { clean(&input.name) };
        self.atomic(|tx| {
            tx.execute(
                "INSERT INTO codes (number, label, name, color, customer, code_type, backing_only)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![number, label, name, color, input.customer, input.code_type, backing_only],
            )?;
            let id = tx.last_insert_rowid();
            Self::replace_activities(tx, id, &input.activities)?;
            Ok(id)
        })
    }

    /// Update a real code and replace its Activities.
    pub fn update_code(&mut self, id: i64, input: &CodeInput) -> Result<()> {
        let code = self.code(id)?;
        if code.is_virtual() {
            return invalid("Use update_virtual_code for a virtual code.");
        }
        let number = clean(&input.number);
        if number.is_empty() {
            return invalid("A code needs a number.");
        }
        if self.real_id_by_number(&number)?.is_some_and(|other| other != id) {
            return invalid(format!("A code with number {number} already exists."));
        }
        let label = clean(&input.label);
        let name = if input.name.trim().is_empty() { label.clone() } else { clean(&input.name) };
        let color = input.color.clone().filter(|c| !c.trim().is_empty()).unwrap_or(code.color);
        self.atomic(|tx| {
            tx.execute(
                "UPDATE codes SET number = ?2, label = ?3, name = ?4, color = ?5, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?1",
                params![id, number, label, name, color],
            )?;
            Self::replace_activities(tx, id, &input.activities)
        })
    }

    fn check_virtual(&self, input: &VirtualCodeInput, except: Option<i64>) -> Result<(String, String)> {
        let real = self.code(input.real_code_id)?;
        if real.is_virtual() {
            return invalid("A virtual code must be backed by a real code, not another virtual code.");
        }
        let name = clean(&input.name);
        if name.is_empty() {
            return invalid("A virtual code needs a name.");
        }
        let clash: Option<i64> = self
            .conn
            .query_row("SELECT id FROM codes WHERE name = ?1 AND real_code_id IS NOT NULL", [&name], |r| r.get(0))
            .optional()?;
        if clash.is_some_and(|c| Some(c) != except) {
            return invalid(format!("A virtual code named '{name}' already exists."));
        }
        Ok((real.number, real.label))
    }

    /// Create a virtual code backed by a real code (ADR-0008).
    pub fn create_virtual_code(&mut self, input: &VirtualCodeInput) -> Result<i64> {
        let (number, label) = self.check_virtual(input, None)?;
        let color = match &input.color {
            Some(c) if !c.trim().is_empty() => c.trim().to_owned(),
            _ => self.suggested_color()?,
        };
        self.conn.execute(
            "INSERT INTO codes (number, label, name, color, real_code_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![number, label, clean(&input.name), color, input.real_code_id],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_virtual_code(&mut self, id: i64, input: &VirtualCodeInput) -> Result<()> {
        let code = self.code(id)?;
        if !code.is_virtual() {
            return invalid("Not a virtual code.");
        }
        let (number, label) = self.check_virtual(input, Some(id))?;
        let color = input.color.clone().filter(|c| !c.trim().is_empty()).unwrap_or(code.color);
        self.conn.execute(
            "UPDATE codes SET number = ?2, label = ?3, name = ?4, color = ?5, real_code_id = ?6,
             updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, number, label, clean(&input.name), color, input.real_code_id],
        )?;
        Ok(())
    }

    /// Retire a code, or bring it back (BIZ-090). It keeps resolving for past Entries.
    pub fn set_obsolete(&self, id: i64, obsolete: bool) -> Result<()> {
        let n = self.conn.execute("UPDATE codes SET obsolete = ?2 WHERE id = ?1", params![id, obsolete])?;
        if n == 0 {
            return Err(Error::NotFound(format!("Code {id}")));
        }
        Ok(())
    }

    /// The Entries preventing a code's deletion.
    pub fn blocking_entries(&self, id: i64) -> Result<BlockingEntries> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*), MIN(date), MAX(date), COALESCE(SUM(end_minute - start_minute), 0) FROM entries
             WHERE code_id = ?1",
            [id],
            |r| {
                let d = |i: usize| -> rusqlite::Result<Option<NaiveDate>> {
                    r.get::<_, Option<String>>(i)?.map(|s| parse_date(&s)).transpose()
                };
                Ok(BlockingEntries { total: r.get(0)?, first_date: d(1)?, last_date: d(2)?, minutes: r.get(3)? })
            },
        )?)
    }

    /// Move every Entry off a code onto another code + activity (BIZ-088). Returns how many moved.
    pub fn reassign_entries(&mut self, from: i64, to: i64, activity: &str) -> Result<usize> {
        if from == to {
            return invalid("Entries cannot be reassigned to the code they are already on.");
        }
        let target = self.code(to)?;
        if target.obsolete {
            return invalid(format!("Code {} is obsolete and cannot receive entries.", target.number));
        }
        if activity.trim().is_empty() {
            return invalid("Reassigning entries requires an activity.");
        }
        Ok(self.conn.execute(
            "UPDATE entries SET code_id = ?2, activity = ?3, updated_at = CURRENT_TIMESTAMP WHERE code_id = ?1",
            params![from, to, activity.trim()],
        )?)
    }

    /// Delete a code. Refused while Entries or virtual codes depend on it; Tasks are orphaned and
    /// checklist ticks removed. A hidden backing code left without dependants goes with it.
    pub fn delete_code(&mut self, id: i64) -> Result<()> {
        let code = self.code(id)?;
        let blocking = self.blocking_entries(id)?;
        if blocking.total > 0 {
            return invalid(format!(
                "Code {} cannot be deleted: {} entries reference it.",
                code.number, blocking.total
            ));
        }
        let children: i64 =
            self.conn.query_row("SELECT COUNT(*) FROM codes WHERE real_code_id = ?1", [id], |r| r.get(0))?;
        if children > 0 {
            return invalid(format!("Code {} has virtual codes pointing to it and cannot be deleted.", code.number));
        }
        let backing = code.real_code_id;
        self.atomic(|tx| {
            tx.execute("UPDATE tasks SET code_id = NULL WHERE code_id = ?1", [id])?;
            tx.execute("DELETE FROM codes WHERE id = ?1", [id])?;
            if let Some(b) = backing {
                tx.execute(
                    "DELETE FROM codes WHERE id = ?1 AND backing_only = 1
                       AND NOT EXISTS (SELECT 1 FROM codes WHERE real_code_id = ?1)
                       AND NOT EXISTS (SELECT 1 FROM entries WHERE code_id = ?1)",
                    [b],
                )?;
            }
            Ok(())
        })
    }
}
