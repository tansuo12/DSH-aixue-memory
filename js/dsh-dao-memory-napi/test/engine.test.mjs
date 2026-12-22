// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Direct Rust memory engine through N-API (`NativeMemoryEngine`): strict JSON
 * config + ledger/cold paths -> 7 exposed tools (12 registered, P2 off) and a
 * real remember call. This is the Rust-native facade; the DSH plugin uses the
 * `NativeMemoryStore` provider for Node-parity orchestration.
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const native = require('../native/dao_napi.node')

test('NativeMemoryEngine assembles the Rust runtime and serves tools over N-API', () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-engine-'))
  const previousHome = process.env.DSH_HOME
  process.env.DSH_HOME = dir
  try {
    const configPath = join(dir, 'dao-config.json')
    writeFileSync(configPath, JSON.stringify({
      configVersion: 1,
      plugins: {
        'dao-memory': {
          toolsEnabled: true,
          scope: { tenantId: 't', workspaceId: 'w', ownerId: 'o' },
        },
      },
    }))
    const engine = new native.NativeMemoryEngine(
      configPath, join(dir, 'ledger.sqlite'), join(dir, 'cold.sqlite'),
    )
    try {
      const summary = engine.summary()
      assert.equal(summary.ok, true)
      assert.equal(summary.profile, 'standalone')
      assert.equal(summary.config.loaded, true)

      const list = engine.toolsList()
      assert.equal(list.ok, true)
      assert.equal(list.value.length, 7)
      assert.deepEqual(list.value.map((tool) => tool.name), [
        'dao_memory_search', 'dao_memory_get', 'dao_memory_object', 'dao_memory_facets',
        'dao_memory_remember', 'dao_memory_forget', 'dao_memory_trace',
      ])

      const emptySearch = engine.callTool('dao_memory_search', { query: 'desk' }, 'session-1', 'stage-1')
      assert.equal(emptySearch.ok, true)
      assert.match(emptySearch.value[0].text, /no matching memory/)

      const remember = engine.callTool('dao_memory_remember', {
        body: 'the desk is oak', subjectId: 'desk', facetId: 'material',
        sourceRef: 'src-engine-1', changeReason: 'user said',
      }, 'session-1', 'stage-1')
      assert.equal(remember.ok, true)
      assert.match(remember.value[0].text, /candidate queued/)

      const disabled = engine.callTool('expand_summary', { nodeId: 'x' }, 'session-1', 'stage-1')
      assert.equal(disabled.ok, false)
      assert.equal(disabled.code, 'MEMORY_DISABLED')
    } finally {
      assert.equal(engine.close(), true)
      assert.equal(engine.isOpen(), false)
    }
  } finally {
    if (previousHome === undefined) delete process.env.DSH_HOME
    else process.env.DSH_HOME = previousHome
    rmSync(dir, { recursive: true, force: true })
  }
})


test('NativeMemoryEngine built with embedding reaches a local OpenAI-compatible endpoint', async () => {
  const { spawn } = await import('node:child_process')
  const { readFileSync } = await import('node:fs')
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-engine-embed-'))
  const requestLog = join(dir, 'embedding-requests.log')
  // The N-API call is synchronous and blocks this event loop, so the local
  // embedding provider must run in a separate process (like a real endpoint).
  const serverScript = `
    const http = require('node:http');
    const fs = require('node:fs');
    const log = process.argv[1];
    const server = http.createServer((req, res) => {
      const chunks = [];
      req.on('data', (chunk) => chunks.push(chunk));
      req.on('end', () => {
        if (req.method === 'POST' && req.url === '/v1/embeddings') {
          const parsed = JSON.parse(Buffer.concat(chunks).toString('utf8'));
          const inputs = Array.isArray(parsed.input) ? parsed.input : [parsed.input];
          fs.appendFileSync(log, JSON.stringify({ auth: req.headers.authorization, model: parsed.model, count: inputs.length }) + '\\n');
          const data = inputs.map((_, index) => ({ index, embedding: [1, 0] }));
          res.writeHead(200, { 'content-type': 'application/json' });
          res.end(JSON.stringify({ data }));
          return;
        }
        res.writeHead(404).end();
      });
    });
    server.listen(0, '127.0.0.1', () => console.log(server.address().port));
  `
  const server = spawn(process.execPath, ['-e', serverScript, requestLog], { stdio: ['ignore', 'pipe', 'inherit'] })
  const port = await new Promise((resolve, reject) => {
    let buffer = ''
    server.stdout.on('data', (chunk) => {
      buffer += String(chunk)
      const line = buffer.split('\n')[0].trim()
      if (line !== '') resolve(Number(line))
    })
    server.on('exit', (code) => reject(new Error(`embedding fixture exited ${code}`)))
  })
  const previousHome = process.env.DSH_HOME
  const previousKey = process.env.TEST_EMBED_KEY
  process.env.DSH_HOME = dir
  process.env.TEST_EMBED_KEY = 'secret'
  try {
    assert.equal(native.daoNapiHasEmbedding(), true)
    const ledgerPath = join(dir, 'ledger.sqlite')
    // Seed active memories with the store facade before handing the ledger to the engine.
    const store = new native.NativeMemoryStore(ledgerPath, {})
    try {
      const now = Date.now()
      const imported = store.importBatch({
        roots: ['mem-a', 'mem-b'].map((memoryId) => ({
          memoryId, tenantId: 't', workspaceId: 'w', ownerId: 'o',
          generation: 1, headRevisionId: `rev-${memoryId.endsWith('a') ? 'a' : 'b'}`, status: 'active', schemaVersion: 1,
        })),
        revisions: ['mem-a', 'mem-b'].map((memoryId, index) => ({
          revisionId: `rev-${index === 0 ? 'a' : 'b'}`, memoryId, generation: 1, schemaVersion: 1,
          kind: 'observation', authority: 'authoritative',
          value: { type: 'text', text: index === 0 ? 'black' : 'white' }, subjectId: 'desk', facetId: 'color',
          objectType: 'thing', sourceRefs: ['session:seed#0'], observedAt: now - 1000,
          recordedAt: now - 1000, changeReason: 'seed', contentHash: 'hash',
        })),
        facetSchemas: [{
          objectType: 'thing', facetId: 'color', dataType: 'text', sensitivity: 'public',
          visibilityLayer: 'default', defaultVisible: true, version: 1,
        }],
      })
      assert.equal(imported.ok, true)
    } finally {
      store.close()
    }
    const configPath = join(dir, 'dao-config.json')
    writeFileSync(configPath, JSON.stringify({
      configVersion: 1,
      plugins: {
        'dao-memory': {
          toolsEnabled: true,
          wakeSemantic: true,
          wakeSemanticGateRank: 1.0,
          wakeSemanticMinSimilarity: 0.1,
          scope: { tenantId: 't', workspaceId: 'w', ownerId: 'o' },
          vectorIndexPath: join(dir, 'vectors.json'),
          aliasVectorIndexPath: join(dir, 'alias-vectors.json'),
          embedding: {
            enabled: true, provider: 'openai', model: 'test-model',
            baseUrl: `http://127.0.0.1:${port}/v1`, apiKey: 'env:TEST_EMBED_KEY',
            dimensions: 2, normalize: false, timeoutMs: 3000, maxRetries: 0,
          },
        },
      },
    }))
    const engine = new native.NativeMemoryEngine(
      configPath, ledgerPath, join(dir, 'cold.sqlite'),
    )
    try {
      const summary = engine.summary()
      assert.equal(summary.ok, true)
      assert.equal(summary.switches.embeddingEnabled, true)
      assert.equal(summary.switches.embeddingFeature, true)
      assert.equal(summary.switches.embeddingModel, 'test-model')
      assert.equal(summary.switches.wakeSemantic, true)
      const result = engine.callTool('dao_memory_search', { query: 'black desk' }, 'session-1', 'stage-1')
      assert.equal(result.ok, true)
      assert.ok(String(result.value[0].text).length > 0)
      const requests = existsSync(requestLog)
        ? readFileSync(requestLog, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line))
        : []
      assert.ok(requests.length >= 1, 'embedding HTTP endpoint must be called through N-API')
      assert.equal(requests[0].auth, 'Bearer secret')
      assert.equal(requests[0].model, 'test-model')
      assert.ok(existsSync(join(dir, 'vectors.json')) || existsSync(join(dir, 'alias-vectors.json')))
    } finally {
      engine.close()
    }
  } finally {
    server.kill()
    await new Promise((resolve) => server.once('exit', resolve))
    if (previousHome === undefined) delete process.env.DSH_HOME
    else process.env.DSH_HOME = previousHome
    if (previousKey === undefined) delete process.env.TEST_EMBED_KEY
    else process.env.TEST_EMBED_KEY = previousKey
    rmSync(dir, { recursive: true, force: true })
  }
})
