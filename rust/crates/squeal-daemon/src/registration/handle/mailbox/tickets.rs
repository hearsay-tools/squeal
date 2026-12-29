//! 032-1141. Loading the test configuration can block the owner for the
//! entire wait. Accept the request here, not on the engine's thread.
use super::*;
use crate::socket::Kept;
use squeal_json::{Value, object};

struct Ticket {
    id: String,
    run: Kept,
    listed: Option<Instant>,
}
#[derive(Default)]
pub(in crate::registration::handle) struct Tickets {
    pub remote: bool,
    pending: Vec<Ticket>,
}
impl Tickets {
    pub fn reserve(&mut self, run: Kept) -> io::Result<Value> {
        if self.pending.len() >= 64 {
            return Ok(object! {"full"=>true});
        }
        let id = crate::primitives::random_hex()?;
        self.pending.push(Ticket {
            id: id.clone(),
            run,
            listed: None,
        });
        Ok(object! {"id"=>id})
    }
    pub fn claim(&mut self, id: &str) -> Value {
        let before = self.pending.len();
        self.pending.retain(|t| t.id != id);
        object! {"claimed"=>before!=self.pending.len()}
    }
}
impl Mailbox {
    pub fn remote(&self, remote: bool) {
        self.shared.tickets.lock().unwrap().remote = remote;
    }
    /// A client still waiting takes its request back when it sees the
    /// inventory. Otherwise, even on Ctrl-C, the owner takes it once.
    pub fn release(&self, listed: bool, room: usize) -> (bool, Vec<Kept>) {
        let mut tickets = self.shared.tickets.lock().unwrap();
        let pending = &mut tickets.pending;
        let mut ready = Vec::new();
        let mut i = 0;
        while i < pending.len() && ready.len() < room {
            if !listed {
                pending[i].listed = None;
            } else if pending[i].listed.get_or_insert_with(Instant::now).elapsed()
                >= Duration::from_secs(2)
            {
                ready.push(pending.remove(i).run);
                continue;
            }
            i += 1;
        }
        (!pending.is_empty(), ready)
    }
}
