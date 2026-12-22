// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * DSH bundle entry: provides `ctx.daoMemoryStore` backed by the Rust SQLite
 * ledger through the N-API addon (`native/dao_napi.node`). The official
 * `@deepseek-ai/dsh-dao-*` Cordis packages mounted after this row run their
 * unchanged wake/recall, worker, tool and UI logic on top of this provider.
 */

import { createRequire } from 'node:module'
import { existsSync, mkdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const here = dirname(fileURLToPath(import.meta.url))
const packageRoot = dirname(here)

/** Cordis plugin identity. */
export const name = 'dao-memory-store-rust'

/** This provider needs no Cordis service; it only opens the Rust ledger. */
export const inject = []

function resolveDshHome() {
  const value = process.env.DSH_HOME
  return value !== undefined && value.trim() !== '' ? value : join(homedir(), '.dsh')
}

let cachedNative

function loadNative() {
  if (cachedNative !== undefined) return cachedNative
  const override = process.env.DSH_DAO_NAPI_PATH
  const platformDir = `${process.platform}-${process.arch}`
  const candidates = [
    override,
    join(packageRoot, 'native', platformDir, 'dao_napi.node'),
    join(packageRoot, 'native', 'dao_napi.node'),
    join(packageRoot, 'native', 'dao_napi.dll'),
  ].filter((candidate) => typeof candidate === 'string' && candidate !== '')
  const failures = []
  for (const candidate of candidates) {
    if (!existsSync(candidate)) continue
    try {
      cachedNative = require(candidate)
      return cachedNative
    } catch (error) {
      failures.push(`${candidate}: ${error instanceof Error ? error.message : String(error)}`)
    }
  }
  throw new Error(`dao-memory-napi: cannot load native addon (${failures.join('; ') || 'file missing'})`)
}


const FACET_VALUE_KEYS = {
  text: ['type', 'text'],
  number: ['type', 'number', 'unit'],
  boolean: ['type', 'boolean'],
  enum: ['type', 'value'],
  ref: ['type', 'ref'],
}

/**
 * Rust serde_json maps are key-sorted; the Node contracts build facet values
 * as `{type, ...}` and some callers compare `JSON.stringify(value)` (UI update
 * hash check). Rebuild facet-value objects in the Node key order while
 * preserving every other field.
 */
export function normalizeWire(value) {
  if (Array.isArray(value)) return value.map(normalizeWire)
  if (value === null || typeof value !== 'object') return value
  const keys = Object.keys(value)
  const order = typeof value.type === 'string' ? FACET_VALUE_KEYS[value.type] : undefined
  if (order !== undefined) {
    const out = {}
    for (const key of order) if (value[key] !== undefined) out[key] = normalizeWire(value[key])
    for (const key of keys) if (!(key in out)) out[key] = normalizeWire(value[key])
    return out
  }
  const out = {}
  for (const key of keys) out[key] = normalizeWire(value[key])
  return out
}

/**
 * JavaScript facade over the N-API `NativeMemoryStore` with the exact
 * synchronous/asynchronous split and undefined/null conventions of the
 * official `DaoMemoryStore` class.
 */
export class NativeStoreAdapter {
  /**
   * @param {string | undefined} ledgerPath SQLite ledger path; omitted uses an in-memory ledger.
   * @param {Record<string, unknown>} [options] retry/capacity options.
   */
  constructor(ledgerPath, options = {}) {
    this.ledgerPath = ledgerPath ?? null
    this.native = new (loadNative().NativeMemoryStore)(ledgerPath ?? undefined, options)
    this.limitKeys = { ...options }
  }

  _call(method, ...args) {
    return normalizeWire(this.native[method](...args))
  }

  checkErasure(scope, memoryId) {
    const rule = this._call('checkErasure', scope, memoryId)
    return rule === null ? undefined : rule
  }

  checkSourceErasure(scope, sourceRef) {
    const rule = this._call('checkSourceErasure', scope, sourceRef)
    return rule === null ? undefined : rule
  }

  async read(scope, memoryId) {
    return this._call('read', scope, memoryId)
  }

  readHistory(scope, memoryId) {
    return this._call('readHistory', scope, memoryId)
  }

  readObject(scope, subjectId, asOf) {
    return this._call('readObject', scope, subjectId, asOf)
  }

  queryHot(scope, subjectId, limit, filter) {
    return this._call('queryHot', scope, subjectId, limit, filter)
  }

  listActive(scope, limit, offset = 0) {
    return this._call('listActive', scope, limit, offset)
  }

  listReview(scope, limit) {
    return this._call('listReview', scope, limit)
  }

  listCandidates(scope, limit) {
    return this._call('listCandidates', scope, limit)
  }

  listIngest(tenantId, prefix, limit) {
    return this._call('listIngest', tenantId, prefix, limit)
  }

  listDedupe(tenantId, limit) {
    return this._call('listDedupe', tenantId, limit)
  }

  scanRevisions(scope, options) {
    return this._call('scanRevisions', scope, options)
  }

  async commitRevision(command) {
    return this._call('commitRevision', command)
  }

  async compareAndSetRoot(scope, memoryId, expectedGeneration, status) {
    return this._call('compareAndSetRoot', scope, memoryId, expectedGeneration, status)
  }

  async enqueue(command) {
    return this._call('enqueue', command)
  }

  async lease(now, leaseMs) {
    const result = this._call('lease', now, leaseMs)
    if (result.ok && result.value === null) return { ok: true, value: undefined }
    return result
  }

  async extract(operationId, resultRevisionId) {
    return this._call('extract', operationId, resultRevisionId)
  }

  async stage(operationId, candidates, resultRevisionId) {
    return this._call('stage', operationId, candidates, resultRevisionId)
  }

  async settle(operationId, reason) {
    return this._call('settle', operationId, reason)
  }

  async complete(operationId, resultRevisionId) {
    return this._call('complete', operationId, resultRevisionId)
  }

  async recordDedupe(operationId, canonicalMemoryId, at) {
    return this._call('recordDedupe', operationId, canonicalMemoryId, at)
  }

  async fail(operationId, error, now) {
    return this._call('fail', operationId, error, now)
  }

  async applyErasure(rule) {
    return this._call('applyErasure', rule)
  }

  async reconcile() {
    return this._call('reconcile')
  }

  async putAlias(alias) {
    return this._call('putAlias', alias)
  }

  async retireAlias(scope, subjectKey, facetKey, normalized, at) {
    return this._call('retireAlias', scope, subjectKey, facetKey, normalized, at)
  }

  async promoteAliases(scope, subjectKey, facetKey) {
    return this._call('promoteAliases', scope, subjectKey, facetKey)
  }

  listAliases(scope, subjectKey, facetKey) {
    return this._call('listAliases', scope, subjectKey, facetKey)
  }

  async purgeCommitted(scope, memoryId) {
    return this._call('purgeCommitted', scope, memoryId)
  }

  async registerFacetSchema(schema) {
    return this._call('registerFacetSchema', schema)
  }

  listFacetSchemas(objectType) {
    return this._call('listFacetSchemas', objectType)
  }

  /** Release the SQLite handle and writer lock. */
  close() {
    return this.native.close()
  }
}

/**
 * Mount the Rust-backed store as `ctx.daoMemoryStore`.
 * @param {import('@deepseek-ai/cordis').Context} ctx Cordis context.
 * @param {Record<string, unknown>} [config] plugin config.
 */
function registeredDaoTools(ctx) {
  try {
    const tools = ctx.get?.('tools') ?? ctx.tools
    const all = typeof tools?.getAll === 'function' ? tools.getAll() : []
    return all
      .map((tool) => tool?.name)
      .filter((toolName) => typeof toolName === 'string' && toolName.startsWith('dao_memory_'))
      .sort()
  } catch {
    return []
  }
}

export function apply(ctx, config = {}) {
  const configuredPath = typeof config.ledgerPath === 'string' && config.ledgerPath.trim() !== ''
    ? config.ledgerPath
    : join(resolveDshHome(), 'storages', 'dao-napi', 'ledger.sqlite')
  const ledgerPath = resolve(configuredPath)
  mkdirSync(dirname(ledgerPath), { recursive: true })
  const store = new NativeStoreAdapter(ledgerPath, config)
  const nativeVersion = (() => {
    try {
      return loadNative().daoNapiVersion()
    } catch {
      return 'unknown'
    }
  })()
  ctx.provide('daoMemoryStore', store)
  if (ctx.logger !== undefined && typeof ctx.logger.info === 'function') {
    ctx.logger.info(`[${name}] Rust ledger provider ready (${ledgerPath})`)
  }
  ctx.effect(() => () => {
    store.close()
  }, 'dao-memory-store-rust.close')

  // Optional anonymous readiness route: safe booleans and tool names only, no
  // paths, memory bodies or credentials.
  ctx.inject?.(['webServer'], (web) => {
    const server = web?.webServer ?? web?.get?.('webServer')
    if (server === undefined || typeof server.register !== 'function') return
    web.effect(() => {
      const dispose = server.register({
        kind: 'exact',
        auth: 'anonymous',
        path: '/dsh-dao-memory-napi/health',
        handler: async (request, response) => {
          const payload = {
            status: store.native.isOpen() ? 'ok' : 'degraded',
            plugin: 'dsh-dao-memory-napi',
            driver: 'rust-napi',
            nativeVersion,
            ledgerOpen: store.native.isOpen(),
            registeredTools: registeredDaoTools(ctx),
          }
          response.statusCode = 200
          response.setHeader('content-type', 'application/json; charset=utf-8')
          response.end(JSON.stringify(payload))
        },
      })
      return () => {
        if (typeof dispose === 'function') dispose()
      }
    }, 'dao-memory-store-rust.health')
  })
}
