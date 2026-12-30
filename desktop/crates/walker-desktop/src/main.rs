#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;
mod snapshot;

use std::path::PathBuf;

use walker_core::chrono::Local;
use walker_core::period::period_bounds;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    let app = AppWindow::new()?;
    app.set_version(env!("CARGO_PKG_VERSION").into());
    let (store, import_message) = data::open()?;
    let (start, end) = period_bounds(store.settings()?.period_scheme, Local::now().date_naive());
    app.set_period(format!("{} – {}", start.format("%d %b"), end.format("%d %b %Y")).into());
    app.set_notice(import_message.unwrap_or_default().into());

    // `walker --snapshot out.png` renders one frame to a PNG and exits.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        let path = PathBuf::from(args.get(i + 1).ok_or("--snapshot needs a path")?);
        app.show()?;
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(300), move || {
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
    app.run()?;
    Ok(())
}
