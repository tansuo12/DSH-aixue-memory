> **历史/已被取代说明（2026-12-21 后续）**：本报告记录的是 N-API 改造前（`main` @ `0c98132`）的差距评估，保留作历史证据。其中“禁止 N-API”“DSH 只能经旧 MCP 接入”“Windows 完整构建/测试失败”“写入链路断开”等结论已被后续实现取代；当前真实状态、验证与边界见 `deliverables/DSH-aixue-memory-Rust版-N-API对齐实施报告-2026-12-21.md` 与 `docs/rust-rewrite/napi-integration.md`。下文未逐条改写，以免损失历史证据。

# DSH-aixue-memory Rust 版完成情况梳理与 Node.js 版对比报告

| 项 | 值 |
|---|---|
| 评估日期 | 2026-12-21（Asia/Shanghai） |
| Rust 评估对象 | `D:/DSH-aixue-memory`，`main` @ `0c981327de6c5bf230d3b5f621bbc5750f24a2da`（2026-12-21 19:21 +0800，工作树干净） |
| Node.js 对照对象 | `D:/deepseek`，`HEAD` @ `f021872327827989da576a8d7e58def98444ec55`（2026-12-18），`packages/experimental/dao-*` 9 个实验包，版本 `0.3.0-rc.2`；对应安装包 `D:/deepseek/dist/dao-plugin-install-package-0.3.0-rc.2` |
| 当前 DSH 接入层 | `D:/deepseek/plugins/dsh-dao-memory-rust`（Node bundle 薄适配层 + `dao-standalone.exe` 的 MCP stdio） |
| 工具链 | Windows x64 MSVC，`rustc/cargo 1.100.1`（本次实测） |
| 口径说明 | Rust 仓库 2026-12-20 裁定将 9 个 TS 包称为“历史非官方 TS 包快照”，用于与官方 DSH 对照面区分；本文按你的口径称其为“Node.js 版 DAO 记忆”。两者指同一套代码（本机 `D:/deepseek` 当前实现）。 |

---

## 0. 结论摘要（先看结论）

1. **Rust 版“内核与契约”完成度高，但“DSH 产品集成”完成度低。** 9 个 workspace crate（206 个 `.rs`、约 9.19 万行、618 个 `#[test]` 标记）把账本、冷索引、迁移、配置、基底/P2/遗忘、记忆核心、向量/embedding、12 工具、MCP 6 工具、sidecar IPC、独立形态 CLI、UI 宿主管控面都写出来了；文档记录的 Linux 1.100.1 基线为 **84 suites / 608 passed / 0 failed / 1 ignored**。但真实 DSH 宿主里的 TS/Cordis 壳、React UI、写入闭环和后台 worker 没有交付，当前能在 DSH 里跑通的只是 **薄适配插件 + 6 个 MCP 工具**。
2. **DeepSeek Harness 不能直接加载 Rust，必须通过 MCP（或等价的外部进程桥）才能用。** 根因有三层：DSH 插件模型是 **Node/Cordis 的 npm 包**（`package.json` + JS `apply(ctx)` + `cordis.patch.yml`）；Rust 版明确禁止 N-API（`deny.toml` 拉黑 `napi`/`napi-derive`）且只产出原生可执行体/库，Node 进程无法 `import` 一个 `.exe`；DSH 官方提供的外部程序接入面就是 `@deepseek-ai/dsh-mcp-client`（stdio/Streamable HTTP）。因此现状链路只能是：`DSH Host（Node） → dsh-dao-memory-rust（JS bundle） → dsh-mcp-client → stdio → dao-standalone.exe mcp（Rust）`，模型看到的是 `mcp__dao_rust__dao_memory_*` 六个工具。
3. **与 Node.js 版最大的差距不是内核，而是“主动召回 + 写入闭环 + 管理面”。** Node 版作为 Cordis 插件在 `agent/pre-step` 自动注入有界召回与工作记忆，显式“记住”可确定性直写活跃记忆，后台 worker 会 `drainOutbox` 做抽取/判重/巩固，UI 可确认候选、管理标签/遗忘/P2。Rust 版当前经 MCP 只提供 **按需调用的 6 个工具**：没有自动召回；`dao_memory_remember`/`write_facet` 只写入 `pending` ingest 行，**没有任何二进制调用 `lease/extract/stage/complete` 把候选提升为候选根**，也没有确认入口，写入链路是断的（T-I21 报告 OBS-I21-02 已如实披露）。
4. **工程上存在必须在“宣称可用/跨平台”前修掉的问题。** 本次在 Windows 上实测：`cargo check --workspace --locked` 失败（`dao-plugin-sidecar` 二进制无条件调用仅 Unix 存在的 `BoundListener::bind_unix`）；`cargo test --workspace` 编译失败（`dao-standalone` 集成测试 4 处无条件调用 `SidecarClient::connect_unix`）；另有 4 个路径断言失败（`dao-config` 2 个、`dao-memory` 的 `mcp_config` 2 个，Windows 下 `Path::join` 产生反斜杠而断言写死 `/`）。而 `dao-standalone.exe` 本身可构建可运行，薄插件 README 记录 2026-12-21 在 Windows web profile 已通过 MCP 健康检查与 6 工具注册。也就是说：**MCP 薄链路在 Windows 上可用，但 Rust 仓库的完整构建/测试在 Windows 上是红的。**
5. **额外风险：T-I21 集成分支不能直接合并。** `origin/trae/agent-i21-dual-form` @ `1f9fbcd` 仍是旧基线，其 `tools.rs`/3 个测试把 `outputSchema` 加回去了，直接合并会回退 `main` 上 `0c98132` 的 MCP `outputSchema` 修复。
6. **建议路线：先修 Windows 与写入闭环，再做 TS Cordis 桥，不要把主动召回/管理面硬塞进 MCP。** 建议分两阶段：阶段 A（约 3–5 人日）让现有 MCP 路径“能写、能确认、能查、跨平台可测”；阶段 B（约 12–25 人日）补齐 TS/Cordis 宿主壳 + sidecar 单进程引擎，恢复自动召回、12 工具、后台 worker 与 UI 管理面，才谈得上与 Node 版能力对齐。

---

## 1. 评估范围与本次实测

### 1.1 证据来源

- Rust 代码、测试、构建清单、`docs/rust-rewrite/`（15 篇权威说明）、`docs/deliveries/`、`governance/`、`verification/`、`SECURITY.md`。
- Git 历史：`main` 已合并 PR #1（G18R 文档）、#2（T-I19 适配层）、#3（T-I20 UI 宿主）、#4（T-L05 发布门备料）；`T-I21` 分支已推送未合并。
- Node.js 源码：`D:/deepseek/packages/experimental/{dao-memory-store,dao-memory-cold,dao-substrate,dao-memory,dao-memory-mcp,dao-bundle,dao-agent-bundle,client-ui-dao-memory,dao-tier-b-preview}` 与安装包验证记录。
- 薄适配层：`D:/deepseek/plugins/dsh-dao-memory-rust/{package.json,src/index.ts,cordis.patch.yml,assets/dao-config.json,README.md}`。

### 1.2 本次 Windows 实测结果（2026-12-21）

| 命令/包 | 结果 |
|---|---|
| `cargo check -p dao-core/dao-config/dao-substrate/dao-memory/dao-ipc-protocol/dao-standalone/dao-ui-host/dao-migrate --locked` | 全部 exit 0 |
| `cargo check -p dao-plugin-sidecar --lib --locked` | exit 0（有 3 条 warning） |
| `cargo check --workspace --locked` | **exit 101**：`dao-plugin-sidecar` bin 在 `src/main.rs:161` 调用 `BoundListener::bind_unix`，该函数 `#[cfg(unix)]` |
| `cargo test --workspace --locked --no-fail-fast` | **exit 101**：编译失败（sidecar bin；`dao-standalone/tests/cli.rs` 第 1024/1079/1096/1105 行调用仅 Unix 的 `SidecarClient::connect_unix`） |
| `cargo test -p dao-ipc-protocol` | 26 passed |
| `cargo test -p dao-substrate` | 全通过（7 个测试文件） |
| `cargo test -p dao-core` | 全通过，1 ignored |
| `cargo test -p dao-ui-host` | 49 passed |
| `cargo test -p dao-migrate` | 3 passed |
| `cargo test -p dao-plugin-sidecar --lib` | 14 passed |
| `cargo test -p dao-config` | 8 passed / **2 failed**：`tests/config_format.rs:176/220`，期望 `/opt/dsh/storages/...`，实际 `/opt/dsh\storages\...` |
| `cargo test -p dao-memory` | `mcp_config` 2 failed：`tests/mcp_config.rs:57/93`，同上路径分隔符问题；其余测试文件全通过 |
| `target/release/dao-standalone.exe --help`、`target/debug/dao-mcp.exe --help` | 正常输出 |

结论：功能代码本身在 Windows 大多可编译可测；问题集中在 **Unix-only API 未按平台门控** 与 **测试写死 POSIX 路径分隔符**。完整 Windows 验收（T-B05/T-V30）至今未执行，CI 也只有 Linux x64。

---

## 2. 模块实现进度

### 2.1 任务卡覆盖情况

| 任务卡 | 内容 | 当前状态 | 说明 |
|---|---|---|---|
| T-I10 | workspace 骨架、依赖预算、CI 门禁 | 完成 | 9 成员、69 包（9+60 外部）、16 条内部边；默认直接依赖 3，embedding 特性开启时 5；`forbid(unsafe_code)` 9/9；SPDX 动态门禁 |
| T-I11 | SQLite 新格式账本（formatVersion=1） | 完成 | 6 业务表 + `ledger_meta`；WAL；治理/容量/擦除校验；T-V11 独立验证 |
| T-I12 | 冷检索索引与 BM25 | 完成 | 独立 SQLite 三表（documents/reviews/state）；BM25 k1=1.2/b=0.75；Unicode 17 Han 区间表；实现与测试入库（无独立 T-V12 报告入库，契约追溯表列为 T-V12） |
| T-I22 | outbox/erasure/alias 级联/单写者锁 | 完成 | 状态机与测试完备；Windows 路径/锁行为仅为说明，未实测 |
| T-I13 | 一次性迁移 CLI/库 | 完成（受限） | dry-run/备份/verify/回滚/反向导出/status；**真实旧数据夹具缺失（L2 阻塞）**，仅合成夹具验证（T-V13） |
| T-I16 | 配置体系 v1、迁移、persona/skill、扩展点 | 完成 | 严格 JSON、23 个新 `CONFIG_*` 错误码、13 个扩展点；T-V16R 复审通过；Windows 有 2 处路径测试失败 |
| T-I14 | 记忆核心：唤醒/召回/别名/工作记忆/摘要/工具契约 | 完成 | 语义对齐 Node；工具注册骨架由 T-I24 接管 |
| T-I15 | 基底 Frame/写门/闭合/遗忘 + P2 默认关闭 + 2C/梦 | 完成 | T-V15 PASS；P2 默认关闭、零副作用；宿主接线未做 |
| T-I23 | 向量索引 v2、别名向量、embedding 客户端、语义唤醒 | 完成（离线） | 真实外部 HTTPS/Provider 未测；默认构建无网络栈 |
| T-I24 | 12 个模型工具注册、Schema、门控、处理器 | 完成 | 7 核心（含 `dao_memory_trace`）+ 5 P2 展开；T-V24 PASS |
| T-I25 | MCP 6 工具 stdio 服务 | 完成 | 共享 T-I24 注册表；T-V25 复审 PASS；`0c98132` 修复 `outputSchema` 声明 |
| T-I17 | sidecar JSON-RPC 协议与可执行体 | 完成 | 22 方法；30+ 字节上限、能力 token、单实例、Unix socket/TCP 回退；T-V17 复审 PASS；**Windows bin 当前编译失败** |
| T-I18 | 独立形态 CLI/MCP/本地 RPC | 完成 | `config validate`/`self-check`/`mcp`/`serve`/迁移子命令；T-V18 PASS |
| T-I19 | DSH 插件适配薄层（Cordis 生命周期、sidecar 监督、Remote 桥） | Rust 侧完成并已合并；**TS 壳未交付** | 仅 `dao-plugin-sidecar::adapter` 宿主无关 Rust 核心；真实 DSH/Cordis 接线未联调 |
| T-I20 | Rust 侧 UI 宿主契约与管理面 | Rust 侧重合并已合并；**TS/React UI 未交付** | 30 方法、47 wire 类型、版本化 RPC、双层信封、49 测试；无本地 RPC 传输、无 React UI |
| T-I21 | 双形态联调 | 分支已推送，**未合并** | `origin/trae/agent-i21-dual-form` @ `1f9fbcd`；报告记录 84/608/0/1；分支落后于 `main` 且会把 `outputSchema` 加回，不能直接合并 |
| T-L01/L03/L04/L05 | 许可/门禁/发布门备料 | 文档与门禁完成；发布判定未做 | 许可证白名单与拒绝族仍待用户最终确认；T-L05 合并状态已过时（PR #1–#4 已合并） |
| T-B05/T-V30 | Windows 实测 | **未执行** | 本次实测发现 2 处编译阻断与 4 个测试失败，进一步说明不能跳过 |

### 2.2 模块级实现进度（含代码量）

| Crate | 代码行 / `#[test]` 标记 | 已实现 | 未完成 / 边界 |
|---|---:|---|---|
| `dao-core` | 22,587 / 116 | SQLite 账本、冷索引/BM25、outbox 状态机、erasure mark/purge、alias 级联、单写者锁、迁移引擎 | outbox 仅库实现，无任何运行时 worker 调用；真实旧数据未验；Windows 锁/长路径未验 |
| `dao-memory` | 38,037 / 256 | 唤醒打分/召回渲染、上下文组装 P0–P4/Handoff、别名与去重、工作记忆/摘要/巩固、P2 运行时/2C/梦/认知、遗忘提议、向量/别名向量、embedding 抽象、12 工具处理器、MCP 6 工具 | 无 ingest 提升/抽取/auto-write/suffix/known-facts；工作记忆未接 Session；语义唤醒与 embedding 未接 MCP；P2 维护需宿主 runner；MCP 仅 6 工具 |
| `dao-config` | 7,634 / 60 | 严格 JSON v1、schema/默认值/校验、v0 迁移、strategy/embedding 解析、persona/skill、13 扩展点 | 内联 `apiKey` 字面量按安全口径拒绝（与 Node 相反）；Windows 路径断言失败 2 个 |
| `dao-substrate` | 3,103 / 26 | Frame/四维、写门、闭合、遗忘规划、AgentState open loops、agent 模式驱动 | 宿主事件/middleware 链未接；排序用码点近似 `localeCompare` |
| `dao-ipc-protocol` | 1,552 / 26 | JSON-RPC 帧、版本协商、能力 token、SHA-256/HMAC、随机源 | 无 |
| `dao-plugin-sidecar` | 9,664 / 76 | 22 方法服务端、Unix/TCP 传输、单实例锁、鉴权；T-I19 adapter（生命周期/监督/配置桥/Remote 桥/12 工具宿主接缝） | 仅 18/22 业务方法桥；Windows bin 编译失败；无真实 TS Cordis 壳；P2 定时器只调度不执行 |
| `dao-ui-host` | 6,366 / 49 | 30 个 UI 方法、47 wire 类型、版本化 RPC 协商、双层信封、固定中文串、4 配置键/9 上限 | 无跨进程 RPC 传输、无 TS Host Remote/React UI/locale；`backfillAliases` 需宿主 LLM completion；`contentHash` 键序待裁定 |
| `dao-standalone` | 2,059 / 6 | CLI、严格配置、`mcp`、`serve`（复用 22 方法 RPC）、迁移子命令 | Windows 集成测试编译失败；无真实 DSH 宿主联调 |
| `dao-migrate` | 868 / 3 | 迁移 CLI | 真实旧数据夹具缺失；迁移后未自动 purge 的明文残留风险 |

---

## 3. 已完成项与未完成项

### 3.1 已完成

- **数据底座**：SQLite 账本六表、不可变 revision、治理校验、擦除两阶段、outbox 状态机、别名级联、单写者锁、容量错误码；冷索引 SQLite + BM25 + Session 证据哈希校验；旧格式迁移引擎与 CLI。
- **记忆内核**：词法唤醒/打分、召回块与冷块渲染、P0–P4 上下文、Handoff、别名写/去重/回填协议、工作记忆文档/摘要/巩固、重复簇、P2 上下文树/语义树/2C/认知/梦/PPR/五因子、遗忘提议管理、向量索引 v2、别名向量 v1、embedding 客户端四 Provider 请求构造与重试/缓存、语义唤醒 RRF 融合。
- **工具与协议**：12 个模型工具完整注册/门控/能力守卫/处理器；MCP 6 工具手写 stdio 服务（初始化状态机、1 MiB 帧界、版本协商、stdout 纯净、错误脱敏）；sidecar 22 方法 JSON-RPC（Unix socket + 127.0.0.1 TCP 令牌、能力 token、单实例、强杀恢复）；独立形态 CLI/MCP/本地 RPC；UI 宿主 30 方法 Rust 契约。
- **工程门禁**：9 crate 全部 `#![forbid(unsafe_code)]`；依赖预算硬门禁；SPDX 头动态扫描；许可证白名单 + copyleft 负向样例；`cargo deny`/`cargo audit` 配置；Linux CI workflow。
- **DSH 可用的薄接入**：`D:/deepseek/plugins/dsh-dao-memory-rust` 是一个可安装 bundle：准备 `$DSH_HOME/dao-rust/{dao-standalone.exe,dao-config.json}`，通过 `dsh-mcp-client` 以 stdio 启动 `dao-standalone.exe mcp`，暴露 6 个 `mcp__dao_rust__*` 工具，另有匿名健康路由与 `/daorust` 命令；README 记录 2026-12-21 在 Windows `web` profile 安装/健康检查/6 工具注册通过。

### 3.2 未完成 / 未交付 / 阻塞

1. **真实 DSH 宿主内的 TS Cordis 壳未交付**：`dao-plugin-sidecar::adapter` 只是 Rust 宿主无关门面；没有 `agent/pre-step` 召回注入、`ctx.tools.register` 12 工具、`agent/turn-stopping` 闭合、`session/flush` 工作记忆、`sessionQuery` 真实适配。
2. **写入闭环未完成**：`write_facet`/`dao_memory_remember` 只入队 `pending` ingest；没有 worker 调用 `Ledger::lease/extract/stage/complete`（`dao-core/src/ledger/outbox.rs:231/389` 在非测试代码中无调用者）；没有候选确认/驳回入口在 MCP/插件里暴露；没有 auto-write 显式陈述直写、LLM 抽取、suffix 抽取、known facts、后台巩固 runner。
3. **UI 管理面不可用**：没有跨进程 UI RPC，没有 React UI/五标签/设置页/locale/6 spec；`RemoteBridge` 只转发 18 个 sidecar 业务方法并本地拒绝 UI 方法；`backfillAliases` 缺 completion 注入时返回 `MEMORY_RUNTIME_UNAVAILABLE`。
4. **主动召回未接入**：`MemoryService`/`RecallGate`/`render_recall_block`/`assemble_context` 库函数存在，但 MCP/薄插件路径没有调用，模型只能自己决定调用搜索工具。
5. **P2 后台维护/遗忘后台维护未接宿主 runner**：只有调度定时器与库 API；MCP 不暴露 P2 工具。
6. **embedding 实网未验证且当前发布 exe 未编译网络栈**：`dao-memory` 的 `embedding` 是非默认 feature；插件里的 `dao-standalone.exe` 经字符串检索未含 rustls（默认构建使用 `UnavailableTransport`），默认配置 `embedding.enabled=false`；即使配置开启，也会返回 `EMBEDDING_REQUEST_FAILED`，除非用 `--features embedding` 重新构建。
7. **真实数据迁移未验收**：只有合成夹具；迁移产物 `legacy-preserved/`、备份、`export` 可能保留已隐藏记录的明文，需迁移后另行 purge 并按敏感数据管理。
8. **Windows 全量构建/测试未通过**（见 §1.2）；T-B05 清单未执行。
9. **发布门证据未闭合**：9 成员/69 包合并后的 `cargo-deny`/`cargo-audit`/`check-license-policy` 全量重跑证据缺；all-features 528 为旧基线静态推导；许可证白名单待用户最终确认。
10. **T-I21 分支未合并且已落后**：合并前需 rebase 并丢弃回退 `outputSchema` 的 3 个测试/`tools.rs` 改动；T-L05 文档中“PR #1–#3 待合并”的状态已过时。

---

## 4. 为什么 DeepSeek Harness 不能直接加载 Rust，必须通过 MCP

### 4.1 DSH 的插件模型是 Node/Cordis，不是原生二进制插件

- DSH 的 profile 由 `package.json` 的 `dsh.profile.bundles` 和 `cordis.patch.yml` 组成；DSH 启动时按 `dsh.bundle.patch` 把各 bundle 的 YAML 补丁合成条目树，再交给 Cordis loader 通过 Node ESM/CommonJS 解析并加载插件模块（见 `D:/deepseek/packages/boot/app-boot/src/profile.ts:6-21`）。
- 一个 DSH 插件包必须有 JS 入口：`package.json` 的 `main`/`exports` 指向 `lib/index.js`，模块导出 `name`、`inject`、`apply(ctx)`，在 Node 进程内运行并调用 `ctx.tools`、`ctx.on(...)`、`ctx.webServer` 等服务。Node 版 `dao-memory`、`dao-memory-mcp`、`client-ui-dao-memory` 全部是这种包。
- DSH 的 `packages/mcp/mcp-client` 是**官方提供的外部进程桥**：配置 `transport: stdio` 或 `streamable-http`，stdio 子进程由 DSH 插件生命周期拉起和停止，工具以 `mcp__<serverName>__<tool>` 注册到 `ctx.tools`；DSH 官方记忆指南 `docs/user/guide/mcp-memory.md` 也是让用户通过 MCP 接入第三方记忆服务的。DSH 本身没有“把任意原生可执行体当插件条目加载”的通用 ABI。
- 补充事实：DSH 仓库确实有 `native/` 目录，但只用于 Landlock/flock 等平台原语，没有 Rust 记忆内核或通用原生记忆 Provider 的先例；Node 版设计文档 `docs/plans/2026-11-17-dao-active-memory-system.md` 也明确说“路径二 = Rust 核心 + TS Cordis 适配 + napi-rs 进程内绑定”未在 V1 实施，原因是 napi 构建分发、崩溃降级、双语言测试与 `dsh.bundle` 打包成本高。

### 4.2 Rust 版产物的形态决定了它无法被 DSH 直接加载

- Rust workspace 的产物是 9 个静态/动态库 crate 加 3 个可执行体：`dao-standalone`、`dao-mcp`、`dao-plugin-sidecar`（以及 `dao-migrate`）。没有 `cdylib`，没有 N-API/Node 绑定，没有任何 JS 入口。
- `deny.toml:59-60` 明确把 `napi` 与 `napi-derive` 列为拒绝依赖，理由写着“已选方案 A：不使用 N-API”。因此 **不能** 用 `napi-rs` 做成 Node 原生 addon 让 Cordis `import`。
- 即使忽略 `deny.toml` 临时做一个 `.node` addon，也仍要重做构建分发、取消协议、崩溃隔离和双语言测试，且这不属于当前仓库任何已交付成果。
- 因此 Rust 引擎只能运行在独立进程，通过某种 IPC 与 Node/Cordis 通信。可选 IPC 有：MCP stdio、sidecar JSON-RPC（Unix socket/TCP）、CLI 子进程。DSH 只对其中 **MCP** 提供了开箱即用的插件级集成（`@deepseek-ai/dsh-mcp-client`）；sidecar 路线还缺一个 Node 侧 TS Cordis 壳（T-I19 未交付）。

### 4.3 当前实际跑通的链路

```text
DSH Host（Electron/Node 进程，Cordis）
  │  profile bundle: dsh-dao-memory-rust（JS 包，项目在 D:/deepseek/plugins/）
  │    ├─ src/index.ts: 首次挂载准备 $DSH_HOME/dao-rust/dao-standalone.exe + dao-config.json
  │    ├─ 注册 GET /dsh-dao-memory-rust/health、/daorust 命令
  │    └─ cordis.patch.yml 插入 @deepseek-ai/dsh-mcp-client 行：
  │         serverName: dao_rust
  │         transport: stdio
  │         command: !!js dshHomePath('dao-rust/dao-standalone.exe')
  │         args: [mcp, --config, ..., --ledger, ..., --cold, ..., --vector-index, ..., --alias-vector-index, ...]
  │
  └─ @deepseek-ai/dsh-mcp-client（Node）── stdio JSON-RPC ──▶ dao-standalone.exe mcp（Rust 进程）
                                                                  ├─ dao-memory mcp server（6 工具）
                                                                  ├─ SQLite ledger（单写者锁，进程持有到退出）
                                                                  ├─ cold.sqlite / vectors.json / alias-vectors.json
                                                                  └─ 工具调用进入共享 T-I24 handlers
```

对应文件：`D:/deepseek/plugins/dsh-dao-memory-rust/cordis.patch.yml:10-35`、`package.json`（`dsh.bundle.patch`）、`src/index.ts`；`D:/DSH-aixue-memory/crates/core/dao-memory/src/mcp/`、`crates/core/dao-memory/src/bin/dao-mcp.rs`。

所以，严格说“DSH 直接加载 Rust”既不支持也不可行；**MCP 是当前唯一已落地、可安装、经过本机冒烟验证的 DSH 外部接入方式**。将来若要做“主动记忆”，也仍然需要 Node 侧 TS 壳，只是 IPC 从 MCP 换成 sidecar JSON-RPC 或让 MCP 作为 sidecar 的一个前端。

### 4.4 走 MCP 路径的代价（当前已显现）

| 代价 | 表现 |
|---|---|
| 没有自动召回 | MCP 只注册工具，DSH 不会在每步前调用 `recall`；模型必须主动调 `dao_memory_search`，与 Node 版“主动记忆”语义不同 |
| 只有 6 个工具 | MCP 投影固定为 search/get/object/facets/remember/forget；`dao_memory_trace` 与 5 个 `expand_*` 不暴露；P2 在 MCP 不可用 |
| 无 Session 语义 | MCP 调用使用空 `ToolSession`，不能按会话授权/记录 trace/按阶段计算展开预算；冷索引只查 memory 文档，不查 Session 证据 |
| 无确认/管理面 | 六工具没有确认/驳回；`remember` 只入队 pending ingest，且没有 worker 提升为候选根，写入无法变成活跃记忆 |
| 单写者锁定 | `dao-standalone mcp` 持目录锁直到进程退出；不能再起 `dao-standalone serve` 或 CLI 管理进程去确认候选（会 `LEDGER_WRITER_LOCKED`） |
| 固定单 scope | 一个进程/连接绑定一个 `{tenant,workspace,owner}`；不能像 Node Host 那样按调用取 `ctx.daoMemory.scope` |
| 进程生命周期耦合 | 崩溃后由 `dsh-mcp-client` 自动重连（默认 10 次退避），但账本锁与 WAL 恢复依赖 OS 释放；重连成功前工具调用失败 |
| 配置为独立文件 | 使用 `$DSH_HOME/dao-rust/dao-config.json`（严格 JSON），与 Node 的 Cordis patch 配置、存储路径（`storages/dao-memory-*`）完全分开，数据不互通 |

---

## 5. 与 Node.js 版的对比

### 5.1 加载方式与形态

| 维度 | Node.js 版（0.3.0-rc.2） | Rust 版（main 0c98132） |
|---|---|---|
| 交付形态 | 9 个 npm/TS 包；两个正式 bundle：`dao-bundle`（记忆插件形态）、`dao-agent-bundle`（记忆 + `preset-dao` 全形态）；安装包内嵌 5 个核心包 | 9 个 Rust crate；可执行体 `dao-standalone`/`dao-mcp`/`dao-plugin-sidecar`；DSH 安装物在仓库外的 `plugins/dsh-dao-memory-rust`（仅 Windows exe） |
| DSH 加载方式 | 直接被 Cordis 以 npm 包加载进 Host 进程；`apply(ctx)` 注册服务、钩子、工具、UI | 不能被 DSH 直接加载；经 Node 薄 bundle 用 `dsh-mcp-client` 以 stdio 启动外部 Rust 进程，注册 6 个 MCP 工具 |
| 进程内 / 进程外 | 进程内（与 DSH 同进程） | 进程外（独立 exe；sidecar/standalone 也是独立进程） |
| 生命周期 | Cordis fiber 生命周期；`appReady/appExit`、`dispose`、HMR | MCP 子进程由 `dsh-mcp-client` 拉起/停止/重连；`dao-plugin-sidecar` 有单实例锁与崩溃监督但未接 DSH |
| 事件钩子 | `agent/pre-step`（工作记忆+召回注入）、`agent/turn-stopping`、`session/flush`、`session/disposed`、`settings/document-updated` | Rust 库有对应逻辑函数与 `PluginAdapter` 状态机；无真实 Cordis 事件订阅；MCP 无钩子 |
| 配置方式 | Cordis/Schemastery YAML，支持 `!!js`（`dshHomePath`、`process.cwd()`），103 个字段 + embedding 16 字段等 | 严格 JSON `configVersion=1`，无 JS 求值；CLI 参数 > `DSH_DAO_*` 环境 > 配置 > 默认；错误码 `CONFIG_*` |
| 数据落盘 | storage-domain JSON 后端（6 张逻辑表），冷库 `storages/dao-memory-cold.sqlite`，工作记忆目录/向量/P2/遗忘/agent-state 各自文件 | SQLite 账本 `ledger.sqlite`（6 业务表 + meta），冷库独立 SQLite，向量/别名向量/工作记忆/P2/遗忘独立文件；插件路径为 `storages/dao-rust/*` |
| 多进程并发 | 宿主进程内单例；无跨进程目录锁设计 | 目录级单写者锁；同目录第二进程 `LEDGER_WRITER_LOCKED`；同 socket/lock 第二实例 `already running` |
| 跨平台 | Node 跨平台；安装包已在 Windows + Node 24.22.3 + DSH 0.3.0-rc.2 验证 | CI 仅 Linux；Windows 当前 `cargo check/test --workspace` 失败；单测有 4 个路径分隔符失败；`dao-standalone.exe` 可用 |

### 5.2 能力对比

图例：对齐 = 行为/契约基本对齐；仅库级 = Rust 内核有实现但未接到 DSH 运行路径；部分 = 有缺口；缺失 = 无对应能力。

| 能力 | Node.js 版 | Rust 版现状 | 判定 |
|---|---|---|---|
| facet 账本/不可变 revision/治理/擦除 | storage-domain JSON 六表，单进程串行写 | SQLite 六表 + WAL + 目录锁 + 治理/擦除校验 | 对齐（存储后端不同） |
| 作用域 `{tenant,workspace,owner}` | Host 每次取 `ctx.daoMemory.scope`；MCP 进程固定 | ledger scope + sidecar 固定 scope + UI host scope 绑定；MCP 固定 | 部分（MCP 固定单 scope） |
| 冷索引（BM25 + Session 证据） | `node:sqlite`；sessionQuery 校验证据哈希；支持 Session 文档 | rusqlite 独立 SQLite；证据/哈希/评审队列均有；Session 查询需 `sessionQuery` 接缝 | 仅库级（未接 DSH sessionQuery；MCP 只查 memory） |
| 主动唤醒与自动召回注入 | `agent/pre-step` 自动把有界召回作为 `user/message` 注入 | `MemoryService`/`render_recall_block`/`RecallGate` 有；无宿主钩子，MCP 仅工具 | **缺失（产品路径）** |
| 工作记忆收集/注入/摘要/巩固 | 每 step 观察 Session，注入工作记忆；后台巩固 | 文档/摘要/巩固库完整；无 Session 观察与注入钩子 | 仅库级 |
| 12 个模型工具 | 原生 `ctx.tools` 注册 7 核心 + 5 P2；MCP 暴露 6 | `MemoryToolRegistry` 12 工具与共享 handler 完成；MCP 暴露 6 | 部分（DSH 内仅 6） |
| MCP 6 工具 | `@modelcontextprotocol/server` 2.2.0；与原生共用 tool-specs | 手写 JSON-RPC stdio；与 T-I24 同源；协议版本到 2025-06-18 | 基本对齐（协议版本/服务版本旧） |
| 显式“记住/remember X is Y”直写 | 确定性解析直接写活跃记忆（`autoWrite`，default true，写门 gate） | 无 auto-write/rule-extract；`remember` 只入队候选 | **缺失** |
| 后台 outbox 抽取/判重/巩固 | worker `drainOutbox`：租约、抽取、去重、候选根、失败重试 | outbox 状态机有（库级）；无 worker 调用 `lease/extract/stage/complete` | **缺失（运行时）** |
| LLM 抽取/known facts/suffix 采集 | 有，支持抽取路由与超时 | 无对应模块 | 缺失 |
| 候选确认/驳回/标签/记忆编辑 | UI 五标签 + 30 个 Host Remote 方法 | `UiHost` 30 方法 Rust 库；无 RPC 传输、无 UI；`confirm` 只能处理已有候选根 | 仅库级 |
| 遗忘提议 | 后台收集 + UI 确认/驳回 | `ForgettingProposalAdmin` + `UiHost` 方法有；无后台收集与 UI | 仅库级 |
| P2（树/5 展开工具/2C/梦/PPR/反馈/维护） | 默认关闭；开启后原生工具 + 后台间隔 + UI 第五标签 | `p2_terminal`/`p2_runtime`/`P2Gate` + UiHost 方法完整；仅 P2 定时器调度，维护由宿主注入；MCP 不暴露 | 部分（仅库/契约） |
| 向量索引/embedding | JSON 精确向量索引；4 Provider；可选语义唤醒 | 向量 v2、别名向量 v1、4 Provider、语义唤醒 RRF 全部实现；真实外部 HTTPS 未测；发布 exe 未编译 `embedding` feature | 部分 |
| 能力守卫 | 全形态 `capabilityMode: enforced`；Agent 会话自动授予 | `MemoryCapabilityRegistry`/sidecar 能力 token 完整；MCP 空 Session 放行；模式默认 off | 部分 |
| 别名回填 | 调 LLM 路由 + UI 按钮 | `backfill_facet_aliases` + UiHost 方法；无宿主 completion 时 `MEMORY_RUNTIME_UNAVAILABLE` | 仅库级 |
| 配置体系 | Schemastery + 103+ 字段 + profile 覆写 | 严格 JSON + 70+ 字段 + 23 新错误码 + 13 扩展点；拒绝内联密钥 | 部分（格式与安全口径不同） |
| 旧数据迁移 | — | `dao-migrate` 支持规范旧布局；真实旧数据夹具缺失 | 部分 |
| Agent 全形态（`preset-dao` + agent substrate Frame） | `dao-agent-bundle` 完整 | `dao-substrate::agent` 驱动、写门/闭合/Frame 库完整；无 DSH preset/TS 壳 | 缺失（宿主层） |
| 双形态联调 | 本机已有完整 install/verify | T-I21 仅 Rust 侧夹具联调，分支未合并；无真实宿主 | 部分 |

### 5.3 接口对比

| 接口面 | Node.js 版 | Rust 版 |
|---|---|---|
| Cordis 服务 | `ctx.daoMemory`、`ctx.daoMemoryAdmin`、`ctx.daoMemoryEmbedding`、`ctx.daoMemoryStore`、`ctx.daoMemoryCold`、`ctx.daoMemorySubstrate`、`ctx.daoMemoryPanel` 等 | 无 Cordis 服务；Rust 库类型/模块；sidecar/adapter/UI host 均为 Rust API |
| 事件 | `agent/pre-step`、`agent/turn-stopping`、`session/flush`、`session/disposed`、`settings/document-updated` | 无 DSH 事件订阅；`PluginAdapter` 提供 `poll` 状态机与回调式生命周期 |
| 工具注册 | `ctx.tools.register`（12 个，含 trace/P2）；`capabilityMode=enforced` 时 `tools.guard` | `MemoryToolRegistry` / `ToolHost`（12 个）；`HostToolRegistrar` 接缝待 TS 壳实现；MCP 仅 6 |
| MCP | `@modelcontextprotocol/server` 2.2.0；serverName 固定 `dsh_dao_memory`；SDK 协商 2026-07-28 并可回退 | 手写 JSON-RPC 2.0；支持 2025-06-18/2025-03-26/2024-11-05；serverName `dsh_dao_memory`；serverInfo.version `0.1.0`（Node 为 `0.3.0-rc.2`） |
| 管理/UI | `@Remote` 30 方法（`daoMemoryPanel`），浏览器不传 scope；React 组件、8 语言面板、2 语言设置页 | `UiHost::invoke`/`invoke_params`/`invoke_remote`/`invoke_rpc`（30 方法、47 类型、版本化 RPC、双层信封）；无传输层暴露、无 React/TS Remote |
| sidecar/IPC | 无（进程内直接调用） | 22 个 JSON-RPC 方法：`initialize`/`ping`/`shutdown`/`status/get`/`config/get`/`capability/issue`/`recall/assemble_context`/`recall/awaken`/`tools/list`/`tools/call`/`admin/capability/*`/`admin/p2/status`/`write_facet`/`assemble_context`/`awaken`/`check_capability`/`$/cancelRequest`/`notifications/initialized` |
| CLI | `dsh` 命令/配置加载，无 DAO 专属 CLI | `dao-standalone`: `config validate`、`self-check`、`mcp`、`serve`、`migrate`/`verify`/`rollback`/`export`/`status`；`dao-migrate` 同迁移面；`dao-mcp` 独立 MCP 可执行体 |
| 配置文档 | YAML `cordis.patch.yml`；Schemastery 校验；支持 `!!js` | 严格 JSON `dao-config.json`（`configVersion:1`）；未知字段拒绝；`apiKey` 仅接受 `env:`/`credential:`/`apiKeyEnv` |
| 存储路径 | `$DSH_HOME/storages/dao-memory-cold.sqlite`、`dao-working-memory/`、`dao-memory-vectors.json`、`dao-memory-p2.json`、`dao-forgetting-proposals.json`、`dao-agent-state.json` | 插件实际：`$DSH_HOME/dao-rust/dao-config.json`、`$DSH_HOME/storages/dao-rust/{ledger.sqlite,cold.sqlite,vectors.json,alias-vectors.json}`；与 Node 路径隔离 |
| 错误模型 | 40 个 `MEMORY_*` + 21 治理拒绝 + 4 ADR 拒绝 + 10 `EMBEDDING_*`；MCP 返回 `isError` 文本 | 沿用 40+21+4+10；新增 23 个 `CONFIG_*` + 5 个 `LEDGER_*`；sidecar JSON-RPC error；MCP 将 MemoryError Display 作为 `isError` 文本 |
| 工具参数投影 | `callsOf` 仅转发部分参数（search 丢 `facetPrefix/observedAfter/observedBefore/space`；object 丢 `facetPrefix/space`；remember 丢 `objectType/space/lang/subjectLabel/facetLabel`） | 同 `callsOf` 投影（T-I25 明确保留） |
| 版本/发布 | 包版本 `0.3.0-rc.2`，安装包 2026-12-21 在 Windows DSH 上安装/启动验证 | crate 版本 `0.1.0`；无 DSH 内发布物；薄插件版本 `0.1.0`，仅打包 Windows exe |

### 5.4 行为差异与未对齐清单

1. **自动召回缺失（最大语义差异）**：Node 在每个 `agent/pre-step` 根据最新用户文本唤醒并注入召回块（`index.ts:1791` 起），同时注入工作记忆（`index.ts:1476` 起），并在 agent 形态让出给 `dao-substrate` 的 Frame；Rust 的同等能力停留在库函数和 sidecar 方法，MCP 插件没有事件钩子，因此 DSH 中的模型不会“自动想起”任何东西。
2. **写路径断链**：Node 显式“记住 X.Y 是 Z”由确定性解析直接写活跃记忆（`auto-write.ts` + `index.ts:1583`），其余路径进 outbox 由 worker `drainOutbox`（`index.ts:1687-1731`）提升为候选根，再由 UI/`daoMemoryAdmin` 确认；Rust `remember` 只入队 `pending` ingest（`tool_handlers.rs:1940-1982`），`dao-core` 的 outbox 状态机没有运行时调用者，`UiHost::confirm` 只能确认已有候选根，无法把 ingest 行变成候选根。经薄插件写入的记忆永远停留在 `ingest` 表。
3. **工具面缩小**：Node 原生暴露 12 个工具（含 `dao_memory_trace` 与 5 个 P2 `expand_*`），MCP 只暴露 6 个；Rust 内核同样有 12 个，但 DSH 经 MCP 只看到 6 个。`trace` 依赖 Session，MCP 无 Session，返回 `MEMORY_TRACE_UNAVAILABLE` 的设计也无法直接迁移。
4. **管理/UI 不可用**：Node 的 `client-ui-dao-memory` 提供候选卡片、五标签管理、设置页、8 语言/2 语言文案与 30 个 Remote 方法；Rust 的 `dao-ui-host` 只有 Rust 库契约（49 测试），没有本地 RPC 暴露，也没有 React/TS 层（T-I20 GAP-T-I20-01、T-I21 OBS-I21-01）。
5. **单进程锁导致“另起 CLI 确认”不可行**：MCP 进程持有目录级单写者锁；若用户/插件试图再起 `dao-standalone` 子命令确认候选，会被 `LEDGER_WRITER_LOCKED` 拒绝。要补确认能力，必须让 **持锁的同一进程** 暴露管理入口（扩展 MCP 工具，或在 MCP 进程内开本地管理 RPC，或改成 sidecar 单引擎 + TS 壳），不能简单加一个独立 CLI。
6. **配置不兼容**：Node 用 Cordis/Schemastery YAML，允许 `apiKey: sk-...` 字面量、支持 `!!js` 动态路径；Rust 严格 JSON 拒绝内联字面量密钥（只接受 `env:`/`credential:` 引用或 `apiKeyEnv`），未知字段报错，错误码体系多出 23 个 `CONFIG_*`。Rust 插件配置使用独立路径和 `workspaceId: dsh-dao-rust`，与 Node 默认的 `workspace`/`process.cwd()` 作用域和存储目录都不一致，两者数据默认互不可见。
7. **存储与并发语义不同**：Node 是 storage-domain JSON 后端，受宿主进程内单例保护；Rust 是 SQLite `formatVersion=1` + WAL + 目录级单写者锁；Node 现有数据不能直接被 Rust 打开，必须走 `dao-migrate`（规范旧布局 `ledger/ledger.json` 等），且真实 Node 落盘布局是否完全符合该规范尚未用真夹具验证。
8. **embedding/语义唤醒能力实际不可用**：Node 通过全局 `fetch` 调 OpenAI/Azure/Ollama/Cohere；Rust 默认 feature 不含 HTTP/TLS 传输，插件 exe 未用 `--features embedding` 构建，开启配置也会 `EMBEDDING_REQUEST_FAILED`；语义唤醒只在库测试/离线录制夹具上验证。Node 的 `wakeSemantic` 也是可选，但至少在同进程内有真实客户端链。
9. **P2/遗忘/别名回填仅到库级**：Node 的 P2 有后台 interval、UI 第五标签和原生工具；Rust P2 的维护执行需要宿主 runner（T-I19 只提供定时信号），MCP 不暴露 P2；遗忘提议后台收集、别名回填的 LLM completion 路由都没有宿主实现。
10. **细节语义差异（已披露、常规数据等价）**：
    - 排序：Rust 用码点序近似 JS `localeCompare`（P2 排序、`UiHost.tags()` 同数标签排序等；GAP-I20-03）；
    - JSON 键序：`serde_json::Map` 字典序 vs JS 插入序（`contentHash` 键序 DEC-09 待裁定）；
    - 截断：Rust 不拆 UTF-16 代理对，极端 astral 边界与 JS `slice` 不同；
    - 数字解析：Rust 用非负安全整数规则，不接受 JS `7.0`/`1e2`/空串等特例；
    - 标识：Rust 的评审/提议/视图 ID 为 SHA-256 派生的 UUID 形状，不是密码学随机 UUID v4（文档已说明非机密）；
    - 同步/取消：Rust 同步 API；sidecar 超时/取消在排队/开始前生效，已进入同步处理器后不可抢占，仅提交前检查取消信号；
    - MCP 协议：Node SDK 协商 2026-07-28 并可回退；Rust 最高支持 2025-06-18，未知版本回退到 2025-06-18；
    - 两端 MCP 的 `callsOf` 都**声明了完整 schema 却丢弃部分已接受参数**（`facetPrefix`/`space`/`lang`/labels 等）——这是两边一致但用户可见的行为缺陷，建议单独立项决定是否修复，避免只改一端破坏一致性。

### 5.5 已对齐得较好的部分

- MCP 六工具的名称、描述、参数 schema、`additionalProperties:false`、`inputSchema`/不声明 `outputSchema`（`0c98132` 后）与 `callsOf` 投影与 Node `dao-memory-mcp` 一致；serverName 同为 `dsh_dao_memory`，instructions 文案相同。
- 12 工具名称/顺序/参数/门控矩阵与 Node `dao-memory` 契约一致；P2 默认关闭且禁用时零副作用。
- 账本六表语义、治理拒绝、erasure 两阶段、outbox 状态机、cold BM25 参数与评分、Unicode 17 Han 区间、工作记忆文档/摘要格式、P2 数据结构、上下文分区 P0–P4、固定中文串、4 个 UI 配置键默认值与上限、47 个 wire 类型/30 个 UI 方法签名，均按冻结契约对照实现。
- 固定测试夹具与黄金值（Node 生成的数字/哈希/多语向量）已纳入 Rust 单测，离线行为等价性证据较扎实。

---

## 6. 已知问题与风险（分级）

> 分级为工程判断：P0 = 不修就不能宣称对应能力可用/不能合并；P1 = 上线前应处理或明确接受；P2 = 观感、可维护性或边界风险。

### P0

| 编号 | 问题 | 证据 / 位置 | 影响 | 建议动作 |
|---|---|---|---|---|
| P0-1 | **写入闭环断开**：`remember`/`write_facet` 只入队 pending ingest，无 worker 提升候选根，也无确认入口 | `dao-memory/src/tool_handlers.rs:1940-1982`；`dao-core/src/ledger/outbox.rs:231/389` 无运行时调用者；T-I21 报告第 212 行 OBS-I21-02 | 通过 DSH 插件“记住”的内容永远不会变成可召回记忆；Rust 版在 DSH 里只是只读检索器 | 在持锁进程内补 ingest 处理 + 候选确认（见 §7） |
| P0-2 | **Windows 完整构建/测试失败**：sidecar bin 无条件 `bind_unix`；standalone 集成测试无条件 `connect_unix`；4 个路径断言失败 | `dao-plugin-sidecar/src/main.rs:161`；`dao-standalone/tests/cli.rs:1024/1079/1096/1105`；`dao-config/tests/config_format.rs:176/220`；`dao-memory/tests/mcp_config.rs:57/93`；本次实测 | Windows 上不能宣称“工作区可编译可测试”；T-B05/T-V30 无法通过；CI 又不覆盖 Windows，坏会继续漏 | cfg 门控 Unix 分支 + 路径断言按平台构造；把 Windows 检查纳入提交流程 |
| P0-3 | **DSH 内没有主动召回/TS Cordis 壳**（若目标是与 Node 对齐的“主动记忆”） | T-I19 报告 §6 第 1 项；T-I21 报告 §5 第 1 项；本次代码检索无 DSH `agent/pre-step` 接线 | 语义上不是 Node 版的等价替代，只是按需工具型记忆 | 明确产品定位：要么承认是 MCP 工具型记忆，要么交付 TS 桥（见 §7） |

### P1

| 编号 | 问题 | 证据 / 位置 | 影响 | 建议动作 |
|---|---|---|---|---|
| P1-1 | **UI/管理面无传输层**：`dao-ui-host` 只有库 API，无跨进程 RPC、无 React/TS Remote | T-I20 报告 GAP-T-I20-01；T-I21 报告 OBS-I21-01；`dao-ui-host/src/dispatch.rs` | 用户无法确认候选、管理记忆/标签/遗忘/P2；T-I21 只能用预置候选夹具联调 | 同进程本地管理 RPC + 复用/最小化 UI |
| P1-2 | **单写者锁与多进程管理冲突**：MCP 进程持锁到退出，独立 CLI/UI 进程无法操作同一账本 | `SECURITY.md` §6；`ledger/store.rs` 目录锁；T-I21 §4.2 说明 serve 与 UiHost 只能顺序交接 | `/daorust confirm` 这类外部命令不可行；UI 与 MCP 不能并存 | 单引擎进程同时承载 MCP + 管理 RPC；不要靠放宽锁解决 |
| P1-3 | **T-I21 分支会回退 `outputSchema` 修复**，且未合并 | `git diff main 1f9fbcd -- crates`：`tools.rs` 加回 `outputSchema`，3 个测试断言相反 | 直接合并会让 DSH MCP 客户端再次因 `outputSchema` 非 object 拒绝 `tools/list` | rebase 后丢弃这 4 处旧改动，只保留联调报告/文档 |
| P1-4 | **发布 exe 未编译 embedding 网络栈**：默认 feature 关闭，插件 exe 字符串检索无 rustls；真实 Provider/HTTPS/代理/重定向未测 | `dao-memory/Cargo.toml:17`；`embedding.rs:237-259`；`target/release/dao-standalone.exe` 无 rustls 字符串；插件配置 `embedding.enabled=false` | 打开 embedding 配置也只会 `EMBEDDING_REQUEST_FAILED`；向量语义检索不可用 | 明确在插件构建脚本启用 `--features embedding`，并加真实 Provider 冒烟与限网测试 |
| P1-5 | **真实旧数据迁移未验；明文与擦除残留风险** | `migration.md` §9；`SECURITY.md` §4/§8/§12；T-V13 受限项 | 无法证明 Node 现有数据能无损迁到 Rust；已擦除正文在 purge 前仍在账本/备份/legacy-preserved/export 中为明文；无静态加密 | 用脱敏真实数据做迁移/回滚验收；发布说明写清迁移后 purge 与加密建议 |
| P1-6 | **验证/发布证据缺口**：合并后未重跑 `cargo-deny`/`cargo-audit`/许可证全量；all-features 计数为静态推导；T-I21 未合并；许可证白名单待确认；T-L05 状态过时 | `T-L05/release-gate-prep.md` §2.2/§5；git 历史 | 不能声称发布门闭合；依赖预算 60/60 已触顶，任何新增依赖需先腾额度 | 合并后按 T-L05 §3.3 全量跑并归档；确认许可白名单；更新过期文档 |
| P1-7 | **配置路径/跨平台生成不一致**：`BundleInputs::storage_path` 用宿主 `Path::join`，`Platform::Unix` 在 Windows 上也生成 `\`；`McpBundlePaths` 同理 | `dao-config/src/bundles.rs:87-93`；`dao-memory/src/mcp/config.rs:131-142`；本次 4 个测试失败 | 跨平台生成配置/测试不稳定；插件与文档的路径示例在 Windows 下不同 | 明确“路径按宿主平台”并在测试中按 `PathBuf` 比较；或按 `Platform` 参数生成 `/` 或 `\` 并补两端测试 |
| P1-8 | **MCP 能力面受限**：6 工具、无 Session、固定 scope、`dao_memory_trace`/P2 不可用；MCP 协议最高 2025-06-18、serverInfo.version 0.1.0 | `mcp-tools.md` §4/§5；`mcp/protocol.rs:23-27`；Node mcp-client README | 与 Node 全形态体验差距明显；未来 MCP SDK 若要求新协议版本可能不兼容 | 定位清楚；如继续 MCP 路线，补 2026-07-28 协议兼容与版本号对齐 |

### P2

| 编号 | 问题 | 说明 |
|---|---|---|
| P2-1 | 语义边界差异 | `localeCompare` vs 码点序、JSON 键序、UTF-16 代理对、JS 数字特例、UUID 形状、同步取消；均已披露，常规 ASCII/CJK 数据等价 |
| P2-2 | MCP 参数投影丢参 | 两端一致地丢弃已声明参数（`facetPrefix`/`space`/`lang` 等）；需要产品决策，不要只修一端 |
| P2-3 | 测试告警/死代码 | Windows 下 sidecar bin 测试有 `dead_code`/`unused imports` 警告；`tools.rs` 保留 T-I24 之前的占位常量；T-I21 报告已承认部分文档口径过时 |
| P2-4 | 插件文档小漂移 | `plugins/dsh-dao-memory-rust/README.md:105` 写“5 个旧 TS 包”，Rust 仓库实际口径是 9 个历史非官方 TS 包快照 |
| P2-5 | 插件平台限制 | 只打包 Windows x64 exe；其他平台需重新编译并改 `cordis.patch.yml` 的 `command`；bundle 安装依赖 `pnpm`/DSH 版本匹配 |
| P2-6 | 安全边界 | 本地明文、无静态加密、无多租户物理隔离、同机同用户可绕过建议性文件锁；sidecar 无 TLS；仅适合本地可信环境（`SECURITY.md`） |

---

## 7. 后续对齐与接入改进建议

### 7.1 先定形态，再谈对齐

| 方案 | 做什么 | 工作量（1 名熟悉 Rust+DSH 的工程师，含单测，不含未知宿主 API 返工） | 风险/结论 |
|---|---|---|---|
| A. 维持 MCP-only 最小接入 | 只修 Windows、补写入/确认闭环（同一进程内）、保持 6 工具 | 3–5 人日 | 低风险；能得到“按需调用的工具型记忆 + 可确认写入”，但**没有主动召回、无 UI、无 P2/trace** |
| B. 推荐：先 A，再 TS Cordis 桥 + sidecar 单引擎 | 一个 Rust 引擎进程（sidecar）持有账本；TS 插件做 `agent/pre-step` 注入、12 工具注册、session 钩子、后台 worker；MCP/管理 RPC 作为前端 | A + 12–25 人日 | 与 Node 能力对齐的现实路径；需要固定 DSH 快照做 E2E；不建议直接 N-API |
| C. 在 B 上补完整 UI/PC 端 | `UiHost` 30 方法经本地 RPC 暴露；复用/重写 React 五标签、设置、locale；导入 Node UI 测试 | +5–12 人日 | 与 Node 产品体验接近；UI 工作量大头在 TS/React 与 6 spec 对齐 |
| D. N-API 进程内嵌入 | 新增 napi-rs 绑定让 Cordis 直接 `import` Rust 库 | 不建议（且与当前约束冲突） | 违反 `deny.toml` 方案 A；需重做构建分发/崩溃隔离/双语言测试；收益不如 B |

**建议选 B。** 先把“可写、可确认、可测”补齐（A），再补 TS 宿主壳恢复主动记忆；不要继续在 MCP 上叠功能来“模拟”主动记忆，MCP 没有 pre-step 钩子，天然做不到。

### 7.2 P0 级具体动作（按顺序）

**步骤 1：让 Windows 构建/测试转绿（0.5–1.5 人日）**

- `crates/adapters/dao-plugin-sidecar/src/main.rs:161`：把 `TransportKind::Unix` 分支的 `BoundListener::bind_unix` 调用放进 `#[cfg(unix)]`，非 Unix 返回明确的 `SidecarError::Config("unix socket transport is unavailable on this platform")`（`dao-standalone/src/rpc.rs:289-304` 已有同样写法，可直接复用模式）；平台默认已是 `TransportKind::platform_default()`，Windows 默认走 TCP 回环 + token。
- `crates/bins/dao-standalone/tests/cli.rs:1012` 的 `local_rpc_serve_protocol_lock_and_restart`：加 `#[cfg(unix)]`，另补一条 `#[cfg(windows)]` 的 TCP + token file 等价测试（或抽象连接 helper）。
- 路径断言：`dao-config/tests/config_format.rs:176/220`、`dao-memory/tests/mcp_config.rs:57/93` 改为用 `Path::new(&dsh_home).join("storages").join(...)` 生成期望值，或在测试里统一用 `/` 拼装并单独测宿主路径；同时决定 `BundleInputs::storage_path` 是否要真正按 `Platform` 生成分隔符（建议按宿主平台，测试跟着宿主走，避免 Windows 下给出假 POSIX 路径）。
- 把 `cargo check --workspace --all-targets --locked` 和至少 `cargo test --workspace --locked` 加入 Windows 本地验收脚本（可借鉴 T-B05，但链要更新到当前 main）；CI 若坚持仅 Linux，至少在 PR 模板加 Windows 本地结果项。
- 验收：Windows 上 `cargo check --workspace --all-targets --locked` 0 warning、`cargo test --workspace --locked` 全绿（预期 84 suites/608+ passed/1 ignored，具体以当前 main 为准）。

**步骤 2：在持锁进程内补写入闭环（2–4 人日）**

- Rust 侧新增“ingest 处理”模块（可放 `dao-memory` 或新 crate）：按配置周期/触发方式在同一线程内执行
  `ledger.lease(now, lease_ms)` → 校验/可选确定性解析/去重 → `ledger.stage` → 建候选 root（`status=candidate`，写 revision/root）→ `ledger.complete`；失败 `fail` 退避，重启后 `reconcile`。第一阶段可不接 LLM 抽取，只做确定性提升 + 候选根，保证 `remember` 能被确认。
- 因为当前 MCP 进程阻塞在 stdin 读循环上，需要给 MCP server 增加受控的周期唤醒（例如带超时读/空闲 tick），在 tick 里处理 ingest；不要起第二个进程抢锁。
- 在 MCP 进程内增加管理入口（三选一，需产品/契约确认）：
  1. 扩展 MCP 工具面：新增 `dao_memory_candidates` / `dao_memory_confirm` / `dao_memory_reject`（会打破“与 Node MCP 恰好 6 工具一致”，需同步文档和测试）；
  2. 同进程附加本地管理 RPC（Unix socket/TCP token，复用 sidecar 协议或新增 admin 方法），薄插件 `/daorust` 命令调用它；MCP 六工具保持不变；
  3. 用 `dao-ui-host` 的 `list/confirm/reject` 作为本地管理 RPC 的后端（推荐与步骤 4 合并设计）。
- 薄插件改造：`src/index.ts` 的 `/daorust` 增加 `candidates`、`confirm <id>`、`reject <id>`、`remember` 可选帮助；健康检查增加 pending ingest 数、候选数（不暴露正文/路径）。
- 验收（黑盒）：
  1) `dao_memory_remember` 返回后，账本 `ingest` 由 `pending` 变 `complete`，`roots` 出现 `candidate`；
  2) `/daorust candidates` 可列出，`/daorust confirm <id>` 后 root 变 `active`；
  3) `dao_memory_search` 能命中该记忆；DSH/子进程重启后仍存在；
  4) 未确认候选不可被 `search` 命中（保持“候选隔离”不变量）。

**步骤 3：修 T-I21 分支合并方式（0.5 人日）**

- 基于最新 `main` rebase `trae/agent-i21-dual-form`，**丢弃** `crates/core/dao-memory/src/tools.rs` 加回 `outputSchema` 的 hunk 和 `tests/mcp_tools.rs`/`tool_registry.rs`/`tools_contract.rs` 的旧断言；只保留 `T-I21-integration-report.md` 与必要文档更新。
- 重新跑 Linux 1.100.1 全量测试/门禁，再开 PR；同步更新 `T-L05/release-gate-prep.md` 中已过时的 PR 状态与 `plugins` README 的“5 个 TS 包”表述。

### 7.3 P1/P2 级对齐建议（阶段 B）

**步骤 4：交付 TS Cordis 桥（核心，5–10 人日）**

- 在 DSH 仓库（或独立插件包）新增一个 TS bundle，对齐 Node `dao-memory` 的 `apply(ctx)` 形态，但后端改为唯一 Rust 引擎进程（建议 `dao-plugin-sidecar` 或 `dao-standalone serve`，由其持有账本锁；若继续用 MCP stdio，也可让该进程同时开本地管理 RPC）：
  - `agent/pre-step`：调用 sidecar `recall/assemble_context`（或 `recall/awaken`），将返回块作为一条带 source 的 `user/message` 注入；如果挂载了 agent 形态 substrate（`daoSubstrate.scope === 'agent'`），按 Node 逻辑让出召回、保留 tools/pointer；实现 `workingMemory` 注入（从 sidecar 读取/或 Rust 返回渲染好的块）。
  - `ctx.tools.register`：把 `tools/list` 返回的 12 工具注册进 DSH，调用 `tools/call` 时透传 `sessionId`/`stage` 与取消语义；为每个 Session 通过 `capability/issue` 或 `admin/capability/grant` 授予 read/write/trace，保持 `capabilityMode: enforced` 的拒绝行为。
  - 后台循环：把 Node worker 的职责（`drainOutbox`、抽取/去重/巩固、P2 维护、遗忘提议收集、工作记忆 flush）映射到 Rust sidecar 的对应方法/新管理方法；宿主仅负责调度与注入 LLM 路由（`completion`/`sessionQuery`）。
  - 事件：`agent/turn-stopping` 调闭合/closure，`session/flush`/`session/disposed` 触发工作记忆观察与清理。
  - 配置：TS 壳读取 Cordis 配置后转成 Rust `configVersion:1` 严格 JSON（或直接调用 sidecar `config/get` 校验），禁止把凭据写进配置文件明文；保留 Node 默认值映射表并做等价测试。
- 验收：在固定 DSH 快照（官方 `9e7a095…` 或项目约定 dev 基线）里，用真实 Session 验证：用户文本触发自动召回、模型工具列表含 12 工具、确认后记忆可召回、重启恢复、非 DAO Session 能力拒绝、单写者冲突可见。

**步骤 5：把 UI 管理面接通（5–12 人日，可分期）**

- 在同一引擎进程暴露 `dao-ui-host` 的 30 个方法（新增本地 RPC 入口，复用 versioned JSON RPC 与双层信封；不要新开进程抢锁）。
- 最小可用先做：`/daorust` 的候选列表/确认/驳回/删除 + `UiHost.runtimeInfo`；再复用 Node `client-ui-dao-memory` 的 React 组件/Remote 类型，或按 T-C02 契约新建 TS Host Remote；把 6 个 UI spec 逐步纳入 E2E。
- 处理 `backfillAliases`：注入宿主的 LLM completion 路由；未注入时保持明确错误码；`tags()` 同数排序如要精确对齐 Node，引入确定性排序或与 Node 同步改（不要单边改）。
- `contentHash` 规范化（DEC-09）在跨语言 golden 未定前，固定一种规范化并写双端测试；如果要求与 Node 历史数据一致，优先对齐 Node 的 `JSON.stringify(value)` 键序。

**步骤 6：数据迁移、embedding 与验证闭环（3–6 人日）**

- 用脱敏的 Node `$DSH_HOME/storages` 数据生成真实迁移夹具，跑 `dao-migrate` 的 migrate/verify/rollback/export 与 Rust 读取等价测试；文档明确“迁移后如需物理删除已擦除内容，必须另行 purge，且备份/legacy-preserved 需按敏感数据清理”。
- 插件构建脚本改为显式 `cargo build --release --features embedding`（或拆两个二进制并在 README 标注），用真实 OpenAI/Ollama 本地端点各跑一次 `embed`/`probe`/`listModels` 与超时/重试/错误脱敏测试；MCP 配置若启用 embedding，要确认 DSH 凭据注入路径（环境变量/credential ref）。
- 合并后按 T-L05 §3.3 跑全量：`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`、`--all-features`、`check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py`、`check-license-policy.py`、`test-license-policy.sh`、`cargo deny --all-features ...`、`cargo audit`；归档原始输出；确认许可证白名单/拒绝族。
- 对外表述纪律：在步骤 1–2 完成前，不宣称 Rust 版“可用/可替代 Node 版”；在步骤 4 完成前，不宣称“主动记忆/自动召回”；在步骤 5 完成前，不宣称 UI 管理面可用。

### 7.4 里程碑与验收口径

| 里程碑 | 完成条件 | 对应能力 |
|---|---|---|
| M0（0.5–1.5 人日） | Windows `cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked` 通过；T-I21 文档以 rebase 后正确方式合并 | 跨平台工程基线 |
| M1（2–4 人日） | `remember → ingest 处理 → 候选根 → 同进程确认 → search 可见 → 重启保留` 黑盒通过；`/daorust` 可管理候选 | MCP 路径“可写可用” |
| M2（5–10 人日） | TS Cordis 桥接入真实 DSH 快照：自动召回、12 工具、能力守卫、Session 隔离、worker 运行 | 接近 Node 原生插件语义 |
| M3（5–12 人日） | UI 30 方法本地 RPC + 候选/记忆/标签/设置页面可用；6 个 UI spec 通过或明确差异 | 管理面可用 |
| M4（3–6 人日） | 真实数据迁移验收、真实 embedding Provider 冒烟、发布门全量证据闭合 | 发布候选 |

> 估算假设：1 名同时熟悉 Rust 与 DSH Cordis 的工程师；含单测与文档，不含需求反复、DSH 宿主 API 变更返工和 UI 视觉重设计。若 TS/Cordis 壳必须由不熟悉 Rust 的前端完成，M2/M3 需预留 30%–50% 联调缓冲。

---

## 8. 关键证据索引

| 主题 | 位置 |
|---|---|
| Rust 工作区/依赖/成员 | `Cargo.toml`、`Cargo.lock`、`README.md`、`docs/rust-rewrite/workspace-skeleton.md` |
| 禁用 N-API / tokio / sqlx | `deny.toml:59-60` |
| T-I19 适配层范围与缺失 | `docs/deliveries/T-I19/T-I19-impl-report.md` §1.2、§6 |
| T-I20 UI 宿主范围与外部依赖 | `docs/deliveries/T-I20/T-I20-impl-report.md` §8、§9 |
| T-I21 联调局限（ingest 未提升/无 UI RPC/无真实宿主） | `trae/agent-i21-dual-form:docs/deliveries/T-I21/T-I21-integration-report.md` §1、§5（第 22、212 行） |
| T-L05 发布门备料与风险 | `docs/deliveries/T-L05/release-gate-prep.md` §2、§4、§5 |
| MCP 六工具与差异 | `docs/rust-rewrite/mcp-tools.md` §3–§5、`crates/core/dao-memory/src/mcp/{protocol,server,config}.rs` |
| 12 工具契约与差异 | `docs/rust-rewrite/tools-registry.md` §2–§4、`crates/core/dao-memory/src/tools.rs`、`tool_handlers.rs:1940-1982` |
| outbox API 未被运行时调用 | `crates/core/dao-core/src/ledger/outbox.rs:231,286,319,389`；全仓 grep 仅测试/迁移/库内部使用 |
| Windows 编译失败点 | `crates/adapters/dao-plugin-sidecar/src/main.rs:161`、`crates/adapters/dao-plugin-sidecar/src/transport.rs:31`（`#[cfg(unix)]`）、`crates/bins/dao-standalone/tests/cli.rs:1024/1079/1096/1105` |
| Windows 路径断言失败 | `crates/core/dao-config/tests/config_format.rs:176/220`、`crates/core/dao-memory/tests/mcp_config.rs:57/93`、`crates/core/dao-config/src/bundles.rs:87-93`、`crates/core/dao-memory/src/mcp/config.rs:131-142` |
| embedding 默认未编译网络栈 | `crates/core/dao-memory/Cargo.toml:17`、`crates/core/dao-memory/src/embedding.rs:237-259`；`target/release/dao-standalone.exe` 字符串检索无 rustls（默认走 `UnavailableTransport`） |
| 安全边界/明文/擦除残留 | `SECURITY.md` §4、§6、§8、§11、§12 |
| DSH 插件加载模型 | `D:/deepseek/packages/boot/app-boot/src/profile.ts:6-21`（profile bundle = npm 包 + `dsh.bundle.patch`，Node 解析） |
| DSH 官方 MCP 接入 | `D:/deepseek/packages/mcp/mcp-client/README.md`、`D:/deepseek/docs/user/guide/mcp-memory.md` |
| 当前 Rust 薄插件 | `D:/deepseek/plugins/dsh-dao-memory-rust/package.json`、`src/index.ts`、`cordis.patch.yml:10-35`、`assets/dao-config.json`、`README.md` |
| Node 版主动召回/工作记忆/worker/auto-write | `D:/deepseek/packages/experimental/dao-memory/src/index.ts:1476,1583,1687,1731,1791,2066`；`auto-write.ts` |
| Node 安装包与验证 | `D:/deepseek/dist/dao-plugin-install-package-0.3.0-rc.2/README.md`、`VERIFICATION.md` |
| 历史验证结论 | `verification/T-V15…`（PASS）、`T-V17…`（复审 PASS）、`T-V18…`（PASS）、`T-V24…`（PASS）、`T-V25…`（复审 PASS） |

---

**一句话总结**：Rust 版已经是一个“内核较扎实、契约较完整”的记忆引擎，但目前还不是 Node.js 版 DAO 主动记忆的可替代物；它在 DSH 中只能被当作外部 MCP 工具服务使用，先修 Windows 构建和写入闭环，再补 TS Cordis 桥接与 UI，才是投入产出比最高的对齐路线。
