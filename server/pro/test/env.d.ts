// The bindings the tests see: the Worker's, and the migrations the setup file applies.
declare namespace Cloudflare {
  interface Env {
    DB: D1Database;
    APP_LIMIT: RateLimit;
    ADMIN_LIMIT: RateLimit;
    LIST_URL: string;
    LIST_KEYS: string;
    ADMIN_ORIGINS: string;
    SERVER_KEY: string;
    TEST_MIGRATIONS: import('cloudflare:test').D1Migration[];
  }
}
