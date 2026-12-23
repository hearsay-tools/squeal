//! Why a driver call failed, and its text for the user's note.

use std::fmt;
use std::path::PathBuf;

use squeal_presence::host::pool::PoolError;
use squeal_scheduler::capacity::host::Config;

/// Why a call failed. Busy permits are not a failure: see
/// [`super::Acquired::Busy`].
#[derive(Debug)]
pub enum Failed {
    /// The incarnation was retired, or never registered.
    Retired,
    /// The pool directory was refused or could not be prepared.
    Dir(PoolError),
    /// The directory now resolves elsewhere than at registration.
    Moved { registered: PathBuf, now: PathBuf },
    /// The marks could not be read.
    Marks(std::io::Error),
    /// A permit failed with something other than busy; what the take held is closed.
    Permits(PoolError),
    /// The mark could not be written: the kept permits are closed and the
    /// policy's wait restored.
    Publish(std::io::Error),
    /// The same worktree id in the same directory is live with other
    /// settings. The live pool is kept; the caller decides.
    Mismatch { live: Box<Config> },
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Retired => f.write_str("the worktree is not registered"),
            Self::Dir(e) | Self::Permits(e) => write!(f, "{e}"),
            Self::Moved { registered, now } => {
                let (from, to) = (registered.display(), now.display());
                write!(f, "{from} is now {to}")
            }
            Self::Marks(e) => write!(f, "cannot read the marks: {e}"),
            Self::Publish(e) => write!(f, "cannot write the mark: {e}"),
            Self::Mismatch { live } => write!(f, "{} is live with other settings", live.id),
        }
    }
}
