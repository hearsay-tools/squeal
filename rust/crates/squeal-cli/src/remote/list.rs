//! One lease and presence observation per record, shared by both renderings.
use crate::Io;
use squeal_json::{JsString, Object, Value, number, object, to_string_pretty};
use squeal_remote::{
    lease::{
        LeaseClock, group_of, held_by, is_slot, recorded_daemon_liveness, slot_expired,
        unleased_since,
    },
    presence::{WorktreePresence, machine_scope, worktree_presence},
    provider::{MachineRecord, MachineStatus},
    prune_unused::{detached_since, duration_text},
    registry::{Machines, record_json},
    settings::RemoteSettings,
};
use std::{fmt::Write, path::Path};

struct Row<'a> {
    m: &'a MachineRecord,
    held: bool,
    presence: WorktreePresence,
}
impl Row<'_> {
    fn kept(&self) -> bool {
        !self.held && self.m.shareable() && self.m.status != MachineStatus::Deleting
    }
}

fn pools(settings: &RemoteSettings, machines: &[Row<'_>], slots: &[Row<'_>]) -> Object {
    let mut out = Object::new();
    let configured = settings.pools.iter().map(|(name, _)| name);
    let recorded = slots
        .iter()
        .chain(machines)
        .filter_map(|row| row.m.pool.as_ref());
    for name in configured.chain(recorded) {
        if out.iter().any(|(key, _)| key == name) {
            continue;
        }
        let pool = settings.pools.get(name);
        let cap = pool.and_then(|p| p.max_leases());
        let counted = if cap.is_some() { slots } else { machines };
        let leased = counted
            .iter()
            .filter(|r| r.m.pool.as_ref() == Some(name) && r.held)
            .count();
        let kept = machines
            .iter()
            .filter(|r| r.m.pool.as_ref() == Some(name) && r.kept())
            .count();
        out.insert(
            name,
            object!("provider"=>pool.map(|p|p.provider()),"maxLeases"=>cap.map(|c|c as i64),
            "leased"=>leased as i64,"keep"=>pool.and_then(|p|p.lane()).map(|l|l.keep as i64),
            "kept"=>kept as i64,"orphaned"=>pool.is_none()),
        );
    }
    out
}

fn heartbeat(m: &MachineRecord, now: f64, data: &mut Object) -> String {
    let Some(lease) = &m.lease else {
        return m.worktree_root.to_string();
    };
    let scope = if lease.scope.is_empty() {
        String::new()
    } else {
        format!(" ({})", lease.scope)
    };
    let ms = now - lease.lease_seen_at;
    data.insert("heartbeatAgeMs", ms);
    let age = if ms < 60000. {
        format!("{} s", (ms.max(0.) / 1000.).floor())
    } else {
        duration_text(ms)
    };
    format!("{}{scope}, heartbeat {age} ago", lease.worktree_root)
}
fn record(m: &MachineRecord) -> Object {
    let Value::Object(data) = record_json(m) else {
        unreachable!("machine record is an object")
    };
    data
}
fn slot(row: &Row<'_>, now: f64) -> (Object, String) {
    let mut data = record(row.m);
    data.insert("leaseHeld", row.held);
    let index = row.m.slot_index.map(number).unwrap_or_else(|| "?".into());
    let holder = heartbeat(row.m, now, &mut data);
    let state = if row.held {
        ""
    } else {
        "  expired, `squeal pools prune` removes it"
    };
    (data, format!("  slot {index}  {holder}{state}\n"))
}
fn machine(
    row: &Row<'_>,
    rows: &[Row<'_>],
    settings: &RemoteSettings,
    now: f64,
) -> (Object, String) {
    let m = row.m;
    let mut data = record(m);
    let exists = row.presence == WorktreePresence::Present;
    data.insert("worktreeExists", exists);
    let removed = if exists { "" } else { " (worktree removed)" };
    let last = squeal_zone::iso::iso_string(m.last_used_at).unwrap_or_default();
    let mut line = format!(
        "  {}  {}  {}  {}{removed}  last used {last}",
        m.id,
        m.provider,
        m.status.to_js(),
        m.worktree_root
    );
    if m.status == MachineStatus::Detached {
        let ms = (now - detached_since(m)).max(0.);
        data.insert("noDaemonForMs", ms);
        let _ = write!(line, "  no daemon for {}", duration_text(ms));
    }
    let lane = settings.machine_lane_of(m);
    if let Some(name) = &m.pool
        && lane.is_none()
    {
        data.insert("orphaned", true);
        if settings.pools.get(name).is_some() {
            line.push_str("  orphaned: its pool is of another provider now");
        }
    }
    if m.shareable() {
        let template = if m.template.is_empty() {
            "unknown".into()
        } else {
            m.template.to_string()
        };
        let _ = write!(line, "  template {template}");
        data.insert("shareable", true);
        data.insert("leaseHeld", row.held);
        if row.held {
            let _ = write!(line, "  leased by {}", heartbeat(m, now, &mut data));
        } else {
            line.push_str("  unleased");
        }
        let keep = lane.as_ref().map(|l| l.lane.keep as i64);
        let hours = lane.map(|l| l.lane.keep_hours);
        data.insert("keep", keep);
        data.insert("keepHours", hours);
        if row.kept() {
            let kept = rows
                .iter()
                .filter(|r| r.kept() && group_of(r.m) == group_of(m))
                .count();
            let left = hours
                .filter(|h| *h != 0.)
                .map(|h| (unleased_since(m) + h * 3600000. - now).max(0.));
            data.insert("kept", kept as i64);
            data.insert("keepHoursLeftMs", left);
            if let Some(keep) = keep {
                let _ = write!(line, ", kept {kept} of keep {keep}, ");
                if let (Some(left), Some(hours)) = (left, hours) {
                    let _ = write!(
                        line,
                        "{} left of keepHours {}",
                        duration_text(left),
                        number(hours)
                    );
                } else {
                    line.push_str("no keepHours limit");
                }
            }
        }
    }
    line.push('\n');
    (data, line)
}

pub(super) fn show(io: &mut Io<'_>, read: Machines, settings: RemoteSettings, json: bool) -> u8 {
    let now = io.now as i64;
    let clock = LeaseClock {
        now,
        here: machine_scope(),
        daemon_live: &|root| recorded_daemon_liveness(root, now),
    };
    let (mut slots, mut machines) = (vec![], vec![]);
    for m in &read.machines {
        if is_slot(m) {
            slots.push(Row {
                m,
                held: !slot_expired(m, clock),
                presence: WorktreePresence::Unknown,
            });
        } else {
            machines.push(Row {
                m,
                held: held_by(m, clock).is_some(),
                presence: worktree_presence(Path::new(m.worktree_root.to_string_lossy().as_ref())),
            });
        }
    }
    let pools = pools(&settings, &machines, &slots);
    let (records, lines): (Vec<_>, Vec<_>) = machines
        .iter()
        .map(|r| machine(r, &machines, &settings, io.now))
        .unzip();
    let (leases, slot_lines): (Vec<_>, Vec<_>) = slots.iter().map(|r| slot(r, io.now)).unzip();
    let path = read.path.display();
    if json {
        let value =
            object!("path"=>path.to_string(),"machines"=>records,"slots"=>leases,"pools"=>pools);
        let _ = writeln!(io.stdout, "{}", to_string_pretty(&value));
    } else if read.machines.is_empty() && pools.is_empty() {
        let _ = writeln!(io.stdout, "No pools or remote machines tracked ({path}).");
    } else {
        let _ = writeln!(io.stdout, "Pools and machines ({path}):");
        let emit = |io: &mut Io<'_>, name: Option<&JsString>, rows: &[Row<'_>], text: &[String]| {
            for (_, line) in rows
                .iter()
                .zip(text)
                .filter(|(r, _)| r.m.pool.as_ref() == name)
            {
                let _ = write!(io.stdout, "{line}");
            }
        };
        emit(io, None, &machines, &lines);
        for (name, pool) in pools.iter() {
            let head = if let Some(provider) = pool["provider"].as_str() {
                let cap = pool["maxLeases"]
                    .as_i64()
                    .map_or_else(|| "no maxLeases".into(), |c| c.to_string());
                format!(
                    " ({provider}): leased {} / {cap}",
                    pool["leased"].as_i64().unwrap()
                )
            } else {
                ": orphaned, pools.json has no such pool".into()
            };
            let _ = writeln!(io.stdout, "pool {name}{head}");
            emit(io, Some(name), &slots, &slot_lines);
            emit(io, Some(name), &machines, &lines);
        }
        let gone = machines
            .iter()
            .filter(|r| r.presence == WorktreePresence::Gone && !r.m.shareable())
            .count();
        if gone > 0 {
            let (s, it) = if gone == 1 { ("", "it") } else { ("s", "them") };
            let _ = writeln!(
                io.stdout,
                "{gone} machine{s} of removed worktrees; `squeal pools prune` releases {it}."
            );
        }
    }
    0
}
