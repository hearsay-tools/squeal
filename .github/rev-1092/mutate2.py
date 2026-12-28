import pathlib,sys
root=pathlib.Path('.');m=sys.argv[1]
def edit(path,a,b):
 p=root/path;s=p.read_text();assert s.count(a)==1,(path,s.count(a));p.write_text(s.replace(a,b))
prefix='rust/crates/squeal-daemon/src/'
if m=='before': edit(prefix+'service/hooks/drive.rs','                        ctx.engine()?.look_if_missed();','                        // mutant: no wake request')
elif m=='boundary': edit(prefix+'service/hooks/drive/boundary.rs','        ctx.engine()?.look_if_missed();','        // mutant: no wake request')
elif m=='fast': edit(prefix+'service/hooks/drive/fast.rs','    if ctx.engine()?.look_if_missed()','    if false')
elif m=='never': edit(prefix+'registration/drive.rs','                self.mail.looked();','                // mutant: never clear request')
elif m=='early': edit(prefix+'registration/drive.rs','                later.hook(self.pool.now());\n            }\n            if later.tick','                later.hook(self.pool.now());\n                self.mail.looked();\n            }\n            if later.tick')
elif m=='wait': edit(prefix+'service/hooks/drive/fast.rs','        return step.pending(ctx, State::Fast(state), 25);','        // mutant: do not wait for missed listing')
elif m!='none': raise RuntimeError(m)
