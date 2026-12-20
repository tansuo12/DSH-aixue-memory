# T-I19 独立验证报告（最终 tip 3cb6504 / PR #2）

- 任务：T-I19 按 T-I19G-01～08 修复后的最终 tip 全量复验
- 验证角色：DSH-DAO测试
- 日期：2026-12-20（Asia/Shanghai）
- 输入目录：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/`
  - 分支：`trae/agent-i19-plugin-adapter`
  - 最终 tip：`3cb65041700a15c9f54103ac8c1830b12fcb4b44`
  - 父提交：`1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e`
  - bundle `main` 基线：`cc336336d8bcb0636edce60260898868243b2b6e`
  - `SHA256SUMS.txt` 校验：**13/13 OK**（`sha_exit=0`）
- 验证方式：先 `sha256sum -c`，再 `git clone T-I19-branch.bundle` 干净克隆到 `/tmp/i19-3cb`；在该检出点用本环境固定工具链独立执行全部命令。未推送、未合并、未修改分支或 `main`。
- 版本关系：本报告取代上一轮 `1e3709d` 报告（留档为 `T-I19-verification-report-1e3709d-superseded.md`）；本轮证据在 `verification/T-I19/evidence-3cb6504/`。

## 1. 最终结论

**最终判定：PASS。**

| 验收项 | 结果 | 关键事实 |
|---|---|---|
| 输入校验/干净 clone | PASS | `sha256sum -c` 13/13 OK；bundle verify OK；clone HEAD `3cb6504`，含 `main cc33633` |
| 固定 1.100.1 全量测试 | PASS | **79 suites / 559 passed / 0 failed / 1 ignored**（exit 0） |
| cargo check 0 warning | PASS | `cargo check --workspace --all-targets --locked` exit 0，**0 条 warning** |
| 三项门禁 | PASS | `check-deps`（8 成员/13 内部边/tier1 3 直接、16 总计、tier2 60、tier3 16 MATCH）；`check-unsafe`（8/8，0 token）；`check-spdx`（199/199）均 `RESULT=PASS` |
| G-01～G-08 | PASS（8/8 关闭） | 逐条独立核对见 §3；附 3 项非阻塞观察 |
| 回归 | PASS | 22 方法/18 桥白名单、双层信封、4 键配置、12 工具门控、生命周期/监督/降级/让出全部通过 |
| 边界约束 | PASS | `SIDECAR_METHODS` 仍 22；无 Cargo.toml/Cargo.lock/toolchain/deny 改动；既有 crate 业务源码 0 改动；0 merge；未合并 main；仅 14 文件 +3988；`git diff --check` exit 0 |
| 范围声明 | PASS（附既有缺口） | Rust 适配核心交付；DEC-04 下 DSH 仓库 Cordis/TS 壳仍属未覆盖项，不据此宣称 T-I19 端到端完成 |

**结论边界**：PASS 针对本分支交付的宿主无关 Rust 适配核心及 T-I19G 治理修复；DSH 仓库 Cordis/TS 壳、真实宿主/Node/Windows 实测与 T-I20 范围仍未交付（见 §6）。

## 2. 测试与门禁原始摘要

工具链（固定、未加 `--ignore-rust-version`）：

```text
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
active-toolchain: 1.100.1-x86_64-unknown-linux-gnu (overridden by '/tmp/i19-3cb/rust-toolchain.toml')
```

独立执行结果：

```text
+ cargo check --workspace --all-targets --locked   -> exit=0，0 warning
+ cargo test --workspace --locked                  -> exit=0
  suites=79 passed=559 failed=0 ignored=1
+ python3 scripts/check-deps.py                    -> exit=0
  workspace_members=8；workspace_internal_runtime_edges=13
  tier1_direct_runtime_dependencies=3 (limit=10) PASS
  tier1_external_total=16 (limit=60) PASS；tier2_external_total=60 (limit=60) PASS
  tier3_external_total=16 (limit=60) PASS；tier3_crosscheck_vs_tier1=MATCH PASS
  RESULT=PASS
+ bash scripts/check-unsafe.sh                     -> exit=0
  crates_checked=8；forbid_unsafe_code=OK (8/8 crate roots)；unsafe_token_occurrences=0；RESULT=PASS
+ python3 scripts/check-spdx-headers.py            -> exit=0
  scanned_files=199；spdx_header_files=OK (199/199)；RESULT=PASS
+ git diff --check origin/main...HEAD              -> exit=0（空输出）
```

新测试套件实跑计数（与实现报告一致）：

```text
lib unittests (dao-plugin-sidecar): 16 passed（基线 10，+6 内联）
tests/adapter_config_bridge.rs:      9 passed（上一轮 8，+1）
tests/adapter_lifecycle.rs:          7 passed
tests/adapter_remote_bridge.rs:      4 passed
tests/adapter_supervisor.rs:        10 passed（上一轮 9，+1）
tests/adapter_tools.rs:              4 passed
新增合计 5 suites / 40 tests；519 + 40 = 559
```

包内 `cargo-check.log`/`cargo-test.log` 由 `1.96.0 + --ignore-rust-version` 生成（`TOOLCHAIN-NOTES.txt` 已如实披露工具链差异）；本环境在仓库钉死的 `1.100.1` 上未加该参数独立复跑，计数与包内一致（559/79/0/1），check 为 0 warning。工具链差异仅作环境限制记录，未放宽断言或伪造结果。

## 3. T-I19G-01～G-08 逐条核对

| 编号 | 核对结果 | 独立证据 |
|---|---|---|
| **G-01** 基线事实表述 | **PASS** | `git cat-file -t 6be4456` → `commit`；`git log -1` = `6be44566bb9477b7ea39241e0722de756df6cfe6 T-I00: Rust 基线…`；`git merge-base --is-ancestor 6be4456 origin/main` 与 `... HEAD` 均 exit 0；`git rev-list --count 6be4456..origin/main` = **10**；报告第 9 行已改为“浅克隆不可见；完整 bundle/main 历史存在且为 cc33633 祖先（距 main 10 提交），分支基于 cc33633”，与事实一致 |
| **G-02** 术语 | **PASS** | `git diff origin/main...HEAD` 检索 `参照本体|参照包|9 个 TS 参照包|TS 参照` → **0 命中**；报告 DEC-06 已使用现行规范“历史非官方 TS 包快照（9 个 TS 包）”，不再以旧术语作现行规范表述 |
| **G-03** 18/22 口径与断言 | **PASS** | `SIDECAR_METHODS` 仍 22（独立计数=22）；`RemoteBridge::is_bridge_method` 为 `SIDECAR_METHODS.contains && !matches!(initialize|shutdown|$/cancelRequest|notifications/initialized)`；内联测试 `bridge_method_filter_excludes_lifecycle_methods` 断言 `allowed == 18`；报告 §1/§2/§4/§6 与测试统一为“22 个中 18 个业务方法（排除 4 个生命周期/通知方法）”，无旧“只转发 22 方法”残留（对 UI 方法仍本地拒绝 `MEMORY_INPUT_INVALID`） |
| **G-04** 【外部历史】与仓库路径 | **PASS**（附观察 OBS-01） | 报告 `【外部历史】` 7 处，覆盖官方对照面、DEC-06、DEC-07、历史验证反馈、治理报告；裸文档文件名扫描（`dsh-official-baseline.md`/`sidecar-ipc.md`/`standalone.md`/`tools-registry.md`/`contract-baseline.md`/`ui-contract-baseline.md`/`config-extensions.md` 非 `docs/...` 路径）→ **0 命中**，均已改仓库相对路径；§3/§4/§5 目标位置修复。残余见 OBS-01（报告 §6 第 7 条旧 tip 验证句未标【外部历史】且“待复跑”已过时） |
| **G-05** 死枚举路径 | **PASS** | `AdapterError::AlreadyRunning` 与 `StartupCategory::ProtocolRejected` 全仓检索 0 命中；`AdapterError` 当前变体均可达（`AlreadyStarted` 在 supervisor.rs:239 构造，`ProtocolRejected` 在 remote_bridge.rs:154/171 构造）；`StartupCategory` 5 变体在 supervisor.rs 构造且标签测试覆盖；`cargo check` 0 warning |
| **G-06** 未使用导出/测试辅助 | **PASS**（附观察 OBS-02） | `LifecycleState::is_running`、`SidecarSupervisor::config`、`is_child_running`、`ToolHost::p2_timer_mut`、`RemoteBridge::set_read_timeout`、`tests/adapter_support::wait_until` 全仓检索均 **0 命中**；剩余辅助函数均有调用方（`temp_dir`25、`sidecar_bin`4、`base_config_value`15、`write_config`14、`sidecar_config`5、`adapter_options`12、`poll_until`3、`new_started_adapter`8）；报告公开面清单已同步删除 |
| **G-07** 门面 `fail(category)` 与 Failed 终态测试 | **PASS** | `PluginAdapter::fail(&mut self, category: &'static str)` 已实现：`lifecycle.fail(category)?` 后清理 `remote`、`next_restart_at_ms`、禁用 P2 定时器并 `kill_child_now()`；新增测试 `adapter_facade_fail_enters_failed_and_poll_is_terminal` 通过，断言状态 `Failed`、history 末项 `Failed{category:"fatal_test"}`、`sidecar_pid` 为 None、`poll(1000)` 保持 `Failed` 且 `restarted=false/degraded=None/p2_due=false`、`remote_call("ping")` 返回 `MEMORY_PANEL_UNAVAILABLE`、`stop()` 进入 `Stopped` |
| **G-08** PanelLimits 单源与 CLI 标志一致 | **PASS**（附观察 OBS-03） | `config_bridge.rs` 导入 `dao_config::plugins::CLIENT_UI_DAO_MEMORY_FIELDS`；`PanelLimits::default` 调用 `schema_defaults()`，4 键默认 20/500/20/5 与范围（min=1）从 `FieldSpec` 派生；`schema_default`/`validate_limit` 取代硬编码；`validate_panel_limits` 已移除（0 命中），`validate()` 与 `read_limit()` 共用 schema 校验；内联测试 `defaults_match_contract_and_dao_config_schema` 与集成测试 `sidecar_args_match_parser_flags_and_round_trip` 均通过（后者提取 `parse_args` 源码标志与 `sidecar_args` 输出集合相等并逐字段往返解析） |

## 4. 回归与边界核对

- **回归测试**：`adapter_config_bridge` 9（含 OBS-I19-01 的已存在 `0666` 文件收紧为 `0600` 且严格重载）、`adapter_lifecycle` 7、`adapter_remote_bridge` 4、`adapter_supervisor` 10、`adapter_tools` 4、sidecar lib 16 全部通过；既有 crate 测试保持通过（总 559）。
  - 22 方法边界：`SIDECAR_METHODS` 22；桥允许 18；UI 方法拒绝；双层信封测试 `envelopes_keep_both_layers`、`remote_bridge_initializes_and_maps_sidecar_responses_and_errors`、`bridge_handles_uninitialized_transport_failure_and_malformed_envelope` 通过。
  - 4 键配置：默认/显式值/别名归一/非正整数/类型错误/严格 JSON/迁移/真实 sidecar 加载通过。
  - 12 工具门控：`tool_host_gate_matrix_and_registration`（0/7/7/12 与 P2 禁用零副作用）、能力守卫/session 接缝、P2 定时器/维护执行器通过。
  - 生命周期/监督/降级/让出：`apply_is_non_blocking...`、`yield_to_substrate_agent_keeps_tools_and_pointer...`、`degrade_recover_and_fail_paths...`、`adapter_restarts_after_crash_then_degrades...`、`adapter_yields_pre_step_recall...` 等通过。
- **变更范围**：相对 `origin/main` 仅 14 文件、+3988/-0：新增 `src/adapter/{mod,lifecycle,config_bridge,supervisor,remote_bridge,tools}.rs`、6 个测试文件（含 `adapter_support/mod.rs`）、报告；`src/lib.rs` 仅 +1 行 `pub mod adapter;`。无既有 crate 业务源码改动。
- **保护文件**：`Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`、`deny.toml`、`dao-ipc-protocol/src`、`crates/core`、`crates/bins`、`scripts` 相对 main diff 为空；无新增外部/npm 依赖；无 `.ts/.tsx/package.json`。
- **协议/仓库状态**：`SIDECAR_METHODS`=22；0 merge commit；`main` 是 HEAD 祖先、HEAD 不是 main 祖先（未合并）；分支 3 个线性提交：`fb2815c` → `1e3709d` → `3cb6504`。
- **第 3 次修复自身范围**：`1e3709d..3cb6504` 10 文件（6 adapter 源、3 测试/辅助、报告）仅治理修复；新增/调整 2 个测试（config bridge +1、supervisor +1），无其他业务行为改动；全量 559 测试通过，无回归。

## 5. 报告声称 vs 分支事实

- 报告称 79/559/0/1、净增 5 suites/40 tests：实测一致；9/10/4/4/7/16 套件计数与报告一致。
- 报告称 14 文件 +3988（6 adapter 源 + lib.rs 1 行 + 6 测试/辅助 + 报告）：实测一致。
- 报告称 `Cargo.toml`/`Cargo.lock`/既有 crate 业务代码/接口未改：实测 diff 一致；门禁 8 成员/13 边一致。
- 报告称 G-01～G-08 处置：逐条独立证据见 §3；G-01/02/03/05/06/07/08 事实与测试可复现，G-04 指定位置已修复。
- 工具链披露如实：包内日志为 1.96.0 + `--ignore-rust-version`，固定 1.100.1 独立复跑得到相同 79/559/0/1 与 0 warning；无伪造结果。

## 6. 非阻塞观察与未覆盖项

### 6.1 非阻塞观察（不影响 PASS）

- **OBS-I19-3cb-01（报告文字残留）**：报告 §6 第 7 条仍引用 `1e3709d` 独立验证且未标【外部历史】，并保留“本次治理修复后的新 tip 待复跑”；该句为旧 tip 历史来源与已过时状态，建议后续交付顺手补标/更新（G-04 指定位置已修复，不阻塞）。
- **OBS-I19-3cb-02（测试辅助属性）**：`tests/adapter_support/mod.rs:4` 仍保留 `#![allow(dead_code)]`；G-06 列出的死导出/`wait_until` 已全部删除且剩余辅助均有调用方，无当前死代码；该属性作为共享测试模块惯例保留，但会掩盖未来新增未使用辅助（低）。
- **OBS-I19-3cb-03（报告措辞）**：G-08 处置行写“`validate_panel_limits`/`read_limit` 合并为 schema 驱动单一路径”；实测 `validate_panel_limits` 已删除、`read_limit` 仍作为 schema 驱动的私有 helper 存在（供 `from_document` 使用），无重复规则；建议将“合并”表述细化为“统一走 schema 校验”。

### 6.2 未覆盖项（延续既有边界，不掩盖）

1. **DEC-04 DSH 仓库 Cordis/TS 壳未交付**：`dsh-plugin-adapter` 的 Cordis `apply/dispose`、`ctx.tools.register`、真实 `sessionQuery`/`agent/pre-step` 接线、`--parent-pid` 真实宿主接线不在本仓库、未实现、未实测；本 PASS 仅覆盖宿主无关 Rust 适配核心。
2. **T-I20 范围未实现**：30 个 UI Remote 方法、47 个 DTO、React UI、本地化、最小客户端/本地 RPC 未改动；桥仅转发 18 个 sidecar 业务方法。
3. **真实宿主/平台**：真实 DSH/Node ≥24.9、Windows x64、真实 embedding 环境未测；`--watch-stdin` 孤儿回收仅在 Linux 管道场景验证。
4. **传输覆盖**：真实 sidecar 集成测试覆盖 Unix socket；`RemoteBridge::connect_tcp_with_token_file`/监督器 TCP 路径实现但无真实 TCP 集成用例（既有 `tcp_auth` 测试通过）。
5. **门禁范围**：`cargo-deny`/`cargo-audit`/`check-license-policy.py` 未运行（无新增依赖/锁文件未改）；`--all-features` 未在本轮独立执行；三项任务门禁已全部 PASS。
6. **治理全量重扫**：本报告为独立验证；T-G19/T-I19G 修复后全量治理重扫按流程另行执行。

## 7. 缺陷/观察编号与复现

- 本轮**无阻塞缺陷**；OBS-I19-3cb-01/02/03 为非阻塞文档/测试辅助建议，复现：
  - OBS-01：`cd /tmp/i19-3cb && nl -ba docs/deliveries/T-I19/T-I19-impl-report.md | sed -n '226p'`；对照 `grep -c '【外部历史】'`。
  - OBS-02：`grep -n 'allow(dead_code)' crates/adapters/dao-plugin-sidecar/tests/adapter_support/mod.rs`。
  - OBS-03：`grep -RIn 'validate_panel_limits\|fn read_limit' crates/adapters/dao-plugin-sidecar/src/adapter`。

## 8. 交付物与证据索引

- 工作区报告：`verification/T-I19/T-I19-verification-report.md`
- 共享副本：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/T-I19-verification-report.md`
- 本轮工作区证据：`verification/T-I19/evidence-3cb6504/`（同步共享 `T-I19/evidence-3cb6504/`）：
  - `00-input-scope.txt`：sha256sum -c 13/13、bundle verify、HEAD/main、G-01 6be4456 事实、14 文件/差异、SIDECAR_METHODS 22、merge/main、diff-check
  - `local-check-test-gates.log`：固定 1.100.1 完整 cargo check/test/check-deps/check-unsafe/check-spdx 原始输出
  - `01-test-gates-summary.txt`：79/559/0/1、0 warning、门禁与工具链摘要
  - `02-g-fixes-audit.txt`：G-01～G-08 逐条扫描/断言证据
  - `03-regression-boundary.txt`：回归测试计数/边界/保护文件/报告声称核对
- 对照输入：共享 `T-I19/T-I19-impl-report.md`（3cb6504 报告，已含于 SHA256SUMS 校验）、`T-I19/T-I19-governance-report.md`（治理 8 项原文）。

## 9. 合规声明

- 只读验证：未推送、未合并、未修改被验分支、`main` 或输入取证包；clone/构建均在 `/tmp`。
- 证据全部来自本环境独立命令输出；未引用实现者“已通过”自述；固定 1.100.1 复跑与包内 1.96 日志差异如实披露；G-04/G-06/G-08 的文字性残余与 DEC-04 范围缺口不掩盖。
