use crate::Harness;
use squeal_json::JsString;
use squeal_text::js;

pub const MESSAGE_CAP: usize = 10_000;
pub const PRIMER_CAP: usize = 1_500;
pub const OPENING: &str = "Squeal runs this repository's ";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    Keep,
    Primer,
    Register {
        sweep: bool,
        at_start: bool,
        with_primer: bool,
    },
}

/// Call only after opening a usable store. A replay uses the *stored* primer bit instead.
pub fn at_start(
    harness: Harness,
    source: Option<&JsString>,
    main: bool,
    registered: bool,
) -> Start {
    let source = source.and_then(JsString::as_str);
    let kept = matches!(source, Some("compact" | "reload"));
    if main && kept && registered {
        return if harness.traits().registration_primer {
            Start::Primer
        } else {
            Start::Keep
        };
    }
    Start::Register {
        sweep: main && matches!(source, Some("startup" | "resume")),
        at_start: !kept,
        with_primer: owes_primer(harness, main && source == Some("resume"), false),
    }
}

pub fn owes_primer(harness: Harness, resumed: bool, unprimed_run: bool) -> bool {
    !resumed && (harness.traits().registration_primer || unprimed_run)
}

/// A non-default command is named only once, or not at all if it would break the cap.
pub fn primer(harness: Harness, command: &JsString) -> JsString {
    let render = |unnamed| {
        let cli = |sub: &str, first, capital| {
            if unnamed {
                return js!["`", sub, "`"];
            }
            if first || command == "squeal" {
                return js!["`", command, " ", sub, "`"];
            }
            js![if capital { "The" } else { "the" }, " CLI's `", sub, "`"]
        };
        let words = if harness.traits().skill {
            js![
                "Read the squeal skill before you run or judge tests: it says what to do instead of a hand run, and with a failure you did not cause. ",
                cli("checks", true, true),
                " lists this repository's checks and when each runs; ",
                cli("status", false, false),
                " gives the current results."
            ]
        } else {
            js![
                "Do not run the tests yourself to learn whether an edit broke something. A check that does not run after an edit: ",
                cli("run <check> --wait 60000", true, false),
                ". A failure you did not cause, from load or a stopped service: ",
                cli("retry <file> --reason load|environment", false, false),
                ", then claim from that result. Before you say you are done: ",
                cli("status --wait 60000", false, false),
                ". ",
                cli("checks", false, true),
                " lists this repository's checks and when each runs."
            ]
        };
        js![
            OPENING,
            "checks in the background and tells you with your next tool call when one changes; a pass is silent. ",
            words,
            if unnamed {
                " These are commands of the CLI SQUEAL messages name."
            } else {
                ""
            }
        ]
    };
    let text = render(false);
    if text.len_utf16() <= PRIMER_CAP {
        text
    } else {
        render(true)
    }
}

pub fn with_tail<E>(
    harness: Harness,
    command: &JsString,
    with_primer: bool,
    render: impl FnOnce(usize) -> Result<JsString, E>,
) -> Result<JsString, E> {
    if !with_primer {
        return render(MESSAGE_CAP);
    }
    let text = primer(harness, command);
    Ok(js![
        render(MESSAGE_CAP - text.len_utf16() - 2)?,
        "\n\n",
        text
    ])
}
