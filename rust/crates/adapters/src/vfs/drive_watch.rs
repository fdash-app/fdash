//! Who is told when the disks change: the system and a late drive tell the one who watches (ADR-0066).

use std::sync::{Arc, Mutex, PoisonError};
use std::{fmt, io};

use fdash_application::ports::{Changed, Watching};
use fdash_domain::{DomainError, DomainErrorCode};

/// Has the system tell of disks that come and go.
pub(super) type Watch = Box<dyn Fn(Changed) -> io::Result<Watching> + Send + Sync>;
/// Who is told, while somebody watches.
pub(super) type Listener = Arc<Mutex<Option<Changed>>>;

/// A watch that has begun; dropping it ends it.
struct Listening {
    listener: Listener,
    /// The watch of the system, which ends with this.
    _system: Watching,
}

impl fmt::Debug for Listening {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Listening")
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        *self.listener.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Has `watch` tell `changed`, and keeps it as the one that a late drive tells.
pub(super) fn listen(
    watch: &Watch,
    listener: &Listener,
    changed: Changed,
) -> Result<Watching, DomainError> {
    let system = watch(Arc::clone(&changed))
        .map_err(|error| DomainError::new(DomainErrorCode::IoError, error.to_string()))?;
    *listener.lock().unwrap_or_else(PoisonError::into_inner) = Some(changed);
    Ok(Box::new(Listening {
        listener: Arc::clone(listener),
        _system: system,
    }))
}

/// Tells whoever watches.
pub(super) fn tell(listener: &Listener) {
    let changed = listener
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(changed) = changed {
        changed();
    }
}
