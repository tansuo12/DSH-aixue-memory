// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Build the dao-napi cdylib and copy it into this package as native/<platform-arch>/dao_napi.node.
 * Usage: node scripts/build-native.mjs [--debug] [--no-embedding] [--target <rust-triple>]
 *
 * The embedding HTTP/TLS transport is compiled in by default so the shipped
 * addon can serve real embedding providers (P1-4). Pass --no-embedding only
 * for a minimal build without the network stack. `--target` accepts the usual
 * Rust triples (x86_64-unknown-linux-gnu, x86_64-pc-windows-msvc,
 * aarch64-apple-darwin, ...); the platform key is derived from the triple and
 * the root native/dao_napi.node fallback is only refreshed for host builds.
 */
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const packageRoot = resolve(here, '..')
const repoRoot = resolve(packageRoot, '..', '..')
const debug = process.argv.includes('--debug')
const embedding = !process.argv.includes('--no-embedding')

function parseTarget(argv) {
  const index = argv.indexOf('--target')
  if (index === -1) return undefined
  const value = argv[index + 1]
  if (value === undefined || value.startsWith('-')) {
    console.error('dao-memory-napi: --target requires a Rust target triple')
    process.exit(2)
  }
  return value
}

const targetTriple = parseTarget(process.argv.slice(2))
const HOST = `${process.platform}-${process.arch}`
const PLATFORM_LIBRARY = {
  'win32-x64': 'dao_napi.dll',
  'win32-arm64': 'dao_napi.dll',
  'darwin-x64': 'libdao_napi.dylib',
  'darwin-arm64': 'libdao_napi.dylib',
  'linux-x64': 'libdao_napi.so',
  'linux-arm64': 'libdao_napi.so',
}
const TARGETS = {
  'x86_64-unknown-linux-gnu': { platformKey: 'linux-x64', library: 'libdao_napi.so' },
  'aarch64-unknown-linux-gnu': { platformKey: 'linux-arm64', library: 'libdao_napi.so' },
  'x86_64-pc-windows-msvc': { platformKey: 'win32-x64', library: 'dao_napi.dll' },
  'aarch64-pc-windows-msvc': { platformKey: 'win32-arm64', library: 'dao_napi.dll' },
  'x86_64-apple-darwin': { platformKey: 'darwin-x64', library: 'libdao_napi.dylib' },
  'aarch64-apple-darwin': { platformKey: 'darwin-arm64', library: 'libdao_napi.dylib' },
}
const targetInfo = targetTriple === undefined ? undefined : TARGETS[targetTriple]
if (targetTriple !== undefined && targetInfo === undefined) {
  console.error(`dao-memory-napi: unsupported target triple ${targetTriple}; supported: ${Object.keys(TARGETS).join(', ')}`)
  process.exit(2)
}
const buildTarget = targetTriple === undefined
  ? { platformKey: HOST, library: PLATFORM_LIBRARY[HOST] ?? (process.platform === 'win32' ? 'dao_napi.dll' : process.platform === 'darwin' ? 'libdao_napi.dylib' : 'libdao_napi.so') }
  : targetInfo
const platformKey = buildTarget.platformKey

const args = ['build', '-p', 'dao-napi']
if (!debug) args.push('--release')
if (embedding) args.push('--features', 'embedding')
if (targetTriple !== undefined) args.push('--target', targetTriple)
const cargo = process.env.CARGO ?? 'cargo'
const result = spawnSync(cargo, args, { cwd: repoRoot, stdio: 'inherit', env: process.env })
if (result.status !== 0) process.exit(result.status ?? 1)

const profile = debug ? 'debug' : 'release'
const targetRoot = targetTriple === undefined
  ? join(repoRoot, 'target')
  : join(repoRoot, 'target', targetTriple)
const source = join(targetRoot, profile, buildTarget.library)
if (!existsSync(source)) {
  console.error(`dao-memory-napi: built library not found at ${source}`)
  process.exit(1)
}
const nativeRoot = join(packageRoot, 'native')
const platformTarget = join(nativeRoot, platformKey, 'dao_napi.node')
mkdirSync(dirname(platformTarget), { recursive: true })
copyFileSync(source, platformTarget)
console.log(`dao-memory-napi: copied ${source} -> ${platformTarget}`)
if (platformKey === HOST) {
  const rootTarget = join(nativeRoot, 'dao_napi.node')
  copyFileSync(source, rootTarget)
  console.log(`dao-memory-napi: copied ${source} -> ${rootTarget}`)
}
