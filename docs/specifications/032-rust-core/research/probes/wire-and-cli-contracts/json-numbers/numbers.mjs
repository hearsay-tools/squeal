// Throwaway probe: JSON.stringify's number text for the values src/main.rs prints.
const floats = [3.0, 0.0, -0.0, 0.1, 0.30000000000000004, 1e21, 1e20, 1e-7, 1.5e-6,
  9007199254740993.0, 1797000653556.0, 12.5, 2 ** 60, 5e-324];
for (const f of floats) console.log(JSON.stringify(f));
console.log(JSON.stringify(1797000653556));
console.log(JSON.stringify({ schemaVersion: 1, b: [], a: {}, s: "é\u0001 </", n: null }, null, 2));
