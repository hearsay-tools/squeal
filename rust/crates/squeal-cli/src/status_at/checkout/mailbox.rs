//! One append-only mailbox per owner. The number pinned by a join is a
//! barrier, not a request. Only the owner executes asks, in admission order.
use super::*;

pub(in crate::status_at) struct Ticket {
    pub id: CommitIdentity,
    pub number: i64,
    _waiter: fs::File,
}
fn read(p: &Path) -> Result<Value> {
    Ok(squeal_json::parse(&fs::read_to_string(p)?)?)
}
pub(super) fn inbox(id: &CommitIdentity) -> PathBuf {
    Path::new(&id.folder).join(format!(
        "run/native-{}",
        id.marker.daemon.as_ref().unwrap().pid
    ))
}
pub(super) fn accepted(dir: &Path) -> Result<i64> {
    let path = dir.join("accepted");
    if !path.try_exists()? {
        return Ok(0);
    }
    read(&path)?
        .as_i64()
        .ok_or_else(|| "invalid request sequence".into())
}
// Caller holds checkouts.lock through admission and publication of the pin.
pub(super) fn admit(c: &Call, id: CommitIdentity) -> Result<Ticket> {
    if !alive(&id) {
        return Err("commit daemon stopped".into());
    }
    let dir = inbox(&id);
    let waiter = fs::File::open(&dir)?;
    waiter.lock_shared()?;
    write(&dir.join("activity"), &lease(process::id()))?;
    let mut number = accepted(&dir)?;
    if c.args.run {
        number += 1;
        let ask = object! {"changed"=>&c.changed,"named"=>&c.paths,"allMissing"=>c.args.all,"root"=>c.root.to_string_lossy().as_ref()};
        write(&dir.join(format!("ask-{number}")), &ask)?;
        write(&dir.join("accepted"), &Value::from(number))?;
    }
    Ok(Ticket {
        id,
        number,
        _waiter: waiter,
    })
}
impl Ticket {
    pub fn receipt(&self, n: i64) -> Option<Value> {
        let dir = inbox(&self.id);
        let error = dir.join("failed");
        let p = if error.exists() {
            error
        } else {
            dir.join(format!("reply-{n}"))
        };
        read(&p).ok()
    }
}
fn execute(c: &mut Call, id: &CommitIdentity, live: Live, ask: &Value) -> (Live, Value) {
    c.paths = strings(&ask["named"]);
    c.changed = strings(&ask["changed"]);
    c.args.all = ask["allMissing"].as_bool() == Some(true);
    let root = PathBuf::from(text(&ask["root"]));
    let original = std::mem::replace(&mut c.root, root);
    let mut q = Queue {
        tree: Some(id.tree.clone()),
        live: Some(live),
        ..Queue::default()
    };
    let result = (|| -> Result<Value> {
        if layout::resolve_common_dir(&c.root)?.as_ref() != Some(&c.common) {
            return Err("request is not from this clone".into());
        }
        if let Some(p) = keyed::changed(c, Path::new(&id.tree))? {
            return Ok(object! {"changed"=>p,"by"=>"run"});
        }
        proven::unchanged(c, id)?;
        q.read(c, false)?;
        q.enqueue(c, None)?;
        Ok(q.receipt(c))
    })()
    .unwrap_or_else(|e| object! {"problem"=>e.to_string()});
    c.root = original;
    (q.live.take().unwrap(), result)
}
pub(super) fn drain(
    c: &mut Call,
    id: &CommitIdentity,
    mut live: Live,
    done: &mut i64,
) -> Result<Live> {
    let dir = inbox(id);
    // A finite cut lets the owner observe stop and TTL even under load.
    let through = accepted(&dir)?;
    while *done < through && alive(id) {
        let next = *done + 1;
        let ask = read(&dir.join(format!("ask-{next}")))?;
        live.end = deadline(30);
        let (owner, reply) = execute(c, id, live, &ask);
        live = owner;
        let _guard = lock(c)?;
        if !alive(id) || identity(c, Path::new(&id.folder))?.marker.daemon != id.marker.daemon {
            return Err("checkout changed owner".into());
        }
        write(&dir.join(format!("reply-{next}")), &reply)?;
        *done = next;
    }
    Ok(live)
}
