use super::*;

#[test]
fn owned_success_moves_the_payload_allocation() {
    let payload = vec![Value::from("large success"); 128];
    let original = payload.as_ptr();
    let raw = object! {"id" => 7, "r" => Value::Array(payload)};
    let Message::Reply {
        id,
        result: Ok(Value::Array(payload)),
    } = Message::decode_owned(raw).unwrap()
    else {
        panic!("expected array success")
    };
    assert_eq!(id, 7);
    assert_eq!(payload.as_ptr(), original);
}

#[test]
fn owned_and_borrowed_decoders_agree_on_envelopes_and_errors() {
    for json in [
        "null",
        "[]",
        "{}",
        r#"{"id":1}"#,
        r#"{"id":1,"r":null}"#,
        r#"{"r":null}"#,
        r#"{"id":"1","r":null}"#,
        r#"{"id":1.5,"r":null}"#,
        r#"{"id":1,"r":null,"e":null}"#,
        r#"{"id":1,"r":{},"m":null}"#,
        r#"{"id":1,"r":{},"ev":"alive","run":2}"#,
        r#"{"id":1,"e":{"message":"x","ends":false}}"#,
        r#"{"id":1,"e":{"message":"\ud800","ends":true}}"#,
        r#"{"id":1,"e":{"message":42}}"#,
        r#"{"id":1,"e":null}"#,
        r#"{"id":1,"r":"old","r":[null,"\ud800",{"10":1,"2":2,"z":3,"a":4}]}"#,
        r#"{"id":1,"r":null,"\ud800":0,"r\ud800":1}"#,
        r#"{"id":1,"m":"close","a":[]}"#,
        r#"{"m":"forced","a":[1]}"#,
        r#"{"ev":"note","text":"\udfff"}"#,
    ] {
        let raw = squeal_json::parse(json).unwrap();
        let borrowed = Message::decode(&raw);
        assert_eq!(Message::decode_owned(raw), borrowed, "{json}");
    }
}
