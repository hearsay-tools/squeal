# squeal-zone notes (spec 032; review Wave 3 B3 and N1)

The one home of local time for the Rust core: `Zone`, the production `Local`, offsets at an instant, and local fields to an instant (`new Date(y, m, d, h, mi, s)`). `squeal-text` (clock texts) and `squeal-ps` (`ps lstart`) both read it; `squeal-ps/src/date.rs` only re-exports it under its old names.

## How Node finds its zone

V8 reads ICU's default zone, which `TimeZone::detectHostTimeZone` (`icu4c/source/i18n/timezone.cpp`) builds from `uprv_tzname(0)` and `uprv_timezone()` (`icu4c/source/common/putil.cpp`). Read at ICU tag `release-78.1`; Node 26.13 bundles ICU 78.3, Node 22.19 ICU 77.1, and `release-77-1` holds the same `isValidOlsonID`, `skipZoneIDPrefix` and `uprv_tzname`.

1. `uprv_tzname`: `tzid = getenv("TZ")`; if it is set and `isValidOlsonID(tzid)`, drop one leading `:` ("The colon forces tzset() to treat the remainder as zoneinfo path") and `skipZoneIDPrefix` (`posix/` or `right/`), and return it. No other prefix is dropped: `/usr/share/zoneinfo/Asia/Kolkata` stays a path.
2. `isValidOlsonID(id)`: skip characters that are neither digits nor `,`; then at most two digits; valid if that reached the end, or `id` is `PST8PDT`, `MST7MDT`, `CST6CDT` or `EST5EDT`. So `Europe/Warsaw`, `Etc/GMT+12`, `UTC0`, `Foo5` and the empty string are valid; `EST5EDT,M3.2.0,M11.1.0`, `XXX-2YYY,M3.1.0,M10.1.0` and `CET-1CEST` are not.
3. Otherwise (unset or not valid): `realpath("/etc/localtime")`; if it differs from `/etc/localtime`, the text after `/zoneinfo/` (from `readlink` instead when the real path has no `/zoneinfo/` or ends in `posixrules`), prefixes skipped, if valid. If `/etc/localtime` is no link, `searchForTZFile` looks under `/usr/share/zoneinfo` for a file with the same bytes. Last, the C library's `tzname` remapped (`remapShortTimeZone`).
4. `detectHostTimeZone`: `rawOffset = uprv_timezone() * -1000`, glibc's `__timezone` after `tzset()` with the real `TZ` (`U_TIMEZONE`, `common/putilimp.h`). An empty ID becomes the unknown zone (UTC). `createSystemTimeZone(id)`: if ICU knows the ID but it is 3 or 4 characters long and its raw offset differs from `rawOffset`, it is dropped as "an ambiguous abbreviation". A dropped or unknown ID becomes `new SimpleTimeZone(rawOffset, id)`: a fixed offset, no daylight time.

Node 26.13 on this host shows each branch (`/etc/localtime` is Europe/Warsaw): `EST5EDT,M3.2.0,M11.1.0`, `XXX-2YYY,M3.1.0,M10.1.0` and `CET-1CEST` read Warsaw; `:Europe/Warsaw`, `posix/Europe/Warsaw` and `right/Europe/Warsaw` read Warsaw (no leap seconds); `EST5EDT` reads New York's rules; `UTC0`, `Squeal/No_Such_Zone` and `""` read UTC; `Foo5` and `GMT+5` read a fixed UTC-5 (glibc's raw offset; `Intl` names `GMT+5` `+05:00`, but `Date` does not use that); `IST` and `PST` read UTC (ICU knows them, glibc's raw offset is 0); `/usr/share/zoneinfo/Asia/Kolkata` reads a fixed +05:30, without Kolkata's local mean time before 1942.

## The port (`icu.rs`)

`resolve(TZ, files)` follows the four steps. Where ICU reads its own data, it reads the host's TZif files: an ID is known when `/usr/share/zoneinfo/<id>` is a TZif file, or `tzdata.zi` links it to one (`L Asia/Kolkata Asia/Calcutta`; Ubuntu ships backward links only in `tzdata-legacy`). A path-like ID (a leading `/`, a `.`) and `posixrules`/`localtime` are not known. glibc's raw offset is computed, not asked: the standard offset of the TZif file `TZ` names (`""` is `Universal`, a leading `:` dropped, relative to `/usr/share/zoneinfo`), else of `TZ` read as a POSIX rule (`posix::std_offset`, glibc's `parse_tzname` and `parse_offset`, hours capped at 24), else 0. A copied `/etc/localtime` is read as it is rather than searched for; a missing one reads UTC (glibc's `tzname` is then `UTC`).

`tzif.rs` reads RFC 8536 files (version 1, and the 64-bit block and footer of 2 and later); leap-second records are skipped, as ICU has none. Before the first transition, time type 0. After the last, the footer rule (`posix.rs`: `Jn`, `n` and `Mm.w.d`, times from -167 to 167 hours, southern-hemisphere rules). `TZ` is read once per process (`OnceLock`), as Node reads it at start; nothing calls the C library, and nothing changes the environment.

Why not the C library: `localtime_r` reads `TZ` itself, so a `TZ` ICU rejects (a POSIX rule) cannot be read "as if unset" without changing the process environment; and glibc reads `right/` files with leap seconds and has no `posix/` or `right/` directory on Ubuntu. Why no crate (`jiff`, `chrono-tz`): their resolution is not ICU's, which is the whole point here; the reader is about 400 lines.

## `iso.rs`

`iso_string(ms)` is `new Date(ms).toISOString()`: UTC, six-digit years with a sign outside 0 to 9999, and `InvalidTime` ("RangeError: Invalid time value") where JavaScript throws (row 032-19). `squeal-sections` still has its own `iso.rs`; Wave 3c moves it onto this one.

## Proof

`tests/node.rs` starts this test binary and `node` as child processes under 30 `TZ` values and unset, and compares 18 instants (offsets) and 12 local field sets (`new Date(...)`, with `getDate`, `getMonth`). The values: the review's two POSIX rules, `CET-1CEST`, `:Europe/Warsaw`, `:`, `EST5EDT`, `posix/Europe/Warsaw`, `right/Europe/Warsaw`, `/usr/share/zoneinfo/Asia/Kolkata`, `UTC0`, `Foo5`, `GMT+5`, `IST`, `PST`, `Asia/Calcutta`; the six named zones of row 032-17; New York, Sydney, Lord Howe (half-hour daylight time), Chatham (+12:45), Kiritimati (+14), São Paulo (no daylight time since 2019), Troll (a two-hour change), `Etc/GMT+12`, `Etc/GMT-14`. All agree with Node 26.13. The instants include both 2026 changes of Warsaw, St. John's and New York, 1900, 2040 and 2100 (footer rules) and the range's ends; the field sets include each gap and overlap.

Before this repair (the C library's `localtime_r` in `squeal-text` and `squeal-ps`), the same test failed seven of the 31: both review rules and `CET-1CEST` (glibc applies the rule; Node reads the system zone), `posix/Europe/Warsaw` and `right/Europe/Warsaw` (no such directory here: glibc read UTC), `Asia/Calcutta` (no file here: glibc read UTC), `/usr/share/zoneinfo/Asia/Kolkata` (glibc read local mean time before 1942; ICU a fixed +05:30).

With Node 22.19 (ICU 77.1, zone data 2025b) one line differs: `EST5EDT` at -8.64e15 reads New York's local mean time (-4:56:02) in its data, and -5:00 in the host's 2026f file and in Node 26.13's 2026e. The resolution is the same; the zone data differ.

## Limits

- ICU's zone data and the host's TZif files can differ (a newer rule in one of them, a link the host does not ship and `tzdata.zi` does not list). Node 26.13's data are 2026e; this host's 2026f.
- IDs ICU knows that are no host file and longer than 4 characters (ICU's legacy IDs) read as a fixed raw offset here, not ICU's rules.
- **Accepted exception (the human, 2026-12-12, after `reviews/wave-3-r2.md` B1):** when `TZ` is unset or not a valid ID and `/etc/localtime` is no link, ICU's last two steps are not ported. A copied `/etc/localtime` is read directly (`searchForTZFile` is not ported, so its ID and the 3-or-4-character raw-offset check do not apply), and a missing one reads as UTC (`tzname` and `remapShortTimeZone` are not ported). Example: a copied UTC file with `TZ=EST5EDT,M3.2.0,M11.1.0` reads UTC here where Node reads a fixed -5 h, and with the file missing, New York. Only displayed clock times in status and `ps` text depend on it. A Triage row can port the two steps if a user meets it.
