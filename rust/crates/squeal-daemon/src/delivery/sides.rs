use super::*;
use std::collections::HashSet;
use surfaces::{Alongside, Boundary, Code, Lint, Read, Target};

pub(super) fn loaders(
    req: &Request<'_>,
    fresh: Option<&Evidence>,
    walks: Option<&[Option<Vec<J>>]>,
) -> Result<Option<HashMap<String, usize>>> {
    let Some((fresh, walks)) = fresh.zip(walks).filter(|(f, _)| {
        !f.refining && req.sides.code.is_some() && !matches!(req.event, Event::Peek | Event::Idle)
    }) else {
        return Ok(None);
    };
    let mut counts = HashMap::new();
    let mut budget = 8usize << 20;
    for (file, walk) in fresh.files.iter().zip(walks) {
        let Some(paths) = file.verified_key().and(walk.as_deref()) else {
            return Ok(None);
        };
        let mut seen = HashSet::new();
        for path in paths {
            let p = path.as_str().ok_or(Error::InvalidQuery)?;
            budget = budget
                .checked_sub(p.len() + 64)
                .ok_or(Error::InvalidQuery)?;
            if seen.insert(p) {
                *counts.entry(p.to_owned()).or_default() += 1;
            }
        }
    }
    Ok(Some(counts))
}
pub(crate) type Reads = (Code, Lint, Vec<(Side, io::Error)>);
impl Draft<'_> {
    pub(crate) fn sides(&self, scratch: &Scratch) -> io::Result<Reads> {
        let d = &self.projection.context;
        let req = self.request;
        let boundary = match req.event {
            Event::Tool | Event::Prompt => Boundary::Tool,
            Event::Stop
                if self.entries || d.changes.liveness.is_some() || d.changes.holds.is_some() =>
            {
                Boundary::Stop { ride: true }
            }
            Event::Stop if d.news().commit_changed => Boundary::CommitOnlyStop,
            Event::Stop => Boundary::Stop { ride: false },
            Event::Idle => Boundary::Waiter,
            Event::Peek => return Ok(Default::default()),
        };
        let target = Target {
            consumer: req.pin.key().identity().clone(),
            generation: req.pin.generation().clone(),
        };
        let read = Read {
            target: &target,
            at: req.at,
            since: self.since.as_ref(),
            boundary,
            command: req
                .display
                .command
                .as_str()
                .ok_or(io::ErrorKind::InvalidData)?,
            blocking: false,
        };
        self::read(
            scratch,
            read,
            req.sides,
            self.entries,
            self.loaders.as_ref(),
        )
    }
}

/// What the lint and code stores have for a consumer.
pub(crate) fn read(
    scratch: &Scratch,
    read: Read<'_>,
    sides: &lifecycle::Sides,
    test_entries: bool,
    loaders: Option<&HashMap<String, usize>>,
) -> io::Result<Reads> {
    let mut missing = vec![];
    let mut lint = Lint::default();
    if sides.lint {
        match surfaces::prepare_lint(scratch, read) {
            Ok(l) => lint = l,
            Err(e) => missing.push((Side::Lint, e)),
        }
    }
    let mut code = Code::default();
    if let Some(policy) = sides.code {
        let other = Alongside {
            lint_news: !lint.lines.is_empty(),
            test_entries,
            loaders,
        };
        match surfaces::prepare_code(scratch, read, policy, other) {
            Ok(c) => code = c,
            Err(e) => missing.push((Side::Code, e)),
        }
    }
    Ok((code, lint, missing))
}
