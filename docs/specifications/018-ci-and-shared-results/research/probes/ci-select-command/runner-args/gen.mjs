// usage: gen.mjs <n> <ext> <dirPrefix> -> prints n paths of ~100 chars, one per line
const [n, ext, pre] = [Number(process.argv[2]), process.argv[3], process.argv[4]];
for (let i = 0; i < n; i++) {
  const p = `${pre}/packages/module-${String(i % 40).padStart(3,'0')}/src/features/some-long-feature-name/nested/file-number-${String(i).padStart(5,'0')}.test.${ext}`;
  console.log(p);
}
