//! Where the core and its data are when nobody says: a data folder of the prototype's own, never that of the installed
//! app, and an executable beside the app's or in this repository.

use std::env::consts::EXE_SUFFIX;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::process::CoreSetup;
use crate::trial;

/// The data folder of the installed fdash, which this app never opens.
const INSTALLED: &str = "fdash";
const OWN: &str = "fdash-native-prototype";

impl CoreSetup {
    /// `FDASH_SERVER`, `FDASH_NATIVE_DATA`, `FDASH_APP_DIR` and `FDASH_NODE` name what is not in its usual place. The
    /// first start makes the data folder with a configuration that is safe to try (`trial.rs`).
    pub fn from_environment(version: &str) -> Result<Self, String> {
        let named = |name: &str| std::env::var_os(name);
        let (home_dir, state_dir) = folders(named)?;
        let app = std::env::current_exe().map_err(|error| error.to_string())?;
        let executable = named("FDASH_SERVER").map(PathBuf::from);
        let executable = executable
            .or_else(|| core_near(&app))
            .ok_or("fdash-server is not beside the app; name it in FDASH_SERVER")?;
        trial::prepare(&state_dir, &home_dir)
            .map_err(|error| format!("{} cannot be prepared: {error}", state_dir.display()))?;
        Ok(Self {
            executable,
            app_dir: named("FDASH_APP_DIR").map_or_else(|| state_dir.join("app"), PathBuf::from),
            state_dir,
            home_dir,
            node: std::env::var("FDASH_NODE").unwrap_or_else(|_| "node".to_owned()),
            version: version.to_owned(),
        })
    }
}

/// The home folder and the data folder.
fn folders(named: impl Fn(&str) -> Option<OsString>) -> Result<(PathBuf, PathBuf), String> {
    let folder = |name: &str| named(name).map(PathBuf::from);
    let home = folder("USERPROFILE").filter(|_| cfg!(windows));
    let home = home
        .or_else(|| folder("HOME"))
        .ok_or("there is no home folder")?;
    let data = folder(if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_CONFIG_HOME"
    });
    let data = data.unwrap_or_else(|| home.join(".config"));
    let own = folder("FDASH_NATIVE_DATA").unwrap_or_else(|| data.join(OWN));
    let own = std::path::absolute(&own).map_err(|error| error.to_string())?;
    if is_below(&own, &data.join(INSTALLED)) {
        let own = own.display();
        return Err(format!(
            "{own} belongs to the installed fdash; name another folder in FDASH_NATIVE_DATA"
        ));
    }
    Ok((home, own))
}

/// Without a look at the disk, and with names as Windows compares them.
fn is_below(path: &Path, folder: &Path) -> bool {
    let lowered = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lowered(path).starts_with(lowered(folder))
}

/// Beside the app, else the release build of the repository the app was built in.
fn core_near(app: &Path) -> Option<PathBuf> {
    let name = format!("fdash-server{EXE_SUFFIX}");
    let beside = app.parent().map(|folder| folder.join(&name));
    // The folder of `pnpm build:rust`.
    let built = app
        .ancestors()
        .map(|folder| folder.join("rust/target/ship/release").join(&name));
    beside.into_iter().chain(built).find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::folders;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    fn state(own: Option<PathBuf>) -> Result<PathBuf, String> {
        let base = std::env::current_dir().unwrap();
        let named = |name: &str| match name {
            "FDASH_NATIVE_DATA" => own.clone().map(OsString::from),
            "APPDATA" | "XDG_CONFIG_HOME" => Some(base.join("Data").into()),
            _ => Some(base.join("home").into()),
        };
        folders(named).map(|(_, state)| state)
    }

    #[test]
    fn has_a_data_folder_of_its_own() {
        let base = std::env::current_dir().unwrap();
        let state = state(None).unwrap();
        assert_eq!(state, base.join("Data/fdash-native-prototype"));
        assert!(!state.starts_with(base.join("Data/fdash")));
    }

    #[test]
    fn refuses_the_data_of_the_installed_app() {
        let base = std::env::current_dir().unwrap();
        for own in ["Data/fdash", "Data/fdash/core", "Data/FDash/deeper/still"] {
            assert!(state(Some(base.join(own))).is_err(), "{own}");
        }
        assert!(state(Some(PathBuf::from("Data/fdash"))).is_err());
        let other = Path::new("Data/fdash-other");
        assert_eq!(state(Some(other.to_owned())).unwrap(), base.join(other));
    }
}
