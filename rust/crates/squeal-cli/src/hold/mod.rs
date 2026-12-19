//! The manual command lifecycle (011 C9, 030 D1). `--max` bounds the
//! validation hold, not the command. No store or daemon is created here.
mod args;
mod daemon;
mod permit;
mod store;
use crate::{
    Io, exec,
    exec_ssh::{NotRun, Signals},
};
use daemon::Daemon;
use squeal_store::layout::{find_worktree_root, worktree_id_for};
use squeal_text::zone::{Local, time_text};
use std::{path::PathBuf, process::Child};
use store::Store;

pub(crate) struct Session<'a> {
    pub name: &'a str,
    pub command: &'a [String],
    pub text: String,
    pub id: String,
    pub token: String,
    pub signals: Signals,
    store: Option<Store>,
    until: String,
    pub daemon: Option<Daemon>,
    pub failed: Option<String>,
}

pub fn run(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    let (max, command) = match args::parse(args) {
        Ok(v) => v,
        Err(e) => {
            let _ = writeln!(
                io.stderr,
                "squeal {name}: {e}\nusage: squeal {name} [--max <duration>] -- <command> [args...]"
            );
            return 2;
        }
    };
    let root = find_worktree_root(&io.cwd).and_then(|p| p.canonicalize().ok());
    let plan = if name == "exec" {
        exec::plan(root.as_deref(), io)
    } else {
        exec::Plan::Local(String::new())
    };
    let session = match Session::open(
        name,
        command,
        root,
        max,
        matches!(plan, exec::Plan::Local(_)),
        io,
    ) {
        Ok(s) => s,
        Err(why) => {
            let again = if why.starts_with("the store is busy") {
                "; run it again"
            } else {
                ""
            };
            let _ = writeln!(
                io.stderr,
                "squeal {name}: nothing is on hold and `{}` did not start: {why}{again}",
                command.join(" ")
            );
            return 125;
        }
    };
    let code = match plan {
        exec::Plan::Local(why) => session.here(&why, io),
        exec::Plan::Remote(policy) => exec::place(&session, policy, io),
    };
    session.close(io);
    code
}

impl<'a> Session<'a> {
    fn open(
        name: &'a str,
        command: &'a [String],
        root: Option<PathBuf>,
        max: i64,
        local: bool,
        io: &mut Io<'_>,
    ) -> Result<Self, String> {
        let signals = Signals::install().map_err(|e| e.to_string())?;
        let id = worktree_id_for(root.as_ref().unwrap_or(&io.cwd)).map_err(|e| e.to_string())?;
        let token = squeal_ci::parts::uuid().map_err(|e| e.to_string())?;
        let text = command.join(" ");
        let store = match root.as_deref() {
            Some(root) => Store::existing(root, &id),
            None => Err(format!("{} is not inside a git worktree", io.cwd.display())),
        };
        let since = io.now as i64;
        let end = since.saturating_add(max);
        let until = format!("until {} ({})", time_text(end as f64, &Local), bound(max));
        let mut daemon = None;
        let mut failed = None;
        if let (Ok(db), Some(p)) = (&store, &root) {
            db.begin(&token, since, end, &text, local)?;
            match Daemon::find(p, &id) {
                Ok(Some(server)) => {
                    failed = server.reconcile().err();
                    daemon = Some(server);
                }
                Err(e) => failed = Some(e),
                Ok(None) => (),
            }
            if name == "hold" {
                let _ = writeln!(
                    io.stderr,
                    "squeal: validation of {} is on hold until `{text}` exits, at most {until}; edits are recorded and not run{}",
                    p.display(),
                    warning(&failed)
                );
            }
        } else if let Err(why) = &store {
            let _ = writeln!(io.stderr, "squeal: nothing is on hold: {why}");
        }
        Ok(Self {
            name,
            command,
            text,
            id,
            token,
            signals,
            store: store.ok(),
            until,
            daemon,
            failed,
        })
    }
    fn close(&self, io: &mut Io<'_>) {
        let Some(store) = &self.store else { return };
        match store.remove(&self.token) {
            Err(e) => {
                let _ = writeln!(
                    io.stderr,
                    "squeal {}: could not remove the hold: {e}; the daemon removes it once `{}` is gone",
                    self.name, self.text
                );
            }
            Ok(true) => {
                if let Some(daemon) = &self.daemon
                    && let Err(e) = daemon.reconcile()
                {
                    let _ = writeln!(
                        io.stderr,
                        "squeal {}: could not notify the daemon that the hold ended: {e}",
                        self.name
                    );
                }
            }
            Ok(false) => (),
        }
    }
    pub fn held(&self) -> String {
        if self.store.is_some() {
            format!("validation is on hold at most {}", self.until)
        } else {
            "nothing is on hold".into()
        }
    }
    pub fn child(&self, child: &Child, io: &mut Io<'_>) {
        if let Some(store) = &self.store
            && let Err(e) = store.update(&self.token, Some(child.id()))
        {
            let _ = writeln!(
                io.stderr,
                "squeal {}: could not record `{}`'s process in its hold: {e}; the hold ends with this wrapper",
                self.name, self.text
            );
        }
    }
    pub fn finish(&self, result: Result<u8, NotRun>, io: &mut Io<'_>) -> u8 {
        result.unwrap_or_else(|e| {
            let _ = writeln!(io.stderr, "squeal {}: {}", self.name, e.failed);
            e.code
        })
    }
    pub fn fallback(&self, why: &str, io: &mut Io<'_>) -> u8 {
        if let Some(store) = &self.store
            && let Err(e) = store.update(&self.token, None)
        {
            let _ = writeln!(
                io.stderr,
                "squeal exec: could not record where the command runs: {e}"
            );
        }
        self.here(why, io)
    }
    fn here(&self, why: &str, io: &mut Io<'_>) -> u8 {
        let mut permit = match permit::acquire(self, io) {
            Ok(p) => p,
            Err(code) => return code,
        };
        if self.name == "exec" {
            let _ = writeln!(
                io.stderr,
                "squeal exec: running `{}` here ({why}) with host permit {} of {}; {}; {}{}",
                self.text,
                permit.index + 1,
                permit.slots,
                self.held(),
                exec::NOT_RECORDED,
                warning(&self.failed)
            );
        }
        let cwd = io.cwd.clone();
        let result = self.signals.run_local(
            self.command,
            &cwd,
            |child| self.child(child, io),
            || permit.refresh(),
        );
        drop(permit);
        self.finish(result, io)
    }
}
fn warning(failed: &Option<String>) -> String {
    failed
        .as_ref()
        .map(|e| format!("; the running daemon did not take the hold ({e}), so its tiers run on"))
        .unwrap_or_default()
}
fn bound(ms: i64) -> String {
    if ms % 3600000 == 0 {
        format!("{} h", ms / 3600000)
    } else if ms % 60000 == 0 {
        format!("{} m", ms / 60000)
    } else {
        format!("{} s", ms / 1000)
    }
}
impl Session<'_> {
    pub fn has_store(&self) -> bool {
        self.store.is_some()
    }
    pub fn outage(&self) -> Option<crate::outage_text::RemoteOutage> {
        use squeal_store::{ReadOptions, StoreKind, read_with};
        read_with(
            &self.store.as_ref()?.path,
            StoreKind::Main,
            ReadOptions::ONCE,
            |snap| crate::outage_text::store::store_outage(snap, &self.id, &[], true),
        )
        .ok()
        .flatten()
    }
}
