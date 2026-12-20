# T-V17 独立验证报告 — T-I17 sidecar 运行时与 IPC 协议

| 项 | 值 |
|---|---|
| 任务卡 | T-V17 T-I17 sidecar 与 IPC 协议独立验证（责任角色：`dsh-test-engineer`；独立于实现者） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `deliveries/T-I17/`：补丁 `T-I17-sidecar-ipc.patch` 290109B / `278a609b3ec1a2d92f01ab81fbeb586ff18c35b242337e6f16b55c6c5f665a27`；文档 `sidecar-ipc.md` 31051B / `39ae954f4cfd8831dc36c2bcd20b263c87f2b543ae08882e7be6e22f597aeb20`；`FILES.tsv` 2136B / `8ebb6dbbeb4e37eda6b07e2b9b3d7643eb06f3d6d304fafa135a9a6e440b64cf`；`SHA256SUMS.txt` 23 条（含 FILES.tsv）；`evidence/` 实际 20 份 【外部历史】 |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v4(`8ea044d5…`) → T-I14(`650d533f…`) → T-I15(`aa9692e6…`) → T-I23(`74e18c59…`) → T-I24(`11ecf0a9…`) → T-I25(`a7af5c40…`) → T-I17(`278a609b…`)；各链补丁哈希均与任务卡前缀一致 |
| 环境 | Linux x86_64（6.18.5），rustc/cargo 1.100.1，cargo-deny 0.22.3，cargo-audit 0.23.0，Python 3.13.5，git 2.47.3；`CARGO_NET_OFFLINE=true`；无系统 gcc，临时 `python-zig` cc/ar 包装仅环境适配、不写入仓库 |
| 唯一主交付物 | 本报告 `verification/T-V17-sidecar-verify.md` + `verification/T-V17-evidence/` 【外部历史】 |
| 只报告不修 | 未修改共享盘任何交付物；链重建、探针与黑盒测试全部在 `<历史工作区>/tv17/` 独立副本执行 |

---

## 1. 结论

**不通过（FAIL）。**

取件/清单/共享盘、干净链正向/反向/再应用/整链重放、手写 SHA-256/HMAC-SHA256 官方与随机向量（238 例全过）、主要拒绝顺序、帧边界与断连、并发/队列/超时/取消、真实 SQLite 不提交与原子性、单实例/生命周期、umask 权限、门禁与测试数、威胁模型表述均独立核验通过；但存在以下发现，按“不放宽断言”原则不标 PASS：

- **F-01（中）断连取消不生效（直接违反“被取消调用不得提交”）**：连接关闭后，该连接已入队的写调用仍会执行并提交。独立复现 `repro_f01_disconnect.py` **exit 1**：发送 20 条合法 `write_facet` 后立即断开，真实 SQLite 账本 `ingest` 从 0 增至 20；带 200 条 ping 积压的断连测试 5/5 条写调用也全部提交（`ledger.log`）。违反交付文档 §4.1/§4.5“断连将其取消（不提交）”，也违反验收条件“被拒绝/取消调用不得提交”。根因在 `server.rs:349-455`：读循环退出后 `drop(writer_tx)` 再 `join(writer_handle)`，而每个 `Job` 持有 `writer_tx` 克隆（`server.rs:217-223,415-420`），writer 线程要等全部排队任务执行完才退出，`cleanup()` → `cancel_connection()`（`server.rs:292-302`）发生得太晚。
- **F-02（中）握手路径 `/dev/urandom` 失败降级为全零 nonce**：启动阶段的随机密钥/令牌读取失败确为 fail-closed（`urandom.log`：exit 1、stderr `io error: Input/output error (os error 5)`、无 socket）；但握手时服务端 nonce 读取失败被 `unwrap_or_else(|_| "0000…")` 吞掉（`auth.rs:211-213`），实际返回 `nonce="00000000000000000000000000000000"` 且 `ok:true`、proof 仍与该全零 nonce 一致（`urandom.log`，LD_PRELOAD 模拟启动后第 4 次打开 `/dev/urandom` 失败）。这违反模块/文档“读取失败 fail-closed、不降级弱随机”。因 proof 仍需 256 bit 令牌，未发现直接绕过认证，但属于认证路径 fail-open 降级。
- **F-03（低）畸形扩展字段的通知产生响应**：通知（省略 `id`）携带非法 `timeoutMs`（如 `0`）或非字符串 `protocolVersion` 时，`jsonrpc.rs:121-139` 返回 `ParsedMessage::Invalid{id:None, fatal:false}`，`server.rs:376-382` 无条件回 `error_response(null, …)`。`protocol.log` 复现：收到 `{"id":null,"error":{"code":-32602,…}}`，违反 §4.1“通知（省略 id）：永不产生响应帧”及 JSON-RPC 2.0。普通通知（`notifications/initialized`、未知通知、`$/cancelRequest`）无回包，主路径通过。
- **F-04（低）畸形认证参数抢占 ADR-001 固定拒绝顺序**：`service.rs:937-961` 先解析 `cancelled` 布尔与 `scope`（`parse_scope_param`），再 `authorize_kernel_call`。实测（`edge-order.log`）：`cancelled=true + scope=123`、缺 token + `scope=123`、过期 token + `scope=123` 均返回 `-32602 / MEMORY_INPUT_INVALID`，而非文档 §4.6 与验收条件规定的 `CALL_CANCELLED` / `CAPABILITY_MISSING` / `CAPABILITY_EXPIRED`。这些路径仍在业务解析与账本之前拒绝、未触碰账本，但与“固定拒绝顺序”字面不符。
- **F-05（低）测试数量表述不实**：默认 486 / all-features 494 passed、1 ignored、基线 433、净增 53 均独立复现；但实现方“新增 55（净增 53）”“deleted baseline placeholder tests: 2”与实际不符——补丁新增 `#[test]` 为 **54** 个、删除 **1** 个（`dao-plugin-sidecar/src/main.rs` 骨架占位测试），净增 +53（`summary-counts.log`、`chain-apply.log`）。其余既有 crate 源码/测试未改动（`deps-and-scope.log`）。

| # | 验证项 | 结论 | 独立证据退出码 |
|---:|---|---|---:|
| 1 | 取件哈希/清单/共享盘 cmp；干净链正/反/再应用/整链重放/树差异 | 通过 | 0（`sha256sum -c` 23/23 OK；FILES.tsv bad=0；共享盘 `diff -rq` 0；各步 CHECK/APPLY=0；reverse/replay diff=0） |
| 2 | 密码学正确性（SHA-256/HMAC 官方向量、边界、百万 a、常量时间、超长/边界、urandom 失败） | **部分不通过（F-02 中）** | 向量 `verify_crypto.py` exit 0（238/238）；启动 fail-closed 通过；握手 nonce 降级见 `urandom.log`（F-02） |
| 3 | 拒绝顺序（ADR-001）与拒绝路径不泄露 | **部分不通过（F-04 低）** | 四入口 5 类拒绝/认证先于业务/无泄露断言全过；畸形 scope 顺序见 `edge-order.log`；`protocol.log` exit 1（含 F-03） |
| 4 | 帧与协议（半包/粘包/超长/非 UTF-8/脏帧→断连、id、通知、并发、队列满/超时/取消） | **部分不通过（F-03 低）** | `protocol.log` **exit 1**（仅 `notification_with_bad_timeout_no_response` 失败）；其余 70+ 检查全过 |
| 5 | 不提交与真实 SQLite 账本（拒绝/排队取消/排队超时零写入、提交前取消与无部分写入） | **部分不通过（F-01 中）** | `ledger.log` exit 0（拒绝/取消/超时 0 行；合法调用 +1 ingest；竞态 6/6 全取消零写入；integrity ok）；`repro-f01-disconnect.log` **exit 1**（断连 20/20 提交） |
| 6 | 单实例与生命周期（双开、kill -9、陈旧锁、shutdown、空闲超时、stdin EOF、父 PID、TCP 令牌/重放） | 通过 | `lifecycle.log` exit 0（全部 PASS） |
| 7 | 权限（新建目录 0700、socket/锁/令牌 0600、umask 000/002/022/077、world 不可读） | 通过 | `permissions.log` exit 0（全部 PASS；预存目录不 chmod 为文档已披露项） |
| 8 | 测试自数（486/494、1 ignored、新增/既有）、5 处断言抽读、门禁与零新依赖/零新码 | **部分不通过（F-05 低：数量表述）** | `summary-counts.log`（486/494/1 ignored 通过；新增 54 非 55）；门禁 `gates.log`、`cargo-deny.log`、`cargo-audit.log` 全 exit 0 |
| 9 | 威胁模型与文档（TCP 回环、令牌文件唯一门槛、无 TLS、能力 token 不替代传输认证、无过度声明、与补丁同步） | 通过 | `threat-model.log` exit 0（文档与补丁内副本哈希一致；无“安全隔离”等过度声明） |

---

## 2. 范围与任务

- **验证范围**：T-I17 交付完整性；干净链应用与树差异；手写 SHA-256/HMAC-SHA256 与随机源；ADR-001 拒绝顺序与信息泄露；帧/协议/并发/队列/取消/超时；真实 SQLite 账本零写入与原子性；单实例、生命周期、TCP 一次性令牌握手与重放；权限与 umask；测试数/断言抽读/门禁/依赖/错误码；威胁模型文档。
- **只读验证**：共享盘 `deliveries/T-I17/` 仅复制读取；所有构建与探针在 `<历史工作区>/tv17/`（`chain_final`、`chain_probe`、`tests` 副本）运行，未写回交付包或共享盘交付物。 【外部历史】
- **非范围 / 未覆盖**：
  1. **Windows 实机**：TCP 回环令牌、`RandomState` 非 Unix 随机回退质量、Windows ACL/权限语义、无 `/proc` 的父进程监督均未实机验证（归 T-V30）。
  2. **真实 DSH 插件**：Cordis 薄适配层、sidecar 启动/监督/让出/降级、UI Remote 桥接（T-I19/T-I20）未接入验证。
  3. 冷索引/embedding/向量客户端接线（T-I18/T-I19 装配）；大规模性能/长稳测试。
  4. 常量时间仅做源码审查与等长行为验证，未做机器码级侧信道测量。

---

## 3. 交付物

- 报告：`verification/T-V17-sidecar-verify.md`
- 证据目录：`verification/T-V17-evidence/`（同目录 `SHA256SUMS.txt` 与 `exit-codes.txt`） 【外部历史】
  - 取件/链/环境：`delivery-integrity.log`、`chain-apply.log`、`env.txt`
  - 密码学：`crypto-vectors.log`、`crypto-oracle-build.log`、`verify_crypto.py`、`verify_crypto_oracle.rs`
  - 协议与拒绝路径：`protocol.log`、`no-leak-tools.log`、`edge-order.log`、`edge-inputs.log`、`verify_protocol.py`
  - 账本/不提交：`ledger.log`、`repro-f01-disconnect.log`、`repro_f01_disconnect.py`、`verify_ledger.py`
  - 生命周期/权限：`lifecycle.log`、`permissions.log`、`verify_lifecycle.py`、`verify_permissions.py`
  - urandom：`urandom.log`、`verify_urandom.py`、`fail_urandom.c`
  - 测试与门禁：`cargo-check.log`、`cargo-test-base.log`、`cargo-test-default.log`、`cargo-test-allfeatures.log`、`test-list-base.log`、`test-list-final.log`、`test-list-final-allfeatures.log`、`summary-counts.log`、`gates.log`、`cargo-deny.log`、`cargo-audit.log`、`license-policy-negative.log`、`deps-and-scope.log`
  - 文档核对：`threat-model.log`
  - 公共辅助：`sc_common.py`

---

## 4. 验证证据（逐项）

### 4.1 取件哈希/清单/共享盘与干净链 — 通过（exit 0）

`delivery-integrity.log`、`chain-apply.log`：

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
delivery/T-I17-sidecar-ipc.patch 278a609b3ec1a2d92f01ab81fbeb586ff18c35b242337e6f16b55c6c5f665a27 (290109B)
delivery/sidecar-ipc.md          39ae954f4cfd8831dc36c2bcd20b263c87f2b543ae08882e7be6e22f597aeb20 (31051B)
delivery/FILES.tsv               8ebb6dbbeb4e37eda6b07e2b9b3d7643eb06f3d6d304fafa135a9a6e440b64cf (2136B)
sha256sum -c SHA256SUMS.txt -> 23/23 OK
FILES.tsv rows=22 bad=0 missing=[] extra=['FILES.tsv','SHA256SUMS.txt']（清单自身不在数据行）
共享盘 deliveries/T-I17 vs <历史工作区>/tv17/delivery: diff -rq exit 0
链 T-I10..T-I25：11 步 CHECK=0 APPLY=0；base_files=185
T-I17 forward CHECK=0 APPLY=0 -> final_files=206（+21 文件）
T-I17 reverse CHECK=0 APPLY=0 -> rev_files=185；与 base diff exit 0
T-I17 reapply exit 0 -> 206
整链重放 T-I10..T-I17（空目录）：206 文件；与 final diff exit 0
patch --stat：26 files changed, 7102 insertions(+), 19 deletions(-)；非头部删除行=19（均位于 lib.rs/main.rs 说明或骨架替换及清单描述）
patch 内 docs/rust-rewrite/sidecar-ipc.md 与交付 sidecar-ipc.md sha256 相同
```

> 观察 O-1：任务描述称 `evidence/` 23 文件，实际 `evidence/` 为 20 份；`FILES.tsv` 22 数据行（20 证据 + md + patch），`SHA256SUMS.txt` 23 条（加 FILES.tsv）。口径差异仅计数，不影响完整性校验结果。 【外部历史】

### 4.2 密码学正确性 — 向量与边界通过；随机源存在 F-02

- **SHA-256**：`verify_crypto.py` 独立比对官方/NIST 向量（空串、`abc`、448-bit、896-bit、百万 `a`）及 Python `hashlib` 随机用例，覆盖 0/1/2/54/55/56/57/63/64/65/111/112/118/119/120/121/127/128/129/191/192/255/256/1023/1024/4096 字节边界、40 组随机长度、2MB 随机输入。
- **HMAC-SHA256**：RFC 4231 case 1–7 全部一致（含 key=131 字节 case 6/7、data 超块 case 7）；另覆盖 key 0/1/2/31/32/63/64/65/66/100/131 字节 × data 0/1/55/56/63/64/65/127/128/129/1000 字节组合、20 组随机 key/data 及 2MB 数据。`verify_crypto.py` 输出 `cases=238 failures=0`，exit 0。
- **hex 与比较**：`hex_decode` 奇数/大写/非法/空/10 万字符输入均符合预期；`constant_time_eq` 等长/不等/空/短长组合行为正确，无 panic。
- **超长与边界输入**：300KB 畸形能力 token、100KB scope、`timeoutMs=u64::MAX` 均拒绝/正常响应且进程保持可用（`edge-inputs.log`、`protocol.log`），未发现 panic。
- **常量时间**：
  - 能力 token HMAC 用 `constant_time_eq` 严格等长比较（`capability.rs:181`；签名固定 32 字节）；
  - TCP 一次性令牌比较（`auth.rs:193`）与客户端 proof 比较（`auth.rs:286`）同样走 `constant_time_eq`；
  - 等长时循环无数据相关提前退出；长度不同时 `crypto.rs:168-170` 直接返回 false（仅泄露长度；令牌长度非秘密），但 `crypto.rs:166` 注释“长度不同仍返回 false，但遍历较长输入”与实际行为不符（观察 O-2，注释不准确，非功能/安全绕过）。
- **随机源**：
  - 启动时能力签名密钥与 TCP 令牌生成经 `random_hex_token()` → `/dev/urandom`，失败直接返回错误：`urandom.log` 中 `LD_PRELOAD` 阻断 `/dev/urandom` 后 sidecar **exit 1**、stderr `sidecar: startup failed: io error: Input/output error (os error 5)`、stdout 空、无 socket，fail-closed 成立。
  - **F-02**：握手 nonce 在启动后随机读取失败时降级为 32 个零 hex 字符（`auth.rs:211-213`）；复现日志 `urandom.log`：`HANDSHAKE_URANDOM_FAIL resp={'nonce': '00000000000000000000000000000000', 'ok': True, ...}`，proof 与全零 nonce 匹配。与 `random.rs` 注释及 `sidecar-ipc.md` §3.2 fail-closed 表述不一致。

### 4.3 拒绝顺序与不泄露（ADR-001） — 主体通过；畸形参数 F-04

`protocol.log`（failures=1，仅通知项 F-03）：

- 四入口（`write_facet`/`assemble_context`/`awaken`/`check_capability`）逐项通过固定顺序：
  `cancelled=true` 优先 → `CAPABILITY_MISSING`（缺/空/篡改）→ `CAPABILITY_EXPIRED` → `CAPABILITY_SCOPE_DENIED`；合法 token+scope 通过。
- 认证先于业务解析：缺 token / 过期 token 搭配缺失业务字段时仍返回 `CAPABILITY_MISSING` / `CAPABILITY_EXPIRED`，不解析 `body/trigger/zones`（`auth_before_business_*`、`expired_before_business_*` 全 PASS）。
- 拒绝路径无泄露：响应不含 body marker、token、篡改 token、工具名、方法名、schema；未知方法 `-32601` 不回显方法名；未知工具 `MEMORY_INPUT_INVALID` 不回显工具名；启动失败/错误响应不含绝对私有路径（`edge-inputs.log`、`no-leak-tools.log`、`lifecycle.log`、`threat-model.log`）。
- 版本：`initialize` 不支持版本返回 `-32602` + `supportedProtocolVersions=["1.0"]` 且连接仍未初始化；顶层 `protocolVersion` 不匹配同样拒绝；重复 `initialize` 返回 `-32600`；`ping` 可在初始化前调用；未初始化业务方法 `-32002`。
- **F-04**：`edge-order.log` 显示畸形 `scope`（数值/缺字段对象）与 `cancelled=true` 同时出现时，先返回 `-32602 MEMORY_INPUT_INVALID`，未进入 `CALL_CANCELLED`/`CAPABILITY_MISSING`/`CAPABILITY_EXPIRED`；根因 `service.rs:937-961` 参数解析先于授权。未触达业务与账本。

### 4.4 帧、协议、并发与队列 — 主体通过；通知畸形项 F-03

`protocol.log`、`edge-inputs.log`、`ledger.log`：

- 半包跨两次写重组成功；粘包多帧逐帧响应；`\r\n` 接受；恰好 `max_request_bytes=200` 通过、201 返回 `-32600 Request too large` 后断开；非法 JSON/非 UTF-8 返回 `-32700 id:null` 后断开；批量数组/错 `jsonrpc`/缺 method/非法 id 类型返回 `-32600` 后断开；EOF 前无换行的半帧被解析并响应后关闭。
- JSON-RPC id 关联：字符串、数字、小数、`null` 原样保留；6 个并发连接各发 id 1..5，响应按连接与 id 正确对应。
- 通知：合法 `notifications/initialized`、未知通知、`$/cancelRequest` 无回包，后续请求 id 正常；**F-03**：`timeoutMs:0` 的通知收到 `id:null` 的 `-32602` 错误响应。
- `timeoutMs` 校验：0/负数/浮点返回 `-32602`；`u64::MAX` 不 panic 且按上限截断可正常响应。
- 最大连接数：`--max-connections 2` 时第三条连接被立即关闭，既有连接继续服务。
- 响应上限：`--max-response-bytes 1200` 下 `tools/list` 返回 `-32603 Response too large` 且保留原 id。
- 队列：`--queue-capacity 1` 突发 100 个 ping，100 个响应齐全、至少一个 `MEMORY_QUEUE_FULL`。
- 排队取消/超时：600 个 ping 积压后取消目标 → `CALL_CANCELLED`；1500 个 ping 积压后 `timeoutMs=1` 目标 → `Request timed out`；账本零写入（见 4.5）。执行中不可抢占为文档已知限制，头部请求 `timeoutMs=1` 仍执行（`OBSERVE`，符合“排队/开始前截止”语义）。

### 4.5 不提交、真实 SQLite 账本与原子性 — 通过；断连 F-01

`ledger.log`、`repro-f01-disconnect.log`（真实 SQLite 账本，逐表统计行数 + 内容哈希）：

```text
SNAP0: ingest=(0, e3b0c442…), revisions=(0,…), roots=(0,…), ledger_meta=(1, 08345dab…)
拒绝（missing/empty/tampered/expired/bad_scope/cancelled_flag）: 全部错误码正确，ingest 仍 0 行，快照一致
排队取消 CALL_CANCELLED: ingest 仍 0 行（SNAP2 == SNAP1）
排队超时 Request timed out: ingest 仍 0 行（SNAP3 == SNAP2）
合法 write_facet: ingest 从 0 → 1，其余表不变，响应不回显 body
写提交前取消竞态（250KB body + 立即 cancel，6 次）: 6/6 均 CALL_CANCELLED，账本不变，
  每次快照增量仅允许 0 或 1 条完整 ingest，其余表零变化；PRAGMA integrity_check = ok
断连复现（20 条 write_facet 后立即关闭连接）: committed_delta=20/20（违反文档 §4.1/§4.5）
断连 + 200 ping 积压（5 条写调用）: committed_delta=5/5
repro_f01_disconnect.py -> exit 1（DEFECT REPRODUCED）
```

- 被拒绝/取消/超时调用经真实 SQLite 验证零写入；`write_facet` 提交前两次取消检查（`service.rs:968,992`）在排队取消与解析期取消下均有效；未观察到部分写入；SQLite 完整性检查通过。
- **F-01**：连接断连属于文档定义的取消路径，但上述 20/20、5/5 提交表明断连未在任务执行前设置取消/清理连接，且 writer 线程等待所有任务完成才触发 `cleanup()`。影响：调用方超时放弃或崩溃后，已入队的写操作仍落账；属于已认证客户端可达的取消语义/数据一致性缺陷。

### 4.6 单实例与生命周期 — 通过

`lifecycle.log`（exit 0）：

- 双开：第二实例非零退出，stderr 含 `already running`，无私有路径，stdout 空；第一实例继续服务。
- `kill -9`：残留 socket/lock；同路径重启成功、可初始化并服务；关闭后 socket 删除、lock 保留且 `0600`；向锁文件写入陈旧 PID 内容不阻塞重启（OS 文件锁自动释放）。
- `shutdown`：返回 `{"ok":true}` 并退出 0、删除 socket、stdout 空、stderr 无路径。
- `--idle-timeout-ms 150`：无连接时 exit 0 并清理 socket；有活动连接时不退出，断开后退出。
- `--watch-stdin`：关闭 stdin 后 exit 0 并清理 socket。
- `--parent-pid`：父进程存活时保持运行；父进程终止后退出 0 并清理 socket；父 PID 已死启动后自行退出。
- TCP：仅 `127.0.0.1`（`0.0.0.0`/`192.0.2.1`/`[::1]`/`localhost` 启动即拒绝且无路径泄露）；令牌文件 64 hex、地址仅 `127.0.0.1`；握手前送 JSON-RPC 被判 `invalid handshake`；畸形/缺 token/错 token/坏 nonce 不消耗有效令牌；有效握手 nonce 32 hex、服务端 proof 与独立 HMAC 计算一致；重放返回 `token already used`；认证后 JSON-RPC 正常；shutdown 删除令牌文件、退出 0、stdout 空。

### 4.7 权限与 umask — 通过

`permissions.log`（exit 0）：

- Unix umask `000/002/022/077`：新建运行时目录均 `0700`、socket `0600`、lock `0600`，服务可正常连接。
- TCP umask `000/002/077`：令牌文件 `0600`、目录 `0700`、锁 `0600`，无 `.tmp` 残留。
- 以 `sudo -u nobody` 验证（目录置于可遍历 `/tmp` 下）：0700 目录阻止读取令牌；临时放开目录遍历后文件 `0600` 仍阻止读取令牌与锁文件；socket `0600` 阻止 `nobody` 连接；令牌内容不可被 world 读。
- 预存目录（0755）不被 chmod（保持 0755，socket/lock 仍 0600）——与文档 §3.1“已存在的目录不擅自 chmod”一致，属已披露残余风险（见 §5）。
- **对“0600 目录改 0700”判定的独立确认：正确。** Linux 目录若无 owner 执行位（`0600`）不能 `chdir`/创建或访问 socket 项，服务不可用；`0700` 是 owner 可读写执行、组与其他用户零权限的最小可用值。实测新建目录 0700 下 socket 可创建且 owner 可连接。

### 4.8 测试自数、断言抽读与门禁 — 486/494 与门禁通过；数量表述 F-05

`summary-counts.log`、`deps-and-scope.log`、`gates.log`、`cargo-deny.log`、`cargo-audit.log`、`license-policy-negative.log`：

```text
base-default: suites=60 passed=433 failed=0 ignored=1
final-default: suites=66 passed=486 failed=0 ignored=1
final-allfeatures: suites=66 passed=494 failed=0 ignored=1
test-list: base=434 final=487 final-allfeatures=495
added test functions=54 removed test functions=1 net=53
removed: tests::manifest_pins_toolchain_and_links_layers（dao-plugin-sidecar 骨架占位测试）
```

- 486/494/1 ignored、净增 53 真实；**F-05**“新增 55”“deleted placeholder tests: 2”不实（实际新增 54、删除 1）；`dao-ipc-protocol` 25 个单测中含 1 个既有清单测试；其余既有 crate 源码与测试未改动（`diff -rq` 仅目标两个 adapter crate + 文档 + Cargo.lock/Cargo.toml）。
- 抽读 5 处断言（均为实质断言、未被弱化）：
  1. `service_methods.rs:188` 四入口全部拒绝后 `assert_eq!(store.enqueue_count(), 0)`（+ 每类拒绝码断言 `142-186`）。
  2. `binary_lifecycle.rs:276` 真实账本 `assert_eq!(ingests.len(), 1)`（仅合法 `write_facet` 落账）。
  3. `server_transport.rs:238,247,259` 脏 JSON/非 UTF-8/超长后 `assert!(recv_raw(...).is_none())` 断连。
  4. `server_transport.rs:353,381` 超时/排队取消后 `assert_eq!(slow_calls.load(SeqCst), 1)`（被取消/超时处理器未运行）。
  5. `binary_lifecycle.rs:304-307` 双开非零退出、`already running`、stderr 不含目录路径；`service_methods.rs:449` 配置摘要不含 `/private/absolute`。
- 门禁：`check-deps.py` 默认 direct 3/16、all-features direct 5/29（均 ≤ 上限，tier1/2/3 一致）；`check-unsafe.sh` 7 crate 根 `forbid(unsafe_code)`、unsafe token 0；`check-spdx-headers.py` **169/169**；`check-license-policy.py` PASS；`test-license-policy.sh` 恶意 copyleft 样本全拒绝；`cargo deny --all-features --offline check advisories bans licenses sources` 0 errors；`cargo audit --no-fetch` 0 漏洞。
- 零新依赖/零新 feature/零新错误码：`Cargo.lock` 仅增加内部依赖边与既有 `serde_json` 直连（无新包版本）；`dao-memory` 等核心 crate 无改动；新增 adapter 中字符串均为既有 `MEMORY_*`/ADR 拒绝码或环境变量名，无新 `MemoryErrorCode` 变体。

### 4.9 威胁模型与文档 — 通过

`threat-model.log`：

- 文档明确写出：“同机其他用户可连接 127.0.0.1……令牌文件权限（`0600`）是唯一访问门槛”；“无 TLS / 无传输加密”；“能力 token …… 令牌不替代传输认证，也不替代用户身份认证”；“任何已通过传输层认证的客户端都可调用 `capability/issue`”；“同一 OS 用户下任何进程可读 0600 令牌文件/连接 socket”；“不宣称端到端加密、强本机用户隔离责任、绝对安全”。
- 全文/源码未发现“安全隔离”“绝对安全”“完全安全”“端到端加密”“强隔离”等过度声明（仅出现在“不宣称”否定句）。
- 文档对 Windows、真实 DSH 插件未测、执行中不可抢占、预存目录不 chmod 等已知限制如实披露。
- 文档同步：补丁内 `docs/rust-rewrite/sidecar-ipc.md` 与交付 `sidecar-ipc.md` SHA-256 一致。

---

## 5. 风险与未决

### 5.1 发现分级

| 编号 | 级别 | 位置 | 摘要 | 复现证据 |
|---|---|---|---|---|
| F-01 | 中 | `server.rs:217-223,292-302,349-455,457-464` | 断连未及时取消，排队写调用仍提交（20/20、5/5） | `repro-f01-disconnect.log` exit 1；`ledger.log` |
| F-02 | 中 | `auth.rs:211-213` | 握手 `/dev/urandom` 读取失败降级全零 nonce 且成功握手 | `urandom.log` |
| F-03 | 低 | `jsonrpc.rs:121-139` + `server.rs:376-382` | 畸形扩展字段的通知仍产生 `id:null` 错误响应 | `protocol.log` exit 1 |
| F-04 | 低 | `service.rs:937-961` | 畸形 `scope`/`cancelled` 抢占 ADR-001 固定拒绝顺序（先 -32602） | `edge-order.log` |
| F-05 | 低 | 交付文档/`evidence/summary-counts.log` | “新增 55 / 删除占位测试 2”与实际 54/1 不符（净增 53 正确） | `summary-counts.log` 【外部历史】 |

### 5.2 残余风险与已披露限制

- **目录权限**：仅对新建运行时目录置 0700；若用户指定已存在且过宽的目录（如 0755），目录权限不会收紧（socket/令牌仍 0600，但类似预览/共享目录场景风险更高）；部署须指定专用 owner-only 目录。
- **同机同用户/高权限**：同用户进程、root、调试接口、备份快照可读令牌或明文通信；无 TLS；能力 token 不提供传输机密性，且同一有效期内可重放（文档已如实说明，不是“一次性”）。
- **执行中不可抢占**：同步核心开始执行后超时/取消不能中断；写提交前有取消检查，但仍存在“检查后进入 invoke 才到达取消”的窗口（本次未观察到部分写入，SQLite 单语句/事务完整性正常）。
- **TCP 握手窗口**：连接建立后 10 秒握手超时；16 个半开握手可占满 `max_connections`（同机可达者需持有令牌文件权限才构成实际攻击面，文档已说明威胁模型）。
- **未覆盖**：Windows 实机（含 `RandomState` 回退质量、ACL、父进程监督）；真实 DSH 插件/Cordis/UI 桥接（T-I19/T-I20）；冷索引/embedding 接线；长时间稳定性与性能压测。
- **证据计数**：任务描述 `evidence/` 23 文件与实际 20 份不一致（见 O-1），不影响交付完整性。 【外部历史】

---

## 6. 下一步

1. 将 F-01（断连取消必须在任务出队/提交前生效）、F-02（随机源失败一律 fail-closed，不输出全零 nonce）、F-03（通知永不回包）、F-04（认证参数畸形不得改写固定拒绝顺序）、F-05（更正测试计数表述）退回实现方修复；本验证只报告、未修改任何交付物或代码。
2. 修复后按同链全量重跑：取件哈希、干净链、密码学向量、拒绝顺序、真实 SQLite 不提交、断连取消、生命周期、权限、门禁与测试数，并全量重扫。
3. 后续仍待：T-V30 Windows 实机；T-I19/T-I20 真实插件与 UI 接入；T-G17 治理复核。

---

# 复审段（T-V17-R1，2026-12-20）

为 T-I17 五项整改的限定复审 + 回归。被验新件：`deliveries/T-I17/`：补丁 `T-I17-sidecar-ipc.patch` 315890B / `1f2b3658a30f120b41916d7da69bd2834b367d4598e9be441c7c66658ec169ac`；文档 `sidecar-ipc.md` 36460B / `b6b84e37cf00f12790b74c924c6e22843ffca26fcbabc19ca245c9627259e563`；`FILES.tsv` `c8cfe462…`（24 数据行：22 evidence + md + patch）；`SHA256SUMS.txt` `a2927b33…`（25 条，含 FILES.tsv），全部 `sha256sum -c` OK；与共享盘 `diff -rq` exit 0；补丁内文档与交付 md 哈希一致。新证据目录：`verification/T-V17-review-evidence/`（含 `SHA256SUMS.txt`、`exit-codes.txt`）。 【外部历史】

## R1.1 复审结论

**F-01～F-05 全部关闭（五项均独立复验通过）；但复审发现 1 项新的低级协议回归 R-01，因此复审整体不标 PASS（FAIL）。**

| 项 | 关闭结论 | 独立复验结果 | 证据退出码 |
|---|---|---|---|
| F-01 断连取消不生效 | **关闭** | 20/5 写立即断连重复 10 轮均 0 行；5 连接各 10 写断连并发 0 行且同批合法调用恰 +1 行；外部 SQLite 写锁强制“写进入事务后断连”3/3 为完整提交（无半提交），大包竞态 5/5 为 0 行；`PRAGMA integrity_check=ok` | `repro-f01-disconnect.log` exit 0；`review-f01.log` exit 0；`regression-ledger.log` exit 0 |
| F-02 随机源 fail-open | **关闭** | 启动期随机源失败 exit 1 无 socket；握手第 4 次读 `/dev/urandom` 注入失败时返回 `ok:false/authentication failed` 且无 nonce/proof（不再全零回退）；同一令牌随后成功握手（nonce 随机 32 hex、proof 校验通过），证明失败不消耗令牌 | `review-f02-f03-f04.log` exit 0 |
| F-03 畸形通知回包 | **关闭** | 6 种畸形通知（`timeoutMs` 0/-1/字符串、`protocolVersion` 数字/对象、initialize 顶层版本）全部无回包；正常通知仍无回包；请求错误仍回包（-32602/-32600）；致命畸形通知无回包并断连；stderr 记录、stdout 空 | `review-f02-f03-f04.log` exit 0 |
| F-04 拒绝顺序 | **关闭** | 四入口 ×（缺/篡改/过期/取消/坏 scope）全部返回对应拒绝码而非 -32602；非对象 params 在无 token 时仍 `CAPABILITY_MISSING`；授权通过后 `cancelled:"yes"` 才回 `-32602 MEMORY_INPUT_INVALID`；合法调用正常 | `review-f02-f03-f04.log` exit 0 |
| F-05 测试数量 | **关闭** | 491 passed / 499 all-features / 1 ignored / 66 suites 独立复现；相对 base 新增 59、删除 1、净增 58；补丁 `^+#[test]`=59、`^-#[test]`=1，删的是 `dao-plugin-sidecar/src/main.rs::manifest_pins_toolchain_and_links_layers` | `cargo-test-default.log`、`cargo-test-allfeatures.log` exit 0；`test-counts.log` |
| **R-01（新，低）** | **未关闭（新回归）** | 完整请求帧后紧跟下一帧半包时，前一完整请求的响应被阻塞，直到下一帧补齐/EOF；`server.rs:534-539` `waiting_for_more = !pending.is_empty() && raw_buffer.is_empty()` 导致 `raw_buffer` 非空时 `read_timeout=None` | `regression-hol-probe.log` |

## R1.2 取件、差异面与未改动核对

- **干净链**：T-I10..T-I25 11 步 CHECK/APPLY=0（base 185 文件）；新 T-I17 forward CHECK/APPLY=0 → 206 文件；reverse CHECK/APPLY=0 → 185 且与 base diff=0；reapply=0；patch 26 files / 7659 insertions / 19 deletions（`chain-apply.log`）。
- **仅改预期文件**：新旧 T-I17 树差异仅 9 个文件：`dao-ipc-protocol/src/{jsonrpc.rs,random.rs}`、`dao-plugin-sidecar/src/{auth.rs,server.rs,service.rs}`、`tests/{binary_lifecycle.rs,server_transport.rs,service_methods.rs}`、`docs/rust-rewrite/sidecar-ipc.md`（`scope-diff.log`）。`service.rs` 承接 F-04 授权顺序、`random.rs` 承接 F-02 fail-closed，均属整改范围；其余 src（含 `capability.rs`、`frame.rs`、`error.rs`、`lib.rs`、`config.rs`、`transport.rs`、`runtime.rs`、`client.rs`、`main.rs`）、测试 `tcp_auth.rs`/`support/mod.rs`、`Cargo.toml`/`Cargo.lock`、核心 crate 均未变。
- **密码学逐字节未动**：`crypto.rs` 新旧树 `cmp` exit 0，SHA-256 均为 `0638703ee1d6401480eb68bb5a277845d5f7f7b211f5fffe3d0e320828bdea00`；`capability.rs`/`frame.rs`/`error.rs` 也未变。按“若动了要重跑 238 项向量”，本次无需重跑；首轮 238/238 结论继续有效。
- 补丁内 `docs/rust-rewrite/sidecar-ipc.md` 与交付 md 哈希相同（`b6b84e37…`），新增 §12 测试口径与 §13 修复记录；文档已同步 F-02“失败拒绝且不消耗令牌”、F-01“EOF 丢弃未入队请求”。
- **R-01 细节**：`regression-hol-probe.log`：先发完整 `ping1` 帧 + 半截 `{"jsonrpc":"2.0","id":"ping2"`，1 秒内无任何响应；补完 `ping2` 后 `ping1`/`ping2` 响应才一起到达。旧实现用 `frame::read_frame` 逐行取帧不会阻塞前一帧；新自定义读循环在 `raw_buffer` 非空时关闭读超时，导致完整帧被后续半帧队头阻塞。仅报告，未修改代码。
- **行为变化观察 O-4**：EOF 前无换行的尾帧现在被丢弃且无响应（旧实现会处理；首轮脚本 `partial_frame_at_eof_processed` 因此由 PASS 变 FAIL，`regression-protocol.log` exit 1）。这与新文档“换行分隔 + EOF 丢弃未入队请求”及 F-01 语义一致，不单独计缺陷，但属协议行为变化，需调用方知悉。
- **语义观察 O-5**：`timeoutMs` 截止时间改为 `dispatch_pending` 入队时计算（而非收帧时），1ms EOF 探测等待不计入请求超时；排队超时/取消回归仍通过。有效 token + 数值 `scope` 返回 `CAPABILITY_SCOPE_DENIED`（拒绝码而非 -32602），与“授权后才校验 cancelled，畸形 scope 不抢拒绝码”口径一致，记录观察。

## R1.3 回归与门禁

- 回归抽查：版本协商（9.9 → -32602+`supportedProtocolVersions=["1.0"]`、未初始化保持、重复 init -32600）、基本半包/粘包/CRLF/超长 200/201 边界/脏 JSON/非 UTF-8 断连、id 关联、并发 6 连接、最大连接、队列满、响应超限、排队取消/超时全部 PASS（`regression-protocol.log`；唯一失败项为 O-4 旧 EOF 期望；组合「完整帧+半帧」的 R-01 见 `regression-hol-probe.log`）。
- 账本回归：`regression-ledger.log` exit 0（排队取消/超时零写入、合法调用 +1 ingest、断连 20 条 0 行、积压 5 条 0 行，failures=0 findings=0）。
- 生命周期回归：`regression-lifecycle.log` exit 0（双开、kill -9 重启、陈旧锁、shutdown、空闲超时、stdin EOF、父 PID、TCP 握手 proof/重放/非回环拒绝、令牌清理全 PASS）。
- 权限回归：`regression-permissions.log` exit 0（umask 000/002/022/077 下新目录 0700、socket/lock/token 0600、nobody 不可读/连、预存目录不 chmod 仍与文档一致）。
- 门禁：deps default 3/16、all-features 5/29、tier2 60；unsafe 0；SPDX 169/169；license policy + 负样本；`cargo deny` 0 errors；`cargo audit` exit 0；零新依赖/零新 feature/零新错误码（adapter 字符串仍仅既有 `MEMORY_*`/拒绝码/环境变量名）；核心 crate 与 `Cargo.lock` 相对旧交付未变（`gates.log`、`cargo-deny.log`、`cargo-audit.log`、`review-scope-and-deps.log`）。

## R1.4 下一步

1. 定向修复 R-01：在 `pending` 非空时即使 `raw_buffer` 含下一帧半包也应按 1ms 探测/及时分发已完成帧（保留 EOF 时丢弃/取消语义），并补「完整帧+半帧」回归测试；修复后按本复审段命令复跑。
2. F-01～F-05 关闭结论维持；O-4 行为变化建议在接入文档/客户端约定中明确“帧必须以换行结尾，EOF 时未完成帧丢弃”。
3. 未覆盖项仍为 Windows 实机（T-V30）与真实 DSH 插件/UI 接入（T-I19/T-I20）；本次只报告未修改任何交付物或代码。

---

# 最终限定复核段（R-01 关闭确认，2026-12-20）

被验新件：`deliveries/T-I17/`：补丁 `T-I17-sidecar-ipc.patch` 322907B / `fc7b31e5b5dcbe9f59c8a2ea6bb7c5590693c201c08da9df2759245bf2582b9c`；文档 `sidecar-ipc.md` 38194B / `f1c1b4eb194ac642e5839e626474edae2bbc8ad8f448e357726786a73015bb8b`；`FILES.tsv` `0576a686…`（26 数据行：24 evidence + md + patch）；`SHA256SUMS.txt` `47446615…`（27 条含 FILES.tsv），`sha256sum -c` OK；共享盘 `diff -rq` exit 0；补丁内文档与交付 md 哈希一致。新证据目录：`verification/T-V17-R01-evidence/`（`SHA256SUMS.txt`、`exit-codes.txt`、`verify_r01.log` 等）。 【外部历史】

## F1. 最终结论

**通过（PASS）。R-01 关闭；F-01～F-05 保持关闭，不重开。**

| 复核项 | 结论 | 独立证据（退出码） |
|---|---|---|
| R-01「完整帧+下一帧半包」有界返回 | **关闭** | 完整帧+半帧：首帧响应 `11.7ms`、无需补齐第二帧；补齐后次帧正常；完整帧+1 字节：首帧 `12.0ms`、补齐后次帧正常；完整帧+半帧+EOF：首帧响应后连接关闭、尾帧丢弃、服务仍存活（`verify-r01.log` exit 0） |
| 反向风险：CPU 忙等/吞吐退化 | **无忙等/无明显退化** | 含空闲连接与“仅半帧 pending 为空”连接，2.00s 空闲窗口 CPU 增量 **0 ticks**；26 帧流水线 50 轮=1300 请求 0.412s（≈3155 req/s，avg 8.24ms/批，id/顺序全对）；8 并发客户端×10 轮×26 帧=2080 请求 0.128s（≈16219 req/s，全对，CPU 8 ticks）（`verify-r01.log` exit 0） |
| EOF 丢弃尾帧与断连取消未破坏 | **通过** | 5/20 写后立即断连重复 10 轮均 0 行；5 连接×10 写并发断连 0 行且同批合法调用恰 +1；大包断连 5/5 为 0 行；写进入事务后断连 3/3 完整提交无半提交；`repro-f01-disconnect.py` 20 写→0 行；`integrity_check=ok`（`review-f01.log`、`repro-f01-disconnect.log` 均 exit 0） |
| 计数口径 | **相符** | 默认 **493** / all-features **501** passed、1 ignored、66 suites；相对 base 新增 **61**、删 **1**、净增 **60**；补丁 `^+#[test]`=61、`^-#[test]`=1；相对上轮新增 2 个测试（`complete_frame_with_partial_next_frame_responds_and_eof_closes`、`idle_server_cpu_does_not_spin`）；删的仍是 `main.rs::manifest_pins_toolchain_and_links_layers`（`test-counts.log`、`cargo-test-*.log` exit 0） |
| 干净链/差异面/门禁 | **通过** | 链 11 步 + forward/reverse/reapply/replay 全 0、树差异 0；相对上轮仅 `server.rs`、2 个测试文件、文档变化（`waiting_for_more = !pending.is_empty()` + 测试/文档）；`crypto.rs` `cmp` exit 0 未动；核心 crate/`Cargo.lock` 未变；deps（3/16、5/29、tier2 60）、unsafe 0、SPDX 169/169、license + 负样本、cargo-deny、cargo-audit 全 exit 0；零新依赖/新 feature/新错误码（`chain-apply.log`、`scope-diff.log`、`gates.log`） |

## F2. 逐项核对说明

1. **R-01 重放**：自写 `verify_r01.py` 重放原探测场景（完整 `ping` 帧 + 半截下一帧），首帧在约 12ms 返回、不依赖第二帧补齐；发送剩余字节后第二帧正常响应；完整帧+1 字节同测通过。
2. **CPU/吞吐**：`server.rs:532-539` 改为只要 `pending` 非空即设 1ms 读超时并分发已完成帧；`pending` 清空后恢复 `read_timeout=None` 阻塞读。2s 空闲窗口（含半帧挂起连接）CPU 增量 0 ticks，无忙等；26 帧流水线与 8 并发压测全部 id/顺序正确、无超时；未发现把阻塞换成空转。
3. **EOF/断连**：完整帧+半帧+EOF 在首帧响应后关闭并丢弃未完成尾帧；断连写调用真实 SQLite 账本 0 行；事务中取消/断连仍为完整提交或完整回滚（本次 3/3 完整提交，无半写入）。F-02/F-03/F-04 复核脚本重跑 50 项 PASS、failures=0。
4. **其余回归**：lifecycle（双开/kill -9/shutdown/空闲/stdin/父 PID/TCP 重放/non-loopback）与 permissions（umask 矩阵/nobody/world 不可读）全 exit 0。`regression-protocol.log` 仍仅旧 `partial_frame_at_eof_processed` 期望失败——即首轮已记录的 **O-4**（无换行尾帧在 EOF 丢弃，与新文档“换行分隔 + EOF 丢弃”一致），非新回归、不阻断本次 PASS。
5. **未覆盖项不变**：Windows 实机（T-V30）、真实 DSH 插件/UI（T-I19/T-I20）。本次只报告未修改任何交付物或代码。

[Context: 使用率约 82%；最终复核 PASS，报告与三份证据目录已落盘（`T-V17-evidence/`、`T-V17-review-evidence/`、`T-V17-R01-evidence/`）；新会话仅需本报告与各 `SHA256SUMS.txt`。]
