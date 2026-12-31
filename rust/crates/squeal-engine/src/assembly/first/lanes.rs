//! What the lanes said of the tests of a first part. While the rest is listed
//! they are asked again. One that now names another environment for them, or
//! no longer has one of them, takes back that their results are current, also
//! before the new listing is published (032-715).
use super::super::scan::{Scan, same_environment};
use crate::keying::Identity;
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Environment;
use std::sync::atomic::{AtomicBool, Ordering};

pub(in crate::assembly) struct Lanes {
    parts: Vec<Lane>,
    left: AtomicBool,
}
/// Of one host, and only the projects that have a test here.
struct Lane {
    part: usize,
    files: Vec<TestFileRef>,
    environments: Vec<(Environment, Identity)>,
}

impl Lanes {
    /// Of a scan that is complete.
    pub fn of(scan: &Scan) -> Self {
        let mut parts: Vec<Lane> = vec![];
        for (n, env) in scan.environments.iter().enumerate() {
            let project = &env.runner.project;
            let own = scan.closures.iter().map(|c| &c.test_file);
            let own: Vec<_> = own.filter(|f| f.project == *project).cloned().collect();
            if own.is_empty() {
                continue;
            }
            // Every host names both of a project together, in one order.
            let identity = scan.producers[n].1.identity.clone();
            let part = scan.parts[project] as usize;
            let at = parts.iter().position(|l| l.part == part);
            let at = at.unwrap_or_else(|| {
                parts.push(Lane {
                    part,
                    files: vec![],
                    environments: vec![],
                });
                parts.len() - 1
            });
            parts[at].files.extend(own);
            parts[at].environments.push((env.clone(), identity));
        }
        Self {
            parts,
            left: AtomicBool::new(false),
        }
    }
    pub fn left(&self) -> bool {
        self.left.load(Ordering::Acquire)
    }
    fn of_part(&self, part: usize) -> impl Iterator<Item = &Lane> {
        self.parts.iter().filter(move |lane| lane.part == part)
    }
    fn judge(&self, same: bool) {
        self.left.fetch_or(!same, Ordering::AcqRel);
    }
    /// All files that this host lists now.
    pub fn listed(&self, part: usize, files: &[TestFileRef]) {
        let mut own = self.of_part(part).flat_map(|lane| &lane.files);
        self.judge(own.all(|f| files.contains(f)));
    }
    /// All environments that it names now, and on which machine.
    pub fn named<'a>(
        &self,
        part: usize,
        now: impl Iterator<Item = (&'a Environment, &'a Identity)> + Clone,
    ) {
        let mut own = self.of_part(part).flat_map(|lane| &lane.environments);
        self.judge(own.all(|(env, id)| {
            now.clone()
                .any(|(e, i)| i == id && same_environment(env, e) && env.elsewhere == e.elsewhere)
        }));
    }
}
