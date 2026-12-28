use super::*;
use squeal_daemon::socket::Kept;

/// The command's own time can be over when it leaves its request.
const LEAVE: Duration = Duration::from_secs(2);

impl Live {
    /// 026 D21.4: `e` ended a request while no pool was free, or before one
    /// had listed the files. The daemon keeps it, unless its selection needs
    /// a listing here (`paths`, `--base`), and the answer says so.
    pub(in crate::run) fn kept(&self, plan: &Plan, e: io::Error) -> io::Error {
        let late = e.kind() == io::ErrorKind::TimedOut && !serving::is_busy(&e);
        // Beside the deadline, only the walk's answer ends a request for good.
        let unbound = e.kind() == io::ErrorKind::Other && !serving::is_ended(&e);
        if !(late || unbound) || plan.lint.is_some() {
            return e;
        }
        let request = match plan.args.mode {
            Mode::All | Mode::Fast => Kept::All {
                fast: plan.args.mode == Mode::Fast,
                force: plan.args.force,
            },
            _ if !plan.args.paths.is_empty() => return e,
            Mode::Slow => Kept::Group("slow".into()),
            Mode::Group => Kept::Group(plan.args.name.clone()),
        };
        let request = Request::Explicit {
            root: self.root.clone(),
            registration: self.registration.clone(),
            action: Explicit::Keep(request),
        };
        let by = Instant::now() + LEAVE;
        let reply = serving::answered(by, || ask(&self.layout, &self.owner, &request, by));
        let Some(reply) = reply.ok().filter(|r| r["kept"].as_bool() == Some(true)) else {
            return e;
        };
        io::Error::other(match (late, reply["bound"].as_bool() == Some(true)) {
            (false, _) => format!("{e}; the request runs once a lease is claimed"),
            (true, false) => "the deadline passed while a free pool was looked for; the request runs once a lease is claimed".into(),
            (true, true) => "the deadline passed before the test files were listed; the request runs once they are".into(),
        })
    }
}
