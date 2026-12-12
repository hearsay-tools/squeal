use super::*;

fn capped(text: &str, max: usize) -> JsString {
    cap(&text.into(), max)
}

#[test]
fn cap_counts_utf16_units() {
    assert_eq!(capped("abcdef", 6), "abcdef");
    assert_eq!(capped("abcdef", 5), "ab...");
    assert_eq!(capped("\u{1F600}\u{1F600}xy", 5), "\u{1F600}...");
    // A cut inside a surrogate pair keeps the lone high half, as JavaScript does.
    let cut = capped("x\u{1F600}yzw", 5);
    assert_eq!(
        cut.units().collect::<Vec<_>>(),
        [0x78, 0xD83D, 0x2E, 0x2E, 0x2E]
    );
    // `slice(0, -1)` below three.
    assert_eq!(capped("abcdef", 2), "abcde...");
}

/// Review wave 1 B3: an ordinary emoji across the 300-unit cap. TypeScript's
/// `describeFailure` and `storeFailureText` on Node 26.13 and 22.19 (`tsx`, the same
/// output): the summary ends with the lone high surrogate, and so do its JSON and its id.
#[test]
fn an_emoji_cut_by_the_cap_keeps_its_lone_half() {
    let error = CheckError {
        name: "Error".into(),
        message: format!("{}\u{1F600}abcd", "x".repeat(296)).into(),
        location: None,
        diff: None,
        code: None,
        causes: vec![],
        phase: None,
        recorder: None,
    };
    // The cap's outcome is the same under either Node's pattern.
    for vt in [VtPattern::Node22, VtPattern::Node24_21] {
        let described = describe_failure(
            &TempRoots::new(&["/tmp"]),
            vt,
            std::slice::from_ref(&error),
            None,
        );
        assert_eq!(described.summary.len_utf16(), 300);
        assert_eq!(
            squeal_json::quote_js(&described.summary),
            format!("\"{}\\ud83d...\"", "x".repeat(296))
        );
        let stored = failure_text(Some(&described.summary), &[]).unwrap();
        assert_eq!(
            stored.id,
            "bd55461bed3e6586328073cb1e18836b27c1206d9647ce89ff1432cac35f2c8d"
        );
    }
}

/// Review wave 1 B4: the colon form of a truecolour sequence. TypeScript's `describeFailure`
/// and `storeFailureText` with empty errors, under `tsx` on Node 22.19 and on Node 26.13.
#[test]
fn each_node_s_pattern_gives_that_node_s_failure() {
    let error = CheckError {
        name: "Error".into(),
        message: "A\u{1b}[38:2:1:2:3mB".into(),
        location: None,
        diff: None,
        code: None,
        causes: vec![],
        phase: None,
        recorder: None,
    };
    let cases = [
        (
            VtPattern::Node22,
            "Error: A:2:1:2:3mB @ ?",
            "A:2:1:2:3mB",
            "ef6bfa93f7783ef4035511a609c8b54b240cb0300761858eb8ea1f05552b6219",
        ),
        (
            VtPattern::Node24_21,
            "Error: AB @ ?",
            "AB",
            "d9b6946bcbace646e8258d306329889d7493e9e16b4f0d3fcf7adc84a366abfc",
        ),
    ];
    for (vt, fingerprint, summary, id) in cases {
        let described = describe_failure(
            &TempRoots::new(&["/tmp"]),
            vt,
            std::slice::from_ref(&error),
            None,
        );
        assert_eq!(described.fingerprint, fingerprint, "{vt:?}");
        assert_eq!(described.summary, summary, "{vt:?}");
        let stored = failure_text(Some(&described.summary), &[]).unwrap();
        assert_eq!(stored.id, id, "{vt:?}");
    }
}

#[test]
fn diff_lines_after_a_legend() {
    let diff = "- Expected\r\n+ Received\n\n  {\n-   \"a\":   1,\n+   \"a\": 2,\n  }";
    assert_eq!(
        diff_text(&diff.into(), VtPattern::Node24_21).unwrap(),
        "diff (- Expected, + Received): - \"a\": 1, | + \"a\": 2,"
    );
    assert_eq!(diff_text(&"  same\n".into(), VtPattern::Node22), None);
}

#[test]
fn a_lone_half_and_replacement_are_distinct_until_text_binding() {
    for unit in [0xd800, 0xfffd] {
        let message = JsString::from_utf16(vec![unit]);
        let raw = squeal_json::object! {"name" => "Error", "message" => &message};
        let error = CheckError::from(&raw);
        let result = describe_failure(
            &TempRoots::new(&["/tmp"]),
            VtPattern::Node24_21,
            &[error],
            None,
        );
        assert_eq!(result.summary, message);
        assert_eq!(result.fingerprint.units().nth(7), Some(unit));
    }
}

#[test]
fn astral_literals_cannot_alias_mapped_halves() {
    let roots = TempRoots::new(&["/\u{10000}", "/tmp"]);
    let raw = squeal_json::parse(
        r#"{"name":"Error","message":"/𐀀/x/\ud800 /\ud800/y/𐀀 \u001b[38:2:1:2:3mB"}"#,
    )
    .unwrap();
    let result = describe_runner_failure(&roots, &[raw], None);
    assert_eq!(
        squeal_json::quote_js(&result.fingerprint),
        r#""Error: <tmp>/\ud800 /\ud800/y/𐀀 B @ ?""#
    );
}
