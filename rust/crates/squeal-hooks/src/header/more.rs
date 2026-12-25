//! What a list of failures leaves out. A record of a start is bounded, a
//! number of failures is not: the first are kept whole, the rest are counted.
use super::{Failure, Value};
use squeal_text::{
    decode::{Decoded, number},
    detail::checks::{CheckCounts, Validity, check_parts_text, count_checks},
};

const VALIDITIES: [Validity; 4] = [
    Validity::Current,
    Validity::Pending,
    Validity::Stale,
    Validity::Unknown,
];

/// By validity, then tests, test files and setups.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct More([[usize; 3]; 4]);

impl More {
    /// Each failure as its kind (a test, a test file, a setup) and its validity.
    pub fn count(failures: impl IntoIterator<Item = (usize, Validity)>) -> Self {
        let mut out = Self::default();
        for (kind, validity) in failures {
            out.0[at(validity)][kind] += 1;
        }
        out
    }

    pub fn to_value(self) -> Value {
        Value::Array(
            self.0
                .iter()
                .map(|row| Value::Array(row.iter().map(|&n| (n as i64).into()).collect()))
                .collect(),
        )
    }

    pub fn decode(v: &Value, what: &str) -> Decoded<Self> {
        let mut out = Self::default();
        for (i, row) in out.0.iter_mut().enumerate() {
            for (j, n) in row.iter_mut().enumerate() {
                *n = number(&v[i][j], what)? as usize;
            }
        }
        Ok(out)
    }

    pub fn total(&self) -> usize {
        VALIDITIES.iter().map(|v| self.of(*v)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    pub(super) fn of(&self, validity: Validity) -> usize {
        self.0[at(validity)].iter().sum()
    }

    /// Nothing has been checked against the files as they are now.
    #[must_use]
    pub fn historical(mut self) -> Self {
        let current = std::mem::take(&mut self.0[at(Validity::Current)]);
        for (n, more) in self.0[at(Validity::Stale)].iter_mut().zip(current) {
            *n += more;
        }
        self
    }

    /// `10 tests, 4 test files that did not load`, with the failures of `shown`.
    pub(super) fn parts(&self, shown: &[Failure], only: Option<Validity>) -> (usize, String) {
        let checks: Vec<_> = shown
            .iter()
            .filter(|f| only.is_none_or(|v| f.validity == v))
            .map(|f| f.check.clone())
            .collect();
        let mut kinds = [0; 3];
        for v in VALIDITIES {
            if only.is_none_or(|o| o == v) {
                kinds
                    .iter_mut()
                    .zip(self.0[at(v)])
                    .for_each(|(n, m)| *n += m);
            }
        }
        let c = count_checks(&checks);
        let setups = c.setups.unwrap_or(0.) + kinds[2] as f64;
        let counts = CheckCounts {
            tests: c.tests + kinds[0] as f64,
            test_files: c.test_files + kinds[1] as f64,
            setups: (setups > 0.).then_some(setups),
        };
        (
            checks.len() + kinds.iter().sum::<usize>(),
            check_parts_text(counts, "that did not load"),
        )
    }
}

fn at(validity: Validity) -> usize {
    match validity {
        Validity::Current => 0,
        Validity::Pending => 1,
        Validity::Stale => 2,
        Validity::Unknown => 3,
    }
}
