p='rust/crates/squeal-daemon/src/inventory/mod.rs'; s=open(p).read()
a="""                dirty.push(file.clone());
                changed.push((file, entry));
            } else {"""
assert s.count(a)==1
s=s.replace(a,"""                dirty.push(file.clone());
                // PLANTED: a row whose key changed is left when it has a key.
                if self.partial || old.is_none() || entry.key.is_none() || row.get_ref(4)?.as_str_or_null()? != entry.pending {
                    changed.push((file, entry));
                }
            } else {""")
open(p,'w').write(s)
