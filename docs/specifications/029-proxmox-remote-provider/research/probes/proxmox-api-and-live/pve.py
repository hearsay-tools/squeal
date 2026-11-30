# Throwaway (029 proxmox-api-and-live). Runs ON the lab management LXC, fed on ssh's stdin:
#   ssh pve2-ops 'cd /root/pve2-lab && python3 - <ops-json>' < pve.py
# It reuses the lab's stdlib API client (lib/pve2api.py), which reads the pool token itself;
# this script never reads, prints or stores the token. Each op prints one JSON line with its
# wall time measured next to the API. Ops (a JSON list), "$name" substitutes a saved value:
#   {"op":"call","m":"POST","p":"/nodes/pve2/qemu/116/clone","a":{...},"wait":1,"save":"x"}
#   {"op":"nextid","save":"vmid"}            GET /cluster/nextid
#   {"op":"ip","kind":"qemu|lxc","vmid":"$vmid","timeout":300}   poll until an IPv4 shows
#   {"op":"mem"}                             node memory used (GiB) and pool guests running
#   {"op":"sleep","s":5}
#   {"op":"race","p":".../clone","n":2,"a":{...},"ids":[..]}  n concurrent clones, same newid (or ids[i])
#   {"op":"abort","p":"...clone","a":{...},"after":2}   start a task, DELETE it after N s, report
import json
import os
import sys
import threading
import time
import urllib.parse

sys.path.insert(0, os.path.join(os.getcwd(), "lib"))
from pve2api import NODE, ApiError, Client  # noqa: E402

api = Client()
saved = {}


def sub(v):
    if isinstance(v, str):
        for k, x in saved.items():
            v = v.replace("$" + k, str(x))
        return v
    if isinstance(v, dict):
        return {k: sub(x) for k, x in v.items()}
    if isinstance(v, list):
        return [sub(x) for x in v]
    return v


def out(**o):
    print(json.dumps(o), flush=True)


def task(upid, timeout=900):
    """Poll a UPID; returns (exitstatus, ms, polls)."""
    t = time.monotonic()
    path = f"/nodes/{NODE}/tasks/{urllib.parse.quote(upid, safe='')}/status"
    polls = 0
    while time.monotonic() - t < timeout:
        st = api.call("GET", path)
        polls += 1
        if st.get("status") == "stopped":
            return st.get("exitstatus"), round((time.monotonic() - t) * 1000), polls
        time.sleep(0.25)
    return "timeout", round((time.monotonic() - t) * 1000), polls


def tasklog(upid, limit=30):
    path = f"/nodes/{NODE}/tasks/{urllib.parse.quote(upid, safe='')}/log"
    try:
        return [x["t"] for x in api.call("GET", path, {"limit": limit})]
    except ApiError as e:
        return [f"log unreadable: {e}"]


def run(op):
    kind = op["op"]
    t0 = time.monotonic()
    if kind == "call":
        try:
            r = api.call(op["m"], op["p"], op.get("a"))
        except ApiError as e:
            return out(op=kind, m=op["m"], p=op["p"], error=f"HTTP {e.status}: {e.message}",
                       ms=round((time.monotonic() - t0) * 1000))
        callms = round((time.monotonic() - t0) * 1000)
        rec = {"op": kind, "m": op["m"], "p": op["p"], "callMs": callms}
        if op.get("wait") and isinstance(r, str) and r.startswith("UPID:"):
            status, tms, polls = task(r)
            rec.update(upid=r, exit=status, taskMs=tms, totalMs=callms + tms, polls=polls)
            if status != "OK" or op.get("log"):
                rec["log"] = tasklog(r)
        else:
            rec["data"] = r if op.get("show", True) else "(hidden)"
        if op.get("save"):
            saved[op["save"]] = r
        return out(**rec)
    if kind == "nextid":
        r = int(api.call("GET", "/cluster/nextid", op.get("a")))
        saved[op.get("save", "vmid")] = r
        return out(op=kind, vmid=r, ms=round((time.monotonic() - t0) * 1000))
    if kind == "ip":
        vmid, typ = op["vmid"], op["kind"]
        p = f"/nodes/{NODE}/{typ}/{vmid}" + ("/agent/network-get-interfaces" if typ == "qemu" else "/interfaces")
        errors, last = {}, None
        while time.monotonic() - t0 < op.get("timeout", 300):
            try:
                last = api.call("GET", p)
                ifaces = last.get("result", []) if typ == "qemu" else (last or [])
                ips = []
                for i in ifaces:
                    if typ == "qemu":
                        for a in i.get("ip-addresses", []):
                            ips.append((i.get("name"), a.get("ip-address-type"), a.get("ip-address")))
                    else:
                        if i.get("inet"):
                            ips.append((i.get("name"), "ipv4", i["inet"]))
                        if i.get("inet6"):
                            ips.append((i.get("name"), "ipv6", i["inet6"]))
                v4 = [x for x in ips if x[1] == "ipv4" and x[0] != "lo" and not x[2].startswith("127.")]
                if v4:
                    saved["ip"] = v4[0][2].split("/")[0]
                    return out(op=kind, vmid=vmid, ms=round((time.monotonic() - t0) * 1000), ip=saved["ip"],
                               all=ips, errors=errors)
            except ApiError as e:
                key = e.message[:120]
                errors[key] = errors.get(key, 0) + 1
            time.sleep(0.5)
        return out(op=kind, vmid=vmid, ms=round((time.monotonic() - t0) * 1000), ip=None, errors=errors,
                   last=last)
    if kind == "mem":
        n = api.call("GET", f"/nodes/{NODE}/status")
        running = [(m["vmid"], m.get("type"), m.get("status"), round(m.get("mem", 0) / 2**20))
                   for m in api.pool_guests() if m.get("status") == "running"]
        return out(op=kind, usedGiB=round(n["memory"]["used"] / 2**30, 2), totalGiB=round(n["memory"]["total"] / 2**30, 1),
                   cpus=n.get("cpuinfo", {}).get("cpus"), model=n.get("cpuinfo", {}).get("model"),
                   pveversion=n.get("pveversion"), kversion=n.get("kversion"), poolRunningMiB=running,
                   ksm=n.get("ksm"))
    if kind == "sleep":
        time.sleep(op["s"])
        return None
    if kind == "race":
        results = [None] * op["n"]
        barrier = threading.Barrier(op["n"])

        def one(i):
            barrier.wait()
            t = time.monotonic()
            try:
                a = dict(op["a"])
                if op.get("ids"):
                    a["newid"] = op["ids"][i]
                upid = api.call("POST", op["p"], a)
                st, tms, _ = task(upid)
                results[i] = {"upid": upid, "exit": st, "ms": round((time.monotonic() - t) * 1000),
                              "log": tasklog(upid, 8) if st != "OK" else None}
            except ApiError as e:
                results[i] = {"error": f"HTTP {e.status}: {e.message}", "ms": round((time.monotonic() - t) * 1000)}

        ts = [threading.Thread(target=one, args=(i,)) for i in range(op["n"])]
        [x.start() for x in ts]
        [x.join() for x in ts]
        return out(op=kind, p=op["p"], results=results)
    if kind == "abort":
        upid = api.call("POST", op["p"], op["a"])
        time.sleep(op.get("after", 2))
        stopped = None
        try:
            api.call("DELETE", f"/nodes/{NODE}/tasks/{urllib.parse.quote(upid, safe='')}")
            stopped = "ok"
        except ApiError as e:
            stopped = f"HTTP {e.status}: {e.message}"
        st, tms, _ = task(upid, 120)
        return out(op=kind, upid=upid, stop=stopped, exit=st, afterStopMs=tms, log=tasklog(upid, 40))
    raise SystemExit(f"unknown op {kind}")


for op in json.loads(sys.argv[1]):
    run(sub(op))
