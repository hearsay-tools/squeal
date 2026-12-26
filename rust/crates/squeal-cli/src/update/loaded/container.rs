//! 032-876: the host's process list also shows the processes in containers. The
//! runtime starts them, so a daemon's runner host in one is no child of that
//! daemon. The daemon holds it by a `docker exec` child that names the
//! container, and removes the container when it stops. Mirrors install.sh.
use std::{fs, io, os::unix::fs::MetadataExt, path::Path};

/// The container that a daemon's own child runs a command in.
pub(super) fn entered(argv: &[String]) -> Option<String> {
    let at = argv
        .windows(2)
        .position(|w| w[0] == "exec" && w[1] == "--interactive")?;
    argv.get(at + 2).filter(|id| is_id(id)).cloned()
}

fn is_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The container of a process, None for one beside this process. Never on
/// macOS: its containers run in a virtual machine.
pub(super) fn of(pid: i64) -> Option<String> {
    let space = |of: &str| fs::read_link(format!("/proc/{of}/ns/mnt")).ok();
    if space(&pid.to_string())? == space("self")? {
        return None;
    }
    id_in(&fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?)
}

fn id_in(cgroup: &str) -> Option<String> {
    let mut words = cgroup.split(|c: char| !c.is_ascii_hexdigit());
    words.find(|w| is_id(w)).map(str::to_owned)
}

/// Another file at the same path there is another installation. One that is
/// gone, or that this process cannot read, may still be ours.
pub(super) fn foreign(pid: i64, entry: &Path) -> bool {
    let Ok(ours) = fs::metadata(entry) else {
        return false;
    };
    match fs::metadata(format!("/proc/{pid}/root{}", entry.display())) {
        Ok(there) => (there.dev(), there.ino()) != (ours.dev(), ours.ino()),
        Err(e) => {
            e.kind() == io::ErrorKind::NotFound && Path::new(&format!("/proc/{pid}/root")).exists()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "2c9bc5964a0a0c1e7218784e131a98dbc74462654925b1ad178074b04ccd2f06";

    #[test]
    fn a_container_is_named_by_its_whole_id() {
        for line in [
            format!("0::/system.slice/docker-{ID}.scope\n"),
            format!("12:pids:/docker/{ID}\n0::/\n"),
            format!("0::/user.slice/libpod-{ID}.scope/container\n"),
        ] {
            assert_eq!(id_in(&line).as_deref(), Some(ID), "{line}");
        }
        assert_eq!(
            id_in("0::/user.slice/user-1000.slice/session-3.scope\n"),
            None
        );
        assert_eq!(id_in(&format!("0::/x-{ID}0.scope")), None);
        let argv = |id: &str| ["docker", "exec", "--interactive", id, "node"].map(str::to_owned);
        assert_eq!(entered(&argv(ID)).as_deref(), Some(ID));
        assert_eq!(entered(&argv("name")), None);
        assert_eq!(entered(&argv(ID)[..3]), None);
    }
    #[test]
    fn a_process_beside_this_one_is_in_no_container() {
        assert_eq!(of(i64::from(std::process::id())), None);
    }
}
