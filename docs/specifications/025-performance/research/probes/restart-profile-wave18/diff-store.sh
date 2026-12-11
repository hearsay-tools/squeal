#!/usr/bin/env bash
# Throwaway (restart-profile-wave18 probe, copied from ../restart-profile-after): per table of store.sqlite, rows before and after one restart,
# rows only after (written new or changed) and rows only before (deleted or changed).
# usage: diff-store.sh <before dir> <after dir>
b=$1/store.sqlite; a=$2/store.sqlite
# fold each WAL into its copy first (copies only; the live store is untouched)
for f in "$b" "$a"; do sqlite3 "$f" "PRAGMA wal_checkpoint(TRUNCATE);" >/dev/null; done
printf "%-32s %10s %10s %12s %12s\n" table before after only_after only_before
for t in $(sqlite3 "$a" "select name from sqlite_master where type='table' and name not like 'sqlite_%' order by name"); do
  nb=$(sqlite3 "$b" "select count(*) from \"$t\"" 2>/dev/null || echo -)
  na=$(sqlite3 "$a" "select count(*) from \"$t\"")
  oa=$(sqlite3 "$a" "attach '$b' as b; select count(*) from (select * from main.\"$t\" except select * from b.\"$t\")" 2>/dev/null || echo -)
  ob=$(sqlite3 "$a" "attach '$b' as b; select count(*) from (select * from b.\"$t\" except select * from main.\"$t\")" 2>/dev/null || echo -)
  [ "$oa" = 0 ] && [ "$ob" = 0 ] && continue
  printf "%-32s %10s %10s %12s %12s\n" "$t" "$nb" "$na" "$oa" "$ob"
done
