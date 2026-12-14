//! A real registration, its consumer and the current daemon evidence.
use crate::engine::{Repo, wait};
use squeal_daemon::{
    self as daemon,
    consumers::{self, Pin},
    context::Presence,
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;

pub fn write<T: Send + 'static>(
    repo: &Repo,
    f: impl Fn(&rusqlite::Transaction<'_>, &str) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let id = squeal_keys::files::worktree_id(repo.root.to_str().unwrap());
    commit(
        &repo.writer,
        Job::new(id.clone(), Priority::Edit, move |tx| f(tx, &id)),
    )
}
pub fn commit<T: Send + 'static>(writer: &daemon::writer::Writer, job: Job<T>) -> T {
    let mut ticket = writer.submit(job).unwrap();
    let mut value = None;
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(v)) => {
            value = Some(v);
            true
        }
        Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
            panic!("{error}")
        }
    });
    value.unwrap()
}

pub fn consumer(repo: &Repo) -> Pin {
    write(repo, |tx, id| {
        Ok(consumers::open(
            tx,
            &consumers::Key::new(id, "s", "main")?,
            &Origin::Start { source: None },
            &consumers::Facts::new(100, Harness::ClaudeCode),
        )?
        .consumer)
    })
}
pub fn live() -> Presence {
    let header = DaemonView::Alive {
        last_heartbeat_at: 150,
        stopping: None,
        short: None,
        late: None,
    };
    Presence {
        news: header.clone(),
        header,
        edit_down: None,
        rest: Rest::None,
        started: Some(50),
        version: Some(daemon::VERSION.into()),
        scanned: true,
    }
}
