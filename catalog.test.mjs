import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { manifest as webhook } from './webhook.mjs';
import { manifest as oauth } from './oauth.mjs';

const catalog = JSON.parse(await readFile(new URL('index.json', import.meta.url)));
for (const [name, manifest] of Object.entries({ webhook, oauth })) {
  test('catalog pins ' + name + ' and its declared permissions', async () => {
    const entry = catalog.plugins.find(plugin => plugin.manifest.id === manifest.id);
    const bytes = await readFile(new URL(name + '.mjs', import.meta.url));
    assert.deepEqual(entry.manifest, manifest);
    assert.equal(entry.artifact, 'https://raw.githubusercontent.com/' +
      entry.maintainer + '/johnrouter-plugins/v' + manifest.version + '/' + name + '.mjs');
    assert.equal(entry.sha256, createHash('sha256').update(bytes).digest('hex'));
  });
}
