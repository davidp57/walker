//! The Code catalog, Tasks and Settings screens (driven through Slint globals).

use std::collections::HashMap;
use std::rc::Rc;

use slint::ComponentHandle;
use walker_core::chrono::NaiveDate;
use walker_core::palette::PALETTE;
use walker_core::period::PeriodScheme;
use walker_core::recurrence::{Anchor, Rule};
use walker_core::search::normalize_for_search;
use walker_core::states;
use walker_core::store::{
    Activity, CodeInput, Priority, Settings, Store, TaskInput, Theme as ThemePref, TimerTarget, VirtualCodeInput,
    parse_catalog_csv,
};
use walker_core::time::format_duration;

use crate::controller::{Ctrl, PickTarget, Undo, now};
use crate::views::{color, model, ss};
use crate::{
    AbsenceItem, BoardColumn, CatalogApi, CodeItem, PlanDay, PlanMonth, PlannerApi, SettingsApi, StateItem, TaskItem,
    TasksApi,
};

type Res<T> = walker_core::store::Result<T>;

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// "Today", "Tomorrow", "in 3d", "2d overdue" (reference: `frontend/src/lib/dueDate.ts`).
pub fn describe_due(due: NaiveDate, today: NaiveDate) -> (String, bool, bool) {
    let diff = (due - today).num_days();
    let label = match diff {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        -1 => "Yesterday".to_owned(),
        d if d > 0 => format!("in {d}d"),
        d => format!("{}d overdue", -d),
    };
    (label, diff < 0, diff == 0)
}

/// Parse "0001 Bug fixing" lines into Activities (a line without a leading code is a label only).
pub fn parse_activities(text: &str) -> Vec<Activity> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match l.split_once(char::is_whitespace) {
            Some((code, label)) if code.chars().any(|c| c.is_ascii_digit()) => {
                Activity { code: code.to_owned(), label: label.trim().to_owned() }
            }
            _ => Activity { code: String::new(), label: l.to_owned() },
        })
        .collect()
}

fn rule_to_editor(rule: &Option<Rule>) -> (i32, String) {
    match rule {
        None => (0, String::new()),
        Some(Rule::EveryNDays { n }) => (1, n.to_string()),
        Some(Rule::Weekly { weekdays }) => {
            (2, weekdays.iter().filter_map(|d| WEEKDAYS.get(*d as usize).copied()).collect::<Vec<_>>().join(", "))
        }
        Some(Rule::Monthly { day }) => (3, day.to_string()),
        Some(Rule::PeriodRelative { anchor: Anchor::Start, offset_days }) => (4, offset_days.to_string()),
        Some(Rule::PeriodRelative { anchor: Anchor::End, offset_days }) => (5, (-offset_days).to_string()),
    }
}

fn editor_to_rule(kind: i32, value: &str) -> Result<Option<Rule>, String> {
    let int = || value.trim().parse::<i32>().map_err(|_| format!("'{value}' is not a whole number."));
    let rule = match kind {
        0 => return Ok(None),
        1 => Rule::EveryNDays { n: int()?.max(0) as u32 },
        2 => {
            let mut days = Vec::new();
            for part in value.split([',', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
                let lower = part.to_lowercase();
                let d = WEEKDAYS
                    .iter()
                    .position(|w| lower.starts_with(&w.to_lowercase()))
                    .ok_or_else(|| format!("Unknown weekday '{part}' (use Mon, Tue…)."))?;
                days.push(d as u32);
            }
            days.sort_unstable();
            days.dedup();
            Rule::Weekly { weekdays: days }
        }
        3 => Rule::Monthly { day: int()?.max(0) as u32 },
        4 => Rule::PeriodRelative { anchor: Anchor::Start, offset_days: int()? },
        _ => Rule::PeriodRelative { anchor: Anchor::End, offset_days: -int()? },
    };
    rule.validate()?;
    Ok(Some(rule))
}

/// Refresh the screen on display.
pub fn refresh(ctrl: &Ctrl, store: &Store, settings: &Settings, today: NaiveDate) -> Res<()> {
    let ui = ctrl.ui();
    match ui.get_screen().as_str() {
        "codes" => refresh_catalog(&ui, store),
        "tasks" => refresh_tasks(&ui, store, settings, today),
        "settings" => refresh_settings(&ui, store, settings),
        "planner" => refresh_planner(&ui, store, settings, ctrl.state.borrow().planner_year, today),
        _ => Ok(()),
    }
}

fn refresh_catalog(ui: &crate::AppWindow, store: &Store) -> Res<()> {
    let api = ui.global::<CatalogApi>();
    let q = normalize_for_search(&api.get_filter());
    let show_retired = api.get_show_retired();
    let codes = store.codes()?;
    let minutes = store.code_minutes()?;
    let by_id: HashMap<i64, &walker_core::store::Code> = codes.iter().map(|c| (c.id, c)).collect();
    let items: Vec<CodeItem> = codes
        .iter()
        .filter(|c| !c.backing_only && (show_retired || !c.obsolete))
        .filter(|c| {
            q.is_empty()
                || normalize_for_search(&format!(
                    "{} {} {} {}",
                    c.number,
                    c.name,
                    c.label,
                    c.activities.iter().map(|a| a.label.as_str()).collect::<Vec<_>>().join(" ")
                ))
                .contains(&q)
        })
        .map(|c| CodeItem {
            id: c.id as i32,
            name: ss(&c.name),
            number: ss(&c.number),
            label: ss(&c.label),
            customer: ss(c.customer.as_deref().unwrap_or("")),
            r#type: ss(c.code_type.as_deref().unwrap_or("")),
            color: color(&c.color),
            activities: ss(c.activities.iter().map(|a| a.label.as_str()).collect::<Vec<_>>().join(" · ")),
            activity_count: c.activities.len() as i32,
            r#virtual: c.is_virtual(),
            backing: ss(c.real_code_id.and_then(|r| by_id.get(&r)).map(|r| r.name.as_str()).unwrap_or("")),
            obsolete: c.obsolete,
            missing: c.missing_from_catalog,
            total: ss(minutes.get(&c.id).map(|m| format_duration(*m as i32)).unwrap_or_default()),
        })
        .collect();
    let visible = codes.iter().filter(|c| !c.backing_only && !c.obsolete).count();
    api.set_summary(ss(format!("{visible} codes · {} in the reference catalog", store.reference_count()?)));
    api.set_codes(model(items));
    api.set_palette(model(PALETTE.iter().map(|p| color(p)).collect()));
    Ok(())
}

fn task_item(
    t: &walker_core::store::Task,
    settings: &Settings,
    codes: &HashMap<i64, walker_core::store::Code>,
    today: NaiveDate,
) -> TaskItem {
    let index = settings.task_states.iter().position(|s| s.id == t.status).unwrap_or(0);
    let done = t.status == states::terminal_id(&settings.task_states);
    let (due_label, overdue, due_today) = match t.due_date {
        Some(d) => describe_due(d, today),
        None => (String::new(), false, false),
    };
    let code = t.code_id.and_then(|c| codes.get(&c));
    TaskItem {
        id: t.id as i32,
        title: ss(&t.title),
        description: ss(t.description.as_deref().unwrap_or("")),
        status: ss(&t.status),
        status_label: ss(settings.task_states.get(index).map(|s| s.label.as_str()).unwrap_or("")),
        status_index: index as i32,
        priority: ss(t.priority.map(Priority::as_str).unwrap_or("")),
        due: ss(t.due_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()),
        due_label: ss(due_label),
        overdue: overdue && !done,
        due_today: due_today && !done,
        tags: ss(t.tags.join(", ")),
        code_name: ss(code.map(|c| c.name.as_str()).unwrap_or("")),
        code_color: code.map_or(slint::Color::default(), |c| color(&c.color)),
        has_code: code.is_some(),
        recurrence: ss(t.recurrence.as_ref().map(Rule::describe).unwrap_or_default()),
        done,
    }
}

fn refresh_tasks(ui: &crate::AppWindow, store: &Store, settings: &Settings, today: NaiveDate) -> Res<()> {
    let api = ui.global::<TasksApi>();
    let codes: HashMap<i64, walker_core::store::Code> = store.codes()?.into_iter().map(|c| (c.id, c)).collect();
    let mut tasks = store.tasks()?;
    tasks.sort_by(|a, b| {
        (a.due_date.is_none(), a.due_date, a.title.to_lowercase()).cmp(&(
            b.due_date.is_none(),
            b.due_date,
            b.title.to_lowercase(),
        ))
    });
    let items: Vec<TaskItem> = tasks.iter().map(|t| task_item(t, settings, &codes, today)).collect();
    api.set_board(settings.pref_str("task_view") == "board");
    api.set_hide_done(settings.pref_bool("task_hide_done"));
    api.set_done_collapsed(settings.pref_bool("done_collapsed"));
    let hide = api.get_hide_done();
    api.set_tasks(model(items.iter().filter(|t| !(hide && t.done)).cloned().collect()));
    let last = settings.task_states.len() - 1;
    api.set_columns(model(
        settings
            .task_states
            .iter()
            .enumerate()
            .map(|(i, s)| BoardColumn {
                id: ss(&s.id),
                label: ss(s.label.to_uppercase()),
                terminal: i == last,
                tasks: model(items.iter().filter(|t| t.status_index as usize == i).cloned().collect()),
            })
            .collect(),
    ));
    api.set_state_labels(model(settings.task_states.iter().map(|s| ss(&s.label)).collect()));
    Ok(())
}

fn refresh_settings(ui: &crate::AppWindow, store: &Store, settings: &Settings) -> Res<()> {
    let api = ui.global::<SettingsApi>();
    api.set_workdays(model(settings.workdays.to_vec()));
    api.set_home_days(model(settings.home_weekdays.to_vec()));
    api.set_scheme(match settings.period_scheme {
        PeriodScheme::Weekly => 0,
        PeriodScheme::SemiMonthly => 1,
        PeriodScheme::Monthly => 2,
    });
    api.set_theme(match settings.theme {
        ThemePref::System => 0,
        ThemePref::Dark => 1,
        ThemePref::Light => 2,
    });
    api.set_density(i32::from(settings.density == "compact"));
    api.set_likely_count(settings.pref_u32("likely_count") as i32);
    api.set_switch_count(settings.pref_u32("switch_count") as i32);
    api.set_api_enabled(settings.http_api_enabled);
    api.set_api_port(ss(settings.http_api_port.to_string()));
    api.set_start_with_windows(settings.start_with_windows);
    api.set_home_quota(ss(settings.home_quota.map(|q| q.to_string()).unwrap_or_default()));
    let tasks = store.tasks()?;
    api.set_states(model(
        settings
            .task_states
            .iter()
            .map(|s| StateItem {
                id: ss(&s.id),
                label: ss(&s.label),
                count: tasks.iter().filter(|t| t.status == s.id).count() as i32,
            })
            .collect(),
    ));
    api.set_absences(model(
        settings
            .absences
            .iter()
            .rev()
            .take(60)
            .map(|(d, r)| AbsenceItem {
                date: ss(d.format("%Y-%m-%d").to_string()),
                label: ss(d.format("%a %d %b %Y").to_string()),
                reason: ss(r),
            })
            .collect(),
    ));
    let dir = crate::data::data_dir();
    let import = store
        .last_import()?
        .map(|(at, source, backup, summary)| format!("\nImported {at} from {source}: {summary}.\nBackup: {backup}"))
        .unwrap_or_default();
    api.set_data_info(ss(format!("Database: {}{import}", dir.join("walker.db").display())));
    Ok(())
}

fn planner_input<'a>(
    settings: &Settings,
    absences: &'a [NaiveDate],
    explicit: &'a std::collections::BTreeMap<NaiveDate, walker_core::store::WorkLocation>,
) -> walker_core::planner::PlannerInput<'a> {
    walker_core::planner::PlannerInput {
        workdays: settings.workdays,
        home_weekdays: settings.home_weekdays,
        absences,
        explicit,
        allowance: settings.home_quota,
    }
}

fn refresh_planner(ui: &crate::AppWindow, store: &Store, settings: &Settings, year: i32, today: NaiveDate) -> Res<()> {
    use walker_core::chrono::Datelike;
    use walker_core::planner::DayKind;
    let api = ui.global::<PlannerApi>();
    let start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(today);
    let end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(today);
    let explicit = store.work_locations(start, end)?;
    let absences = settings.absence_dates();
    let (days, balance) = walker_core::planner::year(year, today, &planner_input(settings, &absences, &explicit));
    let months = (1..=12)
        .map(|m| {
            let in_month: Vec<_> = days.iter().filter(|d| d.date.month() == m).collect();
            let first = in_month[0].date;
            PlanMonth {
                name: ss(first.format("%B").to_string()),
                offset: first.weekday().num_days_from_monday() as i32,
                home: in_month.iter().filter(|d| d.kind == DayKind::Home).count() as i32,
                days: model(
                    in_month
                        .iter()
                        .map(|d| PlanDay {
                            date: ss(d.date.format("%Y-%m-%d").to_string()),
                            num: ss(d.date.day().to_string()),
                            kind: match d.kind {
                                DayKind::Off => 0,
                                DayKind::Absence => 1,
                                DayKind::Office => 2,
                                DayKind::Home => 3,
                            },
                            past: d.past,
                            today: d.date == today,
                            explicit: d.explicit,
                        })
                        .collect(),
                ),
            }
        })
        .collect();
    api.set_year(year);
    api.set_months(model(months));
    api.set_realised(balance.realised as i32);
    api.set_planned(balance.planned as i32);
    api.set_has_allowance(balance.allowance.is_some());
    api.set_allowance(balance.allowance.unwrap_or(0) as i32);
    api.set_remaining(balance.remaining().unwrap_or(0) as i32);
    Ok(())
}

/// Register or remove Walker in the current user's Run key.
fn set_autostart(on: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut cmd = std::process::Command::new("reg");
    if on {
        let exe = std::env::current_exe()?;
        cmd.args(["add", key, "/v", "Walker", "/t", "REG_SZ", "/f", "/d", &format!("\"{}\" --hidden", exe.display())]);
    } else {
        cmd.args(["delete", key, "/v", "Walker", "/f"]);
    }
    let status = cmd.creation_flags(0x0800_0000).status()?;
    if status.success() || !on { Ok(()) } else { Err(std::io::Error::other("reg.exe failed")) }
}

impl Ctrl {
    pub fn set_backing(self: &Rc<Self>, code: i64) {
        self.state.borrow_mut().backing = Some(code);
        let name = self.store.borrow().code(code).map(|c| format!("{} · {}", c.name, c.number)).unwrap_or_default();
        self.ui().global::<CatalogApi>().set_ed_backing(ss(name));
    }

    pub fn set_reassign(self: &Rc<Self>, code: i64, activity: Option<String>) {
        let Some(activity) = activity else {
            self.toast("Pick a line with an activity: entries need one.", true, None);
            return;
        };
        let name = self.store.borrow().code(code).map(|c| c.name).unwrap_or_default();
        self.ui().global::<CatalogApi>().set_reassign_target(ss(format!("{name} · {activity}")));
        self.state.borrow_mut().reassign = Some((code, activity));
    }

    pub fn set_task_code(self: &Rc<Self>, code: Option<i64>) {
        self.state.borrow_mut().task_code = code;
        let name = code.and_then(|c| self.store.borrow().code(c).ok()).map(|c| c.name).unwrap_or_default();
        self.ui().global::<TasksApi>().set_ed_code(ss(name));
    }

    fn open_code_editor(self: &Rc<Self>, id: Option<i64>, is_virtual: bool) {
        let ui = self.ui();
        let api = ui.global::<CatalogApi>();
        let code = id.and_then(|i| self.store.borrow().code(i).ok());
        let is_virtual = code.as_ref().map_or(is_virtual, |c| c.is_virtual());
        {
            let mut st = self.state.borrow_mut();
            st.edit_code = id;
            st.backing = code.as_ref().and_then(|c| c.real_code_id);
        }
        api.set_ed_virtual(is_virtual);
        api.set_ed_id(id.unwrap_or(0) as i32);
        api.set_ed_number(ss(code.as_ref().map(|c| c.number.as_str()).unwrap_or("")));
        api.set_ed_label(ss(code.as_ref().map(|c| c.label.as_str()).unwrap_or("")));
        api.set_ed_name(ss(code.as_ref().map(|c| c.name.as_str()).unwrap_or("")));
        let color_index = code.as_ref().and_then(|c| PALETTE.iter().position(|p| *p == c.color.to_lowercase()));
        api.set_ed_color(color_index.map_or(-1, |i| i as i32));
        api.set_ed_activities(ss(code
            .as_ref()
            .map(|c| {
                c.activities
                    .iter()
                    .map(|a| format!("{} {}", a.code, a.label).trim().to_owned())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()));
        api.set_ed_backing(ss(""));
        if let Some(b) = code.as_ref().and_then(|c| c.real_code_id) {
            self.set_backing(b);
        }
        self.ui().set_dialog(ss("code-editor"));
    }

    fn save_code(self: &Rc<Self>) {
        let ui = self.ui();
        let api = ui.global::<CatalogApi>();
        let color = usize::try_from(api.get_ed_color()).ok().and_then(|i| PALETTE.get(i)).map(|c| (*c).to_owned());
        let id = self.state.borrow().edit_code;
        let ok = if api.get_ed_virtual() {
            let Some(real) = self.state.borrow().backing else {
                self.toast("Pick the real code first.", true, None);
                return;
            };
            let input = VirtualCodeInput { real_code_id: real, name: api.get_ed_name().to_string(), color };
            match id {
                Some(i) => self.act(|s| s.update_virtual_code(i, &input)).is_some(),
                None => self.act(|s| s.create_virtual_code(&input)).is_some(),
            }
        } else {
            let input = CodeInput {
                number: api.get_ed_number().to_string(),
                label: api.get_ed_label().to_string(),
                name: api.get_ed_name().to_string(),
                color,
                customer: None,
                code_type: None,
                activities: parse_activities(&api.get_ed_activities()),
            };
            match id {
                Some(i) => self.act(|s| s.update_code(i, &input)).is_some(),
                None => self.act(|s| s.create_code(&input, false)).is_some(),
            }
        };
        if ok {
            self.ui().set_dialog(ss(""));
            self.toast("Code saved.", false, None);
        }
    }

    fn delete_code(self: &Rc<Self>, id: i64) {
        let blocking = self.store.borrow().blocking_entries(id);
        match blocking {
            Ok(b) if b.total > 0 => {
                self.state.borrow_mut().deleting_code = Some(id);
                self.state.borrow_mut().reassign = None;
                let ui = self.ui();
                let api = ui.global::<CatalogApi>();
                api.set_reassign_target(ss(""));
                api.set_blocking_text(ss(format!(
                    "{} entries ({}) between {} and {} are on this code. Move them to another code, or delete them with the code.",
                    b.total,
                    format_duration(b.minutes as i32),
                    b.first_date.map(|d| d.to_string()).unwrap_or_default(),
                    b.last_date.map(|d| d.to_string()).unwrap_or_default()
                )));
                self.ui().set_dialog(ss("blocking"));
            }
            Ok(_) => {
                if self.act(|s| s.delete_code(id)).is_some() {
                    self.toast("Code deleted.", false, None);
                }
            }
            Err(e) => self.toast(&e.to_string(), true, None),
        }
    }

    fn resolve_blocking(self: &Rc<Self>, delete_entries: bool) {
        let Some(id) = self.state.borrow().deleting_code else { return };
        let target = self.state.borrow().reassign.clone();
        let done = if delete_entries {
            let removed = self
                .store
                .borrow()
                .all_entries()
                .map(|l| l.into_iter().filter(|e| e.code_id == Some(id)).collect::<Vec<_>>());
            let Ok(removed) = removed else { return };
            self.act(|s| {
                for e in &removed {
                    s.delete_entry(e.id)?;
                }
                s.delete_code(id)
            })
            .is_some()
        } else if let Some((to, activity)) = target {
            self.act(|s| {
                s.reassign_entries(id, to, &activity)?;
                s.delete_code(id)
            })
            .is_some()
        } else {
            false
        };
        if done {
            self.ui().set_dialog(ss(""));
            self.toast("Code deleted.", false, None);
        }
    }

    fn run_import(self: &Rc<Self>) {
        let ui = self.ui();
        let api = ui.global::<CatalogApi>();
        let path = api.get_import_path().to_string();
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) => {
                api.set_import_result(ss(format!("Cannot read {path}: {e}")));
                return;
            }
        };
        let parsed = match parse_catalog_csv(&text) {
            Ok(p) => p,
            Err(e) => {
                api.set_import_result(ss(e.to_string()));
                return;
            }
        };
        let complete = api.get_import_complete();
        let stamp = now().format("%Y-%m-%dT%H:%M:%S").to_string();
        if let Some(out) = self.act(|s| s.import_reference(&parsed, complete, &stamp)) {
            let mut msg = format!("{} codes added, {} refreshed, {} removed.", out.created, out.updated, out.removed);
            if !out.orphaned.is_empty() {
                let names: Vec<String> = out.orphaned.iter().map(|(_, n, name)| format!("{name} ({n})")).collect();
                msg.push_str(&format!(
                    " {} of your codes are not in this catalog any more: {}. Retire or repoint them if their charge line has closed.",
                    names.len(),
                    names.join(", ")
                ));
            }
            api.set_import_result(ss(msg));
        }
    }

    fn open_task_editor(self: &Rc<Self>, id: Option<i64>) {
        let ui = self.ui();
        let api = ui.global::<TasksApi>();
        let task = id.and_then(|i| self.store.borrow().task(i).ok());
        let settings = self.store.borrow().settings();
        let Ok(settings) = settings else { return };
        api.set_state_labels(model(settings.task_states.iter().map(|s| ss(&s.label)).collect()));
        self.state.borrow_mut().edit_task = id;
        api.set_ed_id(id.unwrap_or(0) as i32);
        api.set_ed_title(ss(task.as_ref().map(|t| t.title.as_str()).unwrap_or("")));
        api.set_ed_description(ss(task.as_ref().and_then(|t| t.description.as_deref()).unwrap_or("")));
        api.set_ed_status(
            task.as_ref().and_then(|t| settings.task_states.iter().position(|s| s.id == t.status)).unwrap_or(0) as i32,
        );
        api.set_ed_priority(match task.as_ref().and_then(|t| t.priority) {
            None => 0,
            Some(Priority::Low) => 1,
            Some(Priority::Medium) => 2,
            Some(Priority::High) => 3,
        });
        api.set_ed_due(ss(task
            .as_ref()
            .and_then(|t| t.due_date)
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()));
        api.set_ed_tags(ss(task.as_ref().map(|t| t.tags.join(", ")).unwrap_or_default()));
        let (kind, value) = rule_to_editor(&task.as_ref().and_then(|t| t.recurrence.clone()));
        api.set_ed_rec_kind(kind);
        api.set_ed_rec_value(ss(value));
        self.set_task_code(task.as_ref().and_then(|t| t.code_id));
        self.ui().set_dialog(ss("task-editor"));
    }

    fn save_task(self: &Rc<Self>) {
        let ui = self.ui();
        let api = ui.global::<TasksApi>();
        let Ok(settings) = self.store.borrow().settings() else { return };
        let due_text = api.get_ed_due().trim().to_string();
        let due = if due_text.is_empty() {
            None
        } else {
            match NaiveDate::parse_from_str(&due_text, "%Y-%m-%d") {
                Ok(d) => Some(d),
                Err(_) => {
                    self.toast("Type the due date as YYYY-MM-DD.", true, None);
                    return;
                }
            }
        };
        let recurrence = match editor_to_rule(api.get_ed_rec_kind(), &api.get_ed_rec_value()) {
            Ok(r) => r,
            Err(e) => {
                self.toast(&e, true, None);
                return;
            }
        };
        let input = TaskInput {
            title: api.get_ed_title().to_string(),
            description: Some(api.get_ed_description().to_string()),
            status: settings.task_states.get(api.get_ed_status().max(0) as usize).map(|s| s.id.clone()),
            priority: match api.get_ed_priority() {
                1 => Some(Priority::Low),
                2 => Some(Priority::Medium),
                3 => Some(Priority::High),
                _ => None,
            },
            due_date: due,
            tags: api.get_ed_tags().split(',').map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()).collect(),
            code_id: self.state.borrow().task_code,
            recurrence,
        };
        let id = self.state.borrow().edit_task;
        let today = now().date();
        let ok = match id {
            Some(i) => self.act(|s| s.update_task(i, &input, today)).is_some(),
            None => self.act(|s| s.create_task(&input, today)).is_some(),
        };
        if ok {
            self.ui().set_dialog(ss(""));
        }
    }

    fn start_task(self: &Rc<Self>, id: i64) {
        let Ok(task) = self.store.borrow().task(id) else { return };
        let activity = task
            .code_id
            .and_then(|c| self.store.borrow().code(c).ok())
            .filter(|c| c.activities.len() == 1)
            .map(|c| c.activities[0].label.clone());
        let target =
            TimerTarget { code_id: task.code_id, activity, description: Some(task.title.clone()), task_id: Some(id) };
        if self.act(|s| s.switch_timer(now(), &target, true)).is_some() {
            self.toast(&format!("Timer started on “{}”.", task.title), false, None);
        }
    }

    fn move_task(self: &Rc<Self>, id: i64, delta: i32) {
        let store = self.store.borrow();
        let (Ok(task), Ok(settings)) = (store.task(id), store.settings()) else { return };
        drop(store);
        let i = settings.task_states.iter().position(|s| s.id == task.status).unwrap_or(0) as i32 + delta;
        if let Some(state) = usize::try_from(i).ok().and_then(|i| settings.task_states.get(i)) {
            let status = state.id.clone();
            self.act(|s| s.set_task_status(id, &status));
        }
    }

    fn save_settings(self: &Rc<Self>) {
        let ui = self.ui();
        let api = ui.global::<SettingsApi>();
        let port = api.get_api_port().trim().parse::<u16>().unwrap_or(0);
        let quota = api.get_home_quota().trim().to_string();
        let quota = if quota.is_empty() { None } else { quota.parse::<u32>().ok() };
        let before = self.store.borrow().settings().ok();
        let autostart = api.get_start_with_windows();
        let ok = self
            .act(|s| {
                s.set_period_scheme(
                    [PeriodScheme::Weekly, PeriodScheme::SemiMonthly, PeriodScheme::Monthly]
                        [api.get_scheme().clamp(0, 2) as usize],
                )?;
                s.set_theme(
                    [ThemePref::System, ThemePref::Dark, ThemePref::Light][api.get_theme().clamp(0, 2) as usize],
                )?;
                s.set_density(if api.get_density() == 1 { "compact" } else { "comfortable" })?;
                s.set_view_preferences(&serde_json::json!({
                    "likely_count": api.get_likely_count().clamp(0, 10),
                    "switch_count": api.get_switch_count().clamp(0, 10),
                }))?;
                s.set_http_api(api.get_api_enabled(), port)?;
                s.set_home_quota(quota)?;
                s.set_start_with_windows(autostart)
            })
            .is_some();
        if ok
            && before.as_ref().is_some_and(|b| b.start_with_windows != autostart)
            && let Err(e) = set_autostart(autostart)
        {
            self.toast(&format!("Could not change the Windows start-up entry: {e}"), true, None);
        }
        if ok && before.is_some_and(|b| b.http_api_enabled != api.get_api_enabled() || b.http_api_port != port) {
            api.set_api_status(ss("The local API change applies at the next start of Walker."));
        }
    }
}

/// Connect the globals' callbacks.
pub fn wire(ctrl: &Rc<Ctrl>) {
    let ui = ctrl.ui();
    macro_rules! on {
        ($api:ident, $setter:ident, |$me:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = Rc::downgrade(ctrl);
            ui.global::<$api>().$setter(move |$($arg),*| {
                if let Some($me) = weak.upgrade() {
                    $body;
                }
            });
        }};
    }
    on!(CatalogApi, on_refresh, |me| me.refresh());
    on!(CatalogApi, on_new_code, |me| me.open_code_editor(None, false));
    on!(CatalogApi, on_new_virtual, |me| me.open_code_editor(None, true));
    on!(CatalogApi, on_edit, |me, id| me.open_code_editor(Some(i64::from(id)), false));
    on!(CatalogApi, on_set_obsolete, |me, id, on| {
        me.act(|s| s.set_obsolete(i64::from(id), on));
    });
    on!(CatalogApi, on_delete, |me, id| me.delete_code(i64::from(id)));
    on!(CatalogApi, on_open_import, |me| {
        me.ui().global::<CatalogApi>().set_import_result(ss(""));
        me.ui().set_dialog(ss("import"));
    });
    on!(CatalogApi, on_pick_backing, |me| me.open_picker(PickTarget::Backing));
    on!(CatalogApi, on_save, |me| me.save_code());
    on!(CatalogApi, on_pick_reassign, |me| me.open_picker(PickTarget::Reassign));
    on!(CatalogApi, on_reassign, |me| me.resolve_blocking(false));
    on!(CatalogApi, on_delete_entries, |me| me.resolve_blocking(true));
    on!(CatalogApi, on_browse, |me| {
        if let Some(path) =
            rfd::FileDialog::new().add_filter("CSV", &["csv", "txt"]).set_title("Timesheet system catalog").pick_file()
        {
            me.ui().global::<CatalogApi>().set_import_path(ss(path.display().to_string()));
        }
    });
    on!(CatalogApi, on_run_import, |me| me.run_import());

    on!(TasksApi, on_set_view, |me, board| {
        me.act(|s| s.set_view_preferences(&serde_json::json!({ "task_view": if board { "board" } else { "list" } })));
    });
    on!(TasksApi, on_set_hide_done, |me, on| {
        me.act(|s| s.set_view_preferences(&serde_json::json!({ "task_hide_done": on })));
    });
    on!(TasksApi, on_set_done_collapsed, |me, on| {
        me.act(|s| s.set_view_preferences(&serde_json::json!({ "done_collapsed": on })));
    });
    on!(TasksApi, on_new_task, |me| me.open_task_editor(None));
    on!(TasksApi, on_edit, |me, id| me.open_task_editor(Some(i64::from(id))));
    on!(TasksApi, on_start, |me, id| me.start_task(i64::from(id)));
    on!(TasksApi, on_complete, |me, id| {
        if let Some(t) = me.act(|s| s.complete_task(i64::from(id), now().date())) {
            let msg = match t.due_date {
                Some(d) if t.recurrence.is_some() => format!("Done. Next occurrence: {}.", d.format("%a %d %b")),
                _ => "Done.".to_owned(),
            };
            me.toast(&msg, false, None);
        }
    });
    on!(TasksApi, on_move, |me, id, delta| me.move_task(i64::from(id), delta));
    on!(TasksApi, on_pick_code, |me| me.open_picker(PickTarget::TaskCode));
    on!(TasksApi, on_clear_code, |me| me.set_task_code(None));
    on!(TasksApi, on_save, |me| me.save_task());
    on!(TasksApi, on_delete, |me| {
        let id = me.state.borrow().edit_task;
        if let Some(id) = id
            && let Some(t) = me.act(|s| s.delete_task(id))
        {
            me.ui().set_dialog(ss(""));
            me.toast(&format!("Task “{}” deleted.", t.title), false, Some(Undo::Task(t)));
        }
    });

    on!(PlannerApi, on_prev_year, |me| {
        me.state.borrow_mut().planner_year -= 1;
        me.refresh();
    });
    on!(PlannerApi, on_next_year, |me| {
        me.state.borrow_mut().planner_year += 1;
        me.refresh();
    });
    on!(PlannerApi, on_toggle, |me, date| {
        if let Ok(day) = NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
            me.act(|s| {
                let settings = s.settings()?;
                let absences = settings.absence_dates();
                let explicit = s.work_locations(day, day)?;
                let current =
                    walker_core::planner::classify(day, now().date(), &planner_input(&settings, &absences, &explicit));
                s.set_work_location(day, walker_core::planner::toggle(day, current.kind, &settings.home_weekdays))
            });
        }
    });
    on!(SettingsApi, on_save_general, |me| me.save_settings());
    on!(SettingsApi, on_toggle_workday, |me, i| {
        me.act(|s| {
            let mut days = s.settings()?.workdays;
            days[i.clamp(0, 6) as usize] ^= true;
            s.set_workdays(&days)
        });
    });
    on!(SettingsApi, on_toggle_home_day, |me, i| {
        me.act(|s| {
            let mut days = s.settings()?.home_weekdays;
            days[i.clamp(0, 6) as usize] ^= true;
            s.set_home_weekdays(&days)
        });
    });
    on!(SettingsApi, on_add_state, |me| {
        let ui = me.ui();
        let api = ui.global::<SettingsApi>();
        let label = api.get_new_state().to_string();
        if me
            .act(|s| {
                let next = states::add_state(&s.settings()?.task_states, &label)
                    .map_err(walker_core::store::Error::Validation)?;
                s.set_task_states(&next)
            })
            .is_some()
        {
            api.set_new_state(ss(""));
        }
    });
    on!(SettingsApi, on_rename_state, |me, id, label| {
        me.act(|s| {
            let next = states::rename_state(&s.settings()?.task_states, &id, &label)
                .map_err(walker_core::store::Error::Validation)?;
            s.set_task_states(&next)
        });
    });
    on!(SettingsApi, on_move_state, |me, id, delta| {
        me.act(|s| {
            let next = states::move_state(&s.settings()?.task_states, &id, delta);
            s.set_task_states(&next)
        });
    });
    on!(SettingsApi, on_delete_state, |me, id| {
        me.act(|s| {
            let list = s.settings()?.task_states;
            let target = list.iter().find(|st| st.id != id.as_str()).map(|st| st.id.clone());
            s.delete_task_state(&id, target.as_deref())
        });
    });
    on!(SettingsApi, on_add_absence, |me| {
        let ui = me.ui();
        let api = ui.global::<SettingsApi>();
        let parse = |t: &str| NaiveDate::parse_from_str(t.trim(), "%Y-%m-%d").ok();
        let Some(from) = parse(&api.get_abs_from()) else {
            me.toast("Type the first day as YYYY-MM-DD.", true, None);
            return;
        };
        let to = parse(&api.get_abs_to()).unwrap_or(from);
        let reason = api.get_abs_reason().to_string();
        if me.act(|s| s.add_absence(from, to, &reason)).is_some() {
            api.set_abs_from(ss(""));
            api.set_abs_to(ss(""));
            api.set_abs_reason(ss(""));
        }
    });
    on!(SettingsApi, on_remove_absence, |me, d| {
        if let Ok(day) = NaiveDate::parse_from_str(&d, "%Y-%m-%d") {
            me.act(|s| s.remove_absence(day));
        }
    });
    on!(SettingsApi, on_open_data_folder, |me| {
        if let Err(e) = std::process::Command::new("explorer").arg(crate::data::data_dir()).spawn() {
            me.toast(&e.to_string(), true, None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn due_dates_read_relative_to_today() {
        assert_eq!(describe_due(d("2026-12-31"), d("2026-12-31")), ("Today".into(), false, true));
        assert_eq!(describe_due(d("2027-01-03"), d("2026-12-31")).0, "in 3d");
        assert_eq!(describe_due(d("2026-12-29"), d("2026-12-31")), ("2d overdue".into(), true, false));
    }

    #[test]
    fn activity_lines_split_code_and_label() {
        let parsed = parse_activities("0001 Bug fixing\n\n  Meeting  \n0002\tRun, support");
        assert_eq!(parsed.len(), 3);
        assert_eq!((parsed[0].code.as_str(), parsed[0].label.as_str()), ("0001", "Bug fixing"));
        assert_eq!((parsed[1].code.as_str(), parsed[1].label.as_str()), ("", "Meeting"));
        assert_eq!(parsed[2].label, "Run, support");
    }

    #[test]
    fn recurrence_round_trips_through_the_editor() {
        for rule in [
            Rule::EveryNDays { n: 3 },
            Rule::Weekly { weekdays: vec![0, 3] },
            Rule::Monthly { day: 31 },
            Rule::PeriodRelative { anchor: Anchor::Start, offset_days: 2 },
            Rule::PeriodRelative { anchor: Anchor::End, offset_days: -1 },
        ] {
            let (kind, value) = rule_to_editor(&Some(rule.clone()));
            assert_eq!(editor_to_rule(kind, &value).unwrap(), Some(rule));
        }
        assert_eq!(editor_to_rule(2, "mon, Thursday").unwrap(), Some(Rule::Weekly { weekdays: vec![0, 3] }));
        assert!(editor_to_rule(2, "Funday").is_err());
        assert!(editor_to_rule(3, "40").is_err());
        assert_eq!(editor_to_rule(0, "").unwrap(), None);
    }
}
