# dsh-dao-memory-napi

DSH 插件包：通过 **N-API** 把 Rust 版 DAO 记忆账本（`dao-napi` 原生插件）作为
`ctx.daoMemoryStore` 提供给 DSH，并让官方 `@deepseek-ai/dsh-dao-*` Cordis 包在
Rust 账本之上**原样运行**（唤醒/召回注入、工作记忆、12 工具、outbox worker、抽取、
去重、候选确认、冷索引、P2 管理面、React 管理 UI）。

这是“Rust 承载存储与治理 + TypeScript 做 Cordis 生命周期适配”（N-API 进程内绑定）
的落地形态，行为与 Node.js 版 DAO 记忆保持一致，但持久化账本、事务、治理、擦除、
outbox 状态机和别名/冷索引扫描都由 Rust 实现。

## 两种变体

| 变体 | 包名 | 说明 |
|---|---|---|
| 记忆插件形态（默认） | `dsh-dao-memory-napi` | 挂载 Rust store → `dao-memory-cold` → `dao-substrate` → `dao-memory` → `dao-memory-ui`，等价于官方 `@deepseek-ai/dsh-dao-bundle` |
| 全形态（DAO 预设智能体） | `dsh-dao-memory-napi-agent` | 在上一形态基础上增加 `preset-dao` 与 `dao-substrate-agent`（agent 模式 Frame），等价于官方 `@deepseek-ai/dsh-dao-agent-bundle` |

两者是二选一的替代形态，不要同时安装到同一个 profile。

## 加载链路

```text
DSH Host (Node.js / Cordis)
  └─ dsh-dao-memory-napi (bundle)
       ├─ dao-memory-store-rust  ← 本包 apply() │ N-API 进程内调用 dao_napi.node
       │     └─ NativeMemoryStore → Rust SQLite ledger（六表 + WAL + 单写者锁）
       ├─ @deepseek-ai/dsh-dao-memory-cold   （官方包，读 Rust scanRevisions）
       ├─ @deepseek-ai/dsh-dao-substrate     （官方包）
       ├─ @deepseek-ai/dsh-dao-memory        （官方包：pre-step 召回、worker、工具、admin）
       ├─ @deepseek-ai/dsh-client-ui-dao-memory（官方包：候选卡片/管理弹窗/设置页）
       └─ （agent 变体）preset-dao + dao-substrate-agent
```

`dsh-dao-memory-napi` 自身只做四件事：加载 N-API 插件、打开 Rust 账本并发布
`ctx.daoMemoryStore`、暴露匿名健康路由 `/dsh-dao-memory-napi/health`、卸载时关闭账本。

## 安装

```bash
# 先构建并打包（见下节），然后安装到指定 profile
dsh plugin --profile web add <repo>/dist/dsh-dao-memory-napi-0.1.0.tgz
# 全形态（二选一）：
dsh plugin --profile web add <repo>/dist/dsh-dao-memory-napi-agent-0.1.0.tgz
```

安装后重启 profile（bundle 不热更）。卸载：

```powershell
dsh plugin --profile web remove dsh-dao-memory-napi
```

卸载不会删除 `$DSH_HOME/storages/dao-napi/` 下的账本数据。

## 构建、测试、打包

需要：Rust 1.100.1（仓库 `rust-toolchain.toml`）、Node.js 24.22.3+、Cargo 离线缓存中有
`napi 2.16.17` / `napi-derive 2.16.13` / `napi-build 2.2.1`（仓库 `Cargo.lock` 已锁定）。

环境变量（见 `docs/rust-rewrite/build-and-release.md` §10）：

- `DSH_DAO_NODE_PACKAGES`：5 个官方 Node DAO 包所在目录（优先）；或 `DSH_REPO`（自动使用
  `<DSH_REPO>/packages/experimental`）。二者都未设置时 `link-node-packages.mjs` /
  `pack-bundle.mjs` 打印用法并退出 2。
- `DSH_DAO_DIST`：tarball 输出目录（默认 `<repo>/dist`）。
- `DSH_DAO_NAPI_PATH`：覆盖原生 addon 路径（默认按 `native/<platform>-<arch>/dao_napi.node`
  → `native/dao_napi.node` → `native/dao_napi.dll` 查找）。
- `DSH_HOME`：DSH 数据根（默认 `~/.dsh`）。
- `CARGO`：覆盖 `build-native.mjs` 使用的 cargo。
- `NPM_BIN`：覆盖打包使用的 npm；Windows 默认优先与 `process.execPath` 同目录的 npm-cli.js。
- `DSH_PLAYWRIGHT` / `DSH_DAO_E2E_OUT`：E2E 的 Playwright 模块路径与输出目录。

```bash
# 0) 构建 N-API release 插件（默认启用 embedding HTTP/TLS feature）
#    产物复制到 native/<platform>-<arch>/dao_napi.node，并同步根 native/dao_napi.node
cd js/dsh-dao-memory-napi
node scripts/build-native.mjs
# 可选：--debug / --no-embedding / --target <rust-triple>
# 交叉构建示例（需对应 target 与链接器）：
# node scripts/build-native.mjs --target x86_64-unknown-linux-gnu
# node scripts/build-native.mjs --target aarch64-apple-darwin

# 1) 核心 JS 测试（15 个用例；不依赖 DSH 源码/官方 Node DAO 包）
node --test test/store.test.mjs test/engine.test.mjs test/migration.test.mjs test/scripts.test.mjs
# 或 npm test

# 2) 可选：链接官方 Node DAO 包（本地开发/集成测试需要；已安装 tarball 不需要）
DSH_DAO_NODE_PACKAGES=/path/to/dsh/packages/experimental node scripts/link-node-packages.mjs
# 或：DSH_REPO=/path/to/dsh node scripts/link-node-packages.mjs
node --test test/integration-node-packages.test.mjs   # 或 npm run test:integration（5 个用例）

# 3) 打包 memory + agent 两个自包含 tarball 到 DSH_DAO_DIST（默认 <repo>/dist/）
#    自动收齐 native/*/dao_napi.node 全部已构建平台目录
DSH_REPO=/path/to/dsh node scripts/pack-bundle.mjs
```

`pack-bundle.mjs` 从 `DSH_DAO_NODE_PACKAGES` 或 `DSH_REPO/packages/experimental` 复制 5 个
官方 DAO 包到 tarball 的 `node_modules/@deepseek-ai/` 并声明为 `bundledDependencies`，安装时
无需从 npm 拉取 DAO 包；同时把 `native/*-*/dao_napi.node` 全部打入 tarball，由 `lib/index.js`
按 `process.platform`/`process.arch` 选择。两个 tarball 都包含 `cordis.patch.yml`（agent 变体由
`cordis.agent.patch.yml` 复制而来，导出映射为 `./cordis.patch.yml`）。

**产物策略**：本仓库**不预置、不提交**预编译原生插件或 tarball（`native/`、`dist/` 已
gitignore）。`.node` 需按目标平台构建：Windows x64 用 MSVC 构建并本机实测；Linux x64 可在
配置好交叉工具链（如 zig cc）后通过 `--target x86_64-unknown-linux-gnu` 构建 ELF；macOS 需在
macOS + Xcode SDK 上执行 `node scripts/build-native.mjs` 生成 `native/darwin-arm64/dao_napi.node`。
macOS arm64 已通过 `cargo check --workspace --all-targets --all-features --target aarch64-apple-darwin`。

## N-API 原生面（`dao-napi` crate）

| 导出 | 说明 |
|---|---|
| `NativeMemoryStore(path?, options?)` | Rust SQLite 账本的完整 `DaoMemoryStore` 方法面（camelCase），返回与官方存储一致的 `{ok,value}` / `{ok:false,code,violations?}` 信封；包含 `importBatch` 用于 Node 数据迁移 |
| `NativeMemoryEngine(configPath, ledgerPath?, coldPath?)` | 直接装配 Rust 记忆运行时（`dao-memory` 12 工具注册表 + 冷索引 + 策略门控），提供 `summary()`、`toolsList()`、`callTool(name,args,sessionId?,stage?)`、`close()` |
| `daoNapiVersion()` / `daoNapiHasEmbedding()` | 原生插件诊断信息 |

`build-native.mjs` 默认启用 `embedding` feature（`dao-memory` 的 rustls HTTP/TLS 客户端），
因此发布 addon 可直接连接 OpenAI/Azure/Ollama/Cohere 兼容端点；`--no-embedding` 可构建
无网络栈的最小版本。`NativeMemoryEngine` 与官方 Node embedding 客户端均已用本地回环
OpenAI-compatible HTTP 端点实测（`test/engine.test.mjs`、`test/integration-node-packages.test.mjs`）。

## 运行时数据布局（`$DSH_HOME`）

```text
$DSH_HOME/storages/dao-napi/
├─ ledger.sqlite                    # Rust SQLite 六表账本（WAL + 单写者锁）
├─ ledger.sqlite-wal / -shm
├─ dao-memory-cold.sqlite           # 官方冷索引 SQLite（首次搜索时创建/对账）
├─ dao-working-memory/              # 工作记忆文档
├─ dao-memory-vectors.json          # 向量索引（启用 embedding 时）
├─ dao-memory-p2.json               # P2 旁路快照（启用时）
├─ dao-forgetting-proposals.json    # 全形态遗忘提议
└─ dao-agent-state.json             # 全形态 agent substrate open loops
```

## 从 Node.js 版迁移

Node 版账本位于 `$DSH_HOME/storages/dao_memory_store/`（per-record JSON，版本 9–12）。
使用迁移脚本把记录经 N-API `importBatch` 导入 Rust SQLite：

```bash
# 默认 dry-run：只在内存 Rust 账本中校验，不写目标文件
node scripts/migrate-node-store.mjs

# 确认写入（目标必须不存在或为空；自动为已 purge 的 deleted root 补无正文 tombstone）
node scripts/migrate-node-store.mjs --confirm
```

参数：`--source DIR_OR_FILE`（默认 `$DSH_HOME/storages/dao_memory_store`）、
`--target FILE`（默认 `$DSH_HOME/storages/dao-napi/ledger.sqlite`）、`--json`。
脚本会报告各表记录数、合成的 tombstone 数、跳过的记录。迁移前建议备份原目录。

## 验证（2026-12-21，Windows x64 / Node 24.22.3 / Rust 1.100.1）

- 核心测试：`node --test test/store.test.mjs test/engine.test.mjs test/migration.test.mjs
  test/scripts.test.mjs`（`npm test`）——**15/15 通过**：
  存储契约（含候选/评审列表同步返回、`FacetValue` 键序、幂等关闭）、`NativeMemoryEngine`
  2 组（含本地 OpenAI-compatible HTTP embedding）、Node→Rust 迁移 5 组（正常/非空目标/
  畸形记录/不支持单文件版本/跳过统计）、脚本参数与环境校验 2 组。
- 集成测试：`node --test test/integration-node-packages.test.mjs`（`npm run test:integration`，
  需先设置 `DSH_DAO_NODE_PACKAGES` 或 `DSH_REPO` 并 link 官方包）——**5/5 通过**：
  官方 `dao-memory` 挂载/召回注入、`remember → worker → candidate → confirm → active →
  search`、显式“记住”直写+冷索引、`admin.erase`、本地 HTTP embedding。
- 浏览器点击级 E2E（Playwright Chromium，`node test/e2e-ui.mjs <dsh-web-url>`）：
  管理弹窗候选 Tab → 点击“确认” → 状态“已保存”、候选 1→0 → 记忆 Tab 搜索命中；在隔离
  profile + 最终 tarball 上实测通过。
- 隔离 profile 安装 tarball 成功后，`--dump-config` 包含 Rust store
  （`storages/dao-napi/ledger.sqlite`）、官方 DAO 行与 UI；web 健康路由返回
  `{"status":"ok","driver":"rust-napi","ledgerOpen":true,"registeredTools":[7 个]}`。
- 真实 Node 账本迁移（253 roots / 238 revisions + 15 个合成 tombstone / 178 ingest /
  15 erasure / 132 aliases）经 `--confirm` 写入 `storages/dao-napi/ledger.sqlite`，辅助文件
  随迁；按真实 scope 读取 176 active / 62 candidate；`dao-memory-cold.sqlite` integrity_check=ok。
  以上为特定本机数据的一次性迁移记录，不作为仓库预置数据或跨环境可复现输入。
- 真实 `web` profile 已在磁盘上换装（旧 `dsh-dao-memory-rust` → 新插件，备份保留）；正在运行的
  DSH 进程需重启后加载新 profile。

## 已知边界

- 同步 N-API：`NativeMemoryStore`/`NativeMemoryEngine` 的原生调用在 Node 主线程同步执行，
  大账本扫描或同步 HTTP embedding 请求期间会阻塞事件循环；这是当前设计取舍。
- 平台：Windows x64 已本机实测；Linux x64 可通过 `--target x86_64-unknown-linux-gnu`
  交叉构建（未在 Linux 实机运行验证）；macOS dylib 链接需要 macOS + Xcode SDK。
- 单写者：同一个 `ledger.sqlite` 目录同时只允许一个进程打开；不要与旧 MCP 插件
  （`dsh-dao-memory-rust`）或独立 `dao-standalone` 同时指向同一账本。新插件数据目录为
  `storages/dao-napi/`，与旧 MCP 插件的 `storages/dao-rust/` 隔离，便于并行升级。
- 旧 MCP 插件 `dsh-dao-memory-rust` 的 6 工具路径仅按需检索且 `remember` 停在 pending
  ingest；如已安装，请移除并改用本插件以获得完整 Node 行为。
- embedding：本地回环 OpenAI-compatible 端点已实测（Node 官方客户端 + Rust N-API 引擎）；
  未使用真实外部账号/公网 HTTPS Provider 联调。
- 许可证白名单待用户最终确认（`pending_user_confirmation=true`，不构成法律批准）；
  N-API 依赖使外部包从 60 增至 77（预算已按 2026-12-21 用户指令调整为 ≤80）。
