import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { webhook, manifest } from './webhook.mjs';

test('authenticated events contain no configuration and fail on redirect', async t => {
  async function listen(server) {
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    t.after(() => server.close());
    return 'http://127.0.0.1:' + server.address().port;
  }
  const events = [];
  const receiver = await listen(createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    events.push(JSON.parse(body));
    res.writeHead(events.length === 1 ? 204 : 302, {location:'/redirect'}).end();
  }));
  const base = await listen(webhook('local', receiver));
  const headers = {authorization: 'Bearer local'};
  assert.equal((await fetch(base + '/manifest')).status, 401);
  assert.deepEqual(await (await fetch(base + '/manifest', {headers})).json(), manifest);
  const send = body => fetch(base + '/hooks/on_event', {method:'POST', headers, body:JSON.stringify(body)});
  const event = {kind:'proxy_unhealthy', target:'a', message:'offline', timestamp_ms:1};
  assert.equal((await send({})).status, 400);
  assert.equal((await send({event, config:{token:'secret'}})).status, 204);
  assert.equal((await send({event})).status, 502);
  assert.equal(events.length, 2);
  assert.equal(events[0].kind, event.kind);
  assert.ok(!JSON.stringify(events).includes('secret'));
});
