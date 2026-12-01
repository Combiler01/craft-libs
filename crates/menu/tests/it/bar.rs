//! The in-window bar's own rules over the model.

use craft_host::target::Os;
use craft_menu::bar::{is_focused, is_open};
use craft_menu::{Item, Menu, MenuBar, MenuBarUi, Node};
use craft_ui::buttons::Button;
use craft_ui::contract::Show as _;
use craft_ui::contract::Tracked;
use craft_ui::runtime::focus::{FocusTarget, request};
use craft_ui::runtime::frame::take_output;
use craft_ui::testing::{Fixture, trial};
use egui::{Key, Modifiers};
use std::cell::Cell;
use std::rc::Rc;

/// A submenu the app disables stays greyed and never opens, though its rows could be chosen
/// (Open Recent with a placeholder row while the app keeps no recent files).
#[trial]
fn a_disabled_submenu_is_greyed_and_does_not_open() {
    let bar = Tracked::new(MenuBar::new(vec![Menu::new(
        "File",
        vec![
            Node::submenu("Open Recent", vec![Item::new("file.recent.a", "notes.txt").into()]).enabled(false),
            Node::submenu("Export", vec![Item::new("file.export.pdf", "PDF").into()]),
        ],
    )]));
    let mut fixture = Fixture::new(move |ui| {
        MenuBarUi::new(&bar).show(ui);
    });
    // The in-window bar's rules; a Mac's menus are in the system bar.
    fixture.os(Os::Linux);
    fixture.settle();
    let Some(file) = fixture.by_label("File") else { panic!("the bar shows File") };
    fixture.click(&file).settle();
    let Some(recent) = fixture.by_label("Open Recent") else { panic!("File shows Open Recent") };
    let Some(export) = fixture.by_label("Export") else { panic!("File shows Export") };
    assert!(fixture.tree().is_disabled_key(recent.node), "the disabled submenu is greyed");
    assert!(!fixture.tree().is_disabled_key(export.node), "its enabled sibling is not");
    fixture.click(&recent).settle();
    assert!(fixture.by_label("notes.txt").is_none(), "a click does not open it");
    fixture.click(&export).settle();
    assert!(fixture.by_label("PDF").is_some(), "the enabled one opens");
}

fn collapsed_rig() -> (Fixture, egui::Id) {
    let button = Rc::new(Cell::new(None));
    let seen_button = Rc::clone(&button);
    let bar = Tracked::new(MenuBar::new(vec![
        Menu::new("File", vec![Item::new("file.new", "New").into(), Item::new("file.exit", "Exit").into()]),
        Menu::new("Edit", vec![Item::new("edit.copy", "Copy").into()]),
    ]));
    let mut fixture = Fixture::new(move |ui| {
        MenuBarUi::new(&bar).collapsed(true).show(ui);
        let btn = Button::new("Canvas").show(ui);
        seen_button.set(Some(btn.response.id));
    });
    fixture.os(Os::Linux);
    fixture.settle();
    let canvas_id = button.get().expect("the button ran");
    (fixture, canvas_id)
}

#[trial]
fn collapsed_bar_shows_one_menu_button_and_reports_open_and_focused_state() {
    let (mut fixture, _) = collapsed_rig();
    assert!(fixture.by_label("Menu").is_some(), "collapsed bar shows a single Menu button");
    assert!(fixture.by_label("File").is_none(), "top-level File title is hidden until Menu opens");
    assert!(!is_open(fixture.ctx()), "is_open starts false");
    assert!(!is_focused(fixture.ctx()), "is_focused starts false");

    let menu = fixture.by_label("Menu").expect("Menu button");
    fixture.click(&menu).settle();
    assert!(is_open(fixture.ctx()), "is_open is true while Menu popup is open");
    assert!(fixture.by_label("File").is_some() && fixture.by_label("Edit").is_some(), "Menu popup lists top-level menus");

    fixture.key(Key::Escape, Modifiers::NONE).settle();
    assert!(!is_open(fixture.ctx()), "Escape closes Menu popup and clears is_open");
}

#[trial]
fn collapsed_bar_keyboard_focus_down_alt_tap_and_mnemonics() {
    let (mut fixture, canvas_id) = collapsed_rig();

    // F10 focuses Menu; second F10 releases focus back to the canvas button.
    request(fixture.ctx(), FocusTarget::Id(canvas_id));
    fixture.settle();
    fixture.key(Key::F10, Modifiers::NONE).settle();
    assert!(is_focused(fixture.ctx()), "F10 focuses the collapsed Menu button");
    assert!(!is_open(fixture.ctx()), "F10 alone does not open the popup");
    fixture.key(Key::F10, Modifiers::NONE).settle();
    assert_eq!(fixture.focused_stop().map(|(id, _)| id), Some(canvas_id), "second F10 releases focus from Menu");

    // F10 then ArrowDown opens the Menu popup.
    fixture.key(Key::F10, Modifiers::NONE).settle();
    fixture.key(Key::ArrowDown, Modifiers::NONE).settle();
    assert!(is_open(fixture.ctx()), "ArrowDown opens the focused Menu popup");
    assert!(fixture.by_label("File").is_some(), "File submenu row is visible");
    fixture.key(Key::Escape, Modifiers::NONE).settle();
    assert!(!is_open(fixture.ctx()));

    // Lone Alt tap focuses Menu; ArrowDown opens it.
    fixture.hold(Modifiers::ALT).settle();
    fixture.hold(Modifiers::NONE).settle();
    assert!(is_focused(fixture.ctx()), "Alt tap focuses Menu");
    fixture.key(Key::ArrowDown, Modifiers::NONE).settle();
    assert!(is_open(fixture.ctx()), "Alt tap then ArrowDown opens Menu popup");
    fixture.key(Key::Escape, Modifiers::NONE).settle();
    assert!(!is_open(fixture.ctx()));

    // Alt+F opens Menu and the File submenu directly; pressing N runs New and closes the menu.
    fixture.key(Key::F, Modifiers::ALT).settle();
    assert!(is_open(fixture.ctx()), "Alt+F opens the collapsed Menu");
    assert!(fixture.by_label("New").is_some(), "Alt+F opens the File submenu directly");
    let _ = take_output(fixture.ctx());
    fixture.type_key(Key::N, "n");
    let fired: Vec<_> = take_output(fixture.ctx()).fired.into_iter().map(|f| f.command.id).collect();
    assert_eq!(fired, ["file.new"], "mnemonic N runs New inside the opened File submenu");
    fixture.settle();
    assert!(!is_open(fixture.ctx()), "running an item closes the menu");

    // F10 then plain F opens Menu and File submenu.
    fixture.key(Key::F10, Modifiers::NONE).settle();
    fixture.type_key(Key::F, "f").settle();
    assert!(is_open(fixture.ctx()) && fixture.by_label("New").is_some(), "F10 then F opens File submenu");
    fixture.key(Key::Escape, Modifiers::NONE).settle();
    fixture.key(Key::Escape, Modifiers::NONE).settle();
    assert!(!is_open(fixture.ctx()));

    // F10 then Tab leaves Menu focus so a later plain F does not open File.
    fixture.key(Key::F10, Modifiers::NONE).settle();
    assert!(is_focused(fixture.ctx()));
    fixture.key(Key::Tab, Modifiers::NONE).settle();
    assert!(!is_focused(fixture.ctx()), "Tab clears Menu focus");
    fixture.type_key(Key::F, "f").settle();
    assert!(!is_open(fixture.ctx()), "plain F after Tab does not open Menu");
}
