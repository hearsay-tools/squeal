import { chmodSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { daemonProcess } from "../../ps/fixture-stores.js";
import { machine } from "./cases-snapshot.js";
import { smallHost } from "./cases-window.js";
import { Host, plain, put } from "./common.js";
import { type Built, envUnder, type SnapshotCase } from "./host.js";

/*
 * Row 032-23: what the command reads by the user's places. `claude-installs`:
 * the version Claude Code loads (`claudeLoaded`), from the
 * `installed_plugins.json` beside each daemon's script; every daemon is
 * 0.1.100 in a folder that is no repository, so its `older` flag names that
 * version, or `unknown` says none can be read. The `machines-*` cases: the
 * small host's daemon has a remote runner host on `box`, which
 * `remote-machines.json` cannot name: the file is missing (its
 * `XDG_STATE_HOME` relative, so it is under `HOME`), unreadable, not JSON,
 * of another version, or without a machine list. The relative case also
 * has a relative `XDG_RUNTIME_DIR` and `XDG_CONFIG_HOME`: the user config
 * under `HOME` sets three slots.
 */

const DAEMON = "0.1.100";

/** Daemon `pid` of a Claude Code install of `marketplace` under `<home>/.claude/plugins`. */
function claudeDaemon(h: Host, pid: number, home: string, marketplace: string, root: string): void {
  const script = put(
    h.base,
    `${home}/.claude/plugins/cache/${marketplace}/squeal/${DAEMON}/dist/cli/squeal.mjs`,
    "// squeal\n",
  );
  h.process(daemonProcess({ pid, root, script, ageS: 600 }));
}

function claudeInstalls(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  const plainRoot = join(base, "plain");
  mkdirSync(plainRoot);
  const entry = (scope: string | null, version: string | null, projectPath?: string) => ({
    scope,
    version,
    ...(projectPath === undefined ? {} : { projectPath }),
    installPath: "/opt/squeal",
  });
  const plugins = {
    // Passed over: no entry, a null version, a null scope, another project, local scope.
    "squeal@mixed": [
      "squeal",
      entry("user", null),
      entry(null, "0.1.400"),
      entry("project", "0.1.400", join(base, "other")),
      entry("local", "0.1.400"),
      entry("project", "0.1.500", plainRoot),
      entry("user", "0.1.600"),
    ],
    "squeal@object": { scope: "user", version: "0.1.400" },
    "squeal@pre": [entry("user", "0.2.0-rc.1")],
    "squeal@project-first": [entry("project", "0.1.400", plainRoot), entry("user", "0.1.300")],
  };
  put(base, "home/.claude/plugins/installed_plugins.json", JSON.stringify({ plugins }));
  // Project scope for its own root: 0.1.500.
  claudeDaemon(h, 6300, "home", "mixed", plainRoot);
  // A relative root: no project entry is its own, and the user entry is 0.1.600.
  claudeDaemon(h, 6301, "home", "mixed", "plain");
  claudeDaemon(h, 6302, "home", "object", plainRoot);
  claudeDaemon(h, 6303, "home", "absent", plainRoot);
  // A pre-release is never newer.
  claudeDaemon(h, 6304, "home", "pre", plainRoot);
  claudeDaemon(h, 6305, "home", "project-first", plainRoot);
  // Files of other homes: a list, `plugins` a list, not JSON.
  put(base, "home2/.claude/plugins/installed_plugins.json", "[]");
  claudeDaemon(h, 6310, "home2", "hearsay", plainRoot);
  put(base, "home3/.claude/plugins/installed_plugins.json", JSON.stringify({ plugins: [] }));
  claudeDaemon(h, 6311, "home3", "hearsay", plainRoot);
  put(base, "home4/.claude/plugins/installed_plugins.json", "{");
  claudeDaemon(h, 6312, "home4", "hearsay", plainRoot);
  return { cwd: base, roots: ["plain"], locks: h.locks };
}

/** The small host whose daemon 800 has a remote runner host on `box`, and the machines file `text` of `alpha`'s id. */
function remoteHost(base: string, places: PsPlaces, text: (id: string) => string): Built {
  const built = smallHost(base, places);
  built.h.process(
    plain(961, 800, {
      pgid: 800,
      comm: "ssh",
      ageS: 500,
      cmdline: ["/usr/bin/ssh", "-T", "box", "node squeal.mjs runner-host /r --runner vitest"],
    }),
  );
  put(base, "state/squeal/remote-machines.json", text(built.alpha.id));
  return built;
}

const box = (id: string) => machine("agent37", "agent37:vm:abc", id, "box", "awake");
/** A machines file of version `v` whose machines are `list`'s, of `alpha`'s id. */
const tracked =
  (v: unknown, list: (box: object) => unknown) =>
  (id: string): string =>
    JSON.stringify({ v, machines: list(box(id)) });
const one = (m: object) => [m];

export const PLACES_CASES: readonly SnapshotCase[] = [
  { name: "claude-installs", argv: ["--json"], build: claudeInstalls },
  {
    name: "machines-missing-relative-dirs",
    argv: ["--json"],
    build: (base, places) => {
      // A file that names `box`, where the relative `XDG_STATE_HOME` would put it.
      const built = remoteHost(base, places, tracked(1, one));
      put(base, "home/.config/squeal/config.json", JSON.stringify({ capacity: { hostSlots: 3 } }));
      put(base, "cfg/squeal/config.json", JSON.stringify({ capacity: { hostSlots: 5 } }));
      const env = {
        ...envUnder(base),
        XDG_RUNTIME_DIR: "run",
        XDG_CONFIG_HOME: "cfg",
        XDG_STATE_HOME: "state",
      };
      return { ...built, env };
    },
  },
  {
    name: "machines-unreadable",
    argv: ["--json"],
    build: (base, places) => {
      const built = remoteHost(base, places, tracked(1, one));
      chmodSync(join(base, "state/squeal/remote-machines.json"), 0);
      return built;
    },
  },
  {
    name: "machines-not-json",
    argv: ["--json"],
    build: (base, places) => remoteHost(base, places, () => "{"),
  },
  {
    name: "machines-other-version",
    argv: ["--json"],
    build: (base, places) => remoteHost(base, places, tracked(2, one)),
  },
  {
    name: "machines-not-a-list",
    argv: ["--json"],
    build: (base, places) =>
      remoteHost(
        base,
        places,
        tracked(1, (m) => ({ box: m })),
      ),
  },
];
