use super::{Hunt,world,steps::Step,Random};
fn catchup(h:&mut Hunt,at:usize,r:&mut Random)->String {
    let n=h.fresh();
    let odd=r.below(world::MODULES);
    for t in [at,1-at] {
        for i in 0..world::MODULES {
            let v=if i==odd {3} else {4};
            world::put(&h.root(t),&format!("src/m{i}.mjs"),&format!("export default {v}; // {n}\n"));
        }
        h.trees[t].look();
        h.cold=None;
        h.check(t,super::DIRECTLY,false);
    }
    for _ in 0..12 { for t in [at,1-at] {h.trees[t].turn();} }
    format!("same edit both trees m{odd} odd")
}
pub const STEPS:&[Step]=&[Step{name:"catchup",weight:3,run:catchup}];
