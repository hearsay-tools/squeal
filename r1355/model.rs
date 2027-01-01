use std::{time::Instant,sync::Barrier,thread,hint::black_box};
fn rng(s:&mut u64,n:usize)->usize { *s ^= *s<<13; *s ^= *s>>7; *s ^= *s<<17; *s as usize%n }
fn check(a:&old::Object,b:&new::Object,k:&str) {
 assert_eq!((a.len(),a.is_empty(),a.iter().len()),(b.len(),b.is_empty(),b.iter().len()));
 assert_eq!(a.get(k).map(old::to_string),b.get(k).map(new::to_string),"lookup {k}");
}
fn bytes(a:&old::Object,b:&new::Object,debug:bool){
 assert!(a.iter().zip(b.iter()).all(|((x,u),(y,v))| x.units().eq(y.units()) && old::to_string(u)==new::to_string(v)));
 if debug { assert!(format!("{a:?}")==format!("{b:?}")); }
 let x=old::Value::Object(a.clone());let y=new::Value::Object(b.clone());
 assert!(old::to_string(&x)==new::to_string(&y));assert!(old::to_string_pretty(&x)==new::to_string_pretty(&y));
 assert_eq!(old::parse(&old::to_string(&x)).unwrap()==x,new::parse(&new::to_string(&y)).unwrap()==y);
}
fn model(){
 let mut s=0x465add123adc567u64; let long="𠮷".repeat(16384);
 let odd=["", "__proto__","0","4294967294","4294967295","00","-0","01","18446744073709551616","e\u{301}","é","😀","\0","constructor","\"\\","a\nb","日本","�",&long];
 for i in 0..20000 {
  let n=if i<2001 {i} else if i%2==0 {[0,1,31,32,33,63,64,65,127,128,129,255,256,257][rng(&mut s,14)]} else {rng(&mut s,2001)};
  let mut fields=Vec::new(); let mut keys=Vec::new();
  for j in 0..n {let k=match rng(&mut s,4){0=>format!("{}",j*3),1=>format!("項𠮷{j}"),_=>format!("dir/file{j}.ts")};
   fields.push(format!("\"{k}\":{j}"));keys.push(k);
  }
  if n>0 {let j=rng(&mut s,n);fields.push(format!("\"{}\":[false,{{\"p\":1,\"p\":null}}]",keys[j]));}
  let text=format!("{{{}}}",fields.join(","));
  let old::Value::Object(mut a)=old::parse(&text).unwrap() else {panic!()};let new::Value::Object(mut b)=new::parse(&text).unwrap() else {panic!()};
  assert_eq!(a.len(),n);check(&a,&b,"missing");
  let (oa,ob)=(a.clone(),b.clone());
  for j in 0..32 {
   let k=match rng(&mut s,6){0=>odd[rng(&mut s,odd.len())].to_string(),1=>rng(&mut s,3000).to_string(),2=>format!("new{j}"),_ if !keys.is_empty()=>keys[rng(&mut s,keys.len())].clone(),_=>String::new()};
   let v=(rng(&mut s,100000)) as i64;
   match rng(&mut s,16){
    0=>{a=a.clone();b=b.clone()},
    1=>{let u=vec![0xd800+rng(&mut s,3) as u16];a.insert(old::JsString::from_utf16(u.clone()),v);b.insert(new::JsString::from_utf16(u),v)},
    2 if a.len()<100||i%100==0=>{a=a.iter().map(|(k,v)|(k.clone(),v.clone())).collect();b=b.iter().map(|(k,v)|(k.clone(),v.clone())).collect()},
    3=>{let x=std::mem::take(&mut a);let y=std::mem::take(&mut b);assert!(a==old::Object::new() && b==new::Object::new());a=x;b=y},
    4=>{let p=old::Value::Object(a.clone());let q=new::Value::Object(b.clone());assert_eq!(old::to_string(&p[&k[..]]),new::to_string(&q[&k[..]]));},
    5..=11=>{a.insert(&k,v);b.insert(&k,v)},_=>{}
   }
   check(&a,&b,&k);assert_eq!(a==oa,b==ob);assert_eq!(a==a.clone(),b==b.clone());
  }
  bytes(&a,&b,i%97==0);
  for (k,v) in a.iter(){if let Some(k)=k.as_str(){assert_eq!(Some(old::to_string(v)),b.get(k).map(new::to_string));}}
  if i%2000==1999 {println!("sequences {}",i+1)}
 }
}
#[cfg(removal)] fn removal(){
 let mut a=old::Object::new();let mut b=new::Object::new();
 for i in 0..48 {a.insert(format!("k{i}"),i as i64);b.insert(format!("k{i}"),i as i64);}
 check(&a,&b,"k1");a.remove_start();b.remove_start();check(&a,&b,"k1");
}
fn timing(){
 println!("bytes Value {} {} Object {} {}",size_of::<old::Value>(),size_of::<new::Value>(),size_of::<old::Object>(),size_of::<new::Object>());
 for n in [1250,2500,5000,10000,20000] {
 let keys:Vec<_>=(0..n).map(|i|format!("packages/core/src/test-{i:05}.ts")).collect();let mut t=vec![]; let mut r=vec![];
 for _ in 0..15 {
 let mut b=new::Object::new();let start=Instant::now(); for (i,k) in keys.iter().enumerate(){b.insert(k,i as i64);assert_eq!(black_box(b.get(k)),Some(&new::Value::Int(i as i64)));}t.push(start.elapsed().as_micros());
 let cold=b.clone();let barrier=Barrier::new(9);let start=Instant::now();
 thread::scope(|s|{for _ in 0..8 {s.spawn(||{barrier.wait();for _ in 0..20 {for (i,k) in keys.iter().enumerate(){assert_eq!(black_box(cold.get(k)),Some(&new::Value::Int(i as i64)));}}});}barrier.wait();});r.push(start.elapsed().as_micros());
 }
 t.sort();r.sort();println!("{n} interleaved_us {} eight_threads_us {}",t[7],r[7]);
 }
}
fn main(){#[cfg(removal)]{removal();return;} if std::env::args().len()>1 {timing()} else {model()}}
