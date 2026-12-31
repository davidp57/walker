//! The local HTTP API answers the routes the T&E script calls, with the server version's JSON.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::NaiveDate;
use serde_json::Value;
use walker_core::store::{Activity, CodeInput, NewEntry, Store, VirtualCodeInput};

fn call(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let body = body.unwrap_or("");
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out[9..12].parse().unwrap();
    let json = out.split_once("\r\n\r\n").map(|(_, b)| serde_json::from_str(b).unwrap()).unwrap();
    (status, json)
}

#[test]
fn serves_period_checklist_and_codes_like_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("w.db");
    let mut store = Store::open(&db).unwrap();
    let real = store
        .create_code(
            &CodeInput {
                number: "N9/1".into(),
                label: "MNT".into(),
                name: "Paper".into(),
                code_type: Some("N".into()),
                activities: vec![Activity { code: "0001".into(), label: "Dev".into() }],
                ..Default::default()
            },
            false,
        )
        .unwrap();
    let v =
        store.create_virtual_code(&VirtualCodeInput { real_code_id: real, name: "ui".into(), color: None }).unwrap();
    let day = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
    store
        .create_entry(
            &NewEntry {
                date: Some(day),
                start: 540,
                end: Some(600),
                code_id: Some(v),
                activity: Some("Dev".into()),
                ..Default::default()
            },
            day,
        )
        .unwrap();
    drop(store);

    let changes = Arc::new(AtomicUsize::new(0));
    let counter = changes.clone();
    let port = walker_core::http::serve(
        db,
        0,
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    )
    .unwrap();

    let (status, period) = call(port, "GET", "/api/period/2026-12-20", None);
    assert_eq!(status, 200);
    assert_eq!(period["start"], "2026-12-16");
    assert_eq!(period["rows"][0]["timesheet_code_id"], v, "the period grid keeps virtual codes");
    assert_eq!(period["rows"][0]["minutes_by_day"]["16"], 60);
    assert_eq!(period["work_location_by_day"]["16"], "office", "a working day follows the rhythm");
    assert!(period["work_location_by_day"].get("19").is_none(), "a Saturday has no location");

    let (_, checklist) = call(port, "GET", "/api/period/2026-12-20/checklist", None);
    assert_eq!(checklist["total"], 1);
    assert_eq!(checklist["items"][0]["timesheet_code_id"], real, "the checklist resolves to the real code");

    let tick = format!(r#"{{"timesheet_code_id": {real}, "activity": "Dev", "day": 16, "entered": true}}"#);
    let (status, ticked) = call(port, "PATCH", "/api/period/2026-12-20/checklist", Some(&tick));
    assert_eq!(status, 200);
    assert_eq!(ticked["entered"], 1);
    assert_eq!(changes.load(Ordering::SeqCst), 1);

    let (_, codes) = call(port, "GET", "/api/codes", None);
    let virt = codes.as_array().unwrap().iter().find(|c| c["id"] == v).unwrap();
    assert_eq!(virt["number"], "N9/1");
    assert_eq!(virt["type"], "N");
    assert_eq!(virt["activities"][0]["code"], "0001");
    assert_eq!(virt["real_code_number"], "N9/1");

    assert_eq!(call(port, "GET", "/api/period/nope", None).0, 422);
    assert_eq!(call(port, "GET", "/api/entries", None).0, 404);
}
