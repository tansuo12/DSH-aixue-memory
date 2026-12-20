# T-G18V / T-G18R 独立复核报告（T-G18G 修复后终验·最终版）

- 任务：T-G18R 按 T-G18G 报告修复到 `f6aca68` 后的收尾全量验证
- 验证角色：DSH-DAO测试
- 复核日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_c836eea971e4c7e3d665f9ac6377571f7fc2cdcd/T-G18R/`
  - bundle 最终 tip：`f6aca68a2f275ae971815273575d41f540e4be18`（`refs/heads/trae/agent-g18r-fix`）
  - 基线：`main` `6be44566bb9477b7ea39241e0722de756df6cfe6`
- 版本关系：本报告为最终复核结论，取代第 1 轮 FAIL 报告（`T-G18V-T-G18R-final-report-round1-superseded.md`）与第 2 轮 `cc33633` PASS 报告（`T-G18V-T-G18R-final-report-round2-superseded.md`）；第 3 轮证据在 `round3/evidence/`。
- 环境：全新临时仓库 `/tmp/tg18r-f6-verify`（从新 bundle 离线 fetch），独立 detached 工作树 `/tmp/tg18r-f6-wt/{g18r,main}`；Rust `1.100.1`（`rustc 20ddd0171` / `cargo 3acc79c0c`）；`cargo test --workspace --locked`；未推送、未合并、未修改被验分支或 `main`。

## 1. 最终结论

| 对象 | 提交 | 最终结论 | 核心依据 |
|---|---|---|---|
| `trae/agent-dfb1bbdcad79679a` | `78a681fd26d0fe7466f0423221c11c4ab0a8475c` | **PASS** | 第 1 轮结论保留；T-G18V bundle SHA 未变；内容已在聚合分支回归中复核一致 |
| `trae/agent-4b1b6e0bee5dec50` | `06d6f1cfc4709bf1abf7ebd514a07e52880f08d6` | **PASS** | 第 1 轮结论保留；聚合分支含对应修复，回归复核通过 |
| `trae/agent-Fel7W2` | `a67e91cb243bb8479d962558d1c49cb83c79babf` | **PASS** | 第 1 轮结论保留；聚合分支含对应修复，回归复核通过 |
| 聚合分支 `trae/agent-g18r-fix`（最终 tip） | `f6aca68a2f275ae971815273575d41f540e4be18` | **PASS** | T-G18G-01…08 与 G18-04 PARTIAL 均已落实且无事实漂移；测试 74/519/0/1；标记/链接重扫 0 缺口；范围与历史约束合规 |
| `main` 对照 | `6be44566bb9477b7ea39241e0722de756df6cfe6` | **PASS（对照）** | `main` 未变，分支父链仍以 `6be4456` 为基线 |

**最终判定：T-G18V 三分支 PASS；T-G18R `f6aca68` PASS；可转入后续流程（合并仍由用户执行）。**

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
f6aca68a2f275ae971815273575d41f540e4be18 refs/heads/trae/agent-g18r-fix

$ git -C /tmp/tg18r-f6-wt/g18r rev-parse HEAD
f6aca68a2f275ae971815273575d41f540e4be18
$ git -C /tmp/tg18r-f6-wt/main rev-parse HEAD
6be44566bb9477b7ea39241e0722de756df6cfe6
```

- 共享 `T-G18R-fix-report.md` 与分支内 `docs/deliveries/T-G18R/T-G18R-fix-report.md` SHA-256 均为 `42760a78bbe01bfbf79669fd70ec35798963c4b6e9e29d25fd029b9a9c2a5a52`。
- T-G18V bundle SHA-256 仍为 `2a1ce99f8ecd88b7dbd9b31406b8e35404250a33a6d654921466de318d501ccc`。
- 证据：`round3/evidence/00-input-verify.txt`、`00-input-and-scope.txt`。

## 3. 本地独立测试

在 `/tmp/tg18r-f6-wt/g18r`（`f6aca68`）执行：

```text
+ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
+ cargo test --workspace --locked
...
suites=74 passed=519 failed=0 ignored=1 measured=0 filtered=0
EXIT=0
after_status: ## HEAD (no branch)   # 工作树干净
```

- 与期望 **74 suites / 519 passed / 0 failed / 1 ignored** 完全一致。
- 完整日志：`round3/evidence/cargo-test-f6aca68.log`；摘要：`round3/evidence/local-test-summary.txt`。
- 回归门禁：`check-deps.py`（8 成员 / 13 内部边 / tier1=16 / tier2=60 / tier3=16 / `RESULT=PASS`）、`check-unsafe.sh`（8/8、token 0、`RESULT=PASS`）、`check-spdx-headers.py`（187/187、`RESULT=PASS`）通过。

## 4. 分支范围、历史与快照约束

```text
main=6be44566bb9477b7ea39241e0722de756df6cfe6
tip=f6aca68a2f275ae971815273575d41f540e4be18
commits main..tip = 11（全部单父、线性）
merge_commits=0
main_ancestor_exit=0（基于 main）
tip_in_main_exit=1（未合并进 main）
changed_files_main=63（61 *.md + .gitignore + NOTICE；3 A / 60 M）
non_doc_config=0
f6_files=13（全部 *.md；+88 / -43；f6_non_md=0）
snapshot_blob=a926b1fa270e94c2392addc235000860feb1a2ac
snapshot_diff_cc33633_bytes=0
diff_check_exit=0
```

- `f6aca68` 相对 `cc33633` 的改动恰为 **13 个 Markdown 文件、+88 / -43**，0 非文档/配置改动。
- `T-G18` 历史快照 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 未改：blob 仍为 `a926b1fa…`，`cc33633..f6aca68` 对其 diff 为 0 字节。
- **范围/形态项 PASS。** 证据：`round3/evidence/00-input-and-scope.txt`。

## 5. 标记、路径与快照例外重扫（全量）

### 5.1 裸目录/脚本行级扫描（全部 tracked `*.md` 61 个 + `NOTICE`）

| 扫描类别 | 总命中行 | 已标行 | 排除 T-G18 快照后未标 | T-G18 快照例外 |
|---|---:|---:|---:|---:|
| `evidence/` | 352 | 339 | **0** | **13** |
| `deliveries/` | 303 | 291 | **0** | **12** |
| `T-L04/scripts/(release-check\|check-doc-consistency)\.sh` | 18 | 16 | **0** | **2** |
| `scripts/release-check.sh` | 23 | 18 | **0** | 5 |
| `scripts/check-doc-consistency.sh` | 18 | 14 | **0** | 4 |
| `USER-SIGNOFF.tsv` | 23 | 21 | **0** | 2 |
| `fixtures/rust-rewrite-real` | 19 | 15 | **0** | 4 |

- 排除 T-G18 历史快照后：`evidence/`、`deliveries/`、`T-L04/scripts` 及上述排除物引用未标均为 **0**。
- 快照例外计数为 **13 / 12 / 2**，与实现方自述一致；快照原文未改（见 §4）。

### 5.2 文件型路径扫描与链接

```text
tracked_md=61
all_occ=2228 distinct=405
missing_occ=855 missing_distinct=316 marked=811 unmarked=44
unmarked_by_file = {'governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md': 44}
relative_links=125 broken=0
本地绝对路径正则命中=4（全部位于 T-G18 快照）
```

- 全部 44 处未标缺失路径均在 T-G18 历史快照内；排除快照后 **unmarked_missing = 0**；相对链接 **broken=0**。
- 独立扫描 `all_occ=2228`，报告自检为 `2230`（差 2 处 occurrence）；`distinct=405`、`missing=855/316`、`marked=811`、`unmarked=44` 均一致，不影响结论。
- 证据：`round3/evidence/bare-dir-script-scan.txt`、`file-path-scan.txt`、`full-audit.txt`。

## 6. G18 条目全量复核

| 条目 | 判定 | 证据摘要 |
|---|---|---|
| G18-03 519/528 事实口径 | **PASS** | T-L04/`standalone.md`/T-V18 均为 519/528；全仓旧 `518 passed|527 passed|518/527` 除历史说明外 0 命中；本地测试 74/519/0/1 |
| G18-07 私有仓库/公开时点留白 | **PASS** | 当前文档统一“当前为私有仓库；公开时点待定（留白）”；旧禁用措辞仅 T-G18 历史快照 2 行 |
| G18-09 排除物不纳管 + 【外部历史】 | **PASS** | 根 `deliveries/`、`evidence/`、`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/`、`*.patch` 0 tracked/均 ABSENT；标记扫描见 §5 |
| G18-10 路径修正/外部历史 | **PASS** | 文件型缺失 855 处中 811 已标、44 全在快照；排除快照 `unmarked_missing=0`；相对链接 125 条 `broken=0` |
| G18-11 本地路径/旧共享 ID | **PASS** | 本地绝对路径正则仅 T-G18 快照 4 行；其余 0 |
| G18-13 T-L04 冻结/事实/不判定发布 | **PASS** | T-L04 顶部重开冻结窗口；main `6be4456`、run `50618365638`、74/519/0/1、528 静态推导；本轮不判定发布、不要求签字；无 518/527 旧计数 |
| G18-14 登记口径/T-L05 自述 | **PASS** | 新登记 ID 仅在 T-G18R 报告 + T-G18 快照扫描字符串，README/NOTICE 0；旧仓库名仅 T-L04 规则/作废语境与 T-G18 快照 |
| G18-15 术语/9 包口径 | **PASS** | `docs/rust-rewrite` 旧异名正则 **0 命中**；新术语“历史非官方 TS 包快照”在 README/NOTICE/新基线文档落地；旧词仅历史例外文件 |
| G18-01/02/04/05/06/08/12 回归 | **PASS** | G18-01 旧模式 0；G18-02 60 包表与 `Cargo.lock` 外部包集合一致；G18-04 §6.6 行数 5/23/15 且当前文档已用全路径；G18-05 阶段快照/作废标注在；G18-06 15 篇文档均在 README；G18-08 `.gitignore` 16 项全覆盖；G18-12 SECURITY 状态/路径/引用 `bad=0` |

## 7. T-G18G-01…08 事实改动核对

| 编号 | 判定 | 独立核对结果 |
|---|---|---|
| T-G18G-01：`workspace-skeleton.md` 文档计数 14→15 | **PASS** | 实际 `docs/rust-rewrite/*.md` = **15**；`workspace-skeleton.md:100,104` 均为 15 份/15 篇且清单含 `dsh-official-baseline.md`（缺失清单 `[]`）；`README.md` 共 15 篇且 15 篇全部列出；`14 份|14 篇|当前 14` 0 命中 |
| T-G18G-02 + G18-04 PARTIAL：5 份同名交付副本历史快照 + 当前权威指针 + 全路径 | **PASS** | 5 份副本（T-I11 workspace-skeleton/ledger-format、T-I16 config-extensions、T-I22 ledger-lifecycle、T-I25 mcp-tools）各含 1 处“历史快照声明”横幅并指向 `docs/rust-rewrite/<同名>`；T-I11 workspace-skeleton 权威副本行改为历史副本、不再逐字节一致；T-I11 ledger-format §7 标题改为 `T-I11 交付时点快照（31 包）；非当前权威…当前 60 包明细见 docs/rust-rewrite/ledger-format.md §7`；T-I16 §4.1、T-I22 §7 标交付时点状态并注明已登记路径；`docs/rust-rewrite/contract-baseline.md` 镜像 ABSENT（保留单一权威）；当前 `docs/rust-rewrite` 中短引用 `T-C01 §6.6.x` 0 命中，已改全路径 |
| T-G18G-03：`SUPERSEDED.md` 权威指针与实测哈希 | **PASS** | 当前权威指向 `docs/rust-rewrite/workspace-skeleton.md`（8 成员/68 包/gathered 43）；实测 T-I11 交付副本：`workspace-skeleton.md` **36829B / f9d88b4a052367cc4e3e17e8a4f669f105d943b4eba434db87c732cdd06465f5**、`ledger-format.md` **45689B / 4613c9fb49e4b7a8c2e2831675844161981341e64347fbe244639d0cb530927f**，与 `SUPERSEDED.md` 记述逐项一致；已移除“与当前权威逐字节一致”错误断言 |
| T-G18G-04：`ledger-lifecycle.md` 阶段快照标注 | **PASS** | 顶部新增“历史阶段快照声明”：4 成员/31 外部/52 passed 为 T-I22 阶段值；当前 8 成员基线 68 包（8+60）、74 suites/519 passed/0 failed/1 ignored、all-features 528 静态推导指向 `workspace-skeleton.md`/`standalone.md`；§7/§8/§9.1/§9.3/§10 标题均已标 `T-I22 阶段快照` |
| T-G18G-05：T-L04 D4-04 旧仓库名当前口径 | **PASS** | `:397` 与证据索引 `:492` 改为历史时点（T-L04 冻结时）2 处记录 + **当前 tracked 仓库有效旧仓库名残留 0**；历史 D4-04 FAIL 明确仅历史存档；无“待 T-L05 按新名重扫”作为当前状态 |
| T-G18G-06/07：术语表措辞与重扫口径 | **PASS** | `dsh-official-baseline.md:80` 为“整体（9 个 TS 包）”、`:84` 不含旧异名、`:105` 为“历史非官方 TS 包快照清单，9 个 TS 包”；`docs/rust-rewrite` 旧异名正则 0 命中；报告 §8.2/§11 口径同步 |
| T-G18G-08：`mcp-tools.md` 链序与表头 | **PASS** | `docs/rust-rewrite/mcp-tools.md:6` 基线链补“本行为 T-I25 补丁应用基线，止于 T-I24；当前 8 成员发布链见 license-provenance.md 基线起点”；表头改为“历史非官方 TS 包快照”，`TS 参照` 0 命中；T-I25 交付副本含横幅并对齐指针 |
| 关键事实：15 篇文档 / SECURITY / tracked md=61 | **PASS** | `docs/rust-rewrite` 实际 15 篇且与 README/workspace-skeleton 清单一致；`SECURITY.md` 实测 `da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / `53618B` / 8 成员（含 `dao-migrate`），旧值 `0d22f0b1…`/48851B/7 crate 仅历史时点；tracked `.md` = **61**；ledger §7 60 包表与 `Cargo.lock` 外部包集合一致 |

证据：`round3/evidence/g18g-facts-audit.txt`、`regression-audit.txt`、`full-audit.txt`。

## 8. 非阻塞观察与未覆盖项

1. **非阻塞观察**：文件型路径扫描总 occurrence 独立复核为 `2228`，报告自检为 `2230`（差 2），其余 `distinct=405`、`missing=855/316`、`marked=811`、`unmarked=44` 完全一致；不影响 `unmarked_missing=0`。
2. **历史副本内部旧行文**：`docs/deliveries/T-I10/SUPERSEDED.md` 与 T-I11 交付副本的正文仍保留若干交付时点叙述（如 T-I11 workspace-skeleton 内部历史测试记录中仍出现旧的“31 包全量明细表”标题名）；各文件顶部已统一加“历史快照声明”并明确不再维护/当前权威另见，按历史快照例外处理，不构成当前事实漂移；建议 T-G18G 若要求历史正文同步可在下一轮单独裁定。
3. **CI conclusion**：本轮为离线 bundle 验证，未调用 GitHub API；CI 事实沿用第 1 轮已核验的 `50618365638`（main `6be4456`，74/519/0/1）原始日志与 MANIFEST `success`。
4. **all-features 528**：本地仅按要求跑默认特性 `cargo test --workspace --locked`；528 为文档/报告静态推导口径，CI run 未单独实跑 all-features。
5. **cargo-deny/cargo-audit/verify.sh**：未本地全量重跑；`check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py` 已复跑通过，相关 CI 步骤已在第 1 轮离线日志核验。

## 9. 交付物与证据索引

主交付物：`verification/T-G18V-T-G18R-final/T-G18V-T-G18R-final-report.md`。

第 3 轮证据目录 `verification/T-G18V-T-G18R-final/round3/evidence/`：

| 文件 | 内容 |
|---|---|
| `00-input-verify.txt`、`00-input-and-scope.txt` | 新包 `sha256sum -c`、`git bundle verify`、refs、commit 链、范围统计、祖先关系、快照 blob/diff、report 哈希 |
| `cargo-test-f6aca68.log`、`local-test-summary.txt` | `f6aca68` 完整 `cargo test --workspace --locked` 原始日志与解析摘要 |
| `bare-dir-script-scan.txt` | 裸 `evidence/`、`deliveries/`、`T-L04/scripts` 及排除物脚本/目录标记重扫（含快照 13/12/2） |
| `file-path-scan.txt` | 文件型路径引用/缺失/标记扫描结果（unmarked=44 全在快照） |
| `full-audit.txt` | G18-03/07/09/10/11/13/14/15、术语、链接、本地路径、排除物等全量复核输出 |
| `g18g-facts-audit.txt` | T-G18G-01…08 与 15 篇文档/SECURITY/tracked md=61 事实核对输出 |
| `regression-audit.txt` | 上一轮 PASS 条目与门禁回归复核输出（check-deps/unsafe/SPDX/ignore/citations 等） |

历史留档：`T-G18V-T-G18R-final-report-round1-superseded.md` + `evidence/`；`T-G18V-T-G18R-final-report-round2-superseded.md` + `round2/evidence/`。

## 10. 合规声明

- 只读验证：未推送、未合并、未修改 `f6aca68`/`main`/T-G18V 分支；仅新增/更新 `verification/T-G18V-T-G18R-final/` 下报告与证据。
- 所有结论均来自本环境独立执行命令与原始输出，未引用实现者自述。
- **最终结论：T-G18V 三分支 PASS；T-G18R `f6aca68` PASS；T-G18G-01…08 与 G18-04 PARTIAL 均已关闭，无阻塞缺陷。**
