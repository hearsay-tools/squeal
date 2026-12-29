import pathlib,subprocess,re,json
P=pathlib.Path('.review-1119')
BASE='faf18dc85631dd564f48307eed5e327fcfb63220'
HEAD='3cdaba7611a7710e1aeb5da43a439e4478480341'
for name,ref in [('base',BASE),('head',HEAD)]:
 s=subprocess.check_output(['git','show',ref+':rust/crates/squeal-daemon/src/service/cleaner/aging/rules.rs'],text=True)
 due=re.search(r'pub\(super\) const RESULTS: Rule = Rule \{.*?due: "(.*?)",\n    delete:',s,re.S).group(1)
 (P/(name+'.sql')).write_text('SELECT ('+due+')')
s=subprocess.check_output(['git','show','squeal--v0.1.812:src/core/store/prune-unused.ts'],text=True)
due=re.search(r'export const PRUNABLE_BY_KEY = `(.*?)`;',s,re.S).group(1).replace('recorded_at < ?','recorded_at < ?1')
(P/'stable.sql').write_text('SELECT NOT EXISTS(SELECT 1 FROM results WHERE key=?3 AND NOT ('+due+'))')
print(json.dumps({'base':BASE,'head':HEAD,'stable':subprocess.check_output(['git','rev-parse','squeal--v0.1.812^{commit}'],text=True).strip()}))
