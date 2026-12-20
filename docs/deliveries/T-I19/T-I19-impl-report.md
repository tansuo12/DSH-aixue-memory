# T-I19 — DSH 插件适配薄层实现报告

| 项 | 值 |
|---|---|
| 任务 | T-I19 DSH 插件适配薄层（Cordis 生命周期、sidecar 启动/监督/让出/降级、Remote 桥接） |
| 责任角色 | DSH-DAO 后端（dsh-backend） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 分支 | `trae/agent-i19-plugin-adapter`（基于本地 `main` = `cc336336d8bcb0636edce60260898868243b2b6e`） |
| 基线说明 | 派单写基线 `main 6be4456`；实现沙箱为浅克隆，本地 `main` 实际为 `cc33633`（`docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）`）。`6be4456` 在实现沙箱浅克隆内不可见，但在最终完整 bundle/main 历史中存在且为 `cc33633` 祖先（距 main 10 提交，`git merge-base --is-ancestor` 成立）；分支基于实际 `main` `cc33633` 新建，未改 `main` |
| 唯一主交付物 | 功能分支 `trae/agent-i19-plugin-adapter`（代码、测试与本报告） |
| 变更性质 | 增量：新增 `dao-plugin-sidecar::adapter` 模块与 5 组测试；仅修改 `src/lib.rs` 增加 `pub mod adapter;`；未改既有业务逻辑/协议/依赖/锁文件 |
| 结论 | 适配层 Rust 侧实现与自检通过：全工作区 `79 suites / 559 passed / 0 failed / 1 ignored`（基线 74/519，净增 5 suites/40 tests）；`check-deps.py` / `check-unsafe.sh` / `check-spdx-headers.py` PASS；已按独立验证观察项修复 OBS-I19-01/02，并按治理复核 T-I19G-01～08 修正文档/死代码/重复定义；**未合并 main，真实 DSH 宿主/TS 壳未接入** |

---

## 1. 范围

### 1.1 已实现（本分支）

在 `crates/adapters/dao-plugin-sidecar/src/adapter/` 新增宿主无关的 Rust 适配薄层：

| 文件 | 职责 |
|---|---|
| `adapter/mod.rs` | `PluginAdapter` 门面、`AdapterOptions`、`AdapterTick`、`AdapterError`（复用既有稳定码）、状态摘要、启动/停止/轮询/Remote 调用/让出/降级编排 |
| `adapter/lifecycle.rs` | Cordis 风格生命周期状态机（`Created/Starting/Running/Yielding/Degraded/Stopping/Stopped/Failed`）、`apply` 非阻塞、召回让出归属 `RecallOwner`、降级原因与事件历史 |
| `adapter/config_bridge.rs` | T-I16 严格 JSON 配置桥、`client-ui-dao-memory` 4 键读取/默认/校验（默认值与范围取自 `dao-config` schema 单一来源）、规范化严格 JSON 输出与 `0600` 写入、`SidecarConfig` → CLI 参数映射（与 `parse_args` 标志一致性由测试守卫） |
| `adapter/supervisor.rs` | `dao-plugin-sidecar` 启动、传输就绪等待、`initialize 1.0` 严格校验、连接 PID 归属校验、stdout 空/ stderr 分类、优雅停止/强杀、`Drop` 清理与 `--watch-stdin` 孤儿回收 |
| `adapter/remote_bridge.rs` | 版本化 Remote 桥：复用 `PROTOCOL_VERSION`/`PROTOCOL_NAME`/`SIDECAR_METHODS` 单一来源，只转发 22 个方法中的 18 个业务方法（排除 4 个生命周期/通知方法），保留外层 `RemoteResult<T>` 与负载层 `PanelRefusal` 两种信封 |
| `adapter/tools.rs` | 12 工具宿主接线：`HostToolSeams`（`sessionQuery`/证据/冷索引/语义/向量/trace）→ `ToolDependencies`、`HostToolRegistrar`、`ToolHost`、`P2BackgroundTimer`（P2 关闭/间隔 0 零到期信号） |
| `src/lib.rs` | 仅新增 `pub mod adapter;`（既有导出与行为不变） |

新增测试（`crates/adapters/dao-plugin-sidecar/tests/`）：

| 文件 | 用例数 | 覆盖 |
|---|---:|---|
| `adapter_lifecycle.rs` | 7 | `apply` 非阻塞/重启应用、让出/恢复、降级/恢复/失败路径、非法迁移、降级码词汇 |
| `adapter_config_bridge.rs` | 9 | 4 键默认值与显式值/别名归一、非正整数与类型错误定位、严格 JSON 拒绝注释与内联凭据、v0 迁移、规范化 JSON 经真实 sidecar 加载、已存在宽权限文件被收紧为 `0600`、`sidecar_args` 与 `parse_args` 标志一致性及往返解析 |
| `adapter_supervisor.rs` | 10 | 真实 sidecar 启动/`initialize 1.0`/stdout 空/优雅停止清理、崩溃重启与重启耗尽降级、缺失可执行体、双实例冲突、非法配置、召回让出、P2 定时器与遥测/P2 降级状态、门面 `fail` 进入 `Failed` 终态路径 |
| `adapter_remote_bridge.rs` | 4 | 真实 sidecar 方法调用与领域错误码、UI 方法本地拒绝、两层信封、未启动/降级拒绝、假服务协议版本不匹配/版本拒绝/未初始化/传输中断/畸形信封 |
| `adapter_tools.rs` | 4 | 门控矩阵（0/7/7/12）、P2 禁用零副作用、能力守卫 `enforced`、session 冷搜索/trace 接缝、P2 定时器与维护执行器 |
| `src/adapter/*` 内联单测 | 6 | 让出判定、非法迁移、4 键默认与 schema 单源、参数映射、两层信封、18/22 方法过滤 |

### 1.2 明确不做（边界）

- 不实现 T-I20 的 30 个 UI `@Remote` 方法、47 个 wire DTO、React UI、本地化与设置页。
- 不在本仓库新增 TypeScript 包或运行时 npm 依赖；DSH 仓库内 `dsh-plugin-adapter` Cordis/TS 壳未交付（见 §4 DEC-04）。
- 不改 `SIDECAR_METHODS`（仍 22 个）、不改 sidecar 协议 `1.0`、不改 `dao-config`/`dao-core`/`dao-memory`/`dao-standalone`/`dao-mcp` 行为与接口。
- 不实现 `daoMemoryAdmin` 写路径与 5 条固定中文 `changeReason` 串（属 DEC-01/DEC-05 的独立后端任务）。
- 不新增稳定错误码；不引入外部 crate、不修改 `Cargo.toml`/`Cargo.lock`、不使用 `unsafe`。

---

## 2. 接口说明（新增公开面）

模块入口：`dao_plugin_sidecar::adapter`。

- 生命周期：`CordisLifecycle::{apply, mark_running, set_recall_owner, degrade, recover, request_stop, mark_stopped, fail, injects_pre_step_recall, tools_available}`；`RecallOwner::{HostMemory, SubstrateAgent}`；`resolve_recall_owner(substrate_present, substrate_scope)`。
- 门面：`PluginAdapter::new(AdapterOptions) -> Result<Self, AdapterError>`；`apply()` 仅迁移状态立即返回；`start()` 启动 sidecar 并 `initialize 1.0`，失败进入 `Degraded`；`poll(now_ms) -> AdapterTick` 驱动崩溃检测/退避重启/降级与 P2 定时；`remote_call(method, params) -> RemoteResponse`；`yield_recall()/resume_recall()/set_recall_owner()`；`degrade(reason)/recover()`；`fail(category)` 进入 `Failed` 终态；`stop()`；`status() -> Value`（无路径/凭据/正文）。
- 配置桥：`BridgedConfig::{from_file, from_str, from_value, strict_json, strict_json_string, write_strict_json}`；`PanelLimits::{schema_defaults, from_document, validate, to_json}`；`sidecar_args(&SidecarConfig)`。
- 监督器：`SidecarSupervisor::new(binary, config, policy)`；`start() -> RemoteBridge`；`poll_exit()`；`stop_child(timeout_ms)`；`kill_child_now()`；`kill_child_process()`；`pid()`；`spawn_count()`。
- Remote 桥：`RemoteBridge::{connect_unix, connect_tcp_with_token_file, from_client, initialize, call, shutdown, is_bridge_method}`；`RemoteResponse::{to_remote_result_json, to_panel_json, code, value}`；`InitializeInfo`。
- 工具宿主：`ToolHost::{from_config, exposed, exposed_names, register_into, invoke, invoke_rendered, poll_p2_maintenance}`；`HostToolSeams`；`HostToolRegistrar`；`P2BackgroundTimer::{new, enabled, interval_ms, next_due_ms, poll, disable}`。
- 错误：`AdapterError` 的 `code()` 全部映射既有稳定码：`CONFIG_*`（配置）、`MEMORY_CONFLICT`（单实例/非法迁移）、`MEMORY_INPUT_INVALID`（sidecar 配置被拒/桥方法不允许）、`MEMORY_PANEL_UNAVAILABLE`（启动失败/降级/协议错误）、`MEMORY_*`（工具/核心错误透传）。`Display` 不含绝对私有路径、凭据或正文。

保守实现要点：

1. 监督器在 `initialize` 成功后额外调用 `status/get` 校验 `pid` 等于本次子进程，避免双实例冲突时误连到既有实例的 socket；不匹配归类 `AlreadyRunning` → `MEMORY_CONFLICT`。
2. 崩溃检测与重启分两轮 `poll`：检测到退出先进入 `Degraded` 并排期，下一次轮询（达到退避时间）再重启，使降级态可观察、可测试；重启次数达 `max_restarts` 后进入 `SidecarRestartExhausted`。
3. `RemoteBridge::call` 仅允许 `SIDECAR_METHODS`（22 个）中排除 `initialize/shutdown/$/cancelRequest/notifications/initialized` 4 个生命周期/通知方法后的 **18 个**业务方法；UI 方法不在白名单，本地返回 `MEMORY_INPUT_INVALID` 且不发送帧。
4. 双层信封同时提供：外层 `{ok:true,value}` / `{ok:false,error:{code}}`（T-B03 O-B03-01）与负载层 `{ok:true,value}` / `{ok:false,code}`（T-C02 §2 C2 / §10）；领域码优先取 `error.data.code`，`-32602` 映射 `MEMORY_INPUT_INVALID`，其余映射 `MEMORY_PANEL_UNAVAILABLE`。
5. P2 后台定时器只负责调度与到期信号；维护执行由宿主注入（`ToolHost::poll_p2_maintenance` 的 runner 或 `PluginAdapter::poll` 的 `p2_maintenance_due`），不改 `dao-memory` 的 `p2_gate()` 不可变访问接口。

---

## 3. 契约映射

| 契约/文档 | 本实现对应 | 证据 |
|---|---|---|
| `docs/deliveries/T-C01/contract-baseline.md` §0.1 双形态/无新稳定码/许可 | 不新增稳定错误码；复用既有 `MEMORY_*`/`CONFIG_*`；MIT SPDX 头 | `AdapterError::code`、`check-spdx-headers.py` |
| `docs/deliveries/T-C01/contract-baseline.md` §2 9 服务与全形态让出 | `substratePresent && scope == "agent"` → `Yielding`，保留工具与 pointer，停止宿主 pre-step 召回注入 | `lifecycle.rs`、`adapter_supervisor::adapter_yields...` |
| `docs/deliveries/T-C01/contract-baseline.md` §3.1 / `docs/rust-rewrite/tools-registry.md` §2.1 门控 | `ToolHost` 复用 `MemoryToolRegistry`：`toolsEnabled=false`→0，`p2Enabled=false`→7，`p2ExpansionTools=false`→7，全开→12；P2 禁用不触碰状态文件 | `adapter_tools::tool_host_gate_matrix...` |
| `docs/deliveries/T-C01/contract-baseline.md` §5.5 / `docs/deliveries/T-C02/ui-contract-baseline.md` §5 四键与常量 | `PanelLimits` 默认 20/500/20/5 与范围校验取自 `dao-config` schema 单一来源，字段路径 `plugins.client-ui-dao-memory.<key>`，`dao-memory-ui` 别名归一 | `adapter_config_bridge` 9 用例 |
| `docs/deliveries/T-C02/ui-contract-baseline.md` §2 C2/C4 版本化 RPC/scope/错误码 | 复用 `protocolVersion:"1.0"` 与 `error.data.code`；桥不实现 UI scope（浏览器不传 scope 由 T-I20 Host Remote 负责） | `remote_bridge.rs` |
| `docs/deliveries/T-C02/ui-contract-baseline.md` §10 错误码映射 | 只复用既有码；降级码 `MEMORY_PANEL_UNAVAILABLE` / `MEMORY_TELEMETRY_DISABLED` / `MEMORY_DISABLED` | `lifecycle.rs`、`status()` |
| `docs/deliveries/T-C02/ui-contract-baseline.md` §12 解耦点 | 适配层不依赖 Cordis/React；`apply` 非阻塞；Remote 桥传输无关；P2 定时器与工具接缝由宿主注入 | `mod.rs`、`tools.rs` |
| `docs/rust-rewrite/sidecar-ipc.md` §4.3/§4.4/§5/§6 | `initialize 1.0` 严格校验；参数映射覆盖 `--config/--transport/--socket/--listen/--token-file/--lock-file/--ledger/--watch-stdin/--parent-pid/--idle-timeout-ms`；stdout 空；`--watch-stdin`+`--parent-pid` 孤儿回收；单实例冲突归类 | `supervisor.rs`、`config_bridge.rs`、`adapter_supervisor` |
| `docs/rust-rewrite/sidecar-ipc.md` §4.9 / `docs/rust-rewrite/mcp-tools.md` 边界 | 不改 MCP 六工具与版本号；不把 MCP 版本当 sidecar 版本；不改 sidecar 22 方法 | `git diff` 仅新增模块与 `lib.rs` 1 行 |
| `docs/rust-rewrite/standalone.md` 独立形态 | 不改 `dao-standalone`；配置桥产物可被同一严格加载器与 sidecar 加载 | `adapter_config_bridge::normalized_strict_json...` |
| `docs/rust-rewrite/config-extensions.md` §9 / §11.2 | 仅消费 `load_config_*` / `ResolvedConfigDocument` / `ConfigError`；内联凭据由 `dao-config` 拒绝且不回显 | `adapter_config_bridge` |
| 官方对照面（`docs/rust-rewrite/dsh-official-baseline.md`，HEAD `9e7a095…`）【外部历史】 | 本适配层为宿主无关 Rust 核心，不调用 DSH TS 宿主 API（无 `AgentRegistry.register` 等漂移风险）；真实官方 UI/MCP 对照未运行 | §6 未覆盖项 |

> 外部历史/历史来源引用按仓库惯例标注【外部历史】；契约与说明文档均使用仓库路径。

---

## 4. DEC-01～DEC-09 处理

| 编号 | 本任务处理（保守，不擅自扩展对外行为） |
|---|---|
| DEC-01 / DEC-02（30 个 UI 方法后端落点、sidecar 是否新增 admin/UI RPC） | 不扩展 `SIDECAR_METHODS`（仍 22 个），不改 `docs/rust-rewrite/sidecar-ipc.md`「不把 UI 专有 DTO 写死进 sidecar」口径；`RemoteBridge` 只转发 22 个中的 **18 个**业务方法（排除 `initialize`/`shutdown`/`$/cancelRequest`/`notifications/initialized` 4 项）并本地拒绝 UI 方法（`MEMORY_INPUT_INVALID`）。30 方法后端能力留给独立后端任务/T-I20 裁定 |
| DEC-03（失败信封） | 按 `docs/deliveries/T-B03/dsh-baseline-recheck.md` O-B03-01 的澄清分层实现：外层 `RemoteResult<T>` 用 `{ok:false,error:{code}}`，DAO 负载层用 `{ok:false,code}`；两种序列化均由 `RemoteResponse` 提供并测试，不新增码 |
| DEC-04（代码/交付仓库位置） | 本任务派单明确要求在本仓库功能分支以 `cargo test` 验证，故在 `dao-plugin-sidecar::adapter` 交付宿主无关 Rust 适配核心（增量、无 TS/npm 依赖）；DSH 仓库内 Cordis/TS 壳未在本分支交付，列为未覆盖项 |
| DEC-05（固定中文串与 UI 本地码发射层） | 不实现管理面写路径与 5 条固定中文串（无第二份事实源）；不新增错误码，仅在适配层复用既有 `MEMORY_PANEL_UNAVAILABLE`/`MEMORY_TELEMETRY_DISABLED`/`MEMORY_DISABLED` 等词汇 |
| DEC-06（`docs/deliveries/T-C01/contract-baseline.md` 权威副本 / 历史非官方 TS 包快照缺失）【外部历史】 | 未使用历史非官方 TS 包快照（9 个 TS 包）；以本工作区实际契约为输入并记录实测 sha256：`docs/deliveries/T-C01/contract-baseline.md` `98d21b2e…`、`docs/deliveries/T-C02/ui-contract-baseline.md` `679b1386…`、`docs/rust-rewrite/sidecar-ipc.md` `0744b53a…`、`docs/rust-rewrite/standalone.md` `df4f9bc8…`、`docs/rust-rewrite/tools-registry.md` `cfefdaa7…`（与共享输入差距分析记录哈希不同，属基线 `cc33633` 文档更新；未自行改写契约） |
| DEC-07（DSH 引擎基线）【外部历史】 | 不调用 DSH 宿主 API；真实宿主接口复核与实测留给 T-I19 宿主接线/T-I21；官方快照坐标沿用 `9e7a095…` |
| DEC-08（reject/rebuildVectorIndex 补测） | 不属本任务（T-I20 宿主 spec）；未扩大范围 |
| DEC-09（contentHash 规范化） | 本适配层不计算 `contentHash`（写路径不在 T-I19）；未自定规则，留给写路径任务裁定与 golden 用例 |

其他契约歧义保守选择：配置桥对缺失 `client-ui-dao-memory` 时补默认 4 键并重新严格加载自检；规范化 JSON 写入使用 `0600`；监督器强制 `--watch-stdin` 并在未指定时绑定当前父 PID；stderr 仅保留尾部 16 行、每行截断 256 字符用于分类，不进入日志/错误正文。

---

## 5. 测试与验证证据（自检，非独立验证）

### 5.1 环境适配（必须披露）

- 本沙箱无预装 Rust 工具链，且 `rust-toolchain.toml` 钉的 `1.100.1` 在可用镜像不存在（下载 404）；为执行测试，本地安装 `rustc/cargo 1.96.0` 并用 `--ignore-rust-version` 运行。**未修改仓库内 `rust-toolchain.toml`、`Cargo.toml`、`Cargo.lock`**；CI/独立验证应在固定 `1.100.1` 上复跑。
- 沙箱无系统 gcc，使用 `python3 -m ziglang cc` 包装为 `cc/ar`（仅环境变量，不写入仓库）。
- `cargo-deny` 未安装，`check-license-policy.py` 因无法运行 `cargo deny` 返回 FAIL（其自身包表达式检查 68/68 允许）；任务验收列出的三项门禁（deps/unsafe/SPDX）均 PASS。

### 5.2 原始命令与结果

```text
cargo check --ignore-rust-version --workspace --all-targets --locked
exit=0，0 warning

cargo test --ignore-rust-version --workspace --locked
exit=0
suites=79 passed=559 failed=0 ignored=1
（基线 main cc33633：74 suites / 519 passed / 0 failed / 1 ignored；净增 5 suites / 40 tests）

git diff --check main...HEAD
exit=0（无尾随空白/EOF 多余空行）

cargo test --ignore-rust-version -p dao-plugin-sidecar --locked
lib 16 passed（基线 10，+6）
adapter_config_bridge 9 passed
adapter_lifecycle 7 passed
adapter_remote_bridge 4 passed
adapter_supervisor 10 passed
adapter_tools 4 passed
既有 sidecar 测试（service_methods/server_transport/tcp_auth/binary_lifecycle 等）全部保持通过

python3 scripts/check-deps.py
workspace_members=8
tier1_external_total=16 (limit=60) PASS
tier2_external_total=60 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
RESULT=PASS

bash scripts/check-unsafe.sh
crates_checked=8
forbid_unsafe_code=OK (8/8 crate roots)
unsafe_token_occurrences=0
RESULT=PASS

python3 scripts/check-spdx-headers.py
scanned_files=199
spdx_header_files=OK (199/199)
RESULT=PASS
```

### 5.3 测试覆盖对照（启动、监督、让出、降级、错误路径）

- 启动：真实 sidecar 启动、`initialize 1.0`、`status/get`、`tools/list`、stdout 为空、socket 清理（`adapter_supervisor::supervisor_starts_initializes_and_stops_with_empty_stdout`、`adapter_applies_starts_reports_status_and_stops_cleanly`）。
- 监督：强杀后 `poll` 观察到降级 → 退避重启（PID 变化）→ 再次强杀重启耗尽降级且不再无限重启（`adapter_restarts_after_crash_then_degrades_when_restarts_exhausted`）。
- 让出：`substratePresent && scope=="agent"` 进入 `Yielding`，不注入 pre-step 召回、工具与 pointer 保留、Remote 仍可用；恢复后回到 `Running`；`host` scope 不让出（`adapter_yields_pre_step_recall_to_substrate_agent_but_keeps_tools_and_pointer`、`adapter_lifecycle`）。
- 降级：缺失可执行体、启动失败、重启耗尽、未启动调用均返回 `MEMORY_PANEL_UNAVAILABLE`；P2 关闭/遥测关闭在 `status` 中给出既有码；P2 定时器禁用时不产生到期信号。
- 错误路径：双实例冲突 `MEMORY_CONFLICT`（无路径泄露）、非法配置 `MEMORY_INPUT_INVALID`、协议版本不匹配/版本拒绝/未初始化/传输中断/畸形信封、严格 JSON 注释/内联凭据拒绝、非法 4 键值与类型、能力守卫拒绝、无 Session trace 固定文本。
- 门面失败路径：`PluginAdapter::fail("fatal_test")` 进入 `Failed` 终态，`poll` 终态早返回、`remote_call` 返回 `MEMORY_PANEL_UNAVAILABLE`、`stop` 进入 `Stopped`（`adapter_facade_fail_enters_failed_and_poll_is_terminal`）；`CordisLifecycle` 单测另行覆盖状态机失败迁移。
- 配置单源：`PanelLimits` 默认值与范围从 `dao-config` 的 `CLIENT_UI_DAO_MEMORY_FIELDS` 派生；`sidecar_args` 输出标志集合与 `SidecarConfig::parse_args` 源码标志集合一致且可往返解析（`sidecar_args_match_parser_flags_and_round_trip`）。
- 配置桥：规范化严格 JSON 经真实 sidecar 加载（`config.loaded=true`、`configVersion=1`）。

### 5.4 独立验证观察项修复（OBS-I19-01 / OBS-I19-02）

上一轮 `fb2815c` 独立验证（已被现行共享输入 `T-I19-verification-report.md` 取代，留档于 `T-I19-verification-report-fb2815c-superseded.md`）【外部历史】：在固定 `1.100.1` 复跑 PASS（79 suites / 556 passed / 0 failed / 1 ignored；三项门禁 PASS；22 方法声明 / 18 方法桥白名单边界与双层信封、配置、12 工具门控通过）。本次仅修复两个低危观察项，范围不变：

| 编号 | 修复 | 回归证据 |
|---|---|---|
| OBS-I19-01 | `BridgedConfig::write_strict_json` 在写入并 `flush` 后，Unix 上显式调用 `file.set_permissions(0o600)`，使已存在的宽权限目标文件也被收紧（此前 `OpenOptionsExt::mode(0600)` 仅对新建文件生效） | `adapter_config_bridge::write_strict_json_tightens_existing_wider_permissions`：预建 `0666` 文件 → 写入后断言 `0600` 且可重新严格加载；新建文件同样断言 `0600` |
| OBS-I19-02 | 清除 `adapter/mod.rs` 与 `adapter/supervisor.rs` 文件尾多余空行（并统一所有新增 adapter 源文件仅保留单个结尾换行） | `git diff --check main...HEAD` exit 0 |

OBS 修复后本地自检（本沙箱 `1.96.0 --ignore-rust-version`）：79 suites / 557 passed / 0 failed / 1 ignored；三项门禁 PASS；随后治理复核修复后为 79 suites / 559 passed（见 §5.5）。

### 5.5 治理复核修复记录（T-I19G-01～T-I19G-08）

治理复核报告（共享输入 `T-I19-governance-report.md`）【外部历史】结论 CONDITIONAL（0 阻塞 / 8 非阻塞）；本分支逐条处置如下：

| 编号 | 处置 | 证据 |
|---|---|---|
| T-I19G-01 | 基线说明改为事实表述：`6be4456` 在实现沙箱浅克隆内不可见，但在完整 bundle/main 历史中存在且为 `cc33633` 祖先（距 main 10 提交）；分支基于 `cc33633` | 本报告头部“基线说明” |
| T-I19G-02 | 报告术语改为现行规范“历史非官方 TS 包快照（9 个 TS 包）”，清除已废止旧术语 | 本报告 §4 DEC-06 |
| T-I19G-03 | 统一口径为“22 个方法中的 18 个业务方法（排除 `initialize`/`shutdown`/`$/cancelRequest`/`notifications/initialized`）”；报告 §2、§4、§6 与桥过滤测试一致 | `adapter::remote_bridge::tests::bridge_method_filter_excludes_lifecycle_methods` 断言 `allowed == 18` |
| T-I19G-04 | 外部历史/历史来源行补【外部历史】标记；契约与说明文档引用统一为仓库路径（如 `docs/rust-rewrite/sidecar-ipc.md`、`docs/rust-rewrite/standalone.md`、`docs/rust-rewrite/dsh-official-baseline.md`） | 本报告 §3/§4/§5 |
| T-I19G-05 | 删除未构造的 `AdapterError::AlreadyRunning` 与 `StartupCategory::ProtocolRejected` 变体及匹配/标签测试 | `adapter/mod.rs`、`adapter/supervisor.rs`、`adapter_supervisor::startup_categories_use_safe_labels` |
| T-I19G-06 | 删除未使用导出与测试辅助：`LifecycleState::is_running`、`SidecarSupervisor::{config, is_child_running}`、`ToolHost::p2_timer_mut`、`RemoteBridge::set_read_timeout`、`tests/adapter_support::wait_until` | `adapter/lifecycle.rs`、`adapter/supervisor.rs`、`adapter/tools.rs`、`adapter/remote_bridge.rs`、`tests/adapter_support/mod.rs` |
| T-I19G-07 | 门面新增 `PluginAdapter::fail(category)` 真实失败入口（清理 remote/定时器并终止 sidecar），`poll` 的 `Failed` 终态分支可达并补门面测试 | `adapter_facade_fail_enters_failed_and_poll_is_terminal` |
| T-I19G-08 | `PanelLimits` 默认值与范围校验从 `dao-config` `CLIENT_UI_DAO_MEMORY_FIELDS` 派生；已删除 `validate_panel_limits`，`read_limit` 为 schema 驱动的私有 helper（经 `limit_spec`/`schema_default`/`validate_limit`/`limit_path` 单一校验路径）；`sidecar_args` 与 `SidecarConfig::parse_args` 增加标志一致性与往返解析测试 | `adapter::config_bridge::tests::defaults_match_contract_and_dao_config_schema`、`adapter_config_bridge::sidecar_args_match_parser_flags_and_round_trip` |

治理修复后本地自检（本沙箱 `1.96.0 --ignore-rust-version`）：79 suites / 559 passed / 0 failed / 1 ignored；`git diff --check main...HEAD` exit 0；三项门禁 PASS。本 tip `3cb6504` 已由共享输入 `T-I19-verification-report.md`【外部历史】在固定 `1.100.1` 复跑 PASS（79 suites / 559 passed / 0 failed / 1 ignored；三项门禁 PASS；`git diff --check` exit 0）；治理全量重扫待执行。

### 5.6 第二轮治理重扫修复（T-I19G-09 / OBS-I19-3cb-01～03）

第二轮治理重扫报告（共享输入 `T-I19-governance-report.md` §8）【外部历史】结论 CONDITIONAL（0 阻塞 / 1 非阻塞，初轮 T-I19G-01～08 全部关闭）；本分支仅修改报告与测试辅助，不改行为：

| 编号 | 处置 | 证据 |
|---|---|---|
| T-I19G-09 | §5.4 对上一轮 `fb2815c`（556 passed）的引用改为留档文件名 `T-I19-verification-report-fb2815c-superseded.md`，不再指向已被 `3cb6504`/559 取代的现行共享报告 | 本报告 §5.4 |
| OBS-I19-3cb-01 | §6 第 7 项更新为当前事实：`3cb6504` 已由共享输入 `T-I19-verification-report.md` 在固定 `1.100.1` 复跑 PASS（79 suites / 559 passed / 0 failed / 1 ignored；三项门禁 PASS），删除过时的“新 tip 待复跑”表述 | 本报告 §6 第 7 项 |
| OBS-I19-3cb-02 | 移除 `tests/adapter_support/mod.rs` 的模块级 `#![allow(dead_code)]`；仅对在部分独立集成测试 crate 中未使用的 7 个共享辅助逐项标注 `#[allow(dead_code)]`（`sidecar_bin`/`base_config_value`/`write_config`/`sidecar_config`/`adapter_options`/`poll_until`/`new_started_adapter`），`temp_dir` 无需标注；文件头注释说明原因 | `cargo check --ignore-rust-version -p dao-plugin-sidecar --all-targets --locked` 0 warning |
| OBS-I19-3cb-03 | G-08 行改为精确表述：`validate_panel_limits` 已删除，`read_limit` 为 schema 驱动的私有 helper（见 §5.5 T-I19G-08 行） | 本报告 §5.5 T-I19G-08 行 |

第二轮修复后本地自检（本沙箱 `1.96.0 --ignore-rust-version`）：79 suites / 559 passed / 0 failed / 1 ignored；`git diff --check main...HEAD` exit 0；三项门禁 PASS；`3cb6504` 已由固定 `1.100.1` 复跑 PASS（见 §5.5/§6），本轮仅修改报告与测试辅助、行为不变。

### 5.7 复跑命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
```

> 在固定 `1.100.1` 环境直接执行上述命令；本沙箱因工具链缺失使用了 §5.1 的适配参数。

---

## 6. 未覆盖项与风险

1. **真实 DSH 宿主/Cordis TS 壳未接**：本分支交付宿主无关 Rust 适配核心；DSH 仓库内 `dsh-plugin-adapter` TS 包（Cordis `apply`/`dispose`、`ctx.tools.register`、`sessionQuery` 真实宿主实现、`agent/pre-step` 事件接线）不在本仓库，未实现、未实测。
2. **T-I20 范围未实现**：30 个 UI Remote 方法、47 个 DTO、React UI、本地化、独立形态最小客户端均未改动；`RemoteBridge` 目前只转发 22 个 sidecar 方法中的 18 个业务方法（排除 4 个生命周期/通知方法），UI 方法本地返回 `MEMORY_INPUT_INVALID`。
3. **管理面写路径/固定中文串未实现**：`daoMemoryAdmin` 30 方法所需后端能力与 5 条固定中文 `changeReason` 串未在本任务落地；依赖 DEC-01/DEC-05 的后续裁定与任务。
4. **P2 维护执行依赖宿主**：`P2BackgroundTimer` 与 `ToolHost::poll_p2_maintenance` 只做调度/到期通知；实际 `run_p2_maintenance` 需宿主注入执行器（未改 `dao-memory` 的 `p2_gate()` 接口）。
5. **传输覆盖**：真实 sidecar 集成测试覆盖 Unix socket；`RemoteBridge::connect_tcp_with_token_file` 与监督器 TCP 启动路径已实现但未加真实 TCP 集成用例（T-I17 `tcp_auth` 既有测试保持通过）。
6. **平台/环境**：Windows x64 未实测（`--watch-stdin` 孤儿回收依赖管道关闭，`--parent-pid` 仅 Linux）；真实 embedding/Node ≥24.9/DSH 宿主环境未具备。
7. **工具链与门禁**：本沙箱未在 `1.100.1` 上验证；共享输入 `T-I19-verification-report.md`【外部历史】已对 `3cb6504` 在固定 `1.100.1` 复跑 PASS（79 suites / 559 passed / 0 failed / 1 ignored；三项门禁 PASS；`git diff --check` exit 0）。`cargo-deny`/`cargo-audit` 未运行（未新增依赖，`Cargo.lock` 未改）；治理复核（T-I19G 全量重扫）待执行，本报告不构成“可用”声明。

---

## 7. 交付与手工步骤

```bash
# 检出功能分支（未合并 main）
git fetch origin
git checkout trae/agent-i19-plugin-adapter

# 验证
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py

# 回滚本任务（仅新增文件 + lib.rs 1 行）
git diff --stat main...HEAD
```

变更文件清单（相对 `main`）：

- 修改：`crates/adapters/dao-plugin-sidecar/src/lib.rs`（+1 行 `pub mod adapter;`）
- 新增：`crates/adapters/dao-plugin-sidecar/src/adapter/{mod,lifecycle,config_bridge,supervisor,remote_bridge,tools}.rs`
- 新增测试：`crates/adapters/dao-plugin-sidecar/tests/adapter_{config_bridge,lifecycle,remote_bridge,supervisor,tools}.rs`、`tests/adapter_support/mod.rs`
- 新增报告：`docs/deliveries/T-I19/T-I19-impl-report.md`
- 未改：`Cargo.toml`、`Cargo.lock`、`deny.toml`、既有 crate 业务代码、契约文档、`main`。
