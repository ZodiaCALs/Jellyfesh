// The control panel's own rules (website/admin, ADR-0054): what it makes of the Pro server's answers
// (sessions and their states, filters, what is worth a look, uses per day), what GitHub shows of the
// server's set-up, on Cloudflare and on a NAS, and which step comes next, and how it says times and
// places. The pages themselves are tested in a browser (tests/e2e/admin*.spec.ts). Codes, devices and addresses are invented.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { labelled, scale } from '../../../../website/admin/charts.js';
import * as codes from '../../../../website/admin/codes.js';
import * as deploy from '../../../../website/admin/deploy.js';
import * as format from '../../../../website/admin/format.js';
import { GitHubError, Repository } from '../../../../website/admin/github.js';
import * as model from '../../../../website/admin/model.js';
import * as nas from '../../../../website/admin/nas.js';
import { ProServer, ServerError, answersAt, serverStatus } from '../../../../website/admin/server.js';

const DAY = 86_400_000;
const NOW = Date.UTC(2026, 11, 28, 12, 0, 0);
const HASH = 'a'.repeat(64);
const OTHER = 'b'.repeat(64);
const LOCK = '1'.repeat(64);
const WRONG = '2'.repeat(64);
const SERVER = { url: 'https://jellyfesh-pro.example-owner.workers.dev', keys: `1:${'6e'.repeat(32)}` };

const session = (over: Record<string, unknown> = {}) => ({
  hash: HASH,
  device: '01'.repeat(16),
  state: 'active',
  platform: 'macos',
  os: 'macOS 15.2',
  model: 'Mac14,2',
  app: '0.1.2',
  ip: '203.0.113.7',
  country: 'NZ',
  city: 'Wellington',
  first_ms: NOW - 9 * DAY,
  last_ms: NOW - 60_000,
  signed_out_ms: null,
  lock: null,
  ...over,
});

const listed = (over: Record<string, unknown> = {}): any => ({ hash: HASH, lock: LOCK, added: '2026-12-14', devices: 2, ...over });
const ids = (n: number) => n.toString(16).padStart(2, '0').repeat(16);

describe('sessions', () => {
  const rowsOf = (sessions: any[], entry: any = listed(), refused: any[] = []) => model.sessionRows({ sessions, refused } as any, (hash: string) => (hash === HASH ? entry : null), () => 'Ana') as any[];

  it('are signed in, over a limit that was lowered (the ones that signed in last), or signed out', () => {
    const rows = rowsOf([
      session({ device: ids(1), first_ms: NOW - 9 * DAY, last_ms: NOW - 3 }),
      session({ device: ids(2), first_ms: NOW - 2 * DAY, last_ms: NOW - 1 }),
      session({ device: ids(3), first_ms: NOW - 5 * DAY, last_ms: NOW - 2 }),
      session({ device: ids(4), state: 'signed_out', signed_out_ms: NOW - DAY, last_ms: NOW - 2 * DAY }),
    ]);
    expect(rows.map((row) => [row.device, row.state])).toEqual([
      [ids(2), 'over'],
      [ids(3), 'active'],
      [ids(1), 'active'],
      [ids(4), 'signed_out'],
    ]);
    expect(rows[0].note).toBe('Ana');
    // Without a limit nobody is over it, and a code that was deleted has no entry.
    expect(rowsOf([session({ device: ids(1) }), session({ device: ids(2) })], listed({ devices: undefined })).every((row) => row.state === 'active')).toBe(true);
    expect(rowsOf([session({ hash: OTHER })])[0]).toMatchObject({ entry: null, state: 'active' });
  });

  it('are locked out when they showed something else before the code had its lock, and take no place', () => {
    const rows = rowsOf([session({ device: ids(1), lock: LOCK, first_ms: 1 }), session({ device: ids(2), lock: WRONG, first_ms: 2 }), session({ device: ids(3), first_ms: 3 })], listed({ devices: 2 }));
    expect(Object.fromEntries(rows.map((row) => [row.device, row.state]))).toEqual({ [ids(1)]: 'active', [ids(2)]: 'locked', [ids(3)]: 'active' });
  });

  it('list the devices a full code kept out, once each, unless they came in since', () => {
    const refusal = (n: number, at_ms: number) => ({ hash: HASH, device: ids(n), at_ms, detail: { platform: 'windows', os: 'Windows 11', model: 'Surface Laptop 7', app: '0.1.2' }, ip: '198.51.100.9', country: 'DE', city: 'Berlin' });
    const rows = rowsOf(
      [session({ device: ids(1) }), session({ device: ids(2), state: 'signed_out', signed_out_ms: NOW - 2 * DAY, last_ms: NOW - 3 * DAY }), session({ device: ids(3), state: 'signed_out', signed_out_ms: NOW - 1000, last_ms: NOW - 2000 })],
      listed(),
      [refusal(9, NOW - 500), refusal(2, NOW - DAY), refusal(3, NOW - 5000), refusal(1, NOW - DAY)],
    );
    expect(rows.map((row) => [row.device, row.state])).toEqual([
      [ids(9), 'refused'],
      [ids(3), 'signed_out'],
      [ids(1), 'active'],
      [ids(2), 'refused'],
    ]);
    expect(rows[0]).toMatchObject({ model: 'Surface Laptop 7', platform: 'windows', city: 'Berlin', first_ms: null, last_ms: NOW - 500 });
  });

  it('are found by words in the note, device, place and address, and by every filter', () => {
    const rows = rowsOf(
      [
        session({ device: ids(1) }),
        session({ device: ids(2), platform: 'android', os: 'Android 16', model: 'Pixel 9', country: 'JP', city: 'Osaka', ip: '2001:db8::1', last_ms: NOW - 8 * DAY }),
        session({ device: ids(3), platform: 'windows', os: 'Windows 11', model: '', country: 'JP', city: 'Kyoto', ip: null, state: 'signed_out', last_ms: NOW - 40 * DAY }),
      ],
      listed({ devices: undefined }),
    );
    const found = (filter: Partial<typeof model.ALL_SESSIONS>) => model.filterSessions(rows, { ...model.ALL_SESSIONS, ...filter }, NOW).map((row: any) => row.device);
    expect(found({})).toEqual([ids(1), ids(2), ids(3)]);
    expect(found({ text: 'pixel OSAKA' })).toEqual([ids(2)]);
    expect(found({ text: 'ana japan' })).toEqual([ids(2), ids(3)]);
    expect(found({ text: '203.0.113' })).toEqual([ids(1)]);
    expect(found({ system: 'windows' })).toEqual([ids(3)]);
    expect(found({ country: 'JP', state: 'in' })).toEqual([ids(2)]);
    expect(found({ state: 'signed_out' })).toEqual([ids(3)]);
    expect(found({ code: OTHER })).toEqual([]);
    expect(found({ days: 1 })).toEqual([ids(1)]);
    expect(found({ days: 30 })).toEqual([ids(1), ids(2)]);
    expect(model.countriesOf(rows)).toEqual([
      { code: 'JP', name: 'Japan' },
      { code: 'NZ', name: 'New Zealand' },
    ]);
  });

  it('say which lock a code without one could have: the one most of its devices showed', () => {
    const rows = rowsOf([session({ device: ids(1), lock: LOCK }), session({ device: ids(2), lock: LOCK }), session({ device: ids(3), lock: WRONG }), session({ device: ids(4), lock: WRONG, state: 'signed_out' })], listed({ lock: undefined, devices: undefined }));
    expect(model.locksOf(rows)).toEqual({ lock: LOCK, agree: 2, others: 1 });
    expect(model.locksOf([])).toEqual({ lock: null, agree: 0, others: 0 });
  });
});

describe('codes', () => {
  const list = {
    check_at_launch: true,
    codes: [
      listed({ hash: '1'.repeat(64), added: '2026-12-01', devices: 1 }),
      listed({ hash: '2'.repeat(64), added: '2026-12-10', expires_ms: NOW + 10 * DAY }),
      listed({ hash: '3'.repeat(64), added: '2026-12-20', removed: '2026-12-21' }),
      listed({ hash: '4'.repeat(64), added: '2026-12-02', expires_ms: NOW - 1 }),
      listed({ hash: '5'.repeat(64), added: '2026-12-05', lock: undefined, devices: undefined }),
    ],
  };
  const notes = new Map<string, string | null>([
    ['1'.repeat(64), 'Ana Lima'],
    ['2'.repeat(64), 'Sato'],
    ['5'.repeat(64), null],
  ]);
  const summary = new Map([['1'.repeat(64), { hash: '1'.repeat(64), active: 2, signed_out: 1, last_ms: NOW - 5 }]]);
  const rows = model.codeRows(list, notes, summary, NOW) as any[];

  it('come with the working ones first, the newest before the older', () => {
    expect(rows.map((row) => [row.hash[0], row.status])).toEqual([
      ['2', 'active'],
      ['5', 'active'],
      ['1', 'active'],
      ['4', 'expired'],
      ['3', 'removed'],
    ]);
    expect(rows[2]).toMatchObject({ note: 'Ana Lima', active: 2, over: true, full: true, last_ms: NOW - 5 });
    expect(rows[1]).toMatchObject({ note: '', sealed: true, active: 0, over: false });
    expect(model.codeRows(null, notes, summary, NOW)).toEqual([]);
  });

  it('are found by their note, their status, or the code itself', () => {
    const found = (filter: any) => model.filterCodes(rows, { text: '', status: '', hash: null, ...filter }).map((row: any) => row.hash[0]);
    expect(found({ text: 'ana' })).toEqual(['1']);
    expect(found({ status: 'expired' })).toEqual(['4']);
    expect(found({ text: '7K3QF-9XH2M-R4TWZ-0CBND', hash: '2'.repeat(64) })).toEqual(['2']);
  });

  it('are worth a look when over their limit, about to expire, or without a lock, and when nothing is checked', () => {
    expect(model.attention(list, rows, NOW).map((item: any) => [item.kind, (item.code ?? item.codes?.[0])?.hash[0]])).toEqual([
      ['over', '1'],
      ['soon', '2'],
      ['lockless', '5'],
    ]);
    expect(model.attention({ ...list, check_at_launch: false }, [], NOW)).toEqual([{ kind: 'off' }]);
    expect(model.attention(null, [], NOW)).toEqual([]);
  });
});

describe('uses', () => {
  const days = [
    { day: '2026-12-28', platform: 'macos', uses: 4, devices: 2 },
    { day: '2026-12-28', platform: 'android', uses: 6, devices: 1 },
    { day: '2026-12-26', platform: 'macos', uses: 1, devices: 1 },
    { day: '2026-11-01', platform: 'macos', uses: 99, devices: 9 },
  ];

  it('have a row for each day, the days without a use too, of all systems or one', () => {
    expect(model.perDay(days, 3, NOW)).toEqual([
      { day: '2026-12-26', uses: 1, devices: 1, systems: [{ platform: 'macos', uses: 1, devices: 1 }] },
      { day: '2026-12-27', uses: 0, devices: 0, systems: [] },
      {
        day: '2026-12-28',
        uses: 10,
        devices: 3,
        systems: [
          { platform: 'android', uses: 6, devices: 1 },
          { platform: 'macos', uses: 4, devices: 2 },
        ],
      },
    ]);
    expect(model.perDay(days, 2, NOW, 'macos').map((row: any) => row.uses)).toEqual([0, 4]);
    expect(model.bySystem(days.slice(0, 3))).toEqual([
      { name: 'Android', value: 6 },
      { name: 'macOS', value: 5 },
    ]);
  });

  it('are drawn on a scale of whole numbers with few steps, and name a few days', () => {
    expect(scale(0)).toEqual([0, 1]);
    expect(scale(3)).toEqual([0, 1, 2, 3]);
    expect(scale(7)).toEqual([0, 2, 4, 6, 8]);
    expect(scale(41)).toEqual([0, 20, 40, 60]);
    expect(scale(730)).toEqual([0, 200, 400, 600, 800]);
    expect(labelled(7).every(Boolean)).toBe(true);
    expect(labelled(30).map((on: boolean, i: number) => (on ? i : null)).filter((i: number | null) => i !== null)).toEqual([1, 8, 15, 22, 29]);
  });

  it('name places by country, with their cities', () => {
    expect(
      model.byCountry([
        { country: 'NZ', city: 'Wellington', active: 2 },
        { country: 'JP', city: 'Osaka', active: 4 },
        { country: 'NZ', city: 'Auckland', active: 3 },
        { country: 'XX', city: null, active: 1 },
      ]),
    ).toEqual([
      { name: 'New Zealand', value: 5, detail: 'Wellington, Auckland' },
      { name: 'Japan', value: 4, detail: 'Osaka' },
      { name: 'Unknown', value: 1, detail: '' },
    ]);
  });
});

describe('the words', () => {
  it('say how long ago something was, and the day after a month', () => {
    const ago = (ms: number) => format.ago(NOW - ms, NOW);
    expect(ago(20_000)).toBe('just now');
    expect(ago(-5000)).toBe('just now');
    expect(ago(3 * 60_000)).toBe('3 minutes ago');
    expect(ago(60 * 60_000)).toBe('1 hour ago');
    expect(ago(DAY)).toBe('1 day ago');
    expect(ago(29 * DAY)).toBe('29 days ago');
    expect(ago(40 * DAY)).toBe('18 Nov 2026');
  });

  it('are English whatever the browser’s language, and count a code’s last day in UTC', () => {
    expect(format.formatExpiry(codes.expiryOfDay('2027-03-31')!)).toBe('31 Mar 2027');
    expect(format.placeName({ country: 'JP', city: 'Osaka' })).toBe('Osaka, Japan');
    expect(format.placeName({ country: 'T1', city: null })).toBe('The Tor Network');
    expect(format.placeName({ country: null, city: null })).toBe('');
    expect(format.deviceName({ model: '', platform: 'web' })).toBe('Jellyfesh Web');
    expect(format.count(1, 'code')).toBe('1 code');
    expect(format.count(1200, 'code')).toBe('1,200 codes');
  });

  it('say every event the server records', () => {
    const source = readFileSync(fileURLToPath(new URL('../../../../server/pro/src/admin.ts', import.meta.url)), 'utf8');
    const owner = [.../OWNER_EVENTS = new Set\(\[([^\]]+)\]/.exec(source)![1].matchAll(/'(\w+)'/g)].map((m) => m[1]);
    expect(owner).toContain('locked');
    for (const kind of [...owner, 'sign_in', 'limit', 'expired', 'left', 'sign_out']) {
      const text = model.eventText({ kind, detail: { from: 2, to: null } }, () => 'a day');
      expect(text).not.toBe(kind);
    }
    expect(model.eventText({ kind: 'limit_changed', detail: { from: 2, to: null } }, String)).toBe('Device limit changed: 2 → no limit');
    expect(model.eventText({ kind: 'expiry', detail: { from: null, to: codes.expiryOfDay('2027-03-31') } }, format.formatExpiry)).toBe('Expiry changed: none → 31 Mar 2027');
  });
});

// ---- the server's set-up --------------------------------------------------------------------------

const workflow = readFileSync(fileURLToPath(new URL('../../../../.github/workflows/pro-server.yml', import.meta.url)), 'utf8');
const TEST = 'Test (workerd, no account)';
const DEPLOY = 'Deploy to Cloudflare';
const step = (name: string, conclusion: string | null = 'success') => ({ name, status: conclusion ? 'completed' : 'in_progress', conclusion });
const job = (id: number, name: string, conclusion: string | null, steps: any[] = []) => ({ id, name, status: conclusion ? 'completed' : 'in_progress', conclusion, steps });
const notice = (title: string, message: string, annotation_level = 'notice') => ({ annotation_level, title, message });
const DEPLOYED = notice('Pro server deployed', `Address: ${SERVER.url} Public key: ${SERVER.keys}`);

describe('what a deploy says', () => {
  it('is read by the titles the workflow writes', () => {
    // Each title the panel looks for is one the workflow has.
    for (const title of ['Pro server deployed', 'Pro server not deployed', 'The server did not answer']) expect(workflow).toContain(`title=${title}::`);
    expect(workflow).toContain('::notice title=Pro server deployed::Address: $URL Public key: $keys');
    expect(workflow).toContain('::notice title=Pro server not deployed::Not set: ${missing[*]}.');
    expect(workflow).toContain(`name: ${DEPLOY}`);
    expect(deploy.readAnnotations([DEPLOYED])).toEqual({ deployed: SERVER, missing: null, problems: [] });
    expect(deploy.readAnnotations([notice('Pro server not deployed', 'Not set: CLOUDFLARE_ACCOUNT_ID. Nothing was deployed.')]).missing).toEqual(['CLOUDFLARE_ACCOUNT_ID']);
    // The notice of the runs before v0.1.2 named both.
    expect(deploy.readAnnotations([notice('Pro server not deployed', 'Set the repository secrets CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID to deploy')]).missing).toEqual([...deploy.SECRETS]);
  });

  it('is a problem with what to do, not the runner’s own “exit code 1”', () => {
    const exit = notice('.github', 'Process completed with exit code 1.', 'failure');
    expect(deploy.readAnnotations([exit, notice('CLOUDFLARE_API_TOKEN', 'Cloudflare refused the token.', 'failure')]).problems).toEqual([{ title: 'CLOUDFLARE_API_TOKEN', message: 'Cloudflare refused the token.' }]);
    expect(deploy.readAnnotations([exit]).problems).toEqual([{ title: null, message: 'Process completed with exit code 1.' }]);
  });

  it('is never an address the apps would refuse', () => {
    const says = (message: string) => deploy.readAnnotations([notice('Pro server deployed', message)]).deployed;
    expect(says(`Address: http://jellyfesh-pro.example.workers.dev Public key: ${SERVER.keys}`)).toBeNull();
    expect(says(`Address: https://jellyfesh-pro.example.workers.dev/v1 Public key: ${SERVER.keys}`)).toBeNull();
    expect(says(`Address: ${SERVER.url} Public key: none`)).toBeNull();
  });

  it('has the steps the owner can follow, without the runner’s own', () => {
    expect(deploy.readSteps([job(1, TEST, null)])).toEqual([
      { name: 'Test the server', state: 'running' },
      { name: DEPLOY, state: 'waiting' },
    ]);
    expect(deploy.readSteps([job(1, TEST, 'success'), job(2, DEPLOY, null, [step('Set up job'), step('Are the Cloudflare secrets set?'), step('Run actions/checkout@v7'), step('Deploy', null), { name: 'Complete job', status: 'queued', conclusion: null }])])).toEqual([
      { name: 'Test the server', state: 'done' },
      { name: 'Are the Cloudflare secrets set?', state: 'done' },
      { name: 'Deploy', state: 'running' },
    ]);
    expect(deploy.readSteps([job(1, TEST, 'success'), job(2, DEPLOY, 'failure', [step('Deploy', 'failure'), step('The address and key for the apps', 'skipped')])]).slice(1)).toEqual([
      { name: 'Deploy', state: 'failed' },
      { name: 'The address and key for the apps', state: 'skipped' },
    ]);
  });
});

describe('the set-up as GitHub shows it', () => {
  const run = (id: number, over: Record<string, unknown> = {}) => ({ id, event: 'workflow_dispatch', status: 'completed', conclusion: 'success', head_branch: 'main', head_repository: { full_name: 'Owner/Jellyfesh' }, html_url: `https://github.com/owner/jellyfesh/actions/runs/${id}`, run_started_at: '2026-12-28T10:00:00Z', ...over });
  /** A repository client that answers from these. */
  const repo = ({ secrets = [] as any[] | null, runs = [] as any[] | null, jobs = {} as Record<number, any[]>, notes = {} as Record<number, any[] | null> }) =>
    ({
      repository: 'owner/jellyfesh',
      defaultBranch: 'main',
      secrets: async () => secrets,
      runs: async () => runs,
      jobs: async (id: number) => jobs[id] ?? [],
      annotations: async (id: number) => (id in notes ? notes[id] : []),
    }) as any;

  it('before anything: no secrets and no run', async () => {
    expect(await deploy.readSetup(repo({}))).toEqual({ secrets: { CLOUDFLARE_API_TOKEN: null, CLOUDFLARE_ACCOUNT_ID: null }, runs: true, run: null, deployed: null });
    // A token that may see neither: said as not known, not as missing.
    expect(await deploy.readSetup(repo({ secrets: null, runs: null }))).toEqual({ secrets: null, runs: false, run: null, deployed: null });
  });

  it('counts only runs that can deploy: from the default branch of this repository, by hand or by a push', async () => {
    const others = [run(9, { event: 'pull_request' }), run(8, { head_branch: 'v012' }), run(7, { head_repository: { full_name: 'someone/jellyfesh' } })];
    expect((await deploy.readSetup(repo({ runs: others }))).run).toBeNull();
    const setup = await deploy.readSetup(repo({ runs: [...others, run(5)], jobs: { 5: [job(51, TEST, 'success'), job(52, DEPLOY, 'success', [step('Deploy')])] }, notes: { 52: [DEPLOYED] } }));
    expect(setup.run).toMatchObject({ id: 5, running: false, ok: true, read: true });
    expect(setup.deployed).toEqual(SERVER);
  });

  it('a run that left the deploy out deployed nothing, though it is green', async () => {
    const setup = await deploy.readSetup(repo({ runs: [run(5)], jobs: { 5: [job(51, TEST, 'success'), job(52, DEPLOY, 'success')] }, notes: { 52: [notice('Pro server not deployed', 'Not set: CLOUDFLARE_API_TOKEN CLOUDFLARE_ACCOUNT_ID.')] } }));
    expect(setup.run!.missing).toEqual([...deploy.SECRETS]);
    expect(setup.deployed).toBeNull();
  });

  it('a new deploy that runs or failed leaves the server of the one before it', async () => {
    const before = { jobs: { 4: [job(41, TEST, 'success'), job(42, DEPLOY, 'success')] }, notes: { 42: [DEPLOYED] } };
    const running = await deploy.readSetup(repo({ runs: [run(5, { status: 'in_progress', conclusion: null }), run(4)], jobs: { ...before.jobs, 5: [job(51, TEST, null)] }, notes: before.notes }));
    expect(running.run).toMatchObject({ id: 5, running: true });
    expect(running.deployed).toEqual(SERVER);
    const failed = await deploy.readSetup(repo({ runs: [run(5, { conclusion: 'failure' }), run(4)], jobs: { ...before.jobs, 5: [job(51, TEST, 'success'), job(52, DEPLOY, 'failure')] }, notes: { ...before.notes, 52: [notice('CLOUDFLARE_API_TOKEN', 'Refused.', 'failure')] } }));
    expect(failed.run).toMatchObject({ ok: false, running: false, problems: [{ title: 'CLOUDFLARE_API_TOKEN', message: 'Refused.' }] });
    expect(failed.deployed).toEqual(SERVER);
  });

  it('follows one run until its jobs are over', async () => {
    const jobs: Record<number, any[]> = { 5: [job(51, TEST, 'success'), job(52, DEPLOY, null, [step('Deploy', null)])] };
    const following = repo({ jobs, notes: { 52: [DEPLOYED] } });
    expect(await deploy.followRun(following, { id: 5, at: NOW })).toMatchObject({ id: 5, running: true, ok: false, deployed: null, at: NOW });
    jobs[5] = [job(51, TEST, 'success'), job(52, DEPLOY, 'success', [step('Deploy')])];
    expect(await deploy.followRun(following, { id: 5, at: NOW })).toMatchObject({ running: false, ok: true, deployed: SERVER });
  });
});

describe('which step comes next', () => {
  const none = { secrets: { CLOUDFLARE_API_TOKEN: null, CLOUDFLARE_ACCOUNT_ID: null }, runs: true, run: null, deployed: null };
  const set = { ...none, secrets: { CLOUDFLARE_API_TOKEN: 'a', CLOUDFLARE_ACCOUNT_ID: 'b' } };
  const unseen = { ...none, secrets: null };
  const ran = (over: Record<string, unknown>) => ({ id: 1, running: false, ok: true, read: true, steps: [], deployed: null, missing: null, problems: [], ...over });
  const next = (setup: any, over: Record<string, unknown> = {}) => Object.values(deploy.setupSteps({ setup, named: null, ...over } as any)).join(' ');

  it('goes from the token to the secrets, the deploy, the list and the test', () => {
    expect(next(null)).toBe('todo unknown todo later later');
    expect(next(none)).toBe('todo todo later later later');
    expect(next({ ...none, secrets: { CLOUDFLARE_API_TOKEN: 'a', CLOUDFLARE_ACCOUNT_ID: null } })).toBe('todo todo later later later');
    expect(next(set)).toBe('done done todo later later');
    expect(next({ ...set, run: ran({ running: true, ok: false }) })).toBe('done done running later later');
    expect(next({ ...set, run: ran({ ok: false, problems: [{ title: 'x', message: 'y' }] }) })).toBe('done done failed later later');
    expect(next({ ...set, run: ran({ deployed: SERVER }), deployed: SERVER })).toBe('done done done todo later');
    expect(next({ ...set, run: ran({ deployed: SERVER }), deployed: SERVER }, { named: SERVER })).toBe('done done done done todo');
    const status = { url: SERVER.url, api: 2, keys: SERVER.keys, admin: true };
    expect(next({ ...set, run: ran({ deployed: SERVER }), deployed: SERVER }, { named: SERVER, status, trusted: true })).toBe('done done done done done');
    expect(next({ ...set, run: ran({ deployed: SERVER }), deployed: SERVER }, { named: SERVER, status: { ...status, keys: `1:${'0'.repeat(64)}` }, trusted: true })).toBe('done done done done todo');
  });

  it('goes on when the token may not see the secrets, and believes a run that says one is missing', () => {
    expect(next(unseen)).toBe('todo unknown todo later later');
    // It may have been added since, and nobody can see it: the deploy can be tried.
    expect(next({ ...unseen, run: ran({ missing: ['CLOUDFLARE_API_TOKEN'] }) })).toBe('todo todo todo later later');
    // Both were added since that run.
    expect(next({ ...set, run: ran({ missing: ['CLOUDFLARE_API_TOKEN'] }) })).toBe('done done todo later later');
    // A finished run whose notices can't be read: the owner copies them by hand.
    expect(next({ ...set, run: ran({ read: false }) })).toBe('done done unknown todo later');
  });

  it('asks to name a server again when a newer deploy says another address or key', () => {
    const moved = { url: 'https://jellyfesh-pro.other.workers.dev', keys: SERVER.keys };
    expect(next({ ...set, run: ran({ deployed: moved }), deployed: moved }, { named: SERVER })).toBe('done done done todo todo');
    // While the server's key changes the list has both: either is the one that was deployed.
    const both = { url: SERVER.url, keys: `${SERVER.keys},2:${'8'.repeat(64)}` };
    for (const keys of both.keys.split(',')) expect(next({ ...set, run: ran({ deployed: SERVER }), deployed: { url: SERVER.url, keys } }, { named: both })).toBe('done done done done todo');
    // Named by hand, and GitHub shows no run: that is fine too.
    expect(next(unseen, { named: SERVER })).toBe('done done done done todo');
  });
});

describe('the links', () => {
  it('open GitHub’s and Cloudflare’s own forms, filled in', () => {
    const to = deploy.links('owner/jellyfesh');
    const token = new URL(to.token);
    expect(token.origin).toBe('https://dash.cloudflare.com');
    expect(token.searchParams.get('to')).toBe('/:account/api-tokens');
    expect(JSON.parse(token.searchParams.get('permissionGroupKeys')!)).toEqual([
      { key: 'workers_scripts', type: 'edit' },
      { key: 'd1', type: 'edit' },
    ]);
    expect(to.newSecret).toBe('https://github.com/owner/jellyfesh/settings/secrets/actions/new');
    expect(to.workflow).toBe('https://github.com/owner/jellyfesh/actions/workflows/pro-server.yml');
    const github = new URL(deploy.tokenLink('owner/jellyfesh'));
    expect(Object.fromEntries(github.searchParams)).toMatchObject({ target_name: 'owner', contents: 'write', actions: 'write', secrets: 'read' });
    expect(new URL(deploy.tokenLink('owner/jellyfesh', { server: false })).searchParams.has('actions')).toBe(false);
  });

  it('and tell a server on Cloudflare from one anywhere else', () => {
    expect(deploy.onWorkers(SERVER.url)).toBe(true);
    expect(deploy.onWorkers('https://workers.dev.evil.example')).toBe(false);
    expect(deploy.onWorkers('https://pro.example.org')).toBe(false);
    expect(deploy.onWorkers(null)).toBe(false);
    // The page may ask either, and nothing over http (ADR-0058 §4).
    const page = readFileSync(fileURLToPath(new URL('../../../../website/admin/index.html', import.meta.url)), 'utf8');
    expect(page).toContain("default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self' https:; base-uri 'none'; form-action 'none'");
  });
});

// ---- the clients ----------------------------------------------------------------------------------

describe('the GitHub client’s part of the set-up', () => {
  function github(routes: Record<string, (auth: string | null) => [number, unknown]>) {
    const calls: { method: string; path: string; auth: string | null; body: any }[] = [];
    const fetch = async (url: string, init: RequestInit) => {
      const { pathname, search } = new URL(url);
      const auth = new Headers(init.headers).get('authorization');
      calls.push({ method: init.method!, path: pathname + search, auth, body: init.body ? JSON.parse(String(init.body)) : null });
      const [status, json] = routes[`${init.method} ${pathname}`]?.(auth) ?? [404, { message: 'Not Found' }];
      return new Response(status === 204 ? null : JSON.stringify(json), { status });
    };
    const repo = new Repository({ repository: 'owner/jellyfesh', branch: 'pro-codes', path: 'pro-codes.json', token: 'github_pat_test', fetch: fetch as any });
    return { repo, calls };
  }
  const root = '/repos/owner/jellyfesh';
  const refused: [number, unknown] = [403, { message: 'Resource not accessible by personal access token' }];

  it('lists the secrets’ names, or says it may not', async () => {
    const { repo } = github({ [`GET ${root}/actions/secrets`]: () => [200, { secrets: [{ name: 'CLOUDFLARE_API_TOKEN', created_at: 'x', updated_at: '2026-12-28T09:12:00Z' }] }] });
    expect(await repo.secrets()).toEqual([{ name: 'CLOUDFLARE_API_TOKEN', updated_at: '2026-12-28T09:12:00Z' }]);
    expect(await github({ [`GET ${root}/actions/secrets`]: () => refused }).repo.secrets()).toBeNull();
  });

  it('reads what is public without the token when the token may not, and annotations always without it', async () => {
    const { repo, calls } = github({
      [`GET ${root}/actions/workflows/pro-server.yml/runs`]: (auth) => (auth ? refused : [200, { workflow_runs: [{ id: 1 }] }]),
      [`GET ${root}/actions/runs/1/jobs`]: () => [200, { jobs: [{ id: 2 }] }],
      [`GET ${root}/check-runs/2/annotations`]: (auth) => (auth ? refused : [200, [DEPLOYED]]),
    });
    expect(await repo.runs('pro-server.yml')).toEqual([{ id: 1 }]);
    expect(calls.map((call) => call.auth)).toEqual(['Bearer github_pat_test', null]);
    expect(await repo.jobs(1)).toEqual([{ id: 2 }]);
    expect(await repo.annotations(2)).toEqual([DEPLOYED]);
    expect(calls.at(-1)!.auth).toBeNull();
    // A private repository: neither way.
    expect(await github({ [`GET ${root}/actions/workflows/pro-server.yml/runs`]: () => refused }).repo.runs('pro-server.yml')).toBeNull();
    expect(await github({}).repo.annotations(2)).toBeNull();
  });

  it('starts the workflow on the default branch, or says what the token lacks', async () => {
    const path = `POST ${root}/actions/workflows/pro-server.yml/dispatches`;
    const { repo, calls } = github({ [`GET ${root}`]: () => [200, { full_name: 'owner/jellyfesh', default_branch: 'trunk' }], [path]: () => [200, { workflow_run_id: 77 }] });
    await repo.check();
    expect(await repo.start('pro-server.yml')).toBe(77);
    expect(calls.at(-1)!.body).toEqual({ ref: 'trunk', return_run_details: true });
    expect(await github({ [path]: () => [204, null] }).repo.start('pro-server.yml')).toBeNull();
    const error = await github({ [path]: () => refused })
      .repo.start('pro-server.yml')
      .catch((e: unknown) => e);
    expect(error).toBeInstanceOf(GitHubError);
    expect(error).toMatchObject({ kind: 'access', message: expect.stringContaining('Actions: Read and write') });
  });
});

describe('the Pro server’s client', () => {
  const answering = (status: number, json: unknown) => async () => new Response(JSON.stringify(json), { status });

  it('takes only a Jellyfesh Pro server for one', async () => {
    const status = await serverStatus(`${SERVER.url}/`, async (url: any) => {
      expect(url).toBe(`${SERVER.url}/v1/status`);
      return new Response(JSON.stringify({ server: 'jellyfesh-pro', api: 2, keys: SERVER.keys, admin: true, list: { version: 4 } }));
    });
    expect(status).toEqual({ api: 2, keys: SERVER.keys, admin: true, list: { version: 4 } });
    // One that was deployed before v0.1.2 says less.
    expect(await serverStatus(SERVER.url, answering(200, { server: 'jellyfesh-pro', keys: null }))).toEqual({ api: 1, keys: null, admin: false, list: null });
    const kind = (fetch: any) => serverStatus(SERVER.url, fetch).catch((e: ServerError) => e.kind);
    expect(await kind(answering(200, { hello: 'world' }))).toBe('other');
    expect(await kind(answering(404, 'no'))).toBe('other');
    expect(await kind(answering(429, {}))).toBe('rate');
    expect(await kind(async () => Promise.reject(new TypeError('offline')))).toBe('network');
  });

  it('asks for the sessions page by page, and says when there are more', async () => {
    const key = await codes.signingKey('07'.repeat(32), 3);
    const asked: any[] = [];
    const pages = [
      { now_ms: NOW, sessions: [session({ device: ids(1) })], next: { last_ms: 5, hash: HASH, device: ids(1) }, refused: [{ hash: HASH, device: ids(9) }] },
      { now_ms: NOW + 1, sessions: [session({ device: ids(2) })], next: { last_ms: 4, hash: HASH, device: ids(2) }, refused: [] },
      { now_ms: NOW + 2, sessions: [session({ device: ids(3) })], next: null, refused: [] },
    ];
    const client = () =>
      new ProServer({
        url: SERVER.url,
        key,
        fetch: (async (_url: string, init: RequestInit) => {
          asked.push(JSON.parse(JSON.parse(String(init.body)).payload));
          return new Response(JSON.stringify(pages[asked.length - 1]));
        }) as any,
      });
    const all = await client().sessions();
    expect(all.sessions.map((row: any) => row.device)).toEqual([ids(1), ids(2), ids(3)]);
    expect(all).toMatchObject({ now_ms: NOW, more: false, refused: [{ device: ids(9) }] });
    expect(asked.map((op) => op.before)).toEqual([undefined, { last_ms: 5, hash: HASH, device: ids(1) }, { last_ms: 4, hash: HASH, device: ids(2) }]);
    asked.length = 0;
    expect(await client().sessions(2)).toMatchObject({ more: true });
  });

  it('says that an earlier server needs a new deploy', async () => {
    const key = await codes.signingKey('07'.repeat(32), 3);
    const error = await new ProServer({ url: SERVER.url, key, fetch: answering(400, { error: 'unknown-op' }) as any }).overview().catch((e: unknown) => e);
    expect(error).toMatchObject({ kind: 'old', message: expect.stringContaining('Deploy it again') });
  });
});

describe('a server on a NAS (ADR-0058)', () => {
  const read = (path: string) => readFileSync(fileURLToPath(new URL(`../../../../${path}`, import.meta.url)), 'utf8');

  it('has its compose files with the names of the repository the panel is for', () => {
    for (const { file, secret, part } of Object.values(nas.WAYS)) {
      const source = read(`server/pro/nas/${file}`);
      const text = nas.composeText(source, 'Some-One/Fork', 'trunk');
      expect(text).toContain('image: ghcr.io/some-one/jellyfesh-pro-server:latest');
      expect(text).toContain('https://github.com/Some-One/Fork/blob/trunk/docs/pro-server.md');
      expect(text).not.toMatch(/zodiacals/i);
      // Nothing else is another one's, and what the owner replaces is where the setting is.
      expect(nas.composeText(source, 'ZodiaCALs/Jellyfesh')).toBe(source);
      if (secret) expect(text.slice(0, text.lastIndexOf(secret))).toMatch(/(TS_AUTHKEY|TUNNEL_TOKEN): $/);
      // The guide has a part for each.
      const headings = [...read('docs/pro-server.md').matchAll(/^#+ (.+)$/gm)].map((m) => m[1].toLowerCase().replace(/[^\w\s-]/g, '').replace(/\s+/g, '-'));
      for (const anchor of [part, 'before-you-start', 'starting-it', 'when-it-doesnt-work', 'copies-and-updates', 'choose-where-it-runs']) expect(headings).toContain(anchor);
    }
    expect(nas.nasLinks('o/r', 'trunk').guide('starting-it')).toBe('https://github.com/o/r/blob/trunk/docs/pro-server.md#starting-it');
  });

  it('is at the address the owner types, whatever they leave out or paste too much of', () => {
    for (const typed of ['https://pro.example.org', 'https://pro.example.org/', ' pro.example.org ', 'HTTPS://Pro.Example.org/v1/status?x=1', 'pro.example.org/']) expect(nas.addressOf(typed), typed).toBe('https://pro.example.org');
    expect(nas.addressOf('https://jellyfesh-pro.tail1a2b3.ts.net:8443/')).toBe('https://jellyfesh-pro.tail1a2b3.ts.net:8443');
    // Each is an address the signed list may name.
    expect(codes.namedServer(nas.addressOf('nas.example.com:8443'), SERVER.keys)).toEqual({ url: 'https://nas.example.com:8443', keys: SERVER.keys });
    for (const [typed, why] of [
      ['', 'Enter'],
      ['http://pro.example.org', 'https://'],
      ['ftp://pro.example.org', 'https://'],
      ['192.168.1.20', 'known everywhere'],
      ['https://192.168.1.20:8787', 'known everywhere'],
      ['https://[2001:db8::1]', 'known everywhere'],
      ['https://nas', 'known everywhere'],
      ['https://me:secret@pro.example.org', 'without a name'],
      ['https://not an address', 'no address'],
    ]) expect(() => nas.addressOf(typed), typed).toThrow(why);
  });

  it('goes from the image to the test, and is done once the list names it', () => {
    const states = (given: any) => Object.values(nas.nasSteps({ named: null, ...given } as any)).join(' ');
    const image = (state: string) => ({ state }) as any;
    expect(states({})).toBe('unknown todo todo todo todo later');
    expect(states({ image: null })).toBe('unknown todo todo todo todo later');
    expect(states({ image: image('none') })).toBe('todo todo todo todo todo later');
    expect(states({ image: image('private') })).toBe('todo todo todo todo todo later');
    expect(states({ image: image('running') })).toBe('running todo todo todo todo later');
    expect(states({ image: image('failed') })).toBe('failed todo todo todo todo later');
    expect(states({ image: image('published') })).toBe('done todo todo todo todo later');
    const named = { url: 'https://pro.example.org', keys: SERVER.keys };
    const status = { ...named, api: 3, admin: true };
    expect(states({ image: image('published'), named })).toBe('done done done done done todo');
    expect(states({ named, status, trusted: true })).toBe('done done done done done done');
    expect(states({ named, status: { ...status, keys: `1:${'0'.repeat(64)}` }, trusted: true })).toBe('done done done done done todo');
    // One on Cloudflare is not this one.
    expect(states({ image: image('published'), named: SERVER, status: { ...status, url: SERVER.url }, trusted: true })).toBe('done todo todo todo todo later');
  });

  it('runs an image that the workflow makes, which is no part of the deploy', async () => {
    const IMAGE = 'Image for a NAS';
    expect(workflow).toContain(`name: ${IMAGE}`);
    for (const title of ['notice title=Pro server image published::', 'notice title=Pro server image not published::', 'warning title=Pro server image is private::']) expect(workflow).toContain(`::${title}`);
    const jobs = [job(1, 'Test (workerd and Node, no account)', 'success'), job(2, DEPLOY, 'success', [step('Deploy')]), job(3, IMAGE, 'failure')];
    // As the deploy's steps, and as a run: a failed image is no failed deploy, and one that is still being
    // made keeps no deploy running.
    expect(deploy.readSteps(jobs).map((found) => found.name)).toEqual(['Test the server', 'Deploy']);
    const run = (id: number, over: Record<string, unknown> = {}) => ({ id, event: 'workflow_dispatch', status: 'completed', conclusion: 'success', head_branch: 'main', html_url: `https://github.com/owner/jellyfesh/actions/runs/${id}`, run_started_at: '2026-12-28T10:00:00Z', ...over });
    const repo = (runs: any[] | null, of: Record<number, any[]>, notes: Record<number, any[]> = {}) => ({ repository: 'owner/jellyfesh', defaultBranch: 'main', secrets: async () => [], runs: async () => runs, jobs: async (id: number) => of[id] ?? [], annotations: async (id: number) => notes[id] ?? [] }) as any;
    const made = await deploy.readSetup(repo([run(1, { conclusion: 'failure' })], { 1: jobs }, { 2: [DEPLOYED] }));
    expect(made.run).toMatchObject({ ok: true, running: false, deployed: SERVER });
    const still = [jobs[0], jobs[1], job(3, IMAGE, null)];
    expect((await deploy.readSetup(repo([run(1, { status: 'in_progress', conclusion: null })], { 1: still }, { 2: [DEPLOYED] }))).run).toMatchObject({ ok: true, running: false });

    // What the newest run that made one says of it.
    const published = notice('Pro server image published', 'ghcr.io/owner/jellyfesh-pro-server:0.2.0');
    const hidden = notice('Pro server image is private', "A NAS can't pull ghcr.io/owner/jellyfesh-pro-server yet. Open https://github.com/users/owner/packages/container/jellyfesh-pro-server/settings and, under Danger Zone, choose Change visibility, then Public. Once is enough.", 'warning');
    const good = (id: number) => [job(id, 'Test', 'success'), job(id + 1, DEPLOY, 'success'), job(id + 2, IMAGE, 'success')];
    expect(await deploy.readImage(repo([run(1)], { 1: good(10) }, { 12: [published] }))).toMatchObject({ state: 'published', image: 'ghcr.io/owner/jellyfesh-pro-server:0.2.0', run: 1 });
    expect(await deploy.readImage(repo([run(1)], { 1: good(10) }, { 12: [published, hidden] }))).toMatchObject({ state: 'private', image: 'ghcr.io/owner/jellyfesh-pro-server:0.2.0', settings: 'https://github.com/users/owner/packages/container/jellyfesh-pro-server/settings' });
    expect(await deploy.readImage(repo([run(1)], { 1: good(10) }, { 12: [notice('Pro server image not published', 'The repository variable JF_LICENCE_PUBLIC_KEYS is not set')] }))).toMatchObject({ state: 'missing' });
    expect(await deploy.readImage(repo([run(1)], { 1: [job(10, 'Test', 'success'), job(12, IMAGE, 'failure')] }, { 12: [notice('JF_LICENCE_PUBLIC_KEYS', 'Malformed.', 'failure')] }))).toMatchObject({ state: 'failed', problems: [{ title: 'JF_LICENCE_PUBLIC_KEYS', message: 'Malformed.' }] });
    // The weekly run counts, a pull request's doesn't; a run whose tests failed says nothing of it.
    expect(await deploy.readImage(repo([run(5, { event: 'pull_request' }), run(4, { event: 'schedule' })], { 5: [], 4: good(40) }, { 42: [published] }))).toMatchObject({ state: 'published', run: 4 });
    expect(await deploy.readImage(repo([run(5), run(4)], { 5: [job(50, 'Test', 'failure'), job(52, IMAGE, 'skipped')], 4: good(40) }, { 42: [published] }))).toMatchObject({ state: 'published', run: 4 });
    expect(await deploy.readImage(repo([run(5, { status: 'in_progress', conclusion: null }), run(4)], { 5: [job(50, 'Test', null)], 4: good(40) }, { 42: [published] }))).toMatchObject({ state: 'running', run: 5 });
    // Just started, and not in the list yet.
    expect(await deploy.readImage(repo([run(4)], { 9: [job(90, 'Test', null)], 4: good(40) }), { id: 9, at: NOW })).toMatchObject({ state: 'running', run: 9, at: NOW });
    expect(await deploy.readImage(repo([], {}))).toMatchObject({ state: 'none' });
    expect(await deploy.readImage(repo(null, {}))).toBeNull();
  });

  it('is told from something else that answers at its address, and from nothing', async () => {
    const asked: any[] = [];
    expect(await answersAt('https://pro.example.org', async (url: any, init: any) => { asked.push([url, init.mode]); return new Response(null, { status: 200 }); })).toBe(true);
    expect(asked).toEqual([['https://pro.example.org/v1/status', 'no-cors']]);
    expect(await answersAt('https://pro.example.org', async () => Promise.reject(new TypeError('refused')))).toBe(false);
  });
});
