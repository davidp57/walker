#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controller;
mod data;
mod screens;
mod snapshot;
mod tray;
mod views;

use std::path::PathBuf;

use slint::ComponentHandle;

slint::include_modules!();

/// Keep one Walker running: a second launch exits instead of writing to the same database.
fn single_instance(dir: &std::path::Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::create_dir_all(dir).ok()?;
    std::fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(dir.join("walker.lock")).ok()
}

struct Args {
    snapshot: Option<PathBuf>,
    screen: Option<String>,
    dialog: Option<String>,
    size: Option<(f32, f32)>,
    hidden: bool,
}

fn args() -> Args {
    let all: Vec<String> = std::env::args().collect();
    let value = |flag: &str| all.iter().position(|a| a == flag).and_then(|i| all.get(i + 1)).cloned();
    Args {
        snapshot: value("--snapshot").map(PathBuf::from),
        screen: value("--screen"),
        dialog: value("--dialog"),
        size: value("--size").and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        }),
        hidden: all.iter().any(|a| a == "--hidden"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = args();
    let dir = data::data_dir();
    let Some(_lock) = single_instance(&dir) else {
        // Already running: its icon is in the notification area.
        return Ok(());
    };
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    let app = AppWindow::new()?;
    app.set_version(env!("CARGO_PKG_VERSION").into());
    let (store, import_message) = data::open()?;
    let ctrl = controller::Ctrl::new(store, &app);
    ctrl.wire();
    if let Some(screen) = &args.screen {
        app.set_screen(screen.into());
    }
    ctrl.refresh();
    if let Some(message) = import_message {
        ctrl.toast(&message, message.contains("could not"), None);
    }

    let ticker = slint::Timer::default();
    {
        let weak = std::rc::Rc::downgrade(&ctrl);
        ticker.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
            if let Some(c) = weak.upgrade() {
                c.tick();
            }
        });
    }

    if let Some(path) = args.snapshot {
        if let Some((w, h)) = args.size {
            app.window().set_size(slint::LogicalSize::new(w, h));
        }
        app.show()?;
        if let Some(d) = &args.dialog {
            match d.as_str() {
                "picker" => app.invoke_open_timer_picker(),
                other => app.set_dialog(other.into()),
            }
        }
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            if let Some(app) = weak.upgrade()
                && let Err(e) = snapshot::save(app.window(), &path)
            {
                eprintln!("snapshot failed: {e}");
            }
            let _ = slint::quit_event_loop();
        });
        slint::run_event_loop()?;
        return Ok(());
    }

    tray::install(ctrl.clone())?;
    let api = ctrl.store.borrow().settings().map(|s| (s.http_api_enabled, s.http_api_port));
    if let Ok((true, port)) = api {
        let on_change = std::sync::Arc::new(|| {
            let _ = slint::invoke_from_event_loop(tray::refresh);
        });
        if let Err(e) = walker_core::http::serve(dir.join("walker.db"), port, on_change) {
            ctrl.toast(&format!("Local API not started on port {port}: {e}. Change the port in Settings."), true, None);
        }
    }
    // Closing the window keeps Walker in the notification area; Quit is in the icon's menu.
    {
        let weak = std::rc::Rc::downgrade(&ctrl);
        app.window().on_close_requested(move || {
            if let Some(c) = weak.upgrade() {
                c.toast("Walker keeps running in the notification area.", false, None);
            }
            slint::CloseRequestResponse::HideWindow
        });
    }
    if !args.hidden {
        app.show()?;
    }
    slint::run_event_loop_until_quit()?;
    tray::remove();
    Ok(())
}
