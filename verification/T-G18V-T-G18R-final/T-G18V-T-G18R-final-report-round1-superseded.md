# T-G18V / T-G18R 独立复核报告（离线取证包终验）

- 任务：T-G18V / T-G18R 独立复核（替换上一轮 BLOCKED 结论）
- 验证角色：DSH-DAO测试
- 复核日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_c836eea971e4c7e3d665f9ac6377571f7fc2cdcd/T-G18V/`、`.../T-G18R/`
- 环境：离线 bundle 临时仓库 `/tmp/tg18r-verify`；独立 detached 工作树 `/tmp/tg18r-wt/{baseline,dfb1bb,4b1b,Fel7W2,g18r}`；Rust `1.100.1`（`rustc 20ddd0171` / `cargo 3acc79c0c`）；`cargo test --workspace --locked`；未推送、未合并、未修改任何被验分支或 `main`。

## 1. 结论

| 对象 | 提交 | 结论 | 核心依据 |
|---|---|---|---|
| `trae/agent-dfb1bbdcad79679a` | `78a681fd26d0fe7466f0423221c11c4ab0a8475c` | **PASS** | 仅新增 T-G18 报告（1 文件，+492 行）；本地测试 74/519/0/1；CI run `50620086689` 日志 commit/计数一致 |
| `trae/agent-4b1b6e0bee5dec50` | `06d6f1cfc4709bf1abf7ebd514a07e52880f08d6` | **PASS** | 仅改 2 篇文档；G18-01、G18-02 声称成立；本地测试 74/519/0/1；CI `50621197194` 一致 |
| `trae/agent-Fel7W2` | `a67e91cb243bb8479d962558d1c49cb83c79babf` | **PASS** | 仅改 11 个文档/`.gitignore`；G18-04/05/06/08/12 声称成立；本地测试 74/519/0/1；CI `50622078598` 一致 |
| 聚合分支 `trae/agent-g18r-fix` | `0a401db4dc22d63abdcf969bbafc157be5bdc582` | **FAIL** | 仅因 **G18-09“统一标【外部历史】”未完全成立**（大量裸 `evidence/`、`deliveries/` 及两条外部脚本引用未标）；其余验收项均 PASS |
| `main` 对照 | `6be44566bb9477b7ea39241e0722de756df6cfe6` | **PASS（对照）** | 本地测试 74/519/0/1；CI `50618365638` 一致 |

- T-G18R 的测试计数、文档/配置范围、未合并 `main`、G18-01/02/03/04/05/06/07/08/10/11/12/13/14/15 及术语修正均通过；**G18-09 仅“排除物不纳管”通过，“统一标【外部历史】”不通过**，故整体判 FAIL。
- 离线输入包完整：T-G18V `sha256sum -c` 30/30 OK，T-G18R 3/3 OK；两个 bundle `git bundle verify` 均通过且引用 SHA 与派单一致。

## 2. 逐分支 PASS/FAIL 表

| 分支/对象 | 改动文件清单 | 本地 `cargo test --workspace --locked` | CI run 原始日志 | G18 修复判定 |
|---|---|---|---|---|
| `baseline` `6be4456` | 基线 | **74 suites / 519 passed / 0 failed / 1 ignored**，exit 0 | `50618365638`：`6be4456`，74/519/0/1 | 对照 PASS |
| `dfb1bb` `78a681f` | `A governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` | **74 / 519 / 0 / 1**，exit 0 | `50620086689`：`78a681f`，74/519/0/1 | 报告落盘 PASS |
| `4b1b` `06d6f1c` | `M docs/rust-rewrite/ledger-format.md`、`M docs/rust-rewrite/workspace-skeleton.md` | **74 / 519 / 0 / 1**，exit 0 | `50621197194`：`06d6f1c`，74/519/0/1 | G18-01 PASS、G18-02 PASS |
| `Fel7W2` `a67e91c` | `.gitignore`、`README.md`、`SECURITY.md`、8 篇 `docs/rust-rewrite/*.md`（共 11 文件） | **74 / 519 / 0 / 1**，exit 0 | `50622078598`：`a67e91c`，74/519/0/1（`0_linux-x64.txt` 与 `6_cargo test.txt` 单源均同值，未重复计数） | G18-04/05/06/08/12 PASS |
| `T-G18R` `0a401db` | 63 文件：61 `.md` + `.gitignore` + `NOTICE`；0 非文档/配置文件 | **74 / 519 / 0 / 1**，exit 0 | 无 CI run（未推送） | 仅 G18-09 标记 FAIL，其余 PASS |

### 2.1 输入与 SHA 核验原始输出摘要

```text
+ (cd T-G18V && sha256sum -c SHA256SUMS.txt)
T-G18V sha256_ok=30 failed=0
+ (cd T-G18R && sha256sum -c SHA256SUMS.txt)
T-G18R sha256_ok=3 failed=0
+ git bundle verify (T-G18V)
The bundle contains these 4 refs:
6be44566bb9477b7ea39241e0722de756df6cfe6 refs/heads/main
78a681fd26d0fe7466f0423221c11c4ab0a8475c refs/remotes/origin/trae/agent-dfb1bbdcad79679a
06d6f1cfc4709bf1abf7ebd514a07e52880f08d6 refs/remotes/origin/trae/agent-4b1b6e0bee5dec50
a67e91cb243bb8479d962558d1c49cb83c79babf refs/remotes/origin/trae/agent-Fel7W2
+ git bundle verify (T-G18R)
6be44566bb9477b7ea39241e0722de756df6cfe6 refs/heads/main
0a401db4dc22d63abdcf969bbafc157be5bdc582 refs/heads/trae/agent-g18r-fix
```

完整输出：`evidence/00-input-and-bundle-verify.txt`。

### 2.2 本地独立 `cargo test` 与 CI 日志对照

本地直接输出摘要（完整日志见 `evidence/cargo-test-*.log`）：

```text
===== baseline  6be44566bb9477b7ea39241e0722de756df6cfe6  suites=74 passed=519 failed=0 ignored=1 EXIT=0
===== dfb1bb    78a681fd26d0fe7466f0423221c11c4ab0a8475c  suites=74 passed=519 failed=0 ignored=1 EXIT=0
===== 4b1b      06d6f1cfc4709bf1abf7ebd514a07e52880f08d6  suites=74 passed=519 failed=0 ignored=1 EXIT=0
===== Fel7W2    a67e91cb243bb8479d962558d1c49cb83c79babf  suites=74 passed=519 failed=0 ignored=1 EXIT=0
===== g18r      0a401db4dc22d63abdcf969bbafc157be5bdc582  suites=74 passed=519 failed=0 ignored=1 EXIT=0
```

4 个 CI run 原始日志独立解析（见 `evidence/01-ci-logs-summary.txt`）：

```text
run 50618365638: ref=refs/heads/main;                   git log -1=6be4456...; test result: suites=74 passed=519 failed=0 ignored=1
run 50620086689: ref=refs/heads/trae/agent-dfb1bb...;   git log -1=78a681f...; test result: suites=74 passed=519 failed=0 ignored=1
run 50621197194: ref=refs/heads/trae/agent-4b1b...;     git log -1=06d6f1c...; test result: suites=74 passed=519 failed=0 ignored=1
run 50622078598: ref=refs/heads/trae/agent-Fel7W2;      git log -1=a67e91c...; test result: suites=74 passed=519 failed=0 ignored=1
```

说明：CI 日志中 `test-license-policy.sh` 负向样例步骤出现 `licenses FAILED`，上下文为 `== optional feature negative proof: GPL-3.0-only ... ==` / `rejected copyleft samples (cargo-deny must fail)` / `RESULT=REJECT`，随后实际 `cargo deny` 步骤与其余步骤完成，属预期负向证明，不是失败。4 个 run 的“success”结论未通过 GitHub API 独立查询，采信离线 MANIFEST 与实际日志完整结束；测试计数、commit、ref 已独立核验。

## 3. T-G18V 逐分支与逐条判定

### 3.1 `dfb1bb` / `78a681f` — PASS

- 提交：父提交 `6be4456`，单提交；`git diff --name-status main..78a681f` 仅 `A governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`（492 行）。
- 行为改动：无 Rust/配置/脚本改动；本地测试与 CI 日志均 74/519/0/1。
- T-G18 报告 blob 为 `a926b1fa270e94c2392addc235000860feb1a2ac`，与 T-G18R 中 cherry-pick `3c2e700` 及 `0a401db` 中的该文件 blob 完全一致。
- 无修复声称需在此分支核验；仅报告落盘。**判定 PASS。**

### 3.2 `4b1b` / `06d6f1c` — PASS

改动仅 `docs/rust-rewrite/workspace-skeleton.md` 与 `docs/rust-rewrite/ledger-format.md`，无行为改动。

| 条目 | 判定 | 独立证据摘要 |
|---|---|---|
| G18-01 `workspace-skeleton.md` 5 成员/36 包旧链 | **PASS** | 旧模式 `5 个成员|5 个 crate|workspace_members=5|36 包|gathered_crates=26|scanned_files=68|...` 0 命中；文档现写 8 成员、68 包=8+60、13 条内部边、`gathered_crates=43`、SPDX 187/187；实际 `check-deps.py`：`workspace_members=8`、`workspace_internal_runtime_edges=13`、`tier1=16/tier2=60/tier3=16`、`RESULT=PASS`；`check-unsafe.sh` 8/8、token 0；`check-spdx-headers.py` 187/187 |
| G18-02 `ledger-format.md` §7 仅 31 包 | **PASS** | §7 标题改为 `60 包全量明细表（tier2 lockfile 外部包，基线快照；机器权威为 Cargo.lock + CI 输出）`；表数据行 60、唯一包名 60；与 `Cargo.lock` 的 60 个外部包集合逐一比对：`missing=[] extra=[]`：版本无差异；`workspace_members=8`；不再声称“31 包唯一权威明细” |

完整输出：`evidence/03-g18v-fix-audit.txt`、`evidence/cargo-test-4b1b.log`。

### 3.3 `Fel7W2` / `a67e91c` — PASS

改动仅 `.gitignore`、`README.md`、`SECURITY.md` 与 8 篇 `docs/rust-rewrite/*.md`；无 Rust 行为改动；本地测试 74/519/0/1。

| 条目 | 判定 | 独立证据摘要 |
|---|---|---|
| G18-04 §6.6 状态“待登记/待裁定” | **PASS** | `config-extensions.md` §4.1 改为“新增稳定码清单（23 个…已登记于 T-C01 §6.6.2）”；`ledger-lifecycle.md` 4 个生命周期码状态改“已登记 T-C01 §6.6.1”；`migration.md` 15 个迁移码改“已登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.3”；独立统计 `contract-baseline.md` §6.6.1/2/3 数据行 = 5/23/15，标题与内容匹配 |
| G18-05 旧链/T-L03 v3 残留 | **PASS（按分工）** | `memory-core.md`/`substrate-p2-forgetting.md` 均标注“T-L03 v3 已作废、当前 v4 `8ea044d5…`”，并标明阶段交付快照 + 当前 8 成员链入口；`migration.md`/`sidecar-ipc.md`/`tools-registry.md`/`vectors-embedding.md` 均补“本行是应用基线（止于…），当前发布链见 license-provenance”；`workspace-skeleton.md:378` 旧 6 成员链属 T-G18 报告中划归 G18-01 的范围，由 `06d6f1c` 修复并在 T-G18R 中已验证为 8 成员基线 |
| G18-06 README 缺 `dao-migrate`/文档 | **PASS** | README 现列 8 成员、`dao-migrate`（目录树与职责表）、13 条内部依赖边；文档说明为 14 篇，`docs/rust-rewrite` 实际 14 篇全部在 README 出现（`missing_from_README=[]`） |
| G18-08 `.gitignore` 覆盖不足 | **PASS** | 新增 `node_modules/`、`.env`、`.env.*`、`*.patch`、`evidence/`、`*.o/a/so/dll/dylib/exe/pdb/rlib/rmeta`、`.DS_Store`；在禁用全局 excludes 下 `git check-ignore` 逐项命中（16/16，含 `target/x`） |
| G18-12 SECURITY 状态句/迁移路径 | **PASS** | `SECURITY.md:9` 当前状态句已更新为已实现范围（含迁移/向量/工具/MCP/sidecar/standalone 与未验收项）；`deliveries/T-I13/migration.md` 旧引用 0 处，已改为 `docs/rust-rewrite/migration.md`；SECURITY 内 `path:line`/链接行范围检查 118 次引用、87 唯一、`bad=0` |

完整输出：`evidence/03-g18v-fix-audit.txt`、`evidence/cargo-test-Fel7W2.log`。

## 4. T-G18R（`0a401db`）独立验证

### 4.1 分支形态、范围与测试

```text
main=6be44566bb9477b7ea39241e0722de756df6cfe6
g18r=0a401db4dc22d63abdcf969bbafc157be5bdc582
commits main..g18r = 9（全部单父、无 merge commit）
changed_files=63（61 *.md + .gitignore + NOTICE；non_doc_config=0）
main_is_ancestor_of_branch=0（基于 main；分支未合并进 main）
cherry-pick 等价：
  78a681f report blob == 3c2e700 blob（a926b1fa…）
  06d6f1c vs 317282e（ledger-format/workspace-skeleton diff=0 字节）
  a67e91c vs 6ce1167（11 个修复文件 diff=0 字节）
本地 cargo test：74 suites / 519 passed / 0 failed / 1 ignored，exit 0
```

`0a401db` 的 9 个提交：`3c2e700 → 317282e → 6ce1167 → 2c6b832 → a815059 → c4f1719 → 0b93d78 → 96cf09e → 0a401db`；`git diff --check` exit 0；`main` 仍为 `6be4456`。**范围/未合并/测试项 PASS。**

### 4.2 逐条核对

| 验收项 | 判定 | 证据摘要 |
|---|---|---|
| G18-09：排除物不纳管（仓库只放源码与文档） | **PASS** | `git ls-files` 精确检查 `^deliveries/`、`^evidence/`、`^fixtures/rust-rewrite-real/`、`^USER-SIGNOFF.tsv$`、`^scripts/release-check.sh$`、`^scripts/check-doc-consistency.sh$`、`*.patch` 无命中；文件系统对应路径均 ABSENT；`docs/deliveries/` 是文档归档（允许），非根 `deliveries/` 补丁 |
| G18-09：历史证据/排除物引用“统一标【外部历史】” | **FAIL** | 行级/围栏级独立扫描：`evidence/` 全仓 338 行引用中 41 行未标、`deliveries/` 28 行未标（均排除 T-G18 历史快照）；`T-L04/scripts/release-check.sh` 与 `T-L04/scripts/check-doc-consistency.sh` 各 1 行未标。例：`docs/rust-rewrite/memory-core.md:204`、`standalone.md:252`、`ledger-format.md:560`、`cold-index.md:154`、`workspace-skeleton.md:496,528`、`verification/T-VL01R-license-release-reverify.md:55,58`。详见 §5 DEF-T-G18R-01 |
| G18-07：只写“当前为私有仓库”、公开时点留白 | **PASS** | `license-provenance.md:10`、T-L04 `:1,6,14,16,33,430,432`、T-L05 `:729` 均为“当前为私有仓库/当前私有；公开时点待定（留白）”；旧禁用措辞（`不得公开|公开前|公开后|先私有|后公开|私有→公开`）仅命中 T-G18 历史快照原文 2 行；`S5-03` 为待定；README 的“公开”均指官方仓库 `deepseek-ai/deepseek-harness` 合法语境 |
| G18-13：T-L04 重开冻结窗口；74/519/0/1（run `50618365638`，main `6be4456`）；本轮不判定发布、不要求签字 | **PASS（含残余）** | T-L04 顶部已有“2026-12-20 裁定刷新（T-G18R；重开冻结窗口）”；`main 6be4456`、run `50618365638`、`suites=74/passed=519/failed=0/ignored=1`、528 静态推导口径明确；结论“本轮不判定发布”、`S5-01/02/04 本轮不要求签字`、`S5-03 待定`；T-L04 内 518/527 旧计数 0 命中。残余见 §6 RES-01（SECURITY 旧哈希/7 成员行未刷新） |
| 9 个 TS 包统一表述“历史非官方 TS 包快照” | **PASS（有历史例外）** | 新增 `docs/rust-rewrite/dsh-official-baseline.md` 明确 9 包清单/定性/映射；README（15 篇文档，实际 `docs/rust-rewrite` 15 篇全部列出）、NOTICE、文档正文均用新术语；`docs/rust-rewrite` 中无旧术语行文（仅 baseline 文档 3 行术语规则/映射表上下文）；旧词残留仅位于 T-L05（顶部历史口径横幅）、T-L04（§5.1 历史规则说明，2~4 行）、T-G18 快照原文、T-G18R 报告历史对照章节，均标注历史口径 |
| G18-03：518→519、527→528 与事实刷新 | **PASS** | T-L04 中 518/527 为 0；`standalone.md`、`T-V18-standalone-verify.md` 已 519/528（T-V18 顶部有 T-G18R 校正说明）；全仓旧 `518 passed|527 passed|518/527` 仅保留在 T-G18 快照/T-G18R 报告历史说明/T-V18 校正说明；默认 519 已本地+CI 复核，528 仅静态推导未实跑（见 §7） |
| G18-10：路径引用修正/【外部历史】标记 | **PASS（附小差异）** | 独立路径扫描：排除 T-G18 快照，未标记缺失路径仅 3 处 `docs/user/guide/mcp-memory.md`（官方上游文档路径，非本仓库资产），其余实缺路径均已标记；相对 Markdown 链接 125 条 `broken=0`；T-C01 §6.6/§7 等已更正路径存在。报告自检称“60 个 Markdown”，实测 tracked md=61；扫描总数与报告小有口径差异（见 RES-02） |
| G18-11：本地沙箱路径/旧共享 ID 清零 | **PASS** | `grep -RInP '(?<![A-Za-z0-9_-])/(?:trae/shared|workspace)/|agv2_35be5[0-9a-f]{4}'` 仅命中 T-G18 历史快照 4 行；其余 0 命中（产品字段 `local/workspace/host` 不误报） |
| G18-14：登记口径/T-L05 过期自述 | **PASS** | 新登记 ID 仅出现在 T-G18R 报告（登记记录）与 T-G18 快照（扫描字符串），README/NOTICE 0；T-L05 R4.1 已改为“历史快照；`:245` 已漂移”并注明当前旧名有效残留 0；旧仓库名字面仅 T-L04 4 行规则/作废语境 + T-G18 快照 3 行；旧登记 ID/旧提交哈希仅 T-G18 快照扫描例 |
| G18-15：术语统一 | **PASS** | 独立计数：`参照本体` 4 文件/59 行/109 次（T-L05 40/78、T-G18R 报告 15/27、T-L04 2/2、T-G18 快照 2/2），与报告 after 数字一致；`参照包` 仅同 4 文件 57 行；`交接包` 仅 T-L05/T-L04/T-G18 快照；`docs/rust-rewrite` 无旧异名行文；README/NOTICE/新文档使用新术语 |
| G18-01/02/04/05/06/08/12（cherry-pick 覆盖） | **PASS** | 逐文件 diff 字节 0：`317282e` 与 `06d6f1c` 两文档一致、`6ce1167` 与 `a67e91c` 11 文件一致、`3c2e700` 与 `78a681f` 报告 blob 一致；对应条目已在 4.1/3.2/3.3 复核 |

### 4.3 T-G18R 总判定

**FAIL**：仅因 G18-09 的“统一标【外部历史】”在仓库内未完全落实；这不是代码/测试失败，测试与文档/配置范围均通过。修复该标记缺口后，可只读复扫确认并重新出具 PASS。

## 5. 缺陷记录（阻塞 T-G18R PASS）

### DEF-T-G18R-01：历史证据/排除物引用未统一标【外部历史】

- 严重度：中（阻塞 T-G18R 验收项 G18-09；不影响编译、测试与运行行为）
- 现象：按 T-G18R 报告同一行/围栏标记规则独立扫描全部 `.md` + `NOTICE`：
  - `evidence/`：338 行命中，其中 T-G18 快照 13 行未标（已声明例外），其余 **41 行未标**（分类：`docs/rust-rewrite` 9、`verification` 8、`docs/deliveries` 14、`governance` 7、T-G18R 报告自检说明 3）；去除 T-G18R 报告自检说明后仍有 38 行。
  - `deliveries/`：28 行未标（`docs/rust-rewrite` 8、`verification` 2、`docs/deliveries` 14、README 目录树 1（`docs/deliveries` 说明误命中）、T-G18R 报告自检说明 3）；去除误命中/自检说明后仍有 24 行。
  - 两条外部脚本引用未标：`verification/T-VL01R-license-release-reverify.md:55`（`T-L04/scripts/release-check.sh`）、`:58`（`T-L04/scripts/check-doc-consistency.sh`）。
- 代表性现行文档（均指向未纳管的 `evidence/` 或 `deliveries/`，行内无【外部历史】）：
  - `docs/rust-rewrite/memory-core.md:204`：`门禁（证据文件见 evidence/）：`
  - `docs/rust-rewrite/standalone.md:252`：`原始日志见 evidence/。`
  - `docs/rust-rewrite/ledger-format.md:560`：`- evidence/（19 个 T-I11 阶段历史证据文件）...`
  - `docs/rust-rewrite/cold-index.md:154`：`实际输出保存在交付目录 evidence/...`
  - `docs/rust-rewrite/migration.md:142`：`原始 JSON 见交付 evidence/`
  - `docs/rust-rewrite/vectors-embedding.md:168`：`门禁（证据见 evidence/）：`
  - `docs/rust-rewrite/tools-registry.md:156`：`见交付 evidence/...`
  - `docs/rust-rewrite/workspace-skeleton.md:496,528`：历史补丁/日志在各自 `deliveries/`
  - `docs/deliveries/T-L04/release-checklist.md:109`：表头“补丁文件（`deliveries/` 下相对路径）”（该节前一行有【外部历史】，但表头及多行表体未标）
- 根因：T-G18R 报告 §5.1 的扫描候选正则要求前缀后至少跟一个路径字符（`evidence/` 裸目录名、`deliveries/` 裸目录名、`T-L04/scripts/...` 前缀形式不在其统计内），因此其 `unmarked_missing=0` 只覆盖“带后续路径的文件型引用”，未覆盖用户裁定中的裸目录/脚本引用，不能证明“统一标【外部历史】”。
- 复现步骤：
  1. 在 `/tmp/tg18r-wt/g18r`（`0a401db`）执行 `grep -RInE --include='*.md' '(?<![A-Za-z0-9_./-])(evidence|deliveries)/' docs/rust-rewrite verification`；
  2. 逐行检查是否含 `【外部历史】` 或位于标注过的围栏块；上述行均不满足；
  3. 完整扫描与输出见 `evidence/07-unmarked-external-history.txt`、`evidence/04-g18r-path-scan-raw.txt`。
- 修复建议：补齐裸 `evidence/`、`deliveries/` 引用及 `T-L04/scripts/*.sh` 行的【外部历史】标记；若保留注释块级标记，需扩展可机检规则并重跑；T-G18 历史快照 44 处未标建议在重扫报告中继续作为已声明例外或由用户裁定。

## 6. 其他残余/观察项（不单独改变对应验收判定）

- **RES-01（中，建议修）**：T-G18R 的 `T-L04` 仍保留旧 `SECURITY.md` v5 哈希/大小 `0d22f0b1…` / `48851B`（`:17,125,187,468,491`）及“7 个 crate 根、未覆盖 dao-migrate”（`:194,466`）旧表述；`0a401db` 实际 `SECURITY.md` 为 `sha256=da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / `53618` 字节、已含 8 成员内容。T-L04 的 74/519/0/1 与“本轮不判定发布”已满足 G18-13 指定事实，但“当前取件快照”仍非全量刷新，建议合并前/随 T-G18G 更新。
- **RES-02（低，报告自检数字漂移）**：T-G18R 报告 §5.1 写“最终含 60 个 Markdown（含本报告）”，`0a401db` 实际 tracked `.md` = 61（main 58 + 新增 3）；独立路径扫描计数 2147 次出现/406 唯一（报告为 2112/405），缺失 856/317（报告 854/317），标记 809（报告 810）。方向与“剔除 T-G18 快照后无未标的实缺路径”结论一致，但自检数字需以实际 61 文件口径更正。
- **RES-03（已声明历史例外）**：T-L05、T-L04 §5.1、T-G18 快照、T-G18R 报告 §6.2/§9.3 仍含旧术语（有历史口径说明/原样例外）；`docs/rust-rewrite/dsh-official-baseline.md:80,84,105` 含“9 包整体/9 包清单”用于术语表/关联文档上下文；按报告口径不构成本轮术语失败，若要求全仓零旧词字面需用户另行裁定。
- **历史例外记录**：T-G18 历史快照 `governance/T-G18/...` 完整保留 44 处未标缺失路径与本地绝对路径示例，与 `3c2e700`/`78a681f` blob 完全一致（`a926b1fa…`），未改原文；若用户要求快照也必须标记，需单独裁定。

## 7. 未覆盖项与局限

1. **CI conclusion 元数据**：离线包只有 Actions 原始日志/MANIFEST，未调用 GitHub API 核验 run conclusion 字段；已独立核验 4 个 run 的 ref、`git log -1` commit、全部 test result 计数与日志完整结束。日志中负向许可证步骤的 `licenses FAILED` 已确认属预期负向证明。
2. **all-features 528**：验收要求的默认特性 `cargo test --workspace --locked` 已在 5 个检出点独立执行并得 74/519/0/1；`528 passed` 为报告/文档的静态推导口径（CI run `50618365638` 未跑 all-features），本轮未独立执行 `--all-features` 实跑。
3. **cargo-deny / cargo-audit / 许可证负向证明 / verify.sh**：未在本地重新安装对应工具全量复跑；本任务验收要求的 `cargo test` 与 CI 日志计数已独立核验；CI 日志包含这些步骤的原始输出。
4. **T-G18 报告自身治理结论**：仅核验其落盘、blob 一致性及被修复条目的对照，不对报告内全部 15 条发现重新做一遍全量治理审计；治理复核属 T-G18G 范围。
5. **T-G18R 报告编辑性指标**：报告自检的 Markdown 数/路径计数与独立扫描存在小差异（见 RES-02），不影响“G18-10 实缺路径标记/链接 0 断链”的实质结论。

## 8. 关键命令与证据索引

原始/汇总证据均在 `verification/T-G18V-T-G18R-final/evidence/`：

| 文件 | 内容 |
|---|---|
| `00-input-and-bundle-verify.txt` | 两包 `sha256sum -c`、`git bundle verify`、bundle refs/heads、临时仓库 worktree SHA |
| `01-ci-logs-summary.txt` | 4 个 CI run 的 ref、commit、test result 计数、Fel7W2 去重源说明 |
| `02-branch-commits-and-files.txt` | 4 个目标的 commit 元数据、diff stat/name-status、T-G18R 范围/祖先/cherry-pick 等价 |
| `03-g18v-fix-audit.txt` | G18-01/02/04/05/06/08/12 独立核对命令与原始输出 |
| `04-g18r-path-scan-raw.txt` | T-G18R 路径引用/标记扫描原始结果（all/missing/marked/unmarked） |
| `05-g18r-doc-audit.txt` | G18-09/07/13/术语/G18-03/10/11/14 与范围核对原始输出 |
| `06-t-g18r-scope-summary.txt` | 修正后的 T-G18R 文件数（63 改动、61 md、0 非文档配置） |
| `07-unmarked-external-history.txt` | 外部历史引用未标记明细分类与本轮示例 |
| `08-local-cargo-test-summary.txt` | 5 个检出点测试计数、rustc 版本、退出码、前后工作区状态 |
| `cargo-test-{baseline,dfb1bb,4b1b,Fel7W2,g18r}.log` | 本地 `cargo test --workspace --locked` 完整原始日志 |
| `sha256-T-G18V.txt` / `sha256-T-G18R.txt` | 两包全量 `sha256sum -c` 原始结果 |

复跑摘要命令（在 `/tmp/tg18r-wt/g18r` 或对应 worktree 执行）：

```bash
# 输入校验
(cd /trae/shared/agv2_c836eea971e4c7e3d665f9ac6377571f7fc2cdcd/T-G18V && sha256sum -c SHA256SUMS.txt)
(cd /trae/shared/agv2_c836eea971e4c7e3d665f9ac6377571f7fc2cdcd/T-G18R && sha256sum -c SHA256SUMS.txt)

# 离线获取 + 独立工作树
git init -q /tmp/tg18r-verify && cd /tmp/tg18r-verify
git fetch --no-tags <T-G18V-bundle> '+refs/heads/main:refs/heads/main' '+refs/remotes/origin/*:refs/remotes/tg18v/*'
git fetch --no-tags <T-G18R-bundle> '+refs/heads/trae/agent-g18r-fix:refs/remotes/tg18r/agent-g18r-fix'
git worktree add --detach /tmp/tg18r-wt/g18r tg18r/agent-g18r-fix

# 每检出点测试（本报告 5 次独立执行）
cargo test --workspace --locked

# T-G18R 范围/合并检查
git rev-parse main tg18r/agent-g18r-fix
git rev-list --merges main..tg18r/agent-g18r-fix | wc -l
git diff --name-only main..tg18r/agent-g18r-fix | grep -vE '(^|/).*\.md$|^\.gitignore$|^NOTICE$'

# G18-09 标记缺口复现
grep -RInE --include='*.md' '(?<![A-Za-z0-9_./-])(evidence|deliveries)/' docs/rust-rewrite verification
```

## 9. 交付与合规声明

- 唯一主交付物：本报告 `verification/T-G18V-T-G18R-final/T-G18V-T-G18R-final-report.md` 与 `evidence/` 原始归档。
- 未推送、未合并、未改动被验分支；离线临时仓库与工作树位于 `/tmp`，工作区既有文件未修改。
- 所有判定均基于本环境独立执行命令与原始日志；未引用实现者“已通过”自述。
