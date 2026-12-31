import sys
A='rust/crates/squeal-engine/src/assembly/'; m=sys.argv[1]
def put(f,a,b):
    s=open(A+f).read(); assert s.count(a)==1,(f,a); open(A+f,'w').write(s.replace(a,b))
if m=='nolook': put('writer.rs'," || self.listed_moved();",";")
if m=='norecord': put('writer.rs',"stand && self.listed_before.is_some() &&","stand &&")
if m=='once': put('writer.rs',"        if batch.force_withdrawal {\n            self.listed_before = None;","        if true {\n            self.listed_before = None;")
if m=='old': put('writer.rs'," || self.listed_moved();",";"); put('writer.rs',"stand && self.listed_before.is_some() &&","stand &&")
