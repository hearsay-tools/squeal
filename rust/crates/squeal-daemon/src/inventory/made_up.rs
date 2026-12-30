//! 032-1220. Runs on other machines left the random names of their own temporary
//! folders in the shared inputs, hundreds of thousands in one store. No later run
//! asks for one of them again, and every listing of every worktree reads them.
//! `keying/forget.rs` forgets only what a worktree's own runs asked for, so what
//! is from elsewhere stays. Here a file with many of them loses them all, once.
//! The mark is as there: a folder below the test file, which can never be there.
//! It takes all results of before with it, so whatever a run needs of the names
//! it learns again. That holds too for a name that only looks random.
use super::{
    Delta,
    sets::{array, invalid, marker, text},
};
use squeal_json::{Value, object};
use std::{collections::HashSet, io};

/// As many as `keying/forget.rs` lets a file hold.
const HELD: usize = 256;
const MARK: &str = "/made-up:";

/// Is there a value of `randomUUID` in it, version 4?
fn random(name: &str) -> bool {
    let digit = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    name.as_bytes().windows(36).any(|part| {
        part.iter().enumerate().all(|(at, &b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
            _ => digit(b),
        })
    })
}

/// What to forget of these shared inputs. `once` tells the mark from those of
/// other stores, whose results can come here too.
pub(crate) fn forgets(observed: Option<&Value>, once: &str) -> io::Result<Option<Delta>> {
    let id = squeal_keys::digest::sha1_hex(&[once.as_bytes()]);
    let mut rows = vec![];
    for row in observed.map_or(Ok(&[][..]), |v| array(&v["observed"]))? {
        let list = |field: &str| -> io::Result<Vec<&str>> {
            array(&row[field])?.iter().map(text).collect()
        };
        let (paths, folders) = (list("paths")?, list("directories")?);
        if paths.len() + folders.len() <= HELD {
            continue;
        }
        let test = text(&row["testFile"]["path"])?;
        let marked = |d: &&str| d.strip_prefix(test).is_some_and(|d| d.starts_with(MARK));
        if folders.iter().any(marked) {
            continue;
        }
        // The other sets of the file name these as well, and must not have more.
        let mut kept = HashSet::new();
        for field in ["recursive", "direct", "modules"] {
            kept.extend(list(field)?);
        }
        let gone = |p: &&str| random(p) && !kept.contains(p);
        let files = paths.into_iter().filter(gone).map(str::to_owned);
        let folders = folders.into_iter().filter(gone).map(marker);
        let names: Vec<_> = files.chain(folders).collect();
        if names.len() > HELD {
            let mark = format!("{test}{MARK}{}", id.get(..16).ok_or_else(invalid)?);
            rows.push(object! {
                "testFile" => row["testFile"].clone(),
                "directories" => vec![mark.clone()],
                "forgotten" => object! {"mark" => mark, "paths" => names}
            });
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    Delta::new(Some(&object! {"observed" => rows}), Vec::new()).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_value_of_random_uuid_is_random() {
        for name in [
            "fix/.tmp/s-0b1f9a52-6a0c-4d53-9c1e-2f3f5a7d8e90/x",
            "0b1f9a52-6a0c-4d53-9c1e-2f3f5a7d8e90",
        ] {
            assert!(random(name), "{name}");
        }
        for name in [
            "",
            "src/a.ts",
            "0b1f9a52-6a0c-1d53-9c1e-2f3f5a7d8e90",
            "0b1f9a52-6a0c-4d53-1c1e-2f3f5a7d8e90",
            "0B1F9A52-6A0C-4D53-9C1E-2F3F5A7D8E90",
            "0b1f9a52-6a0c-4d53-9c1e-2f3f5a7d8e9",
        ] {
            assert!(!random(name), "{name}");
        }
    }
}
