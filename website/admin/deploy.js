// The Pro server's set-up as GitHub shows it (ADR-0054 §4), for the Server page: whether the two
// Cloudflare secrets are there, the newest run of the workflow that deploys the server
// (.github/workflows/pro-server.yml), what its steps and its notices say, and the address and
// public key a finished deploy left. The page never sees the Cloudflare token: the owner pastes it
// into GitHub's own page, and only the workflow can read it.

import { namedServer } from './codes.js';

/** The workflow's file. */
export const WORKFLOW = 'pro-server.yml';
/** The repository secrets it needs, in the order the owner sets them. */
export const SECRETS = ['CLOUDFLARE_API_TOKEN', 'CLOUDFLARE_ACCOUNT_ID'];
/** The titles of the notices the workflow ends with (keep them in step with pro-server.yml). */
const DEPLOYED = 'Pro server deployed';
const NOT_DEPLOYED = 'Pro server not deployed';
/** The job that deploys, and steps that say nothing to the owner. */
const DEPLOY_JOB = 'Deploy to Cloudflare';
const QUIET_STEP = /^(Set up job|Complete job|Post |Run actions\/)/;

/** Where the owner does each step on GitHub and Cloudflare. */
export function links(repository) {
  const permissions = encodeURIComponent(JSON.stringify([
    { key: 'workers_scripts', type: 'edit' },
    { key: 'd1', type: 'edit' },
  ]));
  const github = `https://github.com/${repository}`;
  return {
    /** Cloudflare's form for a token of the account, with its two permissions and a name filled in. */
    token: `https://dash.cloudflare.com/?to=/:account/api-tokens&permissionGroupKeys=${permissions}&name=${encodeURIComponent('Jellyfesh Pro Server')}`,
    /** The page that shows the account's ID. */
    account: 'https://dash.cloudflare.com/?to=/:account/workers-and-pages',
    newSecret: `${github}/settings/secrets/actions/new`,
    secrets: `${github}/settings/secrets/actions`,
    workflow: `${github}/actions/workflows/${WORKFLOW}`,
  };
}

/** GitHub's form for a token that can do all of this, for the one repository, filled in. */
export function tokenLink(repository, { server = true } = {}) {
  const [owner] = repository.split('/');
  const query = new URLSearchParams({
    name: 'Jellyfesh Pro Codes',
    description: 'The control panel of the Jellyfesh Pro codes',
    target_name: owner,
    expires_in: '90',
    contents: 'write',
    ...(server ? { actions: 'write', secrets: 'read' } : {}),
  });
  return `https://github.com/settings/personal-access-tokens/new?${query}`;
}

/**
 * What a run's notices and errors say: `deployed` ({url, keys}) after a deploy, `missing` (the
 * secrets that were not set) when it left the deploy out, and `problems` ([{title, message}]).
 */
export function readAnnotations(annotations) {
  const found = { deployed: null, missing: null, problems: [] };
  for (const { annotation_level: level, title, message } of annotations ?? []) {
    if (title === DEPLOYED) {
      const url = /https:\/\/[^\s"'`]+/.exec(message ?? '')?.[0];
      const keys = /\b\d{1,3}:[0-9a-f]{64}\b/.exec(message ?? '')?.[0];
      found.deployed = namedServer(url, keys);
    } else if (title === NOT_DEPLOYED) {
      const named = SECRETS.filter((name) => (message ?? '').includes(name));
      found.missing = named.length ? named : [...SECRETS];
    } else if (level === 'failure') {
      found.problems.push({ title: title && !title.startsWith('.github') ? title : null, message: message ?? '' });
    }
  }
  // A problem with a name says what to do; the runner's own "exit code 1" beside it does not.
  const named = found.problems.filter((p) => p.title);
  if (named.length) found.problems = named;
  return found;
}

/** A run's steps as the owner sees them, from its jobs: `[{name, state}]`, with the state `waiting`,
 * `running`, `done`, `failed` or `skipped`. */
export function readSteps(jobs) {
  const state = ({ status, conclusion }) => {
    if (status !== 'completed') return status === 'in_progress' ? 'running' : 'waiting';
    if (conclusion === 'success') return 'done';
    return conclusion === 'skipped' ? 'skipped' : 'failed';
  };
  const steps = [];
  for (const job of jobs) {
    if (job.name !== DEPLOY_JOB) steps.push({ name: 'Test the server', state: state(job) });
  }
  const deploy = jobs.find((job) => job.name === DEPLOY_JOB);
  const own = (deploy?.steps ?? []).filter((step) => !QUIET_STEP.test(step.name));
  if (own.length) steps.push(...own.map((step) => ({ name: step.name, state: state(step) })));
  else steps.push({ name: DEPLOY_JOB, state: deploy ? state(deploy) : 'waiting' });
  return steps;
}

/** Whether a run is one that can deploy: started by a push to the default branch or by hand, from
 * this repository, never by someone's pull request. */
export function canDeploy(run, repository, branch) {
  return (
    (run.event === 'workflow_dispatch' || run.event === 'push') &&
    run.head_branch === branch &&
    (run.head_repository?.full_name ?? repository).toLowerCase() === repository.toLowerCase()
  );
}

/** A run and what it did: `{id, url, at, running, ok, steps, read, deployed, missing, problems}`.
 * `read` is false when its notices can't be read. */
async function readRun(repo, run) {
  const jobs = await repo.jobs(run.id);
  const running = run.status !== 'completed' && !(jobs.length > 1 && jobs.every((job) => job.status === 'completed'));
  const deploy = jobs.find((job) => job.name === DEPLOY_JOB);
  const failed = jobs.filter((job) => job.conclusion && !['success', 'skipped'].includes(job.conclusion));
  let said = { deployed: null, missing: null, problems: [] };
  let read = true;
  if (!running) {
    const annotations = [];
    for (const job of new Set([...failed, ...(deploy ? [deploy] : [])])) {
      const of = await repo.annotations(job.id);
      if (of === null) read = false;
      else annotations.push(...of);
    }
    said = readAnnotations(annotations);
  }
  return {
    id: run.id,
    url: run.html_url ?? `https://github.com/${repo.repository}/actions/runs/${run.id}`,
    at: Date.parse(run.run_started_at ?? run.created_at ?? '') || null,
    running,
    ok: !running && failed.length === 0 && deploy?.conclusion === 'success',
    steps: readSteps(jobs),
    read,
    ...said,
  };
}

/** One run by its id, read again (a run that was just started may not be in the list yet). */
export async function followRun(repo, run) {
  return readRun(repo, { id: run.id, html_url: run.url, status: 'in_progress', run_started_at: run.at ? new Date(run.at).toISOString() : undefined });
}

/**
 * What GitHub shows of the set-up: `secrets` (which of the two are set, by name, or null when the
 * token may not list them), `runs` (false when the runs can't be read), `run` (the newest that could
 * deploy, or null) and `deployed` (the address and key the newest finished deploy left, or null).
 */
export async function readSetup(repo) {
  const [listed, runs] = await Promise.all([repo.secrets(), repo.runs(WORKFLOW)]);
  const secrets = listed && Object.fromEntries(SECRETS.map((name) => [name, listed.find((s) => s.name === name)?.updated_at ?? null]));
  const deploys = (runs ?? []).filter((run) => canDeploy(run, repo.repository, repo.defaultBranch ?? 'main'));
  if (!deploys.length) return { secrets, runs: runs !== null, run: null, deployed: null };
  const run = await readRun(repo, deploys[0]);
  let { deployed } = run;
  if (!deployed && !run.missing) {
    // The newest one runs or failed: the server of the deploy before it still answers.
    const before = deploys.slice(1).find((r) => r.conclusion === 'success');
    if (before) deployed = (await readRun(repo, before)).deployed;
  }
  return { secrets, runs: true, run, deployed };
}

/** Whether the server at `url` is on Cloudflare, where the deploy puts it: at a workers.dev address. */
export function onWorkers(url) {
  return /^https:\/\/[a-z0-9-]+(\.[a-z0-9-]+)*\.workers\.dev$/i.test(url ?? '');
}

/** Whether this page may talk to a server at `url`: its Content-Security-Policy lets it reach any
 * workers.dev address (where the deploy puts the server), and the one the site was built with. */
export function isReachable(url, built = '') {
  return onWorkers(url) || (!!built && url === built.replace(/\/+$/, ''));
}

/** Whether the list names the server that was deployed: its address, and its key among the ones the
 * list has (two, while the server's key changes). */
export function names(named, deployed) {
  return !!named && !!deployed && named.url === deployed.url && named.keys.toLowerCase().split(',').includes(deployed.keys.toLowerCase());
}

/**
 * Where the set-up stands: each step's state, `done`, `todo`, `running`, `failed`, `unknown` (GitHub
 * doesn't tell this token) or `later` (a step before it comes first).
 *
 * * `setup`: what readSetup found, or null before it answered;
 * * `named`: the server the list names, or null;
 * * `status`: what the server in use said of itself (`{url, api, keys, admin}`), or null;
 * * `trusted`: true once it took a request signed with this page's key.
 */
export function setupSteps({ setup, named, status = null, trusted = null }) {
  const run = setup?.run ?? null;
  const deployed = setup?.deployed ?? null;
  const listed = setup?.secrets ?? null;
  // A run that says what is missing knows better than an older answer about the secrets.
  const set = listed ? SECRETS.every((name) => listed[name] !== null) : run?.missing ? false : !!deployed || run?.running || (run?.problems.length ?? 0) > 0 ? true : null;
  const secrets = set || (named && set === null) ? 'done' : set === null ? 'unknown' : 'todo';
  let deploy = 'todo';
  if (run?.running) deploy = 'running';
  else if (run && !run.missing && !run.ok) deploy = 'failed';
  else if (deployed || (named && !run)) deploy = 'done';
  else if (run?.ok && !run.read) deploy = 'unknown';
  // Only GitHub's own list says that a secret is still missing: what the last run missed may have been
  // added since, so the deploy can be tried.
  else if (secrets === 'todo' && listed) deploy = 'later';
  let use = 'later';
  if (named && (!deployed || names(named, deployed))) use = 'done';
  else if (deployed) use = 'todo';
  else if (deploy === 'unknown') use = 'todo';
  let test = 'later';
  if (named) test = status?.keys && status.admin && trusted === true && names(named, status) ? 'done' : 'todo';
  return { token: secrets === 'done' ? 'done' : 'todo', secrets, deploy, use, test };
}
