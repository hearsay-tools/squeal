use super::{
    Plan,
    failures::failures,
    lists::{Block, parts, resolved, unknowns},
};
use squeal_json::JsString;
use squeal_text::{
    js,
    words::{cap, plural},
};

pub const MESSAGE_CAP: usize = 10_000;

/// Already admitted by the header, Stop and side-surface owners. Header includes any
/// hold/edit lines, tail has separate paragraphs (code, lint, standing reminder).
#[derive(Default)]
pub struct Context {
    pub header: Vec<JsString>,
    /// A complete non-test title when other news alone speaks. None means silent.
    pub other_title: Option<JsString>,
    /// Code and lint title words, in order, to append to a test title.
    pub side_words: Vec<JsString>,
    pub tail: Vec<JsString>,
    pub unread_failing: Unread,
}

/// Known failures of test files that the plan did not read.
#[derive(Clone, Copy, Default)]
pub struct Unread {
    pub files: usize,
    pub checks: usize,
}

fn title(plan: &Plan<'_>, context: &Context) -> Option<JsString> {
    if plan.entries.is_empty() {
        return context.other_title.clone();
    }
    let checks: Vec<_> = plan.entries.iter().map(|e| e.check).collect();
    let n = checks.len() as f64;
    let revision = plan.revision;
    let mut title = if plan.entries.iter().all(|e| e.baseline) {
        format!(
            "SQUEAL · Squeal's baseline run found {} ({}) at revision {revision}",
            plural(n, "failing check"),
            parts(&checks, true)
        )
    } else {
        format!(
            "SQUEAL · {} changed ({}) at revision {revision}",
            plural(n, "check"),
            parts(&checks, false)
        )
    }
    .into();
    if !context.side_words.is_empty() {
        title = js![title, "; ", js::join(&context.side_words, " and ")];
    }
    Some(title)
}

fn overflow(left: &[Block<'_>], cli: &JsString) -> JsString {
    let mut total = 0;
    let mut counts = vec![];
    for shown in ["FAIL", "PASS", "UNKNOWN", "RESOLVED"] {
        let checks: Vec<_> = left
            .iter()
            .filter(|b| b.shown == shown)
            .flat_map(|b| b.checks.iter().copied())
            .collect();
        if !checks.is_empty() {
            total += checks.len();
            counts.push(format!(
                "{} {shown}: {}",
                checks.len(),
                parts(&checks, shown == "FAIL")
            ));
        }
    }
    js![
        format!(
            "Not shown: {total} more changed checks ({}). `",
            counts.join("; ")
        ),
        cli,
        " status` lists every known failure."
    ]
}

/// `formatDelta`, preserving the uncut command and surface tail. This never changes the patch.
pub fn render(
    plan: &Plan<'_>,
    command: &JsString,
    max: usize,
    context: &Context,
) -> Option<JsString> {
    Some(report(plan, command, max, context)?.text)
}

/// For a spoken delivery only. Silence or an incomplete disclosure cannot pay a bundle.
pub fn render_complete(
    plan: &Plan<'_>,
    command: &JsString,
    max: usize,
    context: &Context,
) -> Option<JsString> {
    report(plan, command, max, context)?.complete()
}

fn report(plan: &Plan<'_>, command: &JsString, max: usize, context: &Context) -> Option<Rendered> {
    let mut out = title(plan, context)?;
    for line in &context.header {
        out.push_str("\n");
        out.push_js(line);
    }
    let mut pointed = false;
    let (mut blocks, mut tail) = failures(&plan.entries, plan.revision, command, &mut pointed);
    blocks.extend(unknowns(&plan.entries, command));
    for retired in [false, true] {
        blocks.extend(resolved(
            &plan.entries,
            (&plan.still_failing, context.unread_failing),
            plan.revision,
            retired,
            &mut pointed,
        ));
    }
    tail.extend_from_slice(&context.tail);
    let end = if tail.is_empty() {
        JsString::new()
    } else {
        js!["\n\n", js::join(&tail, "\n\n")]
    };
    Some(assemble(
        out,
        blocks.iter().map(|b| &b.text),
        |i| overflow(&blocks[i..], command),
        end,
        max,
    ))
}

pub(crate) struct Rendered {
    pub text: JsString,
    intact: bool,
}

impl Rendered {
    pub fn complete(self) -> Option<JsString> {
        self.intact.then_some(self.text)
    }
}

/// TS assemble for both delta and registration. Check the *uncut* disclosure,
/// not the length of cap's result. The tail is never cut, even on overflow.
pub(crate) fn assemble(
    mut out: JsString,
    blocks: impl ExactSizeIterator<Item = impl std::borrow::Borrow<JsString>>,
    overflow: impl FnOnce(usize) -> JsString,
    end: JsString,
    max: usize,
) -> Rendered {
    let room = max as f64 - end.len_utf16() as f64;
    let mut len = out.len_utf16();
    let count = blocks.len();
    for (i, block) in blocks.enumerate() {
        let block = block.borrow();
        let reserve = if i + 1 == count { 0. } else { 400. };
        len += 2 + block.len_utf16();
        out.push_str("\n\n");
        if len as f64 > room - reserve {
            out.push_js(&overflow(i));
            len = out.len_utf16();
            out = cap(&out, room);
            break;
        }
        out.push_js(block);
    }
    out.push_js(&end);
    Rendered {
        text: out,
        intact: len as f64 <= room,
    }
}
