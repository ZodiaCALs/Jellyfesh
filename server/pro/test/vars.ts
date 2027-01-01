// The settings of the server in the tests, on both homes. The golden vectors' TEST keys
// (tests/contract/pro-server.json), never release keys: the list's seed [7; 32] as key 3 and the
// server's [5; 32] as key 1.

export const TEST_VARS = {
  LIST_URL: 'https://raw.githubusercontent.com/owner/jellyfesh/pro-codes/pro-codes.json',
  LIST_KEYS: '3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c',
  ADMIN_ORIGINS: 'https://owner.github.io',
  SERVER_KEY: `1:${'05'.repeat(32)}`,
};
