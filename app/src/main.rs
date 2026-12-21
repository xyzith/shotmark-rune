#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod capture;
mod state;
mod system;
mod view;

use rune::{App, AppHandle, AppSpec, CloseResponse, Key, KeyEvent, TextEdit, Tx};

use state::{Editor, RawImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Zoom,
    Format,
}

pub struct Shot {
    pub ed: Editor,
    pub hex: TextEdit,
    pub popup: Option<Popup>,
    pub latest: Option<RawImage>,
    pub paused: bool,
    pub handle: Option<AppHandle<Shot>>,
}

fn init() -> Shot {
    let ed = Editor::default();
    let hex = TextEdit::new(ed.style.color.to_hex());
    Shot { ed, hex, popup: None, latest: None, paused: false, handle: None }
}

fn on_key(s: &mut Shot, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Command('z') if !ev.mods.shift => s.ed.undo(),
        Key::Command('y') | Key::Command('Z') => s.ed.redo(),
        Key::Command('z') => s.ed.redo(),
        Key::Command('v') => actions::paste(s, tx),
        Key::Delete | Key::Backspace if s.ed.selected.is_some() => s.ed.delete_selected(),
        Key::Escape if s.popup.is_some() => s.popup = None,
        _ => return false,
    }
    true
}

#[cfg(windows)]
const EXE_ICON_RESOURCE: u16 = 1;

/// Hiding keeps the window and GPU surface, so reopening from the tray skips their setup.
fn hide_instead_of_close(s: &mut Shot, _: &mut Tx) -> CloseResponse {
    match &s.handle {
        Some(handle) => {
            handle.hide();
            CloseResponse::Defer
        }
        None => CloseResponse::Close,
    }
}

fn main() {
    if !rune::single_instance(system::APP_ID) {
        return;
    }
    #[cfg(windows)]
    rune::set_app_icon_resource(EXE_ICON_RESOURCE);
    let mut app = App::new(AppSpec::<Shot> { on_key: Some(on_key), ..AppSpec::new("shotmark", (1100.0, 760.0), init, view::view) })
        .keep_running()
        .on_close_request(hide_instead_of_close)
        .on_clipboard_change(system::on_clipboard_change);
    if std::env::args().any(|a| a == system::HIDDEN_ARG) {
        app = app.windowless();
    }
    let handle: AppHandle<Shot> = app.handle();
    let own = handle.clone();
    handle.update(move |s, _| s.handle = Some(own));
    let reopen = handle.clone();
    app = app.on_open_args(move |_, _, _| system::open_latest(&reopen));
    system::start_background_services(handle);
    app.run();
}
