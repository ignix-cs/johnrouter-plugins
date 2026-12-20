import { timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';

export const manifest = {
  api_version: 1,
  id: 'event-webhook',
  name: 'Webhook 通知',
  description: '将已授权的网关事件发送至指定的 Webhook。',
  version: '1.0.0',
  hooks: ['on_event'],
  capabilities: ['event_notification'],
};

export function webhook(token, destination) {
  if (!token?.trim()) throw new Error('PLUGIN_TOKEN is required');
  const secret = Buffer.from('Bearer ' + token);
  const url = new URL(destination);
  if (!['https:', 'http:'].includes(url.protocol) || url.username || url.password) {
    throw new Error('Expected an HTTP(S) webhook without userinfo');
  }
  return createServer(async (req, res) => {
    const end = status => res.writeHead(status).end();
    const auth = Buffer.from(req.headers.authorization ?? '');
    if (auth.length !== secret.length || !timingSafeEqual(auth, secret)) return end(401);
    if (req.method === 'GET' && req.url === '/manifest') {
      return res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(manifest));
    }
    if (req.method !== 'POST' || req.url !== '/hooks/on_event') return end(404);
    const chunks = [];
    let size = 0;
    let event;
    try {
      for await (const chunk of req) {
        size += chunk.length;
        if (size > 65536) return end(413);
        chunks.push(chunk);
      }
      event = JSON.parse(Buffer.concat(chunks)).event;
    } catch {
      return end(400);
    }
    if (!Number.isSafeInteger(event?.timestamp_ms) ||
        ![event.kind, event.target, event.message].every(v => typeof v === 'string')) return end(400);
    const { kind, target, message, timestamp_ms } = event;
    const text = '[JohnRouter] ' + target + ': ' + message;
    try {
      const result = await fetch(url, {
        method: 'POST', redirect: 'error', signal: AbortSignal.timeout(4000),
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ source: 'john-router', kind, target, message, timestamp_ms, text, content: text }),
      });
      await result.body?.cancel();
      end(result.ok ? 204 : 502);
    } catch (error) {
      console.error('Webhook delivery failed', error.name);
      end(502);
    }
  });
}

if (import.meta.main) {
  webhook(process.env.PLUGIN_TOKEN, process.env.WEBHOOK_URL).listen(8787, process.env.LISTEN_HOST ?? '127.0.0.1');
}
