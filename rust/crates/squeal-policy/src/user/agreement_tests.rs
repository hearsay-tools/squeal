//! The cursor takes a scalar or name `squeal_json::parse` reads from text V8's scanner accepted
//! (`crate::v8_json`). These pin that the two accept the same scalars and names, exhaustively
//! for short numbers and escapes, and that a disagreement refuses the file rather than guess.

use std::cell::Cell;

use super::cursor::Cursor;
use super::read::disagreement;
use crate::v8_json::parse_error;

fn scanner_accepts(text: &str) -> bool {
    parse_error(&text.encode_utf16().collect::<Vec<_>>()).is_none()
}

fn agree(text: &str) {
    assert_eq!(
        scanner_accepts(text),
        squeal_json::parse(text).is_ok(),
        "the readers disagree on {text:?}"
    );
}

#[test]
fn every_short_number_spelling_is_judged_alike() {
    let alphabet: Vec<char> = "-+0123456789.eE".chars().collect();
    let mut spellings = vec![String::new()];
    for _ in 0..5 {
        let longer: Vec<String> = spellings
            .iter()
            .flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}")))
            .collect();
        for text in &longer {
            agree(text);
        }
        spellings = longer;
    }
    for text in [
        "1e400",
        "-1e400",
        "9007199254740993",
        "1E+2",
        "0.0000001",
        "-0",
    ] {
        agree(text);
    }
}

#[test]
fn every_escape_and_control_character_is_judged_alike() {
    for unit in 0u32..0x800 {
        let Some(c) = char::from_u32(unit) else {
            continue;
        };
        agree(&format!("\"\\{c}\""));
        agree(&format!("\"{c}\""));
        agree(&format!("{{\"\\{c}\":0}}"));
    }
    for hex in [
        "0041", "d800", "DFFF", "00zz", "12", "", "+123", "0x12", "ﬀ00",
    ] {
        agree(&format!("\"\\u{hex}\""));
    }
    for text in [
        "true",
        "tru",
        "false",
        "null",
        "nul",
        "\"\u{2028}\"",
        "\"\u{feff}\"",
    ] {
        agree(text);
    }
}

#[test]
fn a_disagreement_is_recorded_and_refuses_the_file() {
    // Text the scanner never passes on, to reach the record: a leading zero.
    let odd = Cell::new(None);
    let cursor = Cursor::new("{\"a\":01}", &odd);
    assert_eq!(cursor.scalar(5), squeal_json::Value::Null);
    assert_eq!(odd.get(), Some(5));
    let error = disagreement(std::path::Path::new("/x/config.json"), 5);
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(
        error.to_string(),
        "personal settings file /x/config.json could not be read consistently (byte 5); Squeal \
         will not guess host limits without it, so work that needs them is refused. Report it as \
         a Squeal defect, or remove the file to use the defaults."
    );
}
