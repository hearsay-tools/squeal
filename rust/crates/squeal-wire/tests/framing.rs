use squeal_json::{Value, array};
use squeal_wire::{Event, LineReader, MARKER, MAX_DEPTH, Message, WireError, encode_line};

fn frame(json: &str) -> String {
    format!("{MARKER}{json}\n")
}

#[test]
fn ignores_noise_and_joins_split_markers_and_utf8_including_after_stray_bytes() {
    let mut bytes = b"vite: optimizing\n\xffprogress".to_vec();
    bytes.extend(frame(r#"{"id":1,"r":"é🐷"}"#).as_bytes());
    let note = r#"{"ev":"note","text":"hello"}"#;
    bytes.extend(format!("\nplain text\nstray {MARKER}{note}\r\n{MARKER}{{\"id\":2").as_bytes());
    for size in 1..=bytes.len() {
        let mut reader = LineReader::default();
        let mut messages = vec![];
        for chunk in bytes.chunks(size) {
            messages.extend(reader.push(chunk).unwrap());
        }
        assert_eq!(
            messages,
            [
                Message::Reply {
                    id: 1,
                    result: Ok("é🐷".into())
                },
                Message::Event(Event::Note {
                    text: "hello".into(),
                    topic: None
                }),
            ],
            "chunk size {size}"
        );
        assert_eq!(
            reader.push(b",\"r\":null}\n").unwrap(),
            [Message::Reply {
                id: 2,
                result: Ok(Value::Null)
            }]
        );
    }
}

#[test]
fn sixteen_mib_in_four_kib_fragments() {
    let text = "x".repeat(16 * 1024 * 1024);
    let line = format!("{MARKER}{{\"ev\":\"note\",\"text\":\"{text}\"}}\n");
    let mut reader = LineReader::default();
    let mut messages = vec![];
    for chunk in line.as_bytes().chunks(4096) {
        messages.extend(reader.push(chunk).unwrap());
    }
    let [
        Message::Event(Event::Note {
            text: got,
            topic: None,
        }),
    ] = messages.as_slice()
    else {
        panic!("expected one note")
    };
    assert!(got.as_str() == Some(text.as_str()));
}

#[test]
fn rejects_malformed_marked_frames_and_ambiguous_envelopes() {
    for json in [
        "",
        "{",
        "{}",
        "[]",
        r#"{"id":1}"#,
        r#"{"id":"1","r":null}"#,
        r#"{"id":1,"r":null,"e":{"message":"x"}}"#,
        r#"{"id":1,"e":{"message":42}}"#,
        r#"{"id":1,"e":{"message":"x","ends":false}}"#,
        r#"{"id":1,"m":"future","a":[]}"#,
        r#"{"id":1,"m":"start","a":[{}]}"#,
        r#"{"id":1,"m":"close","a":{}}"#,
        r#"{"m":"forced","a":[]}"#,
        r#"{"m":"policy","a":[null]}"#,
        r#"{"ev":"alive","id":1,"run":2}"#,
        r#"{"ev":"note","text":null}"#,
        r#"{"ev":"future"}"#,
        r#"{"ev":"values","values":{"omittedTestFiles":1}}"#,
    ] {
        assert!(
            LineReader::default().push(frame(json).as_bytes()).is_err(),
            "accepted {json}"
        );
    }
    let bad = [MARKER.as_bytes(), b"\xff\n"].concat();
    assert!(matches!(
        LineReader::default().push(&bad),
        Err(WireError::Utf8(_))
    ));
    let double = format!("{MARKER}not json {}", frame(r#"{"id":2,"r":true}"#));
    assert!(matches!(
        LineReader::default().push(double.as_bytes()),
        Err(WireError::Json(_))
    ));
}

#[test]
fn depth_limit_counts_containers_not_brackets_in_strings() {
    let open = "{\"x\":".repeat(MAX_DEPTH - 1);
    let close = "}".repeat(MAX_DEPTH - 1);
    let quoted = r#"\"\\[]{}"#.repeat(500);
    let json = format!("{{\"id\":1,\"r\":{open}\"{quoted}\"{close}}}");
    let mut reader = LineReader::default();
    let messages = reader.push(frame(&json).as_bytes()).unwrap();
    assert_eq!(
        encode_line(messages.into_iter().next().unwrap()).unwrap(),
        frame(&json)
    );
    let excessive = format!("{{\"id\":1,\"r\":{open}[]{close}}}");
    assert_eq!(
        reader.push(frame(&excessive).as_bytes()),
        Err(WireError::Depth)
    );
    let nested = (0..MAX_DEPTH).fold(Value::Null, |v, _| array![v]);
    assert_eq!(
        encode_line(Message::Reply {
            id: 1,
            result: Ok(nested)
        }),
        Err(WireError::Depth)
    );
}

#[test]
fn rejects_extreme_incoming_nesting_before_recursive_parse_or_drop() {
    for (open, close) in [("[", "]"), ("{\"x\":", "}")] {
        let json = format!(
            "{{\"id\":1,\"r\":{}0{}}}",
            open.repeat(100_000),
            close.repeat(100_000)
        );
        assert_eq!(
            LineReader::default().push(frame(&json).as_bytes()),
            Err(WireError::Depth)
        );
    }
}
