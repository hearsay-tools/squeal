//! The only asynchronous producer. The callback never walks the tree, waits for
//! the engine or retains an unbounded batch. File identity needs a second sensor:
//! FSEvents reports the *other* path when a hard link outside this root is used.
#![allow(unsafe_code)]

use super::{Feed, Loss, MAX_PATH, Rules, native::Root};
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2_core_foundation::{CFArray, CFString};
use objc2_core_services::*;
use std::collections::BTreeMap;
use std::ffi::{CStr, OsStr, c_char, c_void};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

/// As many paths wait here as events in the queue of Linux. They take memory
/// only while they wait.
const QUEUE: usize = 16_384;
/// About what one read of that queue brings (`Feed::has_room`).
const READ: usize = 512;

struct Inbox {
    root: PathBuf,
    tx: Sender<PathBuf>,
    waiting: AtomicUsize,
    lost: AtomicBool,
    kq: OwnedFd,
}

impl Inbox {
    /// One event of its own beside those of the hard links: `NOTE_TRIGGER` sets
    /// it, and whoever reads it clears it.
    fn bell(&self, flags: u16, fflags: u32) -> io::Result<()> {
        let change = libc::kevent {
            ident: 0,
            filter: libc::EVFILT_USER,
            flags,
            fflags,
            data: 0,
            udata: ptr::null_mut(),
        };
        submit(&self.kq, &change)
    }

    /// False when too many wait already.
    fn put(&self, path: &Path) -> bool {
        let room = self.waiting.fetch_add(1, Ordering::AcqRel) < QUEUE;
        if !room || self.tx.send(path.to_owned()).is_err() {
            self.waiting.fetch_sub(1, Ordering::AcqRel);
            return false;
        }
        true
    }
}

fn submit(kq: &OwnedFd, change: &libc::kevent) -> io::Result<()> {
    // SAFETY: one initialized change, no output list and no wait.
    let done = unsafe { libc::kevent(kq.as_raw_fd(), change, 1, ptr::null_mut(), 0, ptr::null()) };
    if done < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

// SAFETY: FSEventStreamCreate receives the pointer of a live Arc<Inbox>. The
// framework retains the context on creation and releases it after callbacks.
unsafe extern "C-unwind" fn retain(info: *const c_void) -> *const c_void {
    unsafe { Arc::increment_strong_count(info.cast::<Inbox>()) };
    info
}
unsafe extern "C-unwind" fn release(info: *const c_void) {
    unsafe { Arc::decrement_strong_count(info.cast::<Inbox>()) };
}

unsafe extern "C-unwind" fn receive(
    _: ConstFSEventStreamRef,
    info: *mut c_void,
    count: usize,
    paths: NonNull<c_void>,
    flags: NonNull<u32>,
    _: NonNull<u64>,
) {
    // SAFETY: the retained context is live; without UseCFTypes the event arrays
    // contain `count` C strings and flag words valid until this callback returns.
    let inbox = unsafe { &*info.cast::<Inbox>() };
    if unsafe { collect(inbox, count, paths, flags) } {
        // After the last path, so that who wakes finds all of them. It fails only
        // without the queue itself, and the owner still looks once a second.
        let _ = inbox.bell(0, libc::NOTE_TRIGGER);
    }
}

/// Whether there is something to look at.
/// SAFETY: `paths` and `flags` hold `count` entries, as FSEvents gives them.
unsafe fn collect(
    inbox: &Inbox,
    count: usize,
    paths: NonNull<c_void>,
    flags: NonNull<u32>,
) -> bool {
    let mask = kFSEventStreamEventFlagMustScanSubDirs
        | kFSEventStreamEventFlagKernelDropped
        | kFSEventStreamEventFlagUserDropped
        | kFSEventStreamEventFlagRootChanged
        | kFSEventStreamEventFlagEventIdsWrapped
        | kFSEventStreamEventFlagUnmount;
    if count > QUEUE {
        inbox.lost.store(true, Ordering::Release);
        return true;
    }
    let mut news = false;
    for i in 0..count {
        if unsafe { *flags.as_ptr().add(i) } & mask != 0 {
            inbox.lost.store(true, Ordering::Release);
            news = true;
            continue;
        }
        let raw = unsafe { CStr::from_ptr(*paths.cast::<*const c_char>().as_ptr().add(i)) };
        let full = Path::new(OsStr::from_bytes(raw.to_bytes()));
        let Ok(path) = full.strip_prefix(&inbox.root) else {
            inbox.lost.store(true, Ordering::Release);
            news = true;
            continue;
        };
        // Nothing in a Git folder is a file of the tree. Squeal's own store is
        // there, and each write to it would wake every worktree.
        let git = |p: &Path| p.iter().any(|name| name == ".git");
        if path.as_os_str().is_empty() || path.parent().is_some_and(git) {
            continue;
        }
        news = true;
        if path.as_os_str().len() > MAX_PATH || !inbox.put(path) {
            inbox.lost.store(true, Ordering::Release);
            return true;
        }
    }
    news
}

struct Stream {
    stream: FSEventStreamRef,
    _queue: DispatchRetained<DispatchQueue>,
}

// SAFETY: the owner is unique. Delivery on the serial dispatch queue only uses
// the shared Inbox, not the stream pointer or the owner's thread/run loop.
unsafe impl Send for Stream {}

impl Stream {
    fn start(inbox: &Arc<Inbox>) -> io::Result<Self> {
        let path = CFString::from_str(
            inbox
                .root
                .to_str()
                .ok_or_else(|| io::Error::other("non-UTF8 FSEvents root"))?,
        );
        let paths = CFArray::from_retained_objects(&[path]);
        let queue = DispatchQueue::new("squeal.watch", None);
        let mut context = FSEventStreamContext {
            version: 0,
            info: Arc::into_raw(Arc::clone(inbox)).cast_mut().cast(),
            retain: Some(retain),
            release: Some(release),
            copyDescription: None,
        };
        // SAFETY: one CFString path, valid context for the duration of Create;
        // retain/release manage it independently of the owner's lifetime.
        unsafe {
            let stream = FSEventStreamCreate(
                None,
                Some(receive),
                &mut context,
                (*paths).as_ref(),
                kFSEventStreamEventIdSinceNow,
                0.01,
                kFSEventStreamCreateFlagFileEvents
                    | kFSEventStreamCreateFlagWatchRoot
                    | kFSEventStreamCreateFlagNoDefer,
            );
            // Balance into_raw even on failure. When successful, the stream
            // now has its own reference via the context's retain callback.
            release(context.info);
            if stream.is_null() {
                return Err(io::Error::other("FSEventStreamCreate failed"));
            }
            FSEventStreamSetDispatchQueue(stream, Some(&queue));
            if !FSEventStreamStart(stream) {
                FSEventStreamInvalidate(stream);
                FSEventStreamRelease(stream);
                return Err(io::Error::other("FSEventStreamStart failed"));
            }
            Ok(Self {
                stream,
                _queue: queue,
            })
        }
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: only a scheduled, started stream reaches Drop, exactly once.
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            FSEventStreamRelease(self.stream);
        }
    }
}

pub(super) struct Native {
    pub root: Root,
    _stream: Stream,
    inbox: Arc<Inbox>,
    rx: Receiver<PathBuf>,
    links: BTreeMap<u32, (OwnedFd, PathBuf)>,
}

impl Native {
    /// Here the rules need another subscription.
    pub fn add(&mut self, _: &[PathBuf], _: &Rules, _: u64) -> io::Result<bool> {
        Ok(false)
    }

    /// The stream is for the whole tree, so nothing has to be added.
    pub fn came(&mut self, _: &Path, _: &mut Feed) -> io::Result<()> {
        Ok(())
    }

    /// Its events come on a thread of the system, which rings here for them.
    pub fn input(&self) -> Option<BorrowedFd<'_>> {
        Some(self.inbox.kq.as_fd())
    }

    /// A stream is for the whole tree.
    pub fn refused(&self) -> bool {
        false
    }

    /// An input behind a link to packages is not watched here, and nobody says
    /// whether others write to this disk.
    pub fn tells_all(&self) -> bool {
        false
    }

    /// Nobody asks here, since not each change is told.
    pub fn standing(&self) -> Vec<&Path> {
        vec![]
    }

    /// Nobody asks here. No full pass waits, so it finds what is mounted.
    pub fn remounted(&mut self) -> bool {
        false
    }

    pub fn new(path: &Path, _: &Rules) -> io::Result<Self> {
        let root = Root::open(path)?;
        // SAFETY: kqueue takes no arguments and returns a fresh descriptor on success.
        let fd = unsafe { libc::kqueue() };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let kq = unsafe { OwnedFd::from_raw_fd(fd) };
        rustix::io::fcntl_setfd(&kq, rustix::io::FdFlags::CLOEXEC)?;
        let (tx, rx) = mpsc::channel();
        let inbox = Arc::new(Inbox {
            root: path.to_owned(),
            tx,
            waiting: AtomicUsize::new(0),
            lost: AtomicBool::new(false),
            kq,
        });
        inbox.bell(libc::EV_ADD | libc::EV_CLEAR, 0)?;
        Ok(Self {
            root,
            _stream: Stream::start(&inbox)?,
            inbox,
            rx,
            links: BTreeMap::new(),
        })
    }

    /// It tells of a name later than it comes, so it never vouches for one
    /// (032-1013).
    pub fn note(&mut self, _: &Path, _: &OwnedFd) {}
    pub fn note_all(&mut self, _: &Self) {}
    pub fn stamp(&mut self, _: u64) {}
    pub fn follow(&mut self, _: &Self) {}
    pub fn since(&self, _: &Path) -> Option<u64> {
        None
    }

    pub fn link(&mut self, path: &Path, file: OwnedFd) -> io::Result<()> {
        let id = u32::try_from(file.as_raw_fd()).map_err(io::Error::other)?;
        let change = libc::kevent {
            ident: id as usize,
            filter: libc::EVFILT_VNODE,
            flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags: libc::NOTE_WRITE
                | libc::NOTE_ATTRIB
                | libc::NOTE_DELETE
                | libc::NOTE_RENAME
                | libc::NOTE_LINK,
            data: 0,
            udata: ptr::null_mut(),
        };
        submit(&self.inbox.kq, &change)?;
        self.links.insert(id, (file, path.to_owned()));
        Ok(())
    }

    /// One read. True: there may be more, and then the queue has rung again.
    /// It names no entry of the root (`Feed::entered`): the system tells of a
    /// change later, so nobody can say that these are all.
    pub fn pump(&mut self, feed: &mut Feed) -> io::Result<bool> {
        let zero = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: zero is a valid kevent; the kernel fills up to 64 entries.
        let mut events: [libc::kevent; 64] = unsafe { std::mem::zeroed() };
        let n = unsafe {
            libc::kevent(
                self.inbox.kq.as_raw_fd(),
                ptr::null(),
                0,
                events.as_mut_ptr(),
                64,
                &zero,
            )
        };
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        for event in &events[..n as usize] {
            if event.flags & libc::EV_ERROR != 0 {
                feed.report_loss(Loss::Dropped);
            }
            if event.filter != libc::EVFILT_VNODE {
                continue;
            }
            let id = u32::try_from(event.ident).map_err(io::Error::other)?;
            if let Some((_, path)) = self.links.get(&id) {
                feed.hint(feed.now, path);
            }
        }
        // After the queue was cleared: what comes from here on rings again.
        if self.inbox.lost.swap(false, Ordering::AcqRel) {
            feed.report_loss(Loss::Dropped);
        }
        let mut read = 0;
        for path in self.rx.try_iter().take(READ) {
            read += 1;
            feed.hint(feed.now, &path);
            // A test lists this folder. What git does not describe there is
            // news by its name alone (inotify.rs).
            if let Some(dir) = path.parent()
                && feed.spec.listed(dir)
            {
                feed.hint(feed.now, dir);
            }
        }
        self.inbox.waiting.fetch_sub(read, Ordering::AcqRel);
        if read == READ {
            self.inbox.bell(0, libc::NOTE_TRIGGER)?;
        }
        Ok(read == READ)
    }
}
