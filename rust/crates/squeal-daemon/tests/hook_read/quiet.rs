//! 032-577: what a quiet hook leaves unsaid is what the whole read would not
//! say either, over random stores of several agents. Each step also records
//! what a hook told, so the marks are those that hooks leave.
use super::*;
use crate::{
    consumers, delivery,
    random::Random,
    registration::evidence::{Evidence, File, Run},
    results,
};
use bed::{Agent, Bed};
use rig::*;
use squeal_hooks::news::TempRoots;
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;

#[path = "quiet/bed.rs"]
mod bed;
#[path = "../delivery/rig.rs"]
mod rig;

#[derive(Default, Debug)]
struct Count {
    quiet: usize,
    after_an_edit: usize,
    unlisted: usize,
    spoken: usize,
    /// Silent by the whole read, and a doubt here.
    doubts: usize,
}

/// Every message source but the side stores, whose read is the same one.
struct Whole {
    says: bool,
    marks: bool,
    text: String,
    bundle: crate::settlement::Bundle,
}

impl Bed {
    /// The engine's publication of just what the store has.
    fn evidence(&self, tx: &Transaction<'_>, busy: bool) -> Result<Evidence> {
        let wt = &self.r.root;
        let known: BTreeMap<_, _> = results::load(tx, wt)?
            .into_iter()
            .map(|(f, k)| (f.id(), k))
            .collect();
        let sql = "SELECT path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY path";
        let run = squeal_scheduler::RunId(1);
        let mut files = vec![];
        for row in tx
            .prepare(sql)?
            .query_map([wt], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        {
            let (path, key, pending): (String, String, Option<String>) = row?;
            let known = known.get(&TestFileRef::new("p", &path).id());
            let holds = known.is_some_and(|k| k.key.as_ref() == Some(&key));
            let phase = match pending.as_deref() {
                Some("queued") => Phase::Queued,
                Some(_) => Phase::Running(run),
                None if busy && !holds => Phase::Queued,
                None => Phase::Settled,
            };
            files.push(File {
                project: "p".into(),
                path,
                key,
                keyed: true,
                current: holds && phase == Phase::Settled,
                phase: Some(phase),
                known: known.map(Run::from),
                ..File::default()
            });
        }
        let policy = self.r.inputs(self.at, true).policy().clone();
        let mut e = Evidence::new(wt, "reg", policy.into(), self.revision);
        (e.fresh, e.ready, e.omitted) = (true, true, Some(0));
        e.growth = Some(crate::inventory::stamp(tx)?);
        e.files = files;
        Ok(e)
    }

    fn presence(&self) -> Presence {
        let alive = DaemonView::Alive {
            last_heartbeat_at: self.at,
            short: None,
            stopping: None,
            late: None,
        };
        Presence {
            header: alive.clone(),
            news: alive,
            rest: Rest::None,
            edit_down: None,
            started: Some(1),
            scanned: self.answers,
            version: Some(crate::VERSION.into()),
        }
    }

    /// Today's read. Before the files are listed the engine does not answer in
    /// time, and the hook speaks of recorded failures alone.
    fn whole(&self, agent: &Agent, edited: bool, busy: bool) -> io::Result<Whole> {
        let (s, c) = (&self.r.scratch, &agent.consumer);
        let mut external = self.r.inputs(self.at, true);
        external.unanswered = !self.answers;
        let existing = external.existing(s, c, end())?;
        let display = display();
        let sides = hook_registration::sides(external.policy()).unwrap();
        let roots = TempRoots::new::<&str>(&[]);
        let request = delivery::Request {
            pin: c,
            harness: Harness::ClaudeCode,
            handed: None,
            event: Event::Tool,
            edited,
            existing: Some(&existing),
            at: self.at,
            at_revision: None,
            display: &display,
            roots: &roots,
            sides: &sides,
        };
        let draft = writer::snapshot(s, StoreKind::Main, |tx| {
            if !self.answers {
                return delivery::read(tx, &request, &external, None, None, None);
            }
            let fresh = self.evidence(tx, busy)?;
            let walks = crate::hook_read::owner::closures(tx, &self.r.root, &fresh)?;
            delivery::read(tx, &request, &external, Some(&fresh), Some(&walks), None)
        })?;
        let prepared = draft.finish(s)?.prepared;
        let tests = prepared.bundle.tests.as_ref().unwrap();
        let marks = !tests.updates.is_empty()
            || tests.advance.is_some()
            || (prepared.bundle.patches.iter()).any(|p| p.retained().2 != p.retained().3);
        Ok(Whole {
            says: prepared.vote || prepared.text.is_some(),
            marks,
            text: format!("{:?}", prepared.text),
            bundle: prepared.bundle,
        })
    }

    fn busy(&self) -> bool {
        let sql = "SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND pending IS NOT NULL";
        self.r
            .read(|tx| tx.query_row(sql, [&self.r.root], |r| r.get::<_, i64>(0)))
            > 0
    }

    /// One tool hook, asked both ways and then settled as one of them.
    fn hook(&mut self, r: &mut Random, count: &mut Count) {
        let i = r.below(self.agents.len());
        let (edited, busy) = (r.below(2) == 0, self.busy() || r.below(4) == 0);
        // It can also list what the store does not know of yet.
        self.answers = self.listed && r.below(6) != 0;
        let agent = &self.agents[i];
        let command = "my sq".into();
        let request = Request {
            pin: &agent.consumer,
            turn: 0,
            harness: Harness::ClaudeCode,
            endpoint: true,
            process: None,
            command: &command,
            at: self.at,
            end: end(),
        };
        let presence = self.presence();
        let asked = request.quiet(&self.r.scratch, &self.r.env, presence, (edited, busy), None);
        // The service would take a refusal as a doubt. None of these is one.
        let quiet = asked.unwrap();
        self.log.push(format!(
            "hook of {i}: edited {edited}, quiet {}",
            quiet.is_some()
        ));
        if agent.owed {
            // The header comes first, and this hook tells no news.
            assert!(quiet.is_none());
            let (pin, consumer) = (agent.pin.clone(), agent.consumer.clone());
            self.r.header(&pin, &consumer, Harness::ClaudeCode, true);
            self.agents[i].owed = false;
            return;
        }
        let whole = self.whole(agent, edited, busy).unwrap();
        if let Some(q) = &quiet {
            assert!(
                !whole.says && !whole.marks,
                "{}\n{:#?}",
                whole.text,
                self.log
            );
            assert!(q.bundle.contact == whole.bundle.contact);
            assert_eq!(q.revision, self.revision);
            assert_eq!(q.unlisted, !self.answers);
            count.quiet += 1;
            count.after_an_edit += usize::from(edited);
            count.unlisted += usize::from(q.unlisted);
        } else if !whole.says && !whole.marks {
            count.doubts += 1;
            // The next hooks ask the engine again, until this passes.
            let marked = self.r.read(|tx| agent.consumer.told_up_to(tx));
            assert!(
                self.held || !self.answers || marked.is_none(),
                "{:#?}",
                self.log
            );
        }
        count.spoken += usize::from(whole.says);
        let lease = self.r.book.reserve(&agent.pin, end()).unwrap();
        let (vote, at) = (r.below(4) != 0, self.at);
        let settled = if whole.says {
            let id = self.r.book.offer(lease, whole.bundle).unwrap();
            self.r
                .book
                .verdict(&agent.pin, &id, vote, at, end())
                .unwrap()
        } else {
            let bundle = quiet
                .filter(|_| r.below(2) == 0)
                .map_or(whole.bundle, |q| q.bundle);
            let c = agent.consumer.clone();
            let done = self
                .r
                .book
                .silent(lease, bundle, at, end(), move |tx| c.current(tx));
            Some(done.unwrap())
        };
        if let Some(settled) = settled {
            self.agents[i].pin = settled.pin;
        }
    }
}

#[test]
fn a_quiet_hook_leaves_nothing_unsaid() {
    let mut count = Count::default();
    for seed in 1..=8u64 {
        let mut r = Random::seeded(seed);
        let mut bed = Bed::new();
        for _ in 0..120 {
            if r.below(3) == 0 {
                bed.change(&mut r);
            } else {
                bed.hook(&mut r, &mut count);
            }
        }
        bed.r.writers.close().unwrap();
    }
    // Each case occurred often enough to mean something.
    assert!(count.quiet > 120 && count.after_an_edit > 50 && count.unlisted > 10);
    assert!(count.spoken > 100, "{count:?}");
}
