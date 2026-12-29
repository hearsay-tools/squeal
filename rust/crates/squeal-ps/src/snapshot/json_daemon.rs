//! `JSON.stringify` of a repository and its daemons in `squeal ps --json`: the daemon, its work,
//! tiers, checkpoints, test processes and runner hosts.

use squeal_json::{Object, Value};

use crate::model::types::{PsCheckpoint, PsTier};
use crate::model::worktrees::ServedWorktree;

use super::json::{flags, insert_cost, list, obj, opt_js, opt_text, skipped, text};
use super::shape::{PsDaemon, PsDescendants, PsRepository, PsRunnerHost, PsTestProcess, PsWork};

fn tier(t: &PsTier) -> Value {
    obj([
        ("runId", text(&t.run_id)),
        ("lane", opt_text(t.lane.as_ref())),
        ("files", t.files.into()),
        ("startedAt", t.started_at.into()),
        ("checkpointId", opt_text(t.checkpoint_id.as_ref())),
    ])
}

fn checkpoint(c: &PsCheckpoint) -> Value {
    obj([
        ("id", text(&c.id)),
        ("startedAt", c.started_at.into()),
        ("lane", opt_text(c.lane.as_ref())),
        ("files", c.files.into()),
    ])
}

fn work(w: &PsWork) -> Value {
    obj([
        ("pending", w.pending.into()),
        ("running", w.running.into()),
        ("tiers", list(&w.tiers, tier)),
        ("checkpoints", list(&w.checkpoints, checkpoint)),
        ("departedAt", w.departed_at.into()),
        ("drainLeftMs", w.drain_left_ms.into()),
        ("lastUsedAt", w.last_used_at.into()),
    ])
}

fn descendants(d: &PsDescendants) -> Value {
    let mut o = Object::new();
    o.insert("count", d.count);
    o.insert("cpuPct", d.sum.cpu_pct);
    o.insert("cpuMs", d.sum.cpu_ms);
    o.insert("privateBytes", d.sum.private_bytes);
    o.insert("swapBytes", d.sum.swap_bytes);
    o.insert("skipped", skipped(&d.sum.skipped));
    let listed = d.list.as_ref().map_or(Value::Null, |l| {
        list(l, |x| {
            let mut o = Object::new();
            o.insert("pid", x.pid);
            o.insert("comm", &x.comm);
            insert_cost(&mut o, &x.cost);
            Value::Object(o)
        })
    });
    o.insert("list", listed);
    Value::Object(o)
}

fn process(p: &PsTestProcess) -> Value {
    let mut o = Object::new();
    o.insert("pid", p.pid);
    o.insert("lane", opt_text(p.lane.as_ref()));
    o.insert("runner", opt_text(p.runner.as_ref()));
    o.insert("runId", opt_text(p.run_id.as_ref()));
    o.insert(
        "files",
        p.files
            .as_ref()
            .map_or(Value::Null, |f| list(f, |s| text(s))),
    );
    o.insert("escaped", p.escaped);
    insert_cost(&mut o, &p.cost);
    o.insert("nice", p.nice);
    o.insert("startedAt", p.started_at);
    o.insert("descendants", descendants(&p.descendants));
    o.insert("flags", flags(&p.flags));
    Value::Object(o)
}

fn runner_host(h: &PsRunnerHost) -> Value {
    let mut o = Object::new();
    o.insert("pid", h.pid);
    o.insert("runner", opt_text(h.runner.as_ref()));
    o.insert("target", opt_text(h.target.as_ref()));
    if let Some(m) = &h.machine {
        let machine = obj([
            ("provider", Value::from(&m.provider)),
            ("id", Value::from(&m.id)),
            ("state", Value::from(&m.state)),
        ]);
        o.insert("machine", machine);
    }
    o.insert("startedAt", h.started_at);
    insert_cost(&mut o, &h.cost);
    Value::Object(o)
}

fn worktree(w: &ServedWorktree) -> Value {
    obj([
        ("worktreeId", text(&w.id)),
        ("root", opt_text(w.root.as_ref())),
        ("onRequest", w.on_request.into()),
        ("pending", w.pending.into()),
        ("running", w.running.into()),
    ])
}

fn daemon(d: &PsDaemon) -> Value {
    let mut o = Object::new();
    o.insert("pid", d.pid);
    o.insert("phase", d.phase);
    o.insert("state", d.state.as_str());
    o.insert("worktreeId", opt_text(d.worktree_id.as_ref()));
    o.insert("root", opt_text(d.root.as_ref()));
    o.insert("version", opt_text(d.version.as_ref()));
    o.insert("harness", opt_text(d.harness.as_ref()));
    o.insert("startedAt", d.started_at);
    insert_cost(&mut o, &d.cost);
    o.insert("permits", d.permits);
    let mut shown = work(&d.work);
    if d.worktrees.is_some()
        && let Value::Object(fields) = &mut shown
    {
        fields.insert("onRequest", d.work.on_request);
    }
    o.insert("work", shown);
    let consumers = list(&d.consumers, |c| {
        obj([
            ("harnessPid", c.harness_pid.into()),
            ("alive", c.alive.into()),
            ("version", opt_js(c.version.as_ref())),
        ])
    });
    o.insert("consumers", consumers);
    o.insert("processes", list(&d.processes, process));
    o.insert("flags", flags(&d.flags));
    if let Some(hosts) = &d.hosts {
        o.insert("hosts", list(hosts, runner_host));
    }
    if let Some(served) = &d.worktrees {
        let served = served.as_ref().map_or(Value::Null, |w| list(w, worktree));
        o.insert("worktrees", served);
    }
    Value::Object(o)
}

pub(super) fn repository(r: &PsRepository) -> Value {
    obj([
        ("commonDir", opt_text(r.common_dir.as_ref())),
        ("current", r.current.into()),
        ("cpuPct", r.cpu_pct.into()),
        ("privateBytes", r.private_bytes.into()),
        ("swapBytes", r.swap_bytes.into()),
        ("skipped", skipped(&r.skipped)),
        ("daemons", list(&r.daemons, daemon)),
    ])
}
