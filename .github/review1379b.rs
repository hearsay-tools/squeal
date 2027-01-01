
#[test]
#[ignore]
fn review1379b_back(){
 let tag=std::env::var("WHICH").unwrap();
 let t=Scratch::new("back");
 install(&t);
 t.write(".gitignore", "node_modules/\na.txt\n");
 t.write("squeal.config.json",r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"observe":{"runtimeInputs":false}}"#);
 t.write("vitest.config.mjs",r#"import fs from 'node:fs';
 export default {test:{cache:false,include:['*.test.mjs']},plugins:[{name:'barrier',enforce:'pre',async transform(_,id){
 for(const mod of ['held','tail'])if(id.endsWith('/'+mod+'.mjs')&&!fs.existsSync('../go'+mod)){
 fs.writeFileSync('../in'+mod,'');while(!fs.existsSync('../go'+mod)) await new Promise(r=>setTimeout(r,3));
 }
 }}]};"#);
 fs::create_dir(t.0.join("repo/public")).unwrap();
 t.write("public/a.txt","old");t.write("a.txt","root");
 t.write("early.mjs",r#"import {createRequire} from 'node:module'; const require=createRequire(import.meta.url);export const lookup=()=>require.resolve('./a.txt');"#);
 t.write("held.mjs","export {default} from '/a.txt?raw';import './tail.mjs';");
 t.write("tail.mjs","export const end=true;");
 let test="import './early.mjs';import read from './held.mjs';import {it,expect} from 'vitest';import {appendFileSync} from 'node:fs';it('old',()=>{appendFileSync('../seen',read+',');expect(read).toBe('old')});";
 t.write("a.test.mjs",test);
 let selected=|e:&WorktreeEngine|e.status().files.into_iter().find(|f| f.file.path=="a.test.mjs").unwrap().key;
 let show=|e:&WorktreeEngine,stage:&str|println!("EVIDENCE {tag} {stage} revision={} current={:?} key={} read={}",e.status().revision,outcomes(e),selected(e),fs::read_to_string(t.0.join("seen")).unwrap_or_default());
 let mut reg=t.reg();
 if let Ok(cli)=std::env::var("COMPARE_BUNDLE"){reg.cli=cli.into()}
 let mut e=WorktreeEngine::start(reg,Seed::default(),0).unwrap();
 for module in ["held","tail"]{
   until(||{pump(&mut e,now());t.0.join(format!("in{module}")).exists()});
   std::thread::sleep(Duration::from_millis(if module=="held"{200}else{30}));
   if module=="held"{fs::rename(t.0.join("repo/a.txt"),t.0.join("backup")).unwrap();}
   else{fs::rename(t.0.join("backup"),t.0.join("repo/a.txt")).unwrap();}
   fs::write(t.0.join(format!("go{module}")),"").unwrap();
 }
 let settle=|e:&mut WorktreeEngine,after:i64|{
   until(||{pump(e,now());e.control().ready&&e.status().revision>after&&outcomes(e).len()==1});
   let end=Instant::now()+Duration::from_secs(2);
   while Instant::now()<end{pump(e,now());std::thread::sleep(Duration::from_millis(5));}
   assert!(e.control().ready); assert_eq!(outcomes(e).len(),1);
 };
 settle(&mut e,-1);show(&e,"restored");
 let prior=e.status().revision;t.write("public/a.txt","new");settle(&mut e,prior);show(&e,"after_public_edit");
 let prior=e.status().revision;t.write("a.test.mjs",&format!("{test}\n// comment"));settle(&mut e,prior);show(&e,"forced_by_edit");
 e.shutdown().unwrap();
}
