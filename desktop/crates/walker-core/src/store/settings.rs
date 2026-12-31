//! Settings (key/value JSON), Absences and work locations.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Result, Store, date_str, invalid, parse_date};
use crate::likely::{DEFAULT_LIKELY_COUNT, DEFAULT_SWITCH_COUNT, MAX_LIKELY_COUNT, MAX_SWITCH_COUNT};
use crate::period::PeriodScheme;
use crate::recurrence::{format_workdays, parse_workdays};
use crate::states::{TaskState, resolve_states};

/// The theme preference: follow Windows, or force dark / light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Dark,
    Light,
    #[default]
    System,
}

impl Theme {
    pub fn parse(value: &str) -> Self {
        match value {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::System => "system",
        }
    }
}

/// Where a whole day was (or will be) worked (issue #184).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkLocation {
    Office,
    Home,
}

impl WorkLocation {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "office" => Some(Self::Office),
            "home" => Some(Self::Home),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Office => "office",
            Self::Home => "home",
        }
    }
}

/// View preferences: remembered screen state (BIZ-053), with their defaults.
pub fn default_view_preferences() -> Value {
    json!({
        "task_view": "list",
        "task_group": "none",
        "task_sort": "due",
        "task_sort_dir": "asc",
        "period_mode": "review",
        "done_collapsed": false,
        "enter_rounding": false,
        "task_hide_done": true,
        "likely_count": DEFAULT_LIKELY_COUNT,
        "switch_count": DEFAULT_SWITCH_COUNT,
        "show_obsolete": false,
    })
}

const ENUM_PREFS: &[(&str, &[&str])] = &[
    ("task_view", &["list", "board"]),
    ("task_group", &["none", "status", "priority", "due", "code"]),
    ("task_sort", &["due", "status", "priority", "title"]),
    ("task_sort_dir", &["asc", "desc"]),
    ("period_mode", &["review", "enter"]),
];
const BOOL_PREFS: &[&str] = &["done_collapsed", "enter_rounding", "task_hide_done", "show_obsolete"];
const INT_PREFS: &[(&str, u32)] = &[("likely_count", MAX_LIKELY_COUNT), ("switch_count", MAX_SWITCH_COUNT)];

/// Keep only known keys with valid values; unknown or invalid values are dropped.
fn clean_preferences(stored: &Value) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    for (key, options) in ENUM_PREFS {
        if let Some(v) = stored.get(key).and_then(Value::as_str).filter(|v| options.contains(v)) {
            out.insert((*key).into(), json!(v));
        }
    }
    for key in BOOL_PREFS {
        if let Some(v) = stored.get(key).and_then(Value::as_bool) {
            out.insert((*key).into(), json!(v));
        }
    }
    for (key, max) in INT_PREFS {
        if let Some(v) = stored.get(key).and_then(Value::as_u64).filter(|v| *v <= u64::from(*max)) {
            out.insert((*key).into(), json!(v));
        }
    }
    out
}

/// Every setting, resolved to valid values.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Sunday-first work rhythm.
    pub workdays: [bool; 7],
    pub density: String,
    pub period_scheme: PeriodScheme,
    pub theme: Theme,
    pub view_preferences: Value,
    pub task_states: Vec<TaskState>,
    pub absences: Vec<(NaiveDate, String)>,
    /// Serve the local HTTP API used by external tools (walker-tae).
    pub http_api_enabled: bool,
    pub http_api_port: u16,
    /// Sunday-first: the days worked from home by default (issue #184).
    pub home_weekdays: [bool; 7],
    /// The yearly home-working allowance, in days (L9b). `None` until the user sets one.
    pub home_quota: Option<u32>,
    /// Launch Walker when Windows starts.
    pub start_with_windows: bool,
}

impl Settings {
    pub fn pref_str(&self, key: &str) -> String {
        self.view_preferences.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
    }

    pub fn pref_bool(&self, key: &str) -> bool {
        self.view_preferences.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn pref_u32(&self, key: &str) -> u32 {
        self.view_preferences.get(key).and_then(Value::as_u64).unwrap_or(0) as u32
    }

    pub fn absence_dates(&self) -> Vec<NaiveDate> {
        self.absences.iter().map(|(d, _)| *d).collect()
    }
}

impl Store {
    pub(crate) fn raw_setting(&self, key: &str) -> Result<Option<Value>> {
        let text: Option<String> =
            self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }

    pub(crate) fn put_setting(&self, key: &str, value: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
        Ok(())
    }

    /// Every setting, with defaults for whatever was never set.
    pub fn settings(&self) -> Result<Settings> {
        let text = |key: &str| -> Result<Option<String>> {
            Ok(self.raw_setting(key)?.and_then(|v| v.as_str().map(str::to_owned)))
        };
        let mut prefs = default_view_preferences();
        if let Some(stored) = self.raw_setting("view_preferences")? {
            for (k, v) in clean_preferences(&stored) {
                prefs[k] = v;
            }
        }
        let mut stmt = self.conn.prepare("SELECT date, reason FROM absences ORDER BY date")?;
        let absences = stmt
            .query_map([], |r| Ok((parse_date(&r.get::<_, String>(0)?)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Settings {
            workdays: parse_workdays(&text("workdays")?.unwrap_or_else(|| "0111110".into())),
            density: text("density")?.filter(|d| d == "compact").unwrap_or_else(|| "comfortable".into()),
            period_scheme: PeriodScheme::parse(&text("period_scheme")?.unwrap_or_default()),
            theme: Theme::parse(&text("theme")?.unwrap_or_default()),
            view_preferences: prefs,
            task_states: resolve_states(&self.raw_setting("task_states")?.unwrap_or(Value::Null)),
            absences,
            http_api_enabled: self.raw_setting("http_api_enabled")?.and_then(|v| v.as_bool()).unwrap_or(true),
            http_api_port: self
                .raw_setting("http_api_port")?
                .and_then(|v| v.as_u64())
                .and_then(|v| u16::try_from(v).ok())
                .filter(|p| *p > 0)
                .unwrap_or(8000),
            home_weekdays: parse_workdays(&text("home_weekdays")?.unwrap_or_else(|| "0000000".into())),
            home_quota: self.raw_setting("home_quota")?.and_then(|v| v.as_u64()).map(|v| v as u32),
            start_with_windows: self.raw_setting("start_with_windows")?.and_then(|v| v.as_bool()).unwrap_or(false),
        })
    }

    pub fn set_workdays(&self, workdays: &[bool; 7]) -> Result<()> {
        self.put_setting("workdays", &json!(format_workdays(workdays)))
    }

    pub fn set_density(&self, density: &str) -> Result<()> {
        if density != "compact" && density != "comfortable" {
            return invalid(format!("Unknown density: {density}"));
        }
        self.put_setting("density", &json!(density))
    }

    pub fn set_period_scheme(&self, scheme: PeriodScheme) -> Result<()> {
        self.put_setting("period_scheme", &json!(scheme.as_str()))
    }

    pub fn set_theme(&self, theme: Theme) -> Result<()> {
        self.put_setting("theme", &json!(theme.as_str()))
    }

    /// Merge a partial, validated patch into the view preferences (BIZ-053).
    pub fn set_view_preferences(&self, patch: &Value) -> Result<()> {
        let mut stored = self.raw_setting("view_preferences")?.unwrap_or_else(|| json!({}));
        if !stored.is_object() {
            stored = json!({});
        }
        for (k, v) in clean_preferences(patch) {
            stored[k] = v;
        }
        self.put_setting("view_preferences", &stored)
    }

    pub fn set_task_states(&self, states: &[TaskState]) -> Result<()> {
        self.put_setting("task_states", &serde_json::to_value(states).unwrap_or_default())
    }

    pub fn set_http_api(&self, enabled: bool, port: u16) -> Result<()> {
        if port == 0 {
            return invalid("The port must be between 1 and 65535.");
        }
        self.put_setting("http_api_enabled", &json!(enabled))?;
        self.put_setting("http_api_port", &json!(port))
    }

    pub fn set_home_weekdays(&self, days: &[bool; 7]) -> Result<()> {
        self.put_setting("home_weekdays", &json!(format_workdays(days)))
    }

    pub fn set_home_quota(&self, quota: Option<u32>) -> Result<()> {
        self.put_setting("home_quota", &quota.map_or(Value::Null, |q| json!(q)))
    }

    pub fn set_start_with_windows(&self, on: bool) -> Result<()> {
        self.put_setting("start_with_windows", &json!(on))
    }

    /// Add (or re-reason) an Absence over `[start, end]`, every calendar day (BIZ-039).
    pub fn add_absence(&self, start: NaiveDate, end: NaiveDate, reason: &str) -> Result<()> {
        if end < start {
            return invalid("The absence ends before it starts.");
        }
        if (end - start).num_days() >= 366 {
            return invalid("An absence range cannot exceed 366 days.");
        }
        let reason = if reason.trim().is_empty() { "Absence" } else { reason.trim() };
        for day in crate::period::days(start, end) {
            self.conn.execute(
                "INSERT INTO absences (date, reason) VALUES (?1, ?2) ON CONFLICT (date) DO UPDATE SET reason = excluded.reason",
                params![date_str(day), reason],
            )?;
        }
        Ok(())
    }

    pub fn remove_absence(&self, day: NaiveDate) -> Result<()> {
        self.conn.execute("DELETE FROM absences WHERE date = ?1", [date_str(day)])?;
        Ok(())
    }

    /// The explicit per-day work locations within `[start, end]` (days following the rhythm are absent).
    pub fn work_locations(&self, start: NaiveDate, end: NaiveDate) -> Result<BTreeMap<NaiveDate, WorkLocation>> {
        let mut stmt = self.conn.prepare("SELECT date, location FROM work_locations WHERE date BETWEEN ?1 AND ?2")?;
        let rows = stmt.query_map(params![date_str(start), date_str(end)], |r| {
            Ok((parse_date(&r.get::<_, String>(0)?)?, r.get::<_, String>(1)?))
        })?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (d, l) = row?;
            if let Some(l) = WorkLocation::parse(&l) {
                out.insert(d, l);
            }
        }
        Ok(out)
    }

    /// Set a day's work location; `None` returns the day to the weekly rhythm.
    pub fn set_work_location(&self, day: NaiveDate, location: Option<WorkLocation>) -> Result<()> {
        match location {
            Some(l) => self.conn.execute(
                "INSERT INTO work_locations (date, location) VALUES (?1, ?2)
                 ON CONFLICT (date) DO UPDATE SET location = excluded.location",
                params![date_str(day), l.as_str()],
            )?,
            None => self.conn.execute("DELETE FROM work_locations WHERE date = ?1", [date_str(day)])?,
        };
        Ok(())
    }
}
