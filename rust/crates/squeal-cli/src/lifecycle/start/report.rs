use super::{Io, Repo, Result, VERSION, legacy, now};
use squeal_code::Collation;
use squeal_json::{JsString, Value, object};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_presence::host;
use squeal_status::{
    ImportsDetail, Policies, Request,
    open::{self, ReadsOwned},
    text::{self, FormatOptions},
};

pub(super) fn served(
    repo: &Repo,
    io: &mut Io<'_>,
    word: &str,
    ping: Option<&legacy::Ping>,
    native: bool,
) -> Result<u8> {
    squeal_store::sqltrace::mark("cli: report begins");
    let look = crate::status_wait::look::first(&repo.root);
    squeal_store::sqltrace::mark("cli: the first look is over");
    let at = now(io);
    let now = at as f64;
    let wall_ms = crate::clock(&|_| None);
    let req = Request {
        cwd: &repo.root,
        now,
        wall_ms,
        env: io.env,
        home_dir: &host::home_dir,
        uid: host::uid(),
        version: VERSION,
        pinned_node: &|root| {
            let s = crate::daemon::settings(root)?;
            Ok(squeal_worktree::WorktreeEnv::new(
                s.root,
                std::env::temp_dir(),
                s.home,
                s.git,
                None,
                s.env,
            )?
            .pinned_node())
        },
    };
    let collation = Collation::from_env(io.env);
    let temp = std::env::temp_dir();
    let roots = TempRoots::new(&[
        temp.to_string_lossy().into_owned(),
        temp.canonicalize()
            .unwrap_or(temp)
            .to_string_lossy()
            .into_owned(),
        "/tmp".to_owned(),
    ]);
    let mut result = open::read_status(
        &req,
        &ReadsOwned {
            now,
            wall_ms,
            shell: &squeal_store::repos::wait_consumer(io.env),
            collation: &collation,
            policies: &Policies::default(),
            fingerprint: &squeal_states::FingerprintRules {
                roots,
                vt: VtPattern::Node24_21,
            },
            version: VERSION,
            imports: ImportsDetail::Newest,
        },
    );
    squeal_store::sqltrace::mark("cli: the report is read");
    // Native registrations are proven by a fenced Status request, not the
    // TS worktree heartbeat columns. Do not manufacture a persisted record.
    if native {
        result.insert("daemon", object! {"state"=>"alive","lastHeartbeatAt"=>at});
        // The SQL-only snapshot short-circuits outstandingOf to no-daemon.
        // Let groupsOf derive listing from the actual testFilesListed bit.
        if result.get("outstanding").and_then(Value::as_array).is_some_and(|groups| matches!(groups.as_slice(),[only] if only["standing"]["kind"] == "no-daemon")) {
            result=result.iter().filter(|(k,_)| *k != "outstanding").map(|(k,v)|(k.clone(),v.clone())).collect();
        }
    }
    let cmd = squeal_status::harness::status_command(io.env, &std::env::current_exe()?);
    if !word.is_empty() {
        let daemon = result.get("daemon").unwrap_or(&Value::Null);
        let word = if word == "alive"
            && result
                .get("available")
                .is_some_and(|v| v.as_bool() == Some(true))
            && (daemon["state"].as_str() != Some("alive") || daemon.get("stopping").is_some())
        {
            "answered"
        } else {
            word
        };
        let mut older = String::new();
        if let Some(p) = ping
            && p.older()
            && let Some(age) = daemon["heartbeatLate"]["ageMs"].as_i64()
            && let Ok(late) = squeal_text::daemon::late_heartbeat_detail(
                age as f64,
                daemon["since"].as_i64().map(|v| v as f64),
            )
        {
            let command = cmd.to_string_lossy();
            older = format!(
                ": it runs Squeal {}, older than this CLI ({VERSION}), and its heartbeat is late: {late}; to replace it, run `{command} stop && {command} start`",
                p.version
            );
        }
        writeln!(
            io.stdout,
            "Squeal daemon {word} for {}{older}\n",
            repo.root.display()
        )?;
    }
    let collate = |a: &JsString, b: &JsString| {
        collation.compare_utf16(
            &a.units().collect::<Vec<_>>(),
            &b.units().collect::<Vec<_>>(),
        )
    };
    let opts = FormatOptions {
        now,
        command: &cmd,
        full: false,
        all_notes: false,
        base: None,
        locked: false,
        own: &VERSION.into(),
        zone: &squeal_text::zone::Local,
        collate: &collate,
    };
    let text = text::format_status(&result, &opts).map_err(|e| format!("status: {e:?}"))?;
    look.lead(io.stdout);
    write!(io.stdout, "{}", text.to_string_lossy())?;
    // The short status only counts the notes. This one is for the user, who
    // can raise the limit (032-916).
    let notes = result.get("daemonNotes").and_then(Value::as_array);
    let limits = (notes.into_iter().flatten()).filter(|n| crate::status_wait::look::is_limit(n));
    for text in limits.filter_map(|n| n["text"].as_str()) {
        writeln!(io.stdout, "\n{text}")?;
    }
    Ok(0)
}
