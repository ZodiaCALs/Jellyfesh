// The Worker's tests run in workerd, the runtime Cloudflare runs it in, with a local D1 database
// made from migrations/ for each test file and the rate limits simulated (@cloudflare/vitest-plugin).
// No Cloudflare account and no network: the list's fetch is stubbed in the tests.
import { cloudflareTest, readD1Migrations } from '@cloudflare/vitest-plugin';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [
    cloudflareTest(async () => ({
      wrangler: { configPath: './wrangler.jsonc' },
      remoteBindings: false,
      miniflare: {
        bindings: {
          TEST_MIGRATIONS: await readD1Migrations(new URL('./migrations', import.meta.url).pathname),
          // The golden vectors' TEST keys (tests/contract/pro-server.json), never release keys: the
          // list's seed [7; 32] as key 3 and the server's [5; 32] as key 1.
          LIST_URL: 'https://raw.githubusercontent.com/owner/jellyfesh/pro-codes/pro-codes.json',
          LIST_KEYS: '3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c',
          ADMIN_ORIGINS: 'https://owner.github.io',
          SERVER_KEY: `1:${'05'.repeat(32)}`,
        },
      },
    })),
  ],
  test: {
    // deploy/ runs in Node, not in the Worker: its tests are `npm run test:deploy`.
    include: ['test/**/*.test.ts'],
    setupFiles: ['./test/apply-migrations.ts'],
  },
  server: {
    fs: {
      // The golden vectors live at the repository's root.
      allow: ['../..'],
    },
  },
});
