//! Wires the window's callbacks to the store, keeps the models fresh, and offers Undo.

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;
use walker_core::chrono::{Duration, Local, NaiveDate, NaiveDateTime};
use walker_core::store::{ChecklistMark, Entry, EntryPatch, NewEntry, Store, TimerTarget, WorkLocation};
use walker_core::time::{format_clock, format_stopwatch, parse_military_clock};
use walker_core::timer::elapsed_seconds;

use crate::views::{self, minute_of, model, ss};
use crate::{AppWindow, tray};

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// What the code picker is choosing for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickTarget {
    Timer,
    Entry(i64),
    /// The real code behind a virtual code being edited.
    Backing,
    /// Where the entries of a code being deleted go.
    Reassign,
    /// The code of the task being edited.
    TaskCode,
}

/// One step that can be undone.
pub enum Undo {
    Task(walker_core::store::Task),
    Entries { removed: Vec<Entry>, created: Vec<i64>, updated: Vec<Entry> },
    Marks { on: NaiveDate, marks: Vec<ChecklistMark> },
}

pub struct UiState {
    /// `None` follows today; `Some` after jumping to a date.
    history_anchor: Option<NaiveDate>,
    history_days: usize,
    period_on: NaiveDate,
    pub pick_target: PickTarget,
    pub edit_code: Option<i64>,
    pub backing: Option<i64>,
    pub deleting_code: Option<i64>,
    pub reassign: Option<(i64, String)>,
    pub edit_task: Option<i64>,
    pub task_code: Option<i64>,
    pub planner_year: i32,
    break_entry: Option<i64>,
    undo: Option<Undo>,
    toast_serial: u64,
    last_minute: i32,
}

pub struct Ctrl {
    pub store: RefCell<Store>,
    pub ui: slint::Weak<AppWindow>,
    pub state: RefCell<UiState>,
}

type Res<T> = walker_core::store::Result<T>;

impl Ctrl {
    pub fn new(store: Store, ui: &AppWindow) -> Rc<Self> {
        Rc::new(Self {
            store: RefCell::new(store),
            ui: ui.as_weak(),
            state: RefCell::new(UiState {
                history_anchor: None,
                history_days: views::HISTORY_PAGE,
                period_on: now().date(),
                pick_target: PickTarget::Timer,
                edit_code: None,
                backing: None,
                deleting_code: None,
                reassign: None,
                edit_task: None,
                task_code: None,
                planner_year: walker_core::chrono::Datelike::year(&now().date()),
                break_entry: None,
                undo: None,
                toast_serial: 0,
                last_minute: -1,
            }),
        })
    }

    pub fn ui(&self) -> AppWindow {
        self.ui.upgrade().expect("window alive")
    }

    /// Show a message; with `undo`, the toast offers Undo. It hides after a few seconds.
    pub fn toast(self: &Rc<Self>, message: &str, error: bool, undo: Option<Undo>) {
        let ui = self.ui();
        let has_undo = undo.is_some();
        let serial = {
            let mut st = self.state.borrow_mut();
            st.undo = undo;
            st.toast_serial += 1;
            st.toast_serial
        };
        ui.set_toast(ss(message));
        ui.set_toast_error(error);
        ui.set_toast_undo(has_undo);
        let me = Rc::downgrade(self);
        let secs = if has_undo || error { 10 } else { 5 };
        slint::Timer::single_shot(std::time::Duration::from_secs(secs), move || {
            if let Some(me) = me.upgrade()
                && me.state.borrow().toast_serial == serial
            {
                me.dismiss_toast();
            }
        });
    }

    fn dismiss_toast(&self) {
        let ui = self.ui();
        ui.set_toast(ss(""));
        self.state.borrow_mut().undo = None;
    }

    /// Run a store action; show its error, if any, as a toast; refresh everything after.
    pub fn act<T>(self: &Rc<Self>, f: impl FnOnce(&mut Store) -> Res<T>) -> Option<T> {
        let out = f(&mut self.store.borrow_mut());
        match out {
            Ok(v) => {
                self.refresh();
                Some(v)
            }
            Err(e) => {
                self.toast(&e.to_string(), true, None);
                self.refresh();
                None
            }
        }
    }

    pub fn refresh(self: &Rc<Self>) {
        if let Err(e) = self.try_refresh() {
            self.toast(&format!("Could not load data: {e}"), true, None);
        }
    }

    fn try_refresh(&self) -> Res<()> {
        let ui = self.ui();
        let store = self.store.borrow();
        let settings = store.settings()?;
        ui.set_theme_pref(ss(settings.theme.as_str()));
        ui.set_compact(settings.density == "compact");
        let n = now();
        let (anchor, count) = {
            let st = self.state.borrow();
            (st.history_anchor, st.history_days)
        };
        let view = views::activity(&store, anchor.unwrap_or(n.date()), count, n)?;
        ui.set_days(model(view.days));
        ui.set_range_label(ss(view.range_label));
        ui.set_history_has_more(view.has_more);
        ui.set_history_following_today(anchor.is_none());
        ui.set_uncategorized(views::uncategorized_count(&store, n.date())?);
        ui.set_blocks(model(views::switch_blocks(&store, n)?));
        if ui.get_screen() == "period" {
            let enter = settings.pref_str("period_mode") == "enter";
            let rounding = settings.pref_bool("enter_rounding");
            let on = self.state.borrow().period_on;
            let p = views::period(&store, on, enter, rounding, n.date())?;
            ui.set_period_enter(enter);
            ui.set_period_rounding(rounding);
            ui.set_period_label(ss(p.label));
            ui.set_period_days(model(p.days));
            ui.set_period_rows(model(p.rows));
            ui.set_period_total(ss(p.total));
            ui.set_period_uncategorized(ss(p.uncategorized));
            ui.set_period_entered(p.entered);
            ui.set_period_count(p.count);
        }
        crate::screens::refresh(self, &store, &settings, n.date())?;
        self.refresh_timer(&store, n)?;
        self.state.borrow_mut().last_minute = minute_of(n);
        Ok(())
    }

    fn refresh_timer(&self, store: &Store, n: NaiveDateTime) -> Res<()> {
        let ui = self.ui();
        let running = store.running()?;
        ui.set_running(running.is_some());
        match &running {
            Some(e) => {
                let code = e.code_id.map(|c| store.code(c)).transpose()?;
                ui.set_elapsed(ss(format_stopwatch(elapsed_seconds(e.date, e.start, n))));
                ui.set_since(ss(format_clock(e.start)));
                ui.set_timer_has_code(code.is_some());
                ui.set_timer_code_name(ss(code.as_ref().map(|c| c.name.as_str()).unwrap_or("")));
                ui.set_timer_code_number(ss(code.as_ref().map(|c| c.number.as_str()).unwrap_or("")));
                ui.set_timer_color(code.as_ref().map_or(slint::Color::default(), |c| views::color(&c.color)));
                ui.set_timer_activity(ss(e.activity.as_deref().unwrap_or("")));
                ui.set_timer_has_task(e.task_id.is_some());
                ui.set_timer_description(ss(e.description.as_deref().unwrap_or("")));
            }
            None => {
                ui.set_elapsed(ss("0:00:00"));
                ui.set_since(ss(""));
                ui.set_timer_has_code(false);
                ui.set_timer_has_task(false);
                ui.set_timer_activity(ss(""));
            }
        }
        tray::update(running.as_ref().map(|e| {
            let label = ui.get_timer_code_name();
            (
                format_stopwatch(elapsed_seconds(e.date, e.start, n)),
                if label.is_empty() { "Uncategorized".into() } else { label.to_string() },
            )
        }));
        Ok(())
    }

    /// Called every second: the clock, and a full refresh when the minute changes.
    pub fn tick(self: &Rc<Self>) {
        let n = now();
        if minute_of(n) != self.state.borrow().last_minute {
            self.refresh();
        } else if let Ok(store) = self.store.try_borrow() {
            let _ = self.refresh_timer(&store, n);
        }
    }

    pub fn toggle_timer(self: &Rc<Self>) {
        let ui = self.ui();
        let running = self.store.borrow().running().ok().flatten();
        if running.is_some() {
            self.act(|s| s.stop_timer(now()));
        } else {
            let description = ui.get_timer_description().to_string();
            self.act(|s| {
                s.switch_timer(now(), &TimerTarget { description: Some(description), ..Default::default() }, false)
            });
        }
    }

    pub fn open_picker(self: &Rc<Self>, target: PickTarget) {
        self.state.borrow_mut().pick_target = target;
        let ui = self.ui();
        ui.set_pick_query(ss(""));
        self.search(String::new());
        ui.set_dialog(ss("picker"));
    }

    fn search(self: &Rc<Self>, query: String) {
        let target = self.state.borrow().pick_target;
        let first = match target {
            PickTarget::Timer => self.store.borrow().running().ok().flatten().and_then(|e| e.code_id),
            PickTarget::Entry(id) => self.store.borrow().entry(id).ok().and_then(|e| e.code_id),
            _ => None,
        };
        let rows = views::pick_rows(&self.store.borrow(), &query, now(), first, target == PickTarget::Backing);
        match rows {
            Ok(rows) => {
                let ui = self.ui();
                let start = rows.iter().position(|r| !r.header).unwrap_or(0);
                ui.set_pick_rows(model(rows));
                ui.set_pick_selected(start as i32);
            }
            Err(e) => self.toast(&e.to_string(), true, None),
        }
    }

    /// The dialog a picker opened from returns to, if any.
    pub fn picker_parent(&self) -> &'static str {
        match self.state.borrow().pick_target {
            PickTarget::Backing => "code-editor",
            PickTarget::Reassign => "blocking",
            PickTarget::TaskCode => "task-editor",
            _ => "",
        }
    }

    fn picked(self: &Rc<Self>, code: i64, activity: String) {
        let target = self.state.borrow().pick_target;
        self.ui().set_dialog(ss(self.picker_parent()));
        let activity = (!activity.is_empty()).then_some(activity);
        match target {
            PickTarget::Timer => {
                let running = self.store.borrow().running().ok().flatten();
                match running {
                    Some(r) => {
                        self.act(|s| {
                            s.edit_running(&TimerTarget {
                                code_id: Some(code),
                                activity,
                                description: r.description.clone(),
                                task_id: None,
                            })
                        });
                    }
                    None => {
                        let description = self.ui().get_timer_description().to_string();
                        self.act(|s| {
                            s.switch_timer(
                                now(),
                                &TimerTarget {
                                    code_id: Some(code),
                                    activity,
                                    description: Some(description),
                                    task_id: None,
                                },
                                false,
                            )
                        });
                    }
                }
            }
            PickTarget::Entry(id) => {
                self.act(|s| {
                    s.patch_entry(
                        id,
                        &EntryPatch { code_id: Some(Some(code)), activity: Some(activity), ..Default::default() },
                    )
                });
            }
            PickTarget::Backing => self.set_backing(code),
            PickTarget::Reassign => self.set_reassign(code, activity),
            PickTarget::TaskCode => self.set_task_code(Some(code)),
        }
    }

    fn picked_reference(self: &Rc<Self>, number: String) {
        if self.state.borrow().pick_target == PickTarget::Backing {
            if let Some(id) = self.act(|s| s.add_from_reference(&number, true)) {
                self.ui().set_dialog(ss("code-editor"));
                self.set_backing(id);
            }
            return;
        }
        if self.act(|s| s.add_from_reference(&number, false)).is_some() {
            let ui = self.ui();
            ui.set_pick_query(ss(&number));
            self.search(number.clone());
            self.toast(&format!("Code {number} added to your codes — now pick its activity."), false, None);
        }
    }

    fn entry_time(self: &Rc<Self>, id: i64, text: &str, end: bool) {
        let Some(minute) = parse_military_clock(text) else {
            self.refresh();
            return;
        };
        let patch = if end {
            EntryPatch { end: Some(Some(minute)), ..Default::default() }
        } else {
            EntryPatch { start: Some(minute), ..Default::default() }
        };
        self.act(|s| s.patch_entry(id, &patch));
    }

    fn delete_entry(self: &Rc<Self>, id: i64) {
        if let Some(e) = self.act(|s| s.delete_entry(id)) {
            let what =
                format!("Entry {}–{} deleted.", format_clock(e.start), e.end.map(format_clock).unwrap_or_default());
            self.toast(&what, false, Some(Undo::Entries { removed: vec![e], created: vec![], updated: vec![] }));
        }
    }

    fn discard_timer(self: &Rc<Self>) {
        let Some(r) = self.store.borrow().running().ok().flatten() else { return };
        if let Some(e) = self.act(|s| s.delete_entry(r.id)) {
            let since = format_clock(e.start);
            self.toast(
                &format!("Timer since {since} discarded."),
                false,
                Some(Undo::Entries { removed: vec![e], created: vec![], updated: vec![] }),
            );
        }
    }

    fn merge_prev(self: &Rc<Self>, id: i64) {
        let store = self.store.borrow();
        let Ok(e) = store.entry(id) else { return };
        let Ok(day) = store.entries_between(e.date, e.date) else { return };
        let prev = day.iter().filter(|x| (x.start, x.id) < (e.start, e.id)).max_by_key(|x| (x.start, x.id)).cloned();
        drop(store);
        let Some(prev) = prev else { return };
        if let Some(survivor) = self.act(|s| s.merge_entries(prev.id, e.id)) {
            let (kept, gone) = if survivor.id == prev.id { (prev, e) } else { (e, prev) };
            self.toast(
                "Entries merged.",
                false,
                Some(Undo::Entries { removed: vec![gone], created: vec![], updated: vec![kept] }),
            );
        }
    }

    fn resume(self: &Rc<Self>, id: i64) {
        let Ok(e) = self.store.borrow().entry(id) else { return };
        self.act(|s| {
            s.switch_timer(
                now(),
                &TimerTarget {
                    code_id: e.code_id,
                    activity: e.activity.clone(),
                    description: e.description.clone(),
                    task_id: e.task_id,
                },
                true,
            )
        });
    }

    fn open_break(self: &Rc<Self>, id: i64) {
        let Ok(e) = self.store.borrow().entry(id) else { return };
        let n = now();
        let upper = e.end.unwrap_or_else(|| if e.date == n.date() { minute_of(n) } else { e.start });
        // A sensible default: half an hour in the middle of a finished entry, the last half hour of
        // a running one (analysis C18).
        let (from, to) = if e.is_running() {
            ((upper - 30).max(e.start), upper)
        } else {
            let mid = (e.start + upper) / 2;
            ((mid - 15).max(e.start), (mid + 15).min(upper))
        };
        let ui = self.ui();
        ui.set_break_from(ss(format_clock(from)));
        ui.set_break_to(ss(format_clock(to)));
        ui.set_break_hint(ss(format!(
            "The entry runs {} – {}. The break is left untracked; the time around it stays on the same code.",
            format_clock(e.start),
            if e.is_running() { "now".into() } else { format_clock(upper) }
        )));
        self.state.borrow_mut().break_entry = Some(id);
        ui.set_dialog(ss("break"));
    }

    fn confirm_break(self: &Rc<Self>) {
        let ui = self.ui();
        let Some(id) = self.state.borrow().break_entry else { return };
        let (Some(from), Some(to)) =
            (parse_military_clock(&ui.get_break_from()), parse_military_clock(&ui.get_break_to()))
        else {
            self.toast("Type both times as HHMM, e.g. 1230.", true, None);
            return;
        };
        let Ok(before) = self.store.borrow().entry(id) else { return };
        if let Some(created) = self.act(|s| s.insert_break(id, from, to, now(), None)) {
            ui.set_dialog(ss(""));
            let undo = if self.store.borrow().entry(id).is_ok() {
                Undo::Entries { removed: vec![], created, updated: vec![before] }
            } else {
                Undo::Entries { removed: vec![before], created, updated: vec![] }
            };
            self.toast(&format!("Break {} – {} inserted.", format_clock(from), format_clock(to)), false, Some(undo));
        }
    }

    fn add_entry(self: &Rc<Self>, date: &str) {
        let Ok(day) = NaiveDate::parse_from_str(date, "%Y-%m-%d") else { return };
        let last_end = self
            .store
            .borrow()
            .entries_between(day, day)
            .ok()
            .and_then(|l| l.iter().filter_map(|e| e.end).max())
            .unwrap_or(9 * 60);
        let start = last_end.min(1439 - 30);
        self.act(|s| {
            s.create_entry(
                &NewEntry { date: Some(day), start, end: Some(start + 30), ..Default::default() },
                now().date(),
            )
        });
    }

    fn toggle_location(self: &Rc<Self>, date: &str) {
        let Ok(day) = NaiveDate::parse_from_str(date, "%Y-%m-%d") else { return };
        self.act(|s| {
            let settings = s.settings()?;
            let explicit = s.work_locations(day, day)?.into_iter().collect();
            let current = views::location_of(day, &settings, &explicit);
            let next = if current == Some(WorkLocation::Home) { WorkLocation::Office } else { WorkLocation::Home };
            let rhythm = views::location_of(day, &settings, &std::collections::HashMap::new());
            s.set_work_location(day, if rhythm == Some(next) { None } else { Some(next) })
        });
    }

    fn undo(self: &Rc<Self>) {
        let undo = self.state.borrow_mut().undo.take();
        self.dismiss_toast();
        let done = match undo {
            Some(Undo::Entries { removed, created, updated }) => {
                self.act(|s| s.restore_entries(&removed, &created, &updated)).is_some()
            }
            Some(Undo::Marks { on, marks }) => self.act(|s| s.restore_marks(on, &marks)).is_some(),
            Some(Undo::Task(t)) => self.act(|s| s.restore_task(&t)).is_some(),
            None => false,
        };
        if done {
            self.toast("Undone.", false, None);
        }
    }

    fn shift_period(self: &Rc<Self>, direction: i64) {
        let scheme = self.store.borrow().settings().map(|s| s.period_scheme).unwrap_or_default();
        let on = self.state.borrow().period_on;
        let (start, end) = walker_core::period::period_bounds(scheme, on);
        self.state.borrow_mut().period_on =
            if direction < 0 { start - Duration::days(1) } else { end + Duration::days(1) };
        self.refresh();
    }

    fn navigate(self: &Rc<Self>, screen: &str) {
        let ui = self.ui();
        ui.set_screen(ss(screen));
        self.refresh();
    }

    /// Connect every UI callback.
    pub fn wire(self: &Rc<Self>) {
        let ui = self.ui();
        macro_rules! on {
            ($setter:ident, |$me:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                ui.$setter(move |$($arg),*| {
                    if let Some($me) = weak.upgrade() {
                        $body;
                    }
                });
            }};
        }
        on!(on_navigate, |me, s| me.navigate(&s));
        on!(on_toggle_timer, |me| me.toggle_timer());
        on!(on_complete_timer, |me| {
            me.act(|s| s.complete_timer(now()));
        });
        on!(on_discard_timer, |me| me.discard_timer());
        on!(on_timer_description_committed, |me, t| {
            let running = me.store.borrow().running().ok().flatten();
            if let Some(r) = running
                && r.description.as_deref().unwrap_or("") != t.trim()
            {
                me.act(|s| {
                    s.edit_running(&TimerTarget {
                        code_id: r.code_id,
                        activity: r.activity.clone(),
                        description: Some(t.to_string()),
                        task_id: None,
                    })
                });
            }
        });
        on!(on_timer_start_edited, |me, t| {
            let running = me.store.borrow().running().ok().flatten();
            if let (Some(r), Some(m)) = (running, parse_military_clock(&t)) {
                let n = now();
                if r.date == n.date() && m > minute_of(n) {
                    me.toast("The Timer cannot start in the future.", true, None);
                    me.refresh();
                } else {
                    me.act(|s| s.patch_entry(r.id, &EntryPatch { start: Some(m), ..Default::default() }));
                }
            }
        });
        on!(on_open_timer_picker, |me| me.open_picker(PickTarget::Timer));
        on!(on_switch_to, |me, code, activity| {
            me.act(|s| {
                s.switch_timer(
                    now(),
                    &TimerTarget {
                        code_id: Some(i64::from(code)),
                        activity: Some(activity.to_string()),
                        description: None,
                        task_id: None,
                    },
                    true,
                )
            });
        });
        on!(on_history_load_more, |me| {
            me.state.borrow_mut().history_days += views::HISTORY_PAGE;
            me.refresh();
        });
        on!(on_history_go_to_date, |me, text| {
            match NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d") {
                Ok(day) => {
                    {
                        let mut st = me.state.borrow_mut();
                        st.history_anchor = (day < now().date()).then_some(day);
                        st.history_days = views::HISTORY_PAGE;
                    }
                    me.ui().set_history_jump_date(ss(""));
                    me.refresh();
                }
                Err(_) => me.toast("Type the date as YYYY-MM-DD, e.g. 2026-11-02.", true, None),
            }
        });
        on!(on_history_go_today, |me| {
            {
                let mut st = me.state.borrow_mut();
                st.history_anchor = None;
                st.history_days = views::HISTORY_PAGE;
            }
            me.refresh();
        });
        on!(on_add_entry, |me, d| me.add_entry(&d));
        on!(on_toggle_location, |me, d| me.toggle_location(&d));
        on!(on_entry_start_edited, |me, id, t| me.entry_time(i64::from(id), &t, false));
        on!(on_entry_end_edited, |me, id, t| me.entry_time(i64::from(id), &t, true));
        on!(on_entry_description_edited, |me, id, t| {
            me.act(|s| {
                s.patch_entry(
                    i64::from(id),
                    &EntryPatch { description: Some(Some(t.to_string())), ..Default::default() },
                )
            });
        });
        on!(on_entry_pick_code, |me, id| me.open_picker(PickTarget::Entry(i64::from(id))));
        on!(on_entry_delete, |me, id| me.delete_entry(i64::from(id)));
        on!(on_entry_merge_prev, |me, id| me.merge_prev(i64::from(id)));
        on!(on_entry_resume, |me, id| me.resume(i64::from(id)));
        on!(on_entry_open_break, |me, id| me.open_break(i64::from(id)));
        on!(on_pick_search, |me, q| me.search(q.to_string()));
        on!(on_picked, |me, code, activity| me.picked(i64::from(code), activity.to_string()));
        on!(on_picked_reference, |me, n| me.picked_reference(n.to_string()));
        on!(on_confirm_break, |me| me.confirm_break());
        on!(on_close_dialog, |me| {
            let ui = me.ui();
            let back = if ui.get_dialog() == "picker" { me.picker_parent() } else { "" };
            ui.set_dialog(ss(back));
        });
        on!(on_open_help, |me| {
            if let Err(e) = std::process::Command::new("explorer").arg("https://davidp57.github.io/walker/").spawn() {
                me.toast(&format!("Could not open the documentation: {e}"), true, None);
            }
        });
        crate::screens::wire(self);
        on!(on_undo, |me| me.undo());
        on!(on_period_prev, |me| me.shift_period(-1));
        on!(on_period_next, |me| me.shift_period(1));
        on!(on_period_current, |me| {
            me.state.borrow_mut().period_on = now().date();
            me.refresh();
        });
        on!(on_period_set_mode, |me, enter| {
            me.act(|s| {
                s.set_view_preferences(&serde_json::json!({ "period_mode": if enter { "enter" } else { "review" } }))
            });
        });
        on!(on_period_set_rounding, |me, r| {
            me.act(|s| s.set_view_preferences(&serde_json::json!({ "enter_rounding": r })));
        });
        on!(on_period_toggle_cell, |me, code, activity, date, entered| {
            if let Ok(day) = NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
                let on = me.state.borrow().period_on;
                use walker_core::chrono::Datelike;
                me.act(|s| s.set_mark(on, i64::from(code), &activity, day.day(), entered));
            }
        });
        on!(on_period_reset_confirmed, |me| {
            me.ui().set_dialog(ss(""));
            let on = me.state.borrow().period_on;
            if let Some(marks) = me.act(|s| s.reset_checklist(on)) {
                let n = marks.len();
                me.toast(&format!("{n} ticks cleared."), false, Some(Undo::Marks { on, marks }));
            }
        });
        on!(on_copy_text, |me, text| {
            match arboard::Clipboard::new().and_then(|mut c| c.set_text(text.to_string())) {
                Ok(()) => me.toast(&format!("Copied {text}"), false, None),
                Err(e) => me.toast(&format!("Could not copy: {e}"), true, None),
            }
        });
        on!(on_dismiss_toast, |me| me.dismiss_toast());
    }
}
