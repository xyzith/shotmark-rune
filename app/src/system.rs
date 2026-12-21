use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use rune::login_item::{LoginItemOptions, LoginItemStatus};
use rune::{AppHandle, ClipboardImage, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};
use rune_notify::{Identity, Notification};

use crate::capture::{clipboard_owner_exe, is_screenshot_owner};
use crate::state::RawImage;
use crate::Shot;

pub const APP_ID: &str = if cfg!(debug_assertions) { "com.shotmark.rune.dev" } else { "com.shotmark.rune" };
pub const HIDDEN_ARG: &str = "--hidden";
const PAUSE_ID: &str = "pause";
const AUTOSTART_ID: &str = "autostart";
const QUIT_ID: &str = "quit";
const AUTOSTART_MARKER: &str = "autostart-initialized";
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");

fn login_item() -> LoginItemOptions {
    LoginItemOptions::new().app_id(APP_ID).display_name("shotmark").arg(HIDDEN_ARG)
}

fn autostart_on() -> bool {
    rune::login_item::status_with(&login_item()) == LoginItemStatus::Enabled
}

fn set_autostart(on: bool) -> bool {
    let result = if on { rune::login_item::enable_with(&login_item()) } else { rune::login_item::disable_with(&login_item()) };
    result.is_ok()
}

pub fn is_dev_build_exe(exe: &Path) -> bool {
    let path = exe.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    path.contains("/target/release/") || path.contains("/target/debug/") || path.contains("-target/")
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("shotmark"))
}

/// Turns autostart on the first time an installed build runs; later the user's choice sticks.
fn init_autostart_once() {
    if std::env::current_exe().map_or(true, |exe| is_dev_build_exe(&exe)) {
        return;
    }
    let Some(dir) = config_dir() else { return };
    let marker = dir.join(AUTOSTART_MARKER);
    if marker.exists() {
        return;
    }
    if set_autostart(true) {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(marker, "");
    }
}

pub fn open_latest(handle: &AppHandle<Shot>) {
    handle.update(|s, _| {
        if let Some(img) = s.latest.take() {
            s.ed.offer_capture(img);
        }
    });
    handle.open();
}

fn register_notifications(handle: AppHandle<Shot>) {
    if let Err(e) = rune_notify::register(&Identity::new(APP_ID, "shotmark")) {
        eprintln!("notification identity failed: {e}");
    }
    rune_notify::on_click(move |_| open_latest(&handle));
}

pub fn on_clipboard_change(s: &mut Shot, tx: &mut Tx) {
    if s.paused || !clipboard_owner_exe().is_some_and(|exe| is_screenshot_owner(&exe)) {
        return;
    }
    tx.read_clipboard(|s: &mut Shot, content, _| {
        let Some(img) = content.image().and_then(ClipboardImage::to_rgba) else { return };
        let (width, height) = img.dimensions();
        s.latest = Some(RawImage { width, height, rgba: img.into_raw() });
        if !rune_notify::post(&Notification::new("capture", "已擷取螢幕畫面").body("點擊標註")) {
            eprintln!("capture notification was not posted");
        }
    });
}

fn menu(paused: bool, autostart: bool) -> Vec<TrayItem> {
    vec![
        TrayItem::check(PAUSE_ID, "暫停偵測", paused),
        TrayItem::check(AUTOSTART_ID, "開機自動啟動", autostart),
        TrayItem::Separator,
        TrayItem::action(QUIT_ID, "結束"),
    ]
}

static TRAY: OnceLock<Arc<Mutex<Option<Tray>>>> = OnceLock::new();

/// Runs off the UI thread so the first frame doesn't wait on registry, COM and tray setup.
pub fn start_background_services(handle: AppHandle<Shot>) {
    std::thread::spawn(move || {
        init_autostart_once();
        register_notifications(handle.clone());
        let _ = TRAY.set(build_tray(handle));
    });
}

fn build_tray(handle: AppHandle<Shot>) -> Arc<Mutex<Option<Tray>>> {
    let slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));
    let icon = match TrayIcon::from_png(TRAY_ICON) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("tray icon failed: {e}");
            return slot;
        }
    };
    let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let for_events = slot.clone();
    let spec = TraySpec::new(APP_ID, "shotmark", icon).tooltip("shotmark").menu(menu(false, autostart_on()));
    let result = Tray::new(spec, move |event| {
        let refresh = |paused: bool| {
            if let Ok(guard) = for_events.lock()
                && let Some(tray) = guard.as_ref()
            {
                tray.set_menu(menu(paused, autostart_on()));
            }
        };
        match event {
            TrayEvent::Activate { .. } => open_latest(&handle),
            TrayEvent::Menu(id) if id == PAUSE_ID => {
                let now = !paused.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
                handle.update(move |s, _| s.paused = now);
                refresh(now);
            }
            TrayEvent::Menu(id) if id == AUTOSTART_ID => {
                set_autostart(!autostart_on());
                refresh(paused.load(std::sync::atomic::Ordering::Relaxed));
            }
            TrayEvent::Menu(id) if id == QUIT_ID => handle.quit(),
            _ => {}
        }
    });
    match result {
        Ok(tray) => *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray),
        Err(e) => eprintln!("tray unavailable: {e}"),
    }
    slot
}

#[cfg(test)]
mod tests {
    use super::is_dev_build_exe;
    use std::path::Path;

    #[test]
    fn cargo_target_dirs_are_dev_builds() {
        assert!(is_dev_build_exe(Path::new(r"C:\b\target\release\shotmark.exe")));
        assert!(is_dev_build_exe(Path::new(r"C:\b\target\debug\shotmark.exe")));
        assert!(is_dev_build_exe(Path::new(r"C:\Users\u\shotmark-rune-target\debug\shotmark.exe")));
    }

    #[test]
    fn installed_location_is_not_dev_build() {
        assert!(!is_dev_build_exe(Path::new(r"C:\Users\u\AppData\Local\shotmark\shotmark.exe")));
    }
}
