# T-G18V / T-G18R 独立复核报告（第 2 轮全量重验·最终版）

- 任务：T-G18R 按 DEF-T-G18R-01 修复并重新导出后的全量重验
- 验证角色：DSH-DAO测试
- 复核日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_c836eea971e4c7e3d665f9ac6377571f7fc2cdcd/T-G18R/`
  - bundle 新 tip：`cc336336d8bcb0636edce60260898868243b2b6e`（`refs/heads/trae/agent-g18r-fix`）
  - 基线：`main` `6be44566bb9477b7ea39241e0722de756df6cfe6`
- 版本关系：本报告取代第 1 轮 FAIL 报告；第 1 轮报告留档于 `T-G18V-T-G18R-final-report-round1-superseded.md`，第 1 轮证据保留在 `evidence/`，第 2 轮证据在 `round2/evidence/`。
- 环境：全新临时仓库 `/tmp/tg18r-r2-verify`（从新 bundle 离线 fetch），独立 detached 工作树 `/tmp/tg18r-r2-wt/{g18r,main}`；Rust `1.100.1`（`rustc 20ddd0171` / `cargo 3acc79c0c`）；`cargo test --workspace --locked`；未推送、未合并、未修改被验分支或 `main`。

## 1. 最终结论

| 对象 | 提交 | 最终结论 | 核心依据 |
|---|---|---|---|
| `trae/agent-dfb1bbdcad79679a` | `78a681fd26d0fe7466f0423221c11c4ab0a8475c` | **PASS** | 第 1 轮结论保留；T-G18V bundle SHA 未变；内容已在 T-G18R 全量回归中复核一致 |
| `trae/agent-4b1b6e0bee5dec50` | `06d6f1cfc4709bf1abf7ebd514a07e52880f08d6` | **PASS** | 第 1 轮结论保留；T-G18R 中含完全一致的 G18-01/02 内容，回归复核通过 |
| `trae/agent-Fel7W2` | `a67e91cb243bb8479d962558d1c49cb83c79babf` | **PASS** | 第 1 轮结论保留；T-G18R 中含完全一致的 G18-04/05/06/08/12 内容，回归复核通过 |
| 聚合分支 `trae/agent-g18r-fix`（新 tip） | `cc336336d8bcb0636edce60260898868243b2b6e` | **PASS** | DEF-T-G18R-01 关闭；RES-01、RES-02 关闭；测试 74/519/0/1；全量文档/配置范围、未合并 main、逐条复核均通过 |
| `main` 对照 | `6be44566bb9477b7ea39241e0722de756df6cfe6` | **PASS（对照）** | 基线对象未改；T-G18R 以 `6be4456` 为父链 |

**T-G18R 最终判定：PASS（允许进入后续治理复核/交付流程；合并仍由用户执行）。**

## 2. 输入校验与干净检出

```text
$ (cd .../T-G18R && sha256sum -c SHA256SUMS.txt)
MANIFEST.txt: OK
T-G18R-fix-branch.bundle: OK
T-G18R-fix-report.md: OK
sha_rc=0 ok=3 failed=0

$ git bundle verify T-G18R-fix-branch.bundle
The bundle contains these 2 refs:
6be44566bb9477b7ea39241e0722de756df6cfe6 refs/heads/main
cc336336d8bcb0636edce60260898868243b2b6e refs/heads/trae/agent-g18r-fix
The bundle records a complete history.

$ git -C /tmp/tg18r-r2-wt/g18r rev-parse HEAD
cc336336d8bcb0636edce60260898868243b2b6e
$ git -C /tmp/tg18r-r2-wt/main rev-parse HEAD
6be44566bb9477b7ea39241e0722de756df6cfe6
```

- T-G18R 共享报告副本与分支内 `docs/deliveries/T-G18R/T-G18R-fix-report.md` SHA-256 均为 `8802bb421fcabcdc367df1be1e73f8230df6f58c07f29abab87e366412fa7707`。
- T-G18V bundle SHA-256 仍为 `2a1ce99f8ecd88b7dbd9b31406b8e35404250a33a6d654921466de318d501ccc`，与第 1 轮一致。
- 完整输入证据：`round2/evidence/00-input-verify.txt`。

## 3. 本地独立测试与回归

在全新工作树 `/tmp/tg18r-r2-wt/g18r`（`cc33633`）直接运行：

```text
+ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
+ cargo test --workspace --locked
...
suites=74 passed=519 failed=0 ignored=1 measured=0 filtered=0
EXIT=0
after_status: ## HEAD (no branch)   # 工作树干净
```

- 测试结果与期望 **74 suites / 519 passed / 0 failed / 1 ignored** 完全一致。
- 完整日志：`round2/evidence/cargo-test-cc33633.log`；解析摘要：`round2/evidence/local-test-summary.txt`。
- 回归检查：`check-deps.py`（8 成员 / 13 内部边 / tier1=16 / tier2=60 / tier3=16 / `RESULT=PASS`）、`check-unsafe.sh`（8/8、token 0、`RESULT=PASS`）、`check-spdx-headers.py`（187/187、`RESULT=PASS`）通过。
- 上一轮 T-G18V 两个修复分支的精确 cherry-pick 内容仍为 T-G18R 祖先（`3c2e700`/`317282e`/`6ce1167`）；第 1 轮 PASS 的 G18-01/02/04/05/06/08/12 内容在本轮全树复核中仍成立（详见 §4.3）。

## 4. 全量逐条复核（`cc33633`）

### 4.1 范围、提交形态与未合并 main

```text
main=6be44566bb9477b7ea39241e0722de756df6cfe6
tip=cc336336d8bcb0636edce60260898868243b2b6e
commits main..tip = 10（全部单父、线性）
merge_commits=0
main_ancestor_exit=0（tip 基于 main）
tip_in_main_exit=1（tip 未合并进 main）
changed_files=63（61 *.md + .gitignore + NOTICE；3 A / 60 M）
non_doc_config=0
tip_non_md_changes=0（cc33633 仅改 37 个 *.md）
diff_check_exit=0
```

- 修复提交 `cc33633` 仅修改 37 个 Markdown 文件；逐文件比对确认（除报告与 T-L04 预期更新外）内容变化仅为补齐【外部历史】标记，无正文语义改写、无 Rust/脚本/配置/测试改动。
- 分支未合并 `main`，`main` 仍为 `6be4456`。**范围/形态项 PASS。**
- 证据：`round2/evidence/branch-scope.txt`、`round2/evidence/g18-full-audit.txt`、`round2/evidence/regression-prior-pass.txt`。

### 4.2 G18-09：排除物不纳管与【外部历史】标记（DEF-T-G18R-01 关闭）

**（1）排除物不纳管：PASS**

```text
git ls-files 精确检查：^deliveries/、^evidence/、^fixtures/rust-rewrite-real/、
^USER-SIGNOFF.tsv$、^scripts/release-check.sh$、^scripts/check-doc-consistency.sh$、*.patch
→ (none tracked)

文件系统存在性：
ABSENT scripts/release-check.sh
ABSENT scripts/check-doc-consistency.sh
ABSENT evidence
ABSENT deliveries
ABSENT USER-SIGNOFF.tsv
ABSENT fixtures/rust-rewrite-real
```

**（2）同口径裸目录/脚本行级重扫：PASS**

范围：全部 tracked `*.md`（61 个）+ `NOTICE`；行内含 `【外部历史】` 或位于“开围栏行/上一非空行含【外部历史】”的围栏块内视为已标。

| 扫描类别 | 总命中行 | 已标行 | 排除 T-G18 快照后未标 | T-G18 快照未标（例外） |
|---|---:|---:|---:|---:|
| `evidence/` | 349 | 336 | **0** | **13** |
| `deliveries/` | 301 | 289 | **0** | **12** |
| `T-L04/scripts/(release-check\|check-doc-consistency)\.sh` | 18 | 16 | **0** | **2** |

补充精确检查（同规则，排除 T-G18 快照后均 **0 未标**）：

```text
scripts/release-check.sh:       total=23 marked=18 unmarked_TG18=5 unmarked_other=0
scripts/check-doc-consistency.sh: total=18 marked=14 unmarked_TG18=4 unmarked_other=0
USER-SIGNOFF.tsv:               total=23 marked=21 unmarked_TG18=2 unmarked_other=0
fixtures/rust-rewrite-real:     total=19 marked=15 unmarked_TG18=4 unmarked_other=0
```

文件型路径扫描同口径复核：

```text
tracked_md=61
all_occ=2151 distinct=406
missing_occ=856 missing_distinct=317 marked=812 unmarked=44
unmarked_by_file = {'governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md': 44}
```

→ 全部 44 处未标缺失路径均在 T-G18 历史快照内；排除快照后 **unmarked_missing = 0**。**DEF-T-G18R-01 关闭，PASS。**

**（3）T-G18 快照原文未改与例外计数：PASS**

```text
snapshot blob = a926b1fa270e94c2392addc235000860feb1a2ac（与第 1 轮/78a681f 相同）
diff 0a401db..cc33633 -- governance/T-G18/... = 0 字节
裸目录/脚本例外计数：evidence/ 13 行、deliveries/ 12 行、T-L04/scripts 2 行
（T-G18 快照命中行为 line 221 与 line 224；line 221 同时含两类路径）
```

与实现方自述 **13/12/2** 完全一致。证据：`round2/evidence/bare-dir-script-scan.txt`、`file-path-scan.txt`、`branch-scope.txt`。

### 4.3 逐条复核表

| 条目 | 判定 | 独立证据摘要 |
|---|---|---|
| G18-01 workspace-skeleton 旧 5 成员/36 包链 | **PASS（回归仍成立）** | 旧模式 0 命中；8 成员/68 包=8+60/gathered=43/187 SPDX 一致；`check-deps.py` 8 成员、13 边、tier1=16/tier2=60/tier3=16 PASS |
| G18-02 ledger-format §7 仅 31 包 | **PASS（回归仍成立）** | §7 60 包明细表 60 行/60 唯一包名，与 `Cargo.lock` 60 个外部包集合完全相等（`equals_lock_external=True`） |
| G18-03 518/527→519/528、CI 事实 | **PASS** | T-L04/`standalone.md`/T-V18 均 519/528 口径；全仓旧 `518 passed|527 passed|518/527` 除历史说明外 0 命中；T-V18 顶部保留 T-G18R 校正；本地测试 74/519/0/1；CI run `50618365638`（main `6be4456`）第 1 轮已核验 |
| G18-04 §6.6 已登记状态 | **PASS（回归仍成立）** | config-extensions 23 码已登记 §6.6.2；ledger-lifecycle 4 码已登记 §6.6.1；migration 15 码已登记 §6.6.3；`contract-baseline.md` §6.6.1/2/3 数据行 5/23/15 |
| G18-05 链序/旧哈希 | **PASS（回归仍成立）** | `memory-core`/`substrate-p2-forgetting` 等阶段文档保留 v3 行但明确“v3 已作废、当前 v4 `8ea044d5…`、阶段快照、当前 8 成员发布链入口”；全树 `docs/rust-rewrite` 无 29a55f72 旧链残留 |
| G18-06 README 缺 dao-migrate/文档 | **PASS（回归仍成立）** | README 列 8 成员、`dao-migrate`、13 条内部依赖边、“共 15 篇”；实际 `docs/rust-rewrite` 15 篇全部列出（`missing_from_README=[]`） |
| G18-07 可见性口径 | **PASS** | `license-provenance.md`、T-L04、T-L05、README/SECURITY 均“当前为私有仓库；公开时点待定（留白）”；旧禁用措辞仅 T-G18 历史快照原文 2 行；T-L04 `S5-03` 待定、本轮不要求签字 |
| G18-08 `.gitignore` 覆盖 | **PASS（回归仍成立）** | 禁用全局 excludes 后 16 项测试路径逐项命中 `.gitignore`（`node_modules/`、`.env*`、`*.patch`、`evidence/`、`*.o/a/so/dll/dylib/exe/pdb/rlib/rmeta`、`target/`、`.DS_Store`） |
| G18-09 排除物不纳管 + 统一标记 | **PASS** | 见 §4.2：无排除物入库；排除 T-G18 快照后 bare/script unmarked 均为 0，文件型 unmarked_missing=0；例外 13/12/2 与快照未改已确认 |
| G18-10 路径引用/【外部历史】 | **PASS** | 文件型路径扫描 856 missing/317 distinct 中 812 marked、44 全在 T-G18 快照；真实相对 Markdown 链接 125 条、`broken=0`；已修正路径存在（如 `docs/deliveries/T-C01/contract-baseline.md`） |
| G18-11 本地沙箱路径/旧共享 ID | **PASS** | 正则 `/trae/shared/|/workspace/|agv2_35be5…` 仅命中 T-G18 快照 4 行；其余全仓 0 |
| G18-12 SECURITY 状态/迁移路径/行号 | **PASS（回归仍成立）** | `SECURITY.md:9` 已更新；旧 `deliveries/T-I13/migration.md` 0 命中；`path:line`/链接区间检查 118 引用（87 唯一）`bad=0` |
| G18-13 T-L04 冻结窗口/事实/不判定发布 | **PASS** | 顶部“重开冻结窗口”；main `6be4456`、run `50618365638`、suites=74/passed=519/failed=0/ignored=1、528 静态推导；结论“本轮不判定发布”、不要求签字；T-L04 内 518/527 旧计数 0 命中 |
| G18-14 登记口径/T-L05 自述 | **PASS** | 新登记 ID 仅 T-G18R 报告 + T-G18 快照扫描字符串，README/NOTICE 0；旧仓库名仅 T-L04 规则/作废语境 4 行 + T-G18 快照 3 行；T-L05 R4.1 已改为历史快照并说明 `:245` 漂移 |
| G18-15 术语与 9 包表述 | **PASS** | 新增 `docs/rust-rewrite/dsh-official-baseline.md`，README（15 篇）/NOTICE 使用“历史非官方 TS 包快照”；旧词仅 T-L05（顶部历史横幅）、T-L04（§5.1 历史规则）、T-G18 快照、T-G18R 报告（§6.2/§9.3 历史口径）及新文档术语表上下文，均非现行行文 |
| G18-01/02/04/05/06/08/12 cherry-pick 与回归 | **PASS** | 317282e 对应 06d6f1c、6ce1167 对应 a67e91c 的修复文件在第 1 轮已逐文件 diff=0；本轮新树旧模式/表格/状态/ignore/链接/引用等复核均通过 |
| RES-01 SECURITY 当前快照刷新 | **已关闭（PASS）** | T-L04 当前值统一为 `da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / `53618B` / 8 成员（含 `dao-migrate`）；实际 `sha256sum SECURITY.md`、`wc -c` 与之一致；旧 `0d22f0b1…`/48851B/7 crate 仅出现在明确“历史 T-L02 v5 时点/历史记录”语境（`:17,125,187,194,466,468,491`）；无未覆盖 `dao-migrate` 的当前表述 |
| RES-02 tracked md=61 | **已关闭（PASS）** | 实测 `git ls-files '*.md' | wc -l` = **61**；T-G18R 报告 §5.1/§5.2/§8.3/§10 已统一更正为 61 并登记修订 |

### 4.4 与实现方自检数字的差异说明（不影响判定）

- 文件型路径扫描独立复核：`all_occ=2151 / distinct=406`，报告 after 为 `2153 / 406`；`missing_occ=856 / distinct=317`、`marked=812`、`unmarked=44` 均一致。差 2 处 occurrences 系边界/去重计数口径微差，不影响“排除 T-G18 快照后 unmarked_missing=0”。
- README 第 15 行及 `docs/rust-rewrite/dsh-official-baseline.md` 将含官方上游路径 `docs/user/guide/mcp-memory.md` 的整句标了【外部历史】；标记略宽于“仅该上游路径”，但内容/术语正确，不影响 G18-09/10 验收。

## 5. 残余项、未覆盖项与限制

1. **残余观察（非阻塞）**：RES-02 的 md=61 已修复；文件型路径总 occurrence 数仍与报告差 2（见 §4.4），建议后续治理自检时统一扫描脚本口径。
2. **CI conclusion 元数据**：本轮为新 bundle 离线验证，未调用 GitHub API；CI run 事实仍基于第 1 轮已核验的离线原始日志（`50618365638`：main `6be4456`，74/519/0/1）与 MANIFEST `success` 声明。
3. **all-features 528**：本地仅按要求执行默认特性 `cargo test --workspace --locked`（74/519/0/1）；`528 passed` 仍为文档/报告静态推导口径，CI run `50618365638` 未单独实跑 all-features。
4. **cargo-deny/cargo-audit/verify.sh**：本地未重新安装并全量执行；`check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py` 已复跑通过，CI 原始日志中相关步骤已在第 1 轮核验。
5. **T-G18 报告自身治理内容**：本轮确认其原文未改（blob `a926b1fa…`）并核验修复条目对应内容；未重新执行全量 T-G18 治理复核（属 T-G18G 范围）。

## 6. 交付物与证据索引

主交付物：本报告 `verification/T-G18V-T-G18R-final/T-G18V-T-G18R-final-report.md`。

第 2 轮证据目录 `verification/T-G18V-T-G18R-final/round2/evidence/`：

| 文件 | 内容 |
|---|---|
| `00-input-verify.txt` | 新包 `sha256sum -c`（3/3 OK）、`git bundle verify`、refs/worktree SHA、T-G18V bundle 未变哈希 |
| `cargo-test-cc33633.log` | `cc33633` 完整 `cargo test --workspace --locked` 原始日志（含前后工作区状态） |
| `local-test-summary.txt` | 从原始日志解析的 suites/passed/failed/ignored、HEAD、rustc、EXIT、after status |
| `bare-dir-script-scan.txt` | `evidence/`、`deliveries/`、`T-L04/scripts` 行级/围栏标记重扫原始结果 |
| `file-path-scan.txt` | 文件型路径引用/缺失/标记扫描原始结果 |
| `g18-full-audit.txt` | G18-03/07/09/10/11/13/14/15、术语、排除物、RES 项全量核对输出 |
| `regression-prior-pass.txt` | 上一轮 PASS 条目（G18-01/02/04/05/06/08/12 等）回归复核输出 |
| `branch-scope.txt` | 10 提交线性链、范围统计、祖先关系、diff --check、快照 blob/diff |

第 1 轮留档：`T-G18V-T-G18R-final-report-round1-superseded.md`、`evidence/`（T-G18V 三分支验证、4 个 CI run 日志核验、首轮 FAIL 依据）。

## 7. 合规声明

- 只读验证：未推送、未合并、未修改 `cc33633`/`main`/T-G18V 分支；仅新增/更新 `verification/T-G18V-T-G18R-final/` 下报告与证据。
- 所有 PASS/FAIL 均来自本环境独立执行的命令与原始输出，未引用实现者“已通过”自述。
- 最终结论：**T-G18V 三分支 PASS；T-G18R `cc33633` PASS；DEF-T-G18R-01、RES-01、RES-02 已关闭。**
