// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { NativeStoreAdapter, normalizeWire } from '../lib/index.js'

const scope = { tenantId: 't', workspaceId: 'w', ownerId: 'o' }

function baseRevision(overrides = {}) {
  return {
    revisionId: 'rev-1',
    memoryId: 'mem-1',
    generation: 1,
    schemaVersion: 1,
    kind: 'observation',
    authority: 'authoritative',
    value: { type: 'text', text: 'the desk is black' },
    subjectId: 'desk',
    facetId: 'color',
    sourceRefs: ['seq-1'],
    changeReason: 'observed',
    contentHash: 'h1',
    observedAt: 100,
    recordedAt: 100,
    ...overrides,
  }
}

async function withStore(fn, options = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-test-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'), options)
  try {
    return await fn(store, dir)
  } finally {
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
}

test('commit, read, history, active list, object view and hot query', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-test-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'))
  try {
    assert.deepEqual(await store.commitRevision({ revision: baseRevision(), scope, expectedGeneration: 1 }), { ok: true, value: 1 })
    const read = await store.read(scope, 'mem-1')
    assert.equal(read.ok, true)
    assert.equal(read.value.revision.contentHash, 'h1')
    assert.deepEqual(Object.keys(read.value.revision.value), ['type', 'text'])
    assert.equal(JSON.stringify(read.value.revision.value), '{"type":"text","text":"the desk is black"}')
    assert.equal(read.value.root.headRevisionId, 'rev-1')

    const next = baseRevision({
      revisionId: 'rev-2', generation: 2, value: { type: 'text', text: 'the desk is oak' },
      contentHash: 'h2', observedAt: 200, recordedAt: 200, supersedesRevisionId: 'rev-1',
    })
    assert.deepEqual(await store.commitRevision({ revision: next, scope, expectedGeneration: 2 }), { ok: true, value: 2 })
    const history = store.readHistory(scope, 'mem-1')
    assert.equal(history.ok, true)
    assert.deepEqual(history.value.map((revision) => revision.revisionId), ['rev-1', 'rev-2'])

    await store.putAlias({
      tenantId: 't', workspaceId: 'w', ownerId: 'o', subjectKey: 'desk', facetKey: 'color',
      text: '黑色', lang: 'zh-CN', kind: 'pref', normalized: '黑色', sourceRef: 'seq-1',
      changeReason: 'observed', status: 'active', createdAt: 100,
    })
    const active = store.listActive(scope, 10)
    assert.equal(active.ok, true)
    assert.equal(active.value.length, 1)
    assert.equal(active.value[0].aliases.length, 1)

    assert.deepEqual(await store.commitRevision({
      revision: baseRevision({
        revisionId: 'rev-3', memoryId: 'mem-2', subjectId: 'desk', facetId: 'color',
        value: { type: 'text', text: 'black' }, contentHash: 'h3', observedAt: 300, recordedAt: 300,
      }),
      scope, expectedGeneration: 1,
    }), { ok: true, value: 1 })
    const object = store.readObject(scope, 'desk', 300)
    assert.equal(object.ok, true)
    assert.equal(object.value.length, 2)
    assert.equal(object.value.every((item) => item.conflict === true), true)

    const hot = store.queryHot(scope, 'desk', 10, { facetPrefix: 'color', observedAfter: 150, observedBefore: 250, space: undefined })
    assert.equal(hot.ok, true)
    assert.equal(hot.value.length, 1)
    assert.equal(hot.value[0].revision.revisionId, 'rev-2')

    const page = store.scanRevisions(scope, { limit: 1 })
    assert.equal(page.length, 1)
    assert.equal(page[0].revision.revisionId, 'rev-1')
    const nextPage = store.scanRevisions(scope, { afterRecordedAt: page[0].revision.recordedAt, afterRevisionId: page[0].revision.revisionId, limit: 10 })
    assert.deepEqual(nextPage.map((item) => item.revision.revisionId), ['rev-2', 'rev-3'])
  } finally {
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})

test('outbox lifecycle and dedupe trace', async () => {
  await withStore(async (store) => {
    const enqueued = await store.enqueue({
      scope, sourceRef: 'source-1', extractorVersion: 'v1', changeReason: 'observed',
      candidate: { subjectId: 'desk', facetId: 'size', body: 'large', sourceRef: 'source-1' },
    })
    assert.equal(enqueued.ok, true)
    assert.deepEqual(await store.lease(1000, 5000).then((result) => result.value.status), 'leased')
    const extracted = await store.extract(enqueued.value, 'rev-candidate')
    assert.equal(extracted.ok, true)
    assert.equal(extracted.value.status, 'extracted')
    const staged = await store.stage(enqueued.value, [{ subjectId: 'desk', facetId: 'size', body: 'large' }], 'rev-candidate')
    assert.equal(staged.ok, true)
    const dedupe = await store.recordDedupe(enqueued.value, 'mem-existing', 2000)
    assert.equal(dedupe.ok, true)
    assert.equal(dedupe.value.dedupe.canonicalMemoryId, 'mem-existing')
    const completed = await store.complete(enqueued.value, 'rev-candidate')
    assert.equal(completed.ok, true)
    assert.equal(completed.value.status, 'committed')
    const records = store.listIngest('t', 'source-', 10)
    assert.equal(records.length, 1)
    assert.equal(records[0].dedupe.canonicalMemoryId, 'mem-existing')
    assert.equal(store.listDedupe('t', 10).length, 1)
    assert.equal((await store.reconcile()).ok, true)
  })
})

test('erasure rules hide reads and purge removes bodies and aliases', async () => {
  await withStore(async (store) => {
    await store.commitRevision({ revision: baseRevision(), scope, expectedGeneration: 1 })
    await store.putAlias({
      tenantId: 't', workspaceId: 'w', ownerId: 'o', subjectKey: 'desk', facetKey: 'color',
      text: '黑色', lang: 'zh-CN', kind: 'pref', normalized: '黑色', sourceRef: 'seq-1',
      changeReason: 'observed', status: 'active', createdAt: 100,
    })
    const rule = { ruleId: 'rule-1', targetType: 'memory', targetId: 'mem-1', reason: 'user request', createdAt: 500 }
    assert.equal((await store.applyErasure(rule)).ok, true)
    assert.equal(store.checkErasure(scope, 'mem-1').ruleId, 'rule-1')
    assert.equal((await store.read(scope, 'mem-1')).ok, false)
    const deleted = await store.compareAndSetRoot(scope, 'mem-1', 1, 'deleted')
    assert.deepEqual(deleted, { ok: true, value: 2 })
    const purged = await store.purgeCommitted(scope, 'mem-1')
    assert.deepEqual(purged, { ok: true, value: 1 })
    assert.equal((await store.purgeCommitted(scope, 'mem-1')).ok, true)
    assert.deepEqual(store.listAliases(scope, 'desk').value, [])
    assert.equal(store.scanRevisions(scope, { limit: 10 }).length, 0)
  })
})

test('facet schemas and alias retire/promote', async () => {
  await withStore(async (store) => {
    const schema = { objectType: 'furniture', facetId: 'color', dataType: 'text', sensitivity: 'public', visibilityLayer: 'default', defaultVisible: true, version: 1 }
    assert.equal((await store.registerFacetSchema(schema)).ok, true)
    assert.deepEqual(store.listFacetSchemas('furniture').value, [schema])
    const alias = {
      tenantId: 't', workspaceId: 'w', ownerId: 'o', subjectKey: 'desk', facetKey: 'color',
      text: '黑色', lang: 'zh-CN', kind: 'pref', normalized: '黑色', sourceRef: 'seq-1',
      changeReason: 'observed', status: 'candidate', createdAt: 100,
    }
    assert.equal((await store.putAlias(alias)).ok, true)
    assert.deepEqual(await store.promoteAliases(scope, 'desk', 'color'), { ok: true, value: 1 })
    assert.equal(store.listAliases(scope, 'desk', 'color').value[0].status, 'active')
    assert.deepEqual(await store.retireAlias(scope, 'desk', 'color', '黑色', 200), { ok: true, value: 1 })
    assert.deepEqual(store.listAliases(scope, 'desk', 'color').value, [])
  })
})


test('candidate and review listings are synchronous like the official store contract', async () => {
  await withStore((store) => {
    const scope = { tenantId: 't', workspaceId: 'w', ownerId: 'o' }
    const review = store.listReview(scope, 10)
    assert.equal(typeof review.then, 'undefined')
    assert.equal(review.ok, true)
    const candidates = store.listCandidates(scope, 10)
    assert.equal(typeof candidates.then, 'undefined')
    assert.equal(candidates.ok, true)
  })
})

test('normalizeWire preserves known facet-value key order and appends extra keys', () => {
  const normalized = normalizeWire({
    confidence: 0.9,
    number: 3,
    type: 'number',
    unit: 'kg',
    nested: { z: 1, a: { text: 'x', type: 'text', extra: true } },
  })
  assert.deepEqual(Object.keys(normalized), ['type', 'number', 'unit', 'confidence', 'nested'])
  assert.deepEqual(Object.keys(normalized.nested.a), ['type', 'text', 'extra'])
  assert.equal(JSON.stringify(normalized), '{"type":"number","number":3,"unit":"kg","confidence":0.9,"nested":{"z":1,"a":{"type":"text","text":"x","extra":true}}}')
})

test('close is idempotent and reports whether a handle was released', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'dao-napi-close-'))
  const store = new NativeStoreAdapter(join(dir, 'ledger.sqlite'))
  try {
    assert.equal(store.close(), true)
    assert.equal(store.close(), false)
    assert.equal(store.native.isOpen(), false)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
