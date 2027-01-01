// The server as it is on Cloudflare, for the tests: the Worker in workerd, with a request as
// Cloudflare hands it over.

import { env } from 'cloudflare:workers';
import worker from '../../src/index';

export async function call(request: Request): Promise<Response> {
  return worker.fetch(request as Request<unknown, IncomingRequestCfProperties>, env);
}
