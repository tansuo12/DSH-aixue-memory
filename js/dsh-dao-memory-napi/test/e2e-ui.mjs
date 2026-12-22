// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/**
 * Click-level browser E2E for the DAO memory panel: dismisses first-run
 * dialogs, opens the sidebar memory manager, confirms one seeded candidate
 * and verifies it becomes an active, searchable memory.
 *
 * Usage:
 *   node test/e2e-ui.mjs <dsh-web-token-url> [candidateText] [searchText]
 *
 * Requires Playwright + Chromium from a DSH workspace. Resolution order:
  *   DSH_PLAYWRIGHT (module path) -> DSH_REPO pnpm store (any playwright@*)
  *   -> `playwright` resolved from DSH_REPO. Set one of them; no local paths
  *   are assumed. Screenshots are written to DSH_DAO_E2E_OUT or ./target.
 */
import { createRequire } from 'node:module'
 import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
 import { join, resolve } from 'node:path'

const require = createRequire(import.meta.url)
const url = process.argv[2]
if (url === undefined || url === '') {
  console.error('usage: node test/e2e-ui.mjs <dsh-web-token-url> [candidateText] [searchText]')
  process.exit(2)
}
const candidateText = process.argv[3] ?? 'the demo desk is oak'
const searchText = process.argv[4] ?? 'oak'

 function resolvePlaywright() {
   if (process.env.DSH_PLAYWRIGHT !== undefined && process.env.DSH_PLAYWRIGHT !== '') {
     return process.env.DSH_PLAYWRIGHT
   }
   const dshRepo = process.env.DSH_REPO
   if (dshRepo === undefined || dshRepo === '') {
     throw new Error('set DSH_PLAYWRIGHT to the playwright module, or DSH_REPO to a DSH checkout with Playwright installed')
   }
   const pnpmDir = join(dshRepo, 'node_modules', '.pnpm')
   if (existsSync(pnpmDir)) {
     const candidates = readdirSync(pnpmDir)
       .filter((entry) => entry.startsWith('playwright@'))
       .sort()
       .reverse()
     for (const entry of candidates) {
       const modulePath = join(pnpmDir, entry, 'node_modules', 'playwright')
       if (existsSync(modulePath)) return modulePath
     }
   }
   try {
     return createRequire(join(resolve(dshRepo), 'package.json')).resolve('playwright')
   } catch {
     throw new Error(`cannot resolve Playwright from ${dshRepo}; set DSH_PLAYWRIGHT explicitly`)
   }
 }

 const { chromium } = require(resolvePlaywright())
 const outDir = process.env.DSH_DAO_E2E_OUT ?? resolve('target')
 mkdirSync(outDir, { recursive: true })

const report = { steps: [], errors: [], url: 'redacted', ok: false }
const browser = await chromium.launch({ headless: true })
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
page.on('console', (msg) => { if (msg.type() === 'error') report.errors.push(`console: ${msg.text().slice(0, 200)}`) })
page.on('pageerror', (err) => report.errors.push(`pageerror: ${String(err).slice(0, 200)}`))
const dialogByName = (name) => page.getByRole('dialog', { name })

const step = async (name, fn) => {
  const value = await fn()
  report.steps.push({ name, ok: true, detail: value })
  console.log('STEP OK', name, value ?? '')
}

try {
  await page.goto(url, { waitUntil: 'load', timeout: 60000 })
  await page.waitForTimeout(3500)
  await step('dismiss onboarding dialogs', async () => {
    for (let index = 0; index < 8; index++) {
      const preview = dialogByName('预览版说明')
      if (await preview.isVisible().catch(() => false)) {
        try {
          await preview.getByRole('button', { name: '继续' }).click({ timeout: 3000 })
        } catch {
          // Dialog may be replaced mid-transition; re-check on the next loop.
        }
        await page.waitForTimeout(600)
        continue
      }
      const start = dialogByName('开始使用')
      if (await start.isVisible().catch(() => false)) {
        try {
          await start.locator('button').first().click({ timeout: 3000 })
        } catch {
          // Same transient replacement handling as above.
        }
        await page.waitForTimeout(600)
        continue
      }
      break
    }
    return `remaining dialogs=${await page.locator('[role="dialog"]').count()}`
  })
  await step('open memory manager via sidebar button', async () => {
    await page.getByRole('button', { name: '记忆管理', exact: true }).click()
    await dialogByName('DAO 记忆管理').waitFor({ timeout: 10000 })
    return 'dialog visible'
  })
  const manager = dialogByName('DAO 记忆管理')
  await step('candidate tab lists seeded Rust candidate', async () => {
    await manager.getByRole('tab', { name: /候选/ }).click()
    await manager.getByText(candidateText).first().waitFor({ timeout: 10000 })
    const text = (await manager.innerText()).replace(/\s+/g, ' ')
    if (!text.includes('候选 1')) throw new Error(`expected candidate count 1, got: ${text.slice(0, 200)}`)
    return text.slice(0, 300)
  })
  await page.screenshot({ path: join(outDir, 'e2e-candidate.png') })
  await step('confirm candidate by clicking row confirm', async () => {
    const confirm = manager.getByRole('button', { name: '确认', exact: true }).first()
    await confirm.click()
    await page.waitForTimeout(1500)
    const text = (await manager.innerText()).replace(/\s+/g, ' ')
    if (!text.includes('候选 0')) throw new Error(`candidate not cleared after confirm: ${text.slice(0, 300)}`)
    return text.slice(0, 260)
  })
  await step('confirmed memory becomes active in memories tab and searchable', async () => {
    await manager.getByRole('tab', { name: /记忆/ }).click()
    await page.waitForTimeout(800)
    const search = manager.getByLabel('搜索记忆')
    await search.fill(searchText)
    await page.waitForTimeout(800)
    const text = (await manager.innerText()).replace(/\s+/g, ' ')
    if (!text.includes(candidateText)) throw new Error(`confirmed memory missing: ${text.slice(0, 300)}`)
    return text.slice(0, 300)
  })
  await page.screenshot({ path: join(outDir, 'e2e-confirmed.png') })
  report.ok = true
} catch (error) {
  report.failure = String(error?.stack ?? error).slice(0, 1200)
  console.error('E2E FAILED:', report.failure)
    await page.screenshot({ path: join(outDir, 'e2e-failure.png') }).catch(() => {})
} finally {
      writeFileSync(join(outDir, 'e2e-report.json'), JSON.stringify(report, null, 2))
  await browser.close()
  if (!report.ok) process.exit(1)
}
