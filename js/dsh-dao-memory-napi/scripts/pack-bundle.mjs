// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Build self-contained DSH plugin tarballs:
 *   dist/dsh-dao-memory-napi-0.1.0.tgz        (memory plugin form)
 *   dist/dsh-dao-memory-napi-agent-0.1.0.tgz  (full-form DAO preset agent variant)
 *
 * Each tarball bundles the unchanged official Node DAO packages under
 * node_modules/@deepseek-ai (declared as bundledDependencies) plus the Rust
 * N-API addon, so `dsh plugin add <tgz>` works without fetching the
 * experimental DAO packages from npm.
 *
 * Source of the DAO packages: DSH_DAO_NODE_PACKAGES, or DSH_REPO/packages/experimental.
 */
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const packageRoot = resolve(here, '..')
const repoRoot = resolve(packageRoot, '..', '..')
const sourceRoot = process.env.DSH_DAO_NODE_PACKAGES
  ?? (process.env.DSH_REPO ? join(process.env.DSH_REPO, 'packages', 'experimental') : undefined)
if (sourceRoot === undefined || sourceRoot === '') {
  console.error('dsh-dao-memory-napi: set DSH_DAO_NODE_PACKAGES or DSH_REPO to locate the official DAO packages')
  console.error('  DSH_REPO=D:/deepseek expects the packages under <DSH_REPO>/packages/experimental')
  process.exit(2)
}
const distDir = process.env.DSH_DAO_DIST ?? join(repoRoot, 'dist')
const packages = {
  'dsh-dao-memory-store': 'dao-memory-store',
  'dsh-dao-memory-cold': 'dao-memory-cold',
  'dsh-dao-substrate': 'dao-substrate',
  'dsh-dao-memory': 'dao-memory',
  'dsh-client-ui-dao-memory': 'client-ui-dao-memory',
}

function sourcePackageVersion(directory, name) {
  const manifestPath = join(sourceRoot, directory, 'package.json')
  if (!existsSync(manifestPath)) {
    throw new Error(`missing Node DAO package manifest: ${manifestPath} (set DSH_DAO_NODE_PACKAGES or DSH_REPO)`)
  }
  const version = JSON.parse(readFileSync(manifestPath, 'utf8')).version
  if (typeof version !== 'string' || version === '') {
    throw new Error(`missing version in ${manifestPath} for @deepseek-ai/${name}`)
  }
  return version
}

function resolveNpmCommand() {
  if (process.env.NPM_BIN !== undefined && process.env.NPM_BIN !== '') {
    return { command: process.env.NPM_BIN, prefix: [] }
  }
  if (process.platform === 'win32') {
    const cli = join(dirname(process.execPath), 'node_modules', 'npm', 'bin', 'npm-cli.js')
    if (existsSync(cli)) return { command: process.execPath, prefix: [cli] }
    return { command: 'npm.cmd', prefix: [] }
  }
  return { command: 'npm', prefix: [] }
}

function packVariant({ packageName, patchFile }) {
  const staging = join(repoRoot, 'target', 'npm-pack', packageName, 'package')
  rmSync(staging, { recursive: true, force: true })
  mkdirSync(staging, { recursive: true })
  mkdirSync(distDir, { recursive: true })
  for (const file of ['lib/index.js', 'README.md']) {
    const from = join(packageRoot, file)
    if (!existsSync(from)) {
      if (file === 'README.md') continue
      throw new Error(`missing plugin file: ${from}`)
    }
    const to = join(staging, file)
    mkdirSync(dirname(to), { recursive: true })
    cpSync(from, to)
  }
  // Ship every prebuilt platform addon directory (win32-x64, linux-x64, ...).
  const nativeRoot = join(packageRoot, 'native')
  const platformDirs = existsSync(nativeRoot)
    ? readdirSync(nativeRoot, { withFileTypes: true })
      .filter((entry) => entry.isDirectory() && existsSync(join(nativeRoot, entry.name, 'dao_napi.node')))
      .map((entry) => entry.name)
    : []
  if (platformDirs.length === 0) {
    throw new Error(`missing platform native addons under ${nativeRoot}`)
  }
  for (const platformDir of platformDirs) {
    cpSync(join(nativeRoot, platformDir, 'dao_napi.node'), join(staging, 'native', platformDir, 'dao_napi.node'))
  }
  cpSync(join(packageRoot, patchFile), join(staging, 'cordis.patch.yml'))
  if (existsSync(join(repoRoot, 'LICENSE'))) cpSync(join(repoRoot, 'LICENSE'), join(staging, 'LICENSE'))

  const manifest = JSON.parse(readFileSync(join(packageRoot, 'package.json'), 'utf8'))
  manifest.name = packageName
    manifest.exports = {
      '.': './lib/index.js',
      './cordis.patch.yml': './cordis.patch.yml',
      './package.json': './package.json',
    }
    manifest.dependencies = Object.fromEntries(
      Object.entries(packages).map(([name, directory]) => [
        `@deepseek-ai/${name}`,
        sourcePackageVersion(directory, name),
      ]),
  )
  manifest.bundledDependencies = Object.keys(packages).map((name) => `@deepseek-ai/${name}`)
  manifest.files = ['lib/index.js', 'cordis.patch.yml', 'native', 'README.md']
  writeFileSync(join(staging, 'package.json'), JSON.stringify(manifest, null, 2) + '\n')

  for (const [scopedName, directory] of Object.entries(packages)) {
    const from = join(sourceRoot, directory)
    if (!existsSync(from)) throw new Error(`missing Node DAO package: ${from}`)
    const to = join(staging, 'node_modules', '@deepseek-ai', scopedName)
    mkdirSync(to, { recursive: true })
    for (const entry of ['package.json', 'lib', 'locale', 'icon.svg', 'README.md', 'README.zh.md']) {
      const source = join(from, entry)
      if (existsSync(source)) cpSync(source, join(to, entry), { recursive: true })
    }
  }

    const npm = resolveNpmCommand()
      const useShell = process.platform === 'win32' && /\.(cmd|bat)$/i.test(npm.command)
      const result = spawnSync(npm.command, [...npm.prefix, 'pack', '--pack-destination', distDir], {
    cwd: staging,
    stdio: 'inherit',
        shell: useShell,
  })
  if (result.status !== 0) process.exit(result.status ?? 1)
}

packVariant({ packageName: 'dsh-dao-memory-napi', patchFile: 'cordis.patch.yml' })
packVariant({ packageName: 'dsh-dao-memory-napi-agent', patchFile: 'cordis.agent.patch.yml' })
console.log(`dsh-dao-memory-napi: packed memory + agent variants into ${distDir}`)
