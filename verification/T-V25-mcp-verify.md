# T-V25 独立验证报告 — T-I25 MCP 六工具服务

> **历史快照声明（2026-12-21 补充）**：本报告是 2026-12-20 对 T-I25 交付时点的独立验证记录，
> 保留原文。文中的 F-01/F-02 及 `outputSchema`/`callsOf` 相关描述为当时状态；后续已修复
> 握手状态机、账本路径脱敏、`outputSchema` 声明与参数全量透传，并用真实 MCP 客户端
> （`@modelcontextprotocol/client 2.2.0`）与 Windows x64 实测；当前结论以
> `docs/rust-rewrite/mcp-tools.md` 为准。

| 项 | 值 |
|---|---|
| 任务卡 | T-V25 MCP 六工具服务独立验证（责任角色：`dsh-test-engineer`；独立于实现者） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `docs/deliveries/T-I25/`：补丁 `T-I25-mcp-tools.patch` 104403B / `14034e05e98a8f4f958652507c0fa528eb11663d69d0659b6b180370baa3311e`；文档 `mcp-tools.md` 22953B / `9f549ca68d6dd3ceabc52befa77517143776de6fac403d4da851ab149b4a6b32`；`FILES.tsv` 1728B / `179ba7bf119f64790098e56f8909b52a6b1db26c23ee27370fa3f73da9076d87`；`SHA256SUMS.txt`（19 条含 FILES.tsv）；`evidence/` 16 份 【外部历史】 |
| 当前链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24(`11ecf0a9…`) → T-I25(`14034e05…`) |
| 环境 | Linux x86_64（6.18.5），rustc/cargo 1.100.1，cargo-deny 0.22.3，cargo-audit 0.23.0，Python 3.13.5，git 2.47.3；`CARGO_NET_OFFLINE=true`；无系统 gcc，`python-zig 0.16.0` 的临时 `cc/ar` 包装仅环境适配（不写入仓库） |
| 唯一主交付物 | 本文件 `verification/T-V25-mcp-verify.md` + `verification/T-V25-evidence/` 【外部历史】 |

---

## 1. 结论

**不通过（FAIL）。**

主体功能（取件/链、六工具同源、协议主要路径、stdout 纯净、帧边界、门控、冷检索、配置、测试自数与全部门禁）均独立通过；但发现 **1 项中级协议状态机缺陷（F-01）** 和 **1 项低级脱敏问题（F-02）**，按“不放宽断言”原则不标 PASS：

- **F-01（中）**：握手前发送 `notifications/initialized` 会把服务器置为已初始化；随后 `tools/list`/`tools/call` 成功返回，不再返回声明的 `-32002 Server not initialized`，可绕过 `initialize` 握手与版本协商（`server.rs:151-153` 对照交付文档 §2.2/§3、仓库文档 §3）。复现命令 `repro_f01.py` 退出码 **1**。
- **F-02（低）**：`DAO_MEMORY_LEDGER_PATH` 指向目录时，启动失败 stderr 经 SQLite 错误回显配置中的绝对路径（`dsh: MCP startup failed: open ledger: MEMORY_STORE_QUARANTINED: unable to open database file: <绝对路径>`），与验证项 9“stderr 不含绝对私有路径”字面不一致；请求/工具错误、畸形帧诊断与其他启动失败均不含路径/正文/凭据。复现命令 `repro_f02.py` 退出码 **1**。

| # | 验证项 | 结论 | 独立证据退出码 |
|---:|---|---|---:|
| 1 | 取件哈希/清单/共享盘 cmp；干净链正/反/再应用/整链重放/树差异 | 通过 | 0（`sha256sum -c` 19/19 OK；`diff -rq` 0；链各步 CHECK/APPLY/REV/REPLAY=0） |
| 2 | 协议一致性（initialize/版本/缺失字段、tools/*、通知无回包、未知方法/工具、params、畸形帧、批量帧） | **不通过（F-01）** | 黑盒套件 exit 0（152 检查全过）；`repro_f01.py` **exit 1** |
| 3 | stdout 纯净性（真实子进程管道、内部 warn/error、panic 路径） | 通过 | 0（`verify_mcp_blackbox.py`；新源码 panic/unsafe/log token 扫描 0） |
| 4 | 同源性（六工具名称/schema/输出 = T-I24；无第 7 工具/P2；§10.1 投影） | 通过 | 0（`probe_t25.rs` 7 测试全过，含 4 线程） |
| 5 | 帧与边界（1MiB 边界、畸形/非 UTF-8、CRLF、26 帧流水线、4 线程/进程并发、EOF/退出码） | 通过 | 0（黑盒 T4–T6、`probe_four_threads_*`、broken pipe exit 0） |
| 6 | 门控一致性（P2/tools 门控、能力守卫、remember/forget、冷检索 memory-only） | 通过 | 0（`probe_t25.rs`、黑盒 T3/T8） |
| 7 | 配置（`from_document` 默认值、bundle 路径等价、SQLite 打开、缺失/损坏路径） | 通过 | 0（`probe_t25.rs`、黑盒 T8；仅 F-02 路径回显另列） |
| 8 | 测试自数（431/439、新增 27、既有未删改、抽 5+ 读断言）与门禁/零新依赖/零新码 | 通过 | 0（`cargo test` 默认/all-features；deps/unsafe/SPDX/license/deny/audit 全 0） |
| 9 | 脱敏（错误 message 与 stderr 不含正文/凭据/绝对路径） | **部分不通过（F-02 低）** | 黑盒 T7 通过；`repro_f02.py` **exit 1** |

> 只报告不修复：未修改共享盘任何交付物；所有复跑在 `<历史工作区>/tv25/` 独立副本进行（`chain_base`、`chain_final`、`chain_replay`、`chain_probe`）。

---

## 2. 范围与任务

- **验证范围**：T-I25 交付完整性、链应用与树差异、MCP JSON-RPC 协议与版本/能力协商、六工具同源与 §10.1 投影、固定 scope、参数校验、门控/P2/能力守卫、冷检索 memory-only 与 Session 过滤、remember 仅候选/forget 本会话、stdio 帧边界、stdout 纯净、并发/流水线/EOF、`dao-mcp` 配置与 SQLite 路径行为、脱敏、测试自数与门禁、零新依赖/零新错误码。
- **只读验证**：共享盘 `docs/deliveries/T-I25/` 仅复制读取；链重建与探针仅在 `<历史工作区>/tv25/`；`probe_t25.rs` 只加入 `chain_probe` 副本，未进入任何交付包或最终链树。
- **非范围**：不修复；不覆盖 Windows；不接真实 MCP 客户端、真实 DSH 宿主/launcher、真实冷 SQLite/embedding/向量接线（T-I18）；不做性能基准。

---

## 3. 交付物

- 报告：`verification/T-V25-mcp-verify.md`
- 证据目录：`verification/T-V25-evidence/`（`SHA256SUMS.txt` 同目录） 【外部历史】
  - `delivery-integrity.log`、`chain-apply.log`、`boundary-audit.log`
  - `cargo-check.log`、`cargo-test-default.log`、`cargo-test-allfeatures.log`
  - `test-list-base.log`、`test-list-final.log`、`test-list-base-allfeatures.log`、`tests-base.txt`、`tests-final.txt`、`tests-diff.txt`、`tests-base-allfeatures.txt`、`summary-counts.log`
  - `gates.log`、`cargo-deny.log`、`cargo-audit.log`
  - `blackbox-mcp.log`、`verify_mcp_blackbox.py`、`probe-t25.log`、`probe_t25.rs`
  - `repro_f01.py`、`repro-f01.log`、`repro_f02.py`、`repro-f02.log`
  - `env.txt`

---

## 4. 验证证据（逐项）

### 4.1 取件哈希/清单、共享盘 cmp、干净链 — 通过（exit 0）

`delivery-integrity.log`、`chain-apply.log`、`boundary-audit.log`：

```text
sha256sum delivery/T-I25-mcp-tools.patch -> 14034e05e98a8f4f958652507c0fa528eb11663d69d0659b6b180370baa3311e (104403B)
sha256sum delivery/mcp-tools.md           -> 9f549ca68d6dd3ceabc52befa77517143776de6fac403d4da851ab149b4a6b32 (22953B)
sha256sum delivery/FILES.tsv              -> 179ba7bf119f64790098e56f8909b52a6b1db26c23ee27370fa3f73da9076d87 (1728B)
cd delivery && sha256sum -c SHA256SUMS.txt -> 19/19 OK，exit 0
FILES.tsv：18 数据行，bad=0，missing=['SHA256SUMS.txt']（清单自身不在数据行），extra=[]
共享盘 docs/deliveries/T-I25 vs <历史工作区>/tv25/delivery：diff -rq exit 0
链 T-I10..T-I24：10 步 CHECK=0 APPLY=0；base_files=174
T-I25 forward CHECK=0 APPLY=0 -> final_files=185（+11 文件）
T-I25 reverse CHECK=0 APPLY=0 -> rev_files=174；与 base diff exit 0（0 差异）
T-I25 reapply 0 -> 185；整链重放 T-I10..T-I25：185 文件；与 final diff exit 0
patch --stat：13 files changed, 2617 insertions(+), 0 deletions(-)；非头部删除行=0
```

改动面（`diff -rq` + 补丁）：新增 `src/mcp/{cold,config,mod,protocol,server}.rs`、`src/bin/dao-mcp.rs`、`tests/mcp_{config,protocol,tools}.rs`、`tests/mcp_support/mod.rs`、`docs/rust-rewrite/mcp-tools.md`；修改 `src/lib.rs`（`pub mod mcp;`）与 `crates/core/dao-memory/Cargo.toml`（仅 `[[bin]] name="dao-mcp"`）。
`Cargo.lock`（`0fc166c3…`）、`deny.toml`（`6a069b06…`）与链基线逐字节相同；`error.rs` diff 为空；无既有测试文件被修改。

### 4.2 协议一致性 — 不通过（F-01；其余通过）

黑盒 `verify_mcp_blackbox.py`（真实 `dao-mcp` 子进程 + 管道；152 项检查全过，exit 0）+ `repro_f01.py`（exit 1）。

**通过项**：
- `initialize`：`2025-06-18`/`2025-03-26`/`2024-11-05` 原样回显；未知 `2099-01-01` 与空串回退 `2025-06-18`；`capabilities={"tools":{"listChanged":false}}`；`serverInfo.name="dsh_dao_memory"`、`version="0.1.0"`；`instructions` 逐字等于交付文档；缺/错 `protocolVersion`（缺字段、非对象 params、数组/字符串/null params、整型/null 版本）→ `-32602` 且保持未初始化（随后 `tools/list` → `-32002`）。
- 握手前 `tools/list`、`tools/call`、未知方法均 `-32002`；`ping` 返回 `{}`；握手后 `tools/list` 6 工具、`tools/call` 正常。
- 通知（无 `id`）：`notifications/initialized`、未知通知、无 id 的 `tools/call`、无 id 未知方法均不回包（仅 initialize + ping 两条响应）。
- 未知方法 `-32601`；`tools/call` params 缺失/数组/字符串、缺 `name`/`name` 非字符串、`arguments` 数组/null/字符串 → `-32602`；`arguments` 缺失按 `{}` 处理并返回缺失必填 `isError`；未知工具/`dao_memory_trace`/`expand_summary` → `isError` 文本 `unknown tool "<name>"`（含 JSON 引号转义）。
- 参数校验逐字：`unknown argument(s): scope`、多未声明按字典序 `unknown argument(s): alpha, zeta`、`invalid arguments: missing required property "query"`、`invalid arguments: "query" must be a string`、`invalid arguments: "asOf" must be a integer`（`1.5` 与 `3.0` 均拒，符合文档已披露的 JS 数值差异）、`"includeHistory" must be a boolean`；`scope` 参数在 handler 前拒绝且不触存储（Rust 探针计数为 0）。
- 畸形/非法帧：JSON 语法错误、非 UTF-8（纯字节与嵌在字符串中）→ `-32700`、`id=null`、连接继续；非对象消息（数组/批量数组/字符串/数字/null/布尔）、空对象、缺/错 `jsonrpc`、缺/非字符串 `method`、非法 `id` 类型（对象/数组/布尔）→ `-32600`（可检测 id 时回显，否则 null）；`id` 字符串与 null 可用；300 层深嵌套与 `1e999` 巨大数字均 `-32700` 且不崩、后续 ping 正常。
- 批量帧：数组（含空数组、单项/多项）按文档“非对象消息”规则返回单条 `-32600 id=null`，连接继续；未声明支持 JSON-RPC batch（与 MCP `2025-06-18` 移除 batch 一致；对协商 `2024-11-05`/`2025-03-26` 的老客户端也不支持 batch，见观察 D-01）。
- 宽松项（与交付文档一致，记录为观察）：`initialize` 只强制 `protocolVersion`，缺失 `capabilities`/`clientInfo` 也接受；`id=null` 被视为请求；空 `protocolVersion` 回退最新版本。

**F-01 复现（`repro-f01.log`，exit 1）**：

```text
input: {"jsonrpc":"2.0","method":"notifications/initialized"}
       {"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
expected: -32002 Server not initialized（交付文档 §2.2/§3：握手前除 ping/initialize 外请求 -32002；仓库文档 §3 同）
actual:   result 含 6 个工具（tools/list 成功）
source:   crates/core/dao-memory/src/mcp/server.rs:151-153
          if id.is_none() { if method == "notifications/initialized" { self.initialized = true; } return None; }
```

### 4.3 stdout 纯净性 — 通过（exit 0）

- 黑盒对每个子进程原始 stdout 逐字节断言：无 BOM、以 `\n` 结尾（空输入除外）、无空行、无 `\r`、每行可 UTF-8 解码且解析为 JSON 对象、`jsonrpc=="2.0"`、恰有 `result` 或 `error` 之一；无任何 `mcp:`/`dsh:`/警告文本混入。
- 构造内部 warn/error：畸形 JSON、非法 UTF-8、超 1MiB 帧分别只在 stderr 输出固定文案 `mcp: malformed JSON-RPC frame`、`mcp: request frame is not valid UTF-8`、`mcp: request frame exceeds 1048576 bytes`；不包含请求正文/哨兵/路径；连接继续可用。
- 工具业务/校验错误仅作为 `isError:true` 结果走 stdout 协议帧；启动失败 stdout 为空、仅 stderr（`dao-mcp.rs:43`）。
- 交互式逐行 flush 在 stdin 关闭前即可读到响应；broken pipe 退出码 0、stderr 为空。
- panic 路径：新源码（`src/mcp/*`、`src/bin/dao-mcp.rs`）静态扫描 `panic!/unwrap(/expect(/unimplemented!/todo!/unsafe/log::/println!/eprintln!` 结果为 0；请求路径未发现可触发 panic 的分支（长度用 `saturating_add`、超限有界丢弃、无切片/索引 panic）；Rust 默认 panic hook 写 stderr 不回写 stdout。未显式实现 panic hook/文档声明，属静态确认。

### 4.4 同源性 — 通过（exit 0）

`probe-t25.log`（7 个独立 Rust 探针全过）：

- `tools/list` 恰 6 项、顺序固定为 `dao_memory_search/get/object/facets/remember/forget`；逐项等于 `MemoryToolRegistry::tool_spec(name).to_json()` 且等于 T-I14 `all_twelve_tool_specs()` 同名项；硬编码 T-C01 §3.1 表核对 required/properties/type/description、`additionalProperties=false`、`outputSchema={"type":"string"}`、描述前缀。
- 不暴露第 7 个工具：`dao_memory_trace` 不在列表；MCP 对 `dao_memory_trace` 与 5 个 `expand_*` 调用均返回 `unknown tool`；registry `registered=12 / exposed=7`、`p2_gate=None`。
- §10.1 参数投影：`project_tool_arguments` 与基线 `callsOf` 逐项相等——`search` 仅 `query/subjectId/limit`（丢弃 `facetPrefix/observedAfter/observedBefore/space`）、`get` 转发 `memoryId/includeHistory`、`object` 仅 `subjectId/asOf`、`facets` `objectType`、`remember` 仅 `body/subjectId/facetId/sourceRef/changeReason`（丢弃 `objectType/space/lang/subjectLabel/facetLabel`）、`forget` `operationId`；缺省可选参数不插入 null。
- 用 `RecordingStore` 记录真实调用：search 过滤条件到达 handler 为 `None`、scope 恒为启动配置 scope、limit 夹取到 `hotLimit`、remember 的可选字段在 `IngestCandidate` 中为 `None`、`scope` 参数拒绝时存储调用计数不变。
- 冷索引包装：`McpConfig::build_registry` 总是把冷后端包入 `MemoryOnlyColdIndex`；即使后端忽略 `docTypes` 返回 memory+session 混合命中，请求仍被强制 `doc_types=Some([Memory])` 且结果再过滤 `doc_type==Memory`；仅 session 命中 → `no matching memory`；`statuses=[active,superseded]`、limit 夹取、scope 正确；冷禁用/失败映射为 `MEMORY_COLD_SEARCH_DISABLED: …` / `MEMORY_COLD_SEARCH_FAILED: …`；无冷后端按空结果（热路径）处理；`MemoryOnlyColdIndex::new(None)` 返回空结构体。

### 4.5 帧与边界 — 通过（exit 0）

- 精确边界：单行帧 UTF-8 长度恰好 1,048,576B 被接受并正常响应；1,048,577B 返回 `-32600`、`message="Request too large"`、`id=null`、stderr 记录上限，下一帧 ping 正常；超限帧无尾换行 EOF 也返回单条 `Request too large` 并 exit 0、不泄露载荷。
- 非 UTF-8 三帧（孤立字节、嵌入 JSON 字符串、高位字节）→ 3×`-32700` + 3 条 stderr，后续 ping 正常。
- CRLF 帧、末行无换行 EOF、末行仅 `\r` EOF 均正确去 `\r` 并响应；空 stdin exit 0、stdout/stderr 全空。
- 26 帧流水线：initialize + 20 calls + 3 tools/list + ping + 未知方法，响应恰 26 条、`id` 1..26 严格顺序、各形状对应（call 文本、list 6 工具、ping `{}`、未知 `-32601`）。
- 4 线程并发：`probe_four_threads_keep_frames_uninterleaved` 4 线程各自独立 `MemoryMcpServer::serve` 打 26 帧，各自输出 26 条合法帧、id 顺序、无交错、stderr 空；黑盒另起 4 个并发进程各 26 帧，4 进程全部通过。
- EOF/退出码：正常 EOF exit 0；启动失败 exit 1；broken pipe exit 0；交互式响应即时 flush。
- 说明：上述 `repro_f01` 失败为协议状态机问题，不在帧/边界项内。

### 4.6 门控一致性 — 通过（exit 0）

- **P2 关闭**：MCP 配置产物 `p2_enabled=false/p2_expansion_tools=false`，`exposed=7`、`p2_gate=None`；共享 registry 调用 5 个 `expand_*` 均 `Err`，`code_str()=="MEMORY_DISABLED"`（“若可构造”路径已验证）；MCP 层因只暴露六工具，对 P2 名称返回 `unknown tool`（不泄露 P2）。
- **toolsEnabled=false**：直接构造共享 registry 时 MCP `dao_memory_search` 返回 `isError` 文本以 `MEMORY_DISABLED:` 开头。
- **能力守卫 enforced**：空授权 + 带 Session 调用 → `MEMORY_CAPABILITY_DENIED`；授予 `read` 后同 Session 放行；MCP 连接无 Session（`ToolSession::default()`）按 T-I24 宿主规则放行并返回 `no matching memory`；MCP 自身配置 `capability_mode_enforced=false`。
- **remember 仅候选**：真实 SQLite 账本：`remember` 文本 `candidate queued: <op> (candidate only; not active memory)`；落盘后 `ingest` 1 条 `pending`、`roots=0`、`revisions=0`；搜索/对象读取均为空；候选 JSON 仅含 body/facetId/subjectId。
- **forget 本会话**：同连接 `remember → forget` 撤回成功，二次 forget `MEMORY_NOT_FOUND`；新连接（新进程重开账本）不能撤回旧连接候选；共享 registry 中 Session A 候选由 Session B forget 不撤回、A 自己可撤回；撤回后账本 ingest 仍 `pending`、roots 0。
- **冷检索**：见 4.4；强制 `docTypes:['memory']`、过滤 Session 命中、仅 Session 命中返回空态、不暴露 `cold evidence`/`session secret`。

### 4.7 配置 — 通过（exit 0）

- `McpConfig::default()`：scope `local/workspace/host`，`hot_limit=128`、`max_expanded_bytes=8192`、`vector_index_path=""`、`query_instruction=""`。
- `McpConfig::from_document`：T-I16 `load_config_value` 产物仅给 scope+向量路径时默认值正确（128/8192/空指令）；显式 `hotLimit=7/maxExpandedBytes=33/vectorIndexPath="/v.json"/queryInstruction="prefix"` 与 scope 原样；缺插件块报错含 `dao-memory-mcp`；缺 scope 由 T-I16 schema 或 from_document 拒绝；`hotLimit=0/-1/"7"`、`maxExpandedBytes=0`、空/空白 scope 分量均被加载或 `validate()` 拒绝；`build_registry` 映射 `top_k/hot_limit/max_expanded_bytes/max_evidence_hits=0/scope/query_instruction`，`p2` 关闭、能力非 enforced。
- bundle 等价：`MCP_BUNDLE_ROWS` 6 行 id/包名与 `bundle.spec.ts` 完全一致且无 `llm/telemetry/skill/tools/agent/prompt`；`MCP_BUNDLE_COLD_OPEN_AT="first-search"`、`RELATION_EXPANSION="off"`；`McpBundlePaths::from_dsh_home("/home/me/.dsh")` = `.../storages/dao-memory-cold.sqlite` 与 `.../storages/dao-memory-vectors.json`；`default_dsh_home` 按 `DSH_HOME → HOME/.dsh → .dsh`；`from_env_with` 读取 `DSH_MEMORY_TENANT/WORKSPACE/OWNER` 覆盖 scope 与 `DSH_HOME`。
- `DAO_MEMORY_LEDGER_PATH`：空/缺失 → 内存账本（exit 0，无文件）；指向不存在文件（含多级不存在父目录）→ 自动建目录并创建真实 SQLite（头部 `SQLite format 3\0` 校验通过），`remember` 落盘 `ingest pending`、roots/revisions 0；跨进程重开可读到 `ingest` 但活跃记忆仍空、旧连接候选不可 forget；损坏文件（含哨兵）→ exit 1、stdout 空、stderr `dsh: MCP startup failed: open ledger: MEMORY_STORE_QUARANTINED: file is not a database`、不泄露文件内容；父路径为普通文件 → exit 1、仅 stderr、无路径回显；路径为目录 → exit 1、仅 stderr，但 **F-02** 回显绝对路径。
- 观察（信息）：`McpConfig` 仅存 `vector_index_path/query_instruction`，不含 `embedding` 字段与冷索引路径字段；冷路径经 `McpBundlePaths` 常量/函数暴露；`dao-mcp` 当前不挂冷索引/向量/embedding（交付文档 §3/§7 已披露，真实装配归 T-I18）；`storage-json` 的 `root=dshHomePath('storages')` 未以常量表示（信息）。

### 4.8 测试自数与门禁 — 通过（exit 0）

`summary-counts.log`、`cargo-test-*.log`、`test-list-*.log`、`gates.log`、`cargo-deny.log`、`cargo-audit.log`：

```text
cargo check --workspace --all-targets --locked：exit 0，无 warning/error
cargo test --workspace --locked：exit 0 → 431 passed / 0 failed / 1 ignored（60 suites）
cargo test --workspace --all-features --locked：exit 0 → 439 passed / 0 failed / 1 ignored（60 suites）
基线 T-I24 测试列表：default 405 行（404 passed + 1 ignored）→ 终链 432 行（431 + 1）：新增 27、删除 0
基线 all-features 列表：413 行（412 + 1 ignored）→ 终链 439 + 1 ignored：新增 27
新增分布：mcp_config.rs 6 + mcp_protocol.rs 8 + mcp_tools.rs 13 = 27（源文件 #[test] 实数 6/8/13）
既有测试文件被修改/删除：0（补丁只新增测试文件；补丁删除行 0）
```

门禁（逐项 exit 0）：

| 门禁 | 退出码 | 关键输出 |
|---|---:|---|
| `python3 scripts/check-deps.py` | 0 | workspace 7 成员；tier1=16、tier2=60、tier3=16 MATCH；无 tokio/sqlx/napi；`RESULT=PASS` |
| `bash scripts/check-unsafe.sh` | 0 | 7/7 crate 根 `forbid(unsafe_code)`；unsafe token 0；`RESULT=PASS` |
| `python3 scripts/check-spdx-headers.py` | 0 | `scanned_files=149`，149/149；`RESULT=PASS`（T-I24 139 + 10 新 `.rs`） |
| `python3 scripts/check-license-policy.py` | 0 | 67 包全允许；Linux/Windows 目标图 OK；`RESULT=PASS` |
| `bash scripts/test-license-policy.sh` | 0 | copyleft 拒绝 + MIT 正对照；`RESULT=PASS` |
| `cargo deny --all-features ... check advisories bans licenses sources` | 0 | advisories/bans/licenses/sources 全 ok（0 errors/0 warnings） |
| `cargo audit --no-fetch` | 0 | 扫描 Cargo.lock 67 依赖，无漏洞报告 |

独立边界核对：`Cargo.lock`/`deny.toml`/`error.rs` 与链基线逐字节相同；`Cargo.toml` 只新增 `[[bin]]`；无新 crate/feature；新源码无 `unsafe/panic!/unwrap(/expect(/dbg!/println!/eprintln!/log::`；仅 3 条固定 stderr 诊断（`server.rs:295,309,315`）与启动失败 stderr（`dao-mcp.rs:43`）；新稳定错误码 0（MCP 仅用 `-32700/-32600/-32601/-32602/-32603/-32002`）。

**新增测试断言抽查（读断言，均强断言）**：

1. `tests/mcp_tools.rs:24-69` `tools_list_serves_the_same_six_specs_as_the_shared_registry`：**强**。断言 6 名称顺序、每工具 `== registry.tool_spec(name).to_json()`、`required/additionalProperties/subjectId/limit/outputSchema/描述前缀`、无 trace/P2。
2. `tests/mcp_protocol.rs:47-124` `initialize_negotiates_versions_and_reports_capabilities`：**强**。精确断言握手前 `-32002`、ping、能力/版本/名称/instructions、未知版本回退、缺/错参数 `-32602` 且保持未初始化。
3. `tests/mcp_protocol.rs:223-271` `oversized_frame_is_bounded_drained_and_connection_survives`：**强**。精确断言 `Request too large`、响应条数与顺序、stderr 固定文案、哨兵不出现在 stdout/stderr。
4. `tests/mcp_protocol.rs:374-453` `binary_dao_mcp_keeps_stdout_pure_and_exits_on_eof`：**强**。真实二进制子进程：6 条响应、畸形/超 1MiB 帧恢复、stdout 无 `mcp:`/哨兵、stderr 有诊断、EOF exit 0、空输入 stdout 空。
5. `tests/mcp_config.rs:118-179` `config_from_resolved_document_uses_schema_defaults_and_explicit_values`：**强**。断言 `from_document` 默认 128/8192/空、显式值、缺插件错误。
6. `tests/mcp_tools.rs:452-486` `p2_disabled_registry_returns_memory_disabled_and_mcp_never_lists_p2`：**强**。registry `MEMORY_DISABLED` + MCP 列表仅六工具。
7. `tests/mcp_tools.rs:507-549` `capability_enforced_guard_still_applies_to_sessions_but_mcp_has_none`：**强**。Session 空授权拒绝、read 授予放行、MCP 无 Session 放行。

补充观察（覆盖缺口）：新增测试未覆盖“握手前先发 `notifications/initialized`”，导致 F-01 未被实现测试拦截；`repro_f01.py` 已独立补齐。

### 4.9 脱敏 — 部分不通过（F-02 低）

- 黑盒 T7 构造：明文哨兵 query/未知字段值、超长 remember body 含哨兵、畸形 JSON 含哨兵、超 1MiB 帧含哨兵。断言 stdout/stderr 均不含全部哨兵；`remember` 超长正文返回 `MEMORY_INPUT_INVALID: MEMORY_INPUT_INVALID`（不回声正文）；未知字段错误只回显字段名不回显值；正常会话 stdout/stderr 不含 `<历史工作区>`、`/home/trae`、`/trae/shared`、`/tmp/`。
- stderr 诊断仅固定 `mcp: ...` 文案（无请求内容）；损坏账本文件中的哨兵内容不被回显；工具错误 message 不含正文/凭据/绝对路径。
- **F-02**（`repro-f02.log`，exit 1）：`DAO_MEMORY_LEDGER_PATH` 指向目录时，stderr 为 `dsh: MCP startup failed: open ledger: MEMORY_STORE_QUARANTINED: unable to open database file: <历史工作区>/tv25/...`，回显配置的绝对路径。

---

## 5. 发现分级

| 编号 | 级别 | 说明 | 证据 | 处置 |
|---|---|---|---|---|
| F-01 | **中** | 握手未完成时收到 `notifications/initialized` 会把 `initialized=true`，之后 `tools/list`/`tools/call` 直接成功，绕过 `-32002` 守卫与 `initialize` 版本协商；违背交付文档 §2.2/§3 与仓库文档 §3 的明确声明，也不等价于 MCP 生命周期（正常客户端先 initialize 时不受影响）。源码 `src/mcp/server.rs:151-153`；实现测试只验证了“未发通知前 tools/list -32002”，未覆盖此顺序。 | `repro-f01.log` exit 1 | 不修；交实现方修复（仅在已 initialize 后接受/忽略该通知）并补回归测试，修复后重验项 2 与全量 |
| F-02 | **低** | 启动失败（`DAO_MEMORY_LEDGER_PATH` 为目录）时 SQLite 错误把配置中的绝对路径写入 stderr；请求/工具错误与常规诊断无路径泄露，损坏文件/父路径为文件也无路径。 | `repro-f02.log` exit 1 | 不修；建议启动错误脱敏路径；是否阻断由用户/manager 依字面脱敏要求决定（本报告按字面记不通过） |
| D-01 | 信息 | 批量帧（数组）按文档“非对象消息”返回 `-32600 id=null`；未支持 JSON-RPC batch（MCP 2025-06-18 已移除 batch；协商旧版本的客户端同样不支持）。 | `blackbox-mcp.log` T4 | 不修；已按声明处理，披露兼容性边界 |
| D-02 | 信息 | `initialize` 仅强制 `protocolVersion` 字符串；缺失 `capabilities`/`clientInfo` 仍接受。 | `blackbox-mcp.log` T1e | 与交付文档 §2.2 一致；宽松校验观察 |
| D-03 | 信息 | 空字符串 `protocolVersion` 回退 `2025-06-18`；`id=null` 按请求处理并回 `id=null`。 | `blackbox-mcp.log` T1d/T4 | 不修；记录边界语义 |
| D-04 | 信息 | JSON 浮点 `3.0`/`1.5` 作为 integer 被拒（JS `Number.isInteger(3.0)` 为真）；未声明参数错误按字典序而非 JS 插入序。 | `probe-t25.log`、`blackbox` T3 | 已在交付文档 §3 披露 |
| D-05 | 信息 | `DSH_HOME=""` 被视为未设置（回退 `$HOME/.dsh`）；TS `??` 会保留空串。 | `probe-t25.log` | 边界观察，无合同冲突 |
| D-06 | 信息 | `McpConfig` 不含 `embedding`/冷索引路径字段；冷路径仅由 `McpBundlePaths` 暴露；`dao-mcp` 不挂冷后端/向量/embedding（T-I18 装配）；`storage-json` root 常量未表示。 | 代码审阅 + `probe-t25.log` | 交付文档已披露，归 T-I18；记录 |
| D-07 | 信息 | 交付 `evidence/` 日志含实现环境 `<历史工作区>/...` 路径；本次独立复跑得到相同计数与门禁结果。 | `delivery-integrity.log` | 不修；证据备注 【外部历史】 |
| D-08 | 信息 | 未发现请求路径 panic 源；未实现/文档化显式 panic hook（Rust 默认 hook 写 stderr）。 | `boundary-audit.log` | 静态确认；记录 |

---

## 6. 未覆盖项

1. **Windows x64**：路径分隔、文件锁、进程启动失败与跨平台编译运行未实测（归 T-V30）。
2. **真实 MCP 客户端**：未连接 Claude Code/Codex 等真实客户端；仅自建 JSON-RPC 客户端与真实子进程管道验证，未验证真实 SDK 的初始化顺序/批量/重连行为。
3. **真实 DSH 宿主 / Cordis launcher**：`appReady/appExit`、生命周期与 launcher 装配未接；`dao-mcp` 直接运行 stdio 循环。
4. **真实冷 SQLite / embedding / 向量接线**：冷索引以 `ColdIndexSearch` 替身验证 memory-only 策略与错误映射；`dao-mcp` 入口未挂冷后端；真实冷 SQLite 打开、嵌入客户端、向量索引装配由 T-I18 承接。
5. **旧协议批量与兼容性**：未对 2024-11-05/2025-03-26 客户端做真实 batch 互操作测试。
6. **权限/特殊文件系统错误**：未覆盖权限拒绝、磁盘满、只读文件系统、NFS/网络盘锁等路径。
7. **panic 注入**：未做故障注入触发 panic；仅静态审阅 + 畸形/深嵌套/超大输入压力确认新请求路径无 panic 源。
8. **性能与更大规模并发**：仅 4 线程/4 进程；无吞吐/延迟/超大请求量压测。

---

## 7. 下一步（只报告不修）

1. 将 T-I25 退回实现方修复 **F-01**（握手状态机：未完成 `initialize` 时不得被 `notifications/initialized` 置为已初始化），并补充“握手前先发 notifications/initialized 后 tools/list 仍 -32002”的回归测试；修复后按流程全量重跑 T-V25（验证不通过回退修复后全量重扫）。
2. 由用户/manager 决定 **F-02**（启动失败 stderr 回显配置绝对路径）是否按脱敏要求一并修复；若修复，建议对 SQLite 打开错误做路径脱敏并复测项 9。
3. 其余主体功能无需退回；D-01～D-08 为已披露差异/记录项，交治理角色 T-G20 复核文档口径。
4. 未覆盖项分别由 Windows（T-V30）、真实宿主/launcher（T-I18/T-I19 及适配验证）、真实冷/向量/embedding 装配（T-I18）后续承接。

[Context: 约 78%｜状态摘要：T-V25 独立验证完成，结论 FAIL；取件/链正反向重放、六工具同源与 §10.1 投影、协议主要路径、stdout 纯净、帧边界/流水线/并发/EOF、P2/能力/remember/forget/冷检索、配置/SQLite、431/439 与 27 新增、全部门禁通过；发现 F-01（中，握手前 notifications/initialized 绕过 -32002）与 F-02（低，启动失败目录路径回显绝对路径）；仅报告不修，报告与证据已落盘 `verification/T-V25-mcp-verify.md` 与 `verification/T-V25-evidence/`。] 【外部历史】

---

# T-V25 复审（T-I25 整改后限定 + 回归验证）

| 项 | 值 |
|---|---|
| 复审日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | 新 `docs/deliveries/T-I25/`：补丁 `T-I25-mcp-tools.patch` 113061B / `a7af5c402e66c3487bbb727fd726787b9e414390d4586eea67d62957c47ea610`；文档 `mcp-tools.md` 25776B / `9ada05cea2ce00bc24c88a29c683dd792693f9ada3e2f1bd86d57981393ae412`；`FILES.tsv` 1729B / `281687769dfb362f129fe55b9f218f6e42c010e8cd74014d0ee8c11902a1d25f`；共享盘 20/20 文件 `diff -rq` exit 0；`SHA256SUMS.txt` 19/19 OK |
| 复审范围 | 限定整改 + 上轮回归：F-01 握手状态机全路径、F-02 启动失败脱敏、六工具同源无第 7 工具、1MiB 边界、非 UTF-8、CRLF、26 帧流水线、4 线程无交错、stdout 纯净、P2 门控、测试自数 433/441 与新增 29、零新依赖/零新码、干净正反向 apply |
| 环境 | 同前：Linux x86_64 6.18.5，rustc/cargo 1.100.1，cargo-deny 0.22.3，cargo-audit 0.23.0，Python 3.13.5；`CARGO_NET_OFFLINE=true`；临时 zig cc/ar 仅环境适配 |
| 唯一主交付物 | 本文件复审段 + `verification/T-V25R-evidence/` 【外部历史】 |

## R1. 复审结论

**通过（PASS）。F-01 已关闭；F-02 已关闭。**

独立副本 `<历史工作区>/tv25r/` 重新取件、重建 T-I10→T-I24 链并应用新 T-I25 补丁后复跑：

- **F-01（关闭）**：握手前 `notifications/initialized` 返回 `-32002`（`id=null`）且不置位；`tools/list`/`tools/call` 仍 `-32002`，内部状态标志 `is_initialized()==false`；失败 `initialize` 后通知仍 `-32002`，合法重试成功；成功 `initialize` 后通知无响应且请求正常；重复 `initialize` 返回 `-32600 Server already initialized` 且状态与可用性不变；无 `id` 的 `initialize` 通知不回包、不改状态；未知版本回退后算成功初始化。
- **F-02（关闭）**：目录、损坏/不可打开文件、无权限文件、父路径为普通文件、父目录不存在且不可创建五类启动失败均为 exit 1、stdout 空、stderr 精确等于 `dsh: MCP startup failed: configured ledger path is not an openable database file\n`，不含任何绝对路径/配置路径/文件内容/凭据。
- 回归抽查全部通过；测试自数 `433 / 0 / 1`（默认）、`441 / 0 / 1`（all-features），新增 29 真实存在，既有未删改；全部门禁 exit 0；零新依赖/零新错误码；补丁正/反/再应用/整链重放树差异 0。

| # | 复审项 | 结论 | 独立证据退出码 |
|---:|---|---|---:|
| R1 | 新件哈希/清单/共享 cmp；链正/反/再应用/整链重放/树差异 | 通过 | 0（19/19 OK；20/20 cmp 0；链全步 0；replay diff 0） |
| R2 | F-01 握手状态机全部路径 + 状态标志 | 通过 | 0（黑盒 T1f A–E 全过；Rust `probe_handshake_state_flag_and_duplicate_initialize` ok） |
| R3 | F-02 目录/不可打开/父目录缺失三类脱敏 | 通过 | 0（黑盒 T8e–T8h 全过） |
| R4 | 上轮回归（同源、1MiB、非 UTF-8、CRLF、26 帧、4 线程、stdout 纯净、P2 门控） | 通过 | 0（黑盒 213 断言全过；Rust 探针 8/8） |
| R5 | 测试自数 433/441、新增 29、零新依赖/零新码、门禁 | 通过 | 0（cargo test 0；7 项门禁 0） |

> 只报告不修复：未修改共享盘交付物；所有复跑在 `<历史工作区>/tv25r/` 独立副本进行。

## R2. 验证证据

### R2.1 取件与干净链 — 通过（exit 0）

`T-V25R-evidence/delivery-integrity.log`、`chain-apply.log`、`boundary-audit.log`：

```text
sha256 delivery/T-I25-mcp-tools.patch -> a7af5c402e66c3487bbb727fd726787b9e414390d4586eea67d62957c47ea610 (113061B)
sha256 delivery/mcp-tools.md          -> 9ada05cea2ce00bc24c88a29c683dd792693f9ada3e2f1bd86d57981393ae412 (25776B)
sha256 delivery/FILES.tsv             -> 281687769dfb362f129fe55b9f218f6e42c010e8cd74014d0ee8c11902a1d25f (1729B)
cd delivery && sha256sum -c SHA256SUMS.txt -> 19/19 OK exit 0；FILES.tsv 18 数据行 bad=0
共享盘 docs/deliveries/T-I25 vs <历史工作区>/tv25r/delivery：diff -rq exit 0（20/20 文件）
链 T-I10..T-I24：10 步 CHECK=0 APPLY=0；base_files=174
T-I25 forward CHECK=0 APPLY=0 -> final_files=185
T-I25 reverse CHECK=0 APPLY=0 -> 174；与 base diff exit 0
T-I25 reapply 0 -> 185；整链重放 T-I10..T-I25：185 文件；与 final diff exit 0
patch stat：13 files changed, 2797 insertions(+), 0 deletions(-)；非头部删除行=0
改动面与上轮一致（Cargo.toml 仅 [[bin]]；src/lib.rs 一行；新 mcp/bin/tests/doc）；
Cargo.lock（0fc166c3…）/deny.toml（6a069b06…）/error.rs 与链基线逐字节相同
```

旧→新补丁差异（`patch-old-new.diff`）仅涉及：`src/mcp/server.rs`（握手状态机）、`src/bin/dao-mcp.rs`（启动错误固定文案）、`tests/mcp_protocol.rs`（新增/更新 2 个回归测试）、`docs/rust-rewrite/mcp-tools.md`、交付说明/清单；未触碰其他既有 crate 代码。

### R2.2 F-01 握手状态机全路径 — 通过（exit 0）

黑盒 `verify_mcp_blackbox.py`（213 项断言全过，exit 0）+ Rust 探针 `probe_t25.rs`（8/8，exit 0）：

| 路径 | 断言结果 |
|---|---|
| A：通知→tools/list/tools/call/ping→通知→initialize→通知→tools/list/tools/call | 两条前置通知均返回 `-32002` 且 `id=null`；前置 list/call 均 `-32002`；ping `{}`；initialize 成功回显 `2025-06-18`；握手后通知无响应；list 6 工具、call `no matching memory`；响应数 9 与顺序精确对应（`T1fA.*`） |
| B：失败 initialize（缺参/数组/错类型）→通知→tools/list→合法 initialize 重试 | 3 次失败均 `-32602`；每次失败后通知仍 `-32002 id=null`、list 仍 `-32002`；重试 `2024-11-05` 成功，list 6 工具（`T1fB.*`） |
| C：无 `id` 的 initialize 通知→通知→tools/list→带 id initialize→list | 无 id initialize 无响应；随后通知仍 `-32002`、list `-32002`；真实 initialize 成功后 list 6 工具（`T1fC.*`，响应数 4） |
| D：initialize 成功后重复 initialize（含合法参数/缺参） | 重复均 `-32600`、message `Server already initialized`；list/ping 仍正常；握手后通知无响应（`T1fD.*`） |
| E：未知版本 `2099-01-01` initialize→通知→list/ping | 回退 `2025-06-18` 且算成功初始化；list 6 工具；ping 正常（`T1fE.*`） |
| 状态标志直接断言 | `probe_handshake_state_flag_and_duplicate_initialize`：前置通知后/失败 initialize 后 `is_initialized()==false`；成功 initialize 后 `true`；重复 initialize 后仍 `true`，后续 list 6 工具；无 id initialize 后仍 `false` |

与整改声明一致：`server.rs:151-166` 仅在 `handle_initialize` 成功路径 `self.initialized = true`（`server.rs:221`），通知分支不再置位；`handle_initialize` 入口在已初始化时返回 `-32600 Server already initialized`。文档 `mcp-tools.md` §2.2/§3 与仓库 `docs/rust-rewrite/mcp-tools.md` §3 已同步更新。

### R2.3 F-02 启动失败脱敏三类 — 通过（exit 0）

`T-V25R-evidence/blackbox-mcp.log`（T8e–T8i）：

| 类别 | 构造 | 结果 |
|---|---|---|
| 目录 | `DAO_MEMORY_LEDGER_PATH=<tmp>/as_dir`（目录） | exit 1、stdout 空、stderr 精确 `dsh: MCP startup failed: configured ledger path is not an openable database file\n`、不含路径/哨兵 |
| 不可打开文件 1 | 损坏的非 SQLite 文件（含哨兵正文） | 同上；不泄露文件内容与路径 |
| 不可打开文件 2 | 已存在文件 `chmod 000` | 同上；不泄露路径 |
| 父目录不可用 1 | 父路径为普通文件（`blocker/nested/ledger.sqlite`） | 同上；不泄露路径 |
| 父目录不可用 2 | 字面不存在且不可创建父目录（`/v25r-no-such-parent-<pid>/ledger.sqlite`） | 同上；不泄露路径 |
| 观察 | 可写路径下父目录不存在（`<tmp>/auto_created/nested/ledger.sqlite`） | `Ledger::open` 按既有行为自动创建父目录并成功启动（exit 0、stdout 为空、stderr 空、SQLite 文件生成）；这是既有账本打开语义，不属“不可打开路径”错误路径 |

源码 `src/bin/dao-mcp.rs:16-24` 将文件账本打开错误统一映射为固定文案，`:46` 仅输出 `dsh: MCP startup failed: {error}`。`tests/mcp_protocol.rs:586,612` 两个回归测试已断言固定文案与 stderr 不含配置的绝对路径。

### R2.4 上轮通过项回归 — 通过（exit 0）

- 六工具同源无第 7 工具：`tools/list` 6 项逐项等于 `registry.tool_spec(name).to_json()` 与 `all_twelve_tool_specs()`；`dao_memory_trace` 与 5 个 `expand_*` 不在列表且 MCP 调用返回 `unknown tool`；`registered=12/exposed=7`、`p2_gate=None`；共享 registry 调用 P2 返回 `MEMORY_DISABLED`；`toolsEnabled=false` MCP 调用返回 `MEMORY_DISABLED:`。
- 1MiB 边界：精确 1,048,576B 接受、1,048,577B 返回 `-32600 Request too large`、下一帧 ping 正常；超限无尾换行 EOF 返回单条错误并 exit 0、不泄露载荷。
- 非 UTF-8：三种形态 3×`-32700` + 3 条 stderr，连接继续；深嵌套/巨大数字 `-32700` 不崩。
- CRLF：`\r\n` 帧、末行仅 `\r` EOF、末行无换行均正确响应；空 stdin exit 0。
- 26 帧流水线：响应 26 条、`id` 1..26 严格对应、各类型形状正确。
- 4 线程：`probe_four_threads_keep_frames_uninterleaved` 4 线程各 26 帧无交错、id 顺序、stderr 空；黑盒 4 进程并发同样通过。
- stdout 逐字节纯净：所有 stdout 行均为合法 JSON-RPC 2.0 对象（无 BOM/空行/CR/诊断/哨兵）；畸形/非 UTF-8/超限诊断只走固定 stderr 文案；broken pipe exit 0。
- 参数/投影/scope/冷检索/配置/remember-forget 等原探针 7 项继续全过（`probe-t25.log` 8/8 含新增握手状态测试）。

### R2.5 测试自数、门禁、零新依赖/零新码 — 通过（exit 0）

```text
cargo check --workspace --all-targets --locked：exit 0，无 warning/error
cargo test --workspace --locked：433 passed / 0 failed / 1 ignored（60 suites）
cargo test --workspace --all-features --locked：441 passed / 0 failed / 1 ignored（60 suites）
基线 default 405 行（404+1 ignored）→ final 434 行（433+1）：added=29 removed=0
基线 all-features 413 行（412+1 ignored）→ final 441 passed +1 ignored：+29
新增分布：mcp_config.rs 6、mcp_protocol.rs 10、mcp_tools.rs 13（#[test] 实数一致）
新增 2 个回归：tests/mcp_protocol.rs:127 handshake_state_machine_requires_successful_initialize；
            tests/mcp_protocol.rs:612 binary_directory_ledger_path_does_not_echo_absolute_path
            （:586 binary_reports_startup_failure_on_stderr_only 同步加强路径脱敏断言）
既有测试修改/删除：0；补丁删除行 0
```

门禁逐项 exit 0：`check-deps.py`（tier1=16/tier2=60/tier3=16 MATCH）；`check-unsafe.sh`（7/7 forbid，token 0）；`check-spdx-headers.py`（149/149）；`check-license-policy.py`（67 包全允许）；`test-license-policy.sh`（正负向）；`cargo deny`（advisories/bans/licenses/sources 全 ok）；`cargo audit --no-fetch`（67 依赖，无漏洞）。

边界核对：`Cargo.lock`/`deny.toml`/`error.rs` 与 T-I24 链逐字节相同；`Cargo.toml` 仅新增 `[[bin]]`；无新 crate/feature；新源码无 `unsafe/panic!/unwrap(/expect(/dbg!/println!/eprintln!/log::`；新稳定错误码 0；仅既有固定 stderr 诊断 3 条 + 启动失败 1 条。新增回归测试断言抽查：`handshake_state_machine_requires_successful_initialize`（状态标志、通知错误帧、失败重试、重复初始化、无 id initialize、未知版本协商，**强**）；`binary_directory_ledger_path_does_not_echo_absolute_path`（目录路径 exit 1、stdout 空、固定文案、断言 stderr 不含目录绝对路径，**强**）；`binary_reports_startup_failure_on_stderr_only`（父路径为文件、固定文案、不含路径，**强**）。

## R3. 发现状态与遗留

| 编号 | 原级别 | 复审结论 | 说明 |
|---|---|---|---|
| F-01 | 中 | **关闭** | 握手状态机已改为仅成功 `initialize` 置位；通知前置返回 `-32002 id=null` 且状态不变；重复 initialize `-32600 Server already initialized`；失败可重试；无 `id` initialize 不改状态；黑盒全路径 + Rust 状态标志探针 + 新增回归测试均通过 |
| F-02 | 低 | **关闭** | 目录/损坏/无权限/父路径为文件/父目录不可创建五类全部 exit 1、stdout 空、固定脱敏文案、无绝对路径/正文/凭据；新增回归测试与独立五类复测通过 |
| O-R1 | 信息 | 记录 | 可写路径下父目录不存在时仍按既有 `Ledger::open` 行为自动创建目录并成功启动（exit 0）；仅“不可创建/不可打开”的父目录路径进入 F-02 错误路径。若后续要求“任何缺失父目录必须失败”，需另立接口任务；不影响本次 F-02 关闭 |
| O-R2 | 信息 | 记录 | 握手前 `notifications/initialized` 现在返回一条 `id=null` 的 `-32002` 错误帧，握手后通知无响应；此为整改声明的协议口径（与上轮 F-01 修复要求一致） |
| O-R3 | 信息 | 记录 | F-02 将所有账本打开错误统一映射为固定文案，隐藏底层 SQLite 细节（含权限/损坏原因）；满足脱敏要求，排障时需由操作者从配置路径核实 |

未覆盖项与本报告前文 §6 相同：Windows、真实 MCP 客户端、真实 DSH 宿主/launcher、真实冷 SQLite/embedding/向量接线、panic 注入与性能压测均未在本次复审新增覆盖（本次为限定 + 回归复审）。

## R4. 下一步

1. T-V25 复审结论为 **PASS**，F-01/F-02 关闭；T-I25 可进入 T-G20 治理复核/用户实测验收。
2. 无需退回实现方修复；O-R1（可写缺失父目录自动创建）如与用户预期不符，另行立任务处理。
3. 未覆盖项由后续 Windows/宿主/冷索引装配任务承接。

[Context: 约 82%｜状态摘要：T-V25 复审完成，PASS；F-01/F-02 均关闭；新补丁 a7af5c40… 取件/链正反重放/433-441 测试/新增 29/门禁全过；黑盒 213 断言全过、Rust 探针 8/8；F-02 五类启动失败均固定脱敏文案且无路径；仅记录 O-R1 可写缺失父目录自动创建。报告已追加复审段，证据落盘 `verification/T-V25R-evidence/`。] 【外部历史】
