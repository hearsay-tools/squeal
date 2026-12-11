//! The encoded columns of spec 032 D5 and how each decodes (`test/contracts/store/row-dump.ts`).

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
use squeal_json::Value;

use crate::{StoreKind, Stored};

/// How an encoded column decodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// JSON text.
    Json,
    /// JSON text when it parses to an object or an array (a `meta` value, whose families
    /// differ); any other value has no decoded form.
    JsonIfObject,
    /// Raw deflate (no zlib header) of JSON text. A coverage piece ends byte-aligned on a sync
    /// flush, not with a final block.
    DeflateJson,
}

/// Every encoded column, as `ENCODED` in `test/contracts/store/row-dump.ts` lists it.
pub const ENCODED: &[(StoreKind, &str, &str, Encoding)] = &[
    (
        StoreKind::Main,
        "test_files",
        "closure_paths",
        Encoding::Json,
    ),
    (StoreKind::Main, "meta", "value", Encoding::JsonIfObject),
    (StoreKind::Main, "revisions", "changes", Encoding::Json),
    (StoreKind::Main, "runs", "test_files", Encoding::Json),
    (StoreKind::Main, "checkpoints", "test_files", Encoding::Json),
    (StoreKind::Main, "failure_texts", "errors", Encoding::Json),
    (
        StoreKind::Main,
        "environments",
        "descriptor",
        Encoding::Json,
    ),
    (
        StoreKind::Main,
        "environment_walks",
        "files",
        Encoding::Json,
    ),
    (
        StoreKind::Main,
        "environment_walks",
        "roots",
        Encoding::Json,
    ),
    (
        StoreKind::Main,
        "environment_walks",
        "imports",
        Encoding::DeflateJson,
    ),
    (
        StoreKind::Main,
        "test_file_imports",
        "imports",
        Encoding::DeflateJson,
    ),
    (
        StoreKind::Main,
        "test_file_closure_paths",
        "paths",
        Encoding::DeflateJson,
    ),
    (
        StoreKind::Main,
        "test_file_list_package_views",
        "packages",
        Encoding::Json,
    ),
    (
        StoreKind::Main,
        "request_covered_files",
        "files",
        Encoding::Json,
    ),
    (StoreKind::Code, "meta", "value", Encoding::JsonIfObject),
    (StoreKind::Code, "counts", "functions", Encoding::Json),
    (StoreKind::Code, "counts", "errors", Encoding::Json),
    (StoreKind::Code, "coverage", "record", Encoding::DeflateJson),
    (
        StoreKind::Code,
        "coverage_parts",
        "part",
        Encoding::DeflateJson,
    ),
    (StoreKind::Lint, "meta", "value", Encoding::JsonIfObject),
    (StoreKind::Lint, "results", "findings", Encoding::Json),
    (StoreKind::Lint, "transitions", "added", Encoding::Json),
    (StoreKind::Lint, "transitions", "removed", Encoding::Json),
];

/// The encoding of `table.column` in `kind`, `None` for a plain column.
pub fn encoding_of(kind: StoreKind, table: &str, column: &str) -> Option<Encoding> {
    ENCODED
        .iter()
        .find(|(k, t, c, _)| *k == kind && *t == table && *c == column)
        .map(|(_, _, _, encoding)| *encoding)
}

/// The decoded form of `value` stored with `encoding`: `Ok(None)` for a NULL and for a
/// [`Encoding::JsonIfObject`] value that is no object or array. `Err` says why it failed.
pub fn decode(value: &Stored, encoding: Encoding) -> Result<Option<Value>, String> {
    match (value, encoding) {
        (Stored::Null, _) => Ok(None),
        (Stored::Blob(bytes), Encoding::DeflateJson) => {
            let inflated = inflate_raw(bytes)?;
            parse(&String::from_utf8_lossy(&inflated)).map(Some)
        }
        (_, Encoding::DeflateJson) => Err("expected a blob".to_owned()),
        (Stored::Text(text), Encoding::Json) => parse(text).map(Some),
        (Stored::Text(text), Encoding::JsonIfObject) => Ok(object_or_array(text)),
        (_, _) => Err("expected text".to_owned()),
    }
}

/// `text` parsed when it is a JSON object or array; `None` for any other text.
pub fn object_or_array(text: &str) -> Option<Value> {
    squeal_json::parse(text)
        .ok()
        .filter(|value| matches!(value, Value::Object(_) | Value::Array(_)))
}

fn parse(text: &str) -> Result<Value, String> {
    squeal_json::parse(text).map_err(|error| error.to_string())
}

/// Inflates raw deflate as Node's `inflateRawSync(bytes, { finishFlush: Z_SYNC_FLUSH })` does:
/// a stream may end after a sync flush, with no final block, once every input byte is read.
pub fn inflate_raw(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut decompressor = DecompressorOxide::new();
    let mut out = vec![0; bytes.len().saturating_mul(4).max(64)];
    let (mut read, mut written) = (0, 0);
    loop {
        let (status, consumed, produced) =
            decompress(&mut decompressor, &bytes[read..], &mut out, written, flags);
        read += consumed;
        written += produced;
        match status {
            TINFLStatus::Done => break,
            TINFLStatus::HasMoreOutput => out.resize(out.len() * 2, 0),
            // The input ended between blocks: the sync-flushed end of a stream.
            TINFLStatus::FailedCannotMakeProgress | TINFLStatus::NeedsMoreInput
                if read == bytes.len() =>
            {
                break;
            }
            status => return Err(format!("raw deflate does not inflate: {status:?}")),
        }
    }
    out.truncate(written);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{Encoding, decode, inflate_raw};
    use crate::Stored;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn inflates_a_stream_with_no_final_block() {
        // `environment_walks.imports` in rows.jsonl: [["vitest.config.ts",[],[]]], sync-flushed.
        let bytes = hex("8b8e562acb2c492d2ed14bcecf4bcb4cd72b2956d2898ed5898e8d8d0500");
        let inflated = inflate_raw(&bytes).unwrap();
        assert_eq!(
            String::from_utf8(inflated).unwrap(),
            r#"[["vitest.config.ts",[],[]]]"#
        );
    }

    #[test]
    fn refuses_bytes_that_are_no_deflate() {
        assert!(inflate_raw(&[0xff, 0xff, 0xff]).is_err());
        let text = Stored::Text("[]".to_owned());
        assert!(decode(&text, Encoding::DeflateJson).is_err());
    }

    #[test]
    fn decodes_an_error_message_with_a_lone_surrogate() {
        // Review wave 1 B2: `storeFailureText(conn, null, [error])` for `new Error("\ud800")`'s
        // fields, the `errors` text it stored (Node 26.13 and 22.19, both the same bytes).
        let stored =
            r#"[{"name":"Error","message":"\ud800","stack":null,"location":null,"diff":null}]"#;
        let value = decode(&Stored::Text(stored.to_owned()), Encoding::Json)
            .unwrap()
            .unwrap();
        let message = value[0]["message"].as_js_str().unwrap();
        assert_eq!(message.units().collect::<Vec<_>>(), [0xD800]);
        assert_eq!(squeal_json::to_string(&value), stored);
    }

    #[test]
    fn decodes_meta_values_only_when_they_are_objects_or_arrays() {
        let object = Stored::Text(r#"{"a":1}"#.to_owned());
        assert!(decode(&object, Encoding::JsonIfObject).unwrap().is_some());
        for plain in ["0123456789abcdef", "42", "\"text\"", "{not json"] {
            let value = Stored::Text(plain.to_owned());
            assert_eq!(
                decode(&value, Encoding::JsonIfObject).unwrap(),
                None,
                "{plain}"
            );
        }
    }
}
