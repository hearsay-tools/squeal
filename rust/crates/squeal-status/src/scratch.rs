//! The dev driver supplies its initialized clone's checked path accessor and
//! pinned owner heartbeat. No fallback to a normal store or presence probe.
use super::*;
use squeal_presence::DaemonView;
use squeal_store::{StoreKind, layout::StorePaths};
use std::{io, path::PathBuf};

pub(crate) struct Checked {
    pub paths: StorePaths,
    pub view: DaemonView,
}

/// The two renderings share one read. No harness or no-daemon notice: both
/// would rediscover the shipping layout independently of the pinned owner.
pub fn status(
    request: &Request<'_>,
    database: impl Fn(StoreKind) -> io::Result<PathBuf>,
    last_heartbeat_at: i64,
    text: Option<&TextRequest<'_>>,
) -> io::Result<(Value, Option<String>)> {
    let store = database(StoreKind::Main)?;
    let dir = store
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_owned();
    let paths = StorePaths {
        store,
        dir,
        code: database(StoreKind::Code)?,
        lint: database(StoreKind::Lint)?,
    };
    for kind in StoreKind::ALL {
        let p = paths.path(kind);
        if p != paths.dir.join(kind.file_name())
            || !p.symlink_metadata()?.is_file()
            || p.canonicalize()? != p
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    let dev = Checked {
        paths,
        view: DaemonView::Alive {
            last_heartbeat_at,
            stopping: None,
            short: None,
            late: None,
        },
    };
    let (result, available) = read_from(request, ImportsDetail::Newest, Some(&dev));
    let body = text
        .map(|t| {
            render_text(request, t, &result, available, false)
                .map_err(|_| io::ErrorKind::InvalidData)
        })
        .transpose()?;
    Ok((Value::Object(status_snapshot_json(&result)), body))
}
