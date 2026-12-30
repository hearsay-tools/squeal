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
use bed::{Agent, Bed, FILES};
use rig::*;
use squeal_engine::outcomes::{Known, Outcome};
use squeal_hooks::news::{self, TempRoots};
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;

#[path = "quiet/bed.rs"]
mod bed;
#[path = "quiet/first.rs"]
mod first;
#[path = "quiet/named.rs"]
mod named;
#[path = "quiet/once.rs"]
mod once;
#[path = "../delivery/rig.rs"]
mod rig;
#[path = "quiet/started.rs"]
mod started;
#[path = "quiet/unknown.rs"]
mod unknown;

#[derive(Default, Debug)]
struct Count {
    quiet: usize,
    after_an_edit: usize,
    unlisted: usize,
    spoken: usize,
    /// Quiet, with first passes to mark, or only others.
    passes: usize,
    others: usize,
    /// Quiet, though a test became UNKNOWN.
    unknown: usize,
    /// Silent by the whole read, and a doubt here.
    doubts: usize,
    /// Before an edit: silent by the store alone, and a regression told.
    edits: usize,
    /// Of these, with first passes that stay owed.
    edits_beside_passes: usize,
    regressions: usize,
}

fn marks(updates: &[(i64, Option<consumers::Entry>)], advance: Option<i64>) -> String {
    let marks: Vec<_> = (updates.iter())
        .map(|(id, e)| {
            (
                id,
                e.as_ref().map(|e| (e.outcome, &e.fingerprint, e.told_at)),
            )
        })
        .collect();
    format!("{marks:?} {advance:?}")
}

/// Every message source but the side stores, whose read is the same one.
struct Whole {
    says: bool,
    marks: bool,
    text: String,
    bundle: crate::settlement::Bundle,
}

/// The slots that a hook writes.
fn changed(bundle: &crate::settlement::Bundle) -> Vec<u8> {
    let slots = bundle.patches.iter().map(|p| p.retained());
    slots
        .filter(|(.., prior, next)| prior != next)
        .map(|(_, slot, ..)| slot as u8)
        .collect()
}

impl Whole {
    /// All that the hook would print and store.
    fn settles(&self) -> String {
        let slots = self.bundle.patches.iter().map(|p| p.retained());
        let slots: Vec<_> = slots
            .map(|(_, slot, prior, next)| (slot as u8, prior, next))
            .collect();
        let tests = self.bundle.tests.as_ref().unwrap();
        let marks = marks(&tests.updates, tests.advance);
        format!("{} {marks} {slots:?}", self.text)
    }
}

impl Bed {
    /// The engine's publication of just what the store has.
    fn evidence(&self, tx: &Transaction<'_>, busy: bool, grown: bool) -> Result<Evidence> {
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
            let proven = |k: &&Known| k.states.iter().all(|s| s.outcome != Outcome::Unknown);
            let holds = known.is_some_and(|k| proven(&k) && k.key.as_ref() == Some(&key));
            // One that ended without an answer does not run again by itself.
            let ended = known.is_some_and(|k| !proven(&k) && k.key.as_ref() == Some(&key));
            let phase = match pending.as_deref() {
                Some("queued") => Phase::Queued,
                Some(_) => Phase::Running(run),
                None if busy && !holds && !ended => Phase::Queued,
                None => Phase::Settled,
            };
            files.push(File {
                project: "p".into(),
                path,
                key,
                keyed: true,
                current: holds && phase == Phase::Settled,
                phase: Some(phase),
                grown: grown && !holds,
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
            // Also a listing of an older revision, which only the store tells.
            scanned: self.answers || (!self.listed && self.revision % 2 == 0),
            version: Some(crate::VERSION.into()),
        }
    }

    /// Today's read. Before the files are listed the engine does not answer in
    /// time, and the hook speaks of recorded failures alone.
    fn whole(&self, agent: &Agent, edited: bool, busy: bool) -> io::Result<Whole> {
        let tool = Event::Tool;
        let whole = self.read(agent, (tool, edited), busy, false, false)?;
        // The read of the concerned files alone, which the hook now makes.
        let part = self.read(agent, (tool, edited), busy, true, false)?;
        assert_eq!(part.settles(), whole.settles(), "{:#?}", self.log);
        assert_eq!((part.says, part.marks), (whole.says, whole.marks));
        assert!(part.bundle.contact == whole.bundle.contact);
        Ok(whole)
    }

    fn read(
        &self,
        agent: &Agent,
        (event, edited): (Event, bool),
        busy: bool,
        part: bool,
        grown: bool,
    ) -> io::Result<Whole> {
        let (s, c) = (&self.r.scratch, &agent.consumer);
        let mut external = self.r.inputs(self.at, true);
        external.unanswered = !self.answers;
        let existing = external.existing(s, c, end())?;
        let display = display();
        let sides = hook_registration::sides(external.policy()).unwrap();
        let roots = TempRoots::new::<&str>(&[]);
        let request = delivery::Request {
            writing: None,
            pin: c,
            harness: Harness::ClaudeCode,
            handed: None,
            event,
            edited,
            existing: Some(&existing),
            at: self.at,
            at_revision: None,
            display: &display,
            roots: &roots,
            sides: &sides,
        };
        let draft = writer::snapshot(s, StoreKind::Main, |tx| {
            let fresh = self
                .answers
                .then(|| self.evidence(tx, busy, grown))
                .transpose()?;
            let fresh = fresh.map(std::sync::Arc::new);
            let walks = fresh
                .as_ref()
                .map(|e| crate::hook_read::owner::closures(tx, &self.r.root, e));
            let (walks, proof) = (walks.transpose()?, fresh.as_deref());
            let tests = if part {
                test_news::cache::told(tx, c, self.at, fresh.as_ref(), false)?
            } else {
                test_news::cache::project(tx, c, self.at, proof, None, false)?
            };
            let read = (tests, external.status(tx, c, proof)?);
            delivery::from_read(tx, &request, &external, proof, walks.as_deref(), None, read)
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

    fn request<T>(&self, agent: &Agent, ask: impl FnOnce(&Request<'_>) -> T) -> T {
        let command = "my sq".into();
        ask(&Request {
            writing: None,
            pin: &agent.consumer,
            turn: 0,
            harness: Harness::ClaudeCode,
            endpoint: true,
            process: None,
            command: &command,
            at: self.at,
            end: end(),
        })
    }

    fn ask(&self, agent: &Agent, edited: bool, busy: bool) -> Option<Quiet> {
        let (presence, at) = (self.presence(), (edited, busy, None));
        let asked = self.request(agent, |r| {
            r.quiet(&self.r.scratch, &self.r.env, presence, at, None)
        });
        // The service would take a refusal as a doubt. None of these is one. It
        // asks an engine that answers for the report of a commit (032-690).
        match asked.unwrap() {
            Asked::Quiet(quiet) => Some(*quiet).filter(|q| !(q.commit && self.answers)),
            Asked::Fixes(_) | Asked::Doubt(_) => None,
        }
    }

    /// The hook before an edit, asked both ways. It settles nothing here.
    fn before_an_edit(&self, agent: &Agent, busy: bool, count: &mut Count) {
        let bundle = self.request(agent, |r| {
            r.no_regression(&self.r.scratch, &self.r.env, None)
        });
        let bundle = bundle.unwrap();
        let whole = self.read(agent, (Event::Peek, false), busy, false, false);
        let whole = whole.unwrap();
        count.regressions += usize::from(whole.says);
        if let Some(bundle) = bundle {
            let silent = !whole.says && !whole.marks;
            assert!(silent, "{}\n{:#?}", whole.text, self.log);
            // What the whole read compares beside that is of news it does not tell.
            assert_eq!(changed(&bundle), changed(&whole.bundle));
            assert!(bundle.contact == whole.bundle.contact);
            count.edits += 1;
            let owed = self.r.read(|tx| {
                test_news::owed(tx, &agent.consumer, self.at, &TempRoots::new::<&str>(&[]))
            });
            count.edits_beside_passes += usize::from(matches!(owed, test_news::Owed::Marks(_)));
        }
    }

    fn settle(&mut self, i: usize, bundle: crate::settlement::Bundle) {
        let agent = &self.agents[i];
        let lease = self.r.book.reserve(&agent.pin, end()).unwrap();
        let c = agent.consumer.clone();
        let done = (self.r.book).silent(lease, bundle, self.at, end(), move |tx| c.current(tx));
        self.agents[i].pin = done.unwrap().pin;
    }

    /// One tool hook, asked both ways and then settled as one of them.
    fn hook(&mut self, r: &mut Random, count: &mut Count) {
        let i = r.below(self.agents.len());
        let (edited, busy) = (r.below(2) == 0, self.busy() || r.below(4) == 0);
        // It can also list what the store does not know of yet.
        self.answers = self.listed && r.below(6) != 0;
        let agent = &self.agents[i];
        let quiet = self.ask(agent, edited, busy);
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
        if r.below(4) == 0 {
            // Beside files whose inputs another worktree extended.
            let grown = |part| {
                let read = self.read(agent, (Event::Tool, edited), busy, part, true);
                read.map_or_else(|e| e.to_string(), |read| read.settles())
            };
            assert_eq!(grown(true), grown(false), "{:#?}", self.log);
        }
        self.before_an_edit(agent, busy, count);
        let whole = self.whole(agent, edited, busy);
        let whole = whole.unwrap_or_else(|e| panic!("{e:?}\n{:#?}", self.log));
        if let Some(q) = quiet.as_ref().filter(|q| q.unknown) {
            // Only that. Neither says nor marks it, and it stays news.
            assert!(only_unknown(&self.r, &agent.consumer, self.at));
            assert!(q.bundle.marks.is_none());
            assert!(!self.answers || whole.says, "{:#?}", self.log);
            count.unknown += 1;
        } else if let Some(q) = &quiet {
            assert!(!only_unknown(&self.r, &agent.consumer, self.at));
            assert!(!whole.says, "{}\n{:#?}", whole.text, self.log);
            // It marks as the whole read does. Without an answer of the engine
            // that one reads failures alone.
            let tests = whole.bundle.tests.as_ref().unwrap();
            let found = q.bundle.marks.as_ref();
            if self.answers {
                let found = found.map_or((&[][..], None), |p| (&p.updates[..], p.advance));
                let whole = marks(&tests.updates, tests.advance);
                assert_eq!(marks(found.0, found.1), whole, "{:#?}", self.log);
            }
            assert_eq!(whole.marks, self.answers && found.is_some());
            count.passes += usize::from(found.is_some_and(|p| p.advance.is_some()));
            count.others += usize::from(found.is_some_and(|p| p.advance.is_none()));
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
        let (vote, at) = (r.below(4) != 0, self.at);
        if whole.says {
            let lease = self.r.book.reserve(&agent.pin, end()).unwrap();
            let id = self.r.book.offer(lease, whole.bundle).unwrap();
            let voted = (self.r.book).verdict(&agent.pin, &id, vote, at, end());
            if let Some(settled) = voted.unwrap() {
                self.agents[i].pin = settled.pin;
            }
        } else {
            let bundle = quiet
                .filter(|_| r.below(2) == 0)
                .map_or(whole.bundle, |q| q.bundle);
            self.settle(i, bundle);
        }
    }
}

/// Whether all news of the tests, by the whole read, is what became UNKNOWN.
fn only_unknown(r: &Rig, pin: &consumers::Pin, at: i64) -> bool {
    r.read(|tx| {
        let roots = TempRoots::new::<&str>(&[]);
        let read = test_news::read(tx, pin, at, None)?;
        let entries = news::plan(&read.snapshot(&roots), None).entries;
        let unknown = |e: &news::Entry<'_>| e.kind == news::Kind::ToUnknown;
        Ok(!entries.is_empty() && entries.iter().all(unknown))
    })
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
    assert!(count.spoken > 100 && count.passes > 5, "{count:?}");
    assert!(count.edits > 200 && count.regressions > 10, "{count:?}");
    assert!(count.edits_beside_passes > 5, "{count:?}");
    assert!(count.others > 5 && count.unknown > 5, "{count:?}");
}
