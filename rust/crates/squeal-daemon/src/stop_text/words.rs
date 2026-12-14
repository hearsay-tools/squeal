use super::*;

pub(super) fn policy(group: &str) -> String {
    if group == "slow" {
        "Squeal policy stop.requireSlowSuite is on".into()
    } else {
        format!("Squeal policy checks puts the {group} group at stop")
    }
}

pub(super) fn ran(group: &str) -> String {
    if group == "slow" {
        "the slow tier".into()
    } else {
        format!("the {group} group")
    }
}

pub(super) fn run(group: &str, command: &J) -> J {
    js!["`", stop::run_command(command, group), "`"]
}

pub(super) fn and(items: &[J]) -> J {
    match items {
        [.., last] if items.len() > 1 => {
            js![js::join(&items[..items.len() - 1], ", "), " and ", last]
        }
        _ => js::join(items, ""),
    }
}

pub(super) fn last_hold(groups: &[&str], command: &J) -> J {
    let names: Vec<_> = groups.iter().map(|g| J::from(ran(g))).collect();
    let runs: Vec<_> = groups.iter().map(|g| run(g, command)).collect();
    js![
        "This is Stop's last hold this turn: no later Stop in it waits for ",
        and(&names),
        ", and ",
        and(&runs),
        if groups.len() == 1 {
            " runs it and waits for its results."
        } else {
            " run them and wait for their results."
        }
    ]
}
