#!/usr/bin/env node
// Regenerates fixtures/cold-number-golden.json from the running Node/V8 engine.
// Usage: node crates/core/dao-core/tests/fixtures/generate-cold-number-golden.mjs > crates/core/dao-core/tests/fixtures/cold-number-golden.json
import { createHash } from 'node:crypto'

function canonicalJson(value) {
  if (value === null || typeof value === 'boolean' || typeof value === 'string') return JSON.stringify(value)
  if (typeof value === 'number') return Number.isFinite(value) ? JSON.stringify(value) : 'null'
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(',')}]`
  if (typeof value === 'object') {
    const record = value
    return `{${Object.keys(record)
      .filter(key => record[key] !== undefined)
      .sort()
      .map(key => `${JSON.stringify(key)}:${canonicalJson(record[key])}`)
      .join(',')}}`
  }
  return 'null'
}

function episodeContentHash(eventType, data) {
  const payload = data === undefined ? { type: eventType } : { type: eventType, data }
  return createHash('sha256').update(canonicalJson(payload)).digest('hex')
}

function bitsOf(value) {
  const view = new DataView(new ArrayBuffer(8))
  view.setFloat64(0, value, false)
  return view.getBigUint64(0, false).toString(16).padStart(16, '0')
}

const numbers = [
  0, -0, 1, -1, 0.1, 1.5, 1e-6, 1e-7, 1e-5, 1e20, 1e21, 1e22,
  1.5e300, 5e-324, 1e-323, 2.2250738585072014e-308, 1.7976931348623157e308,
  123.45, 1.2345678901234567, 1.2345678901234568e20,
  9007199254740991, 9007199254740992, -1e-7, -1e21,
].map(value => ({ bits: bitsOf(value), expected: String(value) }))

const events = [
  {
    name: 'extreme-positive-exponent',
    eventType: 'tool/result',
    data: { big: 1e21, edge: 1e20, tiny: 1e-6, smaller: 1e-7, huge: 1.5e300 },
  },
  {
    name: 'subnormal-and-negative-zero',
    eventType: 'user/message',
    data: { subnormal: 5e-324, negativeZero: -0, negativeTiny: -1e-7, negativeHuge: -1e21 },
  },
  {
    name: 'nested-fullwidth-and-controls',
    eventType: 'todo/write',
    data: { z: [1, 'two', null, true], a: { m: 2.2250738585072014e-308, b: 'line\nbreak' } },
  },
  {
    name: 'undefined-data',
    eventType: 'turn/start',
    data: undefined,
  },
].map(event => ({
  name: event.name,
  eventType: event.eventType,
  hasData: event.data !== undefined,
  data: event.data,
  hash: episodeContentHash(event.eventType, event.data),
  canonical: canonicalJson(event.data === undefined ? { type: event.eventType } : { type: event.eventType, data: event.data }),
}))

process.stdout.write(JSON.stringify({
  node: process.version,
  v8: process.versions.v8,
  unicode: process.versions.unicode,
  generatedBy: 'crates/core/dao-core/tests/fixtures/generate-cold-number-golden.mjs',
  numbers,
  events,
}, null, 2) + '\n')
