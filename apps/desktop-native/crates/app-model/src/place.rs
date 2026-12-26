//! Where a tab can be: a folder, or the overview of the roots. What lies above it, and its breadcrumbs.

use fdash_domain::{EntryName, VfsPath};

/// A folder; `None` is the roots overview.
pub type Place = Option<VfsPath>;

/// The place above and the name to put the cursor on there; `None` in the roots overview.
pub fn parent_of(place: &Place) -> Option<(Place, Option<EntryName>)> {
    let path = place.as_ref()?;
    if let Some(parent) = path.parent() {
        return Some((Some(parent), path.name().cloned()));
    }
    if let Some(mount) = path.mount() {
        // At the root of an archive: the folder that holds it, the cursor on the archive.
        return Some((mount.source.parent(), mount.source.name().cloned()));
    }
    Some((None, root_name(path)))
}

/// The name of the row of a path's root in the roots overview.
pub fn root_name(path: &VfsPath) -> Option<EntryName> {
    EntryName::parse(&path.root_id().to_string()).ok()
}

/// Whether `ancestor` is `place` or one of the places above it.
pub fn is_within(ancestor: &Place, place: &Place) -> bool {
    let (Some(above), Some(path)) = (ancestor, place) else {
        return ancestor.is_none();
    };
    if above.contains(path) {
        return true;
    }
    let holder = path.mount().and_then(|mount| mount.source.parent());
    holder.is_some_and(|holder| is_within(ancestor, &Some(holder)))
}

/// The trail after a tab went from its trail to `place`: going up keeps the deeper folders in the path row.
pub fn trail_after(trail: &Place, place: &Place) -> Place {
    if is_within(place, trail) {
        trail.clone()
    } else {
        place.clone()
    }
}

/// The folders of a trail from its root down, those of an archive after the folders that hold it.
pub fn trail_places(trail: &Place) -> Vec<VfsPath> {
    let mut places = Vec::new();
    let mut place = trail.clone();
    while let Some(path) = place {
        place = parent_of(&Some(path.clone())).and_then(|(above, _)| above);
        places.push(path);
    }
    places.reverse();
    places
}

/// The text form of a place, as the user types it.
pub fn place_text(place: &Place) -> String {
    let text = place.as_ref().map(ToString::to_string);
    text.unwrap_or_else(|| "/".to_owned())
}

/// The name of a file or a folder; nothing for a root.
pub(crate) fn last_name(path: &VfsPath) -> String {
    path.name().map(ToString::to_string).unwrap_or_default()
}
