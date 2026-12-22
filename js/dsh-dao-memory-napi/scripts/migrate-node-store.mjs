// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Migrate an official Node.js DAO memory storage-domain JSON unit
 * (`$DSH_HOME/storages/dao_memory_store/<table>/<key>.json`, versions 9-12,
 * or the legacy single-file `<storages>/dao_memory_store.json`) into the Rust
 * SQLite ledger through the N-API `importBatch` method.
 *
 * Usage:
 *   node scripts/migrate-node-store.mjs [--source DIR] [--target FILE] [--confirm] [--json]
 *
 * Default is a dry run: records are validated in an in-memory Rust ledger and
 * counts are printed without touching the target file.
 */
import { createRequire } from 'node:module'
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const here = dirname(fileURLToPath(import.meta.url))
const packageRoot = resolve(here, '..')

const TABLES = ['roots', 'revisions', 'ingest', 'erasure_rules', 'facet_schemas', 'aliases']
const BATCH_KEYS = {
  roots: 'roots',
  revisions: 'revisions',
  ingest: 'ingest',
  erasure_rules: 'erasureRules',
  facet_schemas: 'facetSchemas',
  aliases: 'aliases',
}
const ACCEPTED_VERSIONS = new Set([9, 10, 11, 12])

function parseArgs(argv) {
  const args = { confirm: false, json: false, source: undefined, target: undefined }
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index]
    if (arg === '--confirm') args.confirm = true
    else if (arg === '--json') args.json = true
    else if (arg === '--source') args.source = argv[++index]
    else if (arg === '--target') args.target = argv[++index]
    else if (arg === '--help' || arg === '-h') {
      console.log('usage: migrate-node-store.mjs [--source DIR_OR_FILE] [--target LEDGER.sqlite] [--confirm] [--json]')
      process.exit(0)
    } else {
      console.error(`unknown argument: ${arg}`)
      process.exit(2)
    }
  }
  return args
}

function dshHome() {
  const value = process.env.DSH_HOME
  return value !== undefined && value.trim() !== '' ? value : join(homedir(), '.dsh')
}

function loadNative() {
  const platformDir = `${process.platform}-${process.arch}`
  for (const candidate of [
    process.env.DSH_DAO_NAPI_PATH,
    join(packageRoot, 'native', platformDir, 'dao_napi.node'),
    join(packageRoot, 'native', 'dao_napi.node'),
    join(packageRoot, 'native', 'dao_napi.dll'),
  ]) {
    if (typeof candidate === 'string' && candidate !== '' && existsSync(candidate)) return require(candidate)
  }
  throw new Error('dao-memory-napi: native addon not found; run scripts/build-native.mjs first')
}

function readRecordDocument(text) {
  const document = JSON.parse(text)
  if (document === null || typeof document !== 'object') return { skip: 'not-object' }
  if (typeof document.version !== 'number' || !ACCEPTED_VERSIONS.has(document.version)) {
    return { skip: `unsupported-version:${String(document.version)}` }
  }
  if (document.record === undefined) return { skip: 'missing-record' }
  return { version: document.version, record: document.record }
}

function readSource(source) {
  const summary = { source, format: 'per-record', tables: {}, skipped: [] }
  const batches = Object.fromEntries(Object.values(BATCH_KEYS).map((key) => [key, []]))
  let unitDir = source
  if (existsSync(source) && statSync(source).isFile()) {
    const document = JSON.parse(readFileSync(source, 'utf8'))
    if (typeof document?.unit?.version !== 'number' || !ACCEPTED_VERSIONS.has(document.unit.version)) {
      throw new Error(`unsupported unit version: ${String(document?.unit?.version)}`)
    }
    summary.format = 'single-file'
    for (const table of TABLES) {
      const records = document.tables?.[table] ?? {}
      for (const [key, record] of Object.entries(records)) {
        batches[BATCH_KEYS[table]].push(record)
        summary.tables[table] = (summary.tables[table] ?? 0) + 1
        void key
      }
    }
    return { batches, summary }
  }
  if (!existsSync(unitDir)) {
    const legacy = `${unitDir}.json`
    if (existsSync(legacy)) return readSource(legacy)
    throw new Error(`Node DAO store not found at ${unitDir}`)
  }
  for (const table of TABLES) {
    const tableDir = join(unitDir, table)
    if (!existsSync(tableDir) || !statSync(tableDir).isDirectory()) continue
    let count = 0
    for (const file of readdirSync(tableDir).sort()) {
      if (!file.endsWith('.json')) continue
      try {
        const parsed = readRecordDocument(readFileSync(join(tableDir, file), 'utf8'))
        if (parsed.skip !== undefined) {
          summary.skipped.push({ table, file, reason: parsed.skip })
          continue
        }
        batches[BATCH_KEYS[table]].push(parsed.record)
        count += 1
      } catch (error) {
        summary.skipped.push({ table, file, reason: error instanceof Error ? error.message : String(error) })
      }
    }
    summary.tables[table] = count
  }
  return { batches, summary }
}

function copyAuxiliaryFiles(storagesDir, targetDir, report) {
  const copied = []
  const files = [
    'dao-forgetting-proposals.json',
    'dao-memory-p2.json',
    'dao-alias-vectors.json',
    'dao-memory-vectors.json',
    'dao-memory-cold.sqlite',
  ]
  for (const name of files) {
    const from = join(storagesDir, name)
    if (!existsSync(from)) continue
    const to = join(targetDir, name)
    if (existsSync(to)) continue
    copyFileSync(from, to)
    copied.push(name)
  }
  const workingMemory = join(storagesDir, 'dao-working-memory')
  const targetWorkingMemory = join(targetDir, 'dao-working-memory')
  if (existsSync(workingMemory) && !existsSync(targetWorkingMemory)) {
    mkdirSync(targetWorkingMemory, { recursive: true })
    for (const file of readdirSync(workingMemory)) {
      if (file.endsWith('.json')) copyFileSync(join(workingMemory, file), join(targetWorkingMemory, file))
    }
    copied.push('dao-working-memory/')
  }
  report.copiedAuxiliary = copied
}

async function main() {
  const args = parseArgs(process.argv.slice(2))
  const home = dshHome()
  const source = resolve(args.source ?? join(home, 'storages', 'dao_memory_store'))
  const target = resolve(args.target ?? join(home, 'storages', 'dao-napi', 'ledger.sqlite'))
  const { batches, summary } = readSource(source)
  const native = loadNative()
  // Node's purge deletes revision bodies and leaves the deleted root's
  // headRevisionId dangling. The Rust ledger keeps a content-free tombstone
  // revision as the head; synthesize one per orphan deleted root so the
  // batch satisfies the deferred foreign key and read_history returns [].
  const revisionIds = new Set(batches.revisions.map((revision) => revision.revisionId))
  const tombstones = []
  let orphanNonDeleted = 0
  for (const root of batches.roots) {
    if (revisionIds.has(root.headRevisionId)) continue
    if (root.status !== 'deleted') {
      orphanNonDeleted += 1
      continue
    }
    const tombstoneId = `__ledger_purged__/${root.memoryId}`
    const tombstone = {
      revisionId: tombstoneId,
      memoryId: root.memoryId,
      generation: root.generation,
      schemaVersion: root.schemaVersion ?? 1,
      kind: 'observation',
      authority: 'inferred',
      value: { type: 'text', text: '' },
      subjectId: 'erased',
      facetId: 'erased',
      sourceRefs: ['erasure:purged'],
      observedAt: 0,
      recordedAt: 0,
      changeReason: 'migrated purge tombstone',
      contentHash: 'sha256:purged',
    }
    tombstones.push(tombstone)
    revisionIds.add(tombstoneId)
    root.headRevisionId = tombstoneId
    root.erasureReceipt = JSON.stringify({ state: 'purged', note: 'migrated from Node store' })
  }
  batches.revisions.push(...tombstones)
  // Drop supersedes pointers whose target no longer exists (defensive; none
  // are expected in a healthy Node store).
  let danglingSupersedes = 0
  for (const revision of batches.revisions) {
    if (revision.supersedesRevisionId !== undefined && !revisionIds.has(revision.supersedesRevisionId)) {
      delete revision.supersedesRevisionId
      danglingSupersedes += 1
    }
  }
  const counts = Object.fromEntries(Object.keys(batches).map((key) => [key, batches[key].length]))
  const report = {
    mode: args.confirm ? 'confirm' : 'dry-run', source, target, counts,
    skipped: summary.skipped.length, skippedSamples: summary.skipped.slice(0, 5),
    synthesizedTombstones: tombstones.length, orphanNonDeleted, danglingSupersedes,
  }

  if (orphanNonDeleted > 0) {
    report.ok = false
    report.error = `${orphanNonDeleted} non-deleted root(s) reference a missing head revision`
    printReport(report, args.json)
    process.exit(1)
  }
  if (!args.confirm) {
    const probe = new native.NativeMemoryStore(undefined, {})
    try {
      const result = probe.importBatch(batches)
      report.ok = result.ok === true
      if (!result.ok) report.error = result
      else report.validated = result.value
    } finally {
      probe.close()
    }
    report.sourceTables = summary.tables
    printReport(report, args.json)
    process.exit(report.ok ? 0 : 1)
  }

  if (existsSync(target) && statSync(target).size > 0) {
    report.ok = false
    report.error = `target already exists and is not empty: ${target}`
    printReport(report, args.json)
    process.exit(1)
  }
  const targetDir = dirname(target)
  mkdirSync(targetDir, { recursive: true })
  const staging = join(targetDir, `.migrate-${basename(target)}-${process.pid}.tmp`)
  for (const suffix of ['', '-wal', '-shm']) rmSync(`${staging}${suffix}`, { force: true })
  const store = new native.NativeMemoryStore(staging, {})
  try {
    const result = store.importBatch(batches)
    if (!result.ok) {
      report.ok = false
      report.error = result
      printReport(report, args.json)
      process.exit(1)
    }
    report.imported = result.value
    store.close()
  } catch (error) {
    store.close()
    for (const suffix of ['', '-wal', '-shm']) rmSync(`${staging}${suffix}`, { force: true })
    throw error
  }
  renameSync(staging, target)
  for (const suffix of ['-wal', '-shm']) rmSync(`${staging}${suffix}`, { force: true })
  if (args.source === undefined) copyAuxiliaryFiles(join(home, 'storages'), targetDir, report)
  report.ok = true
  printReport(report, args.json)
}

function printReport(report, json) {
  if (json) {
    console.log(JSON.stringify(report, null, 2))
    return
  }
  console.log(`[dao-memory-napi migration] ${report.mode}`)
  console.log(`source: ${report.source}`)
  console.log(`target: ${report.target}`)
  console.log(`records: ${JSON.stringify(report.counts)}`)
  if (report.sourceTables !== undefined) console.log(`source tables: ${JSON.stringify(report.sourceTables)}`)
  if (report.skipped > 0) console.log(`skipped: ${report.skipped} (${JSON.stringify(report.skippedSamples)})`)
  if (report.synthesizedTombstones > 0) console.log(`synthesized tombstones for purged roots: ${report.synthesizedTombstones}`)
  if (report.danglingSupersedes > 0) console.log(`dropped dangling supersedes pointers: ${report.danglingSupersedes}`)
  if (report.validated !== undefined) console.log(`validated: ${JSON.stringify(report.validated)}`)
  if (report.imported !== undefined) console.log(`imported: ${JSON.stringify(report.imported)}`)
  if (report.copiedAuxiliary !== undefined && report.copiedAuxiliary.length > 0) {
    console.log(`copied auxiliary: ${report.copiedAuxiliary.join(', ')}`)
  }
  console.log(report.ok ? 'RESULT=PASS' : `RESULT=FAIL ${JSON.stringify(report.error)}`)
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error))
  process.exit(1)
})
