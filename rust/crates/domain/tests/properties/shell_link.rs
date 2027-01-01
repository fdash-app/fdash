//! No bytes make the reading of a shortcut fail.

use fdash_domain::folder_shortcut;
use proptest::prelude::*;

/// The start of a shortcut to a folder with a `LinkInfo`, so that what follows is read as one.
fn folder_start(id_list: bool) -> Vec<u8> {
    let mut bytes = vec![
        0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
    ];
    bytes.extend([if id_list { 3 } else { 2 }, 0, 0, 0, 0x10, 0, 0, 0]);
    bytes.resize(0x4c, 0);
    bytes
}

proptest! {
    #[test]
    fn any_bytes(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        prop_assert!(folder_shortcut(&bytes).is_empty() || bytes.len() > 0x4c);
    }

    #[test]
    fn any_bytes_after_a_good_start(
        id_list in any::<bool>(),
        // Small numbers, so that offsets and sizes often point into what there is.
        rest in prop::collection::vec(prop_oneof![0u8..64, Just(0), any::<u8>()], 0..256),
    ) {
        let bytes = [folder_start(id_list), rest].concat();
        for path in folder_shortcut(&bytes) {
            let text = path.text(&|_| None);
            prop_assert!(text.is_none_or(|text| !text.is_empty() && text.len() < 4 * bytes.len()));
        }
    }
}
