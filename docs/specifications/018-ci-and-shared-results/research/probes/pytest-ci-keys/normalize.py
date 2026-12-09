# Throwaway (spec 018 research pytest-ci-keys): which inputs.py dumps would key equal under candidate
# normalizations of the pytest environment hash. Prints a matrix: variant x level -> equal to the first.
#   N0  today: hash.ts inputs plus `files`' raw .venv/pyvenv.cfg
#   N1  no paths, no installer-version noise: the interpreter by its build (sys.version, implementation,
#       cache tag, SOABI, sysconfig platform) not its path; pyvenv.cfg by `include-system-site-packages`
#       only; direct_url.json as canonical JSON; pyvenv.cfg out of `files`
#   N2  N1, and installer-only entries out: `_virtualenv.pth`/`.py` (uv's venv shim), `pip`, `pip-*.dist-info`
#   N3  N2, and the interpreter by version number only (major.minor.patch, implementation, SOABI)
# Usage: python3 normalize.py <first.json> <other.json>...
import json, re, sys
INSTALLER_ONLY = re.compile(r"^(_virtualenv\.(pth|py)|pip|pip-[^-]+\.dist-info)$")
def level(d, n):
    h, x = d["hash"], d["extra"]
    if n == 0:
        return [h, d["files"]]
    cfg = d["pyvenvFields"]
    interp = [h["version"], h["implementation"], h["cacheTag"], x["soabi"], x["platform"]]
    if n >= 3:
        interp = [h["version"].split()[0], h["implementation"], x["soabi"], x["platform"]]
    entries, pth = h["siteEntries"], h["pth"]
    if n >= 2:
        entries = [e for e in entries if not INSTALLER_ONLY.match(e)]
        pth = [p for p in pth if not INSTALLER_ONLY.match(p[0])]
    direct = [[n_, json.dumps(json.loads(t), sort_keys=True)] for n_, t in h["directUrls"]]
    return [interp, cfg.get("include-system-site-packages", "false").lower(), entries, pth, direct]
first = json.load(open(sys.argv[1]))
print("variant".ljust(16), *(f"N{n}".ljust(6) for n in range(4)))
for p in sys.argv[2:]:
    d = json.load(open(p))
    name = p.rsplit("inputs-", 1)[-1].removesuffix(".json")
    print(name.ljust(16), *(("equal" if level(first, n) == level(d, n) else "differ").ljust(6) for n in range(4)))
