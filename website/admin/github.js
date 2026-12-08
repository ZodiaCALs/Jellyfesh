// The controller's GitHub side (ADR-0032 §4): the code list is one file on its own branch, read and
// written with GitHub's REST API (the contents endpoints; the git data endpoints make the branch,
// with nothing else on it, the first time). Only the owner's fine-grained token, with Contents read
// and write on this one repository, is sent, and only to api.github.com.

import { base64, unbase64 } from './codes.js';

const API = 'https://api.github.com';
const API_VERSION = '2022-11-28';

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

/** What went wrong, for the page to say: token, access, conflict, rate, network or other. */
export class GitHubError extends Error {
  constructor(kind, message, status = 0) {
    super(message);
    this.kind = kind;
    this.status = status;
  }
}

export class Repository {
  /**
   * `repository` is owner/name; the list is `path` on `branch`. `fetch` and `api` are the tests'
   * to replace.
   */
  constructor({ repository, branch, path, token, fetch = (...args) => globalThis.fetch(...args), api = API }) {
    this.repository = repository;
    this.branch = branch;
    this.path = path;
    this.token = token;
    this.fetch = fetch;
    this.api = api;
  }

  async request(method, path, body) {
    let response;
    try {
      response = await this.fetch(`${this.api}${path}`, {
        method,
        headers: {
          Accept: 'application/vnd.github+json',
          Authorization: `Bearer ${this.token}`,
          'X-GitHub-Api-Version': API_VERSION,
          ...(body ? { 'Content-Type': 'application/json' } : {}),
        },
        body: body ? JSON.stringify(body) : undefined,
        cache: 'no-store',
        credentials: 'omit',
        referrerPolicy: 'no-referrer',
      });
    } catch {
      throw new GitHubError('network', 'GitHub could not be reached. Check the connection, then try again.');
    }
    let json = null;
    try {
      json = await response.json();
    } catch {
      // Some answers have no body.
    }
    return { status: response.status, json, remaining: response.headers.get('x-ratelimit-remaining') };
  }

  /** An answer that is not a success, as a GitHubError. */
  failure({ status, json, remaining }, doing) {
    const said = json?.message ? ` (GitHub: “${json.message}”)` : '';
    if (status === 401) return new GitHubError('token', `GitHub didn’t accept this token: it may have expired or been mistyped${said}.`, status);
    if ((status === 403 || status === 429) && remaining === '0') {
      return new GitHubError('rate', `GitHub’s rate limit for this token is used up. Try again in an hour${said}.`, status);
    }
    if (status === 403) {
      return new GitHubError('access', `This token may not ${doing} ${this.repository}: give it Contents: Read and write on this repository${said}.`, status);
    }
    if (status === 404) {
      return new GitHubError('access', `This token can’t see ${this.repository}: choose it under the token’s Repository access${said}.`, status);
    }
    if (status === 409 || (status === 422 && /sha/i.test(json?.message ?? ''))) {
      return new GitHubError('conflict', `The list changed on GitHub since this page read it. Reload, then try again${said}.`, status);
    }
    return new GitHubError('other', `GitHub answered ${status} while trying to ${doing} ${this.repository}${said}.`, status);
  }

  /** Checks the token can see the repository. */
  async check() {
    const answer = await this.request('GET', `/repos/${this.repository}`);
    if (answer.status !== 200) throw this.failure(answer, 'read');
    return { name: answer.json?.full_name ?? this.repository };
  }

  /** The list on its branch: `{sha, text}`, both null when there is none yet. */
  async read() {
    const query = `?ref=${encodeURIComponent(this.branch)}`;
    const answer = await this.request('GET', `/repos/${this.repository}/contents/${this.path}${query}`);
    if (answer.status === 404) {
      // No branch or no file yet; the repository itself is checked first (check()).
      return { sha: null, text: null };
    }
    if (answer.status !== 200) throw this.failure(answer, 'read');
    let content = answer.json?.content ?? '';
    if (answer.json?.encoding === 'none' || (!content && answer.json?.size > 0)) {
      // Over 1 MB the contents endpoint leaves the content out; the blob has it.
      const blob = await this.request('GET', `/repos/${this.repository}/git/blobs/${answer.json.sha}`);
      if (blob.status !== 200) throw this.failure(blob, 'read');
      content = blob.json?.content ?? '';
    }
    return { sha: answer.json.sha, text: decoder.decode(unbase64(content.replace(/\s/g, ''))) };
  }

  /** Replaces the list whose blob is `sha` with `text` (no sha: adds it); returns the new blob's sha. */
  async write(text, sha, message) {
    const answer = await this.request('PUT', `/repos/${this.repository}/contents/${this.path}`, {
      message,
      content: base64(encoder.encode(text)),
      sha,
      branch: this.branch,
    });
    if (answer.status !== 200 && answer.status !== 201) throw this.failure(answer, 'write to');
    return answer.json?.content?.sha;
  }

  /**
   * Makes the branch with the list as its only file: a commit with no parent, so it shares nothing
   * with the code and starts no workflow. Returns the list's blob sha. A branch that is there
   * without the list (made by hand) gets the file added instead.
   */
  async create(text, message) {
    const base = `/repos/${this.repository}/git`;
    const branch = this.branch.split('/').map(encodeURIComponent).join('/');
    const existing = await this.request('GET', `${base}/ref/heads/${branch}`);
    if (existing.status === 200) return this.write(text, undefined, message);
    if (existing.status !== 404) throw this.failure(existing, 'read');
    const blob = await this.request('POST', `${base}/blobs`, { content: base64(encoder.encode(text)), encoding: 'base64' });
    if (blob.status !== 201) throw this.failure(blob, 'write to');
    const tree = await this.request('POST', `${base}/trees`, { tree: [{ path: this.path, mode: '100644', type: 'blob', sha: blob.json.sha }] });
    if (tree.status !== 201) throw this.failure(tree, 'write to');
    const commit = await this.request('POST', `${base}/commits`, { message, tree: tree.json.sha, parents: [] });
    if (commit.status !== 201) throw this.failure(commit, 'write to');
    const ref = await this.request('POST', `${base}/refs`, { ref: `refs/heads/${this.branch}`, sha: commit.json.sha });
    if (ref.status === 422) {
      throw new GitHubError('conflict', `The branch ${this.branch} appeared on GitHub meanwhile. Reload, then try again.`, 422);
    }
    if (ref.status !== 201) throw this.failure(ref, 'write to');
    return blob.json.sha;
  }
}
