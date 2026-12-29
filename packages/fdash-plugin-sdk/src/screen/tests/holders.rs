//! What a line, a bar and a menu take is what the contract says of them (`screen-holders.ts`), as in the SDK for TypeScript.
use std::collections::BTreeSet;

const CONTRACT: &str = include_str!("../../../../contracts/src/screens/screen-holders.ts");
const HOLDS: &str = include_str!("../ui/holds.rs");

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let inside = text.split_once(before).unwrap().1;
    inside.split_once(after).unwrap().0
}

/// The elements that the parts of `holds!` add.
fn elements_of(part: &str) -> &[&str] {
    match part {
        "text" | "title" => &["text"],
        "text_place" => &["textPlace"],
        "fields" => &["textField"],
        "choices" => &["checkbox", "select", "filter"],
        "button" => &["button"],
        "menu" => &["menu"],
        "link" => &["link"],
        "spacer" => &["spacer"],
        "progress" => &["progress"],
        "image" => &["image"],
        _ => panic!("What does '{part}' add?"),
    }
}

#[test]
fn a_line_a_bar_and_a_menu_take_what_the_contract_says() {
    // The separator is a method of the menu alone.
    for (holder, own, besides) in [
        ("LINE", "Line", None),
        ("BAR", "Bar", None),
        ("MENU", "MenuItems", Some("separator")),
    ] {
        let said = between(CONTRACT, &format!("SCREEN_{holder}_PARTS = ["), "]");
        let said: BTreeSet<_> = said.split('"').skip(1).step_by(2).collect();
        let parts = between(HOLDS, &format!("\nholds!({own}: "), ");");
        let taken: BTreeSet<_> = parts
            .split_whitespace()
            .flat_map(elements_of)
            .copied()
            .chain(besides)
            .collect();
        assert_eq!(taken, said, "{holder}");
    }
}
