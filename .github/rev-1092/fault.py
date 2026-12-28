# Throwaway probe only. No fault is active until an external marker is created.
import pathlib,sys
root=pathlib.Path(sys.argv[1])
p=root/'src/core/runner-host/host.ts'
s=p.read_text()
s='import { existsSync as rvExists, readFileSync as rvRead, appendFileSync as rvAppend } from "node:fs";\nimport { dirname as rvDir, basename as rvBase, join as rvJoin } from "node:path";\n'+s
needle='  const answer = async (id: number, method: string, args: readonly unknown[]) => {\n'
assert s.count(needle)==1
s=s.replace(needle,needle+'''    if (method === "testFiles" || method === "enumerate") {
      const marker = rvJoin(rvDir(process.cwd()), "fault-" + rvBase(process.cwd()));
      if (rvExists(marker)) {
        const mode = rvRead(marker, "utf8").trim();
        rvAppend(marker + ".entered", `${process.pid} ${method} ${Date.now()}\\n`);
        if (mode === "kill") process.exit(71);
        if (mode === "slow") await new Promise(resolve => setTimeout(resolve, 5000));
        if (mode === "hang") while (rvExists(marker)) await new Promise(resolve => setTimeout(resolve, 100));
      }
    }
''')
p.write_text(s)
