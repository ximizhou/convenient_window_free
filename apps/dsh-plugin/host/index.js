import { isAbsolute, join } from 'node:path';
import { readFile } from 'node:fs/promises';
import { PanelController } from './panel-controller.js';
import { metadata, root } from './assets.js';
import { isKnownCode, statusForCode } from './errors.js';
export const name = metadata.name;
export const inject = ['webServer', 'connection', 'profileContext'];
export const ROUTE = '/convenient-window/control';
const loopIP = (a) => ['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(a);
export function permitted(req, connection, peer) {
  const socket = req?.socket;
  if (!socket || !loopIP(socket.remoteAddress) || !loopIP(socket.localAddress))
    return false;
  const headers = req?.headers ?? {};
  if (
    !/^(?:localhost|127\.0\.0\.1|\[::1\])(?::\d+)?$/i.test(headers.host || '')
  )
    return false;
  if (
    Object.keys(headers).some(
      (h) => h === 'forwarded' || h.startsWith('x-forwarded-'),
    )
  )
    return false;
  if (headers['sec-fetch-site'] && headers['sec-fetch-site'] !== 'same-origin')
    return false;
  try {
    // DSH 0.3 authenticates before dispatch. Never re-admit a request or
    // fall back to the legacy check when the route lacks a live owner.
    if (typeof connection.admit === 'function')
      return (
        peer?.principal?.kind === 'owner' &&
        peer.signal instanceof AbortSignal &&
        !peer.signal.aborted
      );
    return peer === undefined && connection.requestRejection(req) === undefined;
  } catch {
    // A host that cannot judge the request must not turn into a permissive answer.
    return false;
  }
}
export function dataDir(profile) {
  if (!profile || typeof profile.dir !== 'string' || !isAbsolute(profile.dir))
    throw Error('Missing local DSH profile');
  return join(profile.dir, 'convenient-window'); // Never guess the default profile or another host's paths.
}
export function handler(ctl, connection) {
  return async (req, res, peer) => {
    const send = (s, v) => {
      if (res.destroyed) return;
      // Serialize before the status line is written: a payload that cannot be encoded
      // must not leave the response half-written and then fail a second time.
      let body;
      try {
        body = JSON.stringify(v);
      } catch {
        body = JSON.stringify({ error: 'host-failed' });
        s = 503;
      }
      res.writeHead(s, {
        'content-type': 'application/json; charset=utf-8',
        'cache-control': 'no-store',
        'x-content-type-options': 'nosniff',
      });
      res.end(body);
    };
    try {
      if (!permitted(req, connection, peer))
        return send(403, { error: 'local-only' });
      const abort = new AbortController();
      res.once('close', () => abort.abort());
      const signal = peer
        ? AbortSignal.any([abort.signal, peer.signal])
        : abort.signal;
      if (req.method === 'GET')
        return send(200, await ctl.request(null, signal));
      if (req.method !== 'POST') return send(405, { error: 'invalid-command' });
      if (
        req.headers['x-convenient-window'] !== 'panel' ||
        req.headers['content-type']?.split(';')[0] !== 'application/json'
      )
        return send(415, { error: 'invalid-command' });
      const chunks = [];
      let len = 0;
      for await (const chunk of req) {
        len += chunk.length;
        if (len > 1024 * 1024) return send(413, { error: 'invalid-settings' });
        chunks.push(chunk);
      }
      let body;
      try {
        body = JSON.parse(Buffer.concat(chunks).toString());
      } catch {
        return send(400, { error: 'invalid-command' });
      }
      if (!body || typeof body !== 'object' || Array.isArray(body))
        return send(400, { error: 'invalid-command' });
      if (signal.aborted) return send(403, { error: 'local-only' });
      return send(200, await ctl.request(body, signal));
    } catch (e) {
      const code = isKnownCode(e?.message) ? e.message : 'host-failed';
      try {
        return send(statusForCode(code), { error: code });
      } catch {
        try {
          res.destroy();
        } catch {
          // The peer is already gone; nothing else can be reported.
        }
        return undefined;
      }
    }
  };
}
const files = {
  'panel.html': 'text/html; charset=utf-8',
  'panel.css': 'text/css; charset=utf-8',
  'panel.js': 'text/javascript; charset=utf-8',
  'app-icon.png': 'image/png',
};
export function apply(ctx) {
  const ctl = new PanelController(dataDir(ctx.profileContext));
  ctx.effect(() => {
    void ctl
      .activate(process.env.CW_DSH_LOGIN_DIR, process.env.CW_DSH_LOGIN_ADMIN)
      .catch((error) => {
        ctl.helper.fault = error.message;
      });
    return () => ctl.dispose();
  });
  ctx.effect(() =>
    ctx.webServer.register({
      kind: 'exact',
      path: ROUTE,
      auth: 'required',
      handler: handler(ctl, ctx.connection),
    }),
  );
  // The panel assets never change while the host runs, so they are read once and served
  // from memory instead of hitting the disk on every panel request.
  const cache = new Map();
  for (const [file, mime] of Object.entries(files))
    ctx.effect(() =>
      ctx.webServer.register({
        kind: 'exact',
        path: '/convenient-window/' + file,
        auth: 'required',
        handler: async (req, res, peer) => {
          if (!permitted(req, ctx.connection, peer) || req.method !== 'GET') {
            res.writeHead(403);
            res.end();
            return;
          }
          try {
            let bytes = cache.get(file);
            if (!bytes) {
              bytes = await readFile(join(root, 'lib', file));
              cache.set(file, bytes);
            }
            if (peer?.signal.aborted) {
              res.writeHead(403);
              res.end();
              return;
            }
            res.writeHead(200, {
              'content-type': mime,
              'cache-control': 'no-store',
              'x-content-type-options': 'nosniff',
              'referrer-policy': 'no-referrer',
              'content-security-policy':
                "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'self'; form-action 'none'; base-uri 'none'",
            });
            res.end(bytes);
          } catch {
            res.writeHead(503);
            res.end();
          }
        },
      }),
    );
}
