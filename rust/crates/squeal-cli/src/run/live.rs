//! Pin all reads and mutations to one clone incarnation and registration.
use super::*;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Explicit, Pong, Refusal, Request},
};
use squeal_store::layout::worktree_id_for;
use std::{io, thread};

pub(crate) struct Live {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
    pub end: Instant,
}
const SOCKET: Duration = Duration::from_secs(30);
fn budget(end: Instant) -> Instant {
    end.min(Instant::now() + SOCKET)
}
fn call(layout: &Scratch, owner: &Pong, request: &Request, end: Instant) -> io::Result<Value> {
    socket::call(layout, owner, request, budget(end))?.map_err(|why| match why {
        Refusal::Busy => io::ErrorKind::WouldBlock.into(),
        _ => io::Error::other(format!("daemon refused the request ({why:?})")),
    })
}
impl Live {
    pub(crate) fn connect(root: &Path, end: Instant, start: bool) -> io::Result<Self> {
        let (layout, owner) = if start {
            let layout = Scratch::ensure_live(root)?;
            let owner = launch::ensure_live(&layout, end)?;
            (layout, owner)
        } else {
            let layout = Scratch::open_live(root)?;
            let owner = socket::ping(&layout, budget(end))?;
            (layout, owner)
        };
        let id = worktree_id_for(root)?;
        let stats = call(&layout, &owner, &Request::Stats, end)?;
        let registration = match launch::registration(&stats, &owner.incarnation, &id)? {
            Some(id) => id,
            None if start => {
                let settings = crate::daemon::settings(root)?;
                let reply = call(
                    &layout,
                    &owner,
                    &Request::Register {
                        settings,
                        replace: None,
                    },
                    end,
                )?;
                reply["registration"]
                    .as_str()
                    .ok_or(io::ErrorKind::InvalidData)?
                    .into()
            }
            None => return Err(io::ErrorKind::NotFound.into()),
        };
        Ok(Self {
            layout,
            owner,
            root: root.into(),
            registration,
            end,
        })
    }
    pub fn pause(&self) -> io::Result<()> {
        let remaining = self
            .end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        thread::sleep(remaining.min(Duration::from_millis(35)));
        Ok(())
    }
    fn send(&self, make: impl FnOnce(PathBuf, String) -> Request) -> io::Result<Value> {
        let req = make(self.root.clone(), self.registration.clone());
        loop {
            match call(&self.layout, &self.owner, &req, self.end) {
                // Only an explicit refusal before admission can be replayed.
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && e.raw_os_error().is_none() => {
                    self.pause()?
                }
                result => return result,
            }
        }
    }
    pub fn wake(&self) -> io::Result<()> {
        // Reach-only callers must not activate a dormant pool. Explicit run
        // opts in before asking for the same remembered reach result.
        self.explicit(Explicit::Wake)?;
        let mut payload = object! {"type"=>"remote-reach-now"};
        loop {
            let reply = self.send(|root, registration| Request::Remote {
                root,
                registration,
                payload,
            })?;
            if let Some(e) = reply["error"].as_str() {
                return Err(io::Error::other(e.to_owned()));
            }
            if reply["settled"].as_bool() == Some(true) {
                return Ok(());
            }
            payload =
                object! {"type"=>"remote-reach-now-status","requestId"=>reply["requestId"].clone()};
            self.pause()?;
        }
    }
    pub fn explicit(&self, action: Explicit) -> io::Result<()> {
        self.send(|root, registration| Request::Explicit {
            root,
            registration,
            action,
        })
        .map(drop)
    }
    pub fn queue(&self, files: Vec<TestFileRef>, force: bool) -> io::Result<()> {
        for chunk in files.chunks(1024) {
            if force {
                self.explicit(Explicit::Force(chunk.to_vec()))?;
            } else {
                self.send(|root, registration| Request::Run {
                    root,
                    registration,
                    files: chunk.to_vec(),
                    promote_ms: 60_000,
                })?;
            }
        }
        Ok(())
    }
    pub fn snapshot(&self, refresh: bool, files: bool) -> io::Result<Value> {
        self.send(|root, registration| {
            if refresh {
                Request::Refresh {
                    root,
                    registration,
                    files,
                }
            } else {
                Request::Status {
                    root,
                    registration,
                    files,
                }
            }
        })
    }
    pub fn checkpoint(&self, path: Option<&str>, wait: bool) -> io::Result<Value> {
        self.send(|root, registration| Request::Checkpoint {
            root,
            registration,
            query: socket::Checkpoint {
                files: path.into_iter().map(String::from).collect(),
                selection: path.is_some(),
                wait,
                refresh: wait,
                analysis: false,
            },
        })
    }
}
