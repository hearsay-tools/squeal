# PASS (D15 addendum) 5802963739cd944e7c4c0d33a0ebb43645485e7b

Human decision (`askSeq: 1789`, 2026-12-15) on [Wave 9.5a R3](wave-9.5a-r3.md):

- **Accepted under Spec 032 D15:** keep pure-Rust `url` (`url::Url::parse`, `idna 1.1.0`, strict UTS #46) as the single owner of provider API and proxy URL validation (`askSeq: 1462`), accepting its strict `IdnaError` rejection of malformed trailing-hyphen Punycode labels (`https://xn--a-.com`, `https://xn--abc-.com`, which violate RFC 1123 / RFC 5891) as well as the Node 22 vs Node 26 split cases (`https://xn--a.com`, `https://aא.é`).
- **Unchanged code:** `5802963739cd944e7c4c0d33a0ebb43645485e7b` is unchanged. All other findings from R1, R2, and R3 (`B1`–`B7`, `R2-B1`, `N1`, `R2-B2`, `R2-S1`, `S2`, `S3`, and all 239×4 live Node URL vectors) were closed and verified in [wave-9.5a-r3.md](wave-9.5a-r3.md) with 0 should-fix and 0 nits.
- **Original record:** [wave-9.5a-r3.md](wave-9.5a-r3.md) remains on record unchanged.
