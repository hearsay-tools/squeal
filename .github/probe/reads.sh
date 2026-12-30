R=$PWD; W=$RUNNER_TEMP/above/tree; mkdir -p "$W/sub/deep" "$W/node_modules"; cd "$W"; git init -q .
ln -s "$R/node_modules/oxlint" node_modules/oxlint; ln -s "$R/node_modules/eslint" node_modules/eslint
for f in a.js sub/deep/b.jsx sub/deep/c.ts; do echo 'debugger; export const x = 1;' > $f; done
echo '{"private":true}' > package.json
all='"plugins":["react","unicorn","typescript","oxc","jsdoc","jest","vitest","jsx-a11y","nextjs","react-perf","promise","node","vue"],"categories":{"correctness":"warn","suspicious":"warn","pedantic":"warn","perf":"warn","style":"warn","restriction":"warn","nursery":"warn"}'
show() { grep -v 'resumed\|exited\|SIG' "$RUNNER_TEMP/t" | grep -o '"[^"]*"[^=]*= .*' | sed 's/^\("[^"]*"\).*= \(-1 E[A-Z]*\|[0-9]*\).*/\1 \2/;s/ [0-9]*$/ ok/' | grep -v "^\"$R\|/proc\|/sys\|/etc/ld\|/lib/\|/usr/\|/opt/\|/dev/\|^\"\"" | sed "s#$RUNNER_TEMP#T#" | sort | uniq -c; }
ox() { echo "== oxlint $1"; strace -f -s 400 -o "$RUNNER_TEMP/t" -e trace=%file,getdents64,readlink node "$W/node_modules/oxlint/bin/oxlint" --format json --threads 1 -- a.js sub/deep/b.jsx sub/deep/c.ts | tail -5 | cut -c1-200; show; }
ox "no config anywhere"
echo "{$all}" > .oxlintrc.json; ox "root config, every native plugin but import, every category"
echo '{"rules":{"no-debugger":"off"}}' > sub/.oxlintrc.json; ox "and a nested one"
echo 'import "./dep.js"; export default {meta:{name:"p"},rules:{r:{create(){return {}}}}};' > plugin.mjs; echo '1;' > dep.js
echo '{"jsPlugins":["./plugin.mjs"],"rules":{"p/r":"error"}}' > .oxlintrc.json; rm sub/.oxlintrc.json; ox "root config with a JS plugin"
echo '{"plugins":["import"],"rules":{"import/no-cycle":"error"}}' > .oxlintrc.json; ox "import plugin"
echo "== ignore files, named paths"; echo '{}' > .oxlintrc.json
files() { node node_modules/oxlint/bin/oxlint --format json -- a.js sub/deep/c.ts | grep -o '"number_of_files": *[0-9]*'; }
echo none; files; echo 'a.js' > .gitignore; echo .gitignore; files; rm .gitignore; echo 'a.js' > .git/info/exclude; echo info/exclude; files; : > .git/info/exclude
echo 'a.js' > .ignore; echo .ignore; files; rm .ignore; echo 'a.js' > .eslintignore; echo .eslintignore; files; rm .eslintignore; echo 'c.ts' > sub/deep/.eslintignore; echo nested .eslintignore; files; rm sub/deep/.eslintignore
echo 'tree' > ../.gitignore; echo above .gitignore; files; echo 'a.js' > ../.eslintignore; echo above .eslintignore; files; rm ../.gitignore ../.eslintignore
echo "== config above the root"; one() { node node_modules/oxlint/bin/oxlint --format json -- a.js | grep -c no-debugger; }
echo '{"rules":{"no-debugger":"error"}}' > .oxlintrc.json; echo '{"rules":{"no-debugger":"off"}}' > ../.oxlintrc.json; echo "with root config: $(one)"; rm .oxlintrc.json; echo "without: $(one)"
echo '{"rules":{"no-debugger":"error"}}' > sub/.oxlintrc.json; echo "nested only, a.js: $(one)"; rm ../.oxlintrc.json
cat > e.mjs <<'E'
import {createRequire} from 'node:module'; const {ESLint}=createRequire(process.cwd()+'/x.js')('eslint');
const e=new ESLint(); for (const f of ['a.js','sub/deep/d.js']) { try { const r=await e.lintText('debugger;',{filePath:f}); console.log(f,ESLint.version,JSON.stringify(r[0].messages.map(m=>m.ruleId))); } catch (x) { console.log(f,String(x).split('\n')[0]); } }
E
es() { echo "== eslint $1"; strace -f -s 400 -o "$RUNNER_TEMP/t" -e trace=%file node e.mjs; show; }
es "no config"; echo "export default [{rules:{'no-debugger':'error'}}];" > eslint.config.mjs; es "root config"
echo "export default [{rules:{'no-debugger':'off'}}];" > ../eslint.config.mjs; echo above too; node e.mjs; rm eslint.config.mjs; echo above only; node e.mjs
