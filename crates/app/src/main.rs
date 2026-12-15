//! The oyez desktop app. Thin GPUI wiring: all logic lives in `oyez-core`.

mod about;
mod add_vault;
mod agents_model;
mod assets;
mod avatars;
mod away;
mod board;
mod board_menu;
mod chrome;
mod code_model;
mod crashes;
mod crumb_title;
mod delete_sheet;
mod diff_pane;
mod dock_icon;
mod dot;
mod file_links;
mod find_bar;
mod first_run;
mod form;
mod gallery;
mod hints;
mod hooks_pane;
mod images;
mod keymap;
mod menu;
mod menu_bar;
mod move_flow;
mod new_board;
mod new_task;
mod notifications;
mod own_thread;
mod palette;
mod pane;
mod paste;
mod pointed;
mod prefs;
mod preview;
mod quit_sheet;
mod quitting;
mod reader;
mod remove_vault;
mod reorder;
mod settings_view;
mod shell;
mod socket_server;
mod space_view;
mod switcher;
mod syntax;
mod task_file;
mod terminal_view;
#[cfg(test)]
mod test_support;
mod theme;
mod timeline;
mod trash;
mod trouble;
mod updates;
mod vault_git;
mod vault_model;
mod vaults;
mod watch;
mod window;
mod workspace;

use std::borrow::Cow;

use gpui::{
    App, AppContext, Bounds, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, actions, point, px, size,
};

use assets::{Assets, FONTS};
use chrome::Chrome;
use oyez_core::{settings, socket, vault};

actions!(oyez, [Quit, FullScreen]);

/// The action each command of the keymap dispatches.
fn command_action(command: keymap::Command) -> Box<dyn gpui::Action> {
    use keymap::Command::*;
    match command {
        Quit => Box::new(self::Quit),
        FullScreen => Box::new(self::FullScreen),
        ToggleSidebar => Box::new(chrome::ToggleSidebar),
        GoBack => Box::new(workspace::GoBack),
        GoUp => Box::new(workspace::GoUp),
        TextTop => Box::new(gpui_base::input::MoveToStart),
        GoForward => Box::new(workspace::GoForward),
        MoveTaskLeft => Box::new(board::MoveTaskLeft),
        MoveTaskRight => Box::new(board::MoveTaskRight),
        SelectUp => Box::new(board::SelectUp),
        SelectDown => Box::new(board::SelectDown),
        SelectLeft => Box::new(board::SelectLeft),
        SelectRight => Box::new(board::SelectRight),
        SelectTop => Box::new(board::SelectTop),
        SelectBottom => Box::new(board::SelectBottom),
        SelectFirstColumn => Box::new(board::SelectFirstColumn),
        SelectLastColumn => Box::new(board::SelectLastColumn),
        OpenSelected => Box::new(board::OpenSelected),
        DeleteSelected => Box::new(board::DeleteSelected),
        Deselect => Box::new(board::Deselect),
        PreviousBoard => Box::new(workspace::PreviousBoard),
        NextBoard => Box::new(workspace::NextBoard),
        Board1 => Box::new(workspace::OpenBoard1),
        Board2 => Box::new(workspace::OpenBoard2),
        Board3 => Box::new(workspace::OpenBoard3),
        Board4 => Box::new(workspace::OpenBoard4),
        Board5 => Box::new(workspace::OpenBoard5),
        Board6 => Box::new(workspace::OpenBoard6),
        Board7 => Box::new(workspace::OpenBoard7),
        Board8 => Box::new(workspace::OpenBoard8),
        Board9 => Box::new(workspace::OpenBoard9),
        SplitRight => Box::new(space_view::SplitRight),
        SplitDown => Box::new(space_view::SplitDown),
        CloseTab => Box::new(space_view::CloseTab),
        FocusLeft => Box::new(space_view::FocusLeft),
        FocusRight => Box::new(space_view::FocusRight),
        FocusUp => Box::new(space_view::FocusUp),
        FocusDown => Box::new(space_view::FocusDown),
        ResizeLeft => Box::new(space_view::ResizeLeft),
        ResizeDown => Box::new(space_view::ResizeDown),
        ResizeUp => Box::new(space_view::ResizeUp),
        ResizeRight => Box::new(space_view::ResizeRight),
        EvenOut => Box::new(space_view::EvenOut),
        RenameTab => Box::new(space_view::RenameTab),
        CopyAddress => Box::new(space_view::CopyAddress),
        TextBigger => Box::new(space_view::TextBigger),
        TextSmaller => Box::new(space_view::TextSmaller),
        TextReset => Box::new(space_view::TextReset),
        NewTab => Box::new(space_view::NewTab),
        OpenFile => Box::new(space_view::ChooseFile),
        ReopenTab => Box::new(space_view::ReopenTab),
        NextTab => Box::new(space_view::NextTab),
        PreviousTab => Box::new(space_view::PreviousTab),
        Tab1 => Box::new(space_view::Tab1),
        Tab2 => Box::new(space_view::Tab2),
        Tab3 => Box::new(space_view::Tab3),
        Tab4 => Box::new(space_view::Tab4),
        Tab5 => Box::new(space_view::Tab5),
        Tab6 => Box::new(space_view::Tab6),
        Tab7 => Box::new(space_view::Tab7),
        Tab8 => Box::new(space_view::Tab8),
        Tab9 => Box::new(space_view::Tab9),
        MoveTabLeft => Box::new(space_view::MoveTabLeft),
        MoveTabRight => Box::new(space_view::MoveTabRight),
        MoveTabToLeft => Box::new(space_view::MoveTabToLeft),
        MoveTabToRight => Box::new(space_view::MoveTabToRight),
        MoveTabToUp => Box::new(space_view::MoveTabToUp),
        MoveTabToDown => Box::new(space_view::MoveTabToDown),
        Save => Box::new(space_view::Save),
        Copy => Box::new(terminal_view::Copy),
        Paste => Box::new(terminal_view::Paste),
        ClearPane => Box::new(terminal_view::ClearPane),
        Find => Box::new(terminal_view::Find),
        FindNext => Box::new(terminal_view::FindNext),
        FindPrevious => Box::new(terminal_view::FindPrevious),
        ClearScreen => Box::new(terminal_view::ClearScreen),
        NewTask => Box::new(workspace::NewTask),
        NewBoard => Box::new(workspace::NewBoard),
        LookAgain => Box::new(settings_view::LookAgain),
        NextWaiting => Box::new(workspace::NextWaiting),
        Settings => Box::new(settings_view::OpenSettings),
        Confirm => Box::new(form::Confirm),
        Cancel => Box::new(form::Cancel),
        NextField => Box::new(form::NextField),
        PreviousField => Box::new(form::PreviousField),
        ConfirmDelete => Box::new(delete_sheet::ConfirmDelete),
        ShowDiff => Box::new(space_view::ShowDiff),
        SendSelection => Box::new(diff_pane::SendSelection),
        SendOutput => Box::new(hooks_pane::SendOutput),
        RetryMove => Box::new(workspace::RetryMove),
        GoTo => Box::new(workspace::GoTo),
        Vault1 => Box::new(workspace::SwitchVault1),
        Vault2 => Box::new(workspace::SwitchVault2),
        Vault3 => Box::new(workspace::SwitchVault3),
        Vault4 => Box::new(workspace::SwitchVault4),
        Vault5 => Box::new(workspace::SwitchVault5),
        Vault6 => Box::new(workspace::SwitchVault6),
        Vault7 => Box::new(workspace::SwitchVault7),
        Vault8 => Box::new(workspace::SwitchVault8),
        Vault9 => Box::new(workspace::SwitchVault9),
        ShowCommands => Box::new(workspace::ShowCommands),
        SearchVault => Box::new(workspace::SearchVault),
        SyncNow => Box::new(vault_git::SyncNow),
        CheckForUpdates => Box::new(updates::CheckForUpdates),
        About => Box::new(about::OpenAbout),
        DoneTimeline => Box::new(workspace::DoneTimeline),
        EditReposFile => Box::new(workspace::EditReposFile),
        EditBoardFile => Box::new(workspace::EditBoardYml),
        ShowTaskFile => Box::new(space_view::ShowTaskFile),
        TogglePreview => Box::new(crate::preview::TogglePreview),
        PaletteUp => Box::new(palette::Up),
        PaletteDown => Box::new(palette::Down),
        PaletteRun => Box::new(palette::Run),
        PaletteClose => Box::new(palette::Close),
    }
}

/// The app's menu. macOS writes each item's keys as the keymap has them when it is set: set again
/// when your keys change, or ⌘Q would still quit from a menu that says so.
pub fn set_menus(cx: &mut App) {
    cx.set_menus([Menu::new("oyez").items([
        MenuItem::action("About oyez", about::OpenAbout),
        MenuItem::separator(),
        MenuItem::action("Settings\u{2026}", settings_view::OpenSettings),
        MenuItem::action("Check for updates", updates::CheckForUpdates),
        MenuItem::action("Quit", Quit),
    ])]);
}

fn main() {
    // Launched from another terminal, oyez is not it: its variables go before a pane, a hook
    // or an agent inherits them (pi drew Ghostty's images into nothing).
    for (key, _) in std::env::vars_os() {
        if key.to_str().is_some_and(oyez_terminal::session::another_terminal_s) {
            // SAFETY: first thing in main, before any thread exists to read the environment.
            unsafe { std::env::remove_var(&key) };
        }
    }
    // Before the first file, pane or thread: launchd's 256 runs out at a few dozen panes. What the
    // app starts inherits it, so `cargo test` in a pane or a hook runs as in any terminal.
    // One that cannot be raised says nothing: nothing is yours to do, and a file a pane cannot
    // open for want of it is said where it is.
    let _ = oyez_core::limits::raise_open_files();
    // Atelier's folder, brought over once, before anything reads oyez's (decisions.md §2).
    let carried_note = std::env::home_dir().and_then(|home| {
        let carried = oyez_core::renamed::carry_support(&home);
        carried.err().map(|e| oyez_core::say!("Atelier's settings were not brought over to oyez: {e}."))
    });
    // A panic leaves a report in oyez's folder, said at the next launch.
    let crashes = std::env::home_dir().map(|home| settings::support_dir(&home).join("crashes"));
    if let Some(crashes) = crashes.clone() {
        crashes::record_panics(crashes);
    }
    let app = gpui_platform::application().with_assets(Assets);
    // Launched again (its Dock icon, Finder, Spotlight) while its window is closed: the window back.
    app.on_reopen(|cx| away::leave(away::Leave::ComeBack, cx));
    app.run(move |cx: &mut App| {
        gpui_base::init(cx);
        *gpui_base::Theme::global_mut(cx) = theme::base_theme();
        dock_icon::set();
        if let Err(e) = cx.text_system().add_fonts(FONTS.map(Cow::Borrowed).to_vec()) {
            // No window exists yet to show it in; the app still runs on the system's fallback font.
            eprintln!("oyez: could not load the bundled JetBrains Mono: {e}");
        }

        // ⌘Q asks first while something works (`oyez-quit`).
        quitting::init(cx);
        // This Mac's settings, read once: the keys you chose bind with the defaults now, the rest
        // waits for the window.
        let home = std::env::home_dir();
        let settings_file = home.as_deref().map(settings::file);
        let loaded = settings_file.as_deref().map(settings::load);
        if let Some(Ok(settings)) = &loaded {
            keymap::choose(keymap::by_name(&settings.keys));
        }
        keymap::remember_base(cx);
        keymap::apply(command_action, cx);
        cx.on_action(|_: &settings_view::OpenSettings, cx| settings_view::open(cx));
        cx.on_action(|_: &about::OpenAbout, cx| about::open(cx));
        // Whether a newer oyez is out: a release checks on its own, any build when asked.
        updates::start(cx);
        set_menus(cx);

        // Before the first pane starts a shell.
        let (shell_start, shell_note) = shell::prepare();
        if let Some(start) = shell_start {
            cx.set_global(start);
        }
        // A new task's first pane sets its copies up before your shell, and the first task's greets
        // you: the `oyez` beside this app.
        cx.set_global(shell::Oyez(oyez_core::quote::shell_word(&shell::oyez().to_string_lossy())));
        // Before the first pane too: each pane is told where its app listens. Binding takes well
        // under a millisecond; only another app at the same path that does not answer makes it
        // wait, half a second at most.
        let support = std::env::home_dir().map_or_else(std::env::temp_dir, |home| settings::support_dir(&home));
        // Where shell panes' histories are kept when oyez quits, to come back with their space.
        cx.set_global(space_view::Histories(support.clone()));
        if let Some(crashes) = &crashes {
            crashes::look(crashes, cx);
        }
        // An edit not saved when oyez quits is kept here, and comes back with its file.
        cx.set_global(reader::DraftsDir(support.join("drafts")));
        let socket_note = match socket_server::AppSocket::start(&socket::default_path(&support, &std::env::temp_dir()))
        {
            Ok(socket) => {
                agents_model::serve(&socket, cx);
                cx.set_global(socket);
                // Its file goes with the app, so the next launch finds no stale one to clear.
                cx.on_app_quit(|cx| {
                    cx.global_mut::<socket_server::AppSocket>().stop();
                    async {}
                })
                .detach();
                None
            }
            Err(why) => Some(why),
        };

        let show_gallery = std::env::var_os("OYEZ_GALLERY").is_some();
        let (width, height) = theme::layout::WINDOW_SIZE;
        let (min_width, min_height) = theme::layout::WINDOW_MIN_SIZE;
        let (light_x, light_y) = chrome::traffic_light_position();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))),
            titlebar: Some(TitlebarOptions {
                title: Some("oyez".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(light_x), px(light_y))),
            }),
            window_min_size: Some(size(px(min_width), px(min_height))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            // Its close button keeps the agents working: a closed window is oyez in the menu bar.
            window.on_window_should_close(cx, |_, cx| {
                away::leave(away::Leave::KeepWorking, cx);
                false
            });
            if show_gallery {
                return cx.new(|_| Chrome { main: Some(gallery::slot()), ..Chrome::default() });
            }
            // The vault: OYEZ_VAULT, else the one this Mac remembers, else ~/oyez. oyez
            // never makes one behind your back: with none there, the first run asks.
            let mut notes: Vec<String> = carried_note.into_iter().chain(shell_note).chain(socket_note).collect();
            let (remembered, known, boards, agents, general) = match loaded {
                Some(Ok(settings)) => (
                    settings.current().map(std::path::PathBuf::from),
                    settings.vaults,
                    settings.boards,
                    settings.agents,
                    settings.general,
                ),
                Some(Err(e)) => {
                    // Garbled: set aside, kept to read back, and oyez starts from its defaults. One a
                    // newer oyez wrote, or the disk would not give, is left for it, and none is saved.
                    use oyez_core::state::StateFileError::{Invalid, Json};
                    let aside = matches!(e, Json(_) | Invalid(_))
                        .then(|| settings_file.as_deref().map(settings::set_aside))
                        .flatten();
                    notes.push(match aside {
                        Some(Ok(aside)) => oyez_core::say!(
                            "oyez's settings could not be read, so they are back to their defaults: the old ones are \
                             kept beside them, in {}.",
                            aside.file_name().unwrap_or_default().to_string_lossy()
                        ),
                        _ => oyez_core::say!("oyez's settings could not be read ({e}), so it runs on its defaults."),
                    });
                    (None, Vec::new(), Default::default(), Default::default(), Default::default())
                }
                None => (None, Vec::new(), Default::default(), Default::default(), Default::default()),
            };
            prefs::know(boards, settings_file.clone(), cx);
            prefs::know_agents(agents, cx);
            prefs::know_general(general, cx);
            let overridden = std::env::var("OYEZ_VAULT").ok().filter(|vault| !vault.is_empty());
            let vault = settings::locate_vault(overridden.as_deref(), remembered.as_deref(), home.as_deref());
            // Each vault's `.atelier/`, brought over before its spaces and windows are read.
            for path in known.iter().map(|known| known.path.as_path()).chain(vault.as_deref()) {
                if let Err(e) = oyez_core::renamed::carry_state(path) {
                    let name = settings::name_of(path);
                    notes.push(oyez_core::say!("The {name} vault's spaces were not brought over from Atelier: {e}."));
                }
            }
            // This Mac's vaults (§4 Several vaults); OYEZ_VAULT is that vault alone, for this
            // launch, and switching is not remembered.
            match overridden {
                Some(_) => vaults::know(Vec::new(), None, cx),
                None => vaults::know(known, settings_file.clone(), cx),
            }
            let note = (!notes.is_empty()).then(|| notes.join(" \u{b7} "));
            match vault.as_ref().filter(|vault| vault::is_vault(vault)) {
                Some(vault) => {
                    let chrome = cx.new(|cx| window::board_window(vault, note, window, cx));
                    // The others behind it, read off the UI thread.
                    vaults::open_others(cx);
                    // Agents Atelier connected, moved over to oyez, and those connected before
                    // brought up to date; then whether any agent is connected: the status bar
                    // says so while none is.
                    settings_view::keep_agents_connected(cx);
                    chrome
                }
                None => cx.new(|cx| {
                    // OYEZ_VAULT: the vault it makes is for this launch, never remembered (§4).
                    let remember = settings_file.filter(|_| overridden.is_none());
                    window::first_run_window(vault.unwrap_or_default(), remember, home, note, window, cx)
                }),
            }
        })
        .expect("open the main window");
        cx.activate(true);
    });
}
