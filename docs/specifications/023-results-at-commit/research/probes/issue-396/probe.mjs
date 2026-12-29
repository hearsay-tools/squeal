// Throwaway source-function probe; no daemon, install, test runner or store writes.
import { registerHooks } from 'node:module';
import { existsSync } from 'node:fs';
registerHooks({resolve(specifier, context, next) {
  if (specifier.startsWith('.') && specifier.endsWith('.js') && context.parentURL) {
    const candidate = new URL(specifier.slice(0, -3) + '.ts', context.parentURL);
    if (existsSync(candidate)) return next(candidate.href, context);
  }
  return next(specifier, context);
}});
const root = new URL('../../../../../..' + '/', import.meta.url);
const { verdictOf, NOT_RUN_BUDGET } = await import(new URL('src/core/proof/verdict.ts', root));
const { formatProof } = await import(new URL('src/cli/proof-report.ts', root));
const assertion = {end:'fail', failures:[{test:'new assertion',errors:[{name:'AssertionError',message:'expected 2, received 1',stage:'body',diff:'- 2\n+ 1',stack:null}]}]};
const engine = {end:'fail', failures:[{test:'compared assertion',errors:[{name:'TypeError',message:'cannot read missing property',stage:'body',diff:null,stack:null}]}]};
const side = end => ({end,from:null,stored:false,notStored:null,runs:0});
for (const [label, red, green] of [
 ['red unknown', {end:'unknown',reason:'needs missing.ts'}, null],
 ['green unknown', assertion, {end:'unknown',reason:'environment differs'}],
 ['red budget', {end:'unknown',reason:NOT_RUN_BUDGET}, null],
 ['green budget', assertion, {end:'unknown',reason:NOT_RUN_BUDGET}],
 ['engine failure', engine, null],
]) {
 const verdict = verdictOf(red,green);
 console.log(`CASE ${label}: ${JSON.stringify(verdict)}`);
 const file = {ref:{project:'',path:'sample.test.ts'},...verdict,evidence:null,red:side(red),green:green===null?null:side(green),greenNotRun:'red has no usable result',control:null,controlNotRun:null,imports:null};
 console.log(formatProof({case:'source',base:'aaaaaaaaaa',head:'bbbbbbbbbb',red:{tests:'bbbbbbbbbb',code:'aaaaaaaaaa'},green:{tests:'bbbbbbbbbb',code:'bbbbbbbbbb'},checkoutMs:{red:0,control:null,green:0},dirty:[],timeoutSeconds:600,usedMs:1,runs:0,files:[file],conditions:{env:[],without:[],keep:[]},repeat:1,redErrors:[],notRun:0,rerun:null,with:[],withUnused:[],source:[],sourceUnused:[],withRerun:null,sourceRerun:null}));
}
