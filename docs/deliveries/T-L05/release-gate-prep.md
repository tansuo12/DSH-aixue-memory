# T-L05 发布门备料：门清单、判据与合并验证（历史快照，2026-12-20；仓库已于 2026-12-21 起公开；本轮不判定发布；不要求签字）

> **状态标注：历史快照 / 已被取代（GOV-04 治理标注，2026-12-23）**
> 本文是 2026-12-20 T-L05 发布门备料的历史快照，文中成员/包/CI/PR/测试数字与“当前私有”状态均为当时口径，不代表当前事实；历史结论原文保留不改写。仓库已于 2026-12-21 起公开（D-2026-12-21-01），凡“当前为私有仓库/公开时点待定”均仅作历史记录。当前权威来源：`docs/rust-rewrite/workspace-skeleton.md`（10 成员 / 87 包 = 10 工作区 + 77 外部 / 外部上限 80 / `deny.toml` 仅禁 `tokio`、`sqlx` / CI `linux-x64`+`windows-x64`）、`SECURITY.md`、`.github/workflows/ci.yml`、`docs/rust-rewrite/napi-integration.md`（2026-12-22 Windows x64 验证记录）、`docs/rust-rewrite/build-and-release.md` 及最新 CI run 原始输出。**当前测试数以 CI run 原始输出为唯一事实源**；本文内各组测试数均为 2026-12-20 历史值，未锚定 run 者标“未锚定历史值”。

> **口径声明（本轮硬约束）**
> 1. **本轮不判定发布、不要求签字**（G18-13）：本文只做发布门口径备料与对照清单，不写 PASS/FAIL 发布判定，不要求用户签署任何文件。
> 2. **历史口径（已被取代）**：本文成文时按 G18-07 记为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01），本条仅保留历史记录。
> 3. **未经用户实测不得声称可用**；任何合并后结论只代表命令行与 CI 事实，不代表 Windows、真实 DSH 宿主或真实旧数据已通过。
> 4. **不改 T-L04 冻结窗口数字**：T-L04 冻结事实保持 `suites=74 / passed=519 / failed=0 / ignored=1`、CI run `50618365638`、冻结时点 `main` `6be4456` 的原记录（G18-13）；本文引用这些事实，不改写原文。
> 5. **G18-09 外部历史口径**：仓库只放源码与文档；`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 不纳管，凡引用均标 `【外部历史】`。
> 6. **官方对照基线**：`deepseek-ai/deepseek-harness` 固定快照 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（`dsh-v0.3.0-rc.4`）；UI 对照面在 `apps/web`、`apps/desktop`、`packages/client`（67 个 `ui-*`）与 `packages/extensions/ui-cordis`；MCP 对照面在 `packages/mcp/*`；相关包定性为**历史非官方 TS 包快照（9 个 TS 包）**，不得再称旧称或视为官方参照。

| 项 | 值 |
|---|---|
| 任务 | T-L05 发布门口径备料（责任角色：DSH-DAO经理；属验收与呈报口径，不写实现） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 基线 | `main` `cc336336d8bcb0636edce60260898868243b2b6e` |
| 分支 | `trae/agent-release-gate`（基于 `main` `cc33633`；仅新增本文档，不改代码、不改 T-L04 原文、不合并、不强推） |
| 唯一主交付物 | `docs/deliveries/T-L05/release-gate-prep.md` + 对应 PR（本目录同时保留历史治理报告 `naming-consistency-report.md`，两者互不改写） |
| 当前发布判定 | **本轮不判定发布、不要求签字**；历史时点为私有仓库，仓库已于 2026-12-21 起公开（D-2026-12-21-01） |
| 证据口径 | 证据指针须可追溯到 commit / PR / CI run / 仓库文件或独立验证记录；本文不替代独立验证与用户实测 |

---

## 1. 当前主线状态快照（可直接引用的事实）

| 对象 | 分支 / 提交 | 范围与关键事实 | 验证 / 治理 / CI | 合并状态 |
|---|---|---|---|---|
| `main` 基线 | `cc336336d8bcb0636edce60260898868243b2b6e` | 8 成员 / 68 包；默认特性 74 suites / 519 passed / 0 failed / 1 ignored；SPDX 187/187 | CI run `50618365638` **success** | 已入库；本轮只读 |
| PR #1 T-G18R | `trae/agent-g18r-fix` @ `f6aca68`（[PR #1](https://github.com/tansuo12/DSH-aixue-memory/pull/1)） | 63 文件（61 md + `.gitignore` + `NOTICE`）；11 提交、0 merge | 独立验证 PASS（74/519、0 warning）+ 治理 PASS | OPEN，待用户合并 |
| PR #2 T-I19 | `trae/agent-i19-plugin-adapter` @ `dae3649`（[PR #2](https://github.com/tansuo12/DSH-aixue-memory/pull/2)） | 14 文件；+4008/-0；79 suites / 559 passed / 0 failed / 1 ignored；0 warning | 门禁 PASS；独立验证 PASS + 治理 PASS（0 阻塞 / 0 非阻塞） | OPEN，待用户合并 |
| PR #3 T-I20 | `trae/agent-i20-ui-host` @ `883ec02`（[PR #3](https://github.com/tansuo12/DSH-aixue-memory/pull/3)） | 21 文件；+6722/-49；79 suites / 568 passed / 0 failed / 1 ignored；0 warning | 独立验证 PASS + 治理 PASS；CI **queued** | OPEN，待用户合并 |
| T-I21 集成 | `trae/agent-i21-dual-form` @ `1f9fbcdbea8f838625d570dde1d74971497be60c` | 24 提交；9 成员 / 69 包 / 16 边；84 suites / 608 passed / 0 failed / 1 ignored；0 warning；SPDX 213/213 | 独立验证 PASS + 治理 PASS | **已推送到 origin，未开 PR、未合并**；按 §3.4 在三次合并后单独 PR 引入 |

> **测试数口径（GOV-05，历史值）**：上表 `main` 74 suites / 519 passed / 0 failed / 1 ignored 对应 CI run `50618365638`（`main` `6be4456`，2026-12-20），为历史值；PR #2 79/559、PR #3 79/568、T-I21 84/608 及 all-features 528 为**未锚定历史值**（无对应 CI run 原始输出）。当前测试数以 CI run 原始输出为唯一事实源（如 2026-12-22 run `51197689580`、head `7326544`（PR #5 分支，非 main 基线验证）：`linux-x64` 默认 86 suites / 612 passed / 0 failed / 1 ignored、all-features 621 passed；`windows-x64` 默认 578 passed、all-features 587 passed）。

**用户裁定（2026-12-20，已生效；其中 G18-07 的私有口径已被 2026-12-21 公开事实取代）**

- **G18-09**：仓库只放源码与文档；`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 不纳管（标 `【外部历史】`）。 【外部历史】
- **G18-07（历史裁定，已被 D-2026-12-21-01 取代）**：当时保持私有；仓库已于 2026-12-21 起公开，本条仅作历史记录。
- **G18-13**：重开冻结窗口，按新基线刷新事实，但**不做发布判定、不要求签字**。T-L04 冻结记录：`suites=74 / passed=519 / failed=0 / ignored=1`、run `50618365638`、`main` `6be4456`。
- **G18-15 / 官方基线修正**：相关包定性为**历史非官方 TS 包快照**，不再作为官方参照或排期依据；官方固定快照 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（`dsh-v0.3.0-rc.4`）。

---

## 2. 发布门清单（逐门状态 / 判据 / 证据指针）

### 2.1 状态记号（本文统一口径）

| 状态 | 含义 |
|---|---|
| PASS | 对应范围内已有仓库文件 / 独立验证 / CI / 治理证据支撑；合并后仍须按 §3 复跑记录 |
| 待合并 | 改动尚未进入 `main`（PR OPEN 或分支已推送但未开 PR、未合并），或合并后关键门禁尚未在 `main` 上跑完；合并后按 §3 复跑并留证 |
| 待实测 | 必须由用户在本机 / 目标环境 / 真实宿主执行；不得由文档或 Linux 沙箱替代 |
| N/A | 本轮不适用或用户裁定不要求（如签字，G18-13） |

### 2.2 门清单

| # | 发布门 | 状态 | 判据（通过条件） | 证据指针 | 备注 |
|---:|---|---|---|---|---|
| 1 | **来源与许可** | **PASS** | `LICENSE`（MIT，`Copyright (c) 2026 DSH-DAO`）、`NOTICE`（派生声明、MIT/BSD-3 两时点、不主张官方背书）、`licenses/DSH-MIT.txt`、`licenses/DSH-BSD-3-Clause.txt` 齐全；`check-spdx-headers.py` 全通过（`main` 187/187；合并后预期 213/213）；无 GPL/AGPL/无许可证代码 | `LICENSE`、`NOTICE`、`licenses/`、`docs/rust-rewrite/license-provenance.md`、`docs/rust-rewrite/dsh-official-baseline.md`、`docs/deliveries/T-L04/release-checklist.md` §2、`docs/deliveries/T-G18R/T-G18R-fix-report.md`；本次实测 `python3 scripts/check-spdx-headers.py` → `scanned_files=187`、`spdx_header_files=OK (187/187)`、`RESULT=PASS` | 许可证白名单 / 拒绝族仍待用户最终确认（属签字项，本轮不要求签字；非法律意见）；T-L01 状态为 `pending_user_final_confirmation` |
| 2 | **第三方依赖** | **待合并** | 合并后 `cargo metadata --locked` 得 9 成员；`Cargo.lock` 69 包（9 工作区 + 60 外部）；内部运行时边 16；`check-deps.py` 三档 PASS；`check-license-policy.py` `packages_checked=69 (workspace=9 external=60)` 且 `RESULT=PASS`；`cargo deny --all-features ...` 四类 ok；`cargo audit` exit 0（0 漏洞）；无新增外部 crate 许可违规 | `Cargo.toml`、`Cargo.lock`、`deny.toml`、`scripts/check-deps.py`、`scripts/check-license-policy.py`、`scripts/test-license-policy.sh`、`docs/rust-rewrite/workspace-skeleton.md`、PR #2 / PR #3 / T-I21 分支验证记录 | **cargo-deny / cargo-audit / check-license-policy 未全跑**：合并后必须按 §3.3 补跑并记录原始输出；`69 包` 与 `16 边` 以合并后命令输出为准 |
| 3 | **安全与数据** | **PASS** | `SECURITY.md` 如实披露本地明文落盘、无静态加密、风险由使用者自行管理并给出自保建议；`check-unsafe.sh` 无 `unsafe`（当时（9 成员基线）`main` 8/8 crate 根、0 token、合并后预期 9/9；当前成员数为 10，以 `Cargo.toml` workspace members 为准）；仓库无密钥 / `.env*` / 个人数据 / 构建产物；构建 0 warning；已知功能限制未隐藏（见 §5 OBS-I21-01/02） | `SECURITY.md`（以仓库当前 `SECURITY.md` 为准：`sha256sum SECURITY.md`、`wc -c SECURITY.md`；不写死哈希）、`scripts/check-unsafe.sh`、`.gitignore`、`docs/deliveries/T-L02/T-L02-security-report.md`、T-L04 §2.1/§3.1 | 合并后复跑 `check-unsafe.sh` 与泄露检查（§3.3）；OBS-I21-01/02 属未决能力边界，不构成已关闭项 |
| 4 | **CI** | **待合并** | `main` 每次合并后 GitHub Actions `ci / linux-x64` **success**；PR #3 的 queued CI 变绿；T-I21 PR 必须走远端 CI 并 success；CI 步骤覆盖 `cargo check`、`cargo test`、依赖预算、unsafe、SPDX、license policy、负向样例、`cargo deny`、`cargo audit` | `.github/workflows/ci.yml`、run `50618365638`（`main` `6be4456`，success）、PR #1/#2 门禁 PASS、PR #3 CI queued、T-I21 分支已推送到 origin（tip `1f9fbcdb…`）但未开 PR、未合并 | **历史快照**：当时 CI 仅 Linux x64；当前 CI 已含 `linux-x64` 与 `windows-x64`（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success，见 `workspace-skeleton.md` §7）；合并后必须等 `main` CI success 再继续下一步 |
| 5 | **测试** | **待合并** | `main` 基线 74 suites / 519 passed / 0 failed / 1 ignored；合并后最终期望 84 suites / 608 passed / 0 failed / 1 ignored、0 warning；PR #2 阶段 79/559、PR #3 阶段 79/568；`cargo check --workspace --all-targets --locked` exit 0 且无 warning | `docs/rust-rewrite/standalone.md`、`docs/deliveries/T-L04/release-checklist.md` §0.1、PR #2 / PR #3 验证记录、T-I21 分支验证记录（84/608/0/1、0 warning）、§3.3 命令 | 默认特性口径；上述为 2026-12-20 历史值（`main` 74/519 对应 run `50618365638`；79/559、79/568、84/608 为未锚定历史值）；all-features `528` 是冻结基线（74 suites）的**静态推导**（未锚定历史值），不得当作当前实测值；当前测试数以 CI run 原始输出为唯一事实源 |
| 6 | **文档一致性** | **PASS** | T-G18R 治理 PASS（`main` `cc33633`；61 个纳管 `.md`）；术语按 `dsh-official-baseline.md`（历史非官方 TS 包快照口径）；外部历史路径均已标记；无新增旧仓库名 / 旧术语命中；本文档不改 T-L04 数字 | `docs/deliveries/T-G18R/T-G18R-fix-report.md`、`docs/rust-rewrite/dsh-official-baseline.md`、`docs/deliveries/T-L04/release-checklist.md` §5、本次提交的治理自检记录 | 外部脚本 `scripts/check-doc-consistency.sh` 按 G18-09 不纳管（`【外部历史】`）；合并 T-I21 后需按 §3.3 复扫（T-I21 分支治理 PASS 已支撑，合并后以 `main` 复核为准） |
| 7 | **证据完整性** | **PASS** | 按 G18-09 仓库只放源码与文档：外部脚本 / 外部证据目录 / 补丁 / 签字表 / 真实夹具不纳管且引用均标 `【外部历史】`；每个 PR / 分支均有验证 PASS + 治理 PASS 记录；证据指针可追溯到 commit / PR / run / 文件；无伪造或预填用户实测结果 | `docs/deliveries/T-G18R/T-G18R-fix-report.md` §7、`docs/deliveries/T-L04/release-checklist.md` §0.4/§9、`verification/`、本文 §1/§3/§7 | T-I21 分支已推送到 origin 但未开 PR、未合并；开 PR 时须随 PR 说明附上验证 / 治理证据指针；仓库内不新增外部证据目录（`【外部历史】`） |
| 8 | **用户实测** | **待实测** | 用户在本机 / 目标环境按 §4 逐项执行并归档原始输出与退出码；任何未执行项写 `NOT_RUN`，不得以 Linux 沙箱结果替代；通过前不得声称可用 | `docs/deliveries/T-L04/release-checklist.md` §4、`docs/deliveries/T-B05/windows-build-test-checklist.md`、本文 §4、§5 | 未做项：Windows x64、Node ≥24.9、真实 DSH 宿主、TS Cordis 壳 / React UI / locale / 6 spec、真实旧数据夹具（L2-受限） |
| 9 | **签字** | **N/A** | 本轮不要求签字（G18-13）；历史 S5-01～S5-04 记录保持外置留档、不纳入仓库；未来若用户决定仓库可见性或发布时点，由用户另行决定 | `docs/deliveries/T-L04/release-checklist.md` §6、`docs/deliveries/T-G18R/T-G18R-fix-report.md` §1.2、`【外部历史】USER-SIGNOFF.tsv` | 不写 PASS/FAIL 发布判定；不预填签字 |

### 2.3 逐门要点（对照用）

1. **来源与许可**：文件与 SPDX 门禁已在 `main` 通过；合并 T-I21 后预期 `scanned_files=213`、`OK (213/213)`。白名单（`MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`）与拒绝族（`GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*`）仍需用户最终确认，不属本轮签字要求。
2. **第三方依赖**：`main` 当前 8 成员 / 68 包；目标合并态 9 成员 / 69 包 / 16 边。外部包 60 个与 `main` 一致（69 − 9 = 60）。若合并后数字漂移，按 FAIL 处理并由责任角色说明，不得改口径凑数。
3. **安全与数据**：当时（9 成员基线）`SECURITY.md` 快照覆盖 8 个成员 crate 根；当前成员数为 10（以 `Cargo.toml` workspace members 为准），`SECURITY.md` 以仓库当前文件为准：`sha256sum SECURITY.md`、`wc -c SECURITY.md`，不写死哈希；合并后若 `SECURITY.md` 随 T-I21 更新，以实测为准并记录新快照。明文落盘、无静态加密是已披露事实，不是“已加密”。
4. **CI**：不能以 PR 分支的本地验证替代合并后 `main` 的 CI；PR #3 CI queued 与 T-I21 已推送但未开 PR、未合并意味着 PR 级 CI 证据尚不完整（状态：待合并）。
5. **测试**：各阶段数字分列，不得混写为单一数字：`main` 74/519/0/1 → PR #2 79/559/0/1 → PR #3 79/568/0/1 → T-I21 PR 84/608/0/1。上述均为 2026-12-20 历史值（仅 `main` 74/519 锚定 run `50618365638`，其余为未锚定历史值）；当前测试数以 CI run 原始输出为唯一事实源（见 §1 测试数口径）。
6. **文档一致性**：`T-G18R` 在 `main` `cc33633` 上治理 PASS；本文档只新增本文件，不修改 T-L04 或其他历史报告。合并 T-I21 后再做一次只读复扫并记录。
7. **证据完整性**：仓库不纳管证据目录不等于无证据；外部归档与 PR/验证记录须可追溯。外部证据目录、补丁、签字表、真实夹具的引用一律标 `【外部历史】`。 【外部历史】
8. **用户实测**：当前全部未执行；必须由用户产生证据并归档。不得声称 Windows、真实 DSH 宿主、真实旧数据迁移或 UI 联调已通过。
9. **签字**：本轮 N/A；不做发布判定、不要求签字、不预填 `USER-SIGNOFF.tsv`（该文件按 G18-09 外置）。 【外部历史】

---

## 3. 合并顺序与合并后验证清单

> 合并由用户在 GitHub PR 界面或本机执行；本分支不合并 `main`、不强推。任一阶段出现冲突、CI 红或期望值不符，立即停止后续合并，由对应责任角色 rebase / 修复后重新验证，不得跳步或用强推掩盖。

### 3.1 合并前前置检查

```bash
# 在仓库根目录执行（本机需已登录 gh 且具备读取 PR 权限）
git fetch origin main
git checkout main
git pull --ff-only origin main
git status --porcelain          # 预期：空输出（工作区干净）
git rev-parse HEAD              # 预期：cc336336d8bcb0636edce60260898868243b2b6e

gh pr view 1 --repo tansuo12/DSH-aixue-memory --json state,mergeable,headRefOid
gh pr view 2 --repo tansuo12/DSH-aixue-memory --json state,mergeable,headRefOid
gh pr view 3 --repo tansuo12/DSH-aixue-memory --json state,mergeable,headRefOid
# 预期：state=OPEN、mergeable=MERGEABLE；headRefOid 前缀依次 f6aca68 / dae3649 / 883ec02
```

说明：PR #1 → #2 → #3 的 base 均为 `main`；若 #2 或 #3 在 #1 合并后显示冲突，停止并通知对应分支责任角色基于新 `main` rebase / 重新验证，不手工改他人交付物。

### 3.2 建议合并顺序与分阶段期望

| 阶段 | 合并对象 | 进入 `main` 的内容 | 阶段期望（默认特性） | 通过条件 |
|---:|---|---|---|---|
| 0 | 基线 `main` `cc33633` | 8 成员 / 68 包；74 suites / 519 passed / 0 failed / 1 ignored；SPDX 187/187 | 已知事实 | CI run `50618365638` success |
| 1 | **PR #1** `trae/agent-g18r-fix` @ `f6aca68` | T-G18R 文档与配置聚合修复（63 文件：61 md + `.gitignore` + `NOTICE`；11 提交 0 merge） | 代码/测试不变：8 成员 / 68 包；74/519/0/1；SPDX 187/187；0 warning | 合并后 `main` CI **success**；治理 PASS |
| 2 | **PR #2** `trae/agent-i19-plugin-adapter` @ `dae3649` | T-I19 插件适配薄层（14 文件 +4008/-0） | 79 suites / 559 passed / 0 failed / 1 ignored；0 warning | 合并后 `main` CI **success**；验证 PASS + 治理 PASS |
| 3 | **PR #3** `trae/agent-i20-ui-host` @ `883ec02` | T-I20 UI 宿主接线（21 文件 +6722/-49） | 79 suites / 568 passed / 0 failed / 1 ignored；0 warning | PR #3 的 queued CI 变绿且合并后 `main` CI **success**；验证 PASS + 治理 PASS |
| 4 | **T-I21 联调报告独立 PR**（分支 `trae/agent-i21-dual-form` @ `1f9fbcdbea8f838625d570dde1d74971497be60c`，已推送到 origin，未开 PR、未合并；在三次合并后单独 PR 引入） | T-I21 双形态联调与联调报告（24 提交） | **9 成员 / 69 包 / 16 边；84 suites / 608 passed / 0 failed / 1 ignored；SPDX 213/213；0 warning** | 远端 CI **success**；独立验证 PASS + 治理 PASS；按 §3.3 全量复跑通过 |

**合并后 `main` 最终期望值（阶段 4 完成后，发布门口径；以下均为 2026-12-20 历史期望值，已被当前事实取代）**：

- 工作区：**9 成员 / 69 包（9 工作区 + 60 外部）/ 16 条内部运行时边**（历史值；当前为 10 成员 / 87 包 = 10 工作区 + 77 外部 / 20 边，见 `workspace-skeleton.md`）
- 测试：**84 suites / 608 passed / 0 failed / 1 ignored**（默认特性；未锚定历史值；当前测试数以 CI run 原始输出为唯一事实源）
- SPDX 头门禁：**213/213**（历史值）
- 构建警告：**0 warning**
- 前提：三次合并 + T-I21 联调报告独立 PR 全部完成且 `main` CI success；任一数字不符即按 FAIL 处理并回退对应合并。

### 3.3 合并后逐条验证命令与期望输出

以下命令在仓库根目录执行；要求 `rustc/cargo 1.100.1`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`、`python3`、`git` 可用。建议每阶段合并后至少跑 A、B、D；全部合并完成后跑 A–G 全量。

```bash
# 0) 工具链
rustc --version          # 预期：rustc 1.100.1 (...)
cargo --version          # 预期：cargo 1.100.1 (...)
cargo deny --version     # 预期：cargo-deny 0.22.3
cargo audit --version    # 预期：cargo-audit 0.23.0（或 cargo-audit-audit 0.23.0）
```

#### A. 合并形态与工作区规模

```bash
git log -1 --oneline
# 预期：HEAD 为该阶段合并后的 main 提交

gh run list --repo tansuo12/DSH-aixue-memory --branch main --limit 1 \
  --json databaseId,status,conclusion,headSha
# 预期：status=completed、conclusion=success、headSha 与当前 HEAD 一致；记录 run id

python3 scripts/check-deps.py | tee /tmp/dao-check-deps.log
# 预期关键行：
#   TARGET=x86_64-unknown-linux-gnu
#   workspace_members=9
#   workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 9/9)
#   workspace_internal_runtime_edges=16 (dao-...)
#   tier1_RESULT=PASS
#   tier2_RESULT=PASS
#   tier3_RESULT=PASS

grep -c '^\[\[package\]\]' Cargo.lock
# 预期：69（9 工作区 + 60 外部）
```

#### B. 构建与默认特性测试

```bash
cargo check --workspace --all-targets --locked 2>&1 | tee /tmp/dao-check.log
echo "check_exit=${PIPESTATUS[0]}"    # 预期：check_exit=0
grep -c '^warning' /tmp/dao-check.log || true
# 预期：0

cargo test --workspace --locked 2>&1 | tee /tmp/dao-test.log
echo "test_exit=${PIPESTATUS[0]}"     # 预期：test_exit=0
grep -c '^test result:' /tmp/dao-test.log
# 预期：84
awk '/^test result:/ {p+=$4; f+=$6; i+=$8} END {print "passed="p, "failed="f, "ignored="i}' /tmp/dao-test.log
# 预期：passed=608 failed=0 ignored=1
grep -c '^warning' /tmp/dao-test.log || true
# 预期：0
```

分阶段核对（与 §3.2 对应，不得混写；以下均为 2026-12-20 历史值，其中仅 `main` 74/519 锚定 run `50618365638`，其余为未锚定历史值；当前测试数以 CI run 原始输出为唯一事实源）：

- `main` `cc33633`：74 suites / 519 passed / 0 failed / 1 ignored（run `50618365638`，`main` `6be4456`）
- 合并 PR #2 后：79 suites / 559 passed / 0 failed / 1 ignored（未锚定历史值）
- 合并 PR #3 后：79 suites / 568 passed / 0 failed / 1 ignored（未锚定历史值）
- 合并 T-I21 独立 PR 后：84 suites / 608 passed / 0 failed / 1 ignored、0 warning（未锚定历史值）

#### C. 许可证与依赖门禁（合并后必须补跑）

```bash
python3 scripts/check-spdx-headers.py | tee /tmp/dao-spdx.log
echo "spdx_exit=${PIPESTATUS[0]}"
# 预期：scanned_files=213；spdx_header_files=OK (213/213)；RESULT=PASS；exit=0

bash scripts/check-unsafe.sh | tee /tmp/dao-unsafe.log
# 预期：crates_checked=9；forbid_unsafe_code=OK (9/9 crate roots)；
#       unsafe_token_occurrences=0；RESULT=PASS

python3 scripts/check-license-policy.py | tee /tmp/dao-license-policy.log
echo "license_policy_exit=${PIPESTATUS[0]}"
# 预期：graph_targets=OK (...)；graph_all_features=OK (true)；
#       licenses_allow_exact=OK (...)；
#       packages_checked=69 (workspace=9 external=60)；
#       external_packages=60；all_package_licenses_allowed=OK (69 packages)；
#       RESULT=PASS；exit=0（gathered_crates 以本次输出为准并记录）

bash scripts/test-license-policy.sh | tee /tmp/dao-license-samples.log
# 预期：copyleft 7 个负向样例 exit 4、optional-feature GPL exit 4、MIT 正对照 exit 0；
#       RESULT=PASS；exit=0

cargo deny --all-features --log-level info check advisories bans licenses sources \
  2>&1 | tee /tmp/dao-deny.log
echo "deny_exit=${PIPESTATUS[0]}"
# 预期：exit=0；advisories ok / bans ok / licenses ok / sources ok

cargo audit 2>&1 | tee /tmp/dao-audit.log
echo "audit_exit=${PIPESTATUS[0]}"
# 预期：exit=0；0 vulnerabilities
```

> 以上 `check-spdx-headers.py`、`check-unsafe.sh`、`check-license-policy.py`、`test-license-policy.sh`、`cargo deny`、`cargo audit` 为仓库内可复跑门禁；当前合并候选的 `cargo deny` / `cargo audit` / `check-license-policy.py` 尚未全量留有合并后 `main` 证据，因此“第三方依赖”门状态保持**待合并**，不以分支验证代替本清单实跑。

#### D. 文档一致性与仓库卫生（只读）

```bash
git status --porcelain
# 预期：空输出

git ls-files '*.md' | wc -l
# 预期：记录实际数（main cc33633 为 61）；与 PR 说明对照，不应无故漂移

# 旧仓库名残留与旧术语扫描：规则定义见 T-L04 §5.1（本文件不复述字面模式）；
# 预期：除历史规则/历史报告语境（T-L04 §5.1、T-L05 历史 naming 报告）外无新增命中。
# 至少确认本文件与本次变更未新增旧仓库名、旧术语或未标记的外部历史路径。

# 纳管文件不得包含构建产物 / 证据目录 / 密钥 / 补丁
git ls-files | grep -E '(^|/)(target|evidence|node_modules)/|\.env(\.|$)|\.(o|a|so|dll|dylib|exe|pdb|rlib|rmeta)$|\.patch$' || true
# 预期：无输出

test -s LICENSE && test -s NOTICE && test -s SECURITY.md
sha256sum SECURITY.md && wc -c SECURITY.md
# 预期：文件存在；记录当前 `SECURITY.md` 的 sha256 与字节数（以仓库当前文件为准，不写死哈希）
```

#### E. 证据完整性检查

```bash
# 每个合并后阶段保留以下四项（存放于外部归档，不写入仓库【外部历史】）：
# 1) 合并后的 main commit SHA 与对应 CI run id / conclusion
# 2) /tmp/dao-check.log、/tmp/dao-test.log 原始输出与退出码
# 3) /tmp/dao-check-deps.log、/tmp/dao-spdx.log、/tmp/dao-unsafe.log、
#    /tmp/dao-license-policy.log、/tmp/dao-deny.log、/tmp/dao-audit.log
# 4) 用户实测（§4）原始输出；未执行项写 NOT_RUN
```

#### F. 期望值速查表

| 检查项 | 命令 / 取证点 | `main` `cc33633` | PR #2 合并后 | PR #3 合并后 | T-I21 独立 PR 合并后（最终期望） |
|---|---|---|---|---|---|
| 工作区成员 | `check-deps.py` → `workspace_members=` | 8 | 以实际输出记录 | 以实际输出记录 | **9** |
| `Cargo.lock` 包数 | `grep -c '^\[\[package\]\]' Cargo.lock` | 68 | 以实际输出记录 | 以实际输出记录 | **69**（9 + 60） |
| 内部运行时边 | `check-deps.py` → `workspace_internal_runtime_edges=` | 以输出为准 | 以实际输出记录 | 以实际输出记录 | **16** |
| 测试结果 | `cargo test --workspace --locked` | 74 / 519 / 0 / 1 | 79 / 559 / 0 / 1 | 79 / 568 / 0 / 1 | **84 / 608 / 0 / 1** |
| warning | `grep -c '^warning'` | 0 | 0 | 0 | **0** |
| SPDX | `check-spdx-headers.py` | 187/187 | 以实际输出记录 | 以实际输出记录 | **213/213** |
| CI | GitHub Actions `main` | run `50618365638` success | 需 success | 需 success | 需 success |

> **GOV-05 测试数口径**：上表为 2026-12-20 历史快照值（`main` 74/519 锚定 run `50618365638`；79/559、79/568、84/608 为未锚定历史值）；当前测试数以 CI run 原始输出为唯一事实源（2026-12-22 run `51197689580`、head `7326544`（PR #5 分支，2026-12-22，非 main 基线验证）实测见 §1 测试数口径）。当前工作区事实为 10 成员 / 87 包 / 20 边（见 `workspace-skeleton.md`），不再是表中 9/69/16。

### 3.4 T-I21 联调报告的引入方式（三次合并后单独 PR）

1. 先完成 PR #1 → #2 → #3 合并，并确认每次合并后 `main` CI success。
2. 将 `trae/agent-i21-dual-form` @ `1f9fbcdbea8f838625d570dde1d74971497be60c`（24 提交，独立验证 PASS + 治理 PASS，**已推送到 origin，未开 PR、未合并**）基于最新 `main` 整理后推送分支，**单独开 PR 到 `main`**；不得与 PR #1/#2/#3 混并，不得强推 `main`。
3. 该 PR 描述须写明：T-I21 双形态联调范围、联调报告路径、验证记录（84/608/0/1、9 成员 / 69 包 / 16 边、SPDX 213/213、0 warning）、治理记录（PASS）、以及 §5 未决项（OBS-I21-01/02 等）。
4. PR 的远端 CI 必须 success；由用户合并后再按 §3.3 跑 A–G 全量，确认最终期望值；任何数字不符即停止并回退该 PR。
5. 本文档不改写 T-L04 冻结窗口数字；T-I21 合并后的新事实另行记录，不回填成 T-L04 冻结时点的旧数字。

---

## 4. 用户实测清单（当前全部未执行；待实测）

> **未经用户实测不得声称可用。** 以下仅列步骤与证据要求，本文不预填通过；未执行项写 `NOT_RUN`，证据存外部归档。 【外部历史】

| 编号 | 实测项 | 当前状态 | 判据与要点 | 证据指针 |
|---:|---|---|---|---|
| U-1 | Windows x64 本地构建与 `cargo test` | **待实测 / NOT_RUN** | 按 `docs/deliveries/T-B05/windows-build-test-checklist.md` 并将链步骤更新为当前 `main`（三次合并 + T-I21 PR 后）；记录 `rustc/cargo 1.100.1`、`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`（期望 84/608/0/1）、`check-deps.py --target x86_64-pc-windows-msvc`、`check-unsafe.sh`、SPDX、license policy、`cargo deny --all-features ...`、`cargo audit` | 用户本机原始日志、退出码、`results.tsv`；外部归档 |
| U-2 | Node ≥24.9 与真实 DSH 宿主联调 | **待实测 / NOT_RUN** | 记录 `node --version`（≥24.9；官方宿主 `package.json` 要求按其基线复核）、宿主 commit 固定 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（`dsh-v0.3.0-rc.4`）；启用插件/UI 宿主并执行真实工具调用、scope 隔离、账本落盘与重启恢复 | 宿主版本/commit、安装与运行日志、工具输入/输出摘要；外部归档 |
| U-3 | TS Cordis 壳 / React UI / locale / 6 spec 覆盖 | **待实测 / 未覆盖** | 当前无真实 DSH 宿主 / TS Cordis 壳 / React UI / locale / 6 spec 实测；不得宣称已覆盖或已可用 | 实测或缺口记录；外部归档 |
| U-4 | 真实旧数据迁移 / 等价复跑 | **待实测 / L2-受限** | 仅有合成夹具；真实旧数据夹具按 G18-09 不纳管；到位后在隔离环境执行迁移/等价复跑并归档迁移前后快照与回滚结果 | `fixtures/rust-rewrite-real/`（`【外部历史】`）、用户实测日志；外部归档 |
| U-5 | 独立形态 / MCP 冒烟（用户环境） | **待实测 / NOT_RUN** | 真实配置严格校验、6 个 MCP 工具与 12 个模型工具、fail-closed 行为、重启恢复；记录命令与退出码 | 用户原始输出；外部归档 |
| U-6 | 用户确认业务可用 | **待实测** | 仅在 U-1～U-5 证据齐全且用户确认后，才可在对外表述中声称“经用户实测可用”；本轮不做该判定 | 用户确认记录（外部） |

---

## 5. 风险与未决（不夸大、不隐藏）

| 编号 | 风险 / 未决项 | 影响 | 当前事实 / 证据指针 | 处置 / 触发条件 |
|---|---|---|---|---|
| OBS-I21-01 | **无跨进程 UI 本地 RPC** | UI 宿主与本地服务之间尚无跨进程 RPC 通路；当前联调不能代表真实跨进程宿主可用 | T-I21 分支验证 / 治理记录标注为观察项 | 保持未决；对外表述不得声称跨进程 UI RPC 可用；后续任务单独验收 |
| OBS-I21-02 | **`write_facet` / `remember` 仅 pending ingest** | 写入暂存而非直接完成召回链路；行为与最终一致语义存在边界 | T-I21 分支验证 / 治理记录标注为观察项 | 保持未决；文档与汇报须明示；后续任务单独验收 |
| R-03 | **无真实 DSH 宿主 / TS Cordis 壳 / React UI / locale / 6 spec** | 未在真实 DSH 宿主验证；TS Cordis 壳、React UI、locale 与 6 个 spec 未实测/未覆盖 | T-L04 §4.3；T-I21 验证记录；§4 U-2/U-3 | 归“用户实测”；未实测前不得声称宿主集成或 UI 可用 |
| R-04 | **Windows x64 未测（历史快照）** | 当时 CI 仅 Linux x64；当前 CI 已含 `windows-x64`（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success）并有 `napi-integration.md` §5（2026-12-22）本机记录，仍非独立安全审计 | `.github/workflows/ci.yml`；`docs/rust-rewrite/napi-integration.md` §5；`workspace-skeleton.md` §7 | 历史风险保留；当前以 CI 原始输出与验证记录为准 |
| R-05 | **Node ≥24.9 未测** | 宿主工具链兼容性未实测（官方宿主 `package.json` 要求以固定基线复核为准） | T-L04 §4.3；§4 U-2 | 用户实测记录版本与结果 |
| R-06 | **all-features `528` 为静态推导（未锚定历史值）** | T-L04 冻结基线 74 suites 的 all-features `528 passed / 0 failed / 1 ignored` 未由 run `50618365638` 单独实测（该 run 仅默认特性 519） | `docs/rust-rewrite/standalone.md`；T-L04 §0.1 | 不得把 528 当作实测值；当前测试数以 CI run 原始输出为唯一事实源 |
| R-07 | **`cargo-deny` / `cargo-audit` / `check-license-policy` 未全跑** | 合并候选（9 成员 / 69 包）的依赖与许可证完整证据尚缺 | 本文 §2.2 门 2；§3.3 C | 合并后按 §3.3 补跑并留证；未补跑前“第三方依赖”门不转 PASS |
| R-08 | **用户实测未做** | 任何“可用”结论缺少用户环境证据 | §4 全部为 `待实测 / NOT_RUN` | 用户实测 + 归档；未经实测不得声称可用 |
| R-09 | **公开时点待定（历史风险，已处置）** | 成文时记录为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01） | G18-07（历史）；T-L04 §7（历史） | 已公开；后续可见性变更由用户另行决定 |
| R-10 | **许可证白名单 / 拒绝族待用户最终确认** | 当前为工程门禁通过，不构成法律批准 | `docs/rust-rewrite/license-provenance.md`；T-L04 §2.1 | 非本轮签字项；仓库已于 2026-12-21 起公开，三道门转为持续门禁 |
| R-11 | **历史非官方 TS 包快照上游不可核验** | 源提交公开不可达、无 lockfile、传递依赖未逐项核验；不作为官方参照 | `docs/rust-rewrite/dsh-official-baseline.md` §3；`license-provenance.md` §2 | 仅按历史输入登记；不得据此排期或宣称官方背书 |
| R-12 | **真实旧数据夹具缺失（L2-受限）** | 真实迁移/等价结论缺失，仅合成夹具通过 | T-L04 §4.2；§4 U-4 | 用户提供脱敏真实数据后复跑；未跑前标 L2-受限 |
| R-13 | **PR #3 CI queued；T-I21 已推送但未开 PR、未合并** | 远端 CI 证据不完整；T-I21 尚无 PR 记录 | §1；§2.2 门 4；§3.4 | 合并顺序中逐阶段等 CI；T-I21 按 §3.4 单独 PR 并跑远端 CI |
| R-14 | **本轮不要求签字** | 历史 S5-01～S5-04 签字项未关闭（外置留档） | T-L04 §6；G18-13 | 本轮 N/A；未来用户决定发布/可见性时另行处理 |

---

## 6. 口径声明与边界

1. **本轮不判定发布、不要求签字**：本文不输出“发布通过 / 发布失败”结论，不要求用户签署 `USER-SIGNOFF.tsv`（该表按 G18-09 外置留档 【外部历史】）；历史 S5-01～S5-04 保持历史记录。
2. **历史口径：成文时为私有仓库，公开时点待定（留白）**；仓库已于 2026-12-21 起公开（D-2026-12-21-01），本条仅作历史记录。
3. **未经用户实测不得声称可用**：§4 未执行前，PR 合并、CI success、测试数达标只代表工程验证事实，不等同于真实宿主 / Windows / 真实数据可用。
4. **不改 T-L04 冻结窗口数字**：T-L04 冻结事实（`suites=74 / passed=519 / failed=0 / ignored=1`、run `50618365638`、`main` `6be4456`）保持原样；本文 §3 的合并后期望值属于合并后新取证目标，不回写 T-L04。
5. **证据指针优先**：状态为 PASS / 待合并的判据均给出仓库文件、PR、分支或 CI run 指针；外部历史材料一律标 `【外部历史】`，仓库内不新增外部证据目录、补丁、签字表或真实夹具。
6. **文档不构成法律意见或官方背书**：来源与许可登记只记录工程事实；本项目不隶属于 DeepSeek 及其 DeepSeek Harness 项目，不主张官方认可或背书。
7. **变更范围**：本分支仅新增 `docs/deliveries/T-L05/release-gate-prep.md`；不改代码、不改 `Cargo.toml` / `Cargo.lock` / `deny.toml`、不改 T-L04 或其他交付物、不合并 `main`、不强推。

---

## 7. 证据指针索引

| 指针 | 位置 | 用途 |
|---|---|---|
| `main` 基线 | commit `cc336336d8bcb0636edce60260898868243b2b6e` | 本次备料起点；8 成员 / 68 包；74/519/0/1；SPDX 187/187 |
| CI 取证 | GitHub Actions run `50618365638` | `main` `6be4456` 托管 CI success（T-L04 冻结记录） |
| PR #1 | https://github.com/tansuo12/DSH-aixue-memory/pull/1（`trae/agent-g18r-fix` @ `f6aca68`） | T-G18R 文档与配置修复 |
| PR #2 | https://github.com/tansuo12/DSH-aixue-memory/pull/2（`trae/agent-i19-plugin-adapter` @ `dae3649`） | T-I19 插件适配薄层 |
| PR #3 | https://github.com/tansuo12/DSH-aixue-memory/pull/3（`trae/agent-i20-ui-host` @ `883ec02`） | T-I20 UI 宿主接线 |
| T-I21 集成分支 | `trae/agent-i21-dual-form` @ `1f9fbcdbea8f838625d570dde1d74971497be60c`（已推送到 origin，未开 PR、未合并） | 三次合并后按 §3.4 单独 PR 引入 |
| 发布检查单 | `docs/deliveries/T-L04/release-checklist.md` | 冻结事实、门 L/C/U/D、历史签字项与外置口径 |
| T-G18R 修复报告 | `docs/deliveries/T-G18R/T-G18R-fix-report.md` | G18-01..15 处置、G18-09 外部化、裁定与术语修正 |
| 官方基线 | `docs/rust-rewrite/dsh-official-baseline.md` | 官方固定快照与历史非官方 TS 包快照边界 |
| 许可台账 | `docs/rust-rewrite/license-provenance.md`、`NOTICE`、`LICENSE`、`licenses/` | 来源、两时点、派生与不主张背书 |
| 工作区与依赖预算 | `docs/rust-rewrite/workspace-skeleton.md`、`scripts/check-deps.py` | 成员/包/边计数与三档预算口径 |
| 安全报告 | `SECURITY.md`、`docs/deliveries/T-L02/T-L02-security-report.md` | 明文落盘、无静态加密、风险自担与自保建议 |
| CI 门禁 | `.github/workflows/ci.yml`、`scripts/check-spdx-headers.py`、`scripts/check-unsafe.sh`、`scripts/check-license-policy.py`、`scripts/test-license-policy.sh` | 合并后复跑命令来源 |
| Windows 实测清单 | `docs/deliveries/T-B05/windows-build-test-checklist.md` | 用户实测步骤参考（需按当前链适配） |

---

**本轮结论重申（历史快照）**：本文是发布门口径备料，不是发布判定；**本轮不判定发布、不要求签字**；成文时为私有仓库、公开时点待定（仓库已于 2026-12-21 起公开，D-2026-12-21-01）；**未经用户实测不得声称可用**。下一步由用户按 §3.2 顺序合并 PR #1 → #2 → #3，再按 §3.4 引入 T-I21 独立 PR，并按 §3.3 / §4 复跑与实测。

[Context: 使用率约 35%；状态摘要：新增 `docs/deliveries/T-L05/release-gate-prep.md`（T-L05 发布门备料）；状态摘要：9 门清单/判据/证据指针、合并顺序与命令、风险未决、口径声明齐备；本轮不判定发布、不要求签字；压缩建议：保留 §1 事实、§2 门清单、§3.2/§3.3 与 §5 风险表。]
