use squeal_hooks::{header::Display, news::TempRoots};
use squeal_json::JsString;
use squeal_worktree::WorktreeEnv;
use squeal_zone::{Zone, icu};
use std::{ffi::OsStr, io, path::Path};

struct WorktreeZone(icu::HostZone);
impl Zone for WorktreeZone {
    fn offset_ms(&self, t: f64) -> f64 {
        self.0.offset_at((t / 1000.).floor() as i64) as f64 * 1000.
    }
}

/// Resolve before entering SQL. Never fall back to the daemon process's TZ or temp.
pub struct Presentation {
    zone: WorktreeZone,
    pub roots: TempRoots,
}
impl Presentation {
    pub fn new(env: &WorktreeEnv) -> io::Result<Self> {
        let files = icu::Files::host();
        let tz = env.vars().get(OsStr::new("TZ"));
        if let Some(tz) = tz {
            // ICU's raw offset probe can read a path. Do not let a setting
            // direct that read to arbitrary files outside zoneinfo.
            let id = tz.to_str().ok_or(io::ErrorKind::InvalidInput)?;
            let path = Path::new(id.strip_prefix(':').unwrap_or(id));
            if path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
                || path.is_absolute() && !path.starts_with(&files.zoneinfo)
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        let zone = icu::resolve(tz.map(|t| t.as_encoded_bytes()), &files);
        let root = env.temp().to_str().ok_or(io::ErrorKind::InvalidData)?;
        Ok(Self {
            zone: WorktreeZone(zone),
            roots: TempRoots::new(&[root]),
        })
    }
    pub fn display<'a>(&'a self, command: &'a JsString) -> Display<'a> {
        Display {
            command,
            zone: &self.zone,
        }
    }
}
