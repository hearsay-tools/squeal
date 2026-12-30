import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";

// Exercise the verdicts without importing the trial's argument parser or claiming the host lock.
function verdict(code: string) {
  return execFileSync(
    "python3",
    [
      "-B",
      "-c",
      `
import sys, types
sys.path.insert(0, 'bench/beta-check')
sys.modules['observe'] = types.ModuleType('observe')
def check(ok, why):
    if not ok: raise AssertionError(why)
sys.modules['observe'].check = check
from load import *
${code}`,
    ],
    { encoding: "utf8" },
  ).trim();
}

it("rejects even a transient complete short list, but allows discovery to catch up", () => {
  expect(
    verdict(`
for complete in (False, True):
    try:
        print(whole(dict(complete=complete, testFiles=[{}], verdict=dict(testFiles=1)), 2622))
    except AssertionError: print('short')
`),
  ).toBe("False\nshort");
});
