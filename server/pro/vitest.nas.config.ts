// The server's tests once more, in Node, against the server as it is on a NAS (ADR-0058): over http,
// with its database in a file. What one home answers, the other does. And the tests of what only this
// home has (test/nas), some of them with the built file (`npm run build:nas`).
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const nas = fileURLToPath(new URL('./test/home/nas.ts', import.meta.url));

export default defineConfig({
  resolve: {
    alias: { '#home': nas, 'cloudflare:workers': nas },
  },
  test: {
    include: ['test/*.test.ts', 'test/nas/*.test.ts'],
    environment: 'node',
  },
  server: {
    fs: {
      allow: ['../..'],
    },
  },
});
