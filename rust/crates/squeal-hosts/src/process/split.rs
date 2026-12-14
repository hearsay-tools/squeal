//! Path argument bounds shared by process runners (018-111).
pub const COMMAND_LINE_PATH_BYTES: usize = 16_384;

pub fn command_line_bytes(arg: &str) -> usize {
    arg.len() + 1
}

/// Count the formatted arguments, not the underlying paths. Like `splitTier`,
/// an `alone` item goes straight to the output, leaving the open batch intact.
pub fn split_batches<T, A: AsRef<str>>(
    items: impl IntoIterator<Item = T>,
    batch_size: usize,
    is_alone: impl Fn(&T) -> bool,
    format_arg: impl Fn(&T) -> A,
) -> Vec<Vec<T>> {
    let mut batches = Vec::new();
    let mut open = Vec::new();
    let mut bytes = 0;
    for item in items {
        if is_alone(&item) {
            batches.push(vec![item]);
            continue;
        }
        let cost = command_line_bytes(format_arg(&item).as_ref());
        if !open.is_empty() && bytes + cost > COMMAND_LINE_PATH_BYTES {
            batches.push(std::mem::take(&mut open));
            bytes = 0;
        }
        bytes += cost;
        open.push(item);
        if open.len() >= batch_size.max(1) {
            batches.push(std::mem::take(&mut open));
            bytes = 0;
        }
    }
    if !open.is_empty() {
        batches.push(open);
    }
    batches
}
