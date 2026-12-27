//! WebKit with a surface that shows nothing: the finished pictures of the page go to the app. Everything but the surface
//! is the same for both builds of WebKit, WPE and GTK.

#[cfg(not(feature = "wpe"))]
#[path = "gtk/mod.rs"]
mod surface;
#[cfg(feature = "wpe")]
#[path = "wpe/mod.rs"]
mod surface;

mod page;
mod pictures;

use std::cell::RefCell;
use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;

use fdash_web_engine::{Receiver, Sender, ToEngine};

use page::Page;

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

pub fn run() -> Result<(), String> {
    let input = std::io::stdin().as_fd().try_clone_to_owned();
    let socket = UnixStream::from(input.map_err(|error| error.to_string())?);
    // WebKit's processes inherit the standard input. With the socket there the app would not notice that we crashed.
    let nothing = std::fs::File::open("/dev/null").map_err(|error| error.to_string())?;
    rustix::stdio::dup2_stdin(&nothing).map_err(|error| error.to_string())?;
    let other = socket.try_clone().map_err(|error| error.to_string())?;
    let (sender, mut receiver) = (Sender::new(socket), Receiver::new(other));
    let main = glib::MainLoop::new(None, false);
    let ends = main.clone();
    std::thread::spawn(move || {
        while let Ok((message, _)) = receiver.receive_to_engine() {
            let sender = sender.clone();
            glib::MainContext::default().invoke(move || act(message, sender));
        }
        // The app is gone, or closed the page.
        ends.quit();
    });
    main.run();
    // WebKit ends its processes when their sockets close; nothing is kept that would have to be saved.
    std::process::exit(0)
}

fn act(message: ToEngine, sender: Sender) {
    PAGE.with_borrow_mut(|page| match (message, page) {
        (ToEngine::Open((view, look)), page @ None) => match Page::open(sender, view, look) {
            Ok(opened) => *page = Some(opened),
            Err(error) => stop(&error),
        },
        (message, Some(page)) => page.act(message),
        (_, None) => {}
    });
}

#[expect(clippy::print_stderr, reason = "the app reads it")]
fn stop(error: &str) -> ! {
    eprintln!("fdash-web-engine: {error}");
    std::process::exit(1)
}
