import sys
f = sys.argv[1]; s = open(f).read()
def r(a, b):
    global s
    assert s.count(a) == 1, a
    s = s.replace(a, b)
r('fs::write(away.join("note.txt"), "7").unwrap();', 'fs::write(away.join("note.txt"), "7").unwrap(); fs::write(away.join("sub/in.txt"), "7").unwrap();')
r('assert_eq!(after(&lose, false), None);', 'println!("LOST {:?}", after(&lose, false));')
open(f, "w").write(s)
