import { SS_XLE } from "../../ps/fixture.js";

/*
 * Row 032-18: the raw `/proc` texts of the edge cases `test/ps/fixture.ts`
 * does not write: stat lines, command lines, environments, fd directories,
 * `status`, `/proc/locks`, `ss -xle` outputs and host files.
 */

/** A stat line: `pid (comm)` then 50 fields, `fields` replacing some by index after the `)`. */
export function stat(
  pid: string,
  comm: string | Buffer,
  fields: Record<number, string> = {},
): Buffer {
  const base = [
    "S",
    "1",
    "1",
    "1",
    "0",
    "-1",
    "4194560",
    "0",
    "0",
    "0",
    "0",
    "300",
    "100",
    "40",
    "2",
    "20",
    "0",
    "1",
    "0",
    "5000",
  ];
  while (base.length < 50) base.push("0");
  for (const [i, value] of Object.entries(fields)) base[Number(i)] = value;
  return Buffer.concat([
    Buffer.from(`${pid} (`),
    Buffer.from(comm),
    Buffer.from(`) ${base.join(" ")}\n`),
  ]);
}

export const STAT_LINES: readonly (readonly [string, string | Buffer])[] = [
  ["5000", "garbage"],
  ["5001", "5001 (sh) S x y z\n"],
  ["5002", stat("5002", "x) y (z", { 0: "T", 16: "-5" })],
  // An astral character after the `)`: the state field starts with its low surrogate.
  ["5003", Buffer.from(stat("5003", "a").toString().replace(") S", ")\u{1F600}S"))],
  ["5004", stat("5004", "frac", { 1: "1.5" })],
  ["5005", stat("5005", "hex", { 1: "0x10", 11: "1e3" })],
  ["5006", stat("5006", "empty", { 1: "" })],
  ["5007", "5007 x) S 1 1 1 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 777\n"],
  ["5008", "5008 )x( S 1 1 1 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 777\n"],
  ["5009", "5009 (short) S 1 1 1 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 777\n"],
  ["5010", stat("5010", Buffer.from([0x6e, 0xff, 0xfe, 0x28, 0x29]))],
  ["5011", stat("5011", "negzero", { 16: "-0", 13: "-0" })],
  ["5012", stat("5012", "big", { 19: "99999999999999999999", 11: "9007199254740993" })],
  ["5013", stat("5013", "inf", { 19: "Infinity" })],
  ["5014", stat("5014", "short-after", { 19: "" }).subarray(0, 40)],
  ["5015", stat("5015", "tabs", { 1: "\t7 " })],
  ["5016", stat("5016", "", { 0: "" })],
  // Radix literals past u128 (review wave-3 B1): `Number(text)` rounds the exact integer once.
  ["5017", stat("5017", "review-b1", { 1: "0x100000000000008000000000000000001" })],
  ["5018", stat("5018", "u128-max", { 1: `0x${"f".repeat(32)}` })],
  ["5019", stat("5019", "u128-max-plus-1", { 1: `0x1${"0".repeat(32)}` })],
  ["5020", stat("5020", "tie-even", { 1: "0x100000000000008000000000000000000" })],
  ["5021", stat("5021", "tie-odd", { 1: "0x100000000000018000000000000000000" })],
  [
    "5022",
    stat("5022", "tie-sticky-far", { 1: `0x10000000000000800000000000000000${"0".repeat(40)}1` }),
  ],
  ["5023", stat("5023", "carry-exponent", { 1: `0x3${"f".repeat(32)}` })],
  ["5024", stat("5024", "max-finite", { 1: `0xfffffffffffff8${"0".repeat(242)}` })],
  ["5025", stat("5025", "rounds-to-infinity", { 1: `0x${"f".repeat(256)}` })],
  ["5026", stat("5026", "overflow", { 1: `0x1${"0".repeat(256)}` })],
  ["5027", stat("5027", "octal-long", { 1: `0o${"7".repeat(50)}` })],
  ["5028", stat("5028", "binary-tie", { 1: `0b1${"0".repeat(52)}11${"0".repeat(80)}` })],
  [
    "5029",
    stat("5029", "leading-zeros", { 1: `0x${"0".repeat(40)}100000000000008000000000000000001` }),
  ],
  ["5030", stat("5030", "uppercase", { 1: "0X100000000000008000000000000000001" })],
  ["0042", stat("0042", "lead")],
  ["43", stat("43", "plain")],
  ["043", stat("043", "zero-led")],
  ["999999999999999999999999999999", stat("x", "thirty")],
  ["1e+30", stat("1e+30", "named-by-number")],
  ["12a", stat("12a", "not-a-pid")],
];

export const CMDLINES: readonly (readonly [string, string | Buffer])[] = [
  ["7001", "node\0a b\0--flag=1\0"],
  ["7002", ""],
  ["7003", "no-trailing-nul"],
  ["7004", "a\0\0b\0"],
  ["7005", "\0"],
  [
    "7006",
    Buffer.from([
      0x61, 0xff, 0x00, 0xc3, 0x78, 0x00, 0xed, 0xa0, 0x80, 0x00, 0xc0, 0x80, 0xf0, 0x9f, 0x98,
      0x00,
    ]),
  ],
  ["7007", "é\0\u{1F600}\0﻿\0"],
];

const MARK = "SQUEAL_DAEMON_CHILD";
export const ENVIRONS: readonly (readonly [string, string | Buffer])[] = [
  ["8001", `${MARK}=tok:vitest\0HOME=/x\0`],
  ["8002", `A=1\0${MARK}=mid:slow:vitest#run-1\0B=2\0`],
  ["8003", `X${MARK}=no\0${MARK}=yes\0`],
  [
    "8004",
    Buffer.concat([Buffer.from(`${MARK}=a`), Buffer.from([0xff, 0xc3]), Buffer.from("b\0")]),
  ],
  ["8005", `A=1\0${MARK}=last`],
  ["8006", `${MARK}=\0`],
  ["8007", `${MARK}=first\0${MARK}=second\0`],
  ["8008", `${MARK}_COPY=x\0`],
  ["8009", `A=x${MARK}=y\0`],
  ["8010", ""],
  ["8011", `X${MARK}=${MARK}=v\0`],
  ["8012", `${MARK}=${MARK}=v\0`],
];

export interface FdCase {
  readonly dir: string;
  readonly links: readonly (readonly [string, string | Buffer])[];
  /** Entries that are files, not links: `readlink` fails, so they are left out. */
  readonly files: readonly string[];
}

export const FD_CASES: readonly FdCase[] = [
  {
    dir: "9001",
    links: [
      ["0", "/dev/null"],
      ["10", "socket:[1]"],
      ["9", "pipe:[2]"],
      ["2", "/tmp/deleted (deleted)"],
      ["007", "anon_inode:[eventfd]"],
      ["foo", "/x"],
      ["12", Buffer.from([0x2f, 0x61, 0xff, 0x62])],
      ["100", "relative/target"],
    ],
    files: ["11"],
  },
  { dir: "9002", links: [], files: [] },
];

export const STATUS_FILES: readonly (readonly [string, string])[] = [
  ["6101", "Name:\tx\nRssAnon:\t     100 kB\nRssShmem:\t       5 kB\nVmSwap:\t       7 kB\n"],
  ["6102", "RssAnon:\t100 kB\nVmSwap:\t7 kB\n"],
  ["6103", "RssAnon:\t100 kB\nRssShmem:\t0 kB\n"],
  ["6104", "RssAnon: 1 kB\r\nRssShmem: 2 kB\r\nVmSwap: 3 kB\r\n"],
  ["6105", "RssAnon:\n 3 kB\nRssShmem:\t4 kB\n"],
  ["6106", "RssAnon: 1 kB\nRssAnon: 9 kB\nRssShmem: 0 kB\n"],
  ["6107", `RssAnon: ${"9".repeat(400)} kB\nRssShmem: 1 kB\n`],
  ["6108", "RssAnon: 5 kb\nRssShmem:5 kB\n"],
  ["6109", "RssAnon: 1 kB RssShmem: 2 kB VmSwap: 3 kB"],
  ["6110", " RssAnon: 1 kB\nRssShmem: 2 kB\n"],
  ["6111", "RssAnon: 1 kB extra\nRssShmem: 2 kB\nRssAnon: 4 kB"],
];

export const LOCK_LINES: readonly string[] = [
  "5: LEASE  ACTIVE    READ  1234 00:2c:777 0 EOF",
  "6: POSIX  ADVISORY  write 50 0000103:0A:12 5 eof",
  "7: -> -> FLOCK ADVISORY WRITE 60 08:01:5 0 EOF",
  "8:->POSIX ADVISORY READ 70 08:01:6 1 2",
  "9: POSIX ADVISORY READ -0 08:01:7 0 EOF",
  "10: POSIX ADVISORY READ 0 08:01:8 ",
  "11: POSIX ADVISORY READ 5 08:01:9",
  "12: OFDLCK ADVISORY WRITE 99999999999999999999 08:01:10 0 EOF",
  "\t13:\tPOSIX\tADVISORY\tWRITE\t80\t08:01:11\t0\tEOF",
  "14: POSIX ADVISORY WRITE 81 08:01:12 0 EOFX",
  "15: POSIX ADVISORY WRITE 82 08:01:13 10 200x",
  "16: -> POSIX  ADVISORY  WRITE 83 103:02:537238177 0 EOF\r",
  "17: ->POSIX ADVISORY WRITE 84 08:01:14 0 EOF",
  "18: POSIX ADVISORY WRITE 85 0:0:15 1 18446744073709551616",
  "garbage",
  "",
];

const HEADER = SS_XLE.split("\n")[0] ?? "";
const lines = (...rows: string[]) => [HEADER, ...rows, ""].join("\n");

export const SS_OUTPUTS: readonly (string | null)[] = [
  // Without the unix_diag module ss reads /proc/net/unix: no `<->`, no `ino:` (#294).
  lines(
    "u_str LISTEN 0      0      @/tmp/.X11-unix/X0 31337            * 0",
    "u_str LISTEN 0      0      /tmp/probe-439.sock 3829            * 0",
  ),
  lines("u_str LISTEN 0      0      probe.sock 3830            * 0"),
  lines(
    "u_str LISTEN 0      4096   @/tmp/.X11-unix/X0 31337            * 0",
    "u_str LISTEN 0      128    * 31338            * 0",
  ),
  null,
  "",
  SS_XLE.replaceAll("\n", "\r\n"),
  lines(
    "u_str LISTEN 0 511 /a/b 123 * 0 <-> ino:18446744073709551615 dev:0/1 peers:",
    "u_seq LISTEN 0 5 /a/seq -1 * 0 <-> ino:9007199254740993 dev:0/1",
    "u_dgr UNCONN 0 0 /a/dgram 5 * 0 <-> ino:7 dev:0/1",
    "u_str ESTAB 0 0 /a/estab 6 * 7 <-> ino:8",
    "u_str LISTEN 0 5 /tmp/a 12 * 3 x ino:77 dev",
    "u_str LISTEN 0 5 /tmp/b 13 * 3 xino:78 ino:79",
    "u_str LISTEN 0 5 /tmp/c 14 * 3 ino:80x",
    "u_str LISTEN 0 5 /tmp/d e 15 * 0 <-> ino:81",
    "u_str LISTEN x 5 /tmp/e 16 * 0 <-> ino:82",
  ),
];

/** File sets written one after another under `proc/`; `null` is a directory. */
export const HOST_FILES: readonly (readonly (readonly [string, string | null])[])[] = [
  [["loadavg", "1 2\n"]],
  [["loadavg", "0x10 1e3 2.5 1/2 3\n"]],
  [["loadavg", "  1 2 3"]],
  [["loadavg", "Infinity 1 2"]],
  [
    ["pressure", null],
    ["pressure/cpu", "some avg10=1.2.3 avg60=0\n"],
    ["pressure/memory", "some avg10=5\n"],
  ],
  [
    ["pressure/cpu", "full avg10=0.5\nsome avg10=.\n"],
    ["pressure/memory", "full avg10=2\nsome avg10=1\nsome avg10=3\n"],
  ],
  [["meminfo", "MemTotal: 10 kB\nSwapTotal: 5 kB\n"]],
  [["meminfo", "SwapTotal: 1 kB\nSwapFree: 3 kB\nMemAvailable: 0 kB\n"]],
  [["stat", "cpu 1 2 3\nbtime x\n"]],
  [["stat", "cpu\n 1 2 3 4 5 6 7 8 9 10\nbtime 12\n"]],
  [["stat", "cpu  0x10 1 1 1 1\r\nbtime 1792000000\r\n"]],
  [["stat", "cpu0 1 2 3 4 5\ncpu 1 2 3 4 abc\n"]],
  [["stat", `intr\ncpu 1 2 3 4 5 6 7 8 9 10 11\nbtime ${"9".repeat(23)}\n`]],
  [["stat", "cpu 1e308 1e308 1e308 1 1\nbtime 1 \n"]],
];
