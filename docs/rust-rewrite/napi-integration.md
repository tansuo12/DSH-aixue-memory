# N-API 集成与 DSH / Node.js 行为对齐（2026-12-21）

> 本文记录 2026-12-21 按用户指令引入 N-API、将 Rust 版 DAO 记忆接入 DSH 官方
> Node.js/Cordis 技术栈的实现与验证事实。此前 `deny.toml` 与文档中的“不使用 N-API”
> 约束由本次指令取代；外部依赖预算由 60 调整为 80（当前 77）。
> 可复现的构建/测试/打包/迁移/E2E/CI 步骤与环境变量见 `build-and-release.md`；
> 许可证状态仍为 `pending_user_confirmation=true`，不构成法律批准（见
> `license-provenance.md`）。

## 1. 为什么采用“Rust 存储 Provider + 官方 Cordis 包”

DSH 的插件是 Node/Cordis 包；Rust 无法被 Cordis 直接 `import`。2026-12-21 用户要求
使用 N-API 对齐 Node.js 技术栈，因此落地方案是：

1. 新增 `crates/adapters/dao-napi`（cdylib），用 `napi 2.16.17` + `napi-derive 2.16.13`
   把 Rust SQLite 账本做成进程内 N-API 插件：`NativeMemoryStore` 完整实现官方
   `DaoMemoryStore` 接口；`NativeMemoryEngine` 额外暴露 Rust 记忆运行时（12 工具注册表）
   的 `summary/toolsList/callTool`。
2. 新增 `js/dsh-dao-memory-napi` DSH bundle：`apply()` 打开 Rust 账本并发布
   `ctx.daoMemoryStore`；随后挂载官方 `@deepseek-ai/dsh-dao-memory-cold`、
   `dao-substrate`、`dao-memory`、`client-ui-dao-memory`。这些官方包**代码不改**，
   因此唤醒/召回注入、工作记忆、outbox worker、抽取、去重、候选确认、冷索引、P2
   管理面与 React UI 的行为与 Node.js 版一致。
3. 打包两个自包含 tarball：`dsh-dao-memory-napi`（memory 形态）与
   `dsh-dao-memory-napi-agent`（全形态 `preset-dao` + agent substrate），内置
   5 个官方 DAO 包（`bundledDependencies`），`dsh plugin add` 不需要从 npm 拉取 DAO 包。

同步调用约束：`NativeMemoryStore` / `NativeMemoryEngine` 为同步 N-API 方法，在 Node 主线程
调用期间会阻塞事件循环；大账本扫描或同步 HTTP embedding 请求期间会影响宿主响应，这是当前
设计取舍（`engine.test.mjs` 因此使用子进程承载本地 HTTP embedding 服务端）。

与旧 MCP 路线的关系：MCP 继续保留为独立形态/外部进程接口，但不再是 DSH 内主路径。
旧薄插件 `dsh-dao-memory-rust`（6 工具、remember 只入队）由新 N-API 插件取代；Rust MCP
独立形态已支持现代 `2026-07-28` + legacy 协商并默认投影共享注册表 12 工具（见 `mcp-tools.md`）。

## 2. N-API 接口面

### 2.1 `NativeMemoryStore`

- 构造：`new NativeMemoryStore(path?, options?)`，`path` 为空时使用内存账本；`options`
  支持 `maxAttempts/baseBackoffMs/maxRoots/maxRevisions/maxIngest/maxErasureRules/
  maxFacetSchemas/maxAliases/maxAliasesPerFacet`（默认值与官方 store 相同）。
- 方法（全部 camelCase，返回 `{ok:true,value}` / `{ok:false,code,violations?}`）：
  `checkErasure`、`checkSourceErasure`、`read`、`readHistory`、`readObject`、`queryHot`、
  `listActive`、`listReview`、`listCandidates`、`listIngest`、`listDedupe`、`scanRevisions`、
  `commitRevision`、`compareAndSetRoot`、`enqueue`、`lease`、`extract`、`stage`、`settle`、
  `complete`、`recordDedupe`、`fail`、`applyErasure`、`reconcile`、`putAlias`、
  `retireAlias`、`promoteAliases`、`listAliases`、`purgeCommitted`、`registerFacetSchema`、
  `listFacetSchemas`、`importBatch`、`close`、`isOpen`。
- 同步/异步切分与官方 `DaoMemoryStore` 一致：`listReview`/`listCandidates` 等只读列表必须
  同步返回（官方 admin 直接读取 `.ok`，若包成 Promise 会让 UI 管理面报
  `MEMORY_PANEL_UNAVAILABLE`）；`read`/写入/outbox/erasure 方法按官方契约为 async。
- 语义映射：直接调用 `dao-core::ledger` 的 SQLite 六表、治理、单写者锁、outbox 状态机、
  erasure 两阶段与别名级联；`purgeCommitted` 在 Rust tombstone 语义下返回原 revision 数，
  已 purge 的重复调用返回 0（与 Node `purgeCommitted` 幂等结果一致）。
- 错误码：Rust 账本的 `MEMORY_*` 直接透传；Rust 独有的 `LEDGER_*`（outbox 迁移/重复
  purge/锁）折叠为 Node 已处理的相近码（`MEMORY_CONFLICT` / `MEMORY_NOT_FOUND` /
  `MEMORY_STORE_QUARANTINED`），不向 Node 包暴露未知枚举值。
- JSON 键序：Rust `serde_json::Map` 按键排序；JS facade 对返回值做递归归一化，把
  `FacetValue` 恢复为 Node 的 `{type, ...}` 键序，保证 UI 的 `JSON.stringify(value)`
  contentHash 比较与 Node 版一致。

### 2.2 `NativeMemoryEngine`

- `new NativeMemoryEngine(configPath, ledgerPath?, coldPath?)`：加载严格 JSON v1 配置并
  装配 Rust `dao-memory` 运行时（`AssemblyProfile::Standalone`）。
- `summary()`、`toolsList()`、`callTool(name, args, sessionId?, stage?)`、`close()`、
  `isOpen()`。用于验证 Rust 自身 12 工具注册表 / 门控 / 治理，也是不使用 Node 编排层时
  的 N-API 入口。

### 2.3 其他导出

`daoNapiVersion()`、`daoNapiHasEmbedding()`（`embedding` feature 是否编译）。

## 3. 存储与迁移

- 新账本路径：`$DSH_HOME/storages/dao-napi/ledger.sqlite`；冷索引、工作记忆、向量、P2、
  遗忘提议、agent-state 均在 `storages/dao-napi/` 下，与 Node 版 `storages/dao-memory-*`
  分离。
- `js/dsh-dao-memory-napi/scripts/migrate-node-store.mjs` 读取官方 Node storage-domain
  的 `per-record` JSON 布局（`dao_memory_store/<table>/<key>.json`，版本 9–12）或旧
  single-file 布局，经 N-API `importBatch` 在单事务内导入 Rust SQLite：
  - 默认 dry-run：在内存 Rust 账本中做完整校验并打印各表计数；
  - `--confirm`：staging + rename 写入目标（目标必须不存在或为空）；
  - Node purge 留下的 deleted root 悬空 `headRevisionId` 自动补无正文 tombstone
    （`__ledger_purged__/<memoryId>`），满足 Rust 外键与 `read_history` 语义；
  - 默认源位于 `$DSH_HOME` 时顺带复制遗忘提议/P2/别名向量/向量/工作记忆辅助文件。
- 迁移脚本的源/目标默认值均基于 `$DSH_HOME`，也可用 `--source` / `--target` 显式指定；
  畸形/不支持版本的 per-record 文件计入 `skipped`，不支持的 single-file 版本直接失败，
  非空目标即使带 `--confirm` 也拒绝且不改写。
- 本机真实 Node 数据（2026-12-21 证据，`C:/Users/huyuf/.dsh/storages/dao_memory_store`）dry-run：
  253 roots / 238 revisions（+15 tombstone → 253）/ 178 ingest / 15 erasure / 132 aliases
  全部通过校验；`--confirm` 到临时目标后可用 `NativeMemoryStore` 读取。

## 4. 与 Node.js 版的行为对齐

| 能力 | 对齐方式 |
|---|---|
| 唤醒/自动召回、工作记忆注入、指针段 | 官方 `@deepseek-ai/dsh-dao-memory` 原样运行，仅存储换为 Rust N-API provider |
| 12 工具（7 核心 + 5 P2） | 官方 `dao-memory` 注册；P2 默认关闭，语义与 Node 相同 |
| outbox worker（lease/extract/stage/complete/失败退避） | 官方 worker 调 Rust store 方法；`remember → candidate → confirm → active` 全链路验证通过 |
| 显式“记住 X.Y 是 Z”直写 | 官方 `auto-write` + `pre-step`，写 Rust `commitRevision`；验证通过 |
| 候选确认/驳回/标签/记忆编辑 | 官方 `dao-memory-admin` + `client-ui-dao-memory`（Remote/React UI）挂载 |
| 冷索引（BM25/对账/证据哈希） | 官方 `dao-memory-cold` 读 Rust `scanRevisions`；对账、搜索验证通过 |
| 擦除（applyErasure + compareAndSetRoot + purge） | 官方 admin 流程调 Rust store；隐藏读取、别名级联、墓碑验证通过 |
| P2/2C/梦/遗忘提议 | 官方 `dao-memory` 运行时 + Rust store 持久化；P2 默认关闭 |
| 全形态（DAO 预设 + agent substrate） | `dsh-dao-memory-napi-agent` 变体，配置 compose 与 web 启动验证通过 |
| 配置 | 官方 `dao-memory` 配置字段与默认值（Cordis/Schemastery）；Rust 侧只消费 `ledgerPath` 与容量/重试边界 |
| embedding | `build-native.mjs` 默认启用 `embedding` feature；官方 Node embedding 客户端与 Rust `NativeMemoryEngine` 均对本地 OpenAI-compatible HTTP 端点实测通过（认证头/模型名/批输入/向量索引落盘） |
| 管理 UI 点击级操作 | Playwright Chromium：管理弹窗候选 Tab → 点击“确认” → 候选清零、状态“已保存” → 记忆 Tab 搜索到激活记忆（`js/dsh-dao-memory-napi/test/e2e-ui.mjs`） |
| 跨平台 N-API 构建 | `scripts/build-native.mjs` 支持 `--target <rust-triple>`（6 个 triple）与宿主平台构建；Windows x64 实测、Linux x64 交叉构建 ELF 验证、macOS arm64 通过 default+all-features `cargo check`。仓库不提交预编译 `.node`，`pack-bundle.mjs` 收集本机已构建的 `native/*/dao_napi.node` 目录，loader 按 platform-arch 选择 |

仍存在的差异/边界：

- Rust 账本 `revisionId` 顺序、Rust `purge` 墓碑与 Node 直接删除 revision 的内部存储
  形态不同，但对外接口/可观察行为一致；迁移脚本负责补偿历史悬空 root。
- `NativeMemoryStore` 对 outbox 状态迁移比 Node 原 store 更严格（如 `extract` 仅允许
  `leased`/`extracted`）；官方 worker 路径不会触发差异。
- `NativeMemoryEngine` 是额外 Rust 原生 facade，不参与 DSH 主插件的编排。
- MCP stdio 仍为固定单 scope 的独立/兼容形态；已升级为共享注册表 12 工具
  （`p2Enabled=false` 或 `p2ExpansionTools=false` 时为 7 工具），支持现代 `2026-07-28`
  （`server/discover`、请求 `_meta` 信封、`resultType`、缓存字段）与 legacy
  `2025-06-18`/`2025-03-26`/`2024-11-05` 协商。已用真实
  `@modelcontextprotocol/client 2.2.0`（`versionNegotiation:auto`）验证：现代连接协商到
  `2026-07-28` 并列出/调用 12 工具；默认 legacy 连接协商到 `2025-06-18` 并同样列出 12 工具。
  参数投影丢参已修复（校验通过后原样转发所有声明参数，见 `mcp-tools.md` §5）。
- 数据目录使用 `$DSH_HOME/storages/dao-napi/`，与旧 MCP 插件的 `storages/dao-rust/` 隔离，
  避免升级期间旧进程持锁冲突。

## 5. 验证记录（2026-12-22，Windows x64；交叉构建 Linux/macOS）

> **测试数口径（GOV-05）**：本节 Rust 测试数 86 suites / 578 passed（默认）/ 587 passed（all-features）为 2026-12-22 Windows x64 验证值，与 CI run `51197689580`（head `7326544`，2026-12-22，PR #5 分支，非 main 基线验证）`windows-x64` job 原始输出一致；同一 run 的 `linux-x64` 原始输出为默认 86 suites / 612 passed、all-features 621 passed。JS 核心 15/15 与 run `51197689580`（head `7326544`，2026-12-22，PR #5 分支，非 main 基线验证）的 `Core JS tests` 步骤一致；官方包集成 5/5 为本机验证，CI 明确排除需私有 DSH 官方包的集成测试，属**未锚定历史值**（无对应 CI run）。**当前测试数以 CI run 原始输出为唯一事实源**；本地/阶段数字仅作历史记录。

### 5.1 Rust 与发布门禁

- `cargo check --workspace --all-targets --locked`：exit 0，0 warning。
- `cargo test --workspace --locked`：86 suites / **578 passed** / 0 failed / 1 ignored（2026-12-22 Windows x64；与 run `51197689580`（head `7326544`，PR #5 分支，非 main 基线验证）`windows-x64` 一致）。
- `cargo check/test --workspace --all-targets --all-features --locked`：exit 0，0 warning；
  tests **587 passed** / 0 failed / 1 ignored（2026-12-22 Windows x64；与 run `51197689580`（head `7326544`，PR #5 分支，非 main 基线验证）`windows-x64` 一致）。
- 跨平台检查（zig cc/ar 交叉 C 编译，Rust std 1.100.1）：
  - `cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu --locked`：exit 0；
  - `... --all-features --target x86_64-unknown-linux-gnu`：exit 0；
  - `... --target aarch64-apple-darwin`：exit 0；`... --all-features`：exit 0；
  - `cargo build -p dao-napi --release --features embedding --target x86_64-unknown-linux-gnu`：
    exit 0，产出 ELF `libdao_napi.so`（6,460,312 bytes），已放入 `native/linux-x64/dao_napi.node`；
  - macOS dylib 链接失败于需 Xcode SDK/`-exported_symbols_list`（zig 不支持），仅完成编译检查。
- `python scripts/check-deps.py`：PASS（10 成员、direct 5/10、tier1/3 35/80、tier2 77/80、禁止 tokio/sqlx）。
- `bash scripts/check-unsafe.sh`：PASS（10/10 `forbid(unsafe_code)`、0 unsafe token）。
- `python scripts/check-spdx-headers.py`：PASS（218/218；当前 main 实测）。
- `python scripts/check-license-policy.py`：**PASS**（`all_package_licenses_allowed=OK (87 packages)`，
  `gathered_crates=66`，target graph Linux/Windows 均 OK）。
- `bash scripts/test-license-policy.sh`：**PASS**（MIT 正对照/白名单表达式通过，GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL 负样例均被拒绝）。
- `cargo deny --all-features --log-level info check licenses bans sources`：PASS（0 errors/warnings）。
- `cargo deny --config <本地镜像配置> --all-features check advisories`：PASS（advisories ok）。
- `cargo audit --db target/advisory-db --no-fetch --stale`：exit 0（1662 advisories，87 crates，0 vulnerabilities）。
- 说明：本机默认 PATH 没有 `cargo-deny`/`cargo-audit`，已安装到 `target/tools/bin/`（构建产物，不提交）；
  cargo-deny advisories 与 cargo-audit 使用 gitcode 镜像的 RustSec advisory-db（2026-12-19，1662 条），
  因代理对 GitHub release/git 直连受限；项目 `deny.toml` 仍保持官方默认 URL。

### 5.2 JS / Node 24.22.3

核心测试（`cd js/dsh-dao-memory-napi && node --test test/store.test.mjs test/engine.test.mjs
test/migration.test.mjs test/scripts.test.mjs`，即 `npm test`）：**15/15 通过**（2026-12-22；与 CI run `51197689580`（head `7326544`，PR #5 分支，非 main 基线验证）的 `Core JS tests` 步骤一致）：

- 存储契约：commit/read/history/active/object/queryHot/scan、outbox、erasure purge、
  facet schema/alias retire/promote、`listReview/listCandidates` 同步返回；含 `FacetValue`
  键序保持（`normalizeWire`）与 `close()` 幂等断言。
- `NativeMemoryEngine`：Rust 运行时装配 + 7 工具列表 + search/remember/disabled 门控；
  `--features embedding` 构建下对本地回环 OpenAI-compatible 端点发起真实 HTTP 请求并写向量索引。
- Node→Rust 迁移：dry-run 校验 + `--confirm` 导入 + 读取/别名/墓碑断言；非空目标拒绝且字节
  不变、畸形/不支持 per-record 计入 `skipped`、不支持 single-file 版本拒绝。
- 脚本校验：`pack-bundle.mjs`/`link-node-packages.mjs` 缺环境变量退出 2，
  `build-native.mjs --target` 缺取值退出 2。

官方包集成测试（`node --test test/integration-node-packages.test.mjs`，需先
`link-node-packages.mjs`）：**5/5 通过**（2026-12-22 本机验证；CI 排除需私有 DSH 官方包的集成测试，无对应 CI run，属未锚定历史值）：

- 官方 `dao-memory` 挂载：注册 7 工具、search 命中 Rust 数据、`agent/pre-step` 注入 `mem-1@rev-1`；
  embedding 客户端 probe/embed 打本地端点、`admin.readRuntime()` 显示 embedding enabled/model。
- 写入闭环：`remember → worker → candidate → confirm → active → search`，ingest 状态 `committed`。
- 显式“记住”直写 + 冷索引：`remember desk.finish is oak` → active；`cold.maintain()` reconciled=1；`cold.search` 命中。
- 管理面擦除：`admin.erase` → 读隐藏、别名清理、搜索不返回正文。
- 本地回环 embedding 端到端链路。

注意：旧文档的 `node --test test/*.test.mjs` 会匹配需要私有 DSH 官方包的集成测试，
不应再作为默认命令；CI/`verify.sh` 使用上面的显式核心文件列表。

### 5.3 浏览器点击级 E2E（Playwright Chromium）

- 脚本：`js/dsh-dao-memory-napi/test/e2e-ui.mjs <dsh-web-token-url> [candidateText] [searchText]`。
- 在最终 tarball 安装的隔离 profile（`storages/dao-napi/ledger.sqlite`）实测：
  1. 关闭“预览版说明/开始使用”引导；
  2. 侧边栏点击“记忆管理” → 弹窗候选 Tab 显示 `final-lamp.material` 与 `the final demo lamp is brass`；
  3. 点击行内“确认” → 候选计数 1→0、提示“已保存”；
  4. 切换“记忆”Tab，搜索 `brass` → 显示已激活的 `the final demo lamp is brass`。
- 此前同一路径在另一隔离 profile 上也通过（`demo-desk.material` → active）；E2E 暴露并修复了
  `listReview/listCandidates` 被错误包成 async 导致管理面 `MEMORY_PANEL_UNAVAILABLE` 的缺陷。

### 5.4 DSH 与数据迁移（源码 `D:/deepseek`，Node 24.22.3）

- 隔离 profile 安装最终 tarball：`dsh plugin --profile final2 add ...` exit 0；`--dump-config`
  含 `dao-memory-store-rust`（`storages/dao-napi/ledger.sqlite`）、官方 DAO 行、`dao-memory-ui`；
  web 启动健康路由返回 `status=ok / driver=rust-napi / ledgerOpen=true / 7 工具`。
- 真实 `web` profile（磁盘）已切换：移除 `dsh-dao-memory-rust`，安装
  `dsh-dao-memory-napi`；备份在 `~/.dsh/profiles/web.backup-2026-12-21/`；`--dump-config` 校验通过。
  当前运行中的 DSH 进程需重启加载新 profile（未强制终止用户进程）。
- 真实 Node 数据迁移到 `C:/Users/huyuf/.dsh/storages/dao-napi/ledger.sqlite`：
  253 roots（176 active / 62 candidate / 15 deleted 合成 tombstone）/ 253 revisions /
  178 ingest / 15 erasure / 132 aliases，RESULT=PASS；辅助文件（cold sqlite、P2、遗忘提议、
  别名向量、工作记忆）已复制；`dao-memory-cold.sqlite` integrity_check=ok；按真实 scope 读取
  176 active / 62 candidate。源 `storages/dao_memory_store` 未改动；旧插件目录
  `storages/dao-rust` 保留原样（未覆盖，可在确认后清理）。

### 5.5 仍未在本地闭环的外部环境项

- 公网真实 LLM/embedding Provider（需用户 API Key/网络）未做外部联调；本地 OpenAI-compatible
  端点已覆盖协议/认证/向量链路。
- macOS dylib 实际链接与实机运行需 macOS/Xcode；Linux `.so` 仅交叉构建，未在 Linux 实机启动。
- 旧薄插件已由 N-API 插件取代；MCP 入口作为独立/兼容形态保留，现代 `2026-07-28` 协议已实现
  并经真实 SDK 黑盒验证（`mcp-tools.md` §7）。
- 许可证白名单/拒绝族仍需用户最终确认（`pending_user_confirmation=true`）；本文与门禁结果
  不构成法律批准。

## 6. 变更文件

仓库内跟踪的源码/文档（按三个提交拆分，见根 README 与提交历史）：

- 提交 1（N-API + JS 插件）：`crates/adapters/dao-napi/{Cargo.toml,build.rs,src/lib.rs,src/store.rs,src/engine.rs}`；
  workspace `Cargo.toml` + `Cargo.lock`；`crates/core/dao-core/src/ledger/store.rs` 新增
  `list_facet_schemas_for_object`；`js/dsh-dao-memory-napi/**`（插件入口、patch、测试、构建/打包/
  迁移/链接脚本、E2E 脚本、README）；`deny.toml`、`scripts/check-deps.py`、`.gitignore`。
- 提交 2（Windows/MCP 修复）：Windows 平台门控修复（`dao-plugin-sidecar`、`dao-standalone`、
  `dao-config/tests/config_format.rs`、`dao-memory/src/assembly.rs` 等）；
  `dao-standalone`/`dao-plugin-sidecar` 新增 `embedding` feature；`mcp/protocol.rs` 参数投影
  改为全量透传 + `tests/mcp_tools.rs` 等回归测试；`scripts/test-license-policy.sh` 清理失败
  不掩盖结论；`docs/rust-rewrite/mcp-tools.md`。
- 提交 3（文档/CI/合规证据）：根 `README.md`、本文件、`build-and-release.md`、
  `license-provenance.md`、历史文档标注、`deliverables/` 报告与证据、`.github/workflows/ci.yml`、
  `scripts/verify.sh`。

本地生成但**被 gitignore、不提交**的构建产物（按 `build-and-release.md` 重新生成）：

- `js/dsh-dao-memory-napi/native/{win32-x64,linux-x64}/dao_napi.node`、`native/dao_napi.node`
- `dist/dsh-dao-memory-napi-0.1.0.tgz`、`dist/dsh-dao-memory-napi-agent-0.1.0.tgz`
- `target/` 下的测试/打包中间产物与本地安装的 `cargo-deny`/`cargo-audit`
- 迁移脚本辅助文件（`dao-memory-cold.sqlite` 等）按迁移运行生成，不进入仓库

历史分支 `origin/trae/agent-i21-dual-form`（@ `1f9fbcd`）仍是旧的 Linux 双形态提交，未合并、
未改动；T-I21 历史报告保留原文并加历史/取代说明，不代表当前 N-API 主路径。
