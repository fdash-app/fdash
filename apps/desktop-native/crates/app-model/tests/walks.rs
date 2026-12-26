//! Random walks through the workspace end where web-core's workspace ends (`shared/vectors.json`).

#![expect(clippy::unwrap_used, reason = "tests")]

mod support;

use fdash_app_model::{MarkMode, Panel, RowName, Side, Sort, SortKey, Tab, ViewOptions, Workspace};
use support::{Vector, name_of, place_of, vectors};

fn row_name(value: &Vector) -> Option<RowName> {
    let text = value.text()?;
    Some(if text == ".." {
        RowName::Parent
    } else {
        RowName::Entry(name_of(&text))
    })
}

fn side(value: &Vector) -> Side {
    if value.number() == Some(0.0) {
        Side::Left
    } else {
        Side::Right
    }
}

fn new_tab(value: &Vector) -> Option<Tab> {
    let id = value.get("id").text()?;
    Some(Tab::of_folder(
        id,
        place_of(&value.get("location")),
        ViewOptions::default(),
        None,
    ))
}

fn apply(workspace: &mut Workspace, action: &Vector) {
    let id = action.get("tabId").text().unwrap_or_default();
    let replacement = new_tab(&action.get("replacement"));
    match action.get("type").text().unwrap().as_str() {
        "focusPanel" => workspace.active = side(&action.get("panel")),
        "openTab" => {
            let background = action.get("background").is_true();
            workspace.open(
                side(&action.get("panel")),
                new_tab(action).unwrap(),
                background,
            );
        }
        "closeTab" => {
            workspace.close(&id, replacement);
        }
        "closeOtherTabs" => workspace.close_others(&id),
        "duplicateTab" => {
            workspace.duplicate(&id, action.get("id").text().unwrap());
        }
        "moveTab" => {
            let slot = action.get("slot");
            let index = slot.get("index").number().unwrap() as usize;
            workspace.move_to(&id, side(&slot.get("panel")), index, replacement);
        }
        "activateTab" => workspace.activate(&id),
        "setLocked" => workspace.set_locked(&id, action.get("locked").is_true()),
        "swapPanels" => workspace.swap(),
        "navigate" => {
            let cursor = row_name(&action.get("cursor"));
            workspace.navigate(|tab| tab.go(place_of(&action.get("location")), cursor, false));
        }
        "back" => workspace.navigate(|tab| tab.go_back()),
        "forward" => workspace.navigate(|tab| tab.go_forward()),
        "setCursor" => workspace.set_cursor(workspace.active, row_name(&action.get("name"))),
        "select" => {
            let mode = match action.get("mode").text().unwrap().as_str() {
                "replace" => MarkMode::Replace,
                "add" => MarkMode::Add,
                "remove" => MarkMode::Remove,
                _ => MarkMode::Toggle,
            };
            let names = action.get("names").items();
            let names = names
                .iter()
                .filter_map(row_name)
                .filter_map(|name| name.entry().cloned());
            workspace
                .folder_mut(workspace.active)
                .unwrap()
                .mark(names, mode);
        }
        "setSort" => {
            let sort = action.get("sort");
            workspace.folder_mut(workspace.active).unwrap().options.sort = Sort {
                key: SortKey::from_text(&sort.get("key").text().unwrap()).unwrap(),
                descending: sort.get("dir").text().unwrap() == "desc",
            };
        }
        "setShowHidden" => {
            let folder = workspace.folder_mut(workspace.active).unwrap();
            folder.options.show_hidden = action.get("showHidden").is_true();
        }
        other => unreachable!("{other}"),
    }
}

fn assert_same(workspace: &Workspace, expected: &Vector, step: &str) {
    assert_eq!(
        workspace.active,
        side(&expected.get("activePanel")),
        "{step}"
    );
    for (side, expected) in Side::BOTH.into_iter().zip(expected.get("panels").items()) {
        let panel = workspace.panel(side);
        assert_eq!(
            Some(panel.active().id.clone()),
            expected.get("activeTabId").text(),
            "{step}"
        );
        let tabs = expected.get("tabs").items();
        assert_eq!(panel.tabs().len(), tabs.len(), "{step}");
        for (tab, expected) in panel.tabs().iter().zip(tabs) {
            let folder = tab.folder().unwrap();
            let mut marked: Vec<String> = folder.marked.iter().map(ToString::to_string).collect();
            marked.sort();
            let selection = expected.get("selection").items();
            let selection: Vec<String> = selection.iter().filter_map(Vector::text).collect();
            assert_eq!(Some(tab.id.clone()), expected.get("id").text(), "{step}");
            assert_eq!(tab.locked, expected.get("locked").is_true(), "{step}");
            assert_eq!(folder.place, place_of(&expected.get("location")), "{step}");
            assert_eq!(folder.trail, place_of(&expected.get("trail")), "{step}");
            assert_eq!(
                Some(folder.back.len() as f64),
                expected.get("back").number(),
                "{step}"
            );
            assert_eq!(
                Some(folder.forward.len() as f64),
                expected.get("forward").number(),
                "{step}"
            );
            assert_eq!(folder.cursor, row_name(&expected.get("cursor")), "{step}");
            assert_eq!(marked, selection, "{step}");
            assert_eq!(
                folder.options.show_hidden,
                expected.get("showHidden").is_true(),
                "{step}"
            );
            let sort = expected.get("sort");
            assert_eq!(
                Some(folder.options.sort.key.as_str().to_owned()),
                sort.get("key").text()
            );
            assert_eq!(
                folder.options.sort.descending,
                sort.get("dir").text().unwrap() == "desc"
            );
        }
    }
}

#[test]
fn a_workspace_changes_as_in_the_web_app() {
    let walks = vectors().get("walks").items();
    assert!(!walks.is_empty());
    for (number, walk) in walks.iter().enumerate() {
        let start = |id: &str| {
            Panel::new(Tab::of_folder(
                id.to_owned(),
                None,
                ViewOptions::default(),
                None,
            ))
        };
        let mut workspace = Workspace::new(start("l"), start("r"));
        for (index, step) in walk.items().iter().enumerate() {
            let action = step.get("action");
            apply(&mut workspace, &action);
            assert_same(
                &workspace,
                &step.get("state"),
                &format!("walk {number}, step {index}: {action:?}"),
            );
        }
    }
}
