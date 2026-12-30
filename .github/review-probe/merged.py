import os,sys,pathlib,json
p=pathlib.Path(__file__).with_name('explain.py');s=p.read_text();exec(s[:s.index("if os.environ['PART']=='explain-mac':")])
for seed in [1173,5927,8101]:catch('merged-random-'+str(seed),lambda seed=seed:random_series('head',seed))
for kind in ['timestamp','absent','unmade','folder','import','helper','unnamed','mixed']:catch('merged-'+kind,lambda kind=kind:neighbour('head',kind))
catch('merged-node',lambda:neighbour('head','timestamp','node'))
catch('merged-created-output',lambda:missing('head',True,False))
catch('merged-declared-unmade',lambda:missing('head',True,True))
(OUT/'merged-results.json').write_text(json.dumps({'rows':rows,'errors':errors},indent=2));sys.exit(bool(errors))
