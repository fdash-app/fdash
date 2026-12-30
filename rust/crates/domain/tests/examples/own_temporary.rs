//! The names of fdash's own temporary items.

use fdash_domain::is_own_temporary_name;

use crate::support::name;

#[test]
fn knows_the_names_of_its_temporary_items() {
    for own in [
        ".fdash-partial-job-1",
        ".fdash-upload-id",
        ".fdash-undo-job-0",
        ".fdash-tmp-0f",
        ".fdash-probe-0f",
    ] {
        assert!(is_own_temporary_name(&name(own)), "{own}");
    }
    for other in [".git", ".fdash", "fdash-tmp-1", "a.fdash-tmp-1"] {
        assert!(!is_own_temporary_name(&name(other)), "{other}");
    }
}
