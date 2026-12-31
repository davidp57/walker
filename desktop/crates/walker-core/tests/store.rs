//! Storage behaviour of the native version.

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::Connection;
use walker_core::recurrence::Rule;
use walker_core::store::{
    Activity, CodeInput, EntryPatch, NewEntry, Store, TaskInput, TimerTarget, VirtualCodeInput, parse_catalog_csv,
};

fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn store_with_code() -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let id = s
        .create_code(
            &CodeInput {
                number: "N9/1".into(),
                label: "MNT - Paper".into(),
                name: "Paper".into(),
                activities: vec![Activity { code: "0001".into(), label: "Dev".into() }],
                ..Default::default()
            },
            false,
        )
        .unwrap();
    (s, id)
}

fn target(code: i64, activity: &str) -> TimerTarget {
    TimerTarget { code_id: Some(code), activity: Some(activity.into()), ..Default::default() }
}

#[test]
fn migrations_run_once_and_record_the_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.db");
    assert_eq!(Store::open(&path).unwrap().schema_version().unwrap(), 2);
    assert_eq!(Store::open(&path).unwrap().schema_version().unwrap(), 2);
}

#[test]
fn timer_starts_empty_switches_and_stops() {
    let (mut s, code) = store_with_code();
    let first = s.start_timer(at("2026-12-30 09:00")).unwrap();
    assert!(first.code_id.is_none() && first.is_running());
    assert!(s.start_timer(at("2026-12-30 09:01")).is_err(), "a second Timer is refused");

    let edited = s.edit_running(&target(code, "Dev")).unwrap();
    assert_eq!((edited.id, edited.start), (first.id, 540), "editing keeps the same segment");

    let second = s.switch_timer(at("2026-12-30 10:30"), &TimerTarget::default(), true).unwrap();
    assert_eq!(s.entry(first.id).unwrap().end, Some(630));
    let stopped = s.stop_timer(at("2026-12-30 11:00")).unwrap();
    assert_eq!((stopped.id, stopped.end), (second.id, Some(660)));
    assert!(s.running().unwrap().is_none());
}

#[test]
fn an_overnight_timer_closes_at_zero_minutes() {
    let (mut s, _) = store_with_code();
    s.start_timer(at("2026-12-29 17:00")).unwrap();
    let e = s.stop_timer(at("2026-12-30 08:00")).unwrap();
    assert_eq!(e.end, Some(e.start));
}

#[test]
fn an_entry_cannot_end_before_it_starts() {
    let (mut s, _) = store_with_code();
    let e = s.create_entry(&NewEntry { start: 600, end: Some(660), ..Default::default() }, day("2026-12-30")).unwrap();
    assert!(s.patch_entry(e.id, &EntryPatch { start: Some(700), ..Default::default() }).is_err());
    assert_eq!(s.entry(e.id).unwrap().start, 600);
}

#[test]
fn merge_keeps_the_running_entry_and_undo_restores_both() {
    let (mut s, code) = store_with_code();
    let done = s
        .create_entry(
            &NewEntry {
                start: 540,
                end: Some(600),
                code_id: Some(code),
                activity: Some("Dev".into()),
                ..Default::default()
            },
            day("2026-12-30"),
        )
        .unwrap();
    s.switch_timer(at("2026-12-30 10:00"), &target(code, "Dev"), false).unwrap();
    let running = s.running().unwrap().unwrap();
    let survivor = s.merge_entries(done.id, running.id).unwrap();
    assert_eq!((survivor.id, survivor.start, survivor.end), (running.id, 540, None));

    s.restore_entries(std::slice::from_ref(&done), &[], std::slice::from_ref(&running)).unwrap();
    assert_eq!(s.entry(done.id).unwrap(), done);
    assert_eq!(s.entry(running.id).unwrap().start, 600);
}

#[test]
fn a_break_splits_an_entry_and_can_be_filled() {
    let (mut s, code) = store_with_code();
    let e = s
        .create_entry(
            &NewEntry {
                start: 540,
                end: Some(720),
                code_id: Some(code),
                activity: Some("Dev".into()),
                ..Default::default()
            },
            day("2026-12-30"),
        )
        .unwrap();
    let created = s.insert_break(e.id, 600, 630, at("2026-12-30 18:00"), Some(&target(code, "Dev"))).unwrap();
    assert_eq!(created.len(), 2);
    let spans: Vec<(i32, Option<i32>)> =
        s.entries_between(day("2026-12-30"), day("2026-12-30")).unwrap().iter().map(|e| (e.start, e.end)).collect();
    assert_eq!(spans, vec![(540, Some(600)), (600, Some(630)), (630, Some(720))]);
    assert!(s.insert_break(e.id, 500, 520, at("2026-12-30 18:00"), None).is_err());
}

#[test]
fn virtual_codes_resolve_in_the_checklist_and_ticks_survive_a_reset_undo() {
    let (mut s, real) = store_with_code();
    let v =
        s.create_virtual_code(&VirtualCodeInput { real_code_id: real, name: "paper-ui".into(), color: None }).unwrap();
    assert_eq!(s.code(v).unwrap().number, "N9/1");
    for (code, start) in [(real, 540), (v, 600)] {
        s.create_entry(
            &NewEntry {
                date: Some(day("2026-12-16")),
                start,
                end: Some(start + 30),
                code_id: Some(code),
                activity: Some("Dev".into()),
                ..Default::default()
            },
            day("2026-12-30"),
        )
        .unwrap();
    }
    let list = s.checklist(day("2026-12-20")).unwrap();
    assert_eq!(list.items.len(), 1);
    assert_eq!((list.items[0].code_id, list.items[0].minutes), (real, 60));

    s.set_mark(day("2026-12-20"), real, "Dev", 16, true).unwrap();
    assert_eq!(s.checklist(day("2026-12-20")).unwrap().entered, 1);
    let removed = s.reset_checklist(day("2026-12-20")).unwrap();
    assert_eq!(s.checklist(day("2026-12-20")).unwrap().entered, 0);
    s.restore_marks(day("2026-12-20"), &removed).unwrap();
    assert_eq!(s.checklist(day("2026-12-20")).unwrap().entered, 1);
}

#[test]
fn a_code_with_entries_cannot_be_deleted_until_they_move() {
    let (mut s, real) = store_with_code();
    let other = s
        .create_code(&CodeInput { number: "N9/2".into(), label: "Admin".into(), ..Default::default() }, false)
        .unwrap();
    s.create_entry(
        &NewEntry {
            start: 540,
            end: Some(600),
            code_id: Some(real),
            activity: Some("Dev".into()),
            ..Default::default()
        },
        day("2026-12-30"),
    )
    .unwrap();
    assert!(s.delete_code(real).is_err());
    assert_eq!(s.reassign_entries(real, other, "Mail").unwrap(), 1);
    s.delete_code(real).unwrap();
    assert!(s.code(real).is_err());
}

#[test]
fn starting_a_task_nudges_it_and_completing_a_recurring_task_rolls_forward() {
    let (mut s, code) = store_with_code();
    let t = s
        .create_task(
            &TaskInput {
                title: "Weekly report".into(),
                code_id: Some(code),
                recurrence: Some(Rule::Weekly { weekdays: vec![4] }),
                ..Default::default()
            },
            day("2026-12-30"),
        )
        .unwrap();
    assert_eq!((t.status.as_str(), t.due_date), ("todo", Some(day("2027-01-01"))));
    s.switch_timer(at("2026-12-30 09:00"), &TimerTarget { task_id: Some(t.id), ..target(code, "Dev") }, false).unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "in_progress");
    s.complete_timer(at("2026-12-30 10:00")).unwrap();
    let rolled = s.task(t.id).unwrap();
    assert_eq!((rolled.status.as_str(), rolled.due_date), ("todo", Some(day("2027-01-08"))));

    let removed = s.delete_task(t.id).unwrap();
    s.restore_task(&removed).unwrap();
    assert_eq!(s.task(t.id).unwrap().title, "Weekly report");
}

#[test]
fn catalog_csv_layouts_and_a_complete_import_flag_missing_codes() {
    let enriched = "code_number,code_label,code_name,customer,code_type,activity_code,activity_label\n\
                    N9/1,MNT - Paper,Paper,ACME,n,0001,Dev\nN9/1,MNT - Paper,Paper,ACME,n,0002,\"Run, support\"\n\
                    N9/3,IT - Team,Team,,N,0001,Meeting\n";
    let parsed = parse_catalog_csv(enriched).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].activities[1].label, "Run, support");
    assert_eq!(parsed[0].code_type.as_deref(), Some("N"));
    assert!(parse_catalog_csv("a,b,c,d,e\nf,g,h,i,j\n").is_err(), "a headered export missing its header");

    let (mut s, real) = store_with_code();
    let out = s.import_reference(&parsed[1..], true, "2026-12-30T10:00:00").unwrap();
    assert_eq!(out.orphaned.len(), 1);
    assert!(s.code(real).unwrap().missing_from_catalog);
    let id = s.add_from_reference("N9/3", false).unwrap();
    assert_eq!(s.code(id).unwrap().activities.len(), 1);
    assert!(s.search_reference("team", 10).unwrap().is_empty(), "active codes are not offered again");
}

fn server_db(path: &std::path::Path) {
    let c = Connection::open(path).unwrap();
    c.execute_batch(
        "PRAGMA journal_mode = WAL;
        CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT);
        CREATE TABLE settings (id INTEGER PRIMARY KEY, user_id INTEGER, workdays TEXT, density TEXT, period_scheme TEXT,
          theme TEXT, view_preferences JSON, task_states JSON);
        CREATE TABLE timesheet_codes (id INTEGER PRIMARY KEY, user_id INTEGER, number TEXT, label TEXT, name TEXT,
          color TEXT, real_code_id INTEGER, customer TEXT, code_type TEXT, backing_only BOOLEAN, obsolete BOOLEAN,
          missing_from_catalog_at DATETIME);
        CREATE TABLE activities (id INTEGER PRIMARY KEY, timesheet_code_id INTEGER, code TEXT, label TEXT);
        CREATE TABLE reference_codes (id INTEGER PRIMARY KEY, user_id INTEGER, number TEXT, label TEXT, name TEXT,
          activities JSON, customer TEXT, code_type TEXT, search_blob TEXT);
        CREATE TABLE tasks (id INTEGER PRIMARY KEY, user_id INTEGER, title TEXT, description TEXT, status TEXT,
          priority TEXT, due_date DATE, tags JSON, timesheet_code_id INTEGER, recurrence_rule JSON);
        CREATE TABLE entries (id INTEGER PRIMARY KEY, user_id INTEGER, date DATE, start_minute INTEGER, end_minute INTEGER,
          timesheet_code_id INTEGER, activity TEXT, description TEXT, task_id INTEGER, source TEXT);
        CREATE TABLE absences (id INTEGER PRIMARY KEY, user_id INTEGER, date DATE, reason TEXT);
        CREATE TABLE checklist_marks (id INTEGER PRIMARY KEY, user_id INTEGER, period_start DATE, timesheet_code_id INTEGER,
          activity TEXT, day INTEGER, entered BOOLEAN);
        INSERT INTO users VALUES (1, 'me');
        INSERT INTO settings VALUES (1, 1, '0111100', 'compact', 'weekly', 'dark', '{\"period_mode\":\"enter\"}',
          '[{\"id\":\"a\",\"label\":\"Open\"},{\"id\":\"b\",\"label\":\"Closed\"}]');
        INSERT INTO timesheet_codes VALUES (7, 1, 'N9/7', 'MNT', 'Seven', '#d65151', NULL, 'ACME', 'C', 0, 0, NULL);
        INSERT INTO timesheet_codes VALUES (8, 1, 'N9/7', 'MNT', 'seven-ui', '#51d6d6', 7, NULL, NULL, 0, 0, NULL);
        INSERT INTO activities VALUES (1, 7, '0001', 'Dev');
        INSERT INTO reference_codes VALUES (1, 1, 'N9/7', 'MNT', 'Seven', '[{\"code\":\"0001\",\"label\":\"Dev\"}]', 'ACME', 'C', 'n97seven');
        INSERT INTO tasks VALUES (3, 1, 'Ship it', 'plain text', 'a', 'high', '2027-01-04', '[\"x\"]', 8, NULL);
        INSERT INTO entries VALUES (11, 1, '2026-12-28', 540, 600, 8, 'Dev', 'work', 3, 'timer');
        INSERT INTO entries VALUES (12, 1, '2026-12-30', 600, NULL, 7, 'Dev', NULL, NULL, 'timer');
        INSERT INTO absences VALUES (1, 1, '2026-12-25', 'Christmas');
        INSERT INTO checklist_marks VALUES (1, 1, '2026-12-28', 7, 'Dev', 28, 1);",
    )
    .unwrap();
}

#[test]
fn the_server_database_is_imported_once_from_a_backup_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("server.db");
    server_db(&src);
    let before = std::fs::read(&src).unwrap();

    let mut s = Store::in_memory().unwrap();
    let (summary, backup) = s.import_server_db(&src, dir.path(), "2026-12-31T08:00:00").unwrap();
    assert!(backup.exists());
    assert_eq!(std::fs::read(&src).unwrap(), before, "the original is untouched");
    assert_eq!((summary.codes, summary.entries, summary.tasks, summary.checklist_marks), (2, 2, 1, 1));
    assert!(summary.running_timer);

    let settings = s.settings().unwrap();
    assert_eq!(settings.period_scheme.as_str(), "weekly");
    assert_eq!(settings.pref_str("period_mode"), "enter");
    assert_eq!(settings.task_states[1].label, "Closed");
    assert_eq!(s.code(8).unwrap().number, "N9/7");
    assert_eq!(s.running().unwrap().unwrap().id, 12);
    assert_eq!(s.task(3).unwrap().code_id, Some(8));
    assert_eq!(s.checklist(day("2026-12-28")).unwrap().entered, 1);
    assert!(s.import_server_db(&src, dir.path(), "2026-12-31T08:01:00").is_err(), "only once");
    assert!(s.last_import().unwrap().is_some());
}

/// Run by hand against a copy of a real database: `WALKER_IMPORT_TEST_DB=<copy> cargo test -- --ignored`.
#[test]
#[ignore = "needs WALKER_IMPORT_TEST_DB"]
fn imports_a_real_database_copy() {
    let Ok(path) = std::env::var("WALKER_IMPORT_TEST_DB") else { return };
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::in_memory().unwrap();
    let (summary, _) = s.import_server_db(std::path::Path::new(&path), dir.path(), "2026-12-31T08:00:00").unwrap();
    println!("{summary}");
    for d in ["2026-12-31", "2026-12-10", "2026-11-20"] {
        let list = s.checklist(day(d)).unwrap();
        let minutes: i32 = list.items.iter().map(|i| i.minutes).sum();
        println!("checklist {d} {} {} {minutes}", list.entered, list.total);
    }
}

#[test]
fn entry_days_page_through_the_history_newest_first() {
    let (mut s, _) = store_with_code();
    for d in ["2026-11-02", "2026-11-02", "2026-12-01", "2026-12-15", "2026-12-31"] {
        s.create_entry(
            &NewEntry { date: Some(day(d)), start: 540, end: Some(600), ..Default::default() },
            day("2026-12-31"),
        )
        .unwrap();
    }
    assert_eq!(s.entry_days(day("2026-12-31"), 2).unwrap(), vec![day("2026-12-31"), day("2026-12-15")]);
    assert_eq!(s.entry_days(day("2026-12-14"), 10).unwrap(), vec![day("2026-12-01"), day("2026-11-02")]);
    assert!(s.entry_days(day("2026-11-01"), 10).unwrap().is_empty());
}
