//! The optional local HTTP API (ADR-0017): the routes external tools use — the T&E filling script
//! reads the period and the checklist and ticks cells — with the server version's JSON.
//!
//! Bound to 127.0.0.1 only. It opens its own connection to the same database (SQLite WAL allows a
//! reader and a writer side by side).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::store::{Code, Store};

/// Called after a write, so the window can refresh.
pub type OnChange = Arc<dyn Fn() + Send + Sync>;

/// Start serving on `127.0.0.1:port` in a background thread. Fails when the port is taken.
pub fn serve(db: PathBuf, port: u16, on_change: OnChange) -> std::io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let bound = listener.local_addr()?.port();
    std::thread::Builder::new().name("walker-http".into()).spawn(move || {
        let Ok(mut store) = Store::open(&db) else { return };
        for stream in listener.incoming().flatten() {
            let _ = handle(stream, &mut store, &on_change);
        }
    })?;
    Ok(bound)
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("").to_owned();
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = header.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            length = v.trim().parse().unwrap_or(0).min(1 << 20);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Request { method, path, body })
}

fn respond(mut stream: TcpStream, status: u16, body: &Value) -> std::io::Result<()> {
    let text = body.to_string();
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        422 => "Unprocessable Entity",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )?;
    stream.flush()
}

fn detail(message: impl ToString) -> Value {
    json!({ "detail": message.to_string() })
}

fn handle(stream: TcpStream, store: &mut Store, on_change: &OnChange) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let req = read_request(&stream)?;
    let (status, body, changed) = route(&req, store);
    if changed {
        on_change();
    }
    respond(stream, status, &body)
}

fn route(req: &Request, store: &mut Store) -> (u16, Value, bool) {
    let segments: Vec<&str> = req.path.trim_matches('/').split('/').collect();
    let date = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let result = match (req.method.as_str(), segments.as_slice()) {
        ("GET", ["api", "health"]) => Ok((json!({ "status": "ok", "app": "walker-native" }), false)),
        ("GET", ["api", "codes"]) => store.codes().map(|codes| (codes_json(&codes), false)),
        ("GET", ["api", "period", d]) => match date(d) {
            Some(on) => period_json(store, on).map(|v| (v, false)),
            None => return (422, detail("Invalid date"), false),
        },
        ("GET", ["api", "period", d, "checklist"]) => match date(d) {
            Some(on) => checklist_json(store, on).map(|v| (v, false)),
            None => return (422, detail("Invalid date"), false),
        },
        ("PATCH", ["api", "period", d, "checklist"]) => {
            let Some(on) = date(d) else { return (422, detail("Invalid date"), false) };
            let Ok(body) = serde_json::from_slice::<Value>(&req.body) else {
                return (422, detail("Invalid JSON body"), false);
            };
            let (Some(code), Some(activity), Some(day), Some(entered)) = (
                body["timesheet_code_id"].as_i64(),
                body["activity"].as_str(),
                body["day"].as_u64(),
                body["entered"].as_bool(),
            ) else {
                return (422, detail("Expected timesheet_code_id, activity, day, entered"), false);
            };
            store
                .set_mark(on, code, activity, day as u32, entered)
                .and_then(|_| checklist_json(store, on))
                .map(|v| (v, true))
        }
        ("DELETE", ["api", "period", d, "checklist"]) => {
            let Some(on) = date(d) else { return (422, detail("Invalid date"), false) };
            store.reset_checklist(on).and_then(|_| checklist_json(store, on)).map(|v| (v, true))
        }
        (_, ["api", ..]) => return (404, detail("Not Found"), false),
        _ => return (404, detail("Not Found"), false),
    };
    match result {
        Ok((v, changed)) => (200, v, changed),
        Err(e) => (422, detail(e), false),
    }
}

fn day_map<T: Into<Value> + Copy>(m: &std::collections::BTreeMap<u32, T>) -> Value {
    Value::Object(m.iter().map(|(d, v)| (d.to_string(), (*v).into())).collect())
}

/// `GET /api/period/{date}` — the per-code grid (not resolved), like the server's `PeriodRead`.
pub fn period_json(store: &Store, on: NaiveDate) -> crate::store::Result<Value> {
    let (grid, _) = store.period_grid(on)?;
    let settings = store.settings()?;
    let absences = settings.absence_dates();
    let explicit = store.work_locations(grid.start, grid.end)?;
    let input = crate::planner::PlannerInput {
        workdays: settings.workdays,
        home_weekdays: settings.home_weekdays,
        absences: &absences,
        explicit: &explicit,
        allowance: None,
    };
    let today = chrono::Local::now().date_naive();
    let locations: serde_json::Map<String, Value> = crate::period::days(grid.start, grid.end)
        .into_iter()
        .filter_map(|d| {
            let place = match crate::planner::classify(d, today, &input).kind {
                crate::planner::DayKind::Home => "home",
                crate::planner::DayKind::Office => "office",
                _ => return None,
            };
            Some((chrono::Datelike::day(&d).to_string(), json!(place)))
        })
        .collect();
    Ok(json!({
        "start": grid.start.format("%Y-%m-%d").to_string(),
        "end": grid.end.format("%Y-%m-%d").to_string(),
        "rows": grid.rows.iter().map(|r| json!({
            "timesheet_code_id": r.code_id,
            "activity": r.activity,
            "minutes_by_day": day_map(&r.minutes_by_day),
            "manual_by_day": day_map(&r.manual_by_day),
        })).collect::<Vec<_>>(),
        "uncategorized_by_day": day_map(&grid.uncategorized_by_day),
        // Issue #184: where each working day is worked, for tools that key the Timesheet system.
        "work_location_by_day": locations,
    }))
}

/// `GET /api/period/{date}/checklist` — like the server's `ChecklistRead`.
pub fn checklist_json(store: &Store, on: NaiveDate) -> crate::store::Result<Value> {
    let list = store.checklist(on)?;
    Ok(json!({
        "items": list.items.iter().map(|i| json!({
            "timesheet_code_id": i.code_id,
            "activity": i.activity,
            "day": i.day,
            "minutes": i.minutes,
            "entered": i.entered,
        })).collect::<Vec<_>>(),
        "entered": list.entered,
        "total": list.total,
    }))
}

/// `GET /api/codes` — like the server's `CodeRead` list (resolved number, label, activities).
pub fn codes_json(codes: &[Code]) -> Value {
    let by_id: std::collections::HashMap<i64, &Code> = codes.iter().map(|c| (c.id, c)).collect();
    let mut sorted: Vec<&Code> = codes.iter().collect();
    sorted.sort_by(|a, b| a.number.cmp(&b.number).then(a.id.cmp(&b.id)));
    Value::Array(
        sorted
            .into_iter()
            .map(|c| {
                let real = c.real_code_id.and_then(|r| by_id.get(&r));
                json!({
                    "id": c.id,
                    "number": c.number,
                    "label": c.label,
                    "name": c.name,
                    "color": c.color,
                    "activities": c.activities.iter().map(|a| json!({"code": a.code, "label": a.label})).collect::<Vec<_>>(),
                    "customer": c.customer,
                    "type": c.code_type,
                    "is_virtual": c.is_virtual(),
                    "real_code_id": c.real_code_id,
                    "real_code_number": real.map(|r| r.number.clone()),
                    "backing_only": c.backing_only,
                    "obsolete": c.obsolete,
                    "missing_from_catalog": real.map_or(c.missing_from_catalog, |r| r.missing_from_catalog),
                })
            })
            .collect(),
    )
}
