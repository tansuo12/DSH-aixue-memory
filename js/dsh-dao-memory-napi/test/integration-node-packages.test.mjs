// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Integration: mount the official `@deepseek-ai/dsh-dao-memory` and
 * `@deepseek-ai/dsh-dao-memory-cold` Cordis packages on the Rust
 * `NativeStoreAdapter` (N-API) and verify the full Node behaviour loop:
 * tools, pre-step recall injection, explicit auto-write, outbox worker
 * promotion, candidate confirmation, cold indexing and the health route.
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { NativeStoreAdapter, apply as applyStorePlugin } from '../lib/index.js'
import { apply as applyMemory, Config as MemoryConfig } from '@deepseek-ai/dsh-dao-memory'
import { apply as applyCold } from '@deepseek-ai/dsh-dao-memory-cold'
import { makeHarness, preStep, scope, userMessage, waitFor } from './harness.mjs'

const baseConfig = (dir, overrides = {}) => ({
  scope,
  toolsEnabled: true,
  workerIntervalMs: 60_000,
  extractFromSession: false,
  autoWrite: true,
  workingMemoryPath: join(dir, 'wm'),
  vectorIndexPath: join(dir, 'vectors.json'),
  p2StatePath: join(dir, 'p2.json'),
  coldEnabled: false,
  coldRecallEnabled: false,
  ...overrides,
})

async function disposeHarness(h) {
  for (const effect of h.effects.reverse()) if (typeof effect === 'function') await effect()
}

test('official Node dao-memory mounts on Rust NativeStoreAdapter', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-integration-'))
  const h = makeHarness(undefined)
  let store
  try {
    applyStorePlugin(h.ctx, { ledgerPath: join(dir, 'ledger.sqlite') })
    store = h.provided.get('daoMemoryStore')
    assert.ok(store instanceof NativeStoreAdapter)
    const parsed = MemoryConfig({ scope })
    assert.equal((typeof parsed.get === 'function' ? parsed.get() : parsed).topK, 5)

    applyMemory(h.ctx, baseConfig(dir))
    assert.equal(h.provided.has('daoMemory'), true)
    assert.equal(h.provided.has('daoMemoryAdmin'), true)
    const names = h.tools.map((tool) => tool.name).sort()
    assert.deepEqual(names, [
      'dao_memory_facets', 'dao_memory_forget', 'dao_memory_get', 'dao_memory_object',
      'dao_memory_remember', 'dao_memory_search', 'dao_memory_trace',
    ])

    const now = Date.now()
    const revision = {
      revisionId: 'rev-1', memoryId: 'mem-1', generation: 1, schemaVersion: 1, kind: 'observation',
      authority: 'authoritative', value: { type: 'text', text: 'the desk is black' }, subjectId: 'desk',
      facetId: 'color', sourceRefs: ['seq-1'], changeReason: 'observed', contentHash: 'h1',
      observedAt: now - 1000, recordedAt: now - 1000,
    }
    assert.equal((await store.commitRevision({ revision, scope, expectedGeneration: 1 })).ok, true)
    await store.putAlias({
      tenantId: scope.tenantId, workspaceId: scope.workspaceId, ownerId: scope.ownerId,
      subjectKey: 'desk', facetKey: 'color', text: 'desk', lang: 'en', kind: 'pref', normalized: 'desk',
      sourceRef: 'seq-1', changeReason: 'observed', status: 'active', createdAt: now,
    })

    const search = h.tools.find((tool) => tool.name === 'dao_memory_search')
    assert.ok(search !== undefined)
    const searchResult = await search.execute({ query: 'desk' }, { agent: undefined, signal: undefined })
    assert.match(String(searchResult), /hot mem-1\.color=the desk is black/)

    const result = await preStep(h, [userMessage('what is the desk color?')])
    assert.equal(result.kind, 'enter')
    const injected = result.messages.find((message) => message.source?.kind === 'dao-memory')
    assert.ok(injected !== undefined, 'expected an injected dao-memory recall message')
    const text = injected.content.map((block) => block.text ?? '').join('\n')
    assert.match(text, /mem-1@rev-1/)

    const route = h.routes.find((item) => item.path === '/dsh-dao-memory-napi/health')
    assert.ok(route !== undefined)
    const response = {
      statusCode: 0, headers: {}, body: '',
      setHeader(key, value) { this.headers[key] = value },
      end(body) { this.body = body },
    }
    await route.handler({ url: '/dsh-dao-memory-napi/health' }, response)
    const health = JSON.parse(response.body)
    assert.equal(health.status, 'ok')
    assert.equal(health.driver, 'rust-napi')
    assert.equal(health.registeredTools.length, 7)
  } finally {
    await disposeHarness(h)
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})

test('remember -> worker -> candidate -> confirm -> active -> search on the Rust store', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-loop-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'))
  const h = makeHarness(store)
  try {
    applyMemory(h.ctx, baseConfig(dir, { workerIntervalMs: 15 }))
    const remember = h.tools.find((tool) => tool.name === 'dao_memory_remember')
    const search = h.tools.find((tool) => tool.name === 'dao_memory_search')
    const exec = { agent: undefined, signal: undefined }

    const queued = await remember.execute({
      body: 'the desk is oak', subjectId: 'desk', facetId: 'material', sourceRef: 'src-1',
      changeReason: 'user said', lang: 'en', subjectLabel: 'desk', facetLabel: 'material',
    }, exec)
    assert.match(String(queued), /candidate only; not active memory/)

    const candidates = await waitFor(async () => {
      const result = await store.listCandidates(scope, 10)
      return result.ok && result.value.length > 0 ? result.value : undefined
    })
    assert.ok(candidates !== undefined, 'worker should promote the ingest into a candidate root')
    assert.equal(candidates[0].root.status, 'candidate')
    assert.equal((await search.execute({ query: 'oak' }, exec)).includes('oak'), false)

    const admin = h.provided.get('daoMemoryAdmin')
    const confirmed = await admin.confirmCandidate(scope, { memoryId: candidates[0].root.memoryId })
    assert.equal(confirmed.ok, true)
    assert.equal(confirmed.value.status, 'active')
    assert.match(String(await search.execute({ query: 'oak' }, exec)), /the desk is oak/)

    const ingest = store.listIngest('t', 'src-1', 10)
    assert.equal(ingest.length, 1)
    assert.equal(ingest[0].status, 'committed')
  } finally {
    await disposeHarness(h)
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})

test('explicit user statement auto-writes active memory and the cold index sees it', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-autowrite-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'))
  const h = makeHarness(store)
  try {
    applyCold(h.ctx, { path: join(dir, 'cold.sqlite'), openAt: 'first-search', relationExpansion: 'off' })
    applyMemory(h.ctx, baseConfig(dir, { coldEnabled: true, coldRecallEnabled: true }))

    const result = await preStep(h, [userMessage('remember desk.finish is oak')])
    assert.equal(result.kind, 'enter')
    const memoryId = `conv-${createHash('sha256').update('desk\u0000finish').digest('hex').slice(0, 32)}`
    const read = await waitFor(async () => {
      const value = await store.read(scope, memoryId)
      return value.ok ? value : undefined
    })
    assert.ok(read !== undefined)
    assert.equal(read.value.root.status, 'active')
    assert.equal(read.value.revision.value.text, 'oak')

    const cold = h.provided.get('daoMemoryCold')
    const maintained = await cold.maintain()
    assert.equal(maintained.reconciled, 1)
    const hits = await cold.search({ scope, query: 'oak', limit: 10 })
    assert.equal(hits.hits.length, 1)
    assert.equal(hits.hits[0].memoryId, memoryId)
    assert.equal(hits.hits[0].docType, 'memory')
  } finally {
    await disposeHarness(h)
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})

test('admin erase hides and purges a Rust-store memory through the official Node admin', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-erase-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'))
  const h = makeHarness(store)
  try {
    applyMemory(h.ctx, baseConfig(dir))
    const now = Date.now()
    assert.equal((await store.commitRevision({
      revision: {
        revisionId: 'rev-e1', memoryId: 'mem-e1', generation: 1, schemaVersion: 1,
        kind: 'observation', authority: 'authoritative',
        value: { type: 'text', text: 'secret desk color' }, subjectId: 'desk', facetId: 'secret',
        sourceRefs: ['seq-e1'], changeReason: 'observed', contentHash: 'he1',
        observedAt: now, recordedAt: now,
      },
      scope, expectedGeneration: 1,
    })).ok, true)
    await store.putAlias({
      tenantId: scope.tenantId, workspaceId: scope.workspaceId, ownerId: scope.ownerId,
      subjectKey: 'desk', facetKey: 'secret', text: 'secret', lang: 'en', kind: 'pref',
      normalized: 'secret', sourceRef: 'seq-e1', changeReason: 'observed', status: 'active', createdAt: now,
    })
    const admin = h.provided.get('daoMemoryAdmin')
    const erased = await admin.erase(scope, { memoryId: 'mem-e1', reason: 'user requested' })
    assert.equal(erased.ok, true)
    const read = await store.read(scope, 'mem-e1')
    assert.equal(read.ok, false)
    assert.equal(store.checkErasure(scope, 'mem-e1')?.targetId, 'mem-e1')
    assert.deepEqual(store.listAliases(scope, 'desk', 'secret').value, [])
    const search = h.tools.find((tool) => tool.name === 'dao_memory_search')
    const text = await search.execute({ query: 'secret' }, { agent: undefined, signal: undefined })
    assert.equal(String(text).includes('secret desk color'), false)
  } finally {
    await disposeHarness(h)
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})


test('official Node dao-memory embedding client reaches a local provider through the Rust store plugin', async () => {
  const { createServer } = await import('node:http')
  const requests = []
  const server = createServer((req, res) => {
    const chunks = []
    req.on('data', (chunk) => chunks.push(chunk))
    req.on('end', () => {
      const body = Buffer.concat(chunks).toString('utf8')
      if (req.method === 'POST' && req.url === '/v1/embeddings') {
        const parsed = JSON.parse(body)
        const inputs = Array.isArray(parsed.input) ? parsed.input : [parsed.input]
        requests.push({ auth: req.headers.authorization, model: parsed.model, count: inputs.length })
        const data = inputs.map((_, index) => ({ index, embedding: [1, 0] }))
        res.writeHead(200, { 'content-type': 'application/json' })
        res.end(JSON.stringify({ data }))
        return
      }
      res.writeHead(404).end()
    })
  })
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const { port } = server.address()
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-embedding-'))
  const h = makeHarness(undefined)
  let store
  try {
    applyStorePlugin(h.ctx, { ledgerPath: join(dir, 'ledger.sqlite') })
    store = h.provided.get('daoMemoryStore')
    applyMemory(h.ctx, baseConfig(dir, {
      wakeSemantic: true,
      wakeSemanticGateRank: 1.0,
      wakeSemanticMinSimilarity: 0.1,
      aliasVectorIndexPath: join(dir, 'alias-vectors.json'),
      embedding: {
        enabled: true, provider: 'openai', model: 'test-embed', baseUrl: `http://127.0.0.1:${port}/v1`,
        apiKey: 'sk-local-test', dimensions: 2, normalize: false, timeoutMs: 3000, maxRetries: 0,
      },
    }))
    const client = h.provided.get('daoMemoryEmbedding')
    assert.ok(client !== undefined, 'official plugin must publish daoMemoryEmbedding')
    const probe = await client.probe()
    assert.equal(probe.dimensions, 2)
    assert.equal(probe.model, 'test-embed')
    const vectors = await client.embed(['black desk'])
    assert.deepEqual(vectors, [[1, 0]])
    assert.ok(requests.length >= 2)
    assert.equal(requests[0].auth, 'Bearer sk-local-test')
    assert.equal(requests[0].model, 'test-embed')
    const admin = h.provided.get('daoMemoryAdmin')
    const runtime = await admin.readRuntime()
    assert.equal(runtime.ok, true)
    assert.equal(runtime.value.embedding.enabled, true)
    assert.equal(runtime.value.embedding.model, 'test-embed')
  } finally {
    await disposeHarness(h)
    store?.close()
    await new Promise((resolve) => server.close(resolve))
    rmSync(dir, { recursive: true, force: true })
  }
})
