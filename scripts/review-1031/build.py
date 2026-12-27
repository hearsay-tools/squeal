import subprocess,pathlib,json
r=pathlib.Path.cwd();o=r/'review-1031-bins';o.mkdir(exist_ok=True)
base='9c9420acff5296a5327ab3f65009a4b7ca8085a2';head='c63ae7fa71d569409ede4efa0fde57c59592dc36'
subprocess.run(['git','fetch','--depth=1','origin',base],check=True)
paths=subprocess.check_output(['git','diff','--name-only',base,head,'--','rust'],text=True).splitlines();paths=[p for p in paths if '/src/' in p and p.endswith('.rs')]
original={p:(r/p).read_bytes() for p in paths}
for leg in ['base','head']:
 for p in paths:(r/p).write_bytes(subprocess.check_output(['git','show',base+':'+p]) if leg=='base' else original[p])
 for package,kind,name in [('squeal-cli','--bin','squeal'),('squeal-daemon','--example','review_1031_oracle')]:
  subprocess.run(['cargo','build','--release','--locked','-j','4','-p',package,kind,name],cwd=r/'rust',check=True)
  path=r/'rust/target/release'/('examples/'+name if kind=='--example' else name)
  dest=o/(leg+('-oracle' if kind=='--example' else '-squeal'));dest.write_bytes(path.read_bytes());dest.chmod(0o755)
subprocess.run(['git','diff','--exit-code','--',*paths],check=True)
(o/'sources.json').write_text(json.dumps(dict(base=base,head=head,reversed=paths),indent=2))
