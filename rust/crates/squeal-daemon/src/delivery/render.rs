use super::*;
use crate::stop_text;
use squeal_engine::outcomes::Outcome;
use squeal_hooks::header::{self, Headline};
use squeal_text::{js, words::plural};

// Only for uncapped lines. Assembled reports must check the uncut disclosure in H.
fn bounded(text: J) -> Result<J> {
    if text.len_utf16() > news::MESSAGE_CAP {
        return Err(Error::InvalidQuery);
    }
    Ok(text)
}

/// The Stop fallback, without a registration primer or a change announcement.
pub fn status(s: &Status, display: &Display<'_>) -> Result<J> {
    header::Registration {
        header: &s.header,
        known: &s.known,
        more: header::More::default(),
        worktree: &J::new(),
        now: 0.,
        code: None,
        lint: None,
        ignored_config: &[],
    }
    .status(display)
    .map_err(invalid)
}

fn label(s: &Status) -> Option<J> {
    let line = &s.raw["commitLine"];
    if let Some((id, _)) = line["text"]
        .as_str()
        .and_then(|v| v.strip_prefix("Commit "))
        .and_then(|v| v.split_once(':'))
        && !id.is_empty()
        && !id.contains(char::is_whitespace)
    {
        return Some(id.into());
    }
    Some(line["commit"].as_js_str()?.slice(0, 7))
}

pub(super) fn delta(
    req: &Request<'_>,
    (s, d, scope, rest): (&Status, &Delivery, &Scope, &test_news::Rest),
    plan: &news::Plan<'_>,
    code: surfaces::Code,
    lint: surfaces::Lint,
    warning: Option<Warning>,
    recorded: Option<&Recorded>,
) -> Result<Option<J>> {
    if !d.speaks {
        return warning
            .and_then(|w| w.append(|_| None))
            .map(bounded)
            .transpose();
    }
    let stop = req.event == Event::Stop;
    let tests = !plan.entries.is_empty();
    let cmd = req.display.command;
    let mut ctx = news::Context {
        unread_failing: rest.failing,
        ..Default::default()
    };
    ctx.side_words.extend(code.title.map(J::from));
    if lint.changes > 0 {
        ctx.side_words
            .push(plural(lint.changes as f64, "lint change").into());
    }
    let mut notes = code.side_notes;
    notes.extend(lint.side_notes);
    // With test entries news owns the first line (including the side counts).
    // Reserve it with an empty title so the first hold stays a header line.
    let title = J::new();
    let side = (!tests && !ctx.side_words.is_empty()).then(|| js::join(&ctx.side_words, " and "));
    // Change the display only, not the status used to plan or guard delivery.
    let history = recorded
        .map(|_| stop_text::recorded_header(s))
        .transpose()?;
    let head = history
        .as_ref()
        .unwrap_or(&s.header)
        .context(
            req.display,
            d.news(),
            stop,
            &d.changes,
            Headline {
                tests: tests.then_some(&title),
                side: side.as_ref(),
                side_notes: &notes,
                commit_label: label(s).as_ref(),
            },
            d.notice.as_ref(),
        )
        .map_err(invalid)?;
    if tests {
        let sure = |proven: &std::collections::HashSet<_>| {
            let mut files = plan.entries.iter().map(|e| scope::file(e.check));
            rest.files.is_empty() && files.all(|f| f.is_ok_and(|f| proven.contains(&f)))
        };
        let sure = matches!(scope, Scope::Failures(proven) if sure(proven));
        if scope.unconfirmed() && !sure {
            ctx.header.push(js![
                "Recorded at revision ",
                s.header.revision(),
                "; workspace not confirmed."
            ]);
        }
        if !rest.files.is_empty() {
            let (broken, fixed) = (rest.count(Outcome::Fail), rest.count(Outcome::Pass));
            let mut says = js![
                "Not read for this message: ",
                plural(rest.files.len() as f64, "more test file"),
                " with recorded changes"
            ];
            for (n, now) in [(broken, " failing"), (fixed, " passing again")] {
                if n > 0 {
                    says = js![says, ", ", plural(n as f64, "more check"), now];
                }
            }
            if broken > 0 {
                says = js![says, ". `", cmd, " status` names each failing check"];
            }
            ctx.header.push(js![says, "."]);
        }
        if !head.is_empty() {
            ctx.header.push(head.slice(1, head.len_utf16()));
        }
    } else {
        ctx.other_title = Some(head);
    }
    if !code.lines.is_empty() {
        ctx.tail.push(code.lines.join("\n").into());
    }
    if !lint.lines.is_empty() {
        ctx.tail.push(js::join(&lint.lines, "\n"));
    }
    if tests {
        ctx.tail.extend(code.standing.map(J::from));
    } else if !stop && !ctx.tail.is_empty() {
        let n = s
            .known
            .iter()
            .filter(|f| f.validity == news::Validity::Current)
            .count();
        if n > 0 {
            ctx.tail.push(js![
                "Tests: ",
                plural(n as f64, "known failure"),
                "; ",
                cmd,
                " status lists them."
            ]);
        }
    }
    // Stop uses TS formatDelta: render returns the same complete body when
    // it fits and the 10k preview otherwise. Only the shell cuts the joined
    // decision. Ordinary delivery still requires an intact disclosure.
    let render = |max| news::render_complete(plan, cmd, max, &ctx);
    let mut text = match warning {
        Some(w) => w.append_spoken(render),
        None if stop => news::render(plan, cmd, news::MESSAGE_CAP, &ctx),
        None => render(news::MESSAGE_CAP),
    }
    .ok_or(Error::InvalidQuery)?;
    // stop.ts adds this *after* formatDelta. The wrapped reply still has its
    // own wire and host limits, not another formatDelta budget.
    if stop {
        let lines = match recorded {
            Some(r) => stop_text::recorded_lines(r, s, req.display)?,
            None => header::known_lines(&s.header, &s.known, cmd, true).map_err(invalid)?,
        };
        text = js![text, "\n", js::join(&lines, "\n")];
    }
    Ok(Some(text))
}
