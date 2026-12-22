// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/** Migration from the official Node storage-domain per-record JSON layout. */
import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const script = join(dirname(fileURLToPath(import.meta.url)), '..', 'scripts', 'migrate-node-store.mjs')

function writeRecord(source, table, key, record, version = 12) {
  const dir = join(source, table)
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, `${key}.json`), JSON.stringify({ version, record }) + '\n')
}

test('migrate-node-store dry-run and confirm import Node per-record JSON into Rust SQLite', () => {
  const root = mkdtempSync(join(tmpdir(), 'dao-napi-migrate-'))
  const source = join(root, 'dao_memory_store')
  const target = join(root, 'out', 'ledger.sqlite')
  try {
    const scope = { tenantId: 'local', workspaceId: 'workspace', ownerId: 'host' }
    const now = 1_700_000_000_000
    writeRecord(source, 'roots', 'r-mem-1', {
      memoryId: 'mem-1', ...scope, generation: 1, headRevisionId: 'rev-1',
      status: 'active', schemaVersion: 1,
    })
    writeRecord(source, 'revisions', 'rev-1', {
      revisionId: 'rev-1', memoryId: 'mem-1', generation: 1, schemaVersion: 1, kind: 'observation',
      authority: 'authoritative', value: { type: 'text', text: 'the desk is black' },
      subjectId: 'desk', facetId: 'color', sourceRefs: ['seq-1'], changeReason: 'observed',
      contentHash: 'h1', observedAt: now, recordedAt: now,
    })
    writeRecord(source, 'aliases', 'alias-1', {
      ...scope, subjectKey: 'desk', facetKey: 'color', text: '黑色', lang: 'zh-CN',
      kind: 'pref', normalized: '黑色', sourceRef: 'seq-1', changeReason: 'observed',
      status: 'active', createdAt: now,
    })
    // A purged Node root keeps a dangling headRevisionId; migration synthesizes a tombstone.
    writeRecord(source, 'roots', 'r-purged', {
      memoryId: 'purged-1', ...scope, generation: 3, headRevisionId: 'rev-deleted-long-ago',
      status: 'deleted', schemaVersion: 1,
    }, 9)
    writeRecord(source, 'facet_schemas', 'schema-1', {
      objectType: 'furniture', facetId: 'color', dataType: 'text', sensitivity: 'public',
      visibilityLayer: 'default', defaultVisible: true, version: 1,
    })

    const dry = spawnSync(process.execPath, [script, '--source', source, '--target', target, '--json'], { encoding: 'utf8' })
    assert.equal(dry.status, 0, dry.stderr)
    const dryReport = JSON.parse(dry.stdout)
    assert.equal(dryReport.ok, true)
    assert.equal(dryReport.synthesizedTombstones, 1)
    assert.deepEqual(dryReport.validated, { aliases: 1, erasureRules: 0, facetSchemas: 1, ingest: 0, revisions: 2, roots: 2 })

    const confirm = spawnSync(process.execPath, [script, '--source', source, '--target', target, '--confirm', '--json'], { encoding: 'utf8' })
    assert.equal(confirm.status, 0, confirm.stderr)
    const confirmReport = JSON.parse(confirm.stdout)
    assert.equal(confirmReport.ok, true)
    assert.equal(confirmReport.imported.revisions, 2)

    const native = require('../native/dao_napi.node')
    const store = new native.NativeMemoryStore(target, {})
    try {
      const read = store.read(scope, 'mem-1')
      assert.equal(read.ok, true)
      assert.equal(read.value.revision.value.text, 'the desk is black')
      const active = store.listActive(scope, 10)
      assert.equal(active.ok, true)
      assert.equal(active.value.length, 1)
      assert.equal(active.value[0].aliases[0].text, '黑色')
      const purged = store.read(scope, 'purged-1')
      assert.equal(purged.ok, false)
      const candidates = store.listCandidates(scope, 10)
      assert.equal(candidates.ok, true)
    } finally {
      store.close()
    }
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('migrate-node-store rejects a non-empty target without touching it', () => {
  const root = mkdtempSync(join(tmpdir(), 'dao-napi-migrate-existing-'))
  const source = join(root, 'dao_memory_store')
  const target = join(root, 'ledger.sqlite')
  try {
    const scope = { tenantId: 'local', workspaceId: 'workspace', ownerId: 'host' }
    writeRecord(source, 'roots', 'r-mem-1', {
      memoryId: 'mem-1', ...scope, generation: 1, headRevisionId: 'rev-1',
      status: 'active', schemaVersion: 1,
    })
    writeRecord(source, 'revisions', 'rev-1', {
      revisionId: 'rev-1', memoryId: 'mem-1', generation: 1, schemaVersion: 1, kind: 'observation',
      authority: 'authoritative', value: { type: 'text', text: 'the desk is black' },
      subjectId: 'desk', facetId: 'color', sourceRefs: ['seq-1'], changeReason: 'observed',
      contentHash: 'h1', observedAt: 100, recordedAt: 100,
    })
    writeFileSync(target, 'existing-ledger')
    const confirm = spawnSync(process.execPath, [script, '--source', source, '--target', target, '--confirm', '--json'], { encoding: 'utf8' })
    assert.equal(confirm.status, 1)
    const report = JSON.parse(confirm.stdout)
    assert.equal(report.ok, false)
    assert.match(report.error, /target already exists and is not empty/)
    assert.equal(spawnSync(process.execPath, ['-e', `process.stdout.write(require('node:fs').readFileSync(${JSON.stringify(target)}, 'utf8'))`], { encoding: 'utf8' }).stdout, 'existing-ledger')
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('migrate-node-store skips malformed or unsupported per-record files and still validates valid records', () => {
  const root = mkdtempSync(join(tmpdir(), 'dao-napi-migrate-malformed-'))
  const source = join(root, 'dao_memory_store')
  const target = join(root, 'ledger.sqlite')
  try {
    const scope = { tenantId: 'local', workspaceId: 'workspace', ownerId: 'host' }
    writeRecord(source, 'roots', 'r-mem-1', {
      memoryId: 'mem-1', ...scope, generation: 1, headRevisionId: 'rev-1',
      status: 'active', schemaVersion: 1,
    })
    writeRecord(source, 'revisions', 'rev-1', {
      revisionId: 'rev-1', memoryId: 'mem-1', generation: 1, schemaVersion: 1, kind: 'observation',
      authority: 'authoritative', value: { type: 'text', text: 'the desk is black' },
      subjectId: 'desk', facetId: 'color', sourceRefs: ['seq-1'], changeReason: 'observed',
      contentHash: 'h1', observedAt: 100, recordedAt: 100,
    })
    mkdirSync(join(source, 'aliases'), { recursive: true })
    writeFileSync(join(source, 'aliases', 'corrupt.json'), '{not json')
    writeFileSync(join(source, 'aliases', 'old.json'), JSON.stringify({ version: 8, record: {} }))
    writeFileSync(join(source, 'aliases', 'empty.json'), JSON.stringify({ version: 12 }))
    const dry = spawnSync(process.execPath, [script, '--source', source, '--target', target, '--json'], { encoding: 'utf8' })
    assert.equal(dry.status, 0, dry.stderr)
    const report = JSON.parse(dry.stdout)
    assert.equal(report.ok, true)
    assert.equal(report.skipped, 3)
    assert.deepEqual(report.validated.roots, 1)
    assert.deepEqual(report.validated.revisions, 1)
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('migrate-node-store rejects an unsupported legacy single-file version', () => {
  const root = mkdtempSync(join(tmpdir(), 'dao-napi-migrate-single-'))
  const source = join(root, 'dao_memory_store.json')
  const target = join(root, 'ledger.sqlite')
  try {
    writeFileSync(source, JSON.stringify({ unit: { version: 8 }, tables: {} }))
    const result = spawnSync(process.execPath, [script, '--source', source, '--target', target, '--json'], { encoding: 'utf8' })
    assert.equal(result.status, 1)
    assert.match(result.stderr, /unsupported unit version: 8/)
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})
