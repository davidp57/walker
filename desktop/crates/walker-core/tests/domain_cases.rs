//! Shared domain cases: the native side of the common case suite.
//!
//! Reads the same files as `tests/test_domain_cases_contract.py` (server) and
//! `frontend/src/lib/domainCases.contract.test.ts` (SPA), from `tests/fixtures/domain_cases/` at the
//! repository root, so a rule cannot change on one side only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::Value;
use walker_core::enter_order::{OrderKey, compare_timesheet_order};
use walker_core::likely::{RankableCode, likely_codes};
use walker_core::period::{EntrySpan, PeriodGrid, PeriodScheme, aggregate, period_bounds, resolve_to_real_codes};
use walker_core::recurrence::{Rule, WorkCalendar, first_due_date, next_due_date, parse_workdays};
use walker_core::rounding::round_quarter_hour_carry;
use walker_core::{palette, states, time, timer};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(name: &str) -> Value {
    let path = fixtures().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("valid JSON")
}

fn cases(name: &str) -> Vec<Value> {
    load(&format!("domain_cases/{name}"))["cases"].as_array().expect("cases").clone()
}

fn date(v: &Value) -> NaiveDate {
    NaiveDate::parse_from_str(v.as_str().expect("date string"), "%Y-%m-%d").expect("ISO date")
}

fn name(case: &Value) -> String {
    case["name"].as_str().unwrap_or("").to_owned()
}

fn spans(entries: &Value) -> Vec<EntrySpan> {
    entries
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| EntrySpan {
            date: date(&e["date"]),
            start: e["start"].as_i64().expect("start") as i32,
            end: e["end"].as_i64().map(|v| v as i32),
            code_id: e["code"].as_i64(),
            activity: e["activity"].as_str().map(str::to_owned),
            manual: e["source"].as_str() == Some("manual"),
        })
        .collect()
}

#[test]
fn period_bounds_cases() {
    for case in cases("period_bounds.json") {
        let scheme = PeriodScheme::parse(case["scheme"].as_str().unwrap());
        let (start, end) = period_bounds(scheme, date(&case["on"]));
        assert_eq!((start, end), (date(&case["start"]), date(&case["end"])), "{case}");
    }
}

fn rows_json(grid: &PeriodGrid) -> Value {
    let rows: Vec<Value> = grid
        .rows
        .iter()
        .map(|r| {
            let minutes: BTreeMap<String, i32> = r.minutes_by_day.iter().map(|(d, m)| (d.to_string(), *m)).collect();
            let manual: BTreeMap<String, bool> = r.manual_by_day.iter().map(|(d, m)| (d.to_string(), *m)).collect();
            serde_json::json!({"code": r.code_id, "activity": r.activity, "minutes_by_day": minutes, "manual_by_day": manual})
        })
        .collect();
    Value::Array(rows)
}

#[test]
fn period_aggregation_cases() {
    for case in cases("period_aggregation.json") {
        let real: BTreeMap<i64, i64> = case["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let id = c["id"].as_i64().unwrap();
                (id, c["real_code_id"].as_i64().unwrap_or(id))
            })
            .collect();
        let grid = aggregate(
            &spans(&case["entries"]),
            PeriodScheme::parse(case["scheme"].as_str().unwrap()),
            date(&case["on"]),
        );
        let expected = &case["expected"];
        assert_eq!(grid.start, date(&expected["start"]), "{}", name(&case));
        assert_eq!(grid.end, date(&expected["end"]), "{}", name(&case));
        assert_eq!(rows_json(&grid), expected["rows"], "{}", name(&case));
        let resolved = resolve_to_real_codes(&grid, |id| real.get(&id).copied().unwrap_or(id));
        assert_eq!(rows_json(&resolved), expected["resolved_rows"], "{}", name(&case));
        let unc: BTreeMap<String, i32> = grid.uncategorized_by_day.iter().map(|(d, m)| (d.to_string(), *m)).collect();
        assert_eq!(serde_json::to_value(unc).unwrap(), expected["uncategorized_by_day"], "{}", name(&case));
    }
}

#[test]
fn virtual_code_resolution_fixture() {
    let fixture = load("virtual_code_resolution.json");
    let real: BTreeMap<i64, i64> = fixture["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["id"].as_i64().unwrap(), c["real_code_id"].as_i64().unwrap_or(c["id"].as_i64().unwrap())))
        .collect();
    let to_rows = |v: &Value| -> Vec<walker_core::period::PeriodRow> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|r| walker_core::period::PeriodRow {
                code_id: r["timesheet_code_id"].as_i64().unwrap(),
                activity: r["activity"].as_str().unwrap().to_owned(),
                minutes_by_day: r["minutes_by_day"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(d, m)| (d.parse().unwrap(), m.as_i64().unwrap() as i32))
                    .collect(),
                manual_by_day: BTreeMap::new(),
            })
            .collect()
    };
    let d = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    let grid = PeriodGrid { start: d, end: d, rows: to_rows(&fixture["rows"]), uncategorized_by_day: BTreeMap::new() };
    let resolved = resolve_to_real_codes(&grid, |id| real[&id]);
    let got: Vec<_> = resolved.rows.iter().map(|r| (r.code_id, r.activity.clone(), r.minutes_by_day.clone())).collect();
    let want: Vec<_> = to_rows(&fixture["expected_resolved_rows"])
        .into_iter()
        .map(|r| (r.code_id, r.activity, r.minutes_by_day))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn quarter_hour_rounding_cases() {
    for case in cases("quarter_hour_rounding.json") {
        let values: Vec<i32> = serde_json::from_value(case["values"].clone()).unwrap();
        let expected: Vec<i32> = serde_json::from_value(case["expected"].clone()).unwrap();
        assert_eq!(round_quarter_hour_carry(&values), expected, "{values:?}");
    }
}

#[test]
fn enter_order_cases() {
    for case in cases("enter_order.json") {
        let rows = case["rows"].as_array().unwrap();
        let mut keys: Vec<(&str, OrderKey<'_>)> = rows
            .iter()
            .map(|r| {
                (
                    r["key"].as_str().unwrap(),
                    OrderKey {
                        code_type: r["type"].as_str(),
                        customer: r["customer"].as_str(),
                        label: r["label"].as_str().unwrap(),
                        activity: r["activity"].as_str().unwrap(),
                    },
                )
            })
            .collect();
        keys.sort_by(|a, b| compare_timesheet_order(&a.1, &b.1));
        let got: Vec<&str> = keys.iter().map(|k| k.0).collect();
        let want: Vec<&str> = case["expected"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(got, want, "{}", name(&case));
    }
}

#[test]
fn recurrence_cases() {
    for case in cases("recurrence.json") {
        let rule: Rule = serde_json::from_value(case["rule"].clone()).unwrap();
        rule.validate().unwrap();
        let absences: Vec<NaiveDate> = case["absences"].as_array().unwrap().iter().map(date).collect();
        let cal = WorkCalendar { workdays: parse_workdays(case["workdays"].as_str().unwrap()), absences: &absences };
        let scheme = PeriodScheme::parse(case["scheme"].as_str().unwrap());
        let on = date(&case["date"]);
        let due = if case["fn"] == "next" {
            next_due_date(&rule, scheme, on, &cal)
        } else {
            first_due_date(&rule, scheme, on, &cal)
        };
        assert_eq!(due, date(&case["expected"]), "{}", name(&case));
    }
}

#[test]
fn task_states_cases() {
    for case in cases("task_states.json") {
        let resolved = states::resolve_states(&case["stored"]);
        assert_eq!(serde_json::to_value(&resolved).unwrap(), case["expected"], "{}", name(&case));
        assert_eq!(states::initial_id(&resolved), case["initial"].as_str().unwrap());
        assert_eq!(states::nudge_id(&resolved), case["nudge"].as_str().unwrap());
        assert_eq!(states::terminal_id(&resolved), case["terminal"].as_str().unwrap());
    }
}

#[test]
fn likely_codes_cases() {
    for case in cases("likely_codes.json") {
        let raw = case["codes"].as_array().unwrap();
        let activities_of = |id: i64| -> Vec<String> {
            raw.iter()
                .find(|c| c["id"].as_i64() == Some(id))
                .and_then(|c| c["activities"].as_array())
                .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
                .unwrap_or_default()
        };
        let codes: Vec<RankableCode> = raw
            .iter()
            .map(|c| {
                let id = c["id"].as_i64().unwrap();
                let backing = c["real_code_id"].as_i64().unwrap_or(id);
                RankableCode {
                    id,
                    name: c["name"].as_str().unwrap().to_owned(),
                    activities: activities_of(backing),
                    hidden: c["backing_only"].as_bool().unwrap_or(false) || c["obsolete"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        let at = NaiveDateTime::parse_from_str(case["at"].as_str().unwrap(), "%Y-%m-%dT%H:%M").unwrap();
        let ranked = likely_codes(
            &codes,
            &spans(&case["entries"]),
            &parse_workdays(case["workdays"].as_str().unwrap()),
            at,
            case["limit"].as_u64().unwrap() as usize,
        );
        let got: Vec<Value> = ranked.into_iter().map(|(c, a)| serde_json::json!([c, a])).collect();
        assert_eq!(Value::Array(got), case["expected"], "{}", name(&case));
    }
}

#[test]
fn timer_close_cases() {
    for case in cases("timer_close.json") {
        let end = timer::close_minute(
            date(&case["entry_date"]),
            case["start"].as_i64().unwrap() as i32,
            date(&case["today"]),
            case["at_minute"].as_i64().unwrap() as i32,
        );
        assert_eq!(i64::from(end), case["expected_end"].as_i64().unwrap(), "{}", name(&case));
    }
}

#[test]
fn palette_matches_shared_fixture() {
    let fixture = load("palette.json");
    let colors: Vec<String> = serde_json::from_value(fixture["palette"].clone()).unwrap();
    assert_eq!(colors, palette::PALETTE.iter().map(|c| c.to_string()).collect::<Vec<_>>());
    for case in cases("palette_least_used.json") {
        let used: Vec<String> = serde_json::from_value(case["used"].clone()).unwrap();
        let candidates = palette::least_used_colors(used.iter().map(String::as_str));
        assert_eq!(candidates.len() as u64, case["expected_count"].as_u64().unwrap(), "{}", name(&case));
        assert_eq!(candidates[0], case["expected_first"].as_str().unwrap());
    }
}

#[test]
fn time_parsing_cases() {
    let all = load("domain_cases/time_parsing.json");
    for c in all["military_clock"].as_array().unwrap() {
        let got = time::parse_military_clock(c["input"].as_str().unwrap()).map(i64::from);
        assert_eq!(got, c["expected"].as_i64(), "{c}");
    }
    for c in all["duration"].as_array().unwrap() {
        assert_eq!(
            i64::from(time::parse_duration(c["input"].as_str().unwrap())),
            c["expected"].as_i64().unwrap(),
            "{c}"
        );
    }
    for c in all["format_duration"].as_array().unwrap() {
        assert_eq!(time::format_duration(c["minutes"].as_i64().unwrap() as i32), c["expected"].as_str().unwrap());
    }
    for c in all["format_clock"].as_array().unwrap() {
        assert_eq!(time::format_clock(c["minutes"].as_i64().unwrap() as i32), c["expected"].as_str().unwrap());
    }
    for c in all["format_stopwatch"].as_array().unwrap() {
        assert_eq!(time::format_stopwatch(c["seconds"].as_i64().unwrap()), c["expected"].as_str().unwrap());
    }
}
