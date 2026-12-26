//! Starting the core's process.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command};

/// Which core to start and where its data are.
#[derive(Debug, Clone)]
pub struct CoreSetup {
    /// The executable `fdash-server`.
    pub executable: PathBuf,
    /// Settings, jobs and the configuration `fdash.yaml`.
    pub state_dir: PathBuf,
    /// Where the plugins that come with the app are.
    pub app_dir: PathBuf,
    pub home_dir: PathBuf,
    /// Runs plugins written in JavaScript.
    pub node: String,
    pub version: String,
}

/// What the core sees of the environment, as in the Electron app; `PATH` finds Node where no other is named.
const VARIABLES: [&str; 11] = [
    "FDASH_LOG_LEVEL",
    "RUST_BACKTRACE",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "COMPUTERNAME",
    "TEMP",
    "TMP",
    "TMPDIR",
    "TZ",
    "PATH",
];

/// A started core with its input and its output.
pub(crate) struct Started {
    pub core: Child,
    pub input: Box<dyn Write + Send>,
    pub output: Box<dyn Read + Send>,
}

pub(crate) fn start(setup: &CoreSetup) -> Result<Started, String> {
    crate::trial::check(&setup.state_dir)?;
    let mut command = Command::new(&setup.executable);
    command.arg("desktop").env_clear().envs(
        VARIABLES
            .iter()
            .filter_map(|name| Some((name, std::env::var_os(name)?))),
    );
    spawn(command)
        .map_err(|error| format!("{} cannot be started: {error}", setup.executable.display()))
}

#[cfg(windows)]
fn spawn(mut command: Command) -> io::Result<Started> {
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;
    /// The core is a console program; without this Windows would open a window for it.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
    let mut core = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let no_pipe = || io::Error::other("it has no pipes");
    let input = Box::new(core.stdin.take().ok_or_else(no_pipe)?);
    let output = Box::new(core.stdout.take().ok_or_else(no_pipe)?);
    Ok(Started {
        core,
        input,
        output,
    })
}

/// The core takes only sockets for its link here, which is what Node gives to a child.
#[cfg(unix)]
fn spawn(mut command: Command) -> io::Result<Started> {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    let (input, core_input) = UnixStream::pair()?;
    let (output, core_output) = UnixStream::pair()?;
    command
        .stdin(OwnedFd::from(core_input))
        .stdout(OwnedFd::from(core_output));
    Ok(Started {
        core: command.spawn()?,
        input: Box::new(input),
        output: Box::new(output),
    })
}
