//! Throwaway probe: serde_json's text for values whose JavaScript
//! `JSON.stringify` text is known, one line each, for `compare.mjs`.
fn main() {
    let floats = [1.0f64, 0.1 + 0.2, 1e21, 1e-7, 123456789012345680000.0, -0.0, 2.5, 1.5e300];
    for f in floats {
        println!("{}", serde_json::to_string(&f).unwrap());
    }
    println!("{}", serde_json::to_string(&f64::NAN).unwrap());
    println!("{}", serde_json::to_string(&u64::MAX).unwrap());
    println!("{}", serde_json::to_string("\u{2028} </script> é \u{7f} \u{1f}").unwrap());
    let v: serde_json::Value = serde_json::from_str(r#"{"b":1,"a":2,"c":{"z":0,"y":1}}"#).unwrap();
    println!("{}", serde_json::to_string(&v).unwrap());
}
