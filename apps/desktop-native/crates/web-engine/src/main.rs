//! `fdash-web-engine`: a web page without a window. Its standard input is the socket to the app
//! (docs/progress/native-web-view-linux.md).

#[cfg(all(target_os = "linux", any(feature = "wpe", feature = "gtk")))]
mod engine;

#[cfg(all(target_os = "linux", any(feature = "wpe", feature = "gtk")))]
fn main() -> Result<(), String> {
    engine::run()
}

#[cfg(not(all(target_os = "linux", any(feature = "wpe", feature = "gtk"))))]
fn main() -> Result<(), String> {
    Err("built without a web engine (features `wpe` and `gtk`, Linux only)".to_owned())
}
