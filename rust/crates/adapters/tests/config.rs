//! The configuration: the file, its defaults and the variables that override it.

#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test prepares files and ends where its setup is wrong"
)]

use std::path::PathBuf;

use fdash_adapters::config::{ConfigSource, load_config, to_instance_config};
use fdash_application::InstanceConfig;
use fdash_contracts::{FdashConfig, Wire};
use tempfile::TempDir;

struct Setup {
    folder: TempDir,
}

impl Setup {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    fn with_file(content: &str) -> Self {
        let test = Self::new();
        test.write(content);
        test
    }

    fn file(&self) -> PathBuf {
        self.folder.path().join("fdash.toml")
    }

    fn write(&self, text: &str) {
        std::fs::write(self.file(), text).unwrap();
    }

    /// The configuration, or the message for the operator.
    fn load(&self, env: &[(&str, &str)]) -> Result<FdashConfig, String> {
        let env = |name: &str| {
            let found = env.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        };
        let source = ConfigSource {
            file: &self.file(),
            env: &env,
        };
        load_config(&source).map_err(|error| error.to_string())
    }
}

#[test]
fn it_reads_the_file_and_fills_defaults() {
    let config = Setup::with_file("version = 1\n").load(&[]).unwrap();
    let server = r#"{"host":"127.0.0.1","port":8080,"publicUrl":null,"logLevel":"info"}"#;
    assert_eq!(config.server.to_json_text(), server);
    assert_eq!(Setup::new().load(&[]), Ok(config));
}

#[test]
fn a_file_without_a_version_is_version_1_and_a_newer_one_is_refused() {
    let test = Setup::with_file("[server]\nport = 9000\n");
    let legacy = test.load(&[]).unwrap();
    test.write("version = 1\n[server]\nport = 9000\n");
    assert_eq!(test.load(&[]), Ok(legacy));
    test.write("version = 2\n");
    let newer = test.load(&[]).unwrap_err();
    let expected = "has version 2; this fdash build reads version 1 and older";
    assert!(newer.ends_with(expected), "{newer}");
}

#[test]
fn environment_variables_override_single_keys() {
    let test = Setup::with_file("[server]\nport = 9000\n");
    let env = [
        ("FDASH_HOST", "0.0.0.0"),
        ("FDASH_PORT", "8081"),
        ("FDASH_PUBLIC_URL", "https://files.example.org"),
        ("FDASH_LOG_LEVEL", "debug"),
    ];
    let expected = concat!(
        r#"{"host":"0.0.0.0","port":8081,"#,
        r#""publicUrl":"https://files.example.org","logLevel":"debug"}"#
    );
    let server = |env: &[(&str, &str)]| test.load(env).unwrap().server;
    assert_eq!(server(&env).to_json_text(), expected);
    assert_eq!(server(&[]).port, 9000);
}

/// What fdash works with is not set in the file (ADR-0064).
#[test]
fn an_invalid_configuration_names_the_file_and_every_problem() {
    let test = Setup::with_file("srever = {}\n[[roots]]\nid = 'media'\npath = '/m'\n");
    let message = test.load(&[]).unwrap_err();
    let file = test.file().display().to_string();
    for part in [file.as_str(), "roots", "srever"] {
        assert!(message.contains(part), "{message}");
    }
}

#[test]
fn broken_toml_is_refused_with_the_file_and_the_place() {
    let test = Setup::with_file("version = 1\nkey = [unclosed\n");
    let message = test.load(&[]).unwrap_err();
    let expected = format!("{} is not valid TOML: ", test.file().display());
    assert!(message.starts_with(&expected), "{message}");
    assert!(message.contains("at line 2 column"), "{message}");
}

#[test]
fn a_port_that_is_no_whole_number_is_refused() {
    for port in ["eighty", "80.5", "inf"] {
        let message = Setup::new().load(&[("FDASH_PORT", port)]).unwrap_err();
        let expected = format!("FDASH_PORT must be an integer, got '{port}'");
        assert_eq!(message, expected);
    }
}

#[test]
fn the_core_sees_the_limit_of_written_files_in_bytes() {
    let config = Setup::new().load(&[]).unwrap();
    let instance = to_instance_config(&config);
    assert_eq!(instance.jobs.max_write_file_bytes, 1024 * 1024);
    assert_eq!(instance, InstanceConfig::default());
}

#[test]
fn the_core_hears_that_file_calls_must_not_block() {
    let test = Setup::with_file("[jobs]\nsynchronousFileCalls = false\n");
    let config = test.load(&[]).unwrap();
    assert!(!to_instance_config(&config).jobs.synchronous_file_calls);
}

#[test]
fn the_core_hears_how_long_to_keep_unsaved_changes() {
    let test = Setup::with_file("[changes]\nkeepDays = 7\n");
    let config = test.load(&[]).unwrap();
    assert_eq!(to_instance_config(&config).changes.keep_days, 7);
    let none = Setup::with_file("[changes]\nkeepDays = 0\n");
    assert!(none.load(&[]).is_err());
}
