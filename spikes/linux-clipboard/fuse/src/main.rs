//! A read-only file system with one file whose content is made when it is read.

use fuser::{FileAttr, FileType, Filesystem, MountOption, ReplyAttr, ReplyData, ReplyDirectory, ReplyEntry, Request};
use std::ffi::OsStr;
use std::time::{Duration, UNIX_EPOCH};

const NAME: &str = "zpráva 100% z archivu.txt";
const SIZE: u64 = 5 * 1024 * 1024;
const TTL: Duration = Duration::from_secs(1);

struct OneFile;

fn attr(ino: u64, uid: u32) -> FileAttr {
    let dir = ino == 1;
    FileAttr {
        ino,
        size: if dir { 0 } else { SIZE },
        blocks: SIZE.div_ceil(512),
        atime: UNIX_EPOCH,
        mtime: UNIX_EPOCH,
        ctime: UNIX_EPOCH,
        crtime: UNIX_EPOCH,
        kind: if dir { FileType::Directory } else { FileType::RegularFile },
        perm: if dir { 0o500 } else { 0o400 },
        nlink: 1,
        uid,
        gid: uid,
        rdev: 0,
        blksize: 4096,
        flags: 0,
    }
}

impl Filesystem for OneFile {
    fn lookup(&mut self, req: &Request, parent: u64, name: &OsStr, reply: ReplyEntry) {
        if parent == 1 && name == NAME {
            reply.entry(&TTL, &attr(2, req.uid()), 0);
        } else {
            reply.error(libc::ENOENT);
        }
    }

    fn getattr(&mut self, req: &Request, ino: u64, _fh: Option<u64>, reply: ReplyAttr) {
        reply.attr(&TTL, &attr(ino, req.uid()));
    }

    fn read(&mut self, req: &Request, _ino: u64, _fh: u64, offset: i64, size: u32, _flags: i32, _lock: Option<u64>, reply: ReplyData) {
        let start = (offset.max(0) as u64).min(SIZE);
        let end = (start + u64::from(size)).min(SIZE);
        eprintln!("read pid={} offset={start} bytes={}", req.pid(), end - start);
        let data: Vec<u8> = (start..end).map(|i| b'a' + (i % 26) as u8).collect();
        reply.data(&data);
    }

    fn readdir(&mut self, _req: &Request, _ino: u64, _fh: u64, offset: i64, mut reply: ReplyDirectory) {
        let entries = [(1, FileType::Directory, "."), (1, FileType::Directory, ".."), (2, FileType::RegularFile, NAME)];
        for (i, (ino, kind, name)) in entries.iter().enumerate().skip(offset.max(0) as usize) {
            if reply.add(*ino, i as i64 + 1, *kind, name) {
                break;
            }
        }
        reply.ok();
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_default();
    let mut options = vec![MountOption::RO, MountOption::FSName("fdash-trial".into())];
    if args.next().as_deref() == Some("auto") {
        options.push(MountOption::AutoUnmount);
    }
    if let Err(error) = fuser::mount2(OneFile, &dir, &options) {
        eprintln!("mount failed: {error}");
        std::process::exit(1);
    }
}
