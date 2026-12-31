//! The reference catalog (the whole firm list) and its CSV import (BIZ-002, BIZ-068, BIZ-092).

use std::collections::{HashMap, HashSet};

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::codes::{Activity, CodeInput};
use super::{Error, Result, Store};
use crate::search::normalize_for_search;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefActivity {
    pub code: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceCode {
    pub number: String,
    pub label: String,
    pub name: String,
    pub customer: Option<String>,
    pub code_type: Option<String>,
    pub activities: Vec<RefActivity>,
}

impl ReferenceCode {
    fn search_blob(&self) -> String {
        let mut parts = vec![self.number.as_str(), self.name.as_str(), self.label.as_str()];
        parts.extend(self.activities.iter().map(|a| a.label.as_str()));
        normalize_for_search(&parts.join(" "))
    }
}

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportOutcome {
    pub created: usize,
    pub updated: usize,
    pub removed: usize,
    /// Active real codes whose number the complete catalog no longer contains: (id, number, name).
    pub orphaned: Vec<(i64, String, String)>,
}

const ENRICHED: [&str; 7] =
    ["code_number", "code_label", "code_name", "customer", "code_type", "activity_code", "activity_label"];
const HEADERED: [&str; 5] = ["code_number", "code_label", "code_name", "activity_code", "activity_label"];

/// Parse a catalog CSV (enriched headered, headered, or headerless 4-column layout).
pub fn parse_catalog_csv(text: &str) -> Result<Vec<ReferenceCode>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let rows: Vec<Vec<String>> = reader
        .records()
        .filter_map(|r| r.ok())
        .map(|r| r.iter().map(str::to_owned).collect::<Vec<_>>())
        .filter(|r| !(r.len() == 1 && r[0].trim().is_empty()))
        .collect();
    if rows.is_empty() {
        return Err(Error::Import("The import file is empty.".into()));
    }
    let header: Vec<String> = rows[0].iter().map(|c| c.trim().to_lowercase()).collect();
    let enriched = header == ENRICHED;
    let headered = header == HEADERED;
    if !enriched && !headered {
        let widths: HashSet<usize> = rows.iter().map(Vec::len).collect();
        for cols in [ENRICHED.len(), HEADERED.len()] {
            if widths.len() == 1 && widths.contains(&cols) {
                return Err(Error::Import(format!(
                    "The import file has {cols} columns but no header line. Add the header line and import again."
                )));
            }
        }
    }
    let data = if enriched || headered { &rows[1..] } else { &rows[..] };
    let min = if enriched {
        7
    } else if headered {
        5
    } else {
        4
    };
    let mut order: Vec<String> = Vec::new();
    let mut codes: HashMap<String, ReferenceCode> = HashMap::new();
    for row in data.iter().filter(|r| r.len() >= min) {
        let number = row[0].trim().to_owned();
        if number.is_empty() {
            continue;
        }
        let label = row[1].trim().to_owned();
        let (name, customer, code_type, act_code, act_label) = if enriched {
            let t: String = row[4].trim().to_uppercase().chars().take(1).collect();
            (row[2].trim(), Some(row[3].trim()), Some(t), row[5].trim().to_owned(), row[6..].join(","))
        } else if headered {
            (row[2].trim(), None, None, row[3].trim().to_owned(), row[4..].join(","))
        } else {
            ("", None, None, row[2].trim().to_owned(), row[3..].join(","))
        };
        let act_label = act_label.trim().to_owned();
        let code = codes.entry(number.clone()).or_insert_with(|| {
            order.push(number.clone());
            ReferenceCode {
                number: number.clone(),
                name: if name.is_empty() { label.clone() } else { name.to_owned() },
                label: label.clone(),
                customer: customer.filter(|c| !c.is_empty()).map(str::to_owned),
                code_type: code_type.filter(|t| !t.is_empty()),
                activities: Vec::new(),
            }
        });
        if !act_code.is_empty() || !act_label.is_empty() {
            code.activities.push(RefActivity { code: act_code, label: act_label });
        }
    }
    if codes.is_empty() {
        return Err(Error::Import("No codes found in the import file.".into()));
    }
    Ok(order.into_iter().filter_map(|n| codes.remove(&n)).collect())
}

impl Store {
    /// Upsert parsed codes into the reference catalog. With `complete_catalog`, reference codes the
    /// file omits are removed and active real codes it omits are flagged (never retired).
    pub fn import_reference(
        &mut self,
        parsed: &[ReferenceCode],
        complete_catalog: bool,
        now: &str,
    ) -> Result<ImportOutcome> {
        let existing: HashSet<String> = {
            let mut stmt = self.conn.prepare("SELECT number FROM reference_codes")?;
            stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        let numbers: HashSet<&str> = parsed.iter().map(|p| p.number.as_str()).collect();
        let active_real: Vec<(i64, String, String)> =
            self.codes()?.into_iter().filter(|c| !c.is_virtual()).map(|c| (c.id, c.number, c.name)).collect();
        self.atomic(|tx| {
            let mut out = ImportOutcome::default();
            for p in parsed {
                let acts = serde_json::to_string(&p.activities).unwrap_or_else(|_| "[]".into());
                tx.execute(
                    "INSERT INTO reference_codes (number, label, name, customer, code_type, activities, search_blob)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT (number) DO UPDATE SET label = excluded.label, name = excluded.name,
                       customer = COALESCE(excluded.customer, customer), code_type = COALESCE(excluded.code_type, code_type),
                       activities = excluded.activities, search_blob = excluded.search_blob",
                    params![p.number, p.label, p.name, p.customer, p.code_type, acts, p.search_blob()],
                )?;
                if existing.contains(&p.number) {
                    out.updated += 1;
                } else {
                    out.created += 1;
                }
                if p.customer.is_some() || p.code_type.is_some() {
                    tx.execute(
                        "UPDATE codes SET customer = COALESCE(?2, customer), code_type = COALESCE(?3, code_type)
                         WHERE number = ?1 AND real_code_id IS NULL",
                        params![p.number, p.customer, p.code_type],
                    )?;
                }
            }
            if complete_catalog {
                for n in existing.iter().filter(|n| !numbers.contains(n.as_str())) {
                    tx.execute("DELETE FROM reference_codes WHERE number = ?1", [n])?;
                    out.removed += 1;
                }
                for (id, number, name) in &active_real {
                    if numbers.contains(number.as_str()) {
                        tx.execute("UPDATE codes SET missing_from_catalog_at = NULL WHERE id = ?1", [id])?;
                    } else {
                        tx.execute(
                            "UPDATE codes SET missing_from_catalog_at = COALESCE(missing_from_catalog_at, ?2) WHERE id = ?1",
                            params![id, now],
                        )?;
                        out.orphaned.push((*id, number.clone(), name.clone()));
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn reference_count(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM reference_codes", [], |r| r.get(0))?)
    }

    /// Fuzzy-search the reference catalog, excluding numbers already active.
    pub fn search_reference(&self, query: &str, limit: usize) -> Result<Vec<ReferenceCode>> {
        let term = format!("%{}%", normalize_for_search(query));
        let mut stmt = self.conn.prepare(
            "SELECT number, label, name, customer, code_type, activities FROM reference_codes
             WHERE search_blob LIKE ?1 AND number NOT IN (SELECT number FROM codes WHERE real_code_id IS NULL AND backing_only = 0)
             ORDER BY name LIMIT ?2",
        )?;
        Ok(stmt
            .query_map(params![term, limit as i64], |r| {
                Ok(ReferenceCode {
                    number: r.get(0)?,
                    label: r.get(1)?,
                    name: r.get(2)?,
                    customer: r.get(3)?,
                    code_type: r.get(4)?,
                    activities: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Copy a reference code into the active codes (idempotent). With `as_backing`, the copy is a
    /// hidden backing code (ADR-0014); a regular add of a backing code un-hides it.
    pub fn add_from_reference(&mut self, number: &str, as_backing: bool) -> Result<i64> {
        if let Some(code) = self.codes()?.into_iter().find(|c| !c.is_virtual() && c.number == number) {
            if !as_backing && code.backing_only {
                self.conn.execute("UPDATE codes SET backing_only = 0 WHERE id = ?1", [code.id])?;
            }
            return Ok(code.id);
        }
        let r = self
            .conn
            .query_row(
                "SELECT number, label, name, customer, code_type, activities FROM reference_codes WHERE number = ?1",
                [number],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .map_err(|_| Error::NotFound(format!("Reference code {number}")))?;
        let acts: Vec<RefActivity> = serde_json::from_str(&r.5).unwrap_or_default();
        self.create_code(
            &CodeInput {
                number: r.0,
                label: r.1,
                name: r.2,
                color: None,
                customer: r.3,
                code_type: r.4,
                activities: acts.into_iter().map(|a| Activity { code: a.code, label: a.label }).collect(),
            },
            as_backing,
        )
    }
}
