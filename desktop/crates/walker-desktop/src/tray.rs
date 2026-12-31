//! The notification-area icon: Timer state at a glance, Start/Stop, Open, Quit.

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::controller::Ctrl;

struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    toggle: MenuItem,
    idle: Icon,
    live: Icon,
    running: Option<bool>,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    static CTRL: RefCell<Option<Rc<Ctrl>>> = const { RefCell::new(None) };
}

/// The app icon (256 px PNG), with an accent dot in the corner when the Timer runs.
fn icons() -> (Icon, Icon) {
    let decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../../../assets/walker.png")));
    let mut reader = decoder.read_info().expect("embedded PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("PNG size")];
    let info = reader.next_frame(&mut buf).expect("embedded PNG frame");
    let (w, h) = (info.width, info.height);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => [0x5b, 0x9c, 0xf6, 255].repeat((w * h) as usize),
    };
    let mut live = rgba.clone();
    let r = w as f32 * 0.22;
    let (cx, cy) = (w as f32 - r - 2.0, h as f32 - r - 2.0);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            let i = ((y * w + x) * 4) as usize;
            if d <= r {
                live[i..i + 4].copy_from_slice(&[0x3f, 0xb6, 0x8b, 255]);
            } else if d <= r + w as f32 * 0.04 {
                live[i..i + 4].copy_from_slice(&[0x0e, 0x0f, 0x13, 255]);
            }
        }
    }
    (Icon::from_rgba(rgba, w, h).expect("icon"), Icon::from_rgba(live, w, h).expect("icon"))
}

fn show_window() {
    CTRL.with_borrow(|c| {
        if let Some(c) = c
            && let Some(ui) = c.ui.upgrade()
        {
            let _ = ui.show();
            ui.window().with_winit_window(|w| {
                w.set_minimized(false);
                w.focus_window();
            });
            c.refresh();
        }
    });
}

/// Create the icon and route its events to the controller.
pub fn install(ctrl: Rc<Ctrl>) -> Result<(), Box<dyn std::error::Error>> {
    let (idle, live) = icons();
    let menu = Menu::new();
    let status = MenuItem::with_id("status", "Timer stopped", false, None);
    let toggle = MenuItem::with_id("toggle", "Start Timer", true, None);
    let open = MenuItem::with_id("open", "Open Walker", true, None);
    let quit = MenuItem::with_id("quit", "Quit Walker", true, None);
    menu.append_items(&[
        &status,
        &PredefinedMenuItem::separator(),
        &toggle,
        &open,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Walker")
        .with_icon(idle.clone())
        .build()?;
    TRAY.with_borrow_mut(|t| *t = Some(Tray { icon, status, toggle, idle, live, running: None }));
    CTRL.with_borrow_mut(|c| *c = Some(ctrl));

    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| {
        let id: MenuId = e.id;
        let _ = slint::invoke_from_event_loop(move || match id.as_ref() {
            "toggle" => CTRL.with_borrow(|c| {
                if let Some(c) = c {
                    c.toggle_timer();
                }
            }),
            "open" => show_window(),
            "quit" => {
                let _ = slint::quit_event_loop();
            }
            _ => {}
        });
    })));
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = slint::invoke_from_event_loop(show_window);
        }
    }));
    Ok(())
}

/// Reflect the Timer: `Some((elapsed, code))` when running.
pub fn update(running: Option<(String, String)>) {
    TRAY.with_borrow_mut(|t| {
        let Some(t) = t else { return };
        let is_running = running.is_some();
        match &running {
            Some((elapsed, code)) => {
                let _ = t.icon.set_tooltip(Some(format!("Walker — ▶ {elapsed} · {code}")));
                t.status.set_text(format!("▶ {elapsed} · {code}"));
            }
            None => {
                let _ = t.icon.set_tooltip(Some("Walker — Timer stopped"));
                t.status.set_text("Timer stopped");
            }
        }
        if t.running != Some(is_running) {
            t.toggle.set_text(if is_running { "Stop Timer" } else { "Start Timer" });
            let _ = t.icon.set_icon(Some(if is_running { t.live.clone() } else { t.idle.clone() }));
            t.running = Some(is_running);
        }
    });
}

/// Drop the icon before exit, so it does not linger in the notification area.
pub fn remove() {
    TRAY.with_borrow_mut(|t| *t = None);
    CTRL.with_borrow_mut(|c| *c = None);
}

/// Refresh the window (after the local HTTP API changed something).
pub fn refresh() {
    CTRL.with_borrow(|c| {
        if let Some(c) = c {
            c.refresh();
        }
    });
}
