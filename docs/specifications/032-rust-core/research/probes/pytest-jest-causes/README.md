# Probes: causes of 731, 732, 736 and 737

Throwaway scripts of [pytest-jest-causes.md](../../pytest-jest-causes.md). They run on a boat.dev sandbox, never on the shared host. They use `project.mjs` and `side.mjs` of `bench/runners/`, so all files go into one directory.

Setup on the sandbox, in the home directory: the files of `bench/runners/` and of this directory in `in/`, with `beta.tar.gz` (the release archive of the beta) and `stable.tgz` (`git archive --format=tar.gz squeal--v0.1.812 plugins/claude-code`). Then the part of `bench/runners/sandbox.sh` before `echo READY`, called with `60 pytest docker-pytest`: it installs Node 26.13.0, Vitest 5.0.3, Jest 30.2.0, uv and the image with pytest 9.2.0. Then `mkdir -p results`.

| Script | What it shows |
| --- | --- |
| `die.mjs <stable\|beta> <install> <vitest\|jest\|node-test\|pytest> <out.json> [docker]` | Three test files; the second one kills its process (`MODE=kill`), never ends (`MODE=hang`, limit 12 s) or never ends and Squeal is stopped (`MODE=stop`). It records `run --all`, the status and the store. |
| `two.mjs <stable\|beta> <install> <runner> <files> <out.json> [docker]` | Two worktrees at one commit: the stored keys of both, the results that could be taken over, and what the second one has. `TWEAK` makes the cases where nothing may be taken over. |
| `go.sh` | Starts `two.mjs` with a time limit. |

`<install>` is `/home/user/beta` or `/home/user/stable/plugins/claude-code`.
