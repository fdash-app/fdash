//! What a prototype may touch: only the folders its configuration names, never whole drives. The first start gives the
//! home folder to look at, read only, and one folder with sample files to change.

use std::fs;
use std::io;
use std::path::Path;

use fdash_json::Json;

const CONFIG: &str = "fdash.toml";
const SAMPLES: [(&str, &str); 4] = [
    (
        "Readme.txt",
        "Everything in this folder may be changed and deleted.\n",
    ),
    ("Documents/Letter.txt", "Dear reader,\n"),
    ("Documents/List.txt", "milk\nbread\n"),
    (
        "Target/Letter.txt",
        "Another letter, so that a copy has to ask.\n",
    ),
];

/// Makes the data folder when it has no configuration yet; one that is there stays as it is.
pub(crate) fn prepare(state: &Path, home: &Path) -> io::Result<()> {
    fs::create_dir_all(state)?;
    let config = state.join(CONFIG);
    if config.exists() {
        return Ok(());
    }
    let trial = state.join("trial");
    for (name, text) in SAMPLES {
        let file = trial.join(name);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // One that is there may have been changed.
        if !file.exists() {
            fs::write(file, text)?;
        }
    }
    fs::write(config, config_text(&trial, home))
}

fn config_text(trial: &Path, home: &Path) -> String {
    // A JSON string is also a basic string of TOML.
    let text = |path: &Path| Json::from(path.display().to_string()).to_text();
    format!(
        "# What the fdash prototype may see. Only \"trial\" can be changed by it.\n\
         version = 1\n\n\
         [[roots]]\nid = \"trial\"\npath = {}\n\n\
         [[roots]]\nid = \"home\"\npath = {}\nwritable = false\n\n\
         # The prototype does not start without the next two lines.\n\
         [desktop]\ndrives = false\n",
        text(trial),
        text(home)
    )
}

/// The core offers every drive unless its configuration says no, and a prototype must not have them.
pub(crate) fn check(state: &Path) -> Result<(), String> {
    let config = state.join(CONFIG);
    let text = fs::read_to_string(&config)
        .map_err(|error| format!("{} cannot be read: {error}", config.display()))?;
    let lines = text.lines().map(str::trim);
    let mut section = lines
        .skip_while(|line| *line != "[desktop]")
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    if section.any(|line| line == "drives = false") {
        return Ok(());
    }
    Err(format!(
        "{} must say \"drives = false\" below \"[desktop]\"; the prototype does not open whole drives",
        config.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::{check, prepare};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn folder(name: &str) -> PathBuf {
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.test-tmp");
        let folder = tests.join(format!("native-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_first_start_only_lets_the_trial_folder_be_changed() {
        let folder = folder("trial");
        let state = folder.join("state");
        prepare(&state, &folder.join("home")).unwrap();
        check(&state).unwrap();
        let config = fs::read_to_string(state.join("fdash.toml")).unwrap();
        let (trial, home) = config.split_once("id = \"home\"").unwrap();
        assert!(trial.contains("id = \"trial\""));
        assert!(home.contains("writable = false"));
        assert!(state.join("trial/Readme.txt").is_file());

        // The second one leaves everything as it is.
        fs::remove_file(state.join("trial/Readme.txt")).unwrap();
        prepare(&state, &folder).unwrap();
        assert!(!state.join("trial/Readme.txt").exists());
        assert_eq!(
            fs::read_to_string(state.join("fdash.toml")).unwrap(),
            config
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_configuration_with_drives_is_refused() {
        let folder = folder("drives");
        assert!(check(&folder).is_err());
        for config in [
            "version = 1\n",
            "[desktop]\ndrives = true\n",
            "# [desktop]\n# drives = false\n",
            "[desktop]\n# drives = false\n[limits]\ndrives = false\n",
        ] {
            fs::write(folder.join("fdash.toml"), config).unwrap();
            assert!(check(&folder).is_err(), "{config}");
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
