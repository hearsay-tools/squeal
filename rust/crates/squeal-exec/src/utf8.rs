//! How `execFile` counts a stream against `maxBuffer` with `encoding: "utf8"`: the
//! `Buffer.byteLength` of each string its `StringDecoder` gives, so an invalid byte counts as the
//! three bytes of U+FFFD, and an incomplete sequence at the end of what has arrived counts when
//! it completes or turns out invalid, or, at the stream's end, as the one U+FFFD the decoder's
//! `end()` flushes (review wave-3c r2 B3).

/// The decoded length of a growing stream, carried from one chunk to the next.
#[derive(Debug, Default)]
pub struct DecodedLen {
    /// Bytes of the stream already decoded.
    done: usize,
    /// The UTF-8 length of the text they decoded to.
    len: u64,
}

/// U+FFFD's UTF-8 length.
const REPLACEMENT_LEN: u64 = 3;

impl DecodedLen {
    /// The decoded length of `all`, the whole stream so far, of which the bytes this counter has
    /// seen before are a prefix.
    pub fn update(&mut self, all: &[u8]) -> u64 {
        let mut rest = &all[self.done..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    self.len += text.len() as u64;
                    self.done += rest.len();
                    return self.len;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    self.len += valid as u64;
                    self.done += valid;
                    // A maximal invalid subpart becomes one U+FFFD, as WHATWG's decoder (and
                    // Node's) replaces it; `None` is a sequence the next chunk may complete.
                    let Some(bad) = error.error_len() else {
                        return self.len;
                    };
                    self.len += REPLACEMENT_LEN;
                    self.done += bad;
                    rest = &rest[valid + bad..];
                }
            }
        }
    }
}

impl DecodedLen {
    /// [`DecodedLen::update`] at the stream's end: an incomplete sequence left over is one
    /// U+FFFD, as `StringDecoder.end()` gives it.
    pub fn finish(&mut self, all: &[u8]) -> u64 {
        self.update(all);
        if self.done < all.len() {
            self.len += REPLACEMENT_LEN;
            self.done = all.len();
        }
        self.len
    }
}

#[cfg(test)]
mod tests {
    use super::DecodedLen;

    #[test]
    fn invalid_bytes_count_as_replacements_and_a_tail_waits() {
        let mut n = DecodedLen::default();
        assert_eq!(n.update(b"ab"), 2);
        assert_eq!(n.update(b"ab\xff\xff"), 8);
        // The first two bytes of a three-byte sequence wait for the third.
        assert_eq!(n.update(b"ab\xff\xff\xe2\x82"), 8);
        assert_eq!(n.update(b"ab\xff\xff\xe2\x82\xac"), 11);
        // An incomplete sequence followed by ASCII is one replacement, then the ASCII.
        let mut m = DecodedLen::default();
        assert_eq!(m.update(b"\xe2"), 0);
        assert_eq!(m.update(b"\xe2a"), 4);
    }

    #[test]
    fn an_incomplete_sequence_at_the_end_is_one_replacement() {
        let mut n = DecodedLen::default();
        assert_eq!(n.update(b"a\xe2\x82"), 1);
        assert_eq!(n.finish(b"a\xe2\x82"), 4);
        let mut whole = DecodedLen::default();
        assert_eq!(whole.finish(b"a\xe2\x82\xac"), 4);
        assert_eq!(DecodedLen::default().finish(b""), 0);
    }
}
