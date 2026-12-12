import { readFileSync } from "node:fs";
import { join } from "node:path";

/*
 * Row 032-18: the macOS outputs past `test/ps/fixtures/darwin/`: `ps` lines
 * with every edge of `ROW`, `TIME` and `lstart`, in UTC and across
 * daylight-saving changes, and malformed `vm_stat` and `sysctl` outputs.
 */

const FIXTURES = join(import.meta.dirname, "..", "..", "ps", "fixtures", "darwin");
const VM_STAT = readFileSync(join(FIXTURES, "vm_stat.txt"), "utf8");

/** One `ps` line: `pid ppid pgid uid nice time rss lstart command`. */
const row = (pid: string, lstart: string, command: string, nice = "0", time = "0:01.00") =>
  `${pid.padStart(5)}     1     1   501 ${nice.padStart(3)} ${time.padStart(9)}   1024 ${lstart}     ${command}`;

const UTC_LINES = [
  row("20", "Mon Feb 30 10:00:00 2026", "/bin/feb30"),
  row("21", "Sat Oct 31 25:00:00 2026", "/bin/hour25"),
  row("22", "Wed Oct 21 10:99:00 2026", "/bin/minute99"),
  row("23", "Fri Jan 01 00:00:00 0026", "/bin/year26"),
  row("24", "Wed Oct 21 10:00:00 2026", "/bin/negzero", "-0"),
  row("25", "Wed Oct 21 10:00:00 2026", "/bin/days", "5", "1-02:03:04"),
  row("26", "Wed Oct 21 10:00:00 2026", "/bin/tenths", "0", "2:03.5"),
  row("27", "Wed Oct 21 10:00:00 2026", "/bin/minutes", "0", "75:30.07"),
  row("28", "Wed Oct 21 10:00:00 2026", "/bin/round-down", "0", "0:00.994"),
  row("29", "Wed Oct 21 10:00:00 2026", "/bin/round-half", "0", "1:00.005"),
  row("30", "Wed Oct 21 10:00:00 2026", "/bin/first"),
  row("31", "Wed Oct 21 10:00:00 2026", "/bin/cr\r"),
  `   32     1     1   501   0   0:01.00   1024 Wed Oct 21 10:00:00 2026   `,
  row("33", "Wed Oct 21 10:00:00 2026", "/"),
  row("34", "Wed Oct 21 10:00:00 2026", "a// b  c"),
  row("9007199254740993", "Wed Oct 21 10:00:00 2026", "/bin/past-2-53"),
  "36\t1\t1\t501\t0\t0:01.00\t1024\tWed\tOct\t21\t10:00:00\t2026\t/bin/tabs\targ",
  row("37", "Wed oct 21 10:00:00 2026", "/bin/lower-month"),
  row("38", "WED Oct 21 10:00:00 2026", "/bin/upper-day"),
  row("39", "Wed Oct  7 10:00:00 2026", "/bin/one-digit-day"),
  row("40", "Wed Oct 99 10:00:00 2026", "/bin/day99"),
  row("41", "Wed Oct 21 24:00:00 2026", "/bin/hour24"),
  row("42", "Tue Feb 29 12:00:00 2028", "/bin/leap"),
  row("43", "Mon Feb 29 12:00:00 2027", "/bin/not-leap"),
  row("44", "Wed Dec 31 23:59:59 1969", "/bin/before-epoch"),
  row("45", "Mon Jan 01 00:00:00 0000", "/bin/year0"),
  row("46", "Wed Oct 21 10:00:00 2026", "/bin/time-1-2-03", "0", "1:2:03"),
  row("47", "Wed Oct 21 10:00:00 2026", "/bin/time-1-2-3", "0", "1:2:3"),
  row("48", "Wed Oct 21 10:00:00 2026", "/bin/time-dash", "0", "-"),
  row("30", "Wed Oct 21 10:00:00 2026", "/bin/second /bin/replaces"),
  row("49", "Wed Oct 21 10:00:00 2026", "/Applications/Été \u{1F600}.app/x"),
].join("\n");

const WARSAW_LINES = [
  row("20", "Sun Mar 29 02:30:00 2026", "/bin/gap"),
  row("21", "Sun Oct 25 02:30:00 2026", "/bin/overlap"),
  row("22", "Sun Mar 29 01:59:59 2026", "/bin/before-gap"),
  row("23", "Sun Mar 29 03:00:00 2026", "/bin/after-gap"),
  row("24", "Sun Oct 25 01:59:59 2026", "/bin/before-overlap"),
  row("25", "Sun Oct 25 03:00:00 2026", "/bin/after-overlap"),
  row("26", "Sun Mar 29 02:00:00 2026", "/bin/gap-start"),
  row("27", "Sun Oct 25 02:00:00 2026", "/bin/overlap-start"),
  row("28", "Sat Mar 28 23:59:59 2026", "/bin/day-before"),
].join("\n");

const ST_JOHNS_LINES = [
  row("20", "Sun Mar 08 02:30:00 2026", "/bin/gap"),
  row("21", "Sun Nov 01 01:30:00 2026", "/bin/overlap"),
  row("22", "Sun Mar 08 01:59:59 2026", "/bin/before-gap"),
  row("23", "Sun Nov 01 02:00:00 2026", "/bin/after-overlap"),
].join("\n");

const KOLKATA_LINES = [
  row("20", "Wed Oct 21 05:29:59 2026", "/bin/half-hour"),
  row("21", "Thu Jan 01 05:30:00 1970", "/bin/epoch"),
].join("\n");

/** `[name, zone, years, boot, now, ps]`; times are local `[y, month 1-12, d, h, m, s]`. */
export const LSTART_CASES: readonly (readonly [
  string,
  string,
  readonly [number, number],
  readonly number[],
  readonly number[],
  string,
])[] = [
  [
    "lstart-utc",
    "UTC",
    [1899, 2028],
    [2026, 10, 13, 8, 0, 0],
    [2026, 10, 21, 10, 21, 0],
    UTC_LINES,
  ],
  [
    "lstart-warsaw-dst",
    "Europe/Warsaw",
    [2026, 2026],
    [2026, 3, 28, 12, 0, 0],
    [2026, 10, 26, 12, 0, 0],
    WARSAW_LINES,
  ],
  [
    "lstart-st-johns-dst",
    "America/St_Johns",
    [2026, 2026],
    [2026, 3, 1, 0, 0, 0],
    [2026, 11, 2, 0, 0, 0],
    ST_JOHNS_LINES,
  ],
  [
    "lstart-kolkata",
    "Asia/Kolkata",
    [1969, 2026],
    [2026, 10, 1, 0, 0, 0],
    [2026, 10, 22, 0, 0, 0],
    KOLKATA_LINES,
  ],
];

/** `[command, output]` set one after another, each followed by a `host()` read. */
export const DARWIN_LINES: readonly (readonly [string, string | null])[] = [
  ["vm_stat", null],
  ["sysctl", "vm.swapusage: unavailable"],
  ["vm_stat", VM_STAT.replace(/^Mach.*\n/, "")],
  ["vm_stat", VM_STAT.replace(/^Anonymous pages:.*\n/m, "")],
  ["vm_stat", VM_STAT.replaceAll("\n", "\r\n")],
  ["vm_stat", VM_STAT.replace(/^Anonymous pages:.*$/m, "Anonymous pages: 999999999.")],
  ["vm_stat", `(page size of 4096 bytes)\n${VM_STAT}`],
  ["vm_stat", VM_STAT.replace(/^(Pages wired down:.*)$/m, "$1 ")],
  ["vm_stat", VM_STAT.replace(/^Pages purgeable:.*$/m, "Pages purgeable: 1.\nPages purgeable: 2.")],
  ["vm_stat", VM_STAT],
  ["sysctl", null],
  ["sysctl", "total = 0.00M  used = 0.00M  free = 0.00M  (encrypted)"],
  ["sysctl", "total = 1.50G  used = 512.00K  free = 1.00G"],
  ["sysctl", "total = 1.2.3M  used = 1M"],
  ["sysctl", "subtotal = 5M  used = 1M"],
  ["sysctl", "vm.swapusage: total = 2M  used = 1T"],
  ["sysctl", "used = 3K total = 4K"],
];
