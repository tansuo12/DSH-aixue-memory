# T-VL01R 最终冻结快照最小增量核对

> 历史验证结论说明（2026-12-20 T-G18R）：本报告为历史独立验证快照，其判定、哈希与证据记录按当时快照保留；按 2026-12-20 用户裁定，当前仓库为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。

| 项 | 值 |
|---|---|
| 任务 | T-VL01R 最终封版最小增量（只读核验；不整轮重来） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 取件时点 | 11:25:19 复制到 `<历史工作区>/tvl01rRR/snapshot`（768 文件，逐文件 SHA-256 清单）；结束校验 11:29:04 |
| 新 SECURITY | `0d22f0b14e1755e734f2cebaec08c20f9fa5fbc5356de84eba05552a65f87b4a` / 48851B（匹配） |
| 新 T-L02 补丁 | `464c1d5f725920a4e35bac6a384278c3add07c080ede5e2e2eaa1b2b8fad0b29` / 49230B（匹配） |
| T-L04 取件记录哈希 | `release-checklist.md`=`34c273e72de4e0e8af18c4d5838f2361784b7d2db2f0e80e5d0cf6ce756d2a90` / 53694B；`release-check.sh`=`5283613b58865edf877e1894226ef081c55d90377571174faaa3ed637fd583b1` / 44329B；`check-doc-consistency.sh`=`906da167…` / 5984B |
| 其余冻结件（均匹配） | T-L03 v4 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562` / 119013B；T-L01 主 `0de9b95d…` / 44038B；T-L01 manifest `f26f743b…` / 1998B；T-I12 `f67907e8…` / 319947B；T-I14 `650d533f…` / 483433B；T-I15 `aa9692e6…` / 415272B；T-I23 `74e18c59…` / 400440B |
| 证据目录 | `verification/T-VL01R-final-evidence/`（同步 `<历史工作区>/verification/T-VL01R-final-evidence/`） 【外部历史】 |
| 漂移 | **冻结件无漂移**：本地快照 `sha256sum -c` exit 0；12 件冻结件取件/结束与 live 全一致；live 与本快照 `diff -rq` 为空 |

## 0. 结论

- **最小增量核对：PASS**。
- 前轮 Low 均已关闭：F-01（Cargo.toml 12–15）、F-02（NOTICE derived work）、F-03（T-L03 report 已按 v4 更新、旧冲突注记已改为“不适用当前件”）、F-06（T-L02 report 无旧 `3808da26`）。
- 仅剩**文档级 Low 残留**（不影响许可/链/工件判定）：
  - `docs/rust-rewrite/license-provenance.md` 第 9/245/299 行仍把发布链写到 **T-L03 v3 `019cea4b…`**，当前最终冻结链为 **T-L03 v4 `8ea044d5…`**（T-L01 补丁本身哈希未变，许可事实不受影响）；
  - 历史/验证文档中的旧哈希：`T-L05/naming-consistency-report.md`（旧历史快照）、`T-V23/T-V23-vectors-verify.md`（旧 T-I23 `a2f0a953…`、旧 T-I14 `85833e00…` 均标注为历史/不可得）、`T-I14/memory-core.md`、`T-I15/substrate-p2-forgetting.md` 基线行仍写 T-L03 v3；**T-L04 自身全部旧哈希 0 命中**。
- **无 gcc 环境说明**：本沙箱无 `gcc`/`make`；`release-check.sh` 复跑中环境性 FAIL 实际为 **4 条**（C2-04、C2-12、**C2-05**、C2-07），比上轮的 3 条多出 **C2-05**——原因是新脚本要求基线链 `verify.log` 同时产出 `packages_checked=36.../gathered_crates=26`，而基线 `verify.sh` 在 `cargo check` 因 `linker cc not found` 中断；两链 `check-license-policy.py` 独立复跑均 PASS（36/26、67/42），不构成工件缺陷。L1-08 可复现 `SECURITY_SHA256_EXPECTED=OK`。

## 1. 取件与 `SECURITY.md` 差异面

- `SECURITY.md` 旧 `5e446a53…` → 新 `0d22f0b1…` / 48851B；旧/新 diff 仅 6 个 hunk：
  1. 新增行号基线（链 T-I10→…→T-L03 v4→T-I14→T-I15→T-I23，7 成员）；
  2. §4.3 依赖表述改为“默认构建直接依赖仅 rusqlite/serde_json/unicode-normalization；`dao-memory` 可选 `embedding` feature 另引入 rustls/rustls-native-certs，仅传输层 TLS、不用于静态加密”；并加 `dao-memory/Cargo.toml:13-25`、`vectors-embedding.md` 引用；
  3. §11 根清单更新为 7 成员并列出 `dao-memory:19`、`dao-substrate:14`；
  4. §14 引言更新为 7 成员链/7 根覆盖说明；
  5. §14 依赖行同步上述依赖表述与 `dao-memory/Cargo.toml:13-25`；
  6. §14 新增 `dao-memory`、`dao-substrate` 职责行，并把全部成员 `forbid` 行更新为 7 根（含 `dao-memory:19`、`dao-substrate:14`）。
- 与派单预期一致：仅 **7 成员 crate 清单 / 行号基线 / §4.3 依赖表述**（及 §14 对应的记忆/基底行与引用）。既有 ledger/cold 引用文字未改。
- `dao-memory/Cargo.toml:13-25` 实测：`[features]` 默认 `[]`，`embedding = ["dep:rustls","dep:rustls-native-certs"]`，默认不编译网络栈，与 §4.3 表述一致。
- 清单：T-L01/T-L02/T-L03/T-L04/T-I15/T-I23 `SHA256SUMS.txt` 全 exit 0（29/15/60/29/17/15）；`FILES.tsv` 全 0 坏行（T-I15 16/16，无表头格式已单独解析）；T-I15 补丁/文档哈希匹配派单。
- 证据：`01-frozen-manifests-chains.log`、`01b-ti15-files-check.log`、`05-final-integrity.log`。

## 2. §14、7 个根与 159 处引用复算

- §14 实际覆盖 7 个成员 crate 根：`dao-core`、`dao-config`、`dao-memory`、`dao-substrate`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone`；每条根均有职责/证据行。
- `#![forbid(unsafe_code)]` 行号逐文件核对：
  - `dao-core/src/lib.rs:10`、`dao-config/src/lib.rs:12`、**`dao-memory/src/lib.rs:19`**、**`dao-substrate/src/lib.rs:14`**、`dao-ipc-protocol/src/lib.rs:7`、`dao-plugin-sidecar/src/main.rs:6`、`dao-standalone/src/main.rs:6` —— 均实际命中 `#![forbid(unsafe_code)]`（抽查指定两处亦单独通过）；`cargo metadata` 确认 workspace 7 成员。
- 引用全量复算（全查，不抽样）：
  - 我方独立解析器：`refs_checked=163 bad=0`（文件存在、范围合法、端点非空，exit 0）。T-L02 自述 `refs_checked=159 bad=0`；差异固定为上一轮已说明的 4 处口径差（3 处 `dao-config` 引用 + 1 处隐式 `cold_store_fixtures.rs:415-422` 测试引用）。相对上一轮 154 处：新增 9 处（`dao-memory/Cargo.toml:13-25`×2、`dao-memory/src/lib.rs:4-19`×1、`:19`×2、`:21-52`×1、`dao-substrate/src/lib.rs:4-22`×1、`:14`×2），**删除 0**。
  - T-L02 `line-ref-audit.log` 的 `old_exact_mismatch=0`；我方复核 92 个 `exact=True` 内容锚点全部匹配；`new-v5-refs-audit.log` 5 个新增唯一引用全部匹配（包含 `dao-memory` 19 行、`dao-substrate` 14 行）。
  - 既有 ledger/cold 引用无偏移：上一轮 154 处范围仍全部存在且内容锚点一致；`old_refs=150 new_refs=159 added=9 removed=0`（T-L02 口径）与我方 `added=9 removed=0` 一致。
- 证据：`02-security-refs.log`、`02b-security-v5-facts.log`、`02c-sec14-roots.log`。

## 3. T-L04 旧哈希、L1-08 与脚本复跑

- **旧哈希 grep（自跑，T-L04 含 evidence）**：`fc8a3be1`、`5e446a53`、`a2f0a953`、`6ac28415`、`d52481a7`、`019cea4b`、`eb5e76cc`、`3808da26`、`43d98031`、`9041de67`、`a2801ef9`、`b98470f1`、`35104ba8`、`85833e00` 等 **全部 hits=0**；新哈希 `8ea044d5`/`0de9b95d`/`f26f743b`/`464c1d5f`/`0d22f0b1`/`f67907e8`/`650d533f`/`aa9692e6`/`74e18c59` 在脚本/检查单/证据中命中齐全。
- **L1-08 复现**：`release-check.sh` 复跑生成的 `license-provenance-checks.log` 中：
  - `SECURITY_SHA256=0d22f0b14e1755e734f2cebaec08c20f9fa5fbc5356de84eba05552a65f87b4a`
  - **`SECURITY_SHA256_EXPECTED=OK`**
  - 5 项关键安全断言全 `SECURITY: OK`；`results.tsv` 中 `L1-08 PASS`。
- **`release-check.sh` 原样复跑**：exit **1**；`GATE_LICENSE=PASS`、`GATE_CI=FAIL`、`GATE_DOCS=FAIL`、`GATE_USER=FAIL`、`GATE_SIGNOFF=FAIL`、`RELEASE_GATE=FAIL`。
  - 文档记载 `SUMMARY PASS=20 FAIL=2 ...`；本次复跑 `PASS=16 FAIL=6 ...`；差异恰为 4 条环境性 FAIL：C2-04、C2-12（无 gcc，verify exit 101）、C2-05（基线 verify 未跑到 policy 步骤导致 `base_pkgs=''`）、C2-07（verify 日志缺失）；其余 29 项与文档一致。独立 `check-license-policy.py` 两树均 PASS（full 67 包/7 工作区/60 外部/gathered 42；base 36 包/5+31/gathered 26）。
  - D4-01 267 / D4-02 109 / D4-03 86 与文档一致（文档一致性门仍 FAIL）。
- **双链 verify 计数（167/362）**：T-L04 记录证据 `verify.log` 求和 **362 passed / 0 failed / 1 ignored**（7 成员，SPDX 132/132）；`verify-no-ti14.log` 求和 **167 passed / 0 failed / 1 ignored**（5 成员，SPDX 69/69）；均 `RESULT=ALL_PASS`、`cargo audit` 67/36 deps。本沙箱无 gcc，**未独立重跑 cargo test**（静态 `#[test]` 属性 base=168 与 167+1 ignored 结构一致；不把实现者日志当作独立执行证据）。
- 证据：`03-release-check-rerun.log/.exit`、`release-check-rerun/`、`03b-l1-08-results.log`、`03c-verify-counts.log`、`04-oldhash-grep.log`。

## 4. 链正向/逆向与冻结件

- **实际链步数与派单“10 步”说明**：T-L04 §1.2 当前全特性链为 **12 步**（加入 T-I15 `aa9692e6…` 与 T-I23 `74e18c59…`）；文档基线链为 **9 步**（不含 T-I14/T-I15/T-I23）。
  - 全特性 12 步：每步 `git apply --check`/`apply` 全 **0**，`FULL_FORWARD_EXIT=0`；逆序 12 步 `-R`/check 全 **0**，`FULL_REVERSE_EXIT=0`，`REMAINING_FILES=0`。
  - 基线 9 步：每步 check/apply 全 **0**（`BASE_FORWARD_EXIT=0`）；逆序全 **0**（`BASE_REVERSE_EXIT=0`），`REMAINING_FILES=0`。
- T-L04 的 T-L03 v4 哈希、T-L01/T-L02/`SECURITY` 哈希常量与当前件一致；`clean-apply.log`、`clean-apply-no-ti14.log` 的 hash/check/apply 与常量匹配；`BASELINE_SHA_EXIT=0`。
- 冻结件无漂移（见头表）；live 与快照 `diff -rq` 为空。
- 证据：`01-frozen-manifests-chains.log`、`05-final-integrity.log`。

## 5. 发现与关闭状态

| ID | 级别 | 归属 | 状态 | 说明 |
|---|---|---|---|---|
| F-01 | Low | T-L02 | **CLOSED** | `Cargo.toml` 两处 `12–15`；§4.3 依赖表述已按 7 成员/optional embedding 更新 |
| F-02 | Low | T-L01 | **CLOSED** | NOTICE 「派生部分（derived work）」保持；两时点/BSD-3/不背书保留 |
| F-03 | Low/历史 | T-L03 | **CLOSED** | T-L03 v4 report 已更新；旧 T-I14 冲突注记明确“不适用于当前件”；旧版本仅在“失效不得引用”区列出 |
| F-06 | Low | T-L02 | **CLOSED** | `T-L02-security-report.md` 已无旧 `3808da26`；报告无旧哈希残留 |
| F-07 | **Low（仅文档级，新增）** | T-L01 | OPEN（不影响工件） | `license-provenance.md` 第 9/245/299 行仍写最终链为 T-L03 v3 `019cea4b…`，当前最终冻结为 T-L03 v4 `8ea044d5…`；另 T-L05/T-V23/T-I14/T-I15 历史/基线文档含旧哈希（历史标注/引用）；不影响冻结链、许可事实、门禁与工件判定 |
| F-04/F-05 | Info | 共享盘/T-L05 | INFO | 非冻结 T-V23 等新增/历史报告旧哈希，不影响冻结判定 |

## 6. 最终措辞

**许可与发布工件在最终冻结快照上 PASS / 发布门 FAIL 仅因用户侧与文档一致性。**

- 用户侧未关闭项：C2-09 托管 CI NOT_RUN、U3-01 Windows NOT_RUN、U3-02 真实夹具 L2、U3-03 DSH 宿主 NOT_RUN、S5-01～04 PENDING。
- 文档一致性门：D4-01 267 / D4-02 109 / D4-03 86（D4-01/02 FAIL，与刷新后的 T-L04 记载一致）。
- 本沙箱环境：无 gcc，C2-04/C2-12/C2-05/C2-07 环境性 FAIL 已如实标注；未独立重跑 cargo test；L1-08、两条链 apply、引用、哈希、许可与冻结件检查均独立通过。
- 仅余 F-07 等文档级 Low 旧基线/旧哈希文字，不影响许可与发布工件判定。

## 7. 证据索引（`verification/T-VL01R-final-evidence/`） 【外部历史】

| 文件 | 内容 |
|---|---|
| `01-frozen-manifests-chains.log` | 冻结哈希/大小、SHA/FILES、全特性 12 步与基线 9 步正逆链 |
| `01b-ti15-files-check.log` | T-I15 `FILES.tsv` 无表头格式复算 16/16 |
| `02-security-refs.log` / `02b-security-v5-facts.log` | SECURITY 163/163 引用复算、7 根/forbid 行/内容锚点/旧引用无偏移 |
| `02c-sec14-roots.log` / `license-policy-applied*.log` | §14 7 根与 forbid 引用、Cargo feature 事实、两链 policy 67/36 复跑 |
| `03-release-check-rerun.log/.exit` + `release-check-rerun/` | release-check 原样复跑（exit1；L1-08/SECURITY_SHA256_EXPECTED=OK；4 环境性 FAIL） |
| `03b-l1-08-results.log` / `03c-verify-counts.log` | L1-08 与 results diff；记录证据 362/167 与独立 policy 计数 |
| `04-oldhash-grep.log` | T-L04 旧哈希全 0；仓库级残留位置（历史/仅文档） |
| `05-final-integrity.log` | 结束时冻结件哈希、本地快照完整性、live diff 为空 |
| `validate_security_refs.py` | 引用全量复算脚本 |

[Context: 使用率约 78%；状态摘要：最终最小增量 PASS；新 SECURITY 0d22f0b1/48851B、T-L02 补丁 464c1d5f/49230B、T-L04 34c273e7/5283613b 取件匹配；差异仅 7 成员清单/行号基线/§4.3 依赖表述；§14 覆盖 7 根、dao-memory:19/dao-substrate:14 正确、引用 163/163（T-L02 口径 159）bad=0、旧引用无偏移；T-L04 旧哈希全 0、L1-08 复现 OK、双链 12/9 步正逆全 0；无 gcc 致 4 条环境性 FAIL（含新增 C2-05 环境耦合）；仅剩文档级 Low（L01 provenance 仍写 T-L03 v3 等）。]
