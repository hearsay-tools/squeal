// The Codex runtime updater asks GitHub for the latest release. Answer from the stage.
const fs = require('node:fs'), dir = process.env.R_LATEST, real = global.fetch;
if (process.env.R_ARCH) Object.defineProperty(process, 'arch', {value: process.env.R_ARCH});
if (dir) global.fetch = async (url, ...rest) => {
  const s = String(url);
  if (!s.includes('hearsay-tools/squeal/releases/')) return real(url, ...rest);
  if (s.endsWith('/latest')) return Response.json({tag_name:'squeal--v0.2.0',draft:false,prerelease:false,assets:fs.readdirSync(dir).map(name=>({name}))});
  if (s.includes('/squeal--v0.2.0/')) return new Response(fs.readFileSync(dir + '/' + new URL(s).pathname.split('/').pop()));
  return real(url, ...rest);
};
