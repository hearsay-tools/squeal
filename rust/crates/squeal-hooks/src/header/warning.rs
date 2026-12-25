use super::{
    InvalidTime, J, MESSAGE_CAP,
    daemon::{death, since},
};
use squeal_text::{
    daemon::{Down, late_heartbeat_detail, stopping_text},
    js,
};

pub fn not_validated(d: &Down, c: &J, death_told: bool) -> Result<J, InvalidTime> {
    if let Some(s) = &d.stopping {
        return Ok(js![
            "Not validated: the daemon is ",
            stopping_text(s, c, None)?,
            "; any change this call made has no result."
        ]);
    }
    if let Some(age) = d.heartbeat_late {
        return Ok(js![
            "Not validated: the daemon's heartbeat is late: ",
            late_heartbeat_detail(age, d.since)?,
            "; any change this call made has no result until it validates again."
        ]);
    }
    let mut line = js!["Not validated: ", since(d)];
    if !death_told && let Some(x) = &d.died {
        line.push_js(&js!["; the last daemon ", death(x)]);
        if d.starting_since.is_none() {
            line.push_js(&js!["; `", c, " start` starts one"])
        }
    }
    Ok(js![line, "; any change this call made has no result."])
}

const PREFIX: &str = "SQUEAL · ";

pub fn fit_uncovered(paths: &[J]) -> Option<J> {
    let first = paths.first()?;
    let it = if paths.len() == 1 { "it" } else { "them" };
    let line = |shown: &[J]| {
        let more = paths.len() - shown.len();
        let rest = if more == 0 {
            String::new()
        } else {
            format!(" and {more} more")
        };
        js![
            "No result for ",
            js::join(shown, ", "),
            rest,
            format!(": no test Squeal runs reads {it}. Run whatever tests {it} yourself.")
        ]
    };
    let cap = 1000 - PREFIX.encode_utf16().count();
    for i in (1..=paths.len().min(3)).rev() {
        let text = line(&paths[..i]);
        if text.len_utf16() <= cap {
            return Some(text);
        }
    }
    let room = cap - line(&[J::new()]).len_utf16() - 1;
    let end = first.len_utf16();
    Some(line(&[js!["…", first.slice(end - room, end)]]))
}

/// Inputs after the registration gap filter, closure/key recheck and path existence probe.
pub struct Coverage<'a> {
    pub enabled: bool,
    pub fresh_complete_listing: bool,
    pub changed_existing: &'a [J],
    pub already_told: &'a [J],
    /// None for any untrusted closure. Include each test file itself.
    pub closures: &'a [Option<&'a [J]>],
}

pub struct Warning {
    pub line: Option<J>,
    pub append_uncovered: Vec<J>,
}

/// A path that the uncovered-edit warning can name.
pub fn code(p: &J) -> bool {
    let path = p.to_string_lossy(); // ASCII suffix and directory tests only. Never render this copy.
    if path.split('/').any(|name| name == "dist") {
        return false;
    }
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    let script = ext.strip_prefix(['c', 'm']).unwrap_or(ext);
    ext == "py" || matches!(script, "ts" | "tsx" | "js" | "jsx")
}

pub fn warning(
    edited: bool,
    unavailable: Option<&Down>,
    death_told: bool,
    c: &J,
    coverage: &Coverage,
) -> Result<Warning, InvalidTime> {
    let mut out = Warning {
        line: None,
        append_uncovered: vec![],
    };
    if !edited {
        return Ok(out);
    }
    if let Some(d) = unavailable {
        out.line = Some(not_validated(d, c, death_told)?);
        return Ok(out);
    }
    if !coverage.enabled || !coverage.fresh_complete_listing || coverage.closures.is_empty() {
        return Ok(out);
    }
    let mut seen: std::collections::HashSet<_> = coverage.already_told.iter().collect();
    for closure in coverage.closures {
        let Some(paths) = closure else { return Ok(out) };
        seen.extend(paths.iter());
    }
    out.append_uncovered = coverage
        .changed_existing
        .iter()
        .filter(|p| code(p) && seen.insert(p))
        .cloned()
        .collect();
    out.line = fit_uncovered(&out.append_uncovered);
    Ok(out)
}

impl Warning {
    fn room(&self) -> usize {
        self.line.as_ref().map_or(MESSAGE_CAP, |line| {
            MESSAGE_CAP.saturating_sub(line.len_utf16() + 1)
        })
    }

    pub fn append(&self, delta: impl FnOnce(usize) -> Option<J>) -> Option<J> {
        match delta(self.room()) {
            None => self.line.as_ref().map(|line| js![PREFIX, line]),
            Some(text) => Some(self.join(text)),
        }
    }

    /// None means an expected delta was refused, not a standalone warning.
    pub fn append_spoken(&self, delta: impl FnOnce(usize) -> Option<J>) -> Option<J> {
        Some(self.join(delta(self.room())?))
    }

    fn join(&self, text: J) -> J {
        match &self.line {
            Some(line) => js![text, "\n", line],
            None => text,
        }
    }
}
