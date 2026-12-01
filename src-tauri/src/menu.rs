//! The macOS application menu. Tauri's default one shows "About LanTransport"
//! with the app name and version only; building our own lets the About panel link
//! to the project and puts "Latest release" and "Report a problem" one click away
//! (the app has no updater).

use tauri::AppHandle;

/// Only the macOS About panel links to the repository; the other platforms get
/// the release and issue links instead.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const REPO: &str = "https://github.com/welpher/lantransport";
pub const RELEASES: &str = "https://github.com/welpher/lantransport/releases/latest";
pub const ISSUES: &str = "https://github.com/welpher/lantransport/issues/new";

#[cfg(target_os = "macos")]
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    use tauri::Manager;
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};

    let locale = app.state::<crate::state::AppState>().ui_locale();
    let t = |key: &str| crate::server::i18n::t(&locale, key);
    let version = app.package_info().version.to_string();

    let about = PredefinedMenuItem::about(
        app,
        Some(&t("menu.about")),
        Some(AboutMetadata {
            name: Some("LanTransport".into()),
            version: Some(version.clone()),
            copyright: Some("MIT · welpher".into()),
            website: Some(REPO.into()),
            website_label: Some("github.com/welpher/lantransport".into()),
            ..Default::default()
        }),
    )?;
    let latest = MenuItem::with_id(app, "menu.latest", t("menu.latest"), true, None::<&str>)?;
    let issues = MenuItem::with_id(app, "menu.issues", t("menu.issues"), true, None::<&str>)?;
    let quit = PredefinedMenuItem::quit(app, Some(&t("menu.quit")))?;
    let separator = PredefinedMenuItem::separator(app)?;

    let app_menu = Submenu::with_items(
        app,
        "LanTransport",
        true,
        &[&about, &separator, &latest, &issues, &separator, &quit],
    )?;

    // A custom menu replaces the default one, so the edit roles have to come back
    // or ⌘C / ⌘V stop working in the window.
    let edit = Submenu::with_items(
        app,
        t("menu.edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        t("menu.window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;

    let menu = Menu::with_items(app, &[&app_menu, &edit, &window])?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "menu.latest" => crate::commands::open_external(app, RELEASES),
        "menu.issues" => crate::commands::open_external(app, ISSUES),
        _ => {}
    });
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn setup(_app: &AppHandle) -> tauri::Result<()> {
    // Windows and Linux get the same two entries in the tray menu instead of a
    // menu bar the app does not otherwise have.
    Ok(())
}
