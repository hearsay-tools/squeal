//! WHATWG parsing and IDNA belong to `url`. Only provider policy lives here.
use url::Url;

fn http(input: &str) -> Option<Url> {
    if !super::plain(input) {
        return None;
    }
    let url = Url::parse(input).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.has_host() && url.username().is_empty())
        .then_some(url)
}

// Node's URL.search and URL.hash are empty even for a bare '?' or '#'.
fn clean(url: &Url) -> bool {
    url.password().is_none()
        && url.query().unwrap_or_default().is_empty()
        && url.fragment().unwrap_or_default().is_empty()
}

pub(super) fn api_base(s: &str) -> bool {
    // Agent37 checks username only, not password, query or fragment.
    http(s).is_some()
}

pub(super) fn secure(s: &str) -> bool {
    http(s).is_some_and(|url| url.scheme() == "https" && clean(&url))
}

pub(super) fn proxy(s: &str) -> bool {
    http(s).is_some_and(|url| url.path() == "/" && clean(&url))
}
