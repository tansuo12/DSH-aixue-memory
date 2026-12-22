# T-I18 — 独立形态装配（CLI / 严格配置 / MCP 集成 / 本地 RPC）

> **边界更新（2026-12-21）**：T-I18 交付时 MCP 为六工具/legacy 协议；后续 T-I25 已升级为
> 现代 `2026-07-28` + legacy 协商，并默认投影共享注册表 12 工具（`p2Enabled`/
> `p2ExpansionTools` 可关闭为 7 工具）。本文 §0/§1/§8 中的“六工具”“6 工具”为当时验收记录；
> 当前行为与配置见 `mcp-tools.md` 与 `config-extensions.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I18 独立形态装配（CLI/严格配置/MCP 集成/本地 RPC）（责任角色：后端 `dsh-backend`） |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12(`f67907e8…`) → T-I16 → T-L03 v4(`8ea044d5…`) → T-I14(`650d533f…`) → T-I15(`aa9692e6…`) → T-I23(`74e18c59…`) → T-I24(`11ecf0a9…`) → T-I25(`a7af5c40…`) → T-I17(`fc7b31e5…`，已通过 T-V17) → **T-I13(`aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408`，294467 B，前置依赖)** → T-I18 |
| 前置依赖 | **T-I13 迁移工具（独立补丁 `aafc214c…`，先于本补丁应用）**；本补丁不修改、不内嵌 T-I13 的迁移库/CLI/测试/文档，也不改动 T-I13 的 `Cargo.lock` 包条目；迁移引擎通过工作区库依赖直接调用 `dao-core::migration` 公开接口（`migrate/verify/verify_with_input_overrides/rollback/export/inspect_status`、`MigrateOptions`、`MigrationError`、`INPUT_CATEGORIES`），由 `dao-standalone` 内薄适配层保持原有 CLI 参数/JSON 输出/退出码契约；不复制迁移引擎、不启动子进程、不新增 T-I13 接口 |
| 唯一主交付物 | `deliveries/T-I18/T-I18-standalone.patch`（说明文档 `deliveries/T-I18/standalone.md`，仓库内 `docs/rust-rewrite/standalone.md` 同内容） 【外部历史】 |
| 变更范围 | 新增 `dao-memory::assembly` 真实装配层；重写 `dao-mcp` 入口接线真实依赖；实现 `dao-standalone` CLI/MCP/本地 RPC 与 T-I13 迁移库调用适配（`src/migration.rs`）；`dao-plugin-sidecar` 新增 `SidecarService::from_parts` 复用；新增 11 个默认（12 个 all-features）测试与本文档；**不修改 T-I13 任何源码/测试/文档** |
| 硬约束 | 零新增外部 crate/feature（tier2 维持 60/60）；无 `unsafe`；无新增稳定错误码；日志/错误不含正文、凭据、绝对私有路径；SPDX 头齐全 |
| 结论 | 自检通过：真实端到端配置→账本→冷索引→向量/embedding→12 工具→MCP stdio、失败矩阵、开关组合、重启与单实例锁、迁移命令委托、默认/all-features 全量测试与全部门禁；**独立验证归 T-V18，本文件不构成独立验证结论**；Windows 实机与真实 DSH 宿主未测（见 §9） |

---

## 0. 任务卡七项工件

1. **目标**：实现 Rust 独立形态装配：严格 JSON 配置加载、真实账本/冷索引/向量/embedding 装配、MCP stdio 六工具集成（复用 T-I25/T-I24）、本地 RPC 服务入口（复用 T-I17 协议与传输）、CLI（`config validate`/`self-check`/`mcp`/`serve`/`migrate`/`verify`/`rollback`/`export`/`status`）；输出/错误/退出码符合契约。
2. **输入**：T-I13、T-I16、T-I17、T-I25、T-C01、T-C02 §12、T-B00（历史基线参考）；历史非官方 TS 包快照 MCP/CLI 相关 spec（只读）。
3. **依赖**：T-I13（独立前置补丁）、T-I16、T-I17、T-I25。
4. **允许操作**：后端实现/测试/补丁；不引入 JS/YAML 引擎；不引入重型 CLI 库；不修改主仓库根、不合并。
5. **验收条件**：见 §1 逐条对照。
6. **唯一主交付物**：`deliveries/T-I18/T-I18-standalone.patch`。 【外部历史】
7. **责任角色**：`dsh-backend`。

---

## 1. 验收条件对照（自检口径）

| 卡内验收项 | 落地与自检证据（原始日志见交付 `evidence/`） 【外部历史】 |
|---|---|
| 1. CLI 子命令与退出码/stdout/stderr 契约有测试；MCP 命令 stdout 仅协议帧；配置校验失败定位字段且无 JS/YAML 求值 | `crates/bins/dao-standalone/tests/cli.rs`（4 组）：`--help`/无参数/未知命令退出码；`config validate` 输出 JSON 与字段路径错误；`mcp` 子命令 stdout 逐行协议帧、stderr 干净/前缀固定；严格 JSON 拒绝注释/尾逗号（`tests/assembly.rs::config_strict_json_v0_migration_and_field_locating`）；`str::json` 仅 `serde_json`，零 JS/YAML 引擎 |
| 2. MCP 集成复用 T-I25，不复制第二套工具逻辑；通过 T-I25 契约与 `dao-memory-mcp` 3 spec 行为对照 | `dao-mcp` 与 `dao-standalone mcp` 均调用同一 `assembly::load_and_assemble_with` 与 T-I25 `MemoryMcpServer`；`tests/mcp_e2e.rs` 与 `tests/assembly.rs` 验证 initialize/tools list(当前为 12，交付时为 6)/tools call/scope 参数拒绝/remember 仅候选/forget 仅撤回本连接候选；冷索引仅 memory；T-I25 既有 29 测试继续通过（二进制测试改为提供严格配置与显式路径）；当前另有现代协议与 P2 12 工具测试见 `mcp-tools.md` §7 |
| 3. migrate/verify/rollback 命令调用 T-I13 能力并遵循 dry-run 默认、备份/回滚；本地 RPC 与 T-I17 协议版本一致 | `dao-standalone` 直接依赖工作区 `dao-core::migration` 公开库接口（`src/migration.rs` 仅做参数/输出适配，不复制迁移逻辑、不 spawn 子进程、不新增接口）；`tests/cli.rs::migration_commands_delegate_to_t_i13_real_surface` 在真实新库上执行 migrate dry-run/confirm/verify/status/export/rollback/版本拒绝；`serve` 复用 `SidecarService::from_parts` 与 `dao-ipc-protocol::PROTOCOL_VERSION`，测试断言 `initialize` 返回 `dsh-dao-sidecar` / `1.0` |
| 4. 依赖/unsafe/密钥检查通过；补丁干净可应用+手工步骤；独立验证 T-V18 通过 | `evidence/deps*.log`（tier2 60/60 未变、direct 3/5）、`unsafe.log`（8/8 forbid、0 token）、`spdx.log`（186/186）、`license-policy.log`、`cargo-deny.log`、`cargo-audit.log`；正向/反向 `git apply --check/--apply` 见 `clean-apply.log`；手工步骤见 §10；**T-V18 由测试角色另行执行，本文档不宣称已通过** 【外部历史】 |

---

## 2. 装配图（真实组件）

```text
                       ┌──────────────────────────────┐
                       │ T-I16 strict JSON 配置        │  configVersion / v0→v1 迁移
                       │ (config validate / --config) │  凭据仅引用、字段路径定位
                       └──────────────┬───────────────┘
                                      ▼
   CLI 路径优先级: --flag > DSH_DAO_STANDALONE_*/MCP_* > DSH_DAO_* > plugin path > $DSH_HOME 默认
                                      │
              ┌───────────────────────┴────────────────────────┐
              ▼                                                ▼
   ┌─────────────────────┐                          ┌───────────────────────┐
   │ 启动自检/显式失败    │                          │ ResolvedPaths          │
   │ 缺失/冲突/损坏/权限  │                          │ 五路径互异（+P2/WM）    │
   └──────────┬──────────┘                          └───────────┬───────────┘
              └───────────────────────┬──────────────────────────┘
                                      ▼
                  ┌──────────────────────────────────────────┐
                  │ dao_memory::assembly::assemble           │
                  │                                          │
  Ledger::open ──►│ SharedLedger(Arc<Mutex<Ledger>>)         │  T-I11/T-I22 单写者锁
  (含 writer lock)│   ├─ ToolStore                           │  <ledger-dir>/.dao-ledger.writer.lock
                  │   ├─ ColdLedger                          │
                  │   ├─ P2MemoryStore (p2Enabled=true)      │
                  │   └─ ObjectVectorStore (p2Enabled=true)  │
                  │                                          │
  ColdSqliteStore │ ColdService (T-I12, 真实 BM25+SQLite)   │
  预检 open/scan  │   └─ SharedCold → MemoryOnlyColdIndex     │
                  │                                          │
  VectorIndex     │ VectorIndex(path, model, dimensions)     │  T-I23 向量空间隔离
  AliasVector     │ AliasVectorIndex + ScopedAliasCache      │  语义通道持久别名向量
  EmbeddingClient │ EmbeddingClient (T-I23)                  │  enabled 才创建；feature 关闭显式失败
                  │   ├─ embedding=on, feature=off → 依赖不可用错误（不静默关闭）
                  │   └─ wakeSemantic=true 需 embedding=true  │
                  │                                          │
                  │ MemoryService (semantic channel 门控)     │
                  │ MemoryToolRegistry (T-I24: 12 工具)      │
                  └───────────────┬──────────────────────────┘
                                  │
          ┌───────────────────────┼────────────────────────┐
          ▼                       ▼                        ▼
   ┌─────────────┐        ┌────────────────┐      ┌──────────────────┐
   │ dao-mcp     │        │ dao-standalone │      │ dao-standalone    │
   │ MCP stdio   │        │ mcp (T-I25)    │      │ serve (本地 RPC)  │
   │ 12 工具投影 │        │ stdout 仅协议帧│      │ T-I17 协议/传输   │
   └─────────────┘        └────────────────┘      │ SidecarService    │
                                                  │ from_parts       │
                                                  └──────────────────┘
   dao-standalone migrate|verify|rollback|export|status ──► dao_core::migration 公开库接口（T-I13 引擎，单可执行体内调用）
   dao-standalone config validate / self-check ──► 配置/路径预检（不写盘）
```

说明：

- `SharedLedger` 让工具、冷索引 reconcile、P2、对象向量共用同一个 `Ledger` 连接及同一把 `LEDGER_WRITER_LOCKED` 写者锁，不会产生第二个写者。
- `MemoryOnlyColdIndex` 仍作为 memory-only 过滤包装，但内部是 **真实 `ColdService`**（SQLite 冷库 + ledger reconcile + BM25），不再是空占位。
- `dao-standalone serve` 与 `dao-plugin-sidecar` 共用 T-I17 协议/传输/服务循环实现（`SidecarService::from_parts`），仅装配来源不同。

---

## 3. CLI 契约

### 3.1 命令与退出码

| 命令 | 行为 | 退出码 |
|---|---|---|
| `dao-standalone --help` / `help` | 用法写 stdout | 0 |
| `dao-standalone`（无命令）/ 未知命令 | 用法写 stderr | 2 |
| `dao-standalone config validate [--config PATH]` | 严格 JSON 加载/迁移/校验，安全摘要 JSON 写 stdout（无路径/凭据/正文） | 0 成功；1 配置失败；2 用法错误 |
| `dao-standalone self-check [path flags]` | 非破坏性起飞前预检：路径解析/状态、父目录可写性、依赖开关与 embedding feature 可用性；输出 `selfCheck` 状态 `initialize`/`existing`/`disabled`；损坏或权限不足直接拒绝 | 0；1；2 |
| `dao-standalone mcp [path flags]` | MCP stdio；stdout 仅协议帧；启动失败 `dsh: MCP startup failed: CODE (kind): ...` 写 stderr | 0 EOF；1 启动/传输失败；2 用法错误 |
| `dao-standalone serve [path flags] [server flags]` | 本地 RPC（Unix socket 主用/127.0.0.1 TCP+令牌）；stdout 始终空；错误 JSON 写 stderr | 0 正常关停；1 启动/运行失败；2 用法错误 |
| `dao-standalone migrate/verify/rollback/export/status ...` | 调用工作区库 `dao_core::migration`（T-I13 真实迁移引擎），薄适配层保持 CLI 参数/JSON/退出码契约 | 与 T-I13 一致：0/1；dry-run 默认；JSON 报告 stdout，编码错误 stderr |

`serve` 参数：`--config/--ledger/--cold/--vector-index/--alias-vector-index/--p2-state/--working-memory`、`--transport unix|tcp`、`--socket`、`--listen 127.0.0.1:PORT`、`--token-file`、`--lock-file`、`--queue-capacity`、`--max-connections`、`--max-request-bytes`、`--max-response-bytes`、`--timeout-ms`、`--graceful-timeout-ms`、`--idle-timeout-ms`、`--watch-stdin`；TCP 仅允许 `127.0.0.1`。

### 3.2 配置优先级与默认路径

优先级（高 → 低）：

1. CLI 参数（`--config`/`--ledger`/`--cold`/`--vector-index`/`--alias-vector-index`/`--p2-state`/`--working-memory`）
2. 形态环境变量：`DSH_DAO_STANDALONE_*`（独立形态）/ `DSH_DAO_MCP_*`（MCP 形态）
3. 共享环境变量：`DSH_DAO_CONFIG` / `DSH_DAO_LEDGER` / `DSH_DAO_COLD` / `DSH_DAO_VECTOR_INDEX` / `DSH_DAO_ALIAS_VECTOR_INDEX`
4. 配置插件路径：`plugins.dao-memory-cold.path`、`plugins.dao-memory-mcp.vectorIndexPath`（MCP 优先）、`plugins.dao-memory.vectorIndexPath`、`plugins.dao-memory.aliasVectorIndexPath`、`plugins.dao-memory.p2StatePath`（可选）、`plugins.dao-memory.workingMemoryPath`（可选）
5. 默认路径（`$DSH_HOME` = `DSH_HOME` 或 `$HOME/.dsh` 或 `.dsh`）：
   - 配置：`$DSH_HOME/dao-config.json`（**必须存在**，缺失即 `CONFIG_PARSE_ERROR`）
   - 账本：`$DSH_HOME/storages/dao-memory-ledger.sqlite`
   - 冷库：`$DSH_HOME/storages/dao-memory-cold.sqlite`
   - 向量：`$DSH_HOME/storages/dao-memory-vectors.json`
   - 别名向量：`$DSH_HOME/storages/dao-memory-alias-vectors.json`
   - RPC 运行时：`$DSH_HOME/run/dao-standalone.{sock,token,lock}`

空路径覆盖（如 `--ledger ""`）或配置中 `dao-memory-cold.path` 为空字符串视为缺失，显式失败 `MEMORY_INPUT_INVALID (path_missing)`。不静默回退到内存账本或临时目录。

### 3.3 配置解析与凭据

- 仅 `serde_json` 严格 JSON；无 YAML/JS 求值；`configVersion=1`，v0 扁平/包装结构由 T-I16 `migrate_document` 迁移并报告 `migration`；未来版本拒绝。
- 字段错误定位完整路径（如 `plugins.dao-memory.embedding.truncate`），错误文本不回显原始值。
- 凭据只接受 `env:<VAR>` / `credential:<name>` / `apiKeyEnv`；内联字面量返回 `CONFIG_SECRET_REFERENCE_INVALID` 且不回显。

### 3.4 输出与脱敏

- `dao-standalone` 错误 JSON：`{"error":{"code":"<既有稳定码>","kind":"<诊断类别>","message":"<安全说明>"}}`；不含绝对路径、凭据、正文。
- `dao-standalone mcp` 启动失败：`dsh: MCP startup failed: <CODE> (<kind>): <message>`（stderr）；stdout 绝无诊断。
- `serve` stdout 始终为空；协议帧仅走 socket/TCP；stderr 只含启动错误 JSON/诊断类别。
- `self-check`/`config validate` stdout 仅含版本/插件名/开关/计数/角色状态，不含私有路径。
- 所有 ledger/cold/sidecar 底层错误在装配层映射为固定安全文案，不回显底层 detail 中的路径。

---

## 4. 失败矩阵（逐项自检）

| 场景 | 触发 | 结果（退出码 / 码 / kind） | 测试/证据 |
|---|---|---|---|
| 缺配置 | 配置路径不存在 | 1；`CONFIG_PARSE_ERROR`；`config`；stderr 无路径 | `cli.rs::cli_usage_config_validate_and_self_check_contract`、`mcp_e2e`/`mcp_protocol` |
| 配置字段非法 | 未知字段/非法枚举/内联凭据/注释 JSON | 1；`CONFIG_FIELD_UNKNOWN` / `CONFIG_SECRET_REFERENCE_INVALID` / `CONFIG_PARSE_ERROR`；含字段路径、无值 | `assembly.rs::config_strict_json_v0_migration_and_field_locating`、`cli.rs` |
| 路径缺失 | 空字符串覆盖 / 空 cold path | 1；`MEMORY_INPUT_INVALID`；`path_missing` | `assembly.rs::path_conflict...`、`cli.rs` |
| p2 禁用但 `p2StatePath` 损坏 | `p2Enabled=false` + 损坏 P2 状态 | 不触碰 P2：`self-check`/`mcp` 均成功（`self-check.p2State=disabled`） | `cli.rs::t_v18_low_risk_findings_fixed`（F-01） |
| 路径冲突 | 任意两角色解析到同一路径（ledger/cold/config/vector/alias/p2/working） | 1；`MEMORY_INPUT_INVALID`；`path_conflict` | `assembly.rs::path_conflict...`、`cli.rs` |
| 库不存在（账本/冷库） | 目标文件不存在且父目录可写 | 允许初始化：`assemble` 创建；`self-check` 报 `initialize` | `cli.rs`（self-check initialize→existing）、`assembly.rs` |
| 父目录不可写 | 只读目录内新建账本/冷库 | `self-check`/`mcp`/`serve` 均拒绝：`MEMORY_INPUT_INVALID` 或 `MEMORY_COLD_INDEX_STALE`；`permission_denied` | `cli.rs::t_v18_low_risk_findings_fixed`（F-03/F-04）、`assembly.rs` |
| 账本损坏 | 非法 SQLite 字节/错误格式 | 1；`MEMORY_STORE_QUARANTINED` 或 `LEDGER_FORMAT_VERSION_UNSUPPORTED`；`ledger_corrupt`/`ledger_incompatible` | `assembly.rs::path_conflict...`、`cli.rs` |
| 冷库损坏 | 非法 SQLite / 行契约损坏 | 1；`MEMORY_COLD_INDEX_STALE` 或 `MEMORY_COLD_INDEX_CORRUPT`；`cold_corrupt` | `assembly.rs::path_conflict...`、`cli.rs` |
| 权限不足 | 只读目录/不可写路径 | 1；账本 `MEMORY_INPUT_INVALID`、冷库 `MEMORY_COLD_INDEX_STALE`、P2 `MEMORY_STORE_QUARANTINED`；kind 均为 `permission_denied`；无绝对路径 | `assembly.rs`（Unix chmod）、`cli.rs`（Unix 只读目录/冷库） |
| 单写者 | 同账本第二实例（MCP/standalone/sidecar） | 1；`LEDGER_WRITER_LOCKED`；`writer_locked` | `assembly.rs`、`cli.rs`（同账本不同锁文件） |
| 单实例锁 | 同 standalone run/lock 第二 `serve` | 1；`MEMORY_CONFLICT`；`already_running` | `cli.rs::local_rpc_serve_protocol_lock_and_restart` |
| 依赖不可用 | 见 §5 开关矩阵（embedding feature 关闭/凭据缺失/wakeSemantic 无 embedding/p2 无 toolsEnabled/状态损坏）；`self-check` 同样检查 | 1；对应既有码 + `dependency_unavailable`/`store_corrupt` | `assembly.rs::wake_semantic_requires_embedding...`、`p2_switch_combinations_are_explicit`、`cli.rs::t_v18_low_risk_findings_fixed`（F-03） |
| 配置冲突（MCP） | MCP 形态 `p2Enabled=true` + `toolsEnabled=false` | `config validate`/`mcp` 均显式拒绝：`MEMORY_INPUT_INVALID` + `dependency_unavailable: p2Enabled requires toolsEnabled`，不静默强制为 true | `assembly.rs::p2_switch_combinations_are_explicit`、`cli.rs::t_v18_low_risk_findings_fixed`（F-02） |
| 配置失败后的锁残留 | `serve` 配置缺失/非法 | 先加载校验配置/依赖再取单实例锁；失败不创建 lock 文件或运行时目录（F-05） | `cli.rs::t_v18_low_risk_findings_fixed`（F-05） |
| 迁移命令错误 | 旧数据版本不支持/校验失败/半迁移 | 与 T-I13 一致：退出码 1、stdout 空、stderr JSON `MIGRATION_*` | `cli.rs::migration_commands_delegate_to_t_i13_real_surface` |
| 正常关停/重启 | `shutdown` RPC / EOF | 退出码 0、socket/token 清理、状态持久化（账本+冷库+索引） | `cli.rs`（serve shutdown/restart）、`assembly.rs`（restart） |

---

## 5. 三开关组合行为（逐个证据化）

| 配置组合 | 装配行为 | 证据 |
|---|---|---|
| `embedding.enabled=false`，`wakeSemantic=false`，`p2Enabled=false` | 正常装配；不创建 embedding 客户端；语义通道/工具语义均关闭；P2 不创建运行时、不触碰状态文件；向量索引仍按路径装配（无查询向量时不调用）；工具注册 12 / 暴露 7 | `assembly.rs::assembly_builds_real_components_and_default_switch_state` |
| `embedding.enabled=false`，`wakeSemantic=true` | **显式失败** `EMBEDDING_DISABLED (dependency_unavailable)`，不静默退回纯关键词 | `assembly.rs::wake_semantic_requires_embedding...` |
| `embedding.enabled=true`，`embedding` feature **关闭**（默认构建），未注入传输 | **显式失败** `EMBEDDING_REQUEST_FAILED (dependency_unavailable)`；`mcp`/`serve`/`self-check` 一致拒绝，不在工具调用时静默失败；all-features 构建下 `self-check` 仅在凭据可用时通过 | `assembly.rs`、`cli.rs::t_v18_low_risk_findings_fixed`（F-03） |
| `embedding.enabled=true`，feature 开启，凭据引用未解析/环境变量缺失 | 配置期 `EMBEDDING_CREDENTIAL_MISSING` 或装配期 `EMBEDDING_CREDENTIAL_MISSING (dependency_unavailable)`；`ollama` 无需凭据 | `assembly.rs` 默认/feature 分支、T-I16 既有 12 测试 |
| `embedding.enabled=true`，feature 开启，凭据可用 | 创建真实 `EmbeddingClient`；`memory.service.has_semantic_channel()` 仅在 `wakeSemantic=true && enabled=true` 时为真 | `assembly.rs::embedding_feature_on_wires_semantic_and_vector_through_local_http`（本地回环 HTTP 真实传输，非 mock） |
| `wakeSemantic=true`，`embedding.enabled=true`，`enabled=true` | 安装语义通道；`SemanticEmbedder` + `ScopedAliasVectorCache` 均注入；工具检索语义重排可用；向量索引与别名向量索引落盘 | 同上（断言 `semanticChannel`、`toolSemantic`、`vectors.json`、`alias-vectors.json`） |
| `p2Enabled=false`（默认） | 不创建 P2Runtime/不触碰 `p2StatePath`（即使 `p2StatePath` 损坏也不校验不报错；`self-check.p2State=disabled`）；P2 5 工具不暴露、调用返回既有 `MEMORY_DISABLED`；注册 12 / 暴露 7 | `assembly.rs::assembly_builds...`、`cli.rs::t_v18_low_risk_findings_fixed`（F-01）、T-I24 既有测试 |
| `p2Enabled=true`，`toolsEnabled=true`，scope 齐备 | 真实 P2Runtime 装配（共享账本作为 P2MemoryStore/ObjectVectorStore）；`p2ExpansionTools=true` 暴露 12；`p2StatePath` 损坏则 `MEMORY_STORE_QUARANTINED (store_corrupt)` | `assembly.rs::p2_switch_combinations_are_explicit` |
| `p2Enabled=true`，`toolsEnabled=false`（Standalone **与 MCP**） | **显式失败** `MEMORY_INPUT_INVALID (dependency_unavailable): p2Enabled requires toolsEnabled`；MCP 不再静默把 false 覆盖为 true；`config validate`/`self-check`/`mcp`/`serve` 一致拒绝 | `assembly.rs::p2_switch_combinations_are_explicit`、`cli.rs::t_v18_low_risk_findings_fixed`（F-02） |
| `p2Enabled=true`，scope 缺失 | **显式失败** `MEMORY_INPUT_INVALID (dependency_unavailable)` | `assembly.rs`、T-I16 schema 测试 |

---

## 6. 单实例锁与 sidecar（T-I17）关系

- **`dao-standalone serve` 单实例锁**：复用 `dao_plugin_sidecar::runtime::SidecarLock`，默认 `<run>/dao-standalone.lock`（`$DSH_HOME/run` 或 `--lock-file`）；OS 文件锁 + 进程内登记；第二实例立即退出 1：
  `{"error":{"code":"MEMORY_CONFLICT","kind":"already_running","message":"standalone server is already running (single instance lock held)"}}`。
- **与 sidecar 锁的关系**：两者锁文件**分开**（`dao-sidecar.lock` vs `dao-standalone.lock`），各自保护自己的 runtime socket/token；两进程可以同时存在，但只能有**一个写账本**——共享 `<ledger-dir>/.dao-ledger.writer.lock`（T-I11/T-I22）在装配打开 `Ledger` 时获取，第二写者（另一形态/进程/实例）在打开账本前即返回 `LEDGER_WRITER_LOCKED (writer_locked)`，不进入冷库/工具初始化。
- **MCP 形态**：`dao-mcp`/`dao-standalone mcp` 不持有 socket 锁；每个连接进程在装配时获取同一账本写者锁，第二个同账本进程显式失败；stdin EOF 正常退出并释放锁。
- **崩溃/强杀**：OS 释放文件锁；残留 socket 由下一成功取得 `dao-standalone.lock` 的实例清理；账本/冷库 WAL 残留由 SQLite 恢复。
- **重启状态**：账本、冷库、向量/别名向量均在磁盘；`cli.rs` 测试验证 `shutdown` 后同路径重启，`tools/call dao_memory_search` 仍命中冷索引，单写者锁释放后可重新启动。

---

## 7. 依赖、许可、安全与门禁

- **外部依赖零新增/零新 feature**：`Cargo.lock` 外部包仍为 60（tier2=60/60 触顶）；`dao-standalone` 仅增加工作区内部边（`dao-memory`/`dao-plugin-sidecar`）与既有 `serde_json`，并直接使用已有的 `dao-core::migration` 库接口；**不依赖 `dao-migrate` crate，`dao-migrate` 仍仅 bin、无 `lib` 目标**；`Cargo.lock` 仅新增 `dao-standalone` 3 条依赖行，未改动 T-I13 的 `dao-migrate` 包条目；`dao-memory` 未新增 feature/依赖。tier1 默认 direct=3/external=16，all-features direct=5/external=29；tier3 与 tier1 `MATCH`。
- **unsafe**：8/8 crate 根 `#![forbid(unsafe_code)]`（含 T-I13 前置的 `dao-migrate` 根；本补丁不修改 T-I13 文件），`unsafe` token 0。
- **SPDX**：本补丁新增/修改的源文件均具 `SPDX-License-Identifier: MIT` + `Copyright (c) 2026 DSH-DAO`；全仓门禁结果依赖 T-I13 新 rebase 前置补丁自身是否补齐其文件头（本补丁不修改 T-I13 文件）。
- **许可**：`scripts/check-license-policy.py` 68 包全部白名单内 PASS；`cargo deny --all-features` advisories/bans/licenses/sources 全 ok；`cargo audit` 扫描 68 依赖 exit 0；许可证清单与拒绝族仍待用户最终确认。
- **稳定错误码**：本卡新增 0 个。使用既有 `CONFIG_*`、`MEMORY_*`、`LEDGER_*`、`MEMORY_COLD_*`、`EMBEDDING_*`；T-I13 迁移码沿用 T-I13 既有 `MIGRATION_*` 清单（非本卡新增）。无 §6.6 新增登记建议。
- **脱敏**：装配层错误映射不透传底层 detail 路径；测试断言 stderr/config/CLI 输出不含绝对路径与内联凭据；embedding 凭据只在 `SecretString`/运行时解析，不进日志/Debug。

---

## 8. 测试与验证证据

### 8.1 新增测试

| 测试文件 | 用例数 | 覆盖 |
|---|---:|---|
| `crates/core/dao-memory/tests/assembly.rs` | 6 默认 + 1 `embedding` feature | 真实组件装配与开关默认；真实 `ColdService` reconcile/搜索/重启持久化；P2 组合（含 MCP p2+tools=false 显式拒绝 F-02）；wakeSemantic/embedding feature-off 与凭据依赖错误；feature-on 本地 HTTP 真实 embedding + vector/alias 持久；路径冲突/缺失/损坏/权限/单写者；严格 JSON/v0 迁移/字段定位/凭据/无 JS |
| `crates/core/dao-memory/tests/mcp_e2e.rs` | 1 | `dao-mcp` 二进制真实配置→账本→冷索引→12 工具→remember/forget 候选语义→stdio 纯净→账本 ingest 落盘 |
| `crates/bins/dao-standalone/tests/cli.rs` | 5 | CLI 用法/退出码/config validate/self-check（initialize vs existing vs corrupt/冲突/缺失/权限/父目录可写性/embedding feature/依赖校验）；`mcp` 子命令真实全链与失败路径；`migrate/verify/status/export/rollback` 库委托；`serve` 协议版本/工具/冷搜索/单实例锁/单写者/重启；T-V18 F-01～F-05 回归（p2 禁用损坏状态、MCP p2+tools 冲突、只读目录、冷库权限 kind、serve 配置失败不残留 lock） |
| 既有 T-I25 测试调整 | 3 个二进制用例 | 保留断言并改为提供严格 JSON 配置与显式 ledger/cold/vector 路径（由“默认内存”切换为 T-I18 显式路径契约） |

### 8.2 全量真实计数（默认构建 / all-features）

基线链（T-I17 终态）为默认 493 / all-features 501。前置 T-I13 补丁含 14 个测试（`migration_tool.rs` 11、`dao-migrate cli.rs` 2、`dao-migrate` manifest 1）；本补丁新增 12/13：

```text
$ cargo test --workspace --locked
... 519 passed; 0 failed; 1 ignored（74 suites）

$ cargo test --workspace --all-features --locked
... 528 passed; 0 failed; 1 ignored（74 suites）
```

分 crate 真实计数（默认 / all-features）：`dao-config` 60/60、`dao-core` 115/115（+1 ignored）、`dao-memory` 247/256、`dao-migrate` 3/3、`dao-ipc-protocol` 26/26、`dao-plugin-sidecar` 36/36、`dao-standalone` 6/6、`dao-substrate` 26/26。T-I18 细分：`assembly` 6/7、`mcp_e2e` 1/1、`dao-standalone cli` 5/5；本补丁新增 12 默认 / 13 all-features；相对 T-I17 基线合计净增 26 / 27（含 T-I13 前置 14）。

### 8.3 门禁原始结果

```text
python3 scripts/check-deps.py                  # RESULT=PASS；tier1 3/16，tier2 60/60，tier3 16 MATCH
python3 scripts/check-deps.py --all-features   # RESULT=PASS；tier1 5/29，tier2 60/60，tier3 29 MATCH
bash scripts/check-unsafe.sh                   # crates_checked=8, 8/8 forbid, unsafe_token=0, PASS
python3 scripts/check-spdx-headers.py          # 186/186 OK, PASS（含 T-I13 新补丁文件头）
python3 scripts/check-license-policy.py        # 68 packages allowed, PASS
bash scripts/test-license-policy.sh            # copyleft 拒绝 / MIT 正对照 / 可选 feature 负向 PASS
cargo deny --all-features --log-level info check advisories bans licenses sources  # 0 errors, exit 0
cargo audit                                    # 68 crate dependencies, exit 0
```

说明：T-I13 新 rebase 补丁（`aafc214c…`）已补齐其 9 个新文件 SPDX 头；上述门禁为在 `…→T-I17→T-I13(aafc214c)→T-I18` 正式链上的重跑结果。

原始日志见 `evidence/`。 【外部历史】

### 8.4 环境

Linux x86_64；rustc/cargo 1.100.1；`CARGO_NET_OFFLINE=true`；沙箱无系统 gcc，使用预装 `python-zig 0.16` 包装 `CC/AR` 仅作环境适配，不写入仓库。

---

## 9. 已知限制与未验证项

1. **Windows 实机未测**：Unix socket/lock/权限测试仅在 Linux 验证；TCP 回环+令牌路径复用 T-I17 实现但未在 Windows 实机运行；Windows 路径大小写/权限归 T-V30。
2. **真实 DSH 宿主未接**：Cordis 生命周期、bundle 挂载、Remote 桥、UI 独立壳属 T-I19/T-I20/T-I21；本卡仅提供独立进程入口。
3. **真实外部 embedding Provider 未测**：`embedding` feature 的 HTTP 路径用本地回环真实 TCP/HTTP 验证（未 mock 传输），未对真实 OpenAI/Azure/Ollama/Cohere 端点发起请求。
4. **T-I13 真实旧数据夹具缺失**：迁移命令委托测试使用合成最小旧账本；真实旧数据仍为 T-I13 既有 L2-受限项。
5. **T-I13 前置依赖**：T-I13 为独立补丁，先于本补丁应用；本补丁只依赖 `dao-core::migration` 公开库接口（工作区内部依赖，不新增外部 crate），不内嵌/不修改 T-I13 源码、测试或锁条目。
6. **单写者为强约束**：MCP 与 standalone serve 同账本不能并发；多客户端共享应由同一服务进程/同一 Host 内调用，不提供多写者。
7. **许可证清单待确认**：沿用 T-L03 白名单与 60/60 上限；后续再引依赖需先腾出预算。
8. **独立验证**：本文件与证据均为实现者自检；T-V18 独立验证、T-G18 治理复核待执行。

---

## 9.1 T-V18 复审修复记录（F-01～F-06，全部已修）

| 编号 | 发现 | 修复 | 回归测试 |
|---|---|---|---|
| F-01 | `self-check` 在 `p2Enabled=false` 时仍校验损坏的 `p2StatePath`，与 `mcp` 不一致 | `preflight_paths(paths, p2_enabled)` 仅在 `p2Enabled=true` 时校验 P2 状态；禁用时输出 `p2State=disabled` 且不触碰文件 | `cli.rs::t_v18_low_risk_findings_fixed`（F-01） |
| F-02 | MCP 形态 `p2Enabled=true` + `toolsEnabled=false` 被静默强制 `toolsEnabled=true` | `build_memory_config` 在 MCP 强制前校验并显式拒绝 `MEMORY_INPUT_INVALID (dependency_unavailable): p2Enabled requires toolsEnabled`；`config validate`/`self-check`/`mcp`/`serve` 一致 | `assembly.rs::p2_switch_combinations_are_explicit`、`cli.rs::t_v18_low_risk_findings_fixed`（F-02） |
| F-03 | `self-check` 不检查父目录可写性与 embedding feature 可用性 | 新增父目录可写性检查（账本/冷库/P2 缺失或只读父目录）；`self-check` 调用 `validate_runtime_config` 校验 P2/embedding/wakeSemantic/feature/凭据依赖，feature-off 且配置启用 embedding 时拒绝 `EMBEDDING_REQUEST_FAILED`；`config validate` 增加 P2/tools 跨字段校验 | `cli.rs::t_v18_low_risk_findings_fixed`（F-03） |
| F-04 | 只读冷库目录被归类为 `cold_corrupt` | 冷库预检新增父目录可写性/文件读写权限检查，权限问题统一 `MEMORY_COLD_INDEX_STALE (permission_denied)`；冷库 SQLite `unable to open database file` 亦归权限 | `cli.rs::t_v18_low_risk_findings_fixed`（F-04） |
| F-05 | `serve` 先取单实例锁再读配置，配置失败残留 lock 文件 | `serve_local_rpc` 先 `prepare_assembly_with` + `validate_dependencies`，通过后才 `SidecarLock::acquire`；配置/依赖失败不创建运行时目录或锁文件 | `cli.rs::t_v18_low_risk_findings_fixed`（F-05） |
| F-06 | `standalone.md` 声称 `dao-standalone` 有 `dao-migrate` 内部边/`lib` 目标，与实际不符 | 文档改为实际依赖：`dao-standalone` 仅直连 `dao-core::migration` 与 `dao-memory`/`dao-plugin-sidecar`；`dao-migrate` 仍仅 bin、无 `lib` 目标；`Cargo.lock` 仅增 3 条 `dao-standalone` 依赖 | 本文件 §7、T-V18 完整性核对 |

---

## 10. 手工步骤（应用与运行）

```bash
# 1) 在 T-I10→T-I17→T-I13(新 rebase) 链上应用（正向/反向均干净）
#    先应用 T-I13 新补丁，再应用本补丁
git apply --check T-I13-migration.patch && git apply T-I13-migration.patch   # aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408
git apply --check T-I18-standalone.patch
git apply T-I18-standalone.patch
# 单可执行体：dao-standalone 直接链接工作区 dao-core 迁移库，无需额外进程/文件
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked

# 2) 严格配置与自检
cat > /tmp/dao-config.json <<'JSON'
{
  "configVersion": 1,
  "plugins": {
    "dao-memory": {
      "enabled": true, "toolsEnabled": true, "topK": 5,
      "scope": {"tenantId":"t","workspaceId":"w","ownerId":"o"},
      "vectorIndexPath": "/tmp/dao-standalone/vectors.json",
      "aliasVectorIndexPath": "/tmp/dao-standalone/alias-vectors.json"
    },
    "dao-memory-cold": {"path": "/tmp/dao-standalone/cold.sqlite", "openAt": "first-search"},
    "dao-memory-mcp": {"scope": {"tenantId":"t","workspaceId":"w","ownerId":"o"}}
  }
}
JSON
mkdir -p /tmp/dao-standalone
cargo run -p dao-standalone --locked -- config validate --config /tmp/dao-config.json
cargo run -p dao-standalone --locked -- self-check --config /tmp/dao-config.json \
  --ledger /tmp/dao-standalone/ledger.sqlite --cold /tmp/dao-standalone/cold.sqlite

# 3) MCP stdio（stdout 仅协议帧）
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"dao_memory_search","arguments":{"query":"desk"}}}' \
  | cargo run -p dao-standalone --locked -- mcp --config /tmp/dao-config.json \
      --ledger /tmp/dao-standalone/ledger.sqlite --cold /tmp/dao-standalone/cold.sqlite

# 4) 本地 RPC（另一终端用 client 初始化/调用；或发 shutdown）
cargo run -p dao-standalone --locked -- serve --config /tmp/dao-config.json \
  --ledger /tmp/dao-standalone/ledger.sqlite --cold /tmp/dao-standalone/cold.sqlite \
  --socket /tmp/dao-standalone/run/serve.sock --lock-file /tmp/dao-standalone/run/serve.lock

# 5) 迁移命令（直接调用 T-I13 dao_core::migration 库；dry-run 默认，--confirm 落盘）
cargo run -p dao-standalone --locked -- migrate --source <old-dir> --target <new-dir> --backup <backup-dir>
cargo run -p dao-standalone --locked -- migrate --source <old-dir> --target <new-dir> --backup <backup-dir> --confirm
cargo run -p dao-standalone --locked -- verify --target <new-dir> --source <old-dir> --sample 10
cargo run -p dao-standalone --locked -- status --target <new-dir>
cargo run -p dao-standalone --locked -- export --target <new-dir> --out <export-dir> --confirm
cargo run -p dao-standalone --locked -- rollback --target <new-dir> --backup <backup-dir> --confirm

# 6) 反向应用
git apply -R T-I18-standalone.patch
```

注意：`dao-mcp` 原“无配置默认内存账本”兼容行为已按 T-I18 严格路径契约移除；`dao-mcp` 现在要求严格配置与可解析的账本/冷库路径（T-I25 二进制测试已同步提供临时配置与显式路径）。`dao-mcp` 仍支持 `--config/--ledger/--cold/--vector-index/--alias-vector-index` 与 `DSH_DAO_MCP_*`/`DSH_DAO_*` 环境变量。
