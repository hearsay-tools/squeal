//! Row 032-21: the detail views fail on a value outside their TypeScript type, with its path,
//! never default it: a wrong type, `null` where the type is not nullable, a missing required
//! field, a text outside an enum's domain or an unknown coverage cause.

use squeal_text::decode::Decoded;
use squeal_text::detail::block::DetailView;
use squeal_text::detail::checks::NotCurrentHeader;
use squeal_text::detail::code::CodeStatus;
use squeal_text::detail::config::IgnoredConfigRule;
use squeal_text::detail::full_suite::FullSuiteHeader;
use squeal_text::detail::imports::ImportStatus;
use squeal_text::detail::lint::LintStatus;
use squeal_text::detail::shared::SharedStatus;

fn parse(text: &str) -> squeal_json::Value {
    squeal_json::parse(text).unwrap()
}

/// `decode` fails on `json`, naming `path`.
fn fails<T: std::fmt::Debug>(
    decode: fn(&squeal_json::Value, &str) -> Decoded<T>,
    json: &str,
    path: &str,
) {
    let err = decode(&parse(json), "s").expect_err(json);
    assert!(
        err.0.starts_with(path),
        "{json}: {} does not name {path}",
        err.0
    );
}

const CODE: &str =
    r#""threshold":20,"over":1,"sinceRegistration":0,"pending":0,"files":1,"unknown":0"#;

#[test]
fn code_status_checks_its_enums_and_causes() {
    assert!(CodeStatus::decode(&parse(&format!(r#"{{{CODE},"since":null}}"#)), "s").is_ok());
    fails(
        CodeStatus::decode,
        &format!("{{{CODE}}}"),
        "s.since: missing",
    );
    fails(
        CodeStatus::decode,
        &format!(r#"{{{CODE},"since":"now"}}"#),
        "s.since",
    );
    fails(
        CodeStatus::decode,
        &format!(r#"{{{CODE},"since":null,"uncountable":null}}"#),
        "s.uncountable",
    );
    fails(
        CodeStatus::decode,
        &format!(r#"{{{CODE},"since":null,"withoutCoverage":["lint.enabled"]}}"#),
        "s.withoutCoverage[0]",
    );
    let coverage =
        r#""threshold":30,"crap":1,"uncovered":1,"waitingForRuns":0,"waitingForRecords":0"#;
    fails(
        CodeStatus::decode,
        &format!(r#"{{{CODE},"since":null,"coverage":{{{coverage},"unknown":{{"other":1}}}}}}"#),
        "s.coverage.unknown.other",
    );
    fails(
        CodeStatus::decode,
        &format!(
            r#"{{{CODE},"since":null,"coverage":{{{coverage},"unknown":{{"skipped":"1"}}}}}}"#
        ),
        "s.coverage.unknown.skipped",
    );
    fails(
        CodeStatus::decode,
        &format!(
            r#"{{{CODE},"since":null,"coverage":{{{coverage},"unknown":{{}},"checks":["lint"]}}}}"#
        ),
        "s.coverage.checks[0]",
    );
}

#[test]
fn headers_check_their_fields() {
    let counts = r#"{"current":1,"pending":0,"stale":0,"unknown":0}"#;
    fails(
        NotCurrentHeader::decode,
        &format!(r#"{{"revision":1,"counts":{counts},"remoteState":"awake"}}"#),
        "s.remoteState",
    );
    fails(
        NotCurrentHeader::decode,
        &format!(r#"{{"revision":1,"counts":{counts},"testFilesListed":null}}"#),
        "s.testFilesListed",
    );
    fails(
        NotCurrentHeader::decode,
        r#"{"revision":1,"counts":{"current":1}}"#,
        "s.counts.pending: missing",
    );
    fails(
        NotCurrentHeader::decode,
        &format!(r#"{{"revision":1,"counts":{counts},"daemon":{{"state":"up"}}}}"#),
        "s.daemon.state",
    );
    fails(
        FullSuiteHeader::decode,
        r#"{"revision":1,"fullSuite":{"atCurrentRevision":false,"lastCompletedRevision":null,"lane":{"lane":"all","revision":1}}}"#,
        "s.fullSuite.lane.lane",
    );
    fails(
        FullSuiteHeader::decode,
        r#"{"revision":1,"fullSuite":{"atCurrentRevision":false}}"#,
        "s.fullSuite.lastCompletedRevision: missing",
    );
}

#[test]
fn config_lint_and_shared_views_check_their_domains() {
    fails(
        IgnoredConfigRule::decode,
        r#"{"key":"a","by":"hook","version":"1"}"#,
        "s.by",
    );
    fails(
        IgnoredConfigRule::decode,
        r#"{"key":"a","by":"command","version":"1","cost":null}"#,
        "s.cost",
    );
    let lint =
        r#""failing":0,"sinceRegistration":0,"pending":0,"stale":0,"unknown":0,"reasons":[]"#;
    assert!(LintStatus::decode(&parse(&format!(r#"{{{lint},"since":"oldest"}}"#)), "s").is_ok());
    fails(
        LintStatus::decode,
        &format!(r#"{{{lint},"since":"always"}}"#),
        "s.since",
    );
    fails(
        LintStatus::decode,
        &format!(
            r#"{{{lint},"since":null,"linting":{{"done":1,"total":2,"cpuWait":{{"since":1,"busy":null,"limit":2,"cause":"disk"}}}}}}"#
        ),
        "s.linting.cpuWait.cause",
    );
    fails(
        SharedStatus::decode,
        r#"{"ref":"x","node":{"needed":"a","daemon":"b","pin":{"state":"latest"},"testFiles":1,"imports":1}}"#,
        "s.node.pin.state",
    );
    fails(SharedStatus::decode, r#"{"node":null}"#, "s.ref: missing");
    fails(
        ImportStatus::decode,
        r#"{"source":"ci"}"#,
        "s.currentResults: missing",
    );
}

#[test]
fn the_detail_view_checks_the_closure_method_and_notes() {
    let base = r#""revision":1,"head":null,"dirty":null,"worktreeRoot":"/w","daemon":{"state":"down","since":null},"inherited":{"count":0,"sources":[]},"breakdown":{"testFilesWithoutChecks":0},"testFilesWithoutChecks":{"pending":0,"unknown":0},"storeSchemaVersion":1,"notes":[]"#;
    let method = r#""closureMethod":"static imports plus declared inputs""#;
    assert!(
        DetailView::decode(
            &parse(&format!(r#"{{{base},{method},"daemonNotes":[]}}"#)),
            "s"
        )
        .is_ok()
    );
    fails(
        DetailView::decode,
        &format!(r#"{{{base},"closureMethod":"coverage","daemonNotes":[]}}"#),
        "s.closureMethod",
    );
    fails(
        DetailView::decode,
        &format!(r#"{{{base},{method},"daemonNotes":[{{"at":1,"text":"x"}}]}}"#),
        "s.daemonNotes[0].revision: missing",
    );
    fails(
        DetailView::decode,
        &format!(
            r#"{{{base},{method},"daemonNotes":[{{"at":1,"revision":null,"text":"x","stopped":{{"what":"w","commands":[1]}}}}]}}"#
        ),
        "s.daemonNotes[0].stopped.commands[0]",
    );
}
