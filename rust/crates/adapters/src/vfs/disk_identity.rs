//! The root id of a disk that is taken out, made from the identity of its file system (ADR-0066).

use std::collections::HashMap;

use fdash_domain::RootId;

/// What every such id begins with.
const PREFIX: &str = "usb-";

/// The digits kept of an identity: a root id has at most 32 characters.
const DIGITS: usize = 28;

/// `usb-1a2b3c4d` from `1A2B-3C4D`; none for a text that is no number of a file system.
pub(super) fn identity_id(identity: &str) -> Option<RootId> {
    let digits: String = identity.chars().filter(|one| *one != '-').collect();
    let is_number = !digits.is_empty() && digits.chars().all(|one| one.is_ascii_hexdigit());
    if !is_number || digits.chars().all(|one| one == '0') {
        return None;
    }
    let kept: String = digits.chars().take(DIGITS).collect();
    RootId::parse(&format!("{PREFIX}{}", kept.to_ascii_lowercase())).ok()
}

/// Whether the id is one that [`identity_id`] makes.
pub(super) fn is_identity_id(id: &RootId) -> bool {
    let digits = id.as_str().strip_prefix(PREFIX);
    digits.is_some_and(|digits| identity_id(digits).as_ref() == Some(id))
}

/// The ids of the disks that are there: each the one of its identity, else the one of its place. Of two with one
/// identity, as a stick and its clone, the one that had the id keeps it and the other has that of its place.
/// `held` says which place had which identity the last time, and is updated.
pub(super) fn assign(
    found: &[(RootId, Option<RootId>)],
    held: &mut HashMap<RootId, RootId>,
) -> Vec<RootId> {
    let keeps = |(place, identity): &(RootId, Option<RootId>)| {
        identity
            .as_ref()
            .is_some_and(|id| held.get(id) == Some(place))
    };
    let mut taken: HashMap<RootId, RootId> = found
        .iter()
        .filter(|one| keeps(one))
        .filter_map(|(place, identity)| Some((identity.clone()?, place.clone())))
        .collect();
    let ids = found.iter().map(|(place, identity)| {
        let Some(identity) = identity else {
            return place.clone();
        };
        let holder = taken
            .entry(identity.clone())
            .or_insert_with(|| place.clone());
        if holder == place {
            identity.clone()
        } else {
            place.clone()
        }
    });
    let ids = ids.collect();
    *held = taken;
    ids
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use fdash_domain::RootId;

    use super::{assign, identity_id, is_identity_id};

    fn id(id: &str) -> RootId {
        RootId::parse(id).unwrap()
    }

    #[test]
    fn makes_an_id_from_the_number_of_a_file_system() {
        assert_eq!(identity_id("1A2B-3C4D"), Some(id("usb-1a2b3c4d")));
        assert_eq!(identity_id("1a2b3c4d"), Some(id("usb-1a2b3c4d")));
        let long = identity_id("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0").unwrap();
        assert_eq!(long, id("usb-0f1e2d3c4b5a69788796a5b4c3d2"));
        for none in ["", "0000-0000", "disk one"] {
            assert_eq!(identity_id(none), None, "{none}");
        }
        assert!(is_identity_id(&long));
        for other in ["e", "filesystem", "usb-stick", "usb-"] {
            assert!(!is_identity_id(&id(other)), "{other}");
        }
    }

    #[test]
    fn the_disk_that_had_an_identity_keeps_it() {
        let stick = || identity_id("1234-5678");
        let mut held = HashMap::new();
        let found = [(id("f"), stick())];
        assert_eq!(assign(&found, &mut held), [id("usb-12345678")]);
        // Its clone comes, at a letter before it.
        let both = [(id("e"), stick()), (id("f"), stick())];
        assert_eq!(assign(&both, &mut held), [id("e"), id("usb-12345678")]);
        // The first goes: the clone is the stick now.
        let clone = [(id("e"), stick())];
        assert_eq!(assign(&clone, &mut held), [id("usb-12345678")]);
        // Both new at once: the first in the list.
        held.clear();
        assert_eq!(assign(&both, &mut held), [id("usb-12345678"), id("f")]);
        assert_eq!(assign(&[(id("c"), None)], &mut held), [id("c")]);
    }
}
