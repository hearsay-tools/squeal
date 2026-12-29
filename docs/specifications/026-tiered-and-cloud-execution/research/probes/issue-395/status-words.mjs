// Throwaway, read-only formatter probe. Does not acquire a shared slot or remote lease.
import { registerHooks } from 'node:module';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier.endsWith('.js') && specifier.startsWith('.') && context.parentURL?.startsWith('file:')) {
      const candidate = new URL(specifier.slice(0, -3) + '.ts', context.parentURL);
      if (existsSync(fileURLToPath(candidate))) return nextResolve(candidate.href, context);
    }
    return nextResolve(specifier, context);
  },
});
const { slotWaitText } = await import('../../../../../../src/core/state/slow-text.ts');
for (const why of ['in use', 'held', 'turn', 'free']) {
  console.log(slotWaitText("the browser group's slot", why));
}
