# Throwaway (spec 018 research pytest-ci-keys). Dumps, as JSON, the inputs Squeal 0.1.782's pytest
# environment hash reads (src/runners/pytest/environment/hash.ts, fingerprint.ts, interpreter.ts), with
# the worktree root replaced by <worktree> as `portablePaths` does, plus extra build facts a narrower key
# could use. Usage: python3 -I inputs.py <worktree root> <env dir>   (run with any Python; it starts the
# env's interpreter with -I -S, as interpreter.ts does).
import json, os, re, subprocess, sys

root, env = (os.path.abspath(p) for p in sys.argv[1:3])
roots = sorted({root, os.path.realpath(root)}, key=len, reverse=True)
pat = re.compile("(" + "|".join(map(re.escape, roots)) + r")(?=[/\"'\s]|$)")
portable = lambda t: pat.sub("<worktree>", t)
py = os.path.join(env, "bin", "python")
q = ("import sys,json,sysconfig,platform;v=sysconfig.get_config_vars();"
     "print(json.dumps({'version':sys.version,'implementation':sys.implementation.name,"
     "'cacheTag':sys.implementation.cache_tag,'hexversion':sys.hexversion,"
     "'soabi':v.get('SOABI'),'multiarch':v.get('MULTIARCH'),'gil_disabled':v.get('Py_GIL_DISABLED'),"
     "'debug':v.get('Py_DEBUG'),'enable_shared':v.get('Py_ENABLE_SHARED'),'cc':v.get('CC'),"
     "'config_args':v.get('CONFIG_ARGS'),'platform':sysconfig.get_platform(),'libc':platform.libc_ver(),"
     "'maxunicode':sys.maxunicode,'float_repr':sys.float_repr_style,'byteorder':sys.byteorder,"
     "'prefix':sys.base_prefix}))")
info = json.loads(subprocess.run([py, "-I", "-S", "-c", q], capture_output=True, text=True, env={}).stdout)
cfg_text = open(os.path.join(env, "pyvenv.cfg")).read() if os.path.exists(os.path.join(env, "pyvenv.cfg")) else None
cfg = {}
for line in (cfg_text or "").splitlines():
    if "=" in line:
        k, v = line.split("=", 1); cfg[k.strip().lower()] = v.strip()
m = re.match(r"(\d+)\.(\d+)", cfg.get("version_info", cfg.get("version", "")))
site = os.path.join(env, "lib", f"python{m.group(1)}.{m.group(2)}", "site-packages") if m else None
entries = sorted(e for e in os.listdir(site) if e != "__pycache__") if site and os.path.isdir(site) else []
pth = [[e, portable(open(os.path.join(site, e)).read())] for e in entries if e.endswith(".pth") and not e.startswith(".")]
direct = []
installers = {}
for e in entries:
    if e.endswith(".dist-info"):
        d = os.path.join(site, e, "direct_url.json")
        if os.path.exists(d): direct.append([e, portable(open(d).read())])
        i = os.path.join(site, e, "INSTALLER")
        installers[e] = open(i).read().strip() if os.path.exists(i) else None
print(json.dumps({
    "hash": {  # what hash.ts encodes (editable-in-worktree versions left as they are here)
        "realPath": portable(os.path.realpath(py)), "version": info["version"],
        "implementation": info["implementation"], "cacheTag": info["cacheTag"],
        "pyvenvCfg": None if cfg_text is None else portable(cfg_text),
        "siteEntries": entries, "pth": pth, "directUrls": direct},
    "files": {".venv/pyvenv.cfg (raw)": cfg_text} if env.startswith(root + os.sep) else {},
    "extra": {k: v for k, v in info.items() if k not in ("version", "implementation", "cacheTag")},
    "pyvenvFields": cfg, "installers": installers}, indent=1, sort_keys=True))
