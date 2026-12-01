use crate::ui::actions::*;
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{App, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType};

macro_rules! shortcut {
    ($keys:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $keys) } else { concat!("ctrl-", $keys) }
    };
}

pub fn install(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("w"), CloseTab, None),
        KeyBinding::new(shortcut!("shift-w"), CloseWindow, None),
        KeyBinding::new(shortcut!("k"), SearchRequests, None),
        KeyBinding::new(shortcut!("shift-o"), OpenApiSpec, None),
        KeyBinding::new(shortcut!("j"), ToggleDevTools, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new(shortcut!("m"), Minimize, None),
        KeyBinding::new(shortcut!("h"), HideMars, None),
        KeyBinding::new(shortcut!("alt-h"), HideOthers, None),
        KeyBinding::new(shortcut!("n"), NewRequest, None),
        KeyBinding::new(shortcut!("shift-n"), NewCollection, None),
        KeyBinding::new(shortcut!("o"), ImportFile, None),
        KeyBinding::new(shortcut!("shift-e"), ExportWorkspace, None),
        KeyBinding::new(shortcut!("e"), EditEnvironments, None),
    ]);

    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &HideMars, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &About, cx| {
        let window = cx.active_window();
        if let Some(window) = window {
            let _ = window.update(cx, |_, window, cx| {
                let _ = window.prompt(
                    gpui_kit::PromptLevel::Info,
                    "Mars",
                    Some(concat!("Version ", env!("CARGO_PKG_VERSION"), "\nA small local API client.")),
                    &["OK"],
                    cx,
                );
            });
        }
    });
    cx.on_action(|_: &CloseWindow, cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
    cx.on_action(|_: &Minimize, cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| window.minimize_window());
        }
    });
    cx.on_action(|_: &Zoom, cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| window.zoom_window());
        }
    });

    cx.set_menus([
        Menu::new("Mars").items([
            MenuItem::action("About Mars", About),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Mars", HideMars),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit Mars", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Request", NewRequest),
            MenuItem::action("New Collection", NewCollection),
            MenuItem::separator(),
            MenuItem::action("Import…", ImportFile),
            MenuItem::action("Open API Spec…", OpenApiSpec),
            MenuItem::action("New Mock Server", NewMockServer),
            MenuItem::action("Export Workspace…", ExportWorkspace),
            MenuItem::separator(),
            MenuItem::action("Close Tab", CloseTab),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("Request").items([MenuItem::action("Send", SendRequest), MenuItem::separator(), MenuItem::action("Environments…", EditEnvironments)]),
        Menu::new("View").items([
            MenuItem::action("Search…", SearchRequests),
            MenuItem::action("Dev Tools", ToggleDevTools),
            MenuItem::separator(),
            MenuItem::action("Next Tab", NextTab),
            MenuItem::action("Previous Tab", PreviousTab),
            MenuItem::separator(),
            MenuItem::action("Ghostty Theme", UseGhosttyTheme),
            MenuItem::action("Normal Theme", UseNormalTheme),
            MenuItem::action("Galaxy Theme", UseGalaxyTheme),
            MenuItem::action("Daylight Theme", UseDaylightTheme),
        ]),
        Menu::new("Window").items([MenuItem::action("Minimize", Minimize), MenuItem::action("Zoom", Zoom)]),
    ]);
}
