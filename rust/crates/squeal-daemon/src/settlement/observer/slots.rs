//! One clone-wide pool. Read all 32 before selecting, never skip damage or
//! choose between duplicate credentials. No maintenance writes during polls.
use super::{Binding, HOUR_NS, TurnStamp, sha256};
use crate::consumers::Key;
use rusqlite::{Error, Result, Transaction};
use squeal_keys::digest::{hex, sha256_hex};
use std::collections::{HashMap, HashSet, hash_map::Entry};

const LIMIT: usize = 32;
type Hash = [u8; 32];

pub(super) struct Slots(Vec<Slot>);

pub(super) struct Slot {
    index: usize,
    root: String,
    session: Hash,
    turn: Hash,
    boot: Hash,
    clock: Hash,
    issued: u64,
    expires: u64,
    binding: Hash,
    first: Hash,
    pub(super) second: Hash,
}

fn key(index: usize) -> String {
    format!("dev.observer:{index:02}")
}

fn identity(turn: &TurnStamp) -> Hash {
    let c = turn.consumer();
    let stamp = turn.stamp(None);
    sha256(&[
        stamp.generation.0.as_bytes(),
        &stamp.turn.to_be_bytes(),
        &c.registered_at().to_be_bytes(),
    ])
}

pub(super) fn load(tx: &Transaction<'_>) -> Result<Slots> {
    let mut stmt =
        tx.prepare("SELECT key,value FROM meta WHERE key GLOB 'dev.observer:*' LIMIT 33")?;
    let mut rows = stmt.query([])?;
    let mut slots = Vec::new();
    let mut seen = HashSet::new();
    while let Some(row) = rows.next()? {
        let name = row.get_ref(0)?.as_str()?;
        let value = row.get_ref(1)?.as_str()?;
        let slot = Slot::parse(name, value).ok_or(Error::InvalidQuery)?;
        if !seen.insert(slot.first) || !seen.insert(slot.second) {
            return Err(Error::InvalidQuery);
        }
        slots.push(slot);
    }
    Ok(Slots(slots))
}

impl Slot {
    // Canonical, bounded text in scratch meta. The checksum catches accidental
    // damage and slot moves, not a hostile writer or a database restore.
    fn encode(&self) -> String {
        let body = format!(
            "1:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
            self.root,
            hex(&self.session),
            hex(&self.turn),
            hex(&self.boot),
            hex(&self.clock),
            self.issued,
            self.expires,
            hex(&self.binding),
            hex(&self.first),
            hex(&self.second)
        );
        let checksum = sha256_hex(&[key(self.index).as_bytes(), body.as_bytes()]);
        format!("{body}:{checksum}")
    }

    fn parse(name: &str, value: &str) -> Option<Self> {
        if name.len() != key(0).len() || value.len() > 1024 || !value.is_ascii() {
            return None;
        }
        let index = name.strip_prefix("dev.observer:")?.parse().ok()?;
        if index >= LIMIT || name != key(index) {
            return None;
        }
        let mut fields = value.strip_prefix("1:")?.split(':');
        let root = fields.next()?;
        if root.len() != 16
            || !root
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            return None;
        }
        let slot = Slot {
            index,
            root: root.into(),
            session: hash(fields.next()?)?,
            turn: hash(fields.next()?)?,
            boot: hash(fields.next()?)?,
            clock: hash(fields.next()?)?,
            issued: fields.next()?.parse().ok()?,
            expires: fields.next()?.parse().ok()?,
            binding: hash(fields.next()?)?,
            first: hash(fields.next()?)?,
            second: hash(fields.next()?)?,
        };
        if !(1..=HOUR_NS).contains(&slot.expires.checked_sub(slot.issued)?) {
            return None;
        }
        (slot.encode() == value).then_some(slot)
    }

    pub(super) fn delete(&self, tx: &Transaction<'_>) -> Result<()> {
        if tx.execute("DELETE FROM meta WHERE key=?", [key(self.index)])? != 1 {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }

    // No raw consumer identifier in these slots. Compare the durable pin and
    // epoch through their existing reader, never reconstruct a receipt.
    fn departed(&self, tx: &Transaction<'_>) -> Result<bool> {
        let mut stmt =
            tx.prepare("SELECT session_id FROM consumers WHERE worktree_id=? AND agent_id='main'")?;
        let mut rows = stmt.query([&self.root])?;
        while let Some(row) = rows.next()? {
            let session = row.get_ref(0)?.as_str()?;
            if sha256(&[session.as_bytes()]) == self.session {
                let c = Key::new(&self.root, session, "main")?
                    .resolve(tx)?
                    .ok_or(Error::InvalidQuery)?;
                return Ok(identity(&c.turn_stamp(tx)?) != self.turn);
            }
        }
        Ok(true)
    }
}

fn hash(raw: &str) -> Option<Hash> {
    if raw.len() != 64 {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&raw[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(bytes)
}

pub(super) struct Vacancy<'a> {
    index: usize,
    reap: Vec<&'a Slot>,
}

impl Slots {
    pub(super) fn contains(&self, commitment: &Hash) -> bool {
        self.0
            .iter()
            .any(|s| s.first == *commitment || s.second == *commitment)
    }

    pub(super) fn find(&self, turn: &TurnStamp, b: Binding, first: &Hash) -> Option<&Slot> {
        let id = turn.consumer().key().identity();
        self.0.iter().find(|s| {
            s.first == *first
                && s.binding == b.digest
                && s.root == id.worktree_id
                && s.session == sha256(&[id.session_id.as_bytes()])
                && s.turn == identity(turn)
                && s.boot == sha256(&[&b.boot])
                && s.clock == b.clock
                && b.now_ns >= s.issued
                && b.expires_ns == s.expires
        })
    }

    pub(super) fn vacancy(&self, tx: &Transaction<'_>, b: Binding) -> Result<Option<Vacancy<'_>>> {
        let mut occupied = [false; LIMIT];
        let mut reap = Vec::new();
        let mut departed = HashMap::new();
        let boot = sha256(&[&b.boot]);
        for s in &self.0 {
            // Different time namespaces can coexist. Only compare ticks on
            // the same clock, or discard a verified previous boot outright.
            if s.boot != boot || (s.clock == b.clock && b.now_ns >= s.expires) {
                reap.push(s);
                continue;
            }
            // Several events can share a registration and durable turn.
            // Resolve that consumer only once in this transaction.
            let gone = match departed.entry((&s.root, s.session, s.turn)) {
                Entry::Vacant(e) => *e.insert(s.departed(tx)?),
                Entry::Occupied(e) => *e.get(),
            };
            if gone {
                reap.push(s);
            } else {
                occupied[s.index] = true;
            }
        }
        Ok(occupied
            .iter()
            .position(|v| !v)
            .map(|index| Vacancy { index, reap }))
    }
}

impl Vacancy<'_> {
    pub(super) fn issue(
        self,
        tx: &Transaction<'_>,
        turn: &TurnStamp,
        b: Binding,
        first: Hash,
        second: Hash,
    ) -> Result<()> {
        for slot in self.reap {
            slot.delete(tx)?;
        }
        let id = turn.consumer().key().identity();
        let slot = Slot {
            index: self.index,
            root: id.worktree_id.clone(),
            session: sha256(&[id.session_id.as_bytes()]),
            turn: identity(turn),
            boot: sha256(&[&b.boot]),
            clock: b.clock,
            issued: b.now_ns,
            expires: b.expires_ns,
            binding: b.digest,
            first,
            second,
        };
        if tx.execute(
            "INSERT INTO meta(key,value) VALUES(?,?)",
            [key(self.index), slot.encode()],
        )? != 1
        {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }
}
