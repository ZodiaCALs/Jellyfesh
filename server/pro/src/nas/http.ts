// The http side of the server on a NAS (ADR-0058 §1): each request goes to the same code that answers
// on Cloudflare, with the two things Cloudflare adds: the visitor's address, and where that is.

import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http';
import { isIP } from 'node:net';

/** The way in: what stands between the visitor and this server, and so which header says who the
 * visitor is. A header of a way that isn't this one could be anyone's invention. */
export type Behind = 'tailscale' | 'cloudflare' | 'proxy' | '';
export const WAYS: readonly Behind[] = ['tailscale', 'cloudflare', 'proxy', ''];

/** The most of a body that is read. The server's own limits are lower, and say so to the app. */
const MAX_BODY = 32 * 1024;

export interface Visitor {
  ip: string;
  country: string | null;
  city: string | null;
}

/** An address as it is written everywhere: an IPv4 one that came over IPv6 is an IPv4 one. */
function plain(address: string): string {
  return address.replace(/^::ffff:(?=\d+\.\d+\.\d+\.\d+$)/i, '');
}

/** Who asks, by the way in. */
export function visitor(request: IncomingMessage, behind: Behind): Visitor {
  const header = (name: string) => {
    const value = request.headers[name];
    return Array.isArray(value) ? value.join(',') : value;
  };
  const named = behind === 'cloudflare' ? header('cf-connecting-ip') : behind ? header('x-forwarded-for')?.split(',').at(-1) : undefined;
  const address = plain(named?.trim() ?? '');
  const ip = isIP(address) ? address : plain(request.socket.remoteAddress ?? '');
  if (behind !== 'cloudflare') return { ip, country: null, city: null };
  const country = header('cf-ipcountry');
  // Node reads headers as Latin-1, Cloudflare writes a city's name in UTF-8. XX: it doesn't know.
  const city = Buffer.from(header('cf-ipcity') ?? '', 'latin1').toString('utf8');
  return { ip, country: country && country !== 'XX' ? country : null, city: city || null };
}

/** The body, or the start of one that is too large: enough for the server to refuse it. */
function bodyOf(request: IncomingMessage): Promise<Buffer | undefined> {
  if (request.method === 'GET' || request.method === 'HEAD') return Promise.resolve(undefined);
  return new Promise((resolve, reject) => {
    const parts: Buffer[] = [];
    let length = 0;
    const take = (part: Buffer) => {
      parts.push(part);
      length += part.length;
      if (length <= MAX_BODY) return;
      request.off('data', take).pause();
      resolve(Buffer.concat(parts));
    };
    request
      .on('data', take)
      .on('end', () => resolve(Buffer.concat(parts)))
      .on('error', reject)
      .on('close', () => reject(new Error('the line broke')));
  });
}

/** What answers, as a Worker's `fetch` does. */
export type Answer = (request: Request) => Promise<Response>;

async function handle(incoming: IncomingMessage, outgoing: ServerResponse, answer: Answer, behind: Behind): Promise<void> {
  if (!incoming.url?.startsWith('/')) throw new TypeError('no path');
  const headers = new Headers();
  for (let i = 0; i < incoming.rawHeaders.length; i += 2) headers.append(incoming.rawHeaders[i], incoming.rawHeaders[i + 1]);
  const { ip, country, city } = visitor(incoming, behind);
  headers.set('cf-connecting-ip', ip);
  const body = await bodyOf(incoming);
  // Only the path counts, and all of it: the name the visitor used for this server says nothing.
  const request = new Request(new URL(`http://server${incoming.url}`), { method: incoming.method, headers, body: body && new Uint8Array(body) });
  Object.defineProperty(request, 'cf', { value: { country: country ?? undefined, city: city ?? undefined } });
  const response = await answer(request);
  const bytes = Buffer.from(await response.arrayBuffer());
  outgoing.statusCode = response.status;
  for (const [name, value] of response.headers) outgoing.setHeader(name, value);
  if (response.status !== 204) outgoing.setHeader('content-length', bytes.length);
  // What nobody read of a body would be taken for the next request.
  if (!incoming.complete) outgoing.setHeader('connection', 'close');
  outgoing.end(incoming.method === 'HEAD' ? undefined : bytes);
}

/** A server that answers with `answer`. `failed` hears of what went wrong, without what was asked. */
export function serve(answer: Answer, behind: Behind, failed: (what: string) => void): Server {
  return createServer(
    {
      // Long enough for a phone on a bad line, short enough that nobody holds a place for long.
      headersTimeout: 20_000,
      requestTimeout: 30_000,
      // Longer than the tunnels keep an idle connection (90 s): who closes it first must be them, or
      // a request could meet a closed one.
      keepAliveTimeout: 120_000,
    },
    (incoming, outgoing) => {
      handle(incoming, outgoing, answer, behind).catch((error) => {
        // Requests that are none (a method or an address that can't be) and lines that broke.
        if (!incoming.destroyed && !(error instanceof TypeError)) failed(error instanceof Error ? error.message : 'unknown');
        if (outgoing.headersSent) outgoing.destroy();
        else outgoing.writeHead(400, { 'content-type': 'application/json; charset=utf-8', connection: 'close' }).end('{"error":"bad-request"}');
      });
    },
  );
}
