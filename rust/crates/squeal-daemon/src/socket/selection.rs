//! Run admission, independent of the encoded frame size and transport deadline.
use squeal_store::repos::TestFileRef;
use std::ops::RangeInclusive;

pub(super) const FILE_COUNT: RangeInclusive<usize> = 1..=1024;
const MAX_NAME_BYTES: usize = 256 * 1024;
const MAX_PROMOTE_MS: u32 = 120_000;

pub(crate) fn valid(files: &[TestFileRef], promote_ms: u32) -> bool {
    if !FILE_COUNT.contains(&files.len()) || !(1..=MAX_PROMOTE_MS).contains(&promote_ms) {
        return false;
    }
    let mut remaining = MAX_NAME_BYTES;
    for file in files {
        let bytes = file.project.len() + file.path.len();
        if bytes > remaining
            || file.project.contains('\0')
            || file.path.contains('\0')
            || file.path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return false;
        }
        remaining -= bytes;
    }
    true
}
