process.stdout.write(JSON.stringify({ o: process.env.NODE_OPTIONS ?? null, a: process.execArgv, keys: Object.keys(process.env).filter((k) => k !== "PATH").sort() }));
