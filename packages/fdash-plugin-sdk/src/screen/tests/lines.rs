//! An element is known by the line of the author that writes it, so each method that writes one has to look at its caller.
const WRITERS: [&str; 3] = [
    include_str!("../ui/area.rs"),
    include_str!("../ui/holds.rs"),
    include_str!("../ui/content.rs"),
];

#[test]
fn every_method_that_asks_for_its_caller_is_told_it() {
    let mut count = 0;
    for source in WRITERS {
        for method in source.split("#[track_caller]").skip(1) {
            assert!(method.trim_start().starts_with("pub fn"), "{method}");
        }
        // A method without the attribute stands in the piece of the one before it, or in the first.
        for (at, piece) in source.split("#[track_caller]").enumerate() {
            let asks = piece.matches("Location::caller()").count();
            assert_eq!(asks, usize::from(at > 0), "{piece}");
            count += asks;
        }
    }
    assert!(count > 25, "{count}");
}
