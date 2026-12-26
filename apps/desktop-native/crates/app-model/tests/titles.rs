//! Titles of tabs, against what web-core answers.

mod support;

use fdash_app_model::{place_text, tab_titles};
use support::{place_of, vectors};

#[test]
fn equal_names_show_their_paths() {
    let cases = vectors().get("titles").items();
    assert!(cases.len() >= 5);
    for case in cases {
        let chain = |place: &support::Vector| match place_of(place) {
            None => vec!["Roots".to_owned()],
            place => place_text(&place)
                .split('/')
                .skip(1)
                .map(str::to_owned)
                .collect(),
        };
        let chains: Vec<Vec<String>> = case.get("locations").items().iter().map(chain).collect();
        for (title, expected) in tab_titles(&chains).iter().zip(case.get("titles").items()) {
            let text = |key: &str| expected.get(key).text().unwrap();
            assert_eq!(title.name, text("name"));
            assert_eq!(title.start, text("start"));
            assert_eq!(title.middle, text("middle"));
            assert_eq!(title.title, text("title"));
        }
    }
}
