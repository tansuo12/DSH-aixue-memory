// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

/** Shared fake Cordis context for mounting the official DAO packages on the Rust store. */

export const scope = { tenantId: 't', workspaceId: 'w', ownerId: 'o' }

export function userMessage(text, seq = 1) {
  return {
    role: 'user',
    content: [{ type: 'text', text }],
    source: { kind: 'user' },
    id: `msg-${seq}`,
    seq,
  }
}

export function makeHarness(store, options = {}) {
  const provided = new Map()
  const listeners = new Map()
  const effects = []
  const tools = []
  const guards = []
  const sections = []
  const logs = []
  const routes = []
  const services = { ...(options.services ?? {}) }
  const logger = {
    info: (...args) => logs.push(['info', ...args]),
    warn: (...args) => logs.push(['warn', ...args]),
    debug() {},
  }
  const members = {
    daoMemoryStore: store,
    logger,
    tools: {
      register: (definition) => { tools.push(definition); return () => {} },
      getAll: () => tools,
      guard: (guard) => { guards.push(guard); return () => {} },
    },
    systemPrompt: { section: (section) => { sections.push(section); return () => {} } },
    webServer: {
      register: (route) => { routes.push(route); return () => { const index = routes.indexOf(route); if (index >= 0) routes.splice(index, 1) } },
    },
    provide: (key, value) => { provided.set(key, value); if (key === 'daoMemoryStore') members.daoMemoryStore = value },
    effect: (factory) => { effects.push(factory()) },
    on: (event, listener) => {
      const chain = listeners.get(event) ?? []
      chain.push(listener)
      listeners.set(event, chain)
      return () => {
        const current = listeners.get(event)
        if (current === undefined) return
        const index = current.indexOf(listener)
        if (index >= 0) current.splice(index, 1)
      }
    },
    inject: (deps, callback) => {
      const supported = deps.every((dep) => [
        'systemPrompt', 'tools', 'daoMemoryStore', 'settings', 'credentials', 'llm',
        'sessionQuery', 'daoMemoryCold', 'messageFeedback', 'agentDefaultModel', 'webServer',
      ].includes(dep))
      const available = deps.every((dep) => {
        if (dep === 'settings') return options.settings !== undefined
        if (dep === 'webServer') return options.webServer !== false
        if (dep in services) return services[dep] !== undefined
        return true
      })
      if (supported && available) callback(members)
    },
    get: (key) => {
      if (provided.has(key)) return provided.get(key)
      if (key === 'daoMemoryStore') return store
      if (key in services) return services[key]
      if (key === 'sessionQuery') return options.sessionQuery
      if (key === 'credentials') return options.credentials
      if (key === 'settings') return options.settings
      if (key === 'daoMemoryCold') return provided.get('daoMemoryCold') ?? options.daoMemoryCold
      if (key === 'llm') return options.llm
      if (key === 'tools') return members.tools
      if (key === 'webServer' && options.webServer !== false) return members.webServer
      return undefined
    },
  }
  return { ctx: members, provided, listeners, effects, tools, guards, sections, logs, routes }
}

export function stepAgent(session) {
  return { ...(session === undefined ? {} : { session }), ctx: { get: () => undefined } }
}

export async function preStep(h, messages, turn = 1, step = 1, sessionId = 'session-1') {
  const chain = h.listeners.get('agent/pre-step') ?? []
  const next = async () => ({ kind: 'enter', messages: [...messages] })
  let run = next
  for (const listener of chain) {
    const inner = run
    run = () => listener({ agent: stepAgent({ id: sessionId }), messages, turn, step }, inner)
  }
  return run()
}

export async function waitFor(predicate, { timeoutMs = 3000, intervalMs = 10 } = {}) {
  const deadline = Date.now() + timeoutMs
  for (;;) {
    const value = await predicate()
    if (value) return value
    if (Date.now() > deadline) return undefined
    await new Promise((resolve) => setTimeout(resolve, intervalMs))
  }
}
