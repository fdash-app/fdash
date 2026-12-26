//! What the app and the program with the web engine in it tell each other, and the link between them. The engine is a
//! process of its own, so that its crash is not the app's, and so that the app starts where no engine is installed.
//!
//! The link is one Unix socket, the standard input of the engine: frames `length, kind, body`, and a descriptor of
//! shared memory beside [`FromEngine::Memory`]. Pictures of the page lie in that memory and never pass the socket.
#![cfg(target_os = "linux")]

mod bytes;
mod link;
#[expect(unsafe_code, reason = "shared memory is mapped by hand")]
mod memory;
mod message;

pub use link::{Receiver, Sender, pair};
pub use memory::Memory;
pub use message::{
    Answer, FromEngine, Look, Modifiers, Pointer, PointerKind, Request, ToEngine, View,
};
