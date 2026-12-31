//! PROBE (032-1313)
use super::*;
impl Keying {
    pub(crate) fn dump(&self, ledger: &Ledger) -> String {
        let names = |ids: &BTreeSet<PathId>| ids.iter().map(|&i| path(ledger, i).unwrap().to_owned()).collect::<Vec<_>>();
        let mut e: Vec<_> = self.observed.expansions.iter().map(|x| format!("{x:?}")).collect();
        e.sort();
        let mut d: Vec<_> = self.observed.files.iter().map(|(id, r)| format!("{id:?} {:?}", r.directories.iter().collect::<Vec<_>>())).collect();
        d.sort();
        let all: Vec<_> = (0..).map_while(|i| ledger.paths().resolve_at(i)).map(|n| String::from_utf8_lossy(n).into_owned()).collect();
        format!("declared {:?}\nextras {:?}\nwaiting {:?} answered {} steps {} marked {}\n{e:#?}\n{d:#?}\nglobs {:?}\nledger {all:#?}\n", names(&self.declared), names(&self.extras),
            self.waiting, self.answered, self.steps, self.observed.marked, self.glob_delta(ledger).unwrap())
    }
}
