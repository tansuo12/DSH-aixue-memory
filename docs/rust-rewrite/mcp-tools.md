# T-I25 MCP 服务（stdio / 固定 scope / 共享 tooling / 现代协议 2026-07-28）

> **边界更新（2026-12-21）**：MCP stdio 服务现已实现现代协议 `2026-07-28`
> （`server/discover`、请求 `_meta` 信封、`resultType`、缓存字段）并保留 legacy
> `initialize` 协商；工具面由共享注册表投影为完整 12 工具（P2 可通过配置关闭）。
> DSH 主路径仍是 N-API 原生插件，MCP 作为独立/兼容形态保留。此前“MCP 只有六工具、
> 协议最高 `2025-06-18`”的描述仅代表 T-I25 历史交付时点。

| 项 | 值 |
|---|---|
| 任务卡 | T-I25 MCP 工具服务（责任角色：`dsh-backend`）；后续扩展：现代协议 + 12 工具投影 |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24 → T-I25 → N-API 对齐；当前发布链见 `license-provenance.md` 基线起点 |
| 变更范围 | `crates/core/dao-memory/src/mcp/{mod,config,cold,protocol,server}.rs`、`src/bin/dao-mcp.rs`、`src/assembly.rs`、`crates/core/dao-config/src/plugins.rs`、MCP 测试与配置 schema 测试、本说明 |
| 边界 | 不新增外部 crate/feature；不改变共享工具处理器行为；不接入真实 DSH 宿主 launcher（由 T-I18 装配） |

## 1. 目标与范围

Rust 侧 MCP stdio 服务：固定单 scope，向 MCP 客户端暴露共享 `MemoryToolRegistry` 的完整
12 工具（7 个核心/轨迹工具 + 5 个 P2 展开工具），并同时支持现代协议 `2026-07-28` 与
legacy `2025-06-18`/`2025-03-26`/`2024-11-05`。工具列表与调用复用 T-I24 `MemoryToolRegistry`
与共享 `ToolSpec`/处理器接缝，不另立工具定义。

明确不做：不为工具声明 `outputSchema`（结果为 text content）；不接真实 DSH
宿主/launcher 生命周期（由 T-I18 装配）；不新增 embedding 客户端接线（由装配层负责）；
不复制旧 TS `callsOf` 丢参缺陷（校验通过后全量透传声明参数，见 §5）。

## 2. 模块与职责

| 文件 | 职责 |
|---|---|
| `src/mcp/config.rs` | `McpScope`（`DSH_MEMORY_TENANT/WORKSPACE/OWNER`，默认 `local/workspace/host`）；`McpConfig`（`hotLimit=128`、`maxExpandedBytes=8192`、`vectorIndexPath`、`queryInstruction`、`p2Enabled=true`、`p2ExpansionTools=true`）；bundle 组合常量、冷/向量路径（`$DSH_HOME/storages/...`）；从 T-I16 `ResolvedPluginConfig`/`ResolvedConfigDocument` 读取 `dao-memory-mcp`；`build_registry` 映射到 `MemoryCoreConfig`（`toolsEnabled=true`、`maxEvidenceHits=0`、P2 开关透传） |
| `src/mcp/cold.rs` | `MemoryOnlyColdIndex`：冷索引请求强制 `docTypes=['memory']` 并再次过滤 `docType == memory` 命中；未挂载冷索引时返回空结果 |
| `src/mcp/protocol.rs` | JSON-RPC 2.0 常量/信封、现代 `_meta` 信封校验与 era 分类、legacy `initialize` 版本协商、12 工具名单、现代结果包装（`resultType`/`serverInfo`/缓存字段）、参数校验（未声明参数含 `scope`、缺失必填、类型错误）与全量参数透传 |
| `src/mcp/server.rs` | `MemoryMcpServer` 状态机：`Undecided`/`Legacy`/`Modern` 协议 era、`server/discover`、legacy 握手、`tools/list`、`tools/call`、通知/未知方法/畸形帧错误、有界换行帧读取（默认 1 MiB）、stdout 仅协议帧、stderr 诊断、EOF 退出 |
| `src/bin/dao-mcp.rs` | 可执行入口：从配置/环境读取路径，装配账本/冷索引并运行 stdio 服务；启动失败只写 stderr 并退出 1 |
| `src/assembly.rs` | MCP profile 将 `dao-memory-mcp` 的 `p2Enabled`/`p2ExpansionTools` 映射到共享运行时配置（默认 true，暴露 12 工具） |
| `crates/core/dao-config/src/plugins.rs` | `dao-memory-mcp` schema 扩展为 6 标量（新增 `p2Enabled`、`p2ExpansionTools`，默认 true）+ `scope` 必填 + `embedding` 可选 |

## 3. 协议与生命周期

- 传输：MCP stdio 换行分隔 JSON-RPC 2.0；stdout 只写协议帧，日志/诊断只写 stderr，诊断不包含请求正文或凭据。
- 协议 era 按**连接**协商，状态为 `Undecided` / `Legacy` / `Modern`：

### 3.1 现代协议（`2026-07-28`）

- 现代连接的请求必须在 `params._meta` 携带信封：
  - 必填：`io.modelcontextprotocol/protocolVersion`（值为 `2026-07-28`）、
    `io.modelcontextprotocol/clientCapabilities`（对象）；
  - 可选：`io.modelcontextprotocol/clientInfo`（`{name, version}`）、
    `io.modelcontextprotocol/logLevel`。
- 无 `_meta` 或 `_meta` 未声明 `protocolVersion` 视为 legacy 无声明请求；声明了
  `protocolVersion` 但缺必填键/类型错误返回 `-32602` 且不固定 era；声明合法但版本不受支持
  返回 `-32022`，`data={supported:["2026-07-28"], requested:<请求版本>}` 且不固定 era。
- 首个合法现代信封请求将连接固定为 `Modern`（`initialize` 不是必需的）；被固定为 `Modern`
  的连接再发 legacy `initialize` 返回 `-32022`。现代连接收到缺信封的请求返回 `-32602`。
- 支持的方法：
  - `server/discover`：返回 `supportedVersions:["2026-07-28"]`、
    `capabilities:{"tools":{"listChanged":false}}`、固定 instructions、
    `resultType:"complete"`、`_meta["io.modelcontextprotocol/serverInfo"]` 与缓存字段
    `ttlMs:0`、`cacheScope:"private"`；
  - `ping`：空结果并附加现代结果封装（无缓存字段）；
  - `tools/list`：返回共享注册表暴露工具，附现代结果封装与缓存字段；
  - `tools/call`：调用共享处理器，附现代结果封装（无缓存字段）。
- 现代结果统一包含 `resultType:"complete"` 与
  `_meta["io.modelcontextprotocol/serverInfo"]={name:"dsh_dao_memory",version}`；仅
  `server/discover`/`tools/list` 附带 `ttlMs`/`cacheScope`。
- 现代通知（无 `id`）缺信封或信封非法时按规范丢弃且不回复。

### 3.2 Legacy 协议（`2025-06-18` / `2025-03-26` / `2024-11-05`）

- `initialize` 协商：客户端请求受支持版本时原样回显；未知版本返回最新受支持版本
  `2025-06-18`（MCP 协商规则）。
- 握手状态机：**只有成功的 `initialize`（参数合法并返回协商结果，包含未知版本回退到最新受支持版本）才置为已初始化**；`notifications/initialized` 本身不改变状态。
  - `notifications/initialized` 在 `initialize` 之前收到：返回 JSON-RPC 错误 `-32002 Server not initialized`（`id=null`）且状态保持未初始化；`initialize` 之后收到则无响应。
  - 握手前除 `ping` 与 `initialize` 外请求（含 `tools/list`、`tools/call`）返回 `-32002 Server not initialized`。
  - `initialize` 失败（缺 `protocolVersion`、参数非对象或类型错误）：返回 `-32602` 且状态保持未初始化，之后可再次发起合法 `initialize` 成功；失败后发送 `notifications/initialized` 仍返回 `-32002`。
  - 已初始化后重复 `initialize`：返回 `-32600 Invalid Request`（message `Server already initialized`），状态与已协商版本不变；后续合法请求继续可用。
  - 以无 `id` 通知形式发送的 `initialize`：无响应且不改变状态，不构成握手；握手必须使用带 `id` 的请求。
  - 流程示例：通知→`-32002`→`initialize` 成功→通知（无响应）→`tools/list`/`tools/call` 成功。
- 同一连接一旦完成 legacy 握手即固定为 `Legacy`；后续携带合法现代信封的请求仍按 legacy
  路径处理（例如 `server/discover` 返回 `-32601 Method not found`），不会中途切换 era。

### 3.3 错误码、上界与生命周期

- 错误码：`-32700` Parse error（畸形 JSON/非法 UTF-8）、`-32600` Invalid Request（非对象/缺 `jsonrpc`/非法 id/超大帧 `Request too large`）、`-32601` Method not found、`-32602` Invalid params（`tools/call` 参数结构错误、现代信封非法等）、`-32002 Server not initialized`、`-32022 Unsupported protocol version`（现代版本不匹配）。全部为 JSON-RPC 协议码，**不新增项目稳定错误码**。
- 请求大小上界：`McpServerOptions.max_request_bytes` 默认 1,048,576 字节；超限帧被有界丢弃至换行并返回 JSON-RPC 错误，连接继续可用；没有无界读取。
- 生命周期：stdin EOF（含末行无换行）正常结束并 flush；`BrokenPipe` 视为客户端关闭；可执行体启动失败写 stderr `dsh: MCP startup failed: ...` 并退出码 1。凭据、请求正文与配置的绝对私有路径不进日志/错误：`DAO_MEMORY_LEDGER_PATH` 无法打开时只输出固定文案 `configured ledger path is not an openable database file`，不回显路径。

## 4. 工具投影与门控

- `tools/list` 直接取 `MemoryToolRegistry::exposed_tool_specs()`（名称/schema/描述与 T-I24 同源，不声明 `outputSchema`），顺序固定：
  `dao_memory_search`、`dao_memory_get`、`dao_memory_object`、`dao_memory_facets`、
  `dao_memory_remember`、`dao_memory_forget`、`dao_memory_trace`、
  `expand_summary`、`expand_evidence`、`expand_evidence_segment`、`expand_trajectory`、
  `expand_related`。
- 默认配置（`p2Enabled=true`、`p2ExpansionTools=true`）暴露 12 工具；`p2Enabled=false`
  或 `p2ExpansionTools=false` 时暴露 7 个核心/轨迹工具，P2 调用返回既有
  `MEMORY_DISABLED` 错误文本。
- 参数校验在调用共享处理器前完成，失败返回 `isError: true` 固定文本：`unknown argument(s): ...`、`invalid arguments: missing required property "<name>"`、`invalid arguments: "<name>" must be a <type>`。
- 未知工具返回 `isError: true` 文本 `unknown tool "<name>"`；处理器返回的 `MemoryError` 以其 Display 文本作为 `isError: true` 结果。
- scope 由启动配置固定并传给共享处理器；工具参数出现 `scope` 在 handler 前拒绝，不触存储。
- 冷索引只查 memory 文档并过滤 Session 命中；未挂载冷插件时仅热结果；冷禁用/失败与 T-I24 固定文本一致。
- `toolsEnabled=false` 时 MCP 调用经注册表返回 `isError` 的 `MEMORY_DISABLED`；`p2Enabled=true`
  且 `toolsEnabled=false` 的 MCP 配置在装配期显式拒绝
  `MEMORY_INPUT_INVALID (dependency_unavailable): p2Enabled requires toolsEnabled`。
- 能力守卫：MCP 连接无 Session（`ToolSession::default()`），按 T-I24 规则放行；带 Session 的 `capabilityMode: enforced` 拒绝行为未改。

## 5. 与历史非官方 TS 包快照的已知差异

| 主题 | 历史非官方 TS 包快照 | Rust 实现 | 说明 |
|---|---|---|---|
| 工具声明 | `mcpToolOf` 输出 `name/description/inputSchema` | 复用 `ToolSpec` 投影，同样不声明 `outputSchema` | 工具结果为 text content；MCP SDK 要求 `outputSchema` 为 object，旧的 string 声明会导致 `tools/list` 被客户端判定非法 |
| 参数投影 | `callsOf` 仅转发部分声明参数（§10.1），schema 中声明的 `facetPrefix`/`space`/`lang`/labels 等被丢弃 | **已修复（2026-12-21）**：校验通过后原样转发所有声明参数，共享处理器实际收到过滤条件与标签；`scope` 等未声明键仍在 handler 前拒绝 | 与 Node 原生工具（N-API 主路径）行为一致；旧 Node MCP 的 `callsOf` 丢参缺陷不再复制到 Rust 侧 |
| 工具面 | 旧 Rust MCP 仅 6 工具 | 共享注册表 12 工具（P2 可配置关闭为 7） | `dao-memory-mcp` 新增 `p2Enabled`/`p2ExpansionTools`，默认 true |
| 协议 | 旧 Rust MCP 最高 `2025-06-18` | 支持现代 `2026-07-28` + legacy 版本协商 | DSH `@modelcontextprotocol/client 2.2.0` `versionNegotiation: auto` 实测协商到现代协议 |
| 生命周期 | Cordis `appReady/appExit` + SDK transport | 内置 stdio 循环与可执行入口；不接 launcher | launcher 装配归 T-I18 |
| 冷索引后端 | Cordis `ctx.get('daoMemoryCold')` | `MemoryOnlyColdIndex` 接缝 + `ColdService` 适配 | 真实冷服务接线归 T-I18 |
| 数值类型 | JS `Number.isInteger` | `serde_json` 整数（`as_i64`/`as_u64` 可表示范围） | 常规整数一致；`1.0` 等 JS 特例未接受 |
| 对象键序 | JS 插入序 | `serde_json::Map` 字典序（未启 `preserve_order`） | 多未声明参数错误文本按字典序 |

## 6. 配置面

`plugins.dao-memory-mcp` 在 `config-extensions.md` 的 schema 中有 6 个标量 + `scope` 必填 +
`embedding` 可选：

| 字段 | 默认 | 说明 |
|---|---|---|
| `hotLimit` | `128` | 热检索上限，整数 `>= 1` |
| `maxExpandedBytes` | `8192` | 展开字节上限，整数 `>= 1` |
| `vectorIndexPath` | `""` | 向量索引路径（装配层解析） |
| `queryInstruction` | `""` | 查询指令文本 |
| `p2Enabled` | `true` | 启用共享 P2 运行时与 P2 工具；设为 `false` 时只暴露 7 工具 |
| `p2ExpansionTools` | `true` | 在 P2 启用时暴露 5 个 `expand_*` 工具；设为 `false` 时只暴露 7 工具 |
| `scope` | 必填 | `{tenantId, workspaceId, ownerId}` 三元字符串 |
| `embedding` | 可选 | 17 子字段（含 `truncate`） |

## 7. 测试与手工步骤

MCP 测试：`tests/mcp_config.rs`、`tests/mcp_protocol.rs`、`tests/mcp_tools.rs`、`tests/mcp_e2e.rs`，
覆盖注册表同源一致、12 工具调用/拒绝/未知/参数全量透传、`p2Enabled`/`p2ExpansionTools`
门控、现代 `server/discover` 与 `_meta` 信封校验、版本固定/不支持版本 `-32022`、legacy 与
modern 按连接协商、现代结果 `resultType`/`serverInfo`/缓存字段、初始化状态机与版本边界、
畸形/非法 UTF-8/超大帧、stdout 纯净、EOF/CRLF、流水线与多线程并发、可执行体黑盒、账本路径
错误脱敏、冷检索 memory-only、能力/门控一致性、bundle 默认与路径映射。

```bash
export PATH="$HOME/.cargo/bin:$PATH"   # Windows 可用 $HOME/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin
cargo check -p dao-memory -p dao-config --all-targets --locked
cargo test  -p dao-memory --test mcp_protocol --test mcp_tools --test mcp_config --test mcp_e2e --locked
cargo test  -p dao-config --test config_schema --locked
```

手工验证现代协议（`server/discover` 无需 `initialize`；stdout 仅协议帧；账本路径可用
`--config/--ledger/--cold/--vector-index/--alias-vector-index` 或环境变量指定）：

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"name":"smoke","version":"1"}}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | cargo run -p dao-memory --bin dao-mcp --locked -- --config /path/to/config.json --ledger /path/to/ledger.sqlite --cold /path/to/cold.sqlite --vector-index /path/to/vectors.json --alias-vector-index /path/to/alias-vectors.json
```

Legacy 手工验证：

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"dao_memory_search","arguments":{"query":"desk"}}}' \
  | cargo run -p dao-memory --bin dao-mcp --locked -- --config /path/to/config.json --ledger /path/to/ledger.sqlite --cold /path/to/cold.sqlite --vector-index /path/to/vectors.json --alias-vector-index /path/to/alias-vectors.json
```

Windows x64 已本机实测（Rust 1.100.1 / MSVC / Node 24.22.3）：目标 MCP 测试套件通过；使用真实
`@modelcontextprotocol/client 2.2.0`（`versionNegotiation: { mode: 'auto' }`）连接 `dao-mcp`
二进制，`server/discover` 协商为 `modern / 2026-07-28`，`tools/list` 返回 12 工具，
`tools/call` 正常；默认 legacy 连接协商为 `2025-06-18` 并同样返回 12 工具。真实 DSH 宿主
主路径仍为 N-API 原生插件（见 `napi-integration.md`），MCP 作为独立/兼容形态保留。