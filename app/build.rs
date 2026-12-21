use std::path::Path;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let resources = rune_update::win_install::resources::Resources::new(
        Path::new("icons/icon.ico"),
        Path::new("windows/shotmark.manifest"),
        "shotmark.exe",
        &version,
    )
    .names("shotmark", "shotmark", "shotmark");
    rune_update::win_install::resources::embed(&resources).expect("embed Windows icon and manifest");
}
