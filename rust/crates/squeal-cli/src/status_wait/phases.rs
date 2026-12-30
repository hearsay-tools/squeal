//! The clone keeps its queue in memory: a queued file's stored row has no
//! pending phase. A named wait overlays the live phase of a selected file
//! so queued work is pending, never a settled stale verdict. The phase can
//! only hold a file. It never certifies a result: currentness stays with the
//! stored row, the revision and the state marker.
use super::{n, s};
use squeal_json::Value;
use squeal_states::model::KeyRow;
use squeal_store::repos::TestFileRef;
use std::{collections::HashMap, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Queued,
    Running,
    /// Waiting for a group's moment no request opened (manual, commit, pause
    /// or stop): only that moment or its group's run starts it. It never
    /// holds a wait, as TS `pauseOnlyIds` leaves it (019 D6).
    Awaits,
    /// Commit selection is in flight or a queued pause has arrived.
    /// Hold for the group, but do not promote or retry the file.
    Due,
    /// It has a result, but at an import list that another worktree made. This
    /// one reads its own soon, and it can lead to other inputs (032-1227).
    Taken,
}

pub(super) struct EditMove {
    pub first: i64,
    pub last: i64,
    pub closed: Option<i64>,
    pub prior: Vec<[i64; 3]>,
    pub dropped_through: i64,
    pub lane: bool,
    pub request: Option<String>,
    pub pending: bool,
}

/// Queued and running files at one revision, keyed by project and path.
#[derive(Default)]
pub(super) struct Phases {
    revision: i64,
    pub moves: Vec<(TestFileRef, EditMove)>,
    /// Files, at their keys, whose import list is one of another worktree and
    /// not read here yet. What is stored at such a key may be of other inputs.
    taken: HashMap<TestFileRef, String>,
    files: HashMap<(String, String), (String, Phase)>,
}

impl Phases {
    /// Whether no result of this file is known to be its own yet.
    pub fn is_taken(&self, file: &TestFileRef) -> bool {
        self.taken.contains_key(file)
    }
    /// The same at the row's own key and revision.
    pub fn takes(&self, row: &KeyRow) -> bool {
        row.revision == self.revision
            && row.key.is_some()
            && self.taken.get(&row.test_file) == row.key.as_ref()
    }
    /// Only at the row's own key and revision: a re-key withdraws the phase.
    pub fn of(&self, row: &KeyRow) -> Option<Phase> {
        let f = &row.test_file;
        let (key, phase) = self.files.get(&(f.project.clone(), f.path.clone()))?;
        (row.revision == self.revision && row.key.as_deref() == Some(key.as_str()))
            .then_some(*phase)
    }
}

/// Read bounded detail pages at `revision` until all `total` rows arrive.
/// Any revision, count or withdrawal change between pages refuses the cut.
pub(super) fn collect(
    revision: i64,
    total: u32,
    mut page: impl FnMut(u32) -> io::Result<Value>,
) -> io::Result<Phases> {
    let changed = || io::Error::other("the inventory changed between phase pages");
    let mut phases = Phases {
        revision,
        moves: vec![],
        taken: HashMap::new(),
        files: HashMap::new(),
    };
    let mut seen = 0u32;
    let mut fence = None;
    while seen < total {
        let reply = page(seen)?;
        let obs = &reply["observation"];
        let withdrawals = reply["withdrawals"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData)?;
        let rows = reply["files"]
            .as_array()
            .ok_or(io::ErrorKind::InvalidData)?;
        if obs["revision"] != revision
            || n(&obs["fileCount"]) != i64::from(total)
            || fence
                .replace((withdrawals, n(&obs["editSeq"])))
                .is_some_and(|prior| prior != (withdrawals, n(&obs["editSeq"])))
            || rows.is_empty()
            || rows.len() > (total - seen) as usize
        {
            return Err(changed());
        }
        for row in rows {
            let phase = match s(&row["phase"]) {
                _ if row["momentPending"].as_bool() == Some(true) => Some(Phase::Due),
                _ if row["awaitsMoment"].as_bool() == Some(true) => Some(Phase::Awaits),
                "queued" => Some(Phase::Queued),
                "running" => Some(Phase::Running),
                _ => None,
            };
            if let Some(m) = row.get("edit") {
                let bad = io::ErrorKind::InvalidData;
                let first = m[0].as_i64().ok_or(bad)?;
                let last = m[1].as_i64().ok_or(bad)?;
                if first > last || last > revision {
                    return Err(changed());
                }
                let mut prior = Vec::new();
                for span in m.as_array().ok_or(bad)?.iter().skip(6) {
                    prior.push([
                        span[0].as_i64().ok_or(bad)?,
                        span[1].as_i64().ok_or(bad)?,
                        span[2].as_i64().ok_or(bad)?,
                    ]);
                }
                phases.moves.push((
                    TestFileRef::from_json(row).ok_or(bad)?,
                    EditMove {
                        first,
                        last,
                        closed: m[2].as_i64(),
                        prior,
                        dropped_through: n(&m[5]),
                        lane: m[3].as_bool().ok_or(bad)?,
                        request: m[4].as_str().map(str::to_owned),
                        pending: matches!(phase, Some(Phase::Queued | Phase::Running)),
                    },
                ));
            }
            let key = || row["key"].as_str().ok_or(io::ErrorKind::InvalidData);
            if row["unconfirmed"].as_bool() == Some(true) {
                let file = TestFileRef::from_json(row).ok_or(io::ErrorKind::InvalidData)?;
                phases.taken.insert(file, key()?.into());
            }
            let Some(phase) = phase else { continue };
            phases.files.insert(
                (s(&row["project"]).into(), s(&row["path"]).into()),
                (key()?.into(), phase),
            );
        }
        seen += rows.len() as u32;
    }
    Ok(phases)
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::object;
    use squeal_store::repos::TestFileRef;

    fn row(path: &str, phase: Option<&str>) -> Value {
        object! {"project"=>"","path"=>path,"key"=>format!("k-{path}"),"current"=>false,"phase"=>phase}
    }
    fn reply(revision: i64, total: i64, withdrawals: i64, rows: Vec<Value>) -> Value {
        object! {"observation"=>object!{"revision"=>revision,"fileCount"=>total},
        "withdrawals"=>withdrawals,"files"=>rows}
    }
    fn key(path: &str, key: &str, revision: i64) -> KeyRow {
        KeyRow {
            test_file: TestFileRef::new("", path),
            key: Some(key.into()),
            revision,
            pending: None,
        }
    }
    // An inventory larger than one detail projection arrives in bounded pages.
    fn inventory(total: u32) -> Vec<Value> {
        (0..total)
            .map(|i| {
                let phase = match i % 3 {
                    0 => Some("queued"),
                    1 => Some("running"),
                    _ => Some("settled"),
                };
                row(&format!("t{i:04}.test.mjs"), phase)
            })
            .collect()
    }

    #[test]
    fn pages_a_large_inventory_without_losing_keys() {
        let all = inventory(2906);
        let mut offsets = vec![];
        let phases = collect(7, 2906, |offset| {
            offsets.push(offset);
            let rows = all
                .iter()
                .skip(offset as usize)
                .take(1024)
                .cloned()
                .collect();
            Ok(reply(7, 2906, 2, rows))
        })
        .unwrap();
        assert_eq!(offsets, [0, 1024, 2048]);
        assert_eq!(phases.files.len(), 1938);
        let at = |i: u32| {
            key(
                &format!("t{i:04}.test.mjs"),
                &format!("k-t{i:04}.test.mjs"),
                7,
            )
        };
        assert_eq!(phases.of(&at(0)), Some(Phase::Queued));
        assert_eq!(phases.of(&at(2905)), Some(Phase::Running));
        assert_eq!(phases.of(&at(2)), None);
        let mut waits = row("m.mjs", Some("queued"));
        if let Value::Object(o) = &mut waits {
            o.insert("awaitsMoment", true);
        }
        let one = collect(7, 1, |_| Ok(reply(7, 1, 2, vec![waits.clone()]))).unwrap();
        assert_eq!(one.of(&key("m.mjs", "k-m.mjs", 7)), Some(Phase::Awaits));
        // Another key or another revision is not this phase.
        assert_eq!(phases.of(&key("t0000.test.mjs", "old", 7)), None);
        assert_eq!(
            phases.of(&key("t0000.test.mjs", "k-t0000.test.mjs", 6)),
            None
        );
    }

    #[test]
    fn refuses_a_cut_that_moves_between_pages() {
        let all = inventory(1500);
        for (revision, count, withdrawals) in [(8, 1500, 2), (7, 1501, 2), (7, 1500, 3)] {
            let result = collect(7, 1500, |offset| {
                let rows = all
                    .iter()
                    .skip(offset as usize)
                    .take(1024)
                    .cloned()
                    .collect();
                Ok(if offset == 0 {
                    reply(7, 1500, 2, rows)
                } else {
                    reply(revision, count, withdrawals, rows)
                })
            });
            assert!(result.is_err());
        }
        // An empty or oversized page cannot be read as the end of the inventory.
        assert!(collect(7, 1500, |_| Ok(reply(7, 1500, 2, vec![]))).is_err());
        assert!(collect(7, 2, |_| Ok(reply(7, 2, 2, inventory(3)))).is_err());
    }
}
