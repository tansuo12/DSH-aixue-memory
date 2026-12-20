# T-I19 独立验证报告（fb2815c / PR #2）

- 任务：T-I19 DSH 插件适配薄层独立验证
- 验证角色：DSH-DAO测试
- 日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/`
  - 分支：`trae/agent-i19-plugin-adapter`
  - 提交：`fb2815c8f222c43757c8f4b41f94f562ac7e4596`
  - bundle 基线 `main`：`cc336336d8bcb0636edce60260898868243b2b6e`
- 验证方式：先 `sha256sum -c`，再从 bundle 干净 clone 到 `/tmp/ti19-repo`；在该独立检出点执行全部检查。

## 1. 最终结论

| 验证对象 | 结论 | 说明 |
|---|---|---|
| 输入取证包完整性 | **PASS** | `sha256sum -c` 13/13 OK；`git bundle verify` 通过 |
| 分支 `fb2815c` 代码/测试/门禁/范围 | **PASS** | 本地在固定工具链 `1.100.1` 上复现 79 suites / 556 passed / 0 failed / 1 ignored；三项门禁 PASS；仅增量代码、无依赖/锁文件/既有业务改动 |
| DEC-04 下 T-I19 原始全范围 | **存在任务缺口（未关闭）** | DSH 仓库 `dsh-plugin-adapter` Cordis/TS 壳未交付；本分支交付的是宿主无关 Rust 适配核心，不能据此宣称 T-I19 端到端完成 |

**最终判定：PASS（仅限本分支交付的 Rust 适配核心及本轮验证项 1–3、5）；DEC-04 的 DSH 仓库 Cordis/TS 壳未交付构成任务范围缺口（非代码缺陷），需 manager/用户决策是否另派 TS 壳任务；不掩盖、不将其表述为“T-I19 全量完成”。**

## 2. 验证用例与结果

| # | 验收项 | 结果 | 证据摘要 |
|---|---|---|---|
| 1 | `cargo test --workspace --locked`；`check-deps.py` / `check-unsafe.sh` / `check-spdx-headers.py`；增量代码；`SIDECAR_METHODS` 仍 22；无依赖/锁/既有业务改动；无 merge、未合并 main | **PASS** | 79/556/0/1；三项门禁 PASS；`Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`deny.toml` diff=0；`dao-ipc-protocol` diff=0，`SIDECAR_METHODS`=22；既有 sidecar 源码 0 改动（仅 `lib.rs` +1 行 `pub mod adapter;`）；0 merge；分支未进 main |
| 2 | 对照任务范围：PluginAdapter、CordisLifecycle、BridgedConfig、SidecarSupervisor、RemoteBridge、ToolHost 六项能力 | **PASS** | 逐项代码与测试复核见 §5；全部目标 API 存在，行为/错误路径/真实 sidecar 集成测试通过 |
| 3 | 测试覆盖启动、监督、让出、降级、错误路径；日志与错误串不含凭据/绝对路径 | **PASS**（附 1 条安全加固观察） | 新 5 个测试套件 31 用例 + 内联 6 用例；错误字符串断言无 `sk-secret-value`/临时目录路径；生产 adapter 无日志/凭据输出；观察项见 OBS-I19-01 |
| 4 | 明确评估 DEC-04 下 DSH 仓库 Cordis/TS 壳未交付是否构成任务缺口 | **已评估：构成任务缺口** | 见 §6；非代码缺陷，不掩盖；分支无任何 TS/Cordis 壳文件，仅 Rust 核心 |
| 5 | 工具链差异（1.96.0 vs 钉死 1.100.1）如实记录，不放宽/伪造 | **PASS（记录并已在 1.100.1 复跑）** | 包内日志为 1.96.0 + `--ignore-rust-version`；本环境用 `rustc/cargo 1.100.1` 未加 `--ignore-rust-version` 复跑，结果相同；见 §3 |

## 3. 输入校验、测试与工具链

### 3.1 输入包校验

```text
$ (cd .../T-I19 && sha256sum -c SHA256SUMS.txt)
T-I19-branch.bundle: OK
T-I19-impl-report.md: OK
cargo-check.log: OK
cargo-test.log: OK
check-deps.log: OK
check-unsafe.log: OK
check-spdx.log: OK
changed-files.txt: OK
bundle-verify.log: OK
environment.log: OK
exit-codes.txt: OK
TOOLCHAIN-NOTES.txt: OK
MANIFEST.txt: OK
sha_rc=0 ok=13 failed=0

$ git bundle verify T-I19-branch.bundle
The bundle contains these 3 refs:
fb2815c8f222c43757c8f4b41f94f562ac7e4596 HEAD
cc336336d8bcb0636edce60260898868243b2b6e refs/heads/main
fb2815c8f222c43757c8f4b41f94f562ac7e4596 refs/heads/trae/agent-i19-plugin-adapter

$ git -C /tmp/ti19-repo rev-parse HEAD/origin/main
fb2815c8f222c43757c8f4b41f94f562ac7e4596
cc336336d8bcb0636edce60260898868243b2b6e
```

共享 `T-I19-impl-report.md` 与分支内 `docs/deliveries/T-I19/T-I19-impl-report.md` 的 SHA-256 均为 `5667bd38ddef7a0ac17aac2e734f23dd4bb728657d676a3322c660c94a5e81b4`。

### 3.2 本环境独立执行（固定工具链 1.100.1）

```text
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
active-toolchain: 1.100.1-x86_64-unknown-linux-gnu (overridden by /tmp/ti19-repo/rust-toolchain.toml)

$ cargo check --workspace --all-targets --locked
CHECK_EXIT=0（0 warnings / 0 errors）

$ cargo test --workspace --locked
suites=79 passed=556 failed=0 ignored=1
TEST_EXIT=0
```

新增/变更 sidecar 套件在本环境实跑明细：

```text
unittests src/lib.rs (dao-plugin-sidecar): 16 passed（基线 10，+6 内联用例）
tests/adapter_config_bridge.rs:  7 passed
tests/adapter_lifecycle.rs:      7 passed
tests/adapter_remote_bridge.rs:  4 passed
tests/adapter_supervisor.rs:     9 passed
tests/adapter_tools.rs:          4 passed
```
（+31 集成测试 + 6 内联测试 = +37 tests；基线 74 suites / 519 passed → 79 suites / 556 passed。）

静态门禁：

```text
$ python3 scripts/check-deps.py
workspace_members=8
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 8/8)
workspace_internal_runtime_edges=13
tier1_external_total=16 PASS
tier2_external_total=60 PASS
tier3_crosscheck_vs_tier1=MATCH PASS
RESULT=PASS（exit 0）

$ bash scripts/check-unsafe.sh
crates_checked=8
forbid_unsafe_code=OK (8/8 crate roots)
unsafe_token_occurrences=0
RESULT=PASS（exit 0）

$ python3 scripts/check-spdx-headers.py
scanned_files=199
spdx_header_files=OK (199/199)
RESULT=PASS（exit 0）
```

测试后 `git status --porcelain=v1 -b` 仍为干净分支。完整原始日志：`evidence/local-check-test-gates.log`。

### 3.3 工具链差异记录（不放宽、不伪造）

- 输入包 `environment.log` / `TOOLCHAIN-NOTES.txt` 记录：包内 `cargo-check.log` 与 `cargo-test.log` 由 **rustc/cargo 1.96.0 + `--ignore-rust-version`**（Zig `cc/ar` 包装）生成，原因是生成方沙箱无 1.100.1 工具链；包内日志汇总同为 79/556/0/1。
- 本验证环境实际安装并使用了仓库钉死版本 **rustc/cargo 1.100.1**，未使用 `--ignore-rust-version`，也未修改仓库工具链/依赖/锁文件；结果同样为 **79 suites / 556 passed / 0 failed / 1 ignored**。
- 因此工具链差异作为**输入包生成环境的限制记录**保留，不被用来放宽断言；本报告的 PASS 依据是本环境在钉死 1.100.1 上的独立执行。
- 包内 `cargo-deny`/`cargo-audit` 未安装、`check-license-policy.py` 未作为必须日志（会调用 `cargo deny`）；本轮也未新增依赖，未把这些未执行项表述为通过。

## 4. 范围、增量性与协议不变量

```text
main/base = cc336336d8bcb0636edce60260898868243b2b6e
HEAD      = fb2815c8f222c43757c8f4b41f94f562ac7e4596（单提交，parent=cc33633）
merge_commits=0；base_ancestor=0（基于 main）；head_in_main=1（未合并 main）
changed_files=14，+3763/-0
  A crates/adapters/dao-plugin-sidecar/src/adapter/{mod,lifecycle,config_bridge,remote_bridge,supervisor,tools}.rs
  M crates/adapters/dao-plugin-sidecar/src/lib.rs（仅 +1 行 `pub mod adapter;`）
  A crates/adapters/dao-plugin-sidecar/tests/adapter_{config_bridge,lifecycle,remote_bridge,supervisor,tools}.rs
  A crates/adapters/dao-plugin-sidecar/tests/adapter_support/mod.rs
  A docs/deliveries/T-I19/T-I19-impl-report.md
```

- **仅增量代码**：`git diff` 显示除 `lib.rs` 新增 `pub mod adapter;` 外，既有 sidecar 源码/测试 0 改动；无其他业务模块改动。
- **依赖/锁文件未改**：`Cargo.toml`（根及成员）、`Cargo.lock`、`rust-toolchain.toml`、`deny.toml`、`scripts/` diff 均为 0。
- **协议不变量**：`crates/adapters/dao-ipc-protocol/src/lib.rs` diff=0；`SIDECAR_METHODS` 仍为 **22** 项（`initialize`, `ping`, `shutdown`, `status/get`, `config/get`, `capability/issue`, `recall/assemble_context`, `recall/awaken`, `tools/list`, `tools/call`, `admin/capability/{grant,revoke,release,list,check}`, `admin/p2/status`, `write_facet`, `assemble_context`, `awaken`, `check_capability`, `$/cancelRequest`, `notifications/initialized`）；`PROTOCOL_VERSION` 仍 `"1.0"`。
- 分支清单与包内 `changed-files.txt` 完全一致。**无 merge、未合并 main。**
- 非功能性小项：`git diff --check` 报 `adapter/mod.rs:559` 与 `adapter/supervisor.rs:405` 文件尾多一个空行（OBS-I19-02，纯格式）。

## 5. 逐项功能审计（验证项 2）

### 5.1 PluginAdapter（`src/adapter/mod.rs`）

- 公开方法齐全：`apply`（`:294`）、`start`（`:300`）、`poll`（`:377`）、`remote_call`（`:446`）、`yield_recall`（`:328`）、`resume_recall`（`:333`）、`degrade`（`:360`）、`recover`（`:367`）、`stop`（`:486`）、`status`（`:507`）；`AdapterOptions::from_bridged` 从配置桥带出 4 键上限与 memory 开关（`:193-207`）。
- `apply` 非阻塞；`start` 失败进入 `Degraded` 并返回安全错误；`poll` 驱动崩溃检测、退避重启、重启耗尽降级与 P2 定时；`remote_call` 在非 Running/Yielding 或桥缺失时返回 `MEMORY_PANEL_UNAVAILABLE`，传输失败触发降级并排期重启；`stop` 请求 shutdown、关闭子进程并进入 Stopped；`status` 仅输出状态/上限/标志/降级原因，不含路径/凭据/正文。
- `AdapterError::code()` 全部映射既有 `CONFIG_*`/`MEMORY_*` 码，无新增稳定码；`Display` 不拼接绝对路径（`Startup` 只带分类与 `io::ErrorKind`）。
- 测试覆盖：`adapter_applies_starts_reports_status_and_stops_cleanly`、`adapter_restarts_after_crash_then_degrades_when_restarts_exhausted`、`adapter_start_failure_degrades_and_missing_binary_is_reported_safely`、`adapter_second_instance_conflict_maps_to_memory_conflict_without_paths`、`adapter_yields_pre_step_recall_to_substrate_agent_but_keeps_tools_and_pointer`、`adapter_p2_timer_runs_only_when_enabled_and_due` 等。

### 5.2 CordisLifecycle 状态机与让出（`src/adapter/lifecycle.rs`）

- 8 态：`Created/Starting/Running/Yielding/Degraded/Stopping/Stopped/Failed`（`:13-22`）；`apply` 非阻塞 `Created/Stopped → Starting`；`mark_running` 按 owner 进入 `Running` 或 `Yielding`；`degrade`/`recover`（Yielding 下降级后恢复回 Yielding）；`request_stop`/`mark_stopped`/`fail` 路径与非法迁移拒绝均显式实现。
- 让出判定 `resolve_recall_owner`：仅 `substrate_present && substrate_scope == Some("agent")` 归 `SubstrateAgent`（`:63-69`）；`injects_pre_step_recall` 仅 HostMemory + Running + memory_enabled + auto_recall 为 true（`:305-310`）；`tools_available` 在 Starting/Running/Yielding/Degraded 保留（`:313-321`），让出不丢工具与 pointer。
- 测试覆盖：7 个生命周期集成用例 + 内联 2 用例（apply 非阻塞/重启应用、让出/恢复、幂等、降级/恢复/失败、非法迁移、降级码既有词汇）。

### 5.3 BridgedConfig（`src/adapter/config_bridge.rs`）

- 4 键默认 **20 / 500 / 20 / 5**（`:39-48`）；`read_limit` 只接受 1..=u32::MAX 整数，非正整数/错误类型分别返回 `CONFIG_FIELD_RANGE`/`CONFIG_FIELD_TYPE` 并带字段路径 `plugins.client-ui-dao-memory.<key>`（`:81-106`）；别名 `dao-memory-ui` 经 `dao-config` 归一到 `client-ui-dao-memory`（测试 `bridge_reads_explicit_limits_through_plugin_alias` 验证归一后别名键消失）。
- `from_loaded` 输出规范化严格 JSON 并重新通过 `load_config_value` 自检（`:135-176`）；`strict_json_string`/`write_strict_json` 可被 `dao-config` 与真实 sidecar 重新加载（测试 `bridge_applies...`、`normalized_strict_json_is_accepted_by_real_sidecar`）；内联凭据被 `dao-config` 拒绝且错误串不含 `sk-secret-value`。
- `sidecar_args` 覆盖 `--config/--transport/--socket/--listen/--token-file/--lock-file/--ledger/--queue-capacity/--max-connections/--max-request-bytes/--max-response-bytes/--timeout-ms/--graceful-timeout-ms/--parent-poll-ms/--idle-timeout-ms/--watch-stdin/--parent-pid`，真实 sidecar 启动测试验证可消费。
- 观察：`write_strict_json` 仅通过 `OpenOptionsExt::mode(0o600)` 约束新建文件；若目标文件已存在且权限更宽，不会重新 `chmod`（OBS-I19-01，非本轮验收阻断项）。

### 5.4 SidecarSupervisor（`src/adapter/supervisor.rs`）

- 构造时强制 `watch_stdin = true`，未指定 `parent_pid` 时绑定当前进程 PID（`:212-215`）；`start` 仅允许单子进程，启动后等待传输就绪、`initialize` 严格校验协议 `1.0`，再调用 `status/get` 核对 `pid` 等于本次子进程 PID（`:250-319`），防止误连其他实例 socket。
- 优雅停止：`stop_child` 关闭 stdin（触发 `--watch-stdin` EOF）、等待退出、超时强杀并 join stdout/stderr（`:363-379`）；`kill_child_now`/`Drop` 兜底清理（`:391-404`）；stdout 字节计数、stderr 尾部最多 16 行/每行 256 字符仅用于分类。
- 测试覆盖：真实 sidecar 启动/`initialize 1.0`/ADR 列表/stdout 空/优雅停止/socket 清理（`supervisor_starts_initializes_and_stops_with_empty_stdout`）；崩溃重启与耗尽（`adapter_restarts_after_crash...`）；缺失可执行体、双实例冲突、非法配置（均检查错误串不含临时路径）；既有 `tcp_auth`、`binary_lifecycle` 等保持通过。真实 TCP 的 adapter 路径无单独新集成用例（见 §8）。

### 5.5 RemoteBridge（`src/adapter/remote_bridge.rs`）

- 协议名/版本/方法清单全部引用 `dao-ipc-protocol` 单一来源（`:15,147-213,216-222`）；`initialize` 严格校验 `PROTOCOL_NAME` 与 `PROTOCOL_VERSION=1.0`，不降级协商；拒绝时保留 rpc_code/supported 列表。
- 方法白名单 `is_bridge_method`：仅允许 `SIDECAR_METHODS` 中的方法，并排除 `initialize`/`shutdown`/`$/cancelRequest`/`notifications/initialized`（这些由专门 API/协议流程处理）；30 个 UI 方法不在白名单，本地直接返回 `MEMORY_INPUT_INVALID`，不发送帧（测试 `bridge_method_filter...`、`remote_bridge_initializes...`）。
- 双层信封：外层 `to_remote_result_json()` = `{ok:true,value}` / `{ok:false,error:{code}}`；负载层 `to_panel_json()` = `{ok:true,value}` / `{ok:false,code}`（`:73-89`）；领域码优先 `error.data.code`，`-32602` → `MEMORY_INPUT_INVALID`，其余 → `MEMORY_PANEL_UNAVAILABLE`（`:250-276`）。测试覆盖成功、领域错误、UI 方法本地拒绝、未启动/降级拒绝、协议版本不匹配、版本拒绝、未初始化、传输中断、畸形信封。

### 5.6 ToolHost（`src/adapter/tools.rs`）

- `HostToolSeams` 把 `cold/evidence/cold_index/semantic/vector_index/trace_source` 注入 `ToolDependencies`（`:24-55`）；`ToolHost` 复用 `MemoryToolRegistry::from_config`，提供 exposed/exposed_names/register_into/invoke/invoke_rendered/registry 访问；`P2BackgroundTimer` 仅在被启用且间隔 >0 时调度（`:74-121`），`poll_p2_maintenance` 仅在到期时调用宿主注入 runner（`:204-211`）。
- 测试覆盖门控矩阵 **0 / 7 / 7 / 12**（toolsEnabled=false；P2=false；P2 expansion=false；全开 12），P2 禁用时状态文件未创建、P2 工具返回 `MEMORY_DISABLED`，能力守卫 `MEMORY_CAPABILITY_DENIED`、session 冷搜索/trace 接缝、P2 定时器与维护 runner；既有 `dao-memory` 门控测试保持通过。

## 6. DEC-04：DSH 仓库 Cordis/TS 壳未交付的评估

**结论：构成 T-I19 原始全范围的任务缺口，未关闭；不构成 Rust 适配核心的代码缺陷。**

证据：

- `docs/rust-rewrite/workspace-skeleton.md:118` 及 `T-I19-T-I20-gap-analysis.md` §4.2 GAP-12 / §5.1 明确：`dsh-plugin-adapter`（T-I19）与 `client-ui-dao-memory`（T-I20）“在 DSH 仓库、不在本 Rust workspace”；T-I19 原职责含 Cordis 生命周期 / `ctx.tools.register` / 真实 `sessionQuery` / `agent/pre-step` 事件接线。
- 本分支实际交付仅为 `crates/adapters/dao-plugin-sidecar/src/adapter/` 宿主无关 Rust 核心与测试；分支 diff 无任何 `.ts/.tsx/.js/.json`（package）文件，也无 `dsh-plugin-adapter` Cordis 壳、`apply/dispose`、真实宿主事件接线或真实 DSH 宿主实测；实现报告 §1.2/§4/§6.1 亦如实列为未覆盖。
- `DEC-04`（仓库位置/交付方式：DSH 仓库补丁 / 本仓库 TS 目录 / 拆分任务）在输入中未见到用户裁定落盘；以本仓库功能分支交付 Rust 核心是当前派单可验证的产物，但不等于 DSH 宿主侧 TS 壳已交付。
- 影响：Rust 核心可独立用于后续接线与单元/集成验证，但“DSH 真实插件形态能启动、接管 `agent/pre-step` 召回、注册 12 工具并接入 UI/宿主”的端到端目标尚未闭环；在没有 TS 壳和真实宿主实测前，不能宣称 T-I19 整体完成或“可用”（与团队“未经实测不得声称可用”一致）。
- 处置建议：作为范围缺口交由 dsh-eng-manager/用户裁定——若 T-I19 验收范围已明确拆为“本仓库 Rust 适配核心”+“DSH 仓库 Cordis/TS 壳”两个交付物，则本分支可按 Rust 核心 PASS 合并并另派 TS 壳任务；若仍以原 T-I19 全范围验收，则整体任务未完成。

## 7. 测试覆盖、日志与错误串脱敏

- **测试覆盖**：启动/监督/让出/降级/错误路径均有真实 sidecar 或 fake server 用例，见 §5 及 `evidence/03-code-and-leak-audit.txt`；新增 31 集成 + 6 内联 = 37 用例，全套 79/556/0/1；既有 sidecar 套件（binary_lifecycle 7、server_transport 9、service_methods 7、tcp_auth 3 等）全部保持通过。
- **凭据/路径脱敏**：
  - `AdapterError::Display` 不拼接路径（`Startup` 仅分类+`ErrorKind`、`Io` 仅 kind、`Config` 仅字段路径/说明、`Memory` 仅稳定码）；`status()` 不含 socket/路径/凭据/正文；`RemoteFailure.message` 截断 256 字符。
  - 测试显式断言：内联密钥错误串不含 `sk-secret-value`；缺失二进制/双实例冲突/非法配置错误串不含临时目录绝对路径；正常停止后的 stderr tail 不含私有路径；`status.to_string()` 不含私有路径。
  - 本环境 `cargo test` 原始日志扫描 `sk-secret|Bearer|Authorization|/home/|/workspace/|/trae/|/tmp/dao-adapter` 无命中；生产 adapter 源码无凭据/绝对路径字面量（`/tmp/x.sock` 仅出现在 `#[cfg(test)]` 内联单测）。
- 观察 OBS-I19-01：`BridgedConfig::write_strict_json` 对已存在且权限更宽的文件不会重置为 `0600`（新建文件为 0600）；建议后续加 `set_permissions(0o600)`（或原子写并设权限），不影响本轮验收。
- 观察 OBS-I19-02：`git diff --check` 报 `adapter/mod.rs` 与 `adapter/supervisor.rs` 文件尾多余空行；仅格式问题。

## 8. 缺陷/观察编号与复现

- **GAP-I19-01（范围缺口，非代码缺陷，需 manager 决策）**：DEC-04 下 DSH 仓库 `dsh-plugin-adapter` Cordis/TS 壳未交付。
  - 复现/核对：`git diff --name-only origin/main...HEAD | grep -E '\.(ts|tsx|js|jsx|json)$'` → 无输出；`ls -d */` → 仅 `crates docs fixtures governance licenses scripts verification`；`grep -RIn 'dsh-plugin-adapter' docs/rust-rewrite/workspace-skeleton.md` → 指到 DSH 仓库且“不在本 Rust workspace”；实现报告 §1.2/§4/§6.1 自述未覆盖。
  - 建议：manager 明确拆分 Rust 核心与本仓库验收 vs DSH TS 壳另派；本报告不把其计为代码缺陷。
- **OBS-I19-01（低，安全加固）**：`write_strict_json` 已存在文件权限不强制 `0600`；建议补 `set_permissions`。
- **OBS-I19-02（低，格式）**：`git diff --check` 两处文件尾空行。

## 9. 未覆盖项与风险

1. **真实 DSH 宿主 / Cordis TS 壳**：未交付、未实测（见 §6）。
2. **T-I20 UI 范围**：30 个 UI Remote 方法、47 个 DTO、React UI 等未实现（本任务明确不做）；`RemoteBridge` 对 UI 方法本地返回 `MEMORY_INPUT_INVALID`。
3. **传输覆盖**：真实 sidecar 集成测试覆盖 Unix socket；`connect_tcp_with_token_file` 与 supervisor TCP 路径有实现但无 adapter 层真实 TCP 集成用例（既有 `tcp_auth` 3 用例保持通过）。
4. **Windows x64 / 真实 embedding / Node ≥24.9 宿主**：未实测；`--watch-stdin` 孤儿回收依赖管道关闭、`--parent-pid` 仅 Linux。
5. **未跑项**：`cargo-deny`/`cargo-audit`/`check-license-policy.py` 未运行（无新增依赖、锁文件未改）；未跑 `--all-features`；PR #2 远端元数据未通过 GitHub API 核验（离线 bundle 验证）。

## 10. 交付物与证据索引

- 工作区报告：`verification/T-I19/T-I19-verification-report.md`
- 共享副本：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/T-I19-verification-report.md`
- 证据目录：`verification/T-I19/evidence/`（同步副本至共享 `T-I19/evidence/`）：
  - `00-input-verify.txt`：13 个文件 `sha256sum -c`、bundle verify、refs、报告哈希
  - `local-check-test-gates.log`：本环境完整 cargo check/test/三门的原始日志
  - `01-tests-and-gates-summary.txt`：79/556/0/1、5 个新套件、退出码与门禁摘要
  - `02-scope-history-and-protocol.txt`：diff/stat、祖先/merge、保护文件、`SIDECAR_METHODS` 22、`changed-files` 对照
  - `03-code-and-leak-audit.txt`：API 面、测试函数清单、脱敏扫描与断言
  - `04-toolchain-diff.txt`：输入包 1.96.0 环境 vs 本环境 1.100.1 复跑
  - `05-dec04-gap-evidence.txt`：TS/Cordis 壳范围缺口证据

## 11. 合规声明

- 只读验证：未推送、未合并、未修改被验分支、`main` 或输入取证包；临时 clone/构建均在 `/tmp`。
- 结论仅基于本环境独立执行命令与原始输出，未引用实现者“已通过”自述；工具链差异如实记录并在钉死 1.100.1 复跑；DEC-04 缺口如实列明，不当作代码缺陷也不掩盖。
