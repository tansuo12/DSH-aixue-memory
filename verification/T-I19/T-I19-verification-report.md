# T-I19 独立验证报告（最终 tip 1e3709d / PR #2）

- 任务：T-I19 按 OBS-I19-01/02 修复后的最终 tip 全量复验
- 验证角色：DSH-DAO测试
- 日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/`
  - 分支：`trae/agent-i19-plugin-adapter`
  - 最终 tip：`1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e`（父提交 `fb2815c8f222c43757c8f4b41f94f562ac7e4596`）
  - bundle 基线 `main`：`cc336336d8bcb0636edce60260898868243b2b6e`
- 验证方式：先 `sha256sum -c`，再从 bundle **干净 clone** 到 `/tmp/ti19-repo2`；在该检出点独立执行全部命令。
- 版本关系：本报告取代上一轮 `fb2815c` 报告（工作区留档于 `T-I19-verification-report-fb2815c-superseded.md`）；最终证据在 `verification/T-I19/evidence-final/`。

## 1. 最终结论

| 对象 | 结论 | 依据 |
|---|---|---|
| 输入取证包 | **PASS** | `sha256sum -c` **14/14 OK**；`git bundle verify` 通过；HEAD `1e3709d` / main `cc33633` |
| 分支 `1e3709d`（Rust 适配核心，验证项 1–3） | **PASS** | 固定工具链 1.100.1 复跑：`cargo test --workspace --locked` **79 suites / 557 passed / 0 failed / 1 ignored**；`cargo check` 0 warning；三项门禁 PASS；OBS-I19-01/02 均已关闭；回归测试全通过 |
| DEC-04 下 T-I19 原始全范围 | **仍存在任务缺口（未关闭）** | DSH 仓库 `dsh-plugin-adapter` Cordis/TS 壳未交付；本分支只交付宿主无关 Rust 适配核心，不宣称 T-I19 端到端完成 |

**最终判定：PASS（本分支交付的 Rust 适配核心及本轮验证项 1–3）；OBS-I19-01、OBS-I19-02 关闭；DEC-04 的 DSH 仓库 Cordis/TS 壳缺口继续如实登记，非代码缺陷。**

## 2. 验证项逐条结果

| # | 验收项 | 结果 | 证据 |
|---|---|---|---|
| 1 | 固定 1.100.1 复跑 `cargo test --workspace --locked` 79/557/0/1；`cargo check` 0 warning；三项门禁 PASS | **PASS** | 见 §3 |
| 2 | OBS-I19-01：已存在 0666 文件写入后 0600 且可严格重载，新测试存在并通过；OBS-I19-02：`git diff --check main...HEAD` exit 0 | **PASS** | 见 §4 |
| 3 | 回归：22 方法、双层信封、配置 4 键、12 工具门控、生命周期/监督/降级/让出；未改依赖/锁/工具链；无 merge、未合并 main | **PASS** | 见 §3、§5 |
| 4 | 更新报告与共享副本，列出最终结论与未覆盖项（DEC-04 缺口如实登记） | **PASS** | 本报告 + 共享副本 + `evidence-final/`；见 §6、§8 |

## 3. 输入校验、独立测试与门禁

```text
$ (cd .../T-I19 && sha256sum -c SHA256SUMS.txt)
T-I19-branch.bundle: OK
T-I19-impl-report.md: OK
cargo-check.log: OK
cargo-test.log: OK
check-deps.log: OK
check-unsafe.log: OK
check-spdx.log: OK
diff-check.log: OK
changed-files.txt: OK
bundle-verify.log: OK
environment.log: OK
exit-codes.txt: OK
TOOLCHAIN-NOTES.txt: OK
MANIFEST.txt: OK
sha_rc=0 ok=14 failed=0

$ git bundle verify T-I19-branch.bundle
The bundle contains these 3 refs:
1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e HEAD
cc336336d8bcb0636edce60260898868243b2b6e refs/heads/main
1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e refs/heads/trae/agent-i19-plugin-adapter

$ git -C /tmp/ti19-repo2 rev-parse HEAD / origin/main
1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e
cc336336d8bcb0636edce60260898868243b2b6e
```

分支内实现报告与共享 `T-I19-impl-report.md` SHA-256 均为 `be8502a7029e02a524dd7c78b75cb40d351480b4e1743c594592800b07c0fb6f`。

本环境实际工具链（仓库钉死版本，未使用 `--ignore-rust-version`）：

```text
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
active-toolchain: 1.100.1-x86_64-unknown-linux-gnu (overridden by /tmp/ti19-repo2/rust-toolchain.toml)

$ cargo check --workspace --all-targets --locked
CHECK_EXIT=0（0 warnings / 0 errors）

$ cargo test --workspace --locked
suites=79 passed=557 failed=0 ignored=1
TEST_EXIT=0
```

新增/回归 sidecar 套件执行明细：

```text
unittests src/lib.rs (dao-plugin-sidecar): 16 passed（基线 10，+6）
tests/adapter_config_bridge.rs:  8 passed（上一轮 7；新增 1 个 OBS-I19-01 权限回归用例）
tests/adapter_lifecycle.rs:      7 passed
tests/adapter_remote_bridge.rs:  4 passed
tests/adapter_supervisor.rs:     9 passed
tests/adapter_tools.rs:          4 passed
其余既有 sidecar 套件（binary_lifecycle 7、server_transport 9、service_methods 7、tcp_auth 3 等）全部通过
```

（相对基线 74 suites / 519 passed 净增 5 suites / **38 tests** = 上一轮 37 + 新增权限测试 1。）

静态门禁（本环境复跑）：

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

测试后 `git status --porcelain=v1 -b` 仍为干净分支。完整原始日志：`evidence-final/local-check-test-gates.log`。

**工具链差异记录**：输入包 `environment.log` / `TOOLCHAIN-NOTES.txt` 记录的包内日志仍由 `rustc/cargo 1.96.0 + --ignore-rust-version` 生成（汇总同为 79/557/0/1）；本验证环境使用钉死 `1.100.1` 且未加 `--ignore-rust-version` 复跑，结果一致。该差异作为输入包生成环境的限制如实记录，未用于放宽或替代断言。

## 4. OBS-I19-01 / OBS-I19-02 修复核对

### 4.1 OBS-I19-01：已存在宽权限目标文件写入后收紧为 0600 且可严格重载 — **PASS**

- 修复实现（`crates/adapters/dao-plugin-sidecar/src/adapter/config_bridge.rs` 的 `write_strict_json`）：写入并 `flush()?` 后，在 `#[cfg(unix)]` 下显式调用 `file.set_permissions(std::fs::Permissions::from_mode(0o600))?`，不再仅依赖 `OpenOptionsExt::mode(0o600)` 对新建文件生效；随后返回 `Ok(())`。
- 新增测试存在：`crates/adapters/dao-plugin-sidecar/tests/adapter_config_bridge.rs:45` 的 `write_strict_json_tightens_existing_wider_permissions`（`#[cfg(unix)]`）：
  1. 预建目标文件并 `chmod 0666`，断言当前模式 `0666`；
  2. 调用 `write_strict_json` 后断言模式为 `0600`；
  3. 用 `load_config_file` 严格重载并断言 `client-ui-dao-memory.maxCandidates == 20`；
  4. 新建文件写入后同样断言 `0600`。
- 执行结果：

```text
$ cargo test --workspace --locked
test write_strict_json_tightens_existing_wider_permissions ... ok
tests/adapter_config_bridge.rs: 8 passed; 0 failed

$ cargo test -p dao-plugin-sidecar --test adapter_config_bridge --locked \
    write_strict_json_tightens_existing_wider_permissions -- --exact
test write_strict_json_tightens_existing_wider_permissions ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out
EXIT=0
```

- 限制：权限收紧逻辑为 Unix 专用（`#[cfg(unix)]`），Windows ACL 未覆盖（见 §7）。

### 4.2 OBS-I19-02：`git diff --check main...HEAD` exit 0 — **PASS**

- 修复：移除 `adapter/mod.rs` 文件尾 1 个多余空行、`adapter/supervisor.rs` 文件尾 2 个多余空行（diff 仅删除空行，无行为改动）。
- 独立执行：

```text
$ git diff --check origin/main...HEAD
（无输出）
diff_check_exit=0
```

- 输入包 `diff-check.log` 为空文件（SHA-256 `e3b0c442…`，与 SHA256SUMS 一致）。**OBS-I19-02 关闭。**

## 5. 范围、增量性、回归与协议不变量

```text
base/origin-main = cc336336d8bcb0636edce60260898868243b2b6e
HEAD             = 1e3709dc241e59e5e3dc265dadebf43e7dd7ea4e
提交链：cc33633 → fb2815c（T-I19 实现）→ 1e3709d（OBS 修复）
本次 1e3709d 改动：5 文件 +68 / -12
  M adapter/config_bridge.rs（权限修复）
  M adapter/mod.rs（删尾部空行）
  M adapter/supervisor.rs（删尾部空行）
  M tests/adapter_config_bridge.rs（新增权限测试）
  M docs/deliveries/T-I19/T-I19-impl-report.md（修复记录/计数）
相对 main 全量：14 文件，+3819/-0
merge_commits=0；base_ancestor=0（基于 main）；head_in_main=1（未合并 main）
```

- **增量边界不变**：仅新增 `adapter` 模块、5 组测试与报告；`lib.rs` 仅 `+pub mod adapter;` 1 行；既有 sidecar 源码/测试 0 改动；无其他业务文件改动。
- **依赖/工具链不变**：`Cargo.toml`（根及成员）、`Cargo.lock`、`rust-toolchain.toml`、`deny.toml` diff=0。
- **22 方法边界不变**：`crates/adapters/dao-ipc-protocol/src/lib.rs` diff=0；`SIDECAR_METHODS` 仍 **22** 项；`PROTOCOL_VERSION` 仍 `"1.0"`；`RemoteBridge` 仍仅允许 `SIDECAR_METHODS`（排除 `initialize`/`shutdown`/`$/cancelRequest`/`notifications/initialized` 由专门 API/流程处理），UI 方法本地拒绝。
- **回归测试全通过**：
  - 22 方法/双层信封：`remote_bridge_initializes_and_maps_sidecar_responses_and_errors`、`bridge_method_filter_excludes_lifecycle_methods`、`envelopes_keep_both_layers`、`bridge_rejects_protocol_mismatch_and_version_rejection`、`bridge_handles_uninitialized_transport_failure_and_malformed_envelope` 等通过；
  - 配置 4 键：默认 20/500/20/5、非正整数/类型错误、`dao-memory-ui` 别名归一、规范化 JSON 重载与真实 sidecar 加载、权限收紧测试全部通过（8/8）；
  - 12 工具门控：`tool_host_gate_matrix_and_registration`（0/7/7/12）、P2 禁用零副作用、能力守卫与接缝、P2 定时器/维护 runner 通过；
  - 生命周期/监督/降级/让出：生命周期 7、supervisor 9、崩溃重启/耗尽/双实例冲突/缺失二进制/非法配置/让出保留工具与 pointer/P2 定时等全部通过；lib 16（含 6 内联测试）通过。
- 未改 `main`；本分支未合并进 `main`。

## 6. 未覆盖项、风险与 DEC-04 缺口

1. **DEC-04 任务缺口继续存在（未关闭，非代码缺陷）**：
   - `docs/rust-rewrite/workspace-skeleton.md:118` 及 gap analysis 明确 `dsh-plugin-adapter`（T-I19）在 DSH 仓库、不在本 Rust workspace；原 T-I19 职责包含 Cordis 生命周期、`ctx.tools.register`、真实 `sessionQuery`/`agent/pre-step` 接线。
   - 本分支 diff 不含任何 `.ts/.tsx/.js/.json`（package）文件，无 DSH 仓库 Cordis/TS 壳交付、无真实 DSH 宿主接线与实测；实现报告 §4/§6 亦如实列为未覆盖。
   - 结论：Rust 适配核心可按本分支范围 PASS；T-I19 端到端插件形态目标仍未闭环，不能宣称整体完成或“可用”；需 manager/用户决定是否按“Rust 核心 + 另派 DSH TS 壳任务”拆分。
2. **平台/传输**：OBS-I19-01 权限收紧为 Unix 专用（`#[cfg(unix)]`），Windows 权限模型未验证；真实 sidecar 集成测试覆盖 Unix socket，adapter 层真实 TCP 路径无新增集成用例（既有 `tcp_auth` 3 用例通过）。
3. **T-I20 范围**：30 个 UI Remote 方法、47 个 DTO、React UI 等仍未实现（本任务明确不做）；`RemoteBridge` 对 UI 方法本地返回 `MEMORY_INPUT_INVALID`。
4. **未跑项**：`cargo-deny`/`cargo-audit`/`check-license-policy.py`、`--all-features` 未执行（无新增依赖、锁文件未改）；Windows x64、真实 embedding、Node ≥24.9、真实 DSH 宿主未实测；离线 bundle，未通过 GitHub API 核验 PR 远端元数据。
5. **脱敏复核**：本环境测试日志与生产 adapter 源码未发现凭据/私密路径泄露；测试显式断言内联密钥错误不含 `sk-secret-value`、启动失败/冲突/非法配置/状态不含临时目录路径；`RemoteFailure.message` 截断 256 字符。上一轮 OBS-I19-01/02 已关闭，无新的阻塞观察项。

## 7. 缺陷/观察清单

- 本轮未发现新的代码缺陷。
- **OBS-I19-01**：已修复并关闭（PASS）。
- **OBS-I19-02**：已修复并关闭（PASS）。
- **GAP-I19-01（范围缺口，未关闭，非代码缺陷）**：DEC-04 下 DSH 仓库 `dsh-plugin-adapter` Cordis/TS 壳未交付；见 §6.1，需 manager/用户决策。

## 8. 交付物与证据索引

- 工作区报告：`verification/T-I19/T-I19-verification-report.md`
- 共享副本：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/T-I19-verification-report.md`
- 最终证据目录：`verification/T-I19/evidence-final/`（同步副本至共享 `T-I19/evidence/`）：

| 文件 | 内容 |
|---|---|
| `00-input-verify.txt` | 14 个文件 `sha256sum -c`、bundle verify、refs、HEAD/main、报告哈希 |
| `local-check-test-gates.log` | 固定 1.100.1 完整 cargo check/test/三门原始日志 |
| `01-tests-and-gates-summary.txt` | 79/557/0/1、各套件计数、0 warning、退出码、门禁结果 |
| `02-obs-fix-and-scope.txt` | 1e3709d 完整 diff（OBS-01/02）、`git diff --check`=0、范围/祖先/依赖/方法数核对 |
| `03-toolchain-diff.txt` | 输入包 1.96.0 环境与日志摘要 vs 本环境 1.100.1 复跑 |
| `04-obs01-targeted-test.txt` | 权限修复定向测试执行结果与测试源码 |
| `05-regression-and-leak.txt` | 回归测试清单与脱敏扫描 |
| `06-dec04-gap.txt` | DEC-04 任务缺口证据 |

上一轮 `fb2815c` 报告留档：`verification/T-I19/T-I19-verification-report-fb2815c-superseded.md`；上一轮证据保留于 `verification/T-I19/evidence/`。

## 9. 合规声明

- 只读验证：未推送、未合并、未修改被验分支、`main` 或输入取证包；编译/克隆均在 `/tmp`。
- 所有结论均来自本环境独立执行命令与原始输出；工具链差异如实记录并在钉死 1.100.1 上复跑；OBS-I19-01/02 关闭有原始测试/命令证据；DEC-04 缺口如实登记，不当作代码缺陷也不掩盖。
