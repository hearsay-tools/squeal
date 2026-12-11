// Throwaway probe: serde_json's number text for values JSON.stringify also prints (numbers.mjs).
use serde_json::{json, Value};

fn main() {
    let floats: [f64; 14] = [
        3.0, 0.0, -0.0, 0.1, 0.30000000000000004, 1e21, 1e20, 1e-7, 1.5e-6,
        9007199254740993.0, 1797000653556.0, 12.5, 2.0f64.powi(60), 5e-324,
    ];
    for f in floats {
        println!("{}", serde_json::to_string(&Value::from(f)).unwrap());
    }
    // Integers held as i64/u64, as rusqlite INTEGER columns read.
    println!("{}", serde_json::to_string(&json!(1797000653556i64)).unwrap());
    // Key order and pretty layout: JSON.stringify(v, null, 2).
    let v = json!({"schemaVersion": 1, "b": [], "a": {}, "s": "é\u{1}\u{2028}</", "n": null});
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
}
