//! Words the sections share (`src/core/text.ts`).

/// `plural`: `1 test`, `2 tests`.
pub fn plural(count: i64, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}
