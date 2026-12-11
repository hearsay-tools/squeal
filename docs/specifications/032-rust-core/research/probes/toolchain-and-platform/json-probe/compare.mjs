// Throwaway: JavaScript's JSON.stringify for the same values as src/main.rs, in order.
const values = [1.0, 0.1 + 0.2, 1e21, 1e-7, 123456789012345680000.0, -0.0, 2.5, 1.5e300, NaN];
for (const v of values) console.log(JSON.stringify(v));
console.log("18446744073709551615 (u64::MAX has no exact JS number; BigInt cannot stringify)");
console.log(JSON.stringify("  </script> é \u007f \u001f"));
console.log(JSON.stringify(JSON.parse('{"b":1,"a":2,"c":{"z":0,"y":1}}')));
