//! The shared, deliberately narrow shell grammar, also used for package scripts.
use super::command::Scripts;

pub(super) fn split(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if let Some(w) = word.take() {
                    words.push(w)
                }
            }
            '\'' | '"' => {
                let part = word.get_or_insert_with(String::new);
                loop {
                    let q = chars.next()?;
                    if q == c {
                        break;
                    }
                    if c == '"' && "$`\\".contains(q) {
                        return None;
                    }
                    part.push(q);
                }
            }
            c if "|&;()<>$`\\#*?[]{}~!\n\r".contains(c) => return None,
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    if let Some((name, _)) = words.first()?.split_once('=')
        && !name.is_empty()
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some(words)
}

pub(super) fn script(name: &str, scripts: Scripts<'_>) -> Option<Vec<String>> {
    let pre = format!("pre{name}");
    let post = format!("post{name}");
    if scripts.iter().any(|(s, _)| *s == pre || *s == post) {
        return None;
    }
    split(scripts.iter().find(|(s, _)| *s == name)?.1)
}
