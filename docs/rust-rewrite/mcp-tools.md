# T-I25 MCP 六工具服务（stdio / 固定 scope / 共享 tooling）

| 项 | 值 |
|---|---|
| 任务卡 | T-I25 6 个 MCP 工具（责任角色：`dsh-backend`） |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24（本行为 T-I25 补丁应用基线，止于 T-I24）；当前 8 成员发布链见 `license-provenance.md` 基线起点 |
| 唯一主交付物 | `deliveries/T-I25/T-I25-mcp-tools.patch` 【外部历史】 |
| 变更范围 | 新增 `crates/core/dao-memory/src/mcp/{mod,config,cold,protocol,server}.rs`、`src/bin/dao-mcp.rs`、3 个 MCP 测试文件与 1 个测试辅助模块、本说明；修改 `src/lib.rs`（导出 `mcp` 模块）与 `crates/core/dao-memory/Cargo.toml`（新增 `dao-mcp` bin target）。**不新增外部 crate/feature，不改既有工具行为与既有 crate 接口** |

## 1. 目标与范围

Rust 侧 MCP stdio 服务：固定单 scope，向 MCP 客户端暴露 `dao_memory_search`、`dao_memory_get`、`dao_memory_object`、`dao_memory_facets`、`dao_memory_remember`、`dao_memory_forget` 六个工具。工具列表与调用复用 T-I24 `MemoryToolRegistry` 与共享 `ToolSpec`/处理器接缝，不另立工具定义；实现 `initialize` 握手、`tools/list`、`tools/call`、通知与错误映射、请求大小上界、stdio 传输与 EOF 生命周期。

明确不做：不实现 P2 展开工具的 MCP 暴露（MCP 只有六工具；P2 关闭时共享注册表的 P2 调用仍返回既有 `MEMORY_DISABLED`）；不复制旧 TS `callsOf` 丢参缺陷（校验通过后全量透传声明参数，见 §5）；不接真实 DSH 宿主/launcher 生命周期（由 T-I18 装配）；不新增 embedding 客户端接线（T-I18）。

## 2. 模块与职责

| 文件 | 职责 |
|---|---|
| `src/mcp/config.rs` | `McpScope`（`DSH_MEMORY_TENANT/WORKSPACE/OWNER`，默认 `local/workspace/host`）；`McpConfig`（`hotLimit=128`、`maxExpandedBytes=8192`、`vectorIndexPath`、`queryInstruction`）；bundle 组合常量、冷/向量路径（`$DSH_HOME/storages/...`）；从 T-I16 `ResolvedPluginConfig`/`ResolvedConfigDocument` 读取 `dao-memory-mcp`；`build_registry` 映射到 `MemoryCoreConfig`（`toolsEnabled=true`、`maxEvidenceHits=0`、`p2Enabled=false`） |
| `src/mcp/cold.rs` | `MemoryOnlyColdIndex`：冷索引请求强制 `docTypes=['memory']` 并再次过滤 `docType == memory` 命中；未挂载冷索引时返回空结果 |
| `src/mcp/protocol.rs` | JSON-RPC 2.0 常量/信封、`initialize` 版本协商、六工具名单、参数校验（未声明参数含 `scope`、缺失必填、类型错误）、校验后全量参数透传 |
| `src/mcp/server.rs` | `MemoryMcpServer` 状态机：握手、`tools/list`、`tools/call`、通知/未知方法/畸形帧错误、有界换行帧读取（默认 1 MiB）、stdout 仅协议帧、stderr 诊断、EOF 退出 |
| `src/bin/dao-mcp.rs` | 可执行入口：从环境读取配置，打开内存/SQLite 账本（`DAO_MEMORY_LEDGER_PATH`），运行 stdio 服务；启动失败只写 stderr 并退出 1 |
| `src/lib.rs` | 新增 `pub mod mcp;` |
| `Cargo.toml` | 新增 `[[bin]] name = "dao-mcp"`（无新依赖/feature，Cargo.lock 不变） |

## 3. 协议与生命周期

- 传输：MCP stdio 换行分隔 JSON-RPC 2.0；stdout 只写协议帧，日志/诊断只写 stderr，诊断不包含请求正文或凭据。
- 版本协商：支持 `2025-06-18`、`2025-03-26`、`2024-11-05`；客户端请求受支持版本时原样回显，未知版本返回最新受支持版本 `2025-06-18`（MCP 协商规则）。已用 DSH 的 `@deepseek-ai/dsh-mcp-client`（`@modelcontextprotocol/client 2.2.0`，`versionNegotiation: auto`）实测：客户端提出 `2026-07-28` 时自动回退到 legacy `2025-06-18` 并成功完成 initialize / tools/list / tools/call。2026-07-28 现代协议（`server/discover`、请求信封、`resultType`）未实现；DSH 主路径已改为 N-API 原生插件，不经 MCP。
- `initialize` 返回 `capabilities.tools.listChanged=false`、`serverInfo={name:"dsh_dao_memory", version}` 与固定 instructions 文本。
- 握手状态机：**只有成功的 `initialize`（参数合法并返回协商结果，包含未知版本回退到最新受支持版本）才置为已初始化**；`notifications/initialized` 本身不改变状态。
  - `notifications/initialized` 在 `initialize` 之前收到：返回 JSON-RPC 错误 `-32002 Server not initialized`（`id=null`）且状态保持未初始化；`initialize` 之后收到则无响应。
  - 握手前除 `ping` 与 `initialize` 外请求（含 `tools/list`、`tools/call`）返回 `-32002 Server not initialized`。
  - `initialize` 失败（缺 `protocolVersion`、参数非对象或类型错误）：返回 `-32602` 且状态保持未初始化，之后可再次发起合法 `initialize` 成功；失败后发送 `notifications/initialized` 仍返回 `-32002`。
  - 已初始化后重复 `initialize`：返回 `-32600 Invalid Request`（message `Server already initialized`），状态与已协商版本不变；后续合法请求继续可用。
  - 以无 `id` 通知形式发送的 `initialize`：无响应且不改变状态，不构成握手；握手必须使用带 `id` 的请求。
  - 流程示例：通知→`-32002`→`initialize` 成功→通知（无响应）→`tools/list`/`tools/call` 成功。
- 错误码：`-32700` Parse error（畸形 JSON/非法 UTF-8）、`-32600` Invalid Request（非对象/缺 `jsonrpc`/非法 id/超大帧 `Request too large`）、`-32601` Method not found、`-32602` Invalid params（`tools/call` 参数结构错误等）。全部为 JSON-RPC 协议码，**不新增项目稳定错误码**。
- 请求大小上界：`McpServerOptions.max_request_bytes` 默认 1,048,576 字节；超限帧被有界丢弃至换行并返回 JSON-RPC 错误，连接继续可用；没有无界读取。
- 生命周期：stdin EOF（含末行无换行）正常结束并 flush；`BrokenPipe` 视为客户端关闭；可执行体启动失败写 stderr `dsh: MCP startup failed: ...` 并退出码 1。凭据、请求正文与配置的绝对私有路径不进日志/错误：`DAO_MEMORY_LEDGER_PATH` 无法打开时只输出固定文案 `configured ledger path is not an openable database file`，不回显路径。

## 4. 六工具投影与门控

- `tools/list` 直接取 `MemoryToolRegistry::tool_spec(name).to_json()`，顺序固定为 six 工具，不暴露 `dao_memory_trace` 或五个 `expand_*`；名称/schema/描述与 T-I24 同源，不声明 `outputSchema`。
- 参数校验在调用共享处理器前完成，失败返回 `isError: true` 固定文本：`unknown argument(s): ...`、`invalid arguments: missing required property "<name>"`、`invalid arguments: "<name>" must be a <type>`。
- 未知工具返回 `isError: true` 文本 `unknown tool "<name>"`；处理器返回的 `MemoryError` 以其 Display 文本作为 `isError: true` 结果。
- scope 由启动配置固定并传给共享处理器；工具参数出现 `scope` 在 handler 前拒绝，不触存储。
- 冷索引只查 memory 文档并过滤 Session 命中；未挂载冷插件时仅热结果；冷禁用/失败与 T-I24 固定文本一致。
- P2 关闭时共享注册表的 P2 工具调用仍为 `MEMORY_DISABLED`（MCP 不暴露 P2 工具）；`toolsEnabled=false` 时 MCP 调用经注册表返回 `isError` 的 `MEMORY_DISABLED`。
- 能力守卫：MCP 连接无 Session（`ToolSession::default()`），按 T-I24 规则放行；带 Session 的 `capabilityMode: enforced` 拒绝行为未改。

## 5. 与历史非官方 TS 包快照的已知差异

| 主题 | 历史非官方 TS 包快照 | Rust 实现 | 说明 |
|---|---|---|---|
| 工具声明 | `mcpToolOf` 输出 `name/description/inputSchema` | 复用 `ToolSpec::to_json()`，同样不声明 `outputSchema` | 工具结果为 text content；MCP SDK 要求 `outputSchema` 为 object，旧的 string 声明会导致 `tools/list` 被客户端判定非法 |
| 参数投影 | `callsOf` 仅转发部分声明参数（§10.1），schema 中声明的 `facetPrefix`/`space`/`lang`/labels 等被丢弃 | **已修复（2026-12-21）**：校验通过后原样转发所有声明参数，共享处理器实际收到过滤条件与标签；`scope` 等未声明键仍在 handler 前拒绝 | 与 Node 原生工具（N-API 主路径）行为一致；旧 Node MCP 的 `callsOf` 丢参缺陷不再复制到 Rust 侧 |
| 生命周期 | Cordis `appReady/appExit` + SDK transport | 内置 stdio 循环与可执行入口；不接 launcher | launcher 装配归 T-I18 |
| 冷索引后端 | Cordis `ctx.get('daoMemoryCold')` | `MemoryOnlyColdIndex` 接缝 + `ColdService` 适配 | 真实冷服务接线归 T-I18 |
| 数值类型 | JS `Number.isInteger` | `serde_json` 整数（`as_i64`/`as_u64` 可表示范围） | 常规整数一致；`1.0` 等 JS 特例未接受 |
| 对象键序 | JS 插入序 | `serde_json::Map` 字典序（未启 `preserve_order`） | 多未声明参数错误文本按字典序 |

## 6. 测试与手工步骤

MCP 测试：`tests/mcp_config.rs`、`tests/mcp_protocol.rs`、`tests/mcp_tools.rs`，覆盖注册表同源一致、六工具调用/拒绝/未知/参数全量透传、初始化状态机与版本边界（通知前置拒绝、重复初始化、失败后重试、通知后初始化、协商回退）、畸形/非法 UTF-8/超大帧、stdout 纯净、EOF/CRLF、流水线与多线程并发、可执行体黑盒、账本路径错误脱敏、冷检索 memory-only、P2/能力/门控一致性、bundle 默认与路径映射。

```bash
export PATH="<历史工作区>/tools:$HOME/.cargo/bin:$PATH"   # 沙箱 zig cc/ar 包装仅环境适配
cd <历史工作区>/dsh-dao-rust
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny --all-features --log-level info check advisories bans licenses sources
cargo audit
```

手工验证 MCP stdio 可执行体（默认内存账本；设置 `DAO_MEMORY_LEDGER_PATH` 可指向 SQLite 文件）：

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"dao_memory_search","arguments":{"query":"desk"}}}' \
  | cargo run -p dao-memory --bin dao-mcp --locked
```

Windows x64 已本机实测（Rust 1.100.1 / MSVC / Node 24.22.3，全量 `cargo test` 与 N-API 构建通过）；真实 MCP 客户端已用 DSH `@modelcontextprotocol/client 2.2.0`（`versionNegotiation: auto`）实测，客户端提出 `2026-07-28` 时自动回退 legacy `2025-06-18` 并完成 initialize / tools/list / tools/call。真实 DSH 宿主不再通过旧 MCP 路径接入（主路径为 N-API 原生插件，见 `napi-integration.md`）；2026-07-28 现代协议未实现。
