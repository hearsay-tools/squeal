#!/usr/bin/env python3
"""Paired default-setting small-edit timing, on one disposable GitHub runner.

Each size runs both exact release binaries sequentially. Actual status and hook
responses determine timings; a missing result remains missing. No added load
delay, coverage override, worker override, or tier override.
"""
import argparse
import concurrent.futures
import json
from pathlib import Path
import time

from probe import Trial, SetupError


class Performance(Trial):
    def prepare(self):
        self.git("init", "-q")
        self.git("config", "user.name", "Squeal review probe")
        self.git("config", "user.email", "probe@example.invalid")
        self.write(".gitignore", "node_modules/\n")
        self.write("package.json", json.dumps(dict(name="review-1076-small", private=True, type="module")))
        (self.root / "node_modules").symlink_to(self.source / "node_modules", target_is_directory=True)
        self.write("vitest.config.mjs", "export default {test:{include:['test/*.test.mjs']}};\n")
        self.write("squeal.config.json", "{}\n")
        for module in ["one", "twenty"]:
            self.write(f"src/{module}.mjs", "export const value=0;\n")
        self.names = {}
        for i in range(self.opt.files):
            module = "one" if i == 0 else "twenty" if i <= 20 else None
            name = "one" if i == 0 else "twenty" if i == 1 else f"t{i:03}"
            path = f"test/{name}.test.mjs"
            self.names[i] = path
            load = f"import {{value}} from '../src/{module}.mjs';" if module else "const value=0;"
            self.write(path, f"import {{it,expect}} from 'vitest';{load}it('probe-{i:03}',()=>expect(value).toBe(0));\n")
        self.git("add", ".")
        self.git("commit", "-qm", "plain generated performance fixture")
        self.baseline = self.truth("fixture-check")
        if len(self.baseline) != self.opt.files or set(self.baseline.values()) != {"pass"}:
            raise SetupError("plain performance fixture did not pass")
        for module, ids in [("one", [0]), ("twenty", range(1, 21))]:
            self.write(f"src/{module}.mjs", "export const value=1;\n")
            truth = self.truth(f"oracle-{module}")
            expected = {self.names[i] for i in ids}
            if {p for p, v in truth.items() if v == "fail"} != expected:
                raise SetupError(f"plain oracle did not fail exactly {module}'s tests")
            self.write(f"src/{module}.mjs", "export const value=0;\n")
        self.hook("session-start", "SessionStart")
        self.run("start")
        warm = self.run("warmup", timeout=125)
        if warm["code"] != 0 or not self.await_current(self.baseline):
            raise SetupError("performance fixture did not warm up")

    def readable(self, selected, verdict, began, end):
        first = None
        all_at = None
        while time.monotonic() < end:
            p = self.run("status", "--json", ".", timeout=5, log=False)
            try:
                j = json.loads(p["stdout"])
                files = j["selection"]["testFiles"]
            except (ValueError, KeyError, TypeError):
                self.record("invalid-status", result=p)
                continue
            right = [f["path"] for f in files if f["path"] in selected and f["state"] == "current" and f.get("verdict") == verdict]
            elapsed = (time.monotonic() - began) * 1000
            if right and first is None:
                first = elapsed
                self.record("first-readable", ms=first, files=right, revision=j.get("revision"))
            if len(right) == len(selected):
                all_at = elapsed
                self.record("all-readable", ms=all_at, files=right, revision=j.get("revision"))
                break
            time.sleep(.1)
        return dict(firstReadableMs=first, allReadableMs=all_at)

    def told_at(self, ids, verdict, began, end):
        while time.monotonic() < end:
            self.hook("post-tool-batch", "PostToolBatch")
            with self.lock:
                packet = self.packets[-1]
            if any(v == verdict.upper() and int(i) in ids for v, i in packet["told"]):
                elapsed = (time.monotonic() - began) * 1000
                self.record("first-told", ms=elapsed, told=packet["told"])
                return elapsed
            time.sleep(.1)
        return None

    def measure(self):
        try:
            self.prepare()
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                for module, ids in [("one", {0}), ("twenty", set(range(1, 21)))]:
                    selected = {self.names[i] for i in ids}
                    for n in range(30):
                        self.round = n
                        self.phase = module
                        mode = 1 if n % 2 == 0 else 0
                        verdict = "fail" if mode else "pass"
                        began = time.monotonic()
                        self.write(f"src/{module}.mjs", f"export const value={mode}; // edit {n}\n")
                        end = began + 10
                        read = pool.submit(self.readable, selected, verdict, began, end)
                        told = pool.submit(self.told_at, ids, verdict, began, end)
                        result = dict(module=module, edit=n, verdict=verdict,
                                      **read.result(), firstToldMs=told.result())
                        self.results.append(result)
                        self.record("timing", **result)
                        self.save_performance()
                        time.sleep(max(0, end - time.monotonic()))
            final = self.truth("final")
            if final != self.baseline:
                raise SetupError("final plain oracle differs from baseline")
        finally:
            self.run("stop")
            self.save_performance()

    def save_performance(self):
        (self.out / "performance.json").write_text(json.dumps(dict(
            version=self.opt.version, files=self.opt.files, results=self.results), indent=2))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--source", required=True)
    p.add_argument("--base-binary", required=True)
    p.add_argument("--head-binary", required=True)
    p.add_argument("--files", type=int, choices=[60, 400], required=True)
    p.add_argument("--out", required=True)
    args = p.parse_args()
    order = ["base", "head"] if args.files == 60 else ["head", "base"]
    for version in order:
        options = argparse.Namespace(source=args.source, binary=getattr(args, version + "_binary"),
                                     out=str(Path(args.out) / version), files=args.files,
                                     version=version, shard=0, kill_window_ms=0)
        trial = Performance(options)
        try:
            trial.measure()
        except Exception as error:
            trial.record("driver-error", type=type(error).__name__, error=str(error))
            raise


if __name__ == "__main__":
    main()
