// The Worker's tests run in workerd, the runtime Cloudflare runs it in, with a local D1 database
// made from migrations/ for each test file and the rate limits simulated (@cloudflare/vitest-plugin).
// No Cloudflare account and no network: the list's fetch is stubbed in the tests. The same tests run
// against the server as it is on a NAS with vitest.nas.config.ts.
import { cloudflareTest, readD1Migrations } from '@cloudflare/vitest-plugin';
import { defineConfig } from 'vitest/config';
import { TEST_VARS } from './test/vars';

export default defineConfig({
  plugins: [
    cloudflareTest(async () => ({
      wrangler: { configPath: './wrangler.jsonc' },
      remoteBindings: false,
      miniflare: {
        bindings: {
          TEST_MIGRATIONS: await readD1Migrations(new URL('./migrations', import.meta.url).pathname),
          ...TEST_VARS,
        },
      },
    })),
  ],
  test: {
    // deploy/ runs in Node, not in the Worker: its tests are `npm run test:deploy`. What only the NAS
    // version has is in test/nas.
    include: ['test/*.test.ts'],
    setupFiles: ['./test/apply-migrations.ts'],
  },
  server: {
    fs: {
      // The golden vectors live at the repository's root.
      allow: ['../..'],
    },
  },
});
