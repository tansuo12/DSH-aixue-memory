# DSH-DAO Rust 配置体系、版本迁移与个性化扩展（T-I16）

> **边界更新（2026-12-21）**：本文 T-I16 交付时点的“不引入 N-API”约束仅描述当时记忆核心/配置层的范围；
> 2026-12-21 按用户指令新增独立的 N-API 适配层 `crates/adapters/dao-napi`（不改配置模型与核心同步设计）。
> 当前集成方式见 `napi-integration.md` 与 `build-and-release.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I16 — 配置体系、版本迁移与 persona/skill 个性化扩展 |
| 责任角色 | 后端 |
| 契约基线 | `docs/deliveries/T-C01/contract-baseline.md` §5（配置字段与默认值）、§8（设计总纲核验条目） |
| 基线链路 | T-I10 工作区骨架 + T-I11/T-I22 当前账本交付（`docs/deliveries/T-I10/`、`docs/deliveries/T-I11/`、`docs/deliveries/T-I22/` 当前件）；补丁在此基础上新增核心 crate `crates/core/dao-config` |
| 唯一主交付物 | `deliveries/T-I16/T-I16-config-extensions.patch`（同目录说明文档与证据） 【外部历史】 |
| 结论 | 统一配置模型、严格 JSON、`configVersion` 与 v0→v1 迁移、历史非官方 TS 包快照字段 schema/默认值/边界、策略预设、embedding 解析与凭据脱敏、persona/工具预设、skill 配置加载面、13 个扩展点契约与注册表全部落地并测试通过；独立形态零 JS/YAML 求值 |

> 本文件随 T-I16 补丁写入仓库 `docs/rust-rewrite/config-extensions.md`；共享交付目录保留同名副本。

---

## 1. 范围与边界

### 1.1 本卡实现

1. **配置是一等公民**：格式、加载、校验、默认值、版本标识、迁移与兼容路径集中在 `dao-config` 一个 crate；
2. **历史非官方 TS 包快照配置契约**：`dao-memory`（101 标量/枚举/数组字段 + `scope` + `embedding` = 103 顶层字段；`embedding` 17 子字段）、`dao-memory-store`（9）、`dao-memory-cold`（6）、`dao-substrate`（7）、`client-ui-dao-memory`（4）、`dao-memory-mcp`（8：6 标量 + `scope` + `embedding`；较 T-C01 基线新增 `p2Enabled`/`p2ExpansionTools`）、`dao-tier-b-preview`（0）；bundle 两种形态与策略预设以严格 JSON 模板产出；
3. **版本与迁移**：统一 `configVersion = 1`；v0 旧扁平 `dao-memory` 配置与无版本号包装结构均可确定性迁移到 v1；未来版本显式拒绝；迁移幂等；
4. **策略预设**：37 个字段 × 3 个预设（`performance` / `balanced` / `conservative`），显式配置字段优先，`custom` 不套预设；
5. **Embedding**：显式配置 > 环境变量 > provider 默认；Qwen3 离散维度、Azure 必填项、`truncate` 口径、凭据引用（`env:` / `credential:` / `apiKeyEnv`）与脱敏；
6. **现有键与整行替换覆写**：`dao-memory` 既有配置键全部保留；把 README 的整行替换注意项变成 `replace_plugin_config` / `inspect_whole_line_override` 可执行检查；
7. **persona / 工具预设**：可配置、可校验、可局部覆写；覆写失败事务式回退到上一有效值；`preset-dao` 作为配置模板（非写死逻辑）；
8. **skill 配置接入面**（历史非官方 TS 包快照基线缺口）：历史非官方 TS 包快照侧声明式 `skills` 配置、严格 JSON 清单加载、覆写、best-effort / strict 失败回退与诊断；不重写宿主 skill 机制；
9. **扩展点契约与注册表**（基线缺口补全）：12 个历史非官方 TS 包快照既有扩展点 + `skill_catalog` 新增接入面，稳定契约版本、优先级组合、事务式批量注册、配置不变量守卫。

### 1.2 明确不做 / 边界约束

- 不引入 YAML/JS 引擎；独立形态配置只接受严格 JSON（注释、尾逗号、`!!js`、单引号等直接解析失败）。
- 不做网络 I/O：embedding 只解析与校验配置，不构造 HTTP/TLS 客户端（客户端归 T-I15/T-I17）。
- 不重写宿主 skill 机制：只提供历史非官方 TS 包快照侧配置与严格 JSON 描述符加载，不执行脚本，不读取 YAML。
- 不把用户层策略写死：persona 文本、工具清单、skill 集合、策略预设均是配置/模板；程序只固化安全与不变量（§8）。
- 不改主仓库根、不合并；不引入 `tokio` / `sqlx` / N-API；核心 crate 根部 `#![forbid(unsafe_code)]`。

---

## 2. 统一配置格式（`configVersion = 1`）

### 2.1 v1 文档结构

```json
{
  "configVersion": 1,
  "plugins": {
    "dao-memory": {
      "strategy": "balanced",
      "topK": 5,
      "scope": { "tenantId": "local", "workspaceId": "<历史工作区>", "ownerId": "host" },
      "embedding": {
        "enabled": false,
        "provider": "openai",
        "apiKey": "env:DSH_DAO_EMBEDDING_API_KEY",
        "truncate": "right"
      }
    },
    "dao-memory-store": {},
    "dao-memory-cold": { "path": "/home/user/.dsh/storages/dao-memory-cold.sqlite" },
    "dao-substrate": { "mode": "host" },
    "client-ui-dao-memory": {},
    "dao-memory-mcp": {
      "scope": { "tenantId": "local", "workspaceId": "workspace", "ownerId": "host" },
      "p2Enabled": true,
      "p2ExpansionTools": true
    },
    "dao-tier-b-preview": {}
  },
  "persona": {
    "id": "dao",
    "name": "DAO",
    "description": "DAO living-assistant preset; the substrate child owns the per-step Frame.",
    "order": 6,
    "prefix": "You are DAO, a persistent assistant. ...",
    "tools": [
      { "id": "time-context", "name": "@deepseek-ai/dsh-time-context" },
      { "id": "tool-fs", "name": "@deepseek-ai/dsh-tool-fs", "config": { "root": "workspace" } }
    ]
  },
  "skills": {
    "enabled": true,
    "directories": [],
    "entries": [
      { "id": "my-skill", "name": "My Skill", "enabled": true, "priority": 0 }
    ],
    "overrides": { "my-skill": { "enabled": false } },
    "fallback": "best-effort"
  },
  "extensions": [
    {
      "id": "my-wake-source",
      "point": "wake_source",
      "contractVersion": 1,
      "priority": 100,
      "enabled": true,
      "config": { "kind": "custom" }
    }
  ]
}
```

规则：

- 顶层仅允许 `configVersion`、`plugins`、`persona`、`skills`、`extensions`；未知顶层键拒绝（路径即键名）。
- `plugins` 键为包名规范 id；接受挂载别名 `dao-memory-ui` → `client-ui-dao-memory`，与规范名同时出现时拒绝。
- 所有对象严格拒绝未知字段（`CONFIG_FIELD_UNKNOWN`），并定位到完整字段路径（如 `plugins.dao-memory.embedding.truncate`）。
- 未配置的可选字段遵循契约：有默认值则填默认，无默认（`modelProvider` 等 6 个模型路由字段、`scope` 仅在需要时）保持 undefined 不写入。
- `dao-memory.toolsEnabled = true` 时必须显式提供 `scope`（对应历史非官方 TS 包快照 `apply` 的抛错语义）；该检查在策略预设应用**之后**执行，因此 `strategy: performance` 也会触发此约束。
- `persona` 缺失表示不启用 persona；运行时不写死任何 persona 文本。`skills` 缺失等价于空配置。
- 加载入口：`load_config_str` / `load_config_file` / `load_config_value`；底层 JSON 解析为 `parse_strict_json`（`serde_json`，拒绝非标准 JSON）。

### 2.2 插件字段与默认值（来源 T-C01 §5）

| 插件 | 字段数 | 说明 |
|---|---:|---|
| `dao-memory` | 103 顶层（101 + `scope` + `embedding`）；`embedding` 17 子字段 | 全部默认值由合成夹具 `expected-dao-memory-defaults.json` 从契约基线逐项比对（95 个有默认值字段 + 6 个无默认模型路由字段 + scope/embedding） |
| `dao-memory-store` | 9 | 容量/重试边界与契约一致 |
| `dao-memory-cold` | 6 | `path` 必填 |
| `dao-substrate` | 7 | `mode: host|agent` |
| `client-ui-dao-memory` | 4 | 正整数边界在加载时校验 |
| `dao-memory-mcp` | 8（6 标量 + `scope` 必填 + `embedding` 可选） | 固定 scope；`p2Enabled`/`p2ExpansionTools` 默认 `true`，默认暴露 12 工具，关闭后 7 工具 |
| `dao-tier-b-preview` | 0 | 任意键拒绝 |

边界语义与 Schemastery 对齐：`number.step(1).min(n)` → 整数且 `>= n`；`number.min(a).max(b)` → 有限数且闭区间；`z.union` → 字符串枚举；无默认字段保持 absent。

### 2.2.1 与 T-C01 §5 的对齐关系与新增字段

对齐关系（字段名、类型、默认值、边界逐项取自契约基线）：

- §5.1 `dao-memory`（103 顶层 = 101 字段 + `scope` + `embedding`；`embedding` 16 子字段）→ `DAO_MEMORY_FIELDS` / `DAO_MEMORY_NESTED` / `EMBEDDING_FIELDS`（另纳入 `truncate`，见下）；默认值由 `tests/fixtures/expected-dao-memory-defaults.json` 逐项比对；
- §5.2 `dao-memory-store`（9）→ `DAO_MEMORY_STORE_FIELDS`；
- §5.3 `dao-memory-cold`（6，`path` 必填）→ `DAO_MEMORY_COLD_FIELDS`；
- §5.4 `dao-substrate`（7）→ `DAO_SUBSTRATE_FIELDS`；
- §5.5 `client-ui-dao-memory`（4 键，默认值唯一权威为 §5.5，本实现与之逐项一致）→ `CLIENT_UI_DAO_MEMORY_FIELDS`；挂载别名 `dao-memory-ui` 归一为规范名；
- §5.6 `dao-memory-mcp`（8 顶层 = 6 标量 + `scope` 必填 + `embedding` 可选；其中 `p2Enabled`/`p2ExpansionTools` 为本卡后续扩展）→ `DAO_MEMORY_MCP_FIELDS` / `DAO_MEMORY_MCP_NESTED`；
- §5.9 `dao-tier-b-preview`（0 字段）→ `DAO_TIER_B_PREVIEW_FIELDS`；
- §5.10 `strategy` 37 字段 × 3 预设 → `strategy` 模块；§5.7/§5.8 两 bundle 配置 → `bundles` 模块严格 JSON 模板；
- §5.11 子格式版本（domain v12、向量 v2 等）保持原样，不被统一 `configVersion` 改写。

T-C01 §5 未定义、由本卡新增/统一的配置面（不改变历史非官方 TS 包快照既有字段）：

| 位置 | 字段 | 类型 / 默认 | 说明 |
|---|---|---|---|
| 顶层 | `configVersion` | 非负整数，当前 `1`；缺失按 v0 迁移 | 统一配置文档版本，见 §2.4 |
| 顶层 | `persona` | 对象，可选；缺失不启用 | persona / 工具预设，见 §5 |
| 顶层 | `skills` | 对象，可选；`enabled=true`、`directories=[]`、`entries=[]`、`overrides={}`、`fallback=best-effort` | skill 声明式接入面，见 §6 |
| 顶层 | `extensions` | 数组，默认 `[]` | 扩展点声明，见 §7 |
| `dao-memory.embedding`、`dao-memory-mcp.embedding` | `truncate` | `left \| right`，无默认 | 历史非官方 TS 包快照解析器/README/UI/MCP 已有而 `dao-memory` Schemastery 漏列；本卡统一纳入（§3.3） |
| `dao-memory-mcp.embedding.timeoutMs` | — | 整数 `>= 1` | 与解析器 `positiveInt` 统一（§3.3） |
| `plugins` 键 | `dao-memory-ui` | 挂载别名 | 归一为 `client-ui-dao-memory`；与规范名并存时拒绝 |

T-C01 §5 中任何既有字段的名称、默认值或边界均未改动；`dao-memory-mcp` 的 `p2Enabled`/`p2ExpansionTools`（默认 `true`，布尔）为 T-I25 后续扩展字段，用于共享 P2 运行时与 `expand_*` 工具投影。

未知字段策略：顶层只允许 `configVersion`/`plugins`/`persona`/`skills`/`extensions`；插件、嵌套对象（`scope`/`embedding`）、persona/skill/extension 声明均严格拒绝未知键（`CONFIG_FIELD_UNKNOWN`，路径精确到字段/数组下标）；`metadata`/`config` 及工具 `config` 为有意保留的自由 JSON 块（做固化不变量检查与导出脱敏），由对应扩展处理器定义语义。

### 2.3 既有配置键与整行替换覆写语义

历史非官方 TS 包快照 `README.md:64`：DSH profile patch 对 `dao-memory` 是**整行替换**而不是深合并；覆写时必须保留关键字段，否则 bundle 默认值不会到达。本卡提供可执行 API（`override_semantics` 模块）：

- `replace_plugin_config(document, plugin, replacement)`：模拟整行替换（先移除同规范名/别名旧键，再插入新块），**不继承**旧块任何字段；
- `inspect_whole_line_override(kind, replacement)`：
  - `dao-agent-bundle` 必须保留：`p2StatePath`、`forgettingProposalPath`、`workingMemoryPath`、`capabilityMode`、`capabilityDefaultActions`、`metabolismIntervalMs`；
  - `dao-bundle` 必须保留：`p2StatePath`、`workingMemoryPath`、`metabolismIntervalMs`；
  - 缺失时返回 `CONFIG_OVERRIDE_PRESERVE_MISSING` 并逐字段定位（`plugins.dao-memory.<key>`）。
- 测试覆盖：浅替换不继承（遗漏 `vectorIndexPath` 回落为空串而不是 bundle 路径）、遗漏 `forgettingProposalPath` 回落为 `""`、最小替换块被逐项拒绝、补齐保留键后通过。

### 2.4 版本标识、迁移与兼容路径

统一格式版本常量 `CONFIG_FORMAT_VERSION = 1`。`migrate_document` 为纯函数且幂等：

| 输入形态 | 识别 | 迁移结果 | `MigrationReport` |
|---|---|---|---|
| `configVersion: 1` | 当前版本 | 原样通过 | `migrated=false`，`steps=[]` |
| 无 `configVersion`，且含任一 v1 包装键（`plugins`/`persona`/`skills`/`extensions`）或空对象 | 未编号包装（v0b） | 补 `configVersion: 1` | `from=0,to=1,migrated=true` |
| 无 `configVersion`，且顶层是 dao-memory 扁平键 | 旧扁平配置（v0a） | 包成 `plugins.dao-memory` 并补 `configVersion: 1` | `from=0,to=1,migrated=true`，2 步 |
| 显式 `configVersion: 0` | 旧扁平配置（v0a）；若混入 v1 包装键则拒绝 | 同上 | 同上 |
| 显式 `configVersion > 1` | 未来版本 | 拒绝：`CONFIG_VERSION_UNSUPPORTED`（路径 `configVersion`） | — |
| `configVersion` 非整数 / 负数 / 字符串 | 非法版本 | 拒绝：`CONFIG_VERSION_INVALID` | — |
| 根不是对象 | 非法文档 | 拒绝：`CONFIG_ROOT_TYPE` | — |

- v1 文档序列化（`ResolvedConfigDocument::to_json`）可再次加载得到相同解析结果（测试覆盖 round-trip）。
- 历史非官方 TS 包快照没有任何统一配置文件版本字段（契约 §5.11 仅列各子格式版本：domain v12、工作记忆 v1、向量 v2、别名向量 v1、P2 快照 v1、遗忘提议 `{version:1}`、`dao-agent-state-v1`）；本卡定义的是**统一配置文档**版本，不改写这些子格式版本。
- 兼容策略：只承诺 `0..=1`；新增不兼容字段时递增版本并新增有序迁移函数，保留旧迁移测试。

---

## 3. 关键口径

### 3.1 策略预设

`strategy` 默认 `balanced`；数据与 `dao-memory/src/strategy.ts` 逐字段一致（37 个字段 × 3 个非 `custom` 预设）。规则：schema 默认值先填入，预设只覆盖**未显式配置**的字段；`custom` 不套预设；显式字段即使非法也先被 schema 拒绝。预设不触碰 provider 路由、凭据、scope 与索引路径。

### 3.2 Embedding 解析

- 优先级：显式配置 > 环境变量（`DSH_DAO_EMBEDDING_*` 16 个变量）> provider 默认（openai/azure-openai/ollama/cohere）。
- 默认值：`enabled=false`、`provider=openai`、模型/地址随 provider、`batchSize=64`、`dimensions=1536`（`qwen/qwen3-embedding-0.6b` 默认 1024）、`timeoutMs=30000`、`maxRetries=2`、`retryBaseDelayMs=250`、`cacheMaxEntries=1000`、`cacheTtlMs=300000`、`normalize=true`、`truncate=undefined`。
- Qwen3 离散维度：0.6B `[64,128,256,512,768,1024]`、4B `[... ,1536,2048,2560]`、8B `[... ,4096]`；不匹配时 `EMBEDDING_CONFIG_INVALID` 定位 `plugins.<plugin>.embedding.dimensions`。
- Azure：`enabled` 且 provider 为 `azure-openai` 时必须同时有 `azureDeployment` 与 `azureApiVersion`（显式或环境变量）。
- 密钥：**只接受引用**——`apiKey` 必须是 `env:<VAR>` 或 `credential:<name>`，内联字面量返回 `CONFIG_SECRET_REFERENCE_INVALID` 且错误文本不回显；`apiKeyEnv` 指定环境变量名；未配置 `apiKeyEnv` 时读取 `DSH_DAO_EMBEDDING_API_KEY`。`enabled=true` 且非 ollama provider 时：既未配置 `apiKey` 引用也未配置 `apiKeyEnv`，或显式 `apiKey` 引用（`env:`/`credential:`）无法解析，返回 `EMBEDDING_CREDENTIAL_MISSING`（新增稳定码，来源 T-I16；路径 `plugins.<plugin>.embedding.apiKey`）；仅配置 `apiKeyEnv` 而对应环境变量暂未设置时解析通过并标记 `has_credential_reference=true`，凭据留待运行时解析。其余 embedding 配置语义错误仍返回历史非官方 TS 包快照既有码 `EMBEDDING_CONFIG_INVALID`。
- 环境变量解析：整数/非负数字非法或越界时错误定位到 `env.<VAR>`；布尔只接受 `1/true/yes` 与 `0/false/no`，其他值回落默认（与历史非官方 TS 包快照一致）。
- 脱敏：`ResolvedEmbeddingConfig` 的 `Debug`、`redacted_json()` 使用去 userinfo/query/fragment/尾斜杠的 `safe_base_url()`，凭据显示 `[REDACTED]`/`apiKeyPresent`；`SecretString` 的 `Debug`/`Display` 固定 `[REDACTED]`，仅 `expose()` 可取原值；任意配置导出可调用 `redact_value` 递归脱敏（`apiKey`、`token`、`secret`、`password` 等键）。

### 3.3 `embedding.truncate` 明确口径（历史非官方 TS 包快照差异）

- **历史非官方 TS 包快照事实**：`truncate`（`left|right`）存在于 `EmbeddingConfigInput`、`resolveEmbeddingConfig`、`dao-memory/README.md`、`client-ui-dao-memory` 设置字段与 `dao-memory-mcp` 的 embedding schema，但未列入 `dao-memory` 的 Schemastery `Config` 对象（见契约 §5.1 补充与 §10）。
- **本卡口径**：`truncate` 作为一等可选字段同时纳入 `dao-memory` 与 `dao-memory-mcp` 的统一 `embedding` 子 schema（17 个子字段 = 历史非官方 TS 包快照的 16 个 + `truncate`），类型为枚举 `left|right`、无默认值、支持环境变量 `DSH_DAO_EMBEDDING_TRUNCATE`；非法值在 raw schema 阶段以 `CONFIG_FIELD_ENUM` 拒绝并定位 `plugins.<plugin>.embedding.truncate`，环境变量非法定位 `env.DSH_DAO_EMBEDDING_TRUNCATE`。
- 这是补齐 Schemastery 漏列、消除解析器/README/UI/MCP 与 schema 不一致，不引入新行为；测试覆盖两插件接受 `left/right`、拒绝其他值并断言解析结果与脱敏 JSON。
- 另：`dao-memory-mcp` 的 `timeoutMs` 在历史非官方 TS 包快照 schema 为 `number.min(1)`，按解析器 `positiveInt` 实际要求统一为整数 `>=1`；该统一在加载期即拒绝小数，文档如实记录。

### 3.4 独立形态无 JS 求值（bundle 模板）

`bundle_document` / `resolve_bundle` 把历史非官方 TS 包快照 `cordis.patch.yml` 中 `!!js dshHomePath(...)`、`process.cwd()`、`process.platform` 替换为宿主显式输入：

- `BundleInputs { dsh_home, workspace_id, tenant_id, owner_id }`（tenant 默认 `local`、owner 默认 `host`）；
- `Platform::{Unix, Windows}` 决定 `tool-bash`/`tool-pwsh` 的 `disabled`，不读取编译目标；
- 两种 bundle 的配置值逐项对齐契约 §5.7/§5.8；测试断言产物文本不含 `!!js`、`process.cwd`、`process.platform`、`dshHomePath`。

---

## 4. 错误码与定位

`ConfigErrorCode` 共 **24** 个稳定字符串（`crates/core/dao-config/src/error.rs` 的 `as_str()` 为唯一实现源；`ConfigError` 聚合多个问题，`Display` 为 `CODE at path: message`）。下表 24 行逐项列出完整字符串与枚举变体，`tests/error_codes.rs` 对枚举字符串、本表与文档 §4.1 新增稳定码清单做一致性断言：

| # | 错误码（完整字符串） | 枚举变体 | 归属 |
|---:|---|---|---|
| 1 | `CONFIG_PARSE_ERROR` | `ConfigParseError` | 新增（来源 T-I16） |
| 2 | `CONFIG_ROOT_TYPE` | `ConfigRootType` | 新增（来源 T-I16） |
| 3 | `CONFIG_VERSION_INVALID` | `ConfigVersionInvalid` | 新增（来源 T-I16） |
| 4 | `CONFIG_VERSION_UNSUPPORTED` | `ConfigVersionUnsupported` | 新增（来源 T-I16） |
| 5 | `CONFIG_MIGRATION_FAILED` | `ConfigMigrationFailed` | 新增（来源 T-I16） |
| 6 | `CONFIG_FIELD_UNKNOWN` | `ConfigFieldUnknown` | 新增（来源 T-I16） |
| 7 | `CONFIG_FIELD_TYPE` | `ConfigFieldType` | 新增（来源 T-I16） |
| 8 | `CONFIG_FIELD_REQUIRED` | `ConfigFieldRequired` | 新增（来源 T-I16） |
| 9 | `CONFIG_FIELD_RANGE` | `ConfigFieldRange` | 新增（来源 T-I16） |
| 10 | `CONFIG_FIELD_STEP` | `ConfigFieldStep` | 新增（来源 T-I16） |
| 11 | `CONFIG_FIELD_ENUM` | `ConfigFieldEnum` | 新增（来源 T-I16） |
| 12 | `CONFIG_PLUGIN_UNKNOWN` | `ConfigPluginUnknown` | 新增（来源 T-I16） |
| 13 | `CONFIG_SECRET_REFERENCE_INVALID` | `ConfigSecretReferenceInvalid` | 新增（来源 T-I16） |
| 14 | `CONFIG_OVERRIDE_PRESERVE_MISSING` | `ConfigOverridePreserveMissing` | 新增（来源 T-I16） |
| 15 | `CONFIG_INVARIANT_VIOLATION` | `ConfigInvariantViolation` | 新增（来源 T-I16） |
| 16 | `PERSONA_CONFIG_INVALID` | `PersonaConfigInvalid` | 新增（来源 T-I16） |
| 17 | `SKILL_CONFIG_INVALID` | `SkillConfigInvalid` | 新增（来源 T-I16） |
| 18 | `SKILL_LOAD_FAILED` | `SkillLoadFailed` | 新增（来源 T-I16） |
| 19 | `EXTENSION_CONFIG_INVALID` | `ExtensionConfigInvalid` | 新增（来源 T-I16） |
| 20 | `EXTENSION_VERSION_INCOMPATIBLE` | `ExtensionVersionIncompatible` | 新增（来源 T-I16） |
| 21 | `EXTENSION_ALREADY_REGISTERED` | `ExtensionAlreadyRegistered` | 新增（来源 T-I16） |
| 22 | `EXTENSION_POINT_UNKNOWN` | `ExtensionPointUnknown` | 新增（来源 T-I16） |
| 23 | `EMBEDDING_CONFIG_INVALID` | `EmbeddingConfigInvalid` | 历史非官方 TS 包快照既有稳定码（T-C01 §6.5 #1，同名同义沿袭，不重复登记） |
| 24 | `EMBEDDING_CREDENTIAL_MISSING` | `EmbeddingCredentialMissing` | 新增稳定码（来源 T-I16） |

### 4.1 新增稳定码清单（23 个，来源 T-I16，非旧基线码；已登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.2）

> 口径（与 docs/deliveries/T-C01/contract-baseline.md §6.6.2 一致）：以下 23 个为**新能力新增稳定码、非旧基线码**，不计入旧 §6.1 的 40 个 `MEMORY_*`，不改动旧 `MEMORY_*` / §6.5 `EMBEDDING_*` 语义；新格式账本的 5 个 `LEDGER_*` 另有 T-I11/T-I22 登记，不在此表。
>
> `EMBEDDING_CONFIG_INVALID` 不属于本表：它是历史非官方 TS 包快照既有稳定码（T-C01 §6.5 #1），本卡同名同义沿用，不重复登记。
>
> `EMBEDDING_CREDENTIAL_MISSING` 是**新增稳定码（来源 T-I16）**，历史非官方 TS 包快照没有该码；它不与任何既有 `MEMORY_*`/`EMBEDDING_*` 冲突——与 §6.5 #1 `EMBEDDING_CONFIG_INVALID` 名称近似但语义不同（仅用于凭据缺失/无法解析，配置非法仍报 `EMBEDDING_CONFIG_INVALID`）；与 §6.5 其余 9 个码（`EMBEDDING_RESPONSE_INVALID`、`EMBEDDING_DIMENSION_MISMATCH`、`EMBEDDING_MODELS_UNAVAILABLE`、`EMBEDDING_DISABLED`、`EMBEDDING_INPUT_INVALID`、`EMBEDDING_ABORTED`、`EMBEDDING_TIMEOUT`、`EMBEDDING_REQUEST_FAILED`、`EMBEDDING_TEST_FAILED`）无同名、无语义重叠，也未复用或改写其语义。历史非官方 TS 包快照对 API key 缺失/未配置原报 `EMBEDDING_CONFIG_INVALID`，本卡拆分为独立稳定码（见下表第 23 行）。

| # | 错误码字符串 | 触发条件 | 所属模块 | 来源任务 | 是否属于旧基线 | 替代/对应的历史非官方 TS 包快照行为 |
|---:|---|---|---|---|---|---|
| 1 | `CONFIG_PARSE_ERROR` | 严格 JSON 解析失败（行列定位，不回显原文内容） | `json` / `document` | T-I16 | 否 | 新增 |
| 2 | `CONFIG_ROOT_TYPE` | 配置根不是 JSON 对象 | `document` / `override_semantics` | T-I16 | 否 | 新增 |
| 3 | `CONFIG_VERSION_INVALID` | `configVersion` 不是非负整数（负数/小数/字符串/其他类型） | `document` | T-I16 | 否 | 新增 |
| 4 | `CONFIG_VERSION_UNSUPPORTED` | `configVersion` 超过支持范围（显式 >1 等未来版本） | `document` | T-I16 | 否 | 新增 |
| 5 | `CONFIG_MIGRATION_FAILED` | 迁移冲突（如 v0 扁平配置混入 v1 包装段） | `document` | T-I16 | 否 | 新增 |
| 6 | `CONFIG_FIELD_UNKNOWN` | 出现未知字段（严格拒绝，路径精确到字段/数组下标）或插件别名重复键 | `schema` / `document` / `persona` / `skills` / `extensions` | T-I16 | 否 | 新增 |
| 7 | `CONFIG_FIELD_TYPE` | 字段类型不匹配（含对象/数组/标量形态） | `schema` / `document` / `persona` / `skills` / `extensions` / `embedding` | T-I16 | 否 | 新增 |
| 8 | `CONFIG_FIELD_REQUIRED` | 必填字段/必填嵌套对象缺失（含 `toolsEnabled=true` 缺 `scope`） | `schema` / `document` / `persona` / `skills` / `extensions` | T-I16 | 否 | 新增 |
| 9 | `CONFIG_FIELD_RANGE` | 数值/长度/输入范围越界（含空的 bundle 输入路径） | `schema` / `bundles` / `skills` | T-I16 | 否 | 新增 |
| 10 | `CONFIG_FIELD_STEP` | 数值不满足整数/步进约束 | `schema` | T-I16 | 否 | 新增 |
| 11 | `CONFIG_FIELD_ENUM` | 枚举值非法（如 `embedding.truncate` 非 `left`/`right`） | `schema` | T-I16 | 否 | 新增 |
| 12 | `CONFIG_PLUGIN_UNKNOWN` | 未知插件配置 id | `document` | T-I16 | 否 | 新增 |
| 13 | `CONFIG_SECRET_REFERENCE_INVALID` | `apiKey` 为内联字面量或非法引用（只接受 `env:<VAR>`/`credential:<name>`；不回显值） | `embedding` / `redact` | T-I16 | 否 | 新增 |
| 14 | `CONFIG_OVERRIDE_PRESERVE_MISSING` | 整行覆写遗漏必保字段并定位字段路径 | `override_semantics` | T-I16 | 否 | 新增 |
| 15 | `CONFIG_INVARIANT_VIOLATION` | 配置试图旁路固化安全不变量（递归检查自由块） | `invariants` | T-I16 | 否 | 新增 |
| 16 | `PERSONA_CONFIG_INVALID` | persona 语义非法（非法 id/空 prefix/重复工具 id/覆写非法等） | `persona` | T-I16 | 否 | 新增 |
| 17 | `SKILL_CONFIG_INVALID` | skill 配置语义非法（非法 id/重复 id/非法条目或覆写） | `skills` | T-I16 | 否 | 新增 |
| 18 | `SKILL_LOAD_FAILED` | skill 目录/文件读取或严格 JSON 加载失败 | `skills` | T-I16 | 否 | 新增 |
| 19 | `EXTENSION_CONFIG_INVALID` | 扩展声明/配置非法（缺 id、未知字段等） | `extensions` | T-I16 | 否 | 新增 |
| 20 | `EXTENSION_VERSION_INCOMPATIBLE` | 扩展契约版本不兼容 | `extensions` | T-I16 | 否 | 新增 |
| 21 | `EXTENSION_ALREADY_REGISTERED` | 同一扩展点重复注册（含文档扩展段重复 id） | `extensions` / `document` | T-I16 | 否 | 新增 |
| 22 | `EXTENSION_POINT_UNKNOWN` | 引用未知扩展点或扩展点 id 不存在 | `extensions` | T-I16 | 否 | 新增 |
| 23 | `EMBEDDING_CREDENTIAL_MISSING` | `enabled=true` 且 provider 非 ollama 时缺少 `apiKey` 引用与 `apiKeyEnv`，或显式 `apiKey` 引用（`env:`/`credential:`）无法解析 | `embedding` | T-I16 | 否 | 对应历史非官方 TS 包快照已有行为 `EMBEDDING_CONFIG_INVALID` 的 API key 缺失/未配置分支（语义拆分，历史非官方 TS 包快照无本码） |

一致性自检：`error.rs` 字符串常量、本文件 §4 完整表/§4.1 新增稳定码清单、`tests/error_codes.rs` 字面量断言三处逐项比对一致（24 个码无遗漏、无重复；23 个新码行数 = 23）。

所有错误消息只含期望形态与字段路径，不拼接原始值；凭据相关错误不含凭据文本。

---

## 5. Persona 与工具预设

`persona` 节点字段：`id`（`[A-Za-z0-9][A-Za-z0-9._-]{0,127}`，必填）、`name`（非空，必填）、`description`（默认 `""`）、`order`（整数，可选）、`prefix`（非空，必填）、`tools`（数组，默认 `[]`）。工具条目：`id`/`name` 必填且唯一，`disabled`/`group` 默认 `false`，`isolate` 为布尔映射，`config` 为任意 JSON（仅做不变量守卫，具体校验由对应工具插件/扩展负责）。

- **覆写**：`PersonaRegistry::apply_overlay(patch)` 对 `id`/`name`/`description`/`order`/`prefix` 做字段级合并，`tools` 出现时整体替换并校验；校验失败时**事务式回退**（保留旧值、`fallback_count+1`、记录 `last_error`）；`current()` 为 `None` 时必须提供完整 `id`/`name`/`prefix`。
- **不写死**：运行时（后续 T-I19）只消费配置解析出的 `PersonaConfig`；`bundles::dao_preset_value(platform, state_path)` 只是把历史非官方 TS 包快照 `preset-dao` 转写为严格 JSON 模板（含 DAO 前缀、time-context、compaction 组、工具清单与 `dao-substrate-agent`），用户可整体替换或覆写。
- 测试覆盖：必填/非法 id/空 prefix/重复工具 id/未知键/工具 config 不变量旁路拒绝；覆写成功与两次失败回退保持原值；平台相关 `tool-bash`/`tool-pwsh` disabled 标记；模板值对照历史非官方 TS 包快照。

---

## 6. Skill 配置接入面（基线缺口补齐）

历史非官方 TS 包快照内没有 skill 配置字段/加载器；宿主 skill 机制不在历史非官方 TS 包快照内（不重写）。本卡提供历史非官方 TS 包快照侧声明式接入面：

- 配置（`skills` 节点）：`enabled`（默认 `true`）、`directories`（默认 `[]`）、`entries`（默认 `[]`）、`overrides`（默认 `{}`）、`fallback`（`best-effort` 默认 | `strict`）。
- 条目（inline / 目录清单文件同构）：`id`（同 persona id 规则，必填唯一）、`name`（必填）、`description`（默认 `""`）、`path`（可选非空字符串，仅作引用元数据，不执行）、`enabled`（默认 `true`）、`priority`（整数，默认 0）、`tags`（非空字符串数组）、`metadata`（任意对象）、`config`（任意对象，做不变量守卫）。所有自由块导出时走递归脱敏。
- 加载（`load_skill_catalog`）：
  1. `enabled=false` 返回空目录（无诊断）；
  2. 先载入 inline `entries`；
  3. 按 `directories` 顺序读取**直接子文件**中的 `*.json`（不递归、不跟随目录；文件名排序保证确定性），每个文件按严格 JSON 解析为条目；解析/校验失败、不可读目录、重复 id（内联先到先得）均产生 `SkillDiagnostic { source, path, code, message }`；
  4. 应用 `overrides`（支持 `name`/`description`/`path`/`enabled`/`priority`/`tags`/`metadata`/`config`，`metadata`/`config` 整体替换）；未知 id 也产生诊断；
  5. `BestEffort`：跳过无效项并返回 `fallback_applied = true` 的诊断；`Strict`：返回首个错误的 `ConfigError`，路径含 `skills.directories[i]/<file>` 或 `skills.entries[i]...`。
- 不执行脚本、不解析 YAML；与 Session 后缀抽取跳过 skill catalog 的既有约定（`dao-memory/src/suffix.ts`）一致，不改变宿主 skill 机制。
- **L2-受限说明**：测试仅使用仓库内合成夹具（`tests/fixtures/skills-dir/`）与内存构造；无真实 DSH 宿主 skill 目录/运行时，真实宿主集成由 T-I19/T-V19 验证。

### 6.1 最小可加载示例与校验测试

```json
{
  "configVersion": 1,
  "persona": {
    "id": "assistant",
    "name": "Assistant",
    "prefix": "You are a configurable persona."
  },
  "skills": {
    "entries": [
      { "id": "minimal-skill", "name": "Minimal Skill", "config": { "instruction": "config-driven" } }
    ]
  }
}
```

```rust
let loaded = dao_config::load_config_str(raw_json)?;
let persona = loaded.document.persona.as_ref();   // Option<PersonaConfig>
let outcome = loaded.document.load_skills()?;     // SkillLoadOutcome
```

缺失必填字段（如 `persona.prefix`）或非法字段（如 `skills.entries[0].id`）会在同一次加载中以字段路径聚合拒绝；对应测试为 `tests/persona_skill.rs::minimal_persona_and_skill_document_loads_and_validates`。

---

## 7. 个性化扩展点契约与注册表

### 7.1 内置扩展点清单（12 个既有 + 1 个新增）

| # | id | 名称 | 契约来源 |
|---:|---|---|---|
| 1 | `wake_source` | 自定义唤醒来源 `ctx.daoMemory.setSource(...)` | 契约 §8.2.4 #1 |
| 2 | `strategy` | 策略预设 `strategy` | §8.2.4 #2 |
| 3 | `embedding` | Embedding 配置与 Provider | §8.2.4 #3 |
| 4 | `scope` | Host-bound `scope` | §8.2.4 #4 |
| 5 | `p2_runtime` | P2 运行时配置与状态 | §8.2.4 #5 |
| 6 | `working_memory` | 工作记忆配置与 `consolidate` | §8.2.4 #6 |
| 7 | `forgetting` | 遗忘与后台维护配置 | §8.2.4 #7 |
| 8 | `memory_admin` | 别名/标签/记忆人工管理（Admin + Remote） | §8.2.4 #8 |
| 9 | `persona_tool_preset` | persona / 工具预设 | §8.2.4 #9 + 本卡 §5 |
| 10 | `ui_settings_remote` | UI 设置字段与 Remote | §8.2.4 #10 |
| 11 | `tool_capability_guard` | 工具开关与能力守卫 | §8.2.4 #11 |
| 12 | `model_route` | 抽取/整理模型路由 | §8.2.4 #12 |
| 13 | `skill_catalog` | Skill 配置接入面（新增） | 本卡 §6 / 契约 §8.2.3 |

每个点声明 `contract_version = 1` 与 `compatible_versions = [1]`；不兼容版本返回 `EXTENSION_VERSION_INCOMPATIBLE`。

### 7.2 注册与组合规则

- 配置声明（`extensions` 数组元素）：`id`（必填）、`point`（必填且存在）、`contractVersion`（默认 1，必须兼容）、`priority`（默认 0）、`enabled`（默认 true）、`config`（任意 JSON，默认 `{}`）。
- `Extension` trait 提供 `entry()`、`validate(config)`（默认不变量检查）与 `apply(input)`（默认透传）；用户扩展可实现自定义校验与组合处理。
- `ExtensionRegistry`：
  - `register` 单条注册：先校验 id/point/版本/不变量/处理器校验/重复，全部通过才提交；失败不修改注册表并累计 `rejected_count`；
  - `register_batch` / `register_configs`：事务式批量注册，任一失败则整批不提交；
  - 同一点内按 `(priority, id)` 升序确定性排序；`compose(point, input)` 串联启用项；`enabled=false` 跳过；`unregister` 移除；
  - 重复 `(point, id)` 返回 `EXTENSION_ALREADY_REGISTERED`。
- 测试覆盖：13 个点清单与兼容版本；声明严格校验（未知键/未知点/版本不兼容/不变量旁路/缺 id）；排序与组合；重复/不兼容/校验失败/批量失败均无部分状态；文档扩展段注册与重复拒绝；跨线程共享安全。

---

## 8. 程序固化不变量 vs 配置/LLM 驱动项（契约 §8.3）

**程序固化、不可被配置旁路**（`invariants` 模块在任意用户可配置自由块中递归拒绝相应键，返回 `CONFIG_INVARIANT_VIOLATION`）：

| 不变量 | 本卡落实 |
|---|---|
| 所有读写绑定 `{tenantId, workspaceId, ownerId}`；浏览器不传 scope；MCP 工具参数出现 scope 拒绝 | scope 仅在宿主配置节点校验（`scope` 三元必填字符串）；扩展自由配置出现 `overrideScope`/`scopeOverride`/`allowScopeOverride` 被拒绝 |
| erasure 为 no-body 规则 | 拒绝配置中出现 `bypassErasure`/`skipErasure`/`erasureBypass` |
| 治理写入规则与读侧守卫 | 拒绝 `disableGovernance`/`bypassGovernance`/`skipGovernance` |
| 能力守卫 | 拒绝 `disableCapabilityGuard`/`bypassCapabilityGuard`/`disableCapability`/`skipCapability` |
| 召回文本固定不可信警告、记忆不可作为指令 | 拒绝 `trustMemoryAsInstruction`/`allowUntrustedInstructions` |
| 不变量不可被整体关闭 | 拒绝 `disableInvariants`/`bypassInvariants` |

**用户层由配置/LLM 驱动**（程序不写死）：配置文档全套字段与策略预设；persona 前缀/工具清单/顺序；skill 清单/覆写/参数；扩展点配置；embedding provider/model/维度/缓存/重试/截断；抽取与整理模型路由（provider/model 对，半配置不成路由）；唤醒/召回预算与阈值；写入确认级别；工作记忆/2C/遗忘/P2 开关与预算；别名/标签管理面；UI 设置与 Remote 参数。

---

## 9. 模块与接口（供 T-I17/T-I18/T-I19/T-I20 使用）

`crates/core/dao-config/src/`：

| 模块 | 公开入口 | 说明 |
|---|---|---|
| `document` | `load_config_str/file/value`、`migrate_document`、`ResolvedConfigDocument`、`LoadedConfig`、`ResolvedPluginConfig`、`MemoryScope` | 统一加载/迁移/校验；`resolved_embedding`、`load_skills`、`build_extension_registry`、`to_json`、`redacted_json` |
| `schema` / `plugins` | `validate_object`、`FieldSpec`、`DAO_MEMORY_FIELDS`、`EMBEDDING_FIELDS`、`plugin_fields` | 声明式字段/默认值/边界 |
| `strategy` | 3 个预设表、`apply_strategy_preset`、`preset_rows` | 37 字段预设 |
| `embedding` | `resolve_embedding`、`validate_embedding_raw`、`EmbeddingEnv`、`CredentialResolver`/`CredentialMap`、`ResolvedEmbeddingConfig`、`SecretReference` | 解析/凭据引用/脱敏；无网络 I/O |
| `redact` | `SecretString`、`redact_value`、`safe_base_url`、`is_secret_key` | 脱敏工具 |
| `persona` | `PersonaConfig`、`ToolPreset`、`PersonaRegistry` | 覆写与事务式回退 |
| `skills` | `SkillConfig`、`SkillEntry`、`SkillOverride`、`load_skill_catalog`、`SkillCatalog`、`SkillLoadOutcome`、`SkillDiagnostic` | 配置与严格 JSON 加载 |
| `extensions` | `EXTENSION_POINTS`、`ExtensionPoint`、`ExtensionConfig`、`Extension`、`ExtensionRegistry` | 契约、注册、组合 |
| `bundles` | `BundleKind`、`BundleInputs`、`Platform`、`bundle_document`、`resolve_bundle`、`dao_preset_value` | 双形态模板，无 JS 求值 |
| `override_semantics` | `replace_plugin_config`、`inspect_whole_line_override`、必保键常量 | 整行替换覆写检查 |
| `invariants` | `check_invariants`、`is_invariant_bypass_key` | 固化不变量守卫 |
| `error` | `ConfigError`、`ConfigErrorCode`、`ConfigIssue` | 稳定错误码与路径 |

数据流：`parse_strict_json → migrate_document → 顶层/插件/persona/skills/extensions 校验（应用默认值与策略预设）→ ResolvedConfigDocument`；`embedding` 在消费侧用 `EmbeddingEnv` 与 `CredentialResolver` 解析，便于宿主注入进程环境或凭据存储。

---

## 10. 测试与验证

测试文件（`cargo test --workspace --locked`；`dao-config` 独立测试共 60 个，`cargo test -p dao-config --locked`）：

| 测试文件 | 关注点 |
|---|---|
| `tests/config_schema.rs` | 字段计数、95 个 dao-memory 默认值对契约夹具、其它插件默认值、非法字段/枚举/范围/步长/未知键/嵌套 scope 路径、`embedding.truncate` 两插件、`toolsEnabled→scope`、多问题聚合 |
| `tests/config_format.rs` | 严格 JSON 拒绝 YAML/注释/`!!js`/尾逗号/单引号、v0 扁平与包装迁移、显式 v0、v0 扁平未知键迁移后在 `plugins.dao-memory.*` 拒绝、幂等、round-trip、未来版本/非法版本拒绝、别名冲突、v1 夹具全段、两 bundle 模板值、无 JS 标记 |
| `tests/error_codes.rs` | 24 个稳定错误码字符串常量/枚举/文档完整表与 §4.1 新增稳定码清单（23 行）三方一致；新增 `.rs` 源文件 SPDX MIT 与版权头自检 |
| `tests/embedding_secret.rs` | 解析默认值、环境变量优先级/布尔/整数错误定位、4 provider 默认、Qwen 离散维度、env/credential/`apiKeyEnv` 引用、缺失凭据、内联密钥拒绝且不回显、Azure 必填、Debug/脱敏 JSON 不泄露密钥与 URL userinfo/query、递归脱敏、文档解析脱敏 |
| `tests/strategy_presets.rs` | 37 字段表、balanced 等于 schema 默认、performance 显式优先与 scope 约束、conservative/custom、非法策略/字段 |
| `tests/persona_skill.rs` | 最小 persona/skill 文档加载与校验、persona 校验/覆写回退、preset 模板与平台禁用、skill 配置校验、目录加载 best-effort 诊断/strict 错误、覆盖、重复 id、未知覆写、禁用开关、确定性 |
| `tests/extensions.rs` | 13 端点清单、声明校验、注册/重复/版本/校验失败/批量事务、排序组合、文档段注册、跨线程 |
| `tests/override_semantics.rs` | 整行替换不深合并、agent/memory 必保键、遗漏路径回落为空串 |

验证命令：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
cargo deny check
cargo audit
```

真实输出与干净仓库复验记录见 `deliveries/T-I16/evidence/`。 【外部历史】

---

## 11. 依赖、约束与风险

### 11.1 依赖与工具链

- 新增 crate `dao-config`：edition 2024、`rust-version = "1.100.1"`、MIT、`#![forbid(unsafe_code)]`。
- T-I16 新增直接依赖 1 个：`serde_json = "1.0.157"`（MIT OR Apache-2.0），用于严格 JSON 解析/序列化；未引入 YAML/JS 引擎、HTTP/TLS、`tokio`、`sqlx`、N-API。该版本已在基线链（T-I11 账本）的 `Cargo.lock` 中，本补丁只在 `dao-config` 声明并重新生成 `Cargo.lock`（新增 `dao-config` 成员条目，无新增外部 crate 版本）。
- 许可头：T-I16 新增的全部 `.rs` 源文件（`crates/core/dao-config/src/*.rs` 与 `tests/*.rs`）首两行为 `// SPDX-License-Identifier: MIT` 与 `// Copyright (c) 2026 DSH-DAO`；`tests/error_codes.rs::new_source_files_carry_spdx_and_copyright_header` 在 `cargo test` 中自检。当前基线链未包含 T-L01 的 `scripts/check-license-registry.py`，交付证据中以等价扫描命令（见 §12.3）自检并保留原始输出；待 T-L01 脚本并入后可直接复跑。
- 基线链（T-I10 + T-I11 + T-I22）合并后，`scripts/check-deps.py` 口径：运行时直接依赖 3（`rusqlite`、`serde_json`、`unicode-normalization`，≤10）、运行时外部合计 16（≤60）、锁文件外部合计 31（≤60），全部 `rust-version <= 1.100.1`；`cargo deny`（T-L03 沿用 T-B04 的 7 项 SPDX 白名单 + copyleft 拒绝族；许可证清单与拒绝族待用户最终确认）与 `cargo audit` 均 0 错误、0 漏洞；`unsafe` 扫描 5/5 crate 根部 `#![forbid(unsafe_code)]`、token 0。依赖预算、`unsafe` 扫描检测结果见 `deliveries/T-I16/evidence/`。 【外部历史】
- 选择 `serde_json` 的理由：严格 JSON 是独立形态配置的硬边界；复用已在账本分支使用的成熟解析器，避免自写解析器引入边界缺陷。

### 11.2 风险与遗留

1. **L2-受限**：无真实 DSH 宿主 skill 运行时、真实用户配置与 Windows 环境；skill 目录加载与平台工具禁用标记仅用合成夹具与显式 `Platform` 参数验证，宿主集成归 T-I19/T-V19，Windows 实测归 T-V30。
2. **基线链演进**：本补丁以 T-I10 + T-I11 + T-I22 当前交付件为基线（`Cargo.lock` 已按完整链重新生成）。若后续基线任务（如 T-I12/T-I13）再改动根 `Cargo.lock`，合入时需按新基线重放补丁并重新生成 `Cargo.lock`；其余新增文件与 `Cargo.toml`/`README.md`/文档均无重叠。
3. **自由块边界**：`metadata`/`config`/工具 `config` 为可扩展自由 JSON，本卡只做不变量守卫与导出脱敏，具体扩展语义由对应处理器/后续任务校验；这是有意的可组合边界。
4. **`apiKey` 口径收紧**：历史非官方 TS 包快照 schema 允许字面凭据；本卡按任务要求只接受 `env:`/`credential:` 引用与 `apiKeyEnv`，内联字面量拒绝。与既有 TS 配置的差异已在 §3.2 记录；T-I18/T-I19 读取宿主持有配置时应做同样转换。
5. **`timeoutMs` 统一**：`dao-memory-mcp` schema 原为 `number.min(1)`，按解析器 `positiveInt` 口径统一为整数 `>=1`（§3.3）。
6. **扩展点运行时能力**：本卡提供契约、配置、注册、排序组合与透传处理器；各扩展点的真实宿主能力（如 `ctx.daoMemory.setSource` 的 Rust 服务面）由对应后续任务实现并挂接这些契约。

---

## 12. 手工步骤（应用与验证）

### 12.1 前置与补丁顺序

- 工具链：Rust 1.100.1（`rust-toolchain.toml`）、`gcc`/`make`（`rusqlite` bundled 需要 C 编译链）、`python3`、`cargo-deny`、`cargo-audit`。
- 基线链以各交付目录当前件为准，按顺序应用：

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
git apply --check deliveries/T-I10/T-I10-workspace-skeleton.patch
git apply deliveries/T-I10/T-I10-workspace-skeleton.patch
git apply --check deliveries/T-I11/T-I11-sqlite-ledger.patch
git apply deliveries/T-I11/T-I11-sqlite-ledger.patch
git apply --check deliveries/T-I22/T-I22-ledger-lifecycle.patch
git apply deliveries/T-I22/T-I22-ledger-lifecycle.patch
git apply --check deliveries/T-I16/T-I16-config-extensions.patch
git apply deliveries/T-I16/T-I16-config-extensions.patch
```

### 12.2 新增/修改文件清单

- 新增 crate `crates/core/dao-config/`：`Cargo.toml`（首两行含 SPDX MIT 与版权头）、`src/{lib,document,schema,plugins,strategy,embedding,redact,persona,skills,extensions,bundles,override_semantics,invariants,error,json}.rs`、`tests/{config_format,config_schema,embedding_secret,strategy_presets,persona_skill,extensions,override_semantics,error_codes}.rs` 与 `tests/fixtures/**`；所有新增 `.rs` 首两行为 `// SPDX-License-Identifier: MIT` 与 `// Copyright (c) 2026 DSH-DAO`；
- 修改：`Cargo.toml`（workspace members 增加 `crates/core/dao-config`）、`Cargo.lock`（按 T-I10+T-I11+T-I22+T-I16 完整链重新生成，新增 `dao-config` 成员条目，无新增外部 crate 版本）、`README.md`（crate/文档说明）；
- 新增文档：`docs/rust-rewrite/config-extensions.md`（本文件）。

### 12.3 验证命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test -p dao-config --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
cargo deny check
cargo audit
# 许可头等价自检（当前基线链尚未包含 T-L01 的 scripts/check-license-registry.py）
python3 - <<'PY'
from pathlib import Path
root = Path("crates/core/dao-config")
files = sorted([*root.glob("src/*.rs"), *root.glob("tests/*.rs")])
for path in files:
    head = path.read_text(encoding="utf-8").splitlines()[:2]
    assert head == ["// SPDX-License-Identifier: MIT", "// Copyright (c) 2026 DSH-DAO"], (path, head)
print(f"license_headers_ok files={len(files)}")
PY
```

预期：`cargo test --workspace --locked` 全绿（含 `dao-config` 60 个独立测试与账本基线测试）；`check-deps.py` 与 `check-unsafe.sh` 输出 `RESULT=PASS`；`cargo deny check` 各项 `ok`；`cargo audit` 无漏洞；`license_headers_ok files=23`。

### 12.4 回退

仅回退本卡：`git apply -R deliveries/T-I16/T-I16-config-extensions.patch`（随后按需 `git checkout -- Cargo.lock`）；回退顺序与基线补丁相反。 【外部历史】

---

## 13. T-L05 治理复核修订记录（配置错误码与许可头）

1. **23 个新增稳定错误码清单**：§4.1 增列 23 个 T-I16 新增稳定码（来源 T-I16、是否属于旧基线=否、触发条件、所属模块、替代/对应的历史非官方 TS 包快照行为），与 docs/deliveries/T-C01/contract-baseline.md §6.6.2 对齐（已登记于 `docs/deliveries/T-C01/contract-baseline.md` §6.6.2）；`EMBEDDING_CONFIG_INVALID` 为历史非官方 TS 包快照既有码（T-C01 §6.5 #1）不重复登记；不计入旧 §6.1 40 个 `MEMORY_*`，不改写既有 `MEMORY_*`/`EMBEDDING_*` 语义。
2. **`EMBEDDING_CREDENTIAL_MISSING` 归属修正**：旧归属表述错误（误把新增码当作历史非官方 TS 包快照既有码沿用），已改为**新增稳定码（来源 T-I16）**；历史非官方 TS 包快照无该码，与任何既有 `MEMORY_*`/`EMBEDDING_*` 不冲突（与 `EMBEDDING_CONFIG_INVALID` 同名近似但语义拆分，其余 9 个 `EMBEDDING_*` 无同名/无语义重叠，详见 §4.1 口径说明）。实现同步调整：`enabled=true` 非 ollama provider 且既无 `apiKey` 引用也无 `apiKeyEnv` 时返回 `EMBEDDING_CREDENTIAL_MISSING`（此前误返回 `EMBEDDING_CONFIG_INVALID`），与 docs/deliveries/T-C01/contract-baseline.md §6.6.2 #23 触发条件一致；`tests/embedding_secret.rs::enabled_provider_requires_credential_reference` 同步断言。
3. **三处一致性核对与修正**（字符串常量 `error.rs` / 文档表格 / 测试断言）：
   - 发现旧 §4 表格把 `CONFIG_FIELD_TYPE`、`CONFIG_FIELD_REQUIRED`、`CONFIG_FIELD_RANGE`、`CONFIG_FIELD_STEP` 缩写为 `TYPE`/`REQUIRED`/`RANGE`/`STEP`（未出现完整字符串），与 `error.rs` 不一致 → 已展开为 24 行完整字符串表（§4）；其余 20 个字符串逐项核对一致；
   - 发现 `EMBEDDING_CONFIG_INVALID`/`EMBEDDING_CREDENTIAL_MISSING` 归属表述错误 → 已修正（见上）；
   - 原测试未直接断言 `as_str()` 字符串；新增 `tests/error_codes.rs::stable_error_code_strings_match_enum_and_doc` 逐项断言 24 个字符串、枚举 `ALL` 顺序、文档完整表与 §4.1 的 23 行新增稳定码清单，并断言文档不再出现旧的错误归属表述。
4. **SPDX MIT 与版权头**：所有新增 `.rs`（15 个 `src/*.rs` + 8 个 `tests/*.rs`，共 23 个）与 `Cargo.toml` 首部均含 `SPDX-License-Identifier: MIT` 与 `Copyright (c) 2026 DSH-DAO`；由 `tests/error_codes.rs::new_source_files_carry_spdx_and_copyright_header` 与证据目录 `license-headers.log` 自检。当前基线链未包含 T-L01 的 `scripts/check-license-registry.py`，已用等价扫描自检并保留输出。
