# T-I17 — sidecar 运行时与 IPC 协议

> **边界更新（2026-12-21）**：本文 T-I17 交付时点的“未引入 N-API/不引入 N-API”约束仅描述当时范围；
> 2026-12-21 新增独立 N-API 适配层 `crates/adapters/dao-napi` 作为 DSH 主路径，sidecar/独立形态保留。
> 同日后继 T-I25 扩展使 MCP 支持现代 `2026-07-28` + legacy 协商并默认投影 12 工具（P2 可关闭为
> 7 工具）；本文中“MCP 6 工具/T-I25 未改”仅描述 T-I17 交付时点。
> 见 `napi-integration.md`、`mcp-tools.md` 与 `build-and-release.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I17 sidecar JSON-RPC 协议与可执行体（责任角色：后端） |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12(`f67907e8…`) → T-I16 → T-L03 v4(`8ea044d5…`) → T-I14(`650d533f…`) → T-I15(`aa9692e6…`) → T-I23(`74e18c59…`) → T-I24(`11ecf0a9…`) → T-I25(`a7af5c40…`)；**本行为 T-I17 补丁应用基线（止于 T-I25，T-I13/T-I18 为其后链），当前 8 成员发布链见 `license-provenance.md` 基线起点** |
| 唯一主交付物（总任务卡原名） | `deliveries/T-I17/T-I17-sidecar-rpc.patch` 【外部历史】 |
| 本链交付文件名（用户指定） | `deliveries/T-I17/T-I17-sidecar-ipc.patch`（同内容补丁；说明文档 `sidecar-ipc.md`） 【外部历史】 |
| 变更范围 | 实现 `crates/adapters/dao-ipc-protocol`（协议/帧/能力 token/随机源）与 `crates/adapters/dao-plugin-sidecar`（可执行体/服务装配/传输/生命周期），新增测试与本说明；修改两 crate 的 `Cargo.toml` 与 `Cargo.lock`（仅工作区内部依赖边与既有 `serde_json` 直连，**零新增外部 crate**）；不修改 `dao-core`/`dao-config`/`dao-memory`/`dao-substrate`/`dao-mcp` 行为 |
| 结论 | 自检通过：协议版本、能力 token 拒绝顺序、半包/粘包/超长/脏帧/并发/断连/重启、单实例锁、TCP 令牌错误/缺失/重放、权限位、错误码映射、默认与 all-features 全量测试、deps/unsafe/SPDX/license/deny/audit 均有原始日志；**独立验证归 T-V17，本文件不构成独立验证结论**；Windows 实机未测、真实 DSH 插件未接，详见 §9 |

> 本文件随补丁写入仓库 `docs/rust-rewrite/sidecar-ipc.md`；交付目录保留同名副本。

---

## 0. 任务卡七项工件（原文对应）

1. **目标**：实现版本化 JSON-RPC 契约与 sidecar 可执行体，统一服务插件形态、独立本地 RPC 与 MCP 集成边界；含协议版本、取消、能力 token 验证与拒绝顺序、请求/大小/并发上限、统一错误信封、生命周期监督与单写者锁。
2. **输入**：T-C01（§3.2/§6.3/§8.3、ADR-001 四入口）、基线链 T-I10/T-I11/T-I12/T-I14/T-I15/T-I16/T-I23/T-I24/T-I25 交付环境；历史非官方 TS 包快照 `rust-kernel-contract.spec.ts`（ADR-001 契约骨架，只读参照）、`dao-memory-mcp`/UI 协议相关 spec（只读参照）。
3. **依赖**：T-I10、T-I11、T-I12、T-I14、T-I15、T-I16、T-I23、T-I24（本链已叠加 T-I25）；未引入 tokio/N-API/新 crate。
4. **允许操作**：仅后端实现/协议定义/测试/补丁；同步核心无 tokio；不引入 N-API；按补丁交付；不改主仓库根、不合并、不建分支/PR。
5. **验收条件**：见 §1 逐条对照（协议版本/错误码/能力 token 拒绝顺序与不提交、生命周期/单写者锁/输出规则、独立启动覆盖 admin/召回/工具/配置/状态方法、有界队列与关停、依赖/unsafe/上限、与 T-I20 兼容口径、不替代 T-I25、补丁干净与手工步骤、独立验证 T-V17）。
6. **唯一主交付物**：`deliveries/T-I17/T-I17-sidecar-ipc.patch`（本链按用户指定命名；`sidecar-ipc.md` 为随附说明/七项工件）。 【外部历史】
7. **责任角色**：`dsh-backend`。

---

## 1. 验收条件对照（自检口径）

| 卡内验收项 | 落地与自检证据（详见 `deliveries/T-I17/evidence/`） 【外部历史】 |
|---|---|
| 1. JSON-RPC DTO/方法/版本协商/取消/大小与并发上限/错误信封/能力 token（签名+过期+scope）及拒绝顺序全部有测试；被拒绝/取消调用不得提交 | `dao-ipc-protocol` 26 个单测（SHA-256/HMAC 向量、帧半包/粘包/超长、JSON-RPC 信封、随机源 fail-closed、能力 token 签名/过期/scope/拒绝顺序/提交回调不触发）；`dao-plugin-sidecar` 7 组服务测试与 9 组服务循环测试（`tests/service_methods.rs`、`tests/server_transport.rs`，含“完整帧+下一帧半包不阻塞”回归）；二进制黑盒 `tests/binary_lifecycle.rs` 校验仅合法 `write_facet` 在账本产生 1 条 ingest、断连（5/20 个排队写）0 条 ingest、空载 CPU 不空转、其余拒绝/取消/过期/跨 scope/篡改均 0 条 |
| 2. 生命周期：stdin/管道 EOF、父进程退出/强杀、优雅关停、孤儿回收设计、单写者锁第二实例拒绝、stdout/stderr 规则 | `tests/binary_lifecycle.rs`：`--watch-stdin` EOF 退出、`--parent-pid` 已死亡退出、`kill()` 后同路径重启清理陈旧 socket、双实例第二个非零退出且 stderr 含 `already running`（无私有路径）；`tests/server_transport.rs` 覆盖 RPC `shutdown` 后退出并停止 accept、`idle_timeout`；stdout 为空、stderr 无正文/凭据/绝对路径断言；MCP stdout 仅协议帧由 T-I25 既有测试保持（本卡未改 `dao-mcp`） |
| 3. sidecar 可独立启动并覆盖 admin/召回/工具/配置/状态方法；有界队列/关停测试；依赖/unsafe 符合上限 | 方法表见 §4：`status/get`、`config/get`、`tools/list`、`tools/call`、`recall/assemble_context`、`recall/awaken`、`admin/capability/*`、`admin/p2/status`、ADR 四入口；`tests/server_transport.rs` 覆盖队列上界（`MEMORY_QUEUE_FULL`）、超时、取消、最大连接、响应大小上限；`scripts/check-deps.py`、`scripts/check-unsafe.sh` 日志 |
| 4. 与 T-I20 的版本化 RPC 兼容口径一致；不替代 T-I25 MCP 6 工具 | 协议名 `dsh-dao-sidecar`、版本 `1.0`、`protocolVersion` 字段与 JSON-RPC 2.0 信封、`{ok,...}`/错误信封约定见 §4.3/§4.9；T-I25 `dao-mcp` 六工具未改，sidecar 的 `tools/*` 只复用 T-I24 注册表且 MCP 仍是独立 stdio 服务 |
| 5. 补丁干净可应用 + 手工步骤；独立验证 T-V17 通过 | 正向/反向 `git apply --check/--apply` 日志；手工步骤见 §10；**T-V17 独立验证由 dsh-test-engineer 执行，本交付不宣称已通过** |

---

## 2. 模块与职责

| 文件 | 职责 |
|---|---|
| `crates/adapters/dao-ipc-protocol/src/lib.rs` | 协议名/版本常量、方法清单、ADR 四入口常量、严格版本协商 |
| `.../error.rs` | JSON-RPC 2.0 标准错误码 + `-32000`/`-32002`，拒绝码/领域码统一信封；不新增稳定错误码；错误不回显 detail |
| `.../frame.rs` | 换行分隔有界帧读写：半包、粘包、`\r\n`、超长丢弃到换行、EOF |
| `.../jsonrpc.rs` | 请求/通知/无效信封解析；可选 `protocolVersion`/`timeoutMs`；响应构造 |
| `.../crypto.rs` | 纯 Rust SHA-256、HMAC-SHA256、hex、常数时间比较（FIPS 180-4 / RFC 2104 向量测试） |
| `.../random.rs` | 系统随机源：Unix `/dev/urandom`（失败 fail-closed）；非 Unix `RandomState`（OS 播种）std 回退 |
| `.../capability.rs` | ADR-001 能力 token 签发/验签/过期/scope、固定拒绝顺序、仅授权后提交 |
| `dao-plugin-sidecar/src/lib.rs` | 库导出与 `#![forbid(unsafe_code)]` |
| `.../config.rs` | CLI/环境配置、传输选择、TCP 仅 127.0.0.1 校验、路径与上限默认值 |
| `.../runtime.rs` | 运行时目录/socket/令牌/锁文件权限；单实例 OS 文件锁 + 进程内登记；令牌文件原子写入 `0600`；清理守卫 |
| `.../transport.rs` | Unix socket / 127.0.0.1 TCP 监听与统一流抽象 |
| `.../auth.rs` | TCP 一次性令牌握手（客户端 nonce + 服务端 nonce + HMAC proof），重放拒绝；令牌文件解析 |
| `.../service.rs` | 记忆核心装配（`MemoryToolRegistry`/`MemoryService`/`CapabilityRegistry`）与协议方法映射 |
| `.../server.rs` | 多连接 I/O 线程、有界队列、单核心线程串行执行、超时/取消、断连、关停、握手入口 |
| `.../client.rs` | 同步客户端（Unix 直连/TCP 令牌握手），供 T-I18/T-I19 与测试使用 |
| `.../main.rs` | 可执行体入口：锁 → 配置/账本装配 → 绑定 → 控制监听（stdin/父 PID）→ 服务循环 → 清理 |

---

## 3. 传输层与威胁模型

### 3.1 Unix 文件系统 socket（主用）

- 使用 `std::os::unix::net::UnixListener/UnixStream`；路径由 CLI/环境配置给定（默认 `$DSH_HOME/run/dao-sidecar.sock`）。
- 权限：sidecar 新建的运行时目录 `0700`、socket `0600`、锁文件 `0600`、令牌文件（TCP）`0600`。已存在的目录不擅自 `chmod`（避免误改 `/tmp` 等父目录）；部署应给 sidecar 指定专用的 owner-only 目录。
  - 说明：任务口径写作「权限 `0600` 目录+socket」。Linux 目录若为 `0600` 缺少 owner 执行位，无法在其内创建或遍历 socket，服务不可用；因此实现为**新建目录 `0700`（owner 读/写/执行，组与其他用户 0 权限）+ socket `0600`**，并在测试中断言权限位（新建目录 `0700`、socket `0600`、锁/令牌 `0600`）。
- 同用户进程可连接；其他本地用户被目录/socket 权限拒绝（假定无 root 或 ACL 旁路）。

### 3.2 127.0.0.1 回环 TCP + 一次性令牌（Windows/跨平台回退）

- 绑定地址只允许 `127.0.0.1:PORT`（校验 `ip() == 127.0.0.1` 且绑定后复核 `local_addr`）；`0.0.0.0`、非回环地址与主机名均拒绝。
- 令牌：256 bit 系统随机，64 个十六进制字符；**Unix 读取 `/dev/urandom`（失败 fail-closed）**；非 Unix 使用 `std` 可得方案：`std::collections::hash_map::RandomState`（标准库内部由操作系统随机源播种）对多组独立状态 + 计数器 + 时间/进程 id 做 SipHash 采样拼接 32 字节，不引入 `unsafe`/FFI/新 crate；Windows 实机质量与行为归 T-V30 实测（见 §9）。
- **随机源 fail-closed（T-V17 F-02 修复）**：握手服务端 nonce 必须来自系统随机源；任何随机源失败都拒绝握手（返回既有 `ok:false`/`authentication failed` 并断开；不新增错误码）且不消耗令牌，绝不使用零值/常量回退。启动期能力密钥与 TCP 令牌生成同样传播随机源错误并拒绝启动。故障注入单测覆盖握手随机源失败与随机源辅助函数失败。
- 令牌文件：JSON `{"token":"<64hex>","address":"127.0.0.1:<port>","protocolVersion":"1.0"}`，临时文件 `0600` 写入后 rename，最终权限 `0600`；关停时删除（崩溃残留由下一实例覆盖）。
- 握手帧（换行分隔 JSON，必须在任何 JSON-RPC 帧之前）：
  - 客户端 → `{"type":"dao-sidecar-handshake","token":"<64hex>","nonce":"<8..128 字母数字/-_>"}`
  - 服务端成功 → `{"type":"dao-sidecar-handshake-result","ok":true,"nonce":"<32hex>","proof":"<hex HMAC-SHA256(token, 'dao-sidecar-handshake:'+clientNonce+':'+serverNonce)>"}`
  - 失败 → `{"type":"dao-sidecar-handshake-result","ok":false,"error":"authentication failed" | "token already used" | "invalid handshake"}` 并断开。
- 令牌一次性：首次成功握手后立即作废；缺失/错误令牌不消耗；重放（第二连接同令牌）拒绝。客户端校验服务端 proof（证明服务端持有同一令牌）；nonce 防止固定握手帧重放。

### 3.3 威胁模型（明确不夸大）

- **同机其他用户可连接 127.0.0.1**：回环端口对本机所有本地用户可达；**令牌文件权限（`0600`）是唯一访问门槛**。若其他本地用户能读取令牌文件（如权限被改、同用户进程、root/管理员、备份/快照泄露），即可完成握手并访问 sidecar；不具备跨用户强认证。
- **无 TLS / 无传输加密**：Unix socket 与 TCP 回环均为明文；本机高权限观察者（root、同用户恶意进程、内核/调试接口）可读取令牌、握手与 JSON-RPC 内容。令牌一次性降低重放窗口，但不提供机密性。
- **同用户恶意进程**：同一 OS 用户下的任何进程可读 `0600` 令牌文件、连接 Unix socket 或以同一用户身份读取本地明文存储；T-I17 不防御同用户提权/恶意软件。
- **能力 token 的定位**：能力 token 用于 ADR-001 跨语言边界的一次调用授权（签名 + 过期 + scope），防止调用方伪造/跨 scope/过期调用；**任何已通过传输层认证的客户端都可调用 `capability/issue` 获取绑定服务端 scope 的令牌**（令牌不替代传输认证，也不替代用户身份认证）。签名密钥为进程启动时的 256 bit 随机密钥，重启即失效、不持久化。
- **本地落盘**：令牌文件为明文（仅短期、一次性）；账本/记忆等明文落盘与无静态加密事实见 T-L02 `SECURITY.md`。
- **不宣称**：不宣称端到端加密、强本机用户隔离责任、绝对安全；风险由使用者自行管理（MIT 免责声明）。

---

## 4. 协议

### 4.1 帧与上限

- 换行分隔 JSON（`\n`；容忍 `\r\n`）；半包跨读缓冲、粘包逐帧处理均支持。
- 默认单帧上限：请求 `1_048_576` 字节（1 MiB），响应 `4_194_304` 字节（4 MiB）；可配置。响应超限替换为 `-32603 Response too large`（保留同 id）。
- 超长请求：返回 `-32600 Request too large` 后断开（不无界累积内存）。
- 脏帧：非法 UTF-8 / 非法 JSON 返回 `-32700 Parse error` 后断开；非法信封（非对象、数组 batch、缺/错 `jsonrpc`、method 非字符串、非法 id 类型）返回 `-32600` 后断开。
- **完整帧与下一帧半包（R-01 修复）**：只要存在已完成但未分发的帧（`pending` 非空），读取就使用 1ms 有界短超时轮询；该超时**与缓冲区是否有下一帧半包无关**——超时即分发已完成帧，第一帧响应在有界时间内返回，不会因下一帧半包无限期阻塞；半包字节保留在缓冲区等待补齐，补齐后正常解析。存在未分发完整帧且对端 EOF 时仍按断连取消语义丢弃/取消（不提交）；对端在收到第一帧响应后 EOF 则丢弃未完成尾帧并关闭连接。
- **空闲不忙等**：`pending` 为空时读取恢复阻塞（无超时）；主循环以 `recv_timeout(50ms)` 等待工作，accept 循环 `sleep(10ms)`；空载 CPU 断言见 `binary_lifecycle::idle_server_cpu_does_not_spin`（400ms 窗口 ≤10 ticks）。
- 通知（省略 `id`）：永不产生响应帧；`$/cancelRequest`/`notifications/cancelled` 用于取消目标请求 id；其余通知忽略。畸形的通知（如非法 `timeoutMs`/`protocolVersion` 或非法信封）同样不回包，只在 stderr 记录类别；非致命畸形通知保持连接，致命信封错误断开。
- 断连：连接 EOF/错误时**立即**取消该连接所有排队/未开始执行的请求（取消令牌在 writer join 之前设置，同批缓冲请求在检测到 EOF 时直接丢弃不入队），不提交；清理连接注册；其他连接继续服务。连接读取在分发前用 1ms 短超时确认是否紧跟 EOF/更多帧，确保“发送一批写后立刻断开”不会误提交。

### 4.2 请求/响应信封

- 请求：`{"jsonrpc":"2.0","id":<string|number|null>,"method":"...","params":{...}?,"protocolVersion":"1.0"?,"timeoutMs":<正整数>?}`
  - `protocolVersion` 可选；出现时必须是受支持版本，否则 `-32602` 并返回受支持列表。
  - `timeoutMs` 可选；排队等待/开始执行前超过截止时间返回 `-32000 "Request timed out"`（不提交）。
- 成功响应：`{"jsonrpc":"2.0","id":<同请求 id>,"result":{...}}`
- 错误响应：`{"jsonrpc":"2.0","id":<同请求 id 或 null>,"error":{"code":<i64>,"message":"...","data":{...}?}}`

### 4.3 版本协商与初始化

- 常量：协议名 `dsh-dao-sidecar`，版本 `1.0`（`dao_ipc_protocol::PROTOCOL_VERSION` / `PROTOCOL_NAME`）。
- 连接必须先 `initialize`（`ping` 可在未初始化时调用）；其他方法在初始化前返回 `-32002 Server not initialized`。
- `initialize` 参数：`{"protocolVersion":"1.0","clientInfo":{...}?}`；不支持版本返回 `-32602`，`data.supportedProtocolVersions=["1.0"]`，连接保持未初始化；同连接二次 `initialize` 返回 `-32600`。
- 结果：`{"protocol","protocolVersion","serverVersion","methods","adrEntries","limits":{maxRequestBytes,maxResponseBytes,queueCapacity,maxConnections,requestTimeoutMs}}`。
- **T-I20 兼容口径**：T-I20 的版本化 DTO/RPC 客户端使用同一 `protocolVersion: "1.0"` 字段与 JSON-RPC 2.0 信封/错误 `data.code` 约定；保持 30 个 UI Remote 方法签名与 `{ok,...}` 信封属 T-I20 自身职责，sidecar 提供基础 admin/召回/工具/配置/状态/ADR 方法，不把 UI 专有 DTO 写死进 sidecar。

### 4.4 方法清单

| 方法 | 参数（对象） | 结果/说明 |
|---|---|---|
| `initialize` | `protocolVersion` 必填、`clientInfo` 可选 | 见 §4.3 |
| `ping` | 无 | `{"pong":true,"protocolVersion":"1.0"}` |
| `shutdown` | 无 | 返回 `{"ok":true}` 后优雅关停（需已初始化） |
| `status/get` | 无 | 协议/版本/传输/pid/uptime/scope/记忆与配置摘要/上限/指标；不含私有路径或凭据 |
| `config/get` | 无 | `loaded`/`configVersion`/插件名列表/`dao-memory` 安全字段子集；不含路径、凭据、正文 |
| `capability/issue` | `scope` 可选（对象或规范串）、`expiresInMs` 可选（1..=86400000，默认 60000） | 签发绑定服务端 scope 的 ADR 能力 token：`{"token","expiresAt","scope","protocolVersion"}`；scope 不匹配返回 `MEMORY_SCOPE_DENIED`（既有码） |
| `recall/assemble_context` | `zones{p0..p4?:[string]}`、`budgets{p0..p4?:u64}`、`maxTotalTokens?` | 复用 `assemble_context`，返回 `text/tokens/withinBudget/sections` |
| `recall/awaken` | `trigger{event?,actionTerms?,candidates?}` | 复用 `MemoryService::awaken`，返回 `items` |
| `tools/list` | 无 | 当前暴露工具 schema（`tools`）、`registeredCount`、`exposedCount`（复用 T-I24 注册表；P2 默认关闭不暴露） |
| `tools/call` | `name`、`arguments?`、`sessionId?`、`stage?` | 复用 `MemoryToolRegistry::invoke`；成功 `{"content":[{type:"text",text}],"isError":false}`；错误走统一错误信封（`MEMORY_*`） |
| `admin/capability/grant` | `sessionId`、`actions:["read"|"write"|"trace"]` | 替换 Session 显式决定，返回 `grant` |
| `admin/capability/revoke` | `sessionId` | 清空动作（完全拒绝），返回 `grant` |
| `admin/capability/release` | `sessionId` | 删除显式决定回落默认，返回 `released` |
| `admin/capability/list` | 无 | 按插入顺序返回显式决定 `grants` |
| `admin/capability/check` | `sessionId`、`action` | `{"allowed":bool}` |
| `admin/p2/status` | 无 | P2 计数状态；`p2Enabled=false` 返回既有 `MEMORY_DISABLED` |
| `write_facet`（ADR） | `token`、`scope`、`cancelled?`、`body`、`subjectId`、`facetId`、`sourceRef`、`changeReason`、可选 `objectType/space/lang/subjectLabel/facetLabel/sessionId` | 通过 ADR 守卫后经共享 `dao_memory_remember` 入队候选（仅接受调用提交一次），返回 `{"ok":true,"entry":"write_facet","tokenId","result"}` |
| `assemble_context`（ADR） | `token`、`scope`、`cancelled?` + 上下文装配参数 | 通过 ADR 守卫后装配，返回 `{"ok":true,"entry","tokenId","value":{...}}` |
| `awaken`（ADR） | `token`、`scope`、`cancelled?`、`trigger?` | 通过 ADR 守卫后唤醒，返回 `{"ok":true,"entry","tokenId","value":{"items":[...]}}` |
| `check_capability`（ADR） | `token`、`scope`、`cancelled?` | 通过守卫后返回 `{"ok":true,"entry","tokenId","value":{"tokenId","expiresAt","scope"}}` |
| `$/cancelRequest` / `notifications/cancelled` | 通知：`{"id":<目标请求 id>}` 或 `{"requestId":...}` | 无响应；排队中/执行前目标请求返回 `CALL_CANCELLED` |
| `notifications/initialized` | 通知 | 无响应（忽略） |

### 4.5 取消、超时、背压与并发上限

- **取消**：目标请求在本连接排队或尚未开始执行时，`$/cancelRequest` 或断连将其取消并返回 `CALL_CANCELLED`，处理器不运行、不提交。ADR 调用还额外支持 `cancelled` 参数（契约骨架语义），并在提交前再次检查取消信号；被拒绝/取消的调用不触发提交回调。**断连时队列中未开始执行的写一律不提交**（`tests/binary_lifecycle.rs::disconnect_cancels_queued_writes_without_ledger_commit` 发送 5/20 个合法写后立即断开，账本 0 行）。
- **执行中与事务边界**：已进入处理器执行的同步调用不可抢占（保留限制）；写路径（`write_facet` → `dao_memory_remember` → 账本入队）在事务内完成，**要么完整提交要么完整回滚，绝不半提交**；处理器在提交前仍检查取消令牌，取消到达则返回 `CALL_CANCELLED` 且不进入事务。
- **超时**：请求可带 `timeoutMs`（或使用服务默认 `--timeout-ms`）；在出队执行前检查截止时间，超时返回 `-32000 "Request timed out"` 且不提交。同步核心在处理器开始执行后不可安全抢占，故超时语义为**排队/开始前截止**；已在执行的有界同步处理器会运行完毕（ADR 写提交前仍检查取消）。
- **并发上限/背压**：`maxConnections` 限制同时连接数（超限立即关闭）；`queueCapacity` 为有界请求队列（`try_send`，满时立即返回 `-32000` + `data.code="MEMORY_QUEUE_FULL"`，不阻塞连接线程）；响应通道容量受在途请求数约束。业务核心在单一线程串行执行（`ToolStore` 等既有 trait 对象非 `Send`，且与账本单写者一致；不引入 `unsafe`/新 crate/改他人接口）；多连接可并发提交，响应按 `id` 对应，连接 I/O 线程独立。
- **请求/帧大小**：请求帧受 `maxRequestBytes` 限制；响应帧受 `maxResponseBytes` 限制；工具/召回输出本身亦有 T-I24/T-I14 既有界。

### 4.6 能力 token 与 ADR-001 拒绝顺序

- 格式：`v1.<hex(payload_json)>.<hex(hmac_sha256)>`；payload `{"id","exp","scope"}`；签名密钥 256 bit 系统随机（进程内）。验签用常数时间比较。
- **校验顺序（T-V17 F-04 修复）**：版本/初始化（handler 层）→ 方法/授权（token/scope/过期/取消拒绝）→ 参数校验。畸形 `scope`/`cancelled` 只做宽松提取，不得抢占 ADR-001 拒绝码（坏令牌 + 畸形 scope → `CAPABILITY_MISSING`；有效令牌 + 畸形 scope → `CAPABILITY_SCOPE_DENIED`；授权通过后才对非法 `cancelled` 类型返回 `-32602`）。
- 拒绝顺序固定（契约 §6.3）：
  1. `CALL_CANCELLED`（`cancelled=true` 或取消信号）
  2. `CAPABILITY_MISSING`（无 token、空 token、格式错误、签名不匹配、未知 id）
  3. `CAPABILITY_EXPIRED`（`exp <= now_ms`）
  4. `CAPABILITY_SCOPE_DENIED`（调用 scope 缺失或不等于 token scope）
- 仅授权通过后执行入口并允许提交（`write_facet` 仅一次入队候选；无重复提交）。
- 错误码不新增：四个拒绝码均属契约 §6.3 既有词汇，放在 `error.data.code`（同时 `error.message` 为同串，`error.code = -32000`）。

### 4.7 错误码映射（统一错误信封）

| 场景 | `error.code` | `error.data.code` |
|---|---|---|
| 非法 UTF-8/JSON（脏帧，断连） | `-32700` | — |
| 非法信封/过短/超长请求（断连） | `-32600` | — |
| 未知方法 | `-32601` | — |
| 参数非法 / 不支持的协议版本 | `-32602` | `MEMORY_INPUT_INVALID` / `supportedProtocolVersions` 列表 |
| 内部错误 / 响应超限 | `-32603` | — |
| 未初始化（除 `ping`/`initialize`） | `-32002` | — |
| 队列满 | `-32000` | `MEMORY_QUEUE_FULL`（§6.1 既有） |
| 请求超时 | `-32000` | —（message `Request timed out`） |
| ADR 拒绝 | `-32000` | `CALL_CANCELLED` / `CAPABILITY_MISSING` / `CAPABILITY_EXPIRED` / `CAPABILITY_SCOPE_DENIED`（§6.3 既有） |
| 记忆/工具/管理领域错误 | `-32000` | 既有 `MEMORY_*`（§6.1），可带 `violations`（治理拒绝码）；不回显 detail/正文/路径 |
| 配置 scope 不匹配签发 | `-32000` | `MEMORY_SCOPE_DENIED`（§6.1 既有） |

**新增稳定错误码：0 个**；无 §6.6 登记建议。JSON-RPC 实现定义码仅使用标准 `-32000`/`-32002`（`-32002` 与 T-I25 MCP 实现一致）。

### 4.8 日志与输出规则

- sidecar 二进制 stdout 始终为空；诊断只写 stderr，内容限事件类别/错误种类（如 `sidecar: malformed JSON frame`），**不记录参数、正文、凭据、令牌、绝对私有路径**；协议错误响应只含稳定码/字段名，不回显 detail。
- MCP 仍走 T-I25 的 `dao-mcp`/`dao-standalone mcp`（stdio stdout 仅协议帧）；本卡未改 MCP 行为，当前现代协议与 12 工具投影见 `mcp-tools.md`。

### 4.9 与 T-I25 / T-I20 / T-I18 边界

- 不替代 T-I25：交付时 MCP 6 工具与 `dao-mcp` 未改；后续已升级为现代协议 + 共享注册表 12 工具投影；sidecar `tools/*` 仍是共享 T-I24 注册表的 RPC 投影。
- T-I20：使用本协议版本字段/信封；UI 30 方法签名与 `{ok,value}`/`{ok:false,code}` 信封由 T-I20 适配层保持；不承诺字节级相等。
- T-I18：可复用 `SidecarConfig`/`SidecarService`/`SidecarClient` 与相同 `PROTOCOL_VERSION`；本卡不改 `dao-standalone`（仍为 T-I10 骨架）。

---

## 5. 单实例锁、生命周期与孤儿回收

- **单实例锁**：`<runtime-dir>/dao-sidecar.lock`，`OpenOptions` 创建/打开后 `File::try_lock()`（OS 文件锁，进程退出/崩溃自动释放）+ 进程内 `HashSet` 登记；第二实例立即返回 `AlreadyRunning`（非零退出，stderr `sidecar: startup failed: already running (single instance lock held)`）。锁文件保留以避免 unlink 竞争，权限 `0600`。
- **启动顺序**：解析/校验配置 → 获取单实例锁 → 加载严格 JSON 配置（T-I16）/打开账本或内存账本 → 生成随机能力密钥 → 绑定传输（Unix 清理残留 socket 并设权限；TCP 绑定 127.0.0.1 并原子写 `0600` 令牌文件）→ 启动控制监听 → 服务循环。
- **正常关停**：
  - RPC `shutdown`（先确认响应已写出，再停止 accept、取消队列中未执行请求（`CALL_CANCELLED`，不提交）、关闭连接、join 线程）；
  - `--watch-stdin` 且 stdin EOF/错误；
  - `--parent-pid <pid>` 在 Linux 通过 `/proc/<pid>` 监测父进程消失（非 Linux 不引入 FFI/unsafe，依赖 stdin EOF/父进程关闭管道；Windows 设计见下）；
  - `--idle-timeout-ms` 无连接且空闲超时。
  - 清理：删除 socket 与令牌文件，释放锁；退出码 0。
- **强杀/崩溃**：进程 `kill -9` 或异常退出时 OS 释放文件锁；残留 socket/令牌文件由下一个成功取得锁的实例清理/覆盖；不产生子进程或后台守护进程（sidecar 不 fork/spawn 子进程），无孤儿进程。
- **Windows 孤儿回收设计（未实机验证，归 T-V30）**：父进程持有 sidecar stdin 管道并在退出时关闭（sidecar `--watch-stdin` 读到 EOF 即退出）；父进程可持有子进程句柄并在自身退出时终止子进程（由 T-I19 适配层实现）；sidecar 本身不创建子进程；不引入 FFI/unsafe，故不在非 Linux 上查询父 PID。
- **信号**：不引入 `unsafe` 信号处理；默认信号终止进程后依赖锁释放与下实例清理（同“强杀”）。

---

## 6. 配置与 CLI

| 参数/环境变量 | 说明 |
|---|---|
| `--config PATH` / `DSH_DAO_SIDECAR_CONFIG` | T-I16 严格 JSON 配置文档路径（读取 `plugins.dao-memory` 映射 `MemoryCoreConfig`；格式/校验/迁移复用 `dao-config`，无 YAML/JS 求值） |
| `--transport unix\|tcp` / `DSH_DAO_SIDECAR_TRANSPORT` | 传输；默认 Unix 用 `unix`，非 Unix 用 `tcp` |
| `--socket PATH` / `DSH_DAO_SIDECAR_SOCKET` | Unix socket 路径（默认 `$DSH_HOME/run/dao-sidecar.sock`） |
| `--listen 127.0.0.1:PORT` / `DSH_DAO_SIDECAR_LISTEN` | TCP 监听（默认 `127.0.0.1:0`；仅允许回环） |
| `--token-file PATH` / `DSH_DAO_SIDECAR_TOKEN_FILE` | TCP 令牌文件（默认 `$DSH_HOME/run/dao-sidecar.token`） |
| `--lock-file PATH` / `DSH_DAO_SIDECAR_LOCK_FILE` | 单实例锁文件（默认 `$DSH_HOME/run/dao-sidecar.lock`） |
| `--ledger PATH` / `DSH_DAO_SIDECAR_LEDGER` | SQLite 账本路径；缺省为内存账本（仅测试/临时） |
| `--queue-capacity N` | 有界请求队列（默认 64） |
| `--max-connections N` | 最大同时连接（默认 16） |
| `--max-request-bytes N` / `--max-response-bytes N` | 帧上限（默认 1 MiB / 4 MiB） |
| `--timeout-ms N` | 默认请求超时（默认 30000） |
| `--graceful-timeout-ms N` | 关停等待响应写出上限（默认 5000） |
| `--idle-timeout-ms N` | 可选空闲退出（无连接且无请求） |
| `--watch-stdin` / `DSH_DAO_SIDECAR_WATCH_STDIN=1` | stdin EOF 触发关停 |
| `--parent-pid PID` / `DSH_DAO_SIDECAR_PARENT_PID` | Linux 监测父进程退出 |
| `--parent-poll-ms N` | 父进程轮询间隔（默认 200） |

未指定 `--config` 时，默认 `toolsEnabled=true`、scope 取 `DSH_MEMORY_TENANT/WORKSPACE/OWNER`（默认 `local/workspace/host`，与 MCP 默认一致）、`capabilityMode=off`。

---

## 7. 测试矩阵（自检）

| 测试集 | 覆盖 |
|---|---|
| `dao-ipc-protocol` 单测 26 | SHA-256/HMAC 向量、hex/常数时间比较、随机 token、随机源故障 fail-closed、半包/粘包/CRLF/EOF/超长、请求/通知/无效信封（含畸形通知标志）、版本严格匹配、错误信封/拒绝码/领域码、能力 token 签发/篡改/过期/scope/四入口拒绝顺序与提交回调不触发 |
| `dao-plugin-sidecar` 单测 10 | 配置非回环拒绝/CLI 解析、nonce 与 proof、握手随机源故障 fail-closed（不消耗令牌）、transport 绑定、运行时目录/文件权限、单实例锁、令牌文件清理 |
| `tests/service_methods.rs` 7 | 初始化/版本拒绝/未初始化/重复初始化/顶层版本校验、四入口拒绝顺序与不提交、授权先于参数校验（坏令牌/畸形 scope 返回拒绝码）、签发绑定 scope/过期、工具/召回/配置/状态/能力管理/P2 禁用、能力守卫拦截、配置摘要不泄露路径/密钥 |
| `tests/server_transport.rs` 9 | 真服务往返与通知无回包（含畸形通知无响应）、半包/粘包/脏帧/非 UTF-8/超长断连、完整帧+下一帧 1 字节/半包及时响应与 EOF 关闭（R-01 ①②③）、队列满、排队超时、排队取消、最大连接、响应超限、并发多客户端 id 关联、shutdown 后停止 accept、空闲超时 |
| `tests/tcp_auth.rs` 3 | 缺失/错误/格式错误令牌拒绝、有效握手 + proof 校验、重放拒绝、`max global` 随机 256 bit、坏令牌文件拒绝、`0600` 断言 |
| `tests/binary_lifecycle.rs` 7 | 二进制全流程（版本拒绝/签发/拒绝顺序/仅合法提交 1 条 ingest/权限位/清理/输出纯净）、断连排队写不落账（5/20 → 0 行）、畸形通知仅 stderr 且无回包、空载 CPU 不空转（R-01④，400ms ≤10 ticks）、双实例拒绝、强杀后重启恢复、stdin EOF、父 PID 退出、TCP 令牌文件/错误令牌/重放/清理 |

---

## 8. 依赖、`unsafe`、许可与门禁

- **依赖**：零新增外部 crate/feature。`dao-ipc-protocol` 新增对工作区既有 `serde_json = "1.0.157"` 的直连（已在外层依赖计数与白名单中）；`dao-plugin-sidecar` 新增对工作区内部 `dao-config`/`dao-memory` 与既有 `serde_json` 的依赖；`Cargo.lock` 仅更新这两个包的依赖列表，无新包版本。
- **unsafe**：两个 crate 根部 `#![forbid(unsafe_code)]`，全仓 `unsafe` token 为 0。
- **SPDX**：所有新增/修改 `.rs` 首部含 `// SPDX-License-Identifier: MIT` 与 `// Copyright (c) 2026 DSH-DAO`。
- 门禁日志：`scripts/check-deps.py`、`scripts/check-unsafe.sh`、`scripts/check-spdx-headers.py`、`scripts/check-license-policy.py`、`cargo deny --all-features …`、`cargo audit`（见 `deliveries/T-I17/evidence/`）。 【外部历史】

---

## 9. 已知限制与未验证项

1. **Windows 实机未测**：TCP 回环 + 令牌与 `RandomState` std 随机回退仅在 Linux 编译/测试；Windows 权限位、父进程监控（无 `/proc`，依赖 stdin EOF/父进程关闭管道）与实机行为归 T-V30。
2. **真实 DSH 插件未接**：Cordis 薄适配层、sidecar 启动/监督/让出/降级、Remote 桥接属 T-I19/T-I20；本卡只提供库/可执行体/协议与客户端 helper。
3. **业务并发度为 1**：核心处理器单线程串行（既有核心 trait 对象非 `Send`、不可用 `unsafe`）；并发承载通过多连接 I/O、有界队列与连接上限提供，不是多线程并行执行核心。
4. **处理中不可抢占**：请求超时作用于排队/开始前；已进入同步处理器的有界调用会完成（写提交前仍检查取消信号）。
5. **目录权限 `0700`**：如 §3.1 说明，目录需 owner 执行位；未采用不可用的 `0600` 目录。
6. **冷索引/embedding 未接线**：sidecar 复用内存账本与工具注册表，未在 T-I17 连接冷索引/向量/embedding 客户端（T-I18/T-I19 装配）。
7. **独立验证**：本文件与证据均为实现者自检；T-V17 独立验证、T-G17 治理复核待执行。

---

## 10. 手工步骤（应用与运行）

```bash
# 在 T-I10→T-I25 基线上应用（正向/反向均可）
git apply --check T-I17-sidecar-ipc.patch
git apply T-I17-sidecar-ipc.patch
cargo test --workspace --locked
cargo test --workspace --locked --all-features

# 独立启动 Unix socket sidecar（示例）
cat > /tmp/dao-config.json <<'JSON'
{"configVersion":1,"plugins":{"dao-memory":{"toolsEnabled":true,
 "scope":{"tenantId":"t","workspaceId":"w","ownerId":"o"}}}}
JSON
cargo run -p dao-plugin-sidecar -- \
  --config /tmp/dao-config.json \
  --ledger /tmp/dao-ledger.sqlite \
  --socket /tmp/dao-run/sidecar.sock \
  --lock-file /tmp/dao-run/sidecar.lock \
  --watch-stdin

# 反向应用
git apply -R T-I17-sidecar-ipc.patch
```

`Cargo.lock` 已随补丁更新（仅内部包依赖边变化）；不需要新增二进制或手工依赖安装。

---

## 11. 验证证据索引

交付目录 `deliveries/T-I17/evidence/` 保存原始日志：环境版本、正/反向干净 apply 与树对比、协议与 sidecar 测试、全量默认/all-features 测试计数、`cargo metadata --locked`、依赖预算、unsafe、SPDX、license policy、cargo-deny、cargo-audit、权限/令牌/生命周期相关测试输出。独立验证者可按上述命令复跑。 【外部历史】

---

## 12. 测试数量口径（T-V17 F-05 修正）

- 基线 T-I25：默认 433 passed / 0 failed / 1 ignored；all-features 441 passed / 0 failed / 1 ignored。
- T-I17（含 T-V17 复审修复与 R-01 回归后）：默认 **493 passed / 0 failed / 1 ignored / 66 suites**；all-features **501 passed / 0 failed / 1 ignored / 66 suites**（净增 60）。
- 首轮 T-I17 口径更正：**实际新增 54、删除 1 个骨架占位、净增 53**（原报告写的「55/净增 53」不实）；T-V17 复审修复新增 5 个测试（auth 随机源故障注入、random fail-closed、断连 0 落账、畸形通知、ADR 授权顺序）；R-01 回归新增 2 个测试（半包不阻塞 + 空载 CPU）。
- **合计实际新增 61 个测试**：`dao-ipc-protocol` lib 25 个新测试（该文件共 26 个，其中原 `manifest_pins_toolchain_and_links_core` 保留）；`dao-plugin-sidecar` lib 10；`service_methods.rs` 7；`server_transport.rs` 9；`tcp_auth.rs` 3；`binary_lifecycle.rs` 7。
- **删除 1 个骨架占位测试**：`crates/adapters/dao-plugin-sidecar/src/main.rs` 原 `tests::manifest_pins_toolchain_and_links_layers`（仅断言包名、rust-version 与链接 crate 名）。`main.rs` 改为真实可执行入口后该占位测试被集成/库测试与构建检查覆盖，故可删除；`dao-ipc-protocol` 的原清单自检测试保留并扩展。
- 净增：61 新增 − 1 删除 = **60**（433+60=493，441+60=501）。

## 13. T-V17 复审修复记录（F-01..F-05 + R-01）

| 项 | 修复 | 测试/文档 |
|---|---|---|
| F-01 断连取消不生效 | 连接读取在分发前 1ms 探测 EOF/批量帧；EOF 直接丢弃未入队请求；断连时在 writer join 之前立即 `cancel_connection` 设置取消令牌；主循环在调用处理器前检查取消；ADR 写在 `invoke` 前再次检查取消；写事务完整提交/回滚 | `server.rs`、`service.rs`；`binary_lifecycle.rs::disconnect_cancels_queued_writes_without_ledger_commit`（5/20 排队写 → 账本 0 行，10 次重复通过）；文档 §4.1/§4.5 |
| F-02 随机源 fail-open | 握手服务端 nonce 生成失败即拒绝握手且不消耗令牌，删除零值回退；启动期随机源错误传播并拒绝启动；新增故障注入随机源辅助函数 | `auth.rs`、`random.rs`；`handshake_fails_closed_when_random_source_fails`、`random_source_failure_is_fail_closed_without_zero_fallback`；文档 §3.2 |
| F-03 畸形通知回 `id:null` | `ParsedMessage::Invalid` 增加 `is_notification`；通知（无 id）一律不回包，只记 stderr；非致命保持连接，致命断开 | `jsonrpc.rs`、`server.rs`；`server_transport.rs` 畸形通知测试、`binary_lifecycle.rs::malformed_notifications_only_log_to_stderr_without_reply`；文档 §4.1 |
| F-04 畸形 scope/cancelled 抢占拒绝顺序 | ADR 入口先宽松提取 token/scope/cancelled 并授权，授权后才校验字段类型；坏令牌/过期/跨 scope 优先返回 ADR 拒绝码 | `service.rs`；`service_methods.rs::adr_authorization_precedes_parameter_validation`；文档 §4.6 |
| F-05 测试数量表述不实 | 更正首轮实际新增 54、删除 1（说明占位测试与可删原因）、净增 53；加修复 5 与 R-01 2 后合计新增 61、删除 1、净增 60，最终 493/501 | §12 与 `evidence/summary-counts.log` 【外部历史】 |
| R-01 半包阻塞已完成帧 | `pending` 非空时无论缓冲区是否有下一帧半包均使用 1ms 有界短超时轮询，超时即分发已完成帧；空闲时阻塞读不忙等；保留 EOF 未完成尾帧丢弃与断连取消语义 | `server.rs`；`server_transport.rs::complete_frame_with_partial_next_frame_responds_and_eof_closes`（①完整帧+1 字节→第一帧有界响应、②补齐第二帧正常、③完整帧+半帧+EOF 先响应后关闭）；`binary_lifecycle.rs::idle_server_cpu_does_not_spin`（④）；文档 §4.1 |

## 14. 结论与待办

- 本卡实现范围完成，T-V17 FAIL 五项已修复并自检；零新外部依赖、零 `unsafe`、零新增稳定错误码、SPDX 齐。
- 待 T-V17 复审 R-01 与回归（F-01～F-05 已关闭）；待 T-V30 Windows 实测；待 T-I19/T-I20 接入真实插件与 UI；待 T-G17 治理复核。
