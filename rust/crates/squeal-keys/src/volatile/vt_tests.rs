use super::*;

// The unsplit replace_all from before the OSC optimization, on bounded inputs only.
fn compare(text: &JsString) {
    // Exercise the long-input path even for a short fragment.
    let mut padded = JsString::from("x".repeat(129));
    padded.push_js(text);
    for (vt, original) in [
        (VtPattern::Node22, &VT_NODE_22),
        (VtPattern::Node24_21, &VT_NODE_24_21),
    ] {
        let expected = restore(
            original
                .replace_all(&pattern_text(&padded), "")
                .into_owned(),
        );
        assert_eq!(strip_vt_control(&padded, vt), expected, "{vt:?}: {text:?}");
    }
}

#[test]
fn mixed_controls_match_the_unsplit_patterns() {
    for end in ["\x07", "\x1b\\", "\u{9c}"] {
        for prefix in [
            "",
            "\x1b]",
            "\x1b]a\n\x1b]0;title",
            "\x1b[31m🦀",
            "\x1b\x1b",
        ] {
            for tail in [
                "",
                "\x1b]",
                "\x1b]0;title\x1b]8;;url",
                "\x1b]!?\u{9b}38:1m",
                "\x1b]a\x07x\x1b]",
            ] {
                compare(&format!("{prefix}{end}{tail}").into());
            }
        }
    }
    // A lone high surrogate and a lone low one can meet across a stripped OSC.
    compare(&JsString::from_utf16(vec![
        0xd800, 27, 93, 0xdfff, 0x9c, 0xdc00, 27, 93, 0xdfff,
    ]));
}

#[test]
fn random_utf16_with_malformed_sequences_matches_the_unsplit_patterns() {
    let fragments = [
        "\x1b]", "\x1b]0;", "\x1b", "\x1b\\", "\x07", "\u{9c}", "\u{9b}", "\x1b[", "[?#", "]", "m",
        "12345", ";;:2", "\r\n", "\0", "🍋", " ",
    ];
    let mut seed = 42u32;
    for _ in 0..2048 {
        let mut units = Vec::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if seed.is_multiple_of(5) {
                units.push((seed >> 16) as u16);
            } else {
                units.extend(fragments[seed as usize % fragments.len()].encode_utf16());
            }
        }
        compare(&JsString::from_utf16(units));
    }
}

#[test]
fn a_long_unterminated_tail_keeps_all_fallback_text() {
    let input = format!(
        "a\x1b]title\x07b{}\x1b[31mend",
        "\x1b]0;title".repeat(14563)
    );
    let expected = format!("ab{}end", "itle".repeat(14563));
    assert_eq!(
        strip_vt_control(&input.into(), VtPattern::Node24_21),
        expected.as_str()
    );
}
