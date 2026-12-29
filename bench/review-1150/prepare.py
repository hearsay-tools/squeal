import pathlib, subprocess, sys

root=pathlib.Path.cwd()
side=sys.argv[1]
sha={"base":"f76c0b7563bea14a9287e96caa15ca6b89fd16a2", "head":"4ea102406a516ab6f31712dcbb4b03d8e3326f26"}[side]
subprocess.run(["git","checkout",sha,"--","rust"],check=True)
for path,src,decl in [
    ("rust/crates/squeal-daemon/src/inventory/tests.rs","inventory.rs","reviewer1150"),
    ("rust/crates/squeal-cli/tests/status_wait/mod.rs","daemon.rs","reviewer1150"),
]:
    p=root/path
    target=p.parent/decl if p.name!="mod.rs" else p.parent
    if p.name!="mod.rs": target=p.parent/"tests"
    target.mkdir(exist_ok=True)
    (target/(decl+".rs")).write_text((root/"bench/review-1150"/src).read_text())
    p.write_text(p.read_text()+f"\nmod {decl};\n")
print(f"SOURCE side={side} sha={sha}; exact Rust sources plus independent test-only injection")
