import { applyD1Migrations } from 'cloudflare:test';
import { env } from 'cloudflare:workers';

// Each test file gets its own database, with the migrations the deploy applies.
await applyD1Migrations(env.DB, env.TEST_MIGRATIONS);
