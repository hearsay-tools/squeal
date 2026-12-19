import { describe, expect, it } from "vitest";
import {
  checkCargoTree,
  checkDarwin,
  checkMusl,
  platformFor,
} from "../../scripts/verify-rust-binary.js";

describe("release binary checks", () => {
  it("maps only the four release triples", () => {
    expect(platformFor("x86_64-unknown-linux-musl")).toBe("linux-x64");
    expect(platformFor("aarch64-unknown-linux-musl")).toBe("linux-arm64");
    expect(platformFor("aarch64-apple-darwin")).toBe("darwin-arm64");
    expect(platformFor("x86_64-apple-darwin")).toBe("darwin-x64");
    expect(() => platformFor("x86_64-unknown-linux-gnu")).toThrow();
  });

  it("requires a static ELF with no dynamic libraries or interpreter", () => {
    const dynamic = "There is no dynamic section in this file.";
    const headers = "Program Headers:\n  LOAD  0x0000";
    checkMusl(dynamic, headers);
    checkMusl("Dynamic section at offset 0x123 contains 1 entries:\n 0 (NULL)", headers);
    for (const lib of ["libc.so.6", "libssl.so.3"]) {
      expect(() => checkMusl(`0x01 (NEEDED) Shared library: [${lib}]`, headers)).toThrow(/NEEDED/);
    }
    expect(() => checkMusl(dynamic, `${headers}\n INTERP  0x31`)).toThrow(/INTERP/);
    expect(() => checkMusl("", "")).toThrow();
  });

  it("accepts only system linkage on Darwin", () => {
    const output = "squeal:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n";
    checkDarwin(
      `${output}\t/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0)`,
    );
    for (const library of [
      "/opt/homebrew/lib/a.dylib",
      "/usr/local/lib/a.dylib",
      "@rpath/a",
      "/usr/lib/libssl.dylib",
      "/usr/lib/../local/lib/a.dylib",
    ]) {
      expect(() => checkDarwin(`${output}\t${library} (compatibility version 1.0.0)`)).toThrow();
    }
    expect(() => checkDarwin("squeal:\n")).toThrow();
  });

  it("checks exact crate names in the normal tree", () => {
    const clean = "squeal-cli v0.0.0 (root)\nrustls v0.23.0\nring v0.17.14\n";
    checkCargoTree(clean);
    for (const name of ["openssl-sys", "native-tls", "aws-lc-rs", "tokio", "reqwest", "hyper"]) {
      expect(() => checkCargoTree(`${clean}${name} v1.0.0 (*)`)).toThrow(name);
    }
    expect(() => checkCargoTree("")).toThrow();
  });
});
