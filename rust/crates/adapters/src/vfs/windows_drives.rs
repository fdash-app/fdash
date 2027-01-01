//! The drive letters of Windows and what tells that a disk in one changed, from what the system knows without
//! looking at a disk (ADR-0066).

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use fdash_application::ports::{Changed, DrivePlace, Watching};
use fdash_domain::{DomainError, RootId};
use fdash_os::fs::DriveType;

use super::system_drives::{Connected, Identity, hash_of};

/// Which letters are on a bus that their disk is taken from, by the volume that was there: asked once each.
type Buses = Mutex<HashMap<(char, String), bool>>;

type Letters = (
    Vec<DrivePlace>,
    Box<dyn Fn() -> Vec<Connected> + Send + Sync>,
    Box<dyn Fn() -> u64 + Send + Sync>,
);

/// The places `A` to `Z`, what is connected at them and a number that changes with it. The id of a place is the
/// letter, so `C:\Users` is `/c/Users`.
pub(super) fn letters() -> Result<Letters, DomainError> {
    let places = ('A'..='Z').map(|letter| {
        Ok(DrivePlace {
            id: RootId::parse(&letter.to_ascii_lowercase().to_string())?,
            os_path: PathBuf::from(format!(r"{letter}:\")),
            label: format!("{letter}:"),
        })
    });
    let places = places.collect::<Result<Vec<_>, DomainError>>()?;
    let buses = Arc::new(Buses::default());
    let all = places.clone();
    let connected = move || {
        let there = fdash_os::fs::drive_letters().into_iter();
        let there = there.filter_map(|letter| {
            let label = format!("{letter}:");
            let place = all.iter().find(|place| place.label == label)?.clone();
            let removable = is_removable(&buses, letter, fdash_os::fs::drive_type(letter));
            let identity = if removable {
                Identity::OfDisk
            } else {
                Identity::None
            };
            Some(Connected {
                place,
                removable,
                identity,
            })
        });
        there.collect()
    };
    let state = || {
        let there = fdash_os::fs::drive_letters().into_iter();
        let seen: Vec<_> = there
            .map(|letter| {
                let kind = fdash_os::fs::drive_type(letter);
                // A network or optical drive is not asked anything.
                let is_local = kind != DriveType::Other;
                let volume = is_local.then(|| fdash_os::fs::volume_id(letter)).flatten();
                (letter, is_local, volume)
            })
            .collect();
        hash_of(&seen)
    };
    Ok((places, Box::new(connected), Box::new(state)))
}

fn is_removable(buses: &Buses, letter: char, kind: DriveType) -> bool {
    match kind {
        DriveType::Removable => true,
        DriveType::Other => false,
        DriveType::Fixed => {
            // Without a name of the volume (a virtual drive) it is asked every time.
            let Some(volume) = fdash_os::fs::volume_id(letter) else {
                return fdash_os::fs::is_external_bus(letter);
            };
            let mut buses = buses.lock().unwrap_or_else(PoisonError::into_inner);
            let asked = buses.entry((letter, volume));
            *asked.or_insert_with(|| fdash_os::fs::is_external_bus(letter))
        }
    }
}

/// Tells `changed` of every volume that came or went. A card that is changed in its reader and a letter of a
/// network drive are no volumes that come: those show at the next listing of the roots.
pub(super) fn watch(changed: Changed) -> io::Result<Watching> {
    Ok(Box::new(fdash_os::fs::watch_volumes(move || changed())?))
}
