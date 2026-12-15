use super::{LocalError, local};
use std::io::{BufRead, Read};
const HEAD: usize = 64 * 1024;
const BODY: usize = 16 * 1024 * 1024;
/// Raw peer data, not diagnostics. Callers must classify/redact before display.
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}
fn invalid() -> LocalError {
    local("invalid HTTP response")
}
fn large() -> LocalError {
    local("HTTP response too large")
}
fn line(r: &mut impl BufRead, buf: &mut Vec<u8>) -> Result<usize, LocalError> {
    let n = r.take((HEAD - buf.len()) as u64).read_until(b'\n', buf)?;
    if n < 2 || !buf.ends_with(b"\r\n") {
        return Err(invalid());
    }
    Ok(n)
}
fn block(r: &mut impl BufRead) -> Result<Vec<u8>, LocalError> {
    let mut buf = Vec::new();
    while line(r, &mut buf)? != 2 {}
    Ok(buf)
}
pub(crate) fn head(r: &mut impl BufRead) -> Result<Response, LocalError> {
    loop {
        let bytes = block(r)?;
        let mut headers = [httparse::EMPTY_HEADER; 128];
        let mut parsed = httparse::Response::new(&mut headers);
        if parsed.parse(&bytes).map_err(|_| invalid())?.is_partial() {
            return Err(invalid());
        }
        let status = parsed.code.ok_or_else(invalid)?;
        if (100..200).contains(&status) && status != 101 {
            continue;
        }
        let headers = parsed
            .headers
            .iter()
            .map(|h| {
                (
                    h.name.to_ascii_lowercase(),
                    String::from_utf8_lossy(h.value).into_owned(),
                )
            })
            .collect();
        return Ok(Response {
            status,
            reason: parsed.reason.unwrap_or_default().into(),
            headers,
            body: Vec::new(),
        });
    }
}
fn append(r: &mut impl BufRead, body: &mut Vec<u8>, len: usize) -> Result<(), LocalError> {
    if len > BODY - body.len() {
        return Err(large());
    }
    let offset = body.len();
    body.resize(offset + len, 0);
    r.read_exact(&mut body[offset..])?;
    Ok(())
}
fn chunks(r: &mut impl BufRead, body: &mut Vec<u8>) -> Result<(), LocalError> {
    loop {
        let mut buf = Vec::new();
        line(r, &mut buf)?;
        let httparse::Status::Complete((_, len)) =
            httparse::parse_chunk_size(&buf).map_err(|_| invalid())?
        else {
            return Err(invalid());
        };
        if len == 0 {
            block(r)?;
            return Ok(());
        }
        append(r, body, len.try_into().map_err(|_| large())?)?;
        let mut end = [0; 2];
        r.read_exact(&mut end)?;
        if end != *b"\r\n" {
            return Err(invalid());
        }
    }
}
pub(super) fn read(r: &mut impl BufRead, no_body: bool) -> Result<Response, LocalError> {
    let mut res = head(r)?;
    if no_body || matches!(res.status, 101 | 204 | 304) {
        return Ok(res);
    }
    if res
        .headers
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "content-length" | "transfer-encoding"))
        .count()
        > 1
    {
        return Err(invalid());
    }
    if let Some(te) = res.header("transfer-encoding") {
        if !te.eq_ignore_ascii_case("chunked") {
            return Err(invalid());
        }
        chunks(r, &mut res.body)?;
    } else if let Some(length) = res.header("content-length") {
        if !length.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid());
        }
        let n = length.parse().map_err(|_| invalid())?;
        append(r, &mut res.body, n)?;
    } else {
        r.take((BODY + 1) as u64).read_to_end(&mut res.body)?;
        if res.body.len() > BODY {
            return Err(large());
        }
    }
    Ok(res)
}
