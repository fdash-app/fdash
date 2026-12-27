//! The socket between the app and the engine.

use std::io::{self, IoSlice, IoSliceMut, Read as _, Write as _};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, PoisonError};

use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};

const HEAD: usize = 5;
/// The longest message: an answer with a part of a file. Pictures lie in shared memory.
const LONGEST: u32 = 64 * 1024 * 1024;

/// Both ends of a new link.
pub fn pair() -> io::Result<(UnixStream, UnixStream)> {
    UnixStream::pair()
}

#[derive(Clone)]
pub struct Sender(Arc<Mutex<UnixStream>>);

impl Sender {
    pub fn new(socket: UnixStream) -> Self {
        Self(Arc::new(Mutex::new(socket)))
    }

    pub fn send(
        &self,
        (kind, body): (u8, Vec<u8>),
        beside: Option<BorrowedFd<'_>>,
    ) -> io::Result<()> {
        let length = u32::try_from(body.len()).map_err(io::Error::other)?;
        let mut head = length.to_le_bytes().to_vec();
        head.push(kind);
        let mut socket = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = if let Some(fd) = beside {
            let fds = [fd];
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
            let mut control = SendAncillaryBuffer::new(&mut space);
            control.push(SendAncillaryMessage::ScmRights(&fds));
            sendmsg(
                socket.as_fd(),
                &[IoSlice::new(&head)],
                &mut control,
                SendFlags::NOSIGNAL,
            )?
        } else {
            0
        };
        socket.write_all(head.get(sent..).unwrap_or_default())?;
        socket.write_all(&body)
    }
}

pub struct Receiver(UnixStream);

impl Receiver {
    pub fn new(socket: UnixStream) -> Self {
        Self(socket)
    }

    /// Waits for the next message; an error when the other side is gone.
    pub fn receive(&mut self) -> io::Result<(u8, Vec<u8>, Option<OwnedFd>)> {
        let mut head = [0; HEAD];
        let mut beside = None;
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let got = recvmsg(
            self.0.as_fd(),
            &mut [IoSliceMut::new(&mut head)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        )?
        .bytes;
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(fds) = message {
                beside = fds.last().or(beside);
            }
        }
        if got == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.0.read_exact(head.get_mut(got..).unwrap_or_default())?;
        let [a, b, c, d, kind] = head;
        let length = u32::from_le_bytes([a, b, c, d]);
        if length > LONGEST {
            return Err(io::Error::other("a message is too long"));
        }
        let mut body = vec![0; length as usize];
        self.0.read_exact(&mut body)?;
        Ok((kind, body, beside))
    }
}

macro_rules! ends {
    ($name:ident, $send:ident, $receive:ident) => {
        impl Sender {
            pub fn $send(
                &self,
                message: &crate::$name,
                beside: Option<BorrowedFd<'_>>,
            ) -> io::Result<()> {
                self.send(message.write(), beside)
            }
        }

        impl Receiver {
            pub fn $receive(&mut self) -> io::Result<(crate::$name, Option<OwnedFd>)> {
                let (kind, body, beside) = self.receive()?;
                let message = crate::$name::read(kind, &body);
                Ok((
                    message.ok_or_else(|| io::Error::other("a message is not understood"))?,
                    beside,
                ))
            }
        }
    };
}

ends!(ToEngine, send_to_engine, receive_to_engine);
ends!(FromEngine, send_from_engine, receive_from_engine);

#[cfg(test)]
mod tests {
    use std::os::fd::AsFd as _;

    use super::{Receiver, Sender, pair};
    use crate::{FromEngine, Memory};

    #[test]
    fn memory_comes_through_beside_its_message() {
        let (ours, theirs) = pair().unwrap();
        let (sender, mut receiver) = (Sender::new(ours), Receiver::new(theirs));
        let mut memory = Memory::new(4096).unwrap();
        memory.bytes_mut().fill(7);
        let sizes = FromEngine::Memory((32, 32, 128, 1));
        sender.send_from_engine(&sizes, Some(memory.fd())).unwrap();
        sender
            .send_from_engine(&FromEngine::Loaded(None), None)
            .unwrap();
        let (message, fd) = receiver.receive_from_engine().unwrap();
        assert_eq!(message, sizes);
        let other = Memory::of(fd.unwrap(), 4096).unwrap();
        assert!(other.bytes().iter().all(|byte| *byte == 7));
        assert!(Memory::of(other.fd().as_fd().try_clone_to_owned().unwrap(), 8192).is_err());
        assert!(receiver.receive_from_engine().unwrap().1.is_none());
        drop(sender);
        assert!(receiver.receive_from_engine().is_err());
    }
}
