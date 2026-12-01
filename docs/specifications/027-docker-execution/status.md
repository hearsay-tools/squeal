# 027 Docker execution: status

Stage: shipped (2026-11-27, landed on `main` across `0.1.642`, `0.1.643`, `0.1.644`, and `0.1.646`)
Started: 2026-11-26

## Decisions so far

- 2026-10-28, the human (spec 007 rows `007-57`, `007-58`, `007-59`, `007-60`): researched pytest-in-Docker (`007-pytest-runner/research/tests-in-docker.md`) against a PDM/PEP 582 project. Decided then to keep test processes on the host with reachable Compose services, defer container mode, and plan (not authorize) a per-batch slot env var (`007-60`).
- 2026-11-26, the human: asked to make sure Squeal can run the tests in `~/projects/saas-boilerplate` (`apptension/saas-boilerplate`), including tests that run in Docker today, and approved researching all Docker execution options (alongside a Jest runner adapter in spec 028).
- 2026-11-26, the coordinator (017fb3d3): opened spec 027 for research only (`research/README.md`, topic `docker-execution`), building on `007-pytest-runner/research/tests-in-docker.md` and the shipped Spec 021/026 remote runner-host seam. Dispatched `/researcher` on the standing researcher model (`claude`, `opus`, `high`). No product code or spec yet.
- 2026-11-26, wave 0 research `027-01` done (`research/docker-execution.md`, researcher `07c5893b`, `claude` `opus` `high`):
  - On `saas-boilerplate` (`caa46d26`; `packages/workers` has 1 test file, 2 tests): host `uv` + `-o env_override_existing_values=0` passes 68/71 sampled backend tests (3 Stripe webhook tests hardcode `http://stripemock:12111`) and 2/2 workers tests once its DB exists (`setup.py create_db` hardcodes `db`). Inside the container, 71/71 backend and 2/2 workers pass.
  - Option (C), `squeal runner-host` inside a long-lived container over `docker exec -i`, runs at host speed (5.8/9.0 s for 1/5 files vs 6.0/9.9 s host and 11.3/15.3 s per-batch `docker run` without a bytecode dir), works for pytest and `node:test`, eliminates path mapping with same-path bind mounts, and cleanly reaps its test process group on cancel, stdin EOF, client SIGKILL, and daemon SIGKILL. Blockers for (C): requires Node 22.19+ (`node:sqlite`, while `saas-boilerplate` images ship Node 20; mounted host Node fails without `libatomic.so.1` or on musl), and `saas-boilerplate`'s `/pkgs/.venv` editable install triggers pytest D2's outside-worktree refusal.
  - Parallel batches collide on Postgres (`test_backend` cold: 2/3 fail), Redis rate limits (4/6 fail + signup `Rate limit exceeded.`), and `workers_test` (6/9 fail); per-slot names (`TOX_PARALLEL_ENV`, per-slot Redis DB, per-slot workers DB) fix all three.
  - `compose run --pull never` still builds a missing image (`run` has no `--no-build`); root `dev:inode` proves a live bind mount against baked-in code; `--mount` refuses missing host paths where `-v` creates root-owned directories; `--no-cache` rebuilds produce new image IDs with identical packages.
  - Recommendation: (A) host + services + slot/env templating now for `saas-boilerplate`, (C) later as the general container mode, not (B). Awaiting human decisions before writing `spec.md`.
- 2026-11-26, the human: approved staging slot isolation + env templating (A) first then container runner-host (C) over `docker exec -i`; rejected mounting host Node binaries ("Node 20 is EOL; require Node 22.19+ in the image"); asked how CI result sharing works under container keying; asked to draft both Spec 027 and Spec 028.
- 2026-11-26, the coordinator (017fb3d3): drafted `spec.md` (D1 to D8, proposed rows `027-02` to `027-07`), including `keyMode: "build-content" | "image-id"` (D7).
- 2026-11-26, the human: set `"build-content"` as the default `keyMode` so CI sharing works out of the box across separate `docker build` runs (`"image-id"` stays opt-in), and asked whether Spec 027 composes with Agent37 VMs later (not in scope now; recorded as follow-up).
- 2026-11-26, the human: approved both Spec 027 and Spec 028 to start building, in parallel (`027 Wave 1 + 028 Wave 0`). Coordinator briefed `tasks/wave-1.md` (`027-02`, `027-03`) and dispatched Wave 1.
- 2026-11-27, shipped (`0.1.642` to `0.1.644` released in `squeal--v0.1.645`; Wave 4 `027-07` landed in `0.1.646` at `e1d92c55e`, review `028-jest-runner/reviews/0.1.646-r4.md` PASS). Live dogfooding on a throwaway copy of `saas-boilerplate` passed 73/73 Python tests (71 backend + 2 workers) across 3 parallel container slots with zero DB/Redis collisions, `--no-cache` rebuild cache reuse under `build-content`, and 0.53 s clean stop (`lessons.md`).
- 2026-12-01, D4 item 4 (spec 020 D20, row 020-75; the human through task 8e9f68fe: "A. Always incomplete"): the quality gate holds a container `nodeTest` entry out instead of running it on the host. Not built, and a candidate row for this spec: coverage on the container route and the gate running an entry in its managed container, so the gate and the daemon read each other's results.

## Open questions

1. Closed (`lessons.md`, row `027-07`): user-local `composeProject` and `networkOverride` in `~/.config/squeal/containers.json` are sufficient; parsing `.env` for `COMPOSE_PROJECT_NAME` is not needed.
