// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Link the official Node DAO packages into this package's node_modules for
 * local development/tests. Uses directory junctions on Windows and symlinks
 * elsewhere. Not needed for installed tarballs (they bundle the packages).
 *
 * Source: DSH_DAO_NODE_PACKAGES, or DSH_REPO/packages/experimental.
 */
import { existsSync, mkdirSync, symlinkSync, unlinkSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const packageRoot = resolve(here, '..')
const sourceRoot = process.env.DSH_DAO_NODE_PACKAGES
  ?? (process.env.DSH_REPO ? join(process.env.DSH_REPO, 'packages', 'experimental') : undefined)
if (sourceRoot === undefined || sourceRoot === '') {
  console.error('dsh-dao-memory-napi: set DSH_DAO_NODE_PACKAGES or DSH_REPO to locate the official DAO packages')
  console.error('  DSH_REPO=D:/deepseek expects the packages under <DSH_REPO>/packages/experimental')
  process.exit(2)
}
const packages = {
  'dsh-dao-memory': 'dao-memory',
  'dsh-dao-memory-cold': 'dao-memory-cold',
  'dsh-dao-memory-store': 'dao-memory-store',
  'dsh-dao-substrate': 'dao-substrate',
  'dsh-client-ui-dao-memory': 'client-ui-dao-memory',
}
const targetRoot = join(packageRoot, 'node_modules', '@deepseek-ai')
mkdirSync(targetRoot, { recursive: true })
for (const [scopedName, directory] of Object.entries(packages)) {
  const target = resolve(sourceRoot, directory)
  if (!existsSync(target)) throw new Error(`missing Node DAO package: ${target}`)
  const link = join(targetRoot, scopedName)
  try { unlinkSync(link) } catch {}
  symlinkSync(target, link, process.platform === 'win32' ? 'junction' : 'dir')
  console.log(`${scopedName} -> ${target}`)
}
