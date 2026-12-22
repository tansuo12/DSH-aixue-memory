// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/** CLI guard tests for the build/pack/link helper scripts. */
import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), '..')

function runScript(name, args = [], env = process.env) {
  return spawnSync(process.execPath, [join(packageRoot, 'scripts', name), ...args], {
    cwd: packageRoot,
    encoding: 'utf8',
    env,
  })
}

test('pack and link scripts require DSH_DAO_NODE_PACKAGES or DSH_REPO', () => {
  const env = { ...process.env }
  delete env.DSH_DAO_NODE_PACKAGES
  delete env.DSH_REPO
  for (const script of ['pack-bundle.mjs', 'link-node-packages.mjs']) {
    const result = runScript(script, [], env)
    assert.equal(result.status, 2, `${script}: ${result.stderr}`)
    assert.match(result.stderr, /DSH_DAO_NODE_PACKAGES or DSH_REPO/)
  }
})

test('build-native rejects a missing --target value', () => {
  const result = runScript('build-native.mjs', ['--target'])
  assert.equal(result.status, 2)
  assert.match(result.stderr, /--target requires a Rust target triple/)
})