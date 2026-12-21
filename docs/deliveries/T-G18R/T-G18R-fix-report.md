# T-G18R 聚合修复报告（2026-12-20）

| 项 | 值 |
|---|---|
| 任务 | T-G18R：T-G18 剩余聚合修复（文档/配置，不改 Rust 代码、不运行会生成 `target/` 的构建） |
| 分支 | `trae/agent-g18r-fix`（基于 `main` `6be4456`；未切换/新建分支、未 push、未改 `main`、未改 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 原文） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 追加裁定 | 2026-12-20 官方 DSH 对照面修正（见 §9）：9 个 TS 包定性为**历史非官方 TS 包快照**；术语改为「历史非官方 TS 包快照 / 历史非官方 TS 包 `<pkg>` / 历史非官方 TS 包快照压缩包」；新增 `docs/rust-rewrite/dsh-official-baseline.md`；原 G18-15「参照本体」术语方案已被取代 |
| 主交付物 | 本报告 `docs/deliveries/T-G18R/T-G18R-fix-report.md`（唯一新增主报告；未新增 `scripts/` 或其他非文档文件） |
| 结论摘要 | G18-03/07/09/10/11/13/14/15 已在既有聚合提交处理，G18-15 术语口径按 2026-12-20 官方 DSH 对照面修正（§9）；G18-01/02/04/05/06/08/12 由既有 cherry-pick 提交覆盖；**本轮不判定发布、不要求签字**；当前为私有仓库，公开时点待定（留白）。“已覆盖”仅指文档层修改已落地，不宣称独立验证通过 |

## 1. 任务、输入与用户裁定

### 1.1 输入基线

- 基线：`main` `6be4456`（T-I00 Rust 基线）。
- 既有 cherry-pick（不改动，仅引用）：
  - `3c2e700`：T-G18 报告落盘（`governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`）；
  - `317282e`：G18-01/02（`workspace-skeleton.md` / `ledger-format.md`）；
  - `6ce1167`：G18-04/05/06/08/12（README / `.gitignore` / SECURITY / 8 篇 rust-rewrite）。
- 本分支新增提交：
  1. `2c6b832`：G18-15 术语统一（旧术语方案，后由 `96cf09e` 修正取代）；
  2. `a815059`：G18-10/G18-11 路径引用修正、本地路径占位与外部历史标记；
  3. `c4f1719`：G18-03/07/13/14 T-L04 事实刷新、私有口径与 T-L05 过期自述修正；
  4. `0b93d78`：G18-14 登记口径记录 + T-G18R 报告（首版）；
  5. `96cf09e`：按官方 DSH 实际对照面修正术语与基线（新增 `docs/rust-rewrite/dsh-official-baseline.md`，全仓文档术语替换，README 15 篇，T-L04 口径/§5，T-L05 历史口径标注）；
  6. 本报告补充提交：T-G18R 官方 DSH 对照面修正章节与状态同步（仅本报告）。
  7. 本次复核修复提交：`docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）`（独立验证 FAIL 项：全仓裸目录/脚本引用标记归零、§5 口径与 tracked `*.md` 数量更正为 61、T-L04 `SECURITY.md` 当前快照刷新；RES-01/RES-02 关闭，见 §10）。

### 1.2 用户三项裁定（原文要点）

1. **G18-09**：仓库只放源码与文档；`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 都不纳管（外置/历史证据）。 【外部历史】
2. **G18-07**：仓库保持私有；文档只写“当前为私有仓库”，公开时点留白待定；清掉暗示已公开或即将公开的措辞；S5-03 公开时点标为待定。
3. **G18-13**：重开冻结窗口，按新基线刷新事实（suites=74 / passed=519 / failed=0 / ignored=1，取证 GitHub Actions run `50618365638`，main 提交 `6be4456`，托管 CI success），但**不做发布判定、不要求签字**；签字表与 evidence 按 G18-09 不进仓库，外置留档；G18-13 对外结论改为“**本轮不判定发布**”，不写 PASS/FAIL 的发布判定。

### 1.3 执行范围

- 仅修改文档/配置型 Markdown 文本；未改 Rust 代码、`Cargo.toml`/`Cargo.lock`/`deny.toml`、发布脚本或 `Cargo` 构建命令；未运行 `cargo`。
- 未修改 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 原文（作为历史治理快照例外，见 §5.3、§6.2）。
- 已对既有 cherry-pick 新增的 `governance/`、`verification/`、`docs/` 文件纳入同一扫描与处理。

## 2. 变更清单与 G18-01..15 逐条状态

| 编号 | 状态 | 覆盖提交/说明 |
|---|---|---|
| G18-01 | 已覆盖（既有 cherry-pick） | `317282e`：`workspace-skeleton.md` 按 8 成员/68 包当前树重写；本报告未改 Rust 代码 |
| G18-02 | 已覆盖（既有 cherry-pick） | `317282e`：`ledger-format.md` 更新（§7 外部包口径与 8 成员一致） |
| G18-03 | 已覆盖（本轮 `c4f1719`） | 518→519、527→528；T-L04 记录 run `50618365638` / main `6be4456` / `suites=74` / `passed=519` / `failed=0` / `ignored=1`；C2-09 改为托管 CI success/PASS（证据外置）；`T-V18-standalone-verify.md` 加 2026-12-20 T-G18R 校正说明（不伪造新日志）。详见 §3 |
| G18-04 | 已覆盖（既有 cherry-pick + 本轮 T-G18G 复核修复） | `6ce1167`：契约基线/文档 §6.6 状态与镜像表述同步；本轮补齐 5 份同名交付副本历史快照横幅/状态标注、保留 `docs/deliveries/T-C01/contract-baseline.md` 单一权威（不在 `docs/rust-rewrite/` 新增镜像）、统一 `docs/rust-rewrite` 中 T-C01 §6.6.x 全路径引用；G18-04 PARTIAL 关闭，待 T-G18G 复扫确认（见 §11） |
| G18-05 | 已覆盖（既有 cherry-pick） | `6ce1167`：链序/旧哈希口径更新（含历史快照标注） |
| G18-06 | 已覆盖（既有 cherry-pick） | `6ce1167`：README 补齐 `dao-migrate` 与 14 篇文档、依赖方向 |
| G18-07 | 已覆盖（本轮 `c4f1719`） | 可见性口径统一为“当前为私有仓库；公开时点待定（留白）”；T-L04 / `license-provenance.md` / `naming-consistency-report.md` R4 / `verification/T-VL01*.md`。详见 §4 【外部历史】 |
| G18-08 | 已覆盖（既有 cherry-pick） | `6ce1167`：`.gitignore` 覆盖 `node_modules/`、`.env*`、`*.patch`、`evidence/` 等 【外部历史】 |
| G18-09 | 已按裁定处理（本轮 `c4f1719` + 本报告；2026-12-20 复核补齐标记） | 仓库只放源码与文档；T-L04 §0.4/§9 明确外部化与替代做法；不新增被排除文件。2026-12-20 复核补齐全仓裸 `evidence/`、`deliveries/` 与 `T-L04/scripts` 引用标记（见 §10）。详见 §7 【外部历史】 |
| G18-10 | 已覆盖（本轮 `a815059`） | 可修正路径改至 `docs/deliveries/...` / 正确路径（修正 369 处）；其余缺失路径统一标记 `【外部历史】`；真实相对链接 broken=0。详见 §5 |
| G18-11 | 已覆盖（本轮 `a815059`） | `<历史工作区>` 对应旧共享盘/工作区绝对路径与旧共享 ID（正则见 §5.2/§6.2） 清零（T-G18 历史快照原文保留，见例外）；统一占位符 `<历史工作区>`。详见 §5 |
| G18-12 | 已覆盖（既有 cherry-pick） | `6ce1167`：SECURITY 状态句与迁移文档路径更新；行号抽样沿用既有验证 |
| G18-13 | 已覆盖（本轮 `c4f1719`） | T-L04 顶部“2026-12-20 裁定刷新（T-G18R）”区块、§0.1 事实基线与历史外部门禁分离、§6/§7/§9.1/Context 刷新；对外结论为“本轮不判定发布”，不写 PASS/FAIL 发布判定。详见 §8 |
| G18-14 | 已覆盖（本轮 `c4f1719` + 本报告） | 新登记 ID `registration39e154cab930f59df933c3a49482a4ee0ae82cf1` 仅写入本报告（不写 README/NOTICE）；T-L05 R4.1 过期自述改为历史快照并附带 grep 口径。详见 §6.1 |
| G18-15 | 已覆盖（`2c6b832` + `c4f1719`；术语口径已由 2026-12-20 追加裁定 `96cf09e` 修正取代） | 原「参照本体/参照包」术语方案已被新术语取代：9 包整体「历史非官方 TS 包快照」（数量时「历史非官方 TS 包快照（9 个 TS 包）」）、单包「历史非官方 TS 包 `<pkg>`」、压缩包「历史非官方 TS 包快照压缩包」；`docs/rust-rewrite/` 旧词 0 命中；新增 `docs/rust-rewrite/dsh-official-baseline.md`；T-L04 口径/§5 与 T-L05 历史口径标注已更新；历史报告/旧规则引文例外见 §6.2、§9。详见 §9（§6.2 为历史口径） 【外部历史】 |
| T-G18G/后续 | 已重扫并修复（本轮处置） | T-G18G 已对 `cc33633` 全量重扫（结论 CONDITIONAL：原 15 条 14 CLOSED、G18-04 PARTIAL；新增 T-G18G-01…08 非阻塞文档漂移）；本轮逐条处置 T-G18G-01…08 并补齐 G18-04（见 §11），待 T-G18G 复扫确认；历史快照例外（T-G18 报告、T-L05/T-L04 规则语境、本报告历史引文）按裁定保留 |

> “已覆盖”仅表示对应文档层修改已落地，不宣称独立验证通过；本报告未运行 `cargo`、未执行独立验证或第三方复核，测试/CI 事实仍以用户提供与既有文档记录为准。

### 2.1 本分支提交清单（不 push）

| 提交 | 内容 |
|---|---|
| `2c6b832` | `docs: 统一参照本体术语（G18-15）`（33 文件） |
| `a815059` | `docs: 修正路径引用并标记外部历史与占位本地路径（G18-10/G18-11）`（57 文件） |
| `c4f1719` | `docs: 按 T-G18R 刷新 T-L04 事实与私有口径（G18-03/07/13/14）`（8 文件，含 T-V18 校正） |
| `0b93d78` | 新增 `docs/deliveries/T-G18R/T-G18R-fix-report.md`（本报告首版） |
| `96cf09e` | `docs: 按官方 DSH 实际对照面修正术语与基线`（40 文件；新增 `docs/rust-rewrite/dsh-official-baseline.md`；全仓文档术语替换；README 15 篇；T-L04 口径/§5；T-L05 历史口径标注） |
| 本报告补充提交 | `docs: 补充 T-G18R 官方 DSH 对照面修正报告`（仅更新本报告 §9 与相关状态/提交清单） |
| 本次复核修复提交 | `docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）`（全仓标记补齐、§5/§8 口径修订、T-L04 `SECURITY.md` 当前快照刷新；RES-01/RES-02 关闭） |
| 本轮 T-G18G 复核修复提交 | `docs: 按 T-G18G 复扫修复文档漂移与历史快照口径`（仅文档；处置 T-G18G-01…08、补齐 G18-04 交付副本历史快照标注与全路径引用；T-G18G 复核扫描见 §11；未 amend/未切分支/未 push/未合并/未改 T-G18 快照原文） |

## 3. G18-03 证据与测试计数口径

- **取证事实（用户/派单提供，本报告未独立调用 GitHub API；沙箱 `gh` 未登录）**：
  - 取证 GitHub Actions run：`50618365638`；
  - `main` 提交：`6be4456`；
  - 托管 CI：**success**（证据外置归档，不写入仓库）；
  - 测试事实（默认特性）：**suites=74 / passed=519 / failed=0 / ignored=1**。
- **all-features 口径**：`docs/rust-rewrite/standalone.md:229-232` 记录默认 `519 passed; 0 failed; 1 ignored（74 suites）`、all-features `528 passed; 0 failed; 1 ignored（74 suites）`；528 由静态 `#[test]`/feature-gated 计数推得。**CI run `50618365638` 仅验证默认特性 519，未单独验证 all-features 528**；本报告不把 528 表述为该 run 的实测结果。
- **文档落地**：
  - `docs/deliveries/T-L04/release-checklist.md`：所有旧计数（默认 518→519、all-features 527→528）统一；顶部与 §0.1 记录 run/suites/passed/failed/ignored/main/CI success；C2-04/C2-09/§8/§9 同步；
  - `verification/T-V18-standalone-verify.md`：原 518/527 改为 519/528，并加“2026-12-20 T-G18R 校正”说明原 518/527 为旧计数；未伪造新日志，历史日志证据保留；
  - 全仓复核：除 T-G18 历史治理快照引文与 T-V18 校正说明中的“原 518/527”字样外，无旧 518/527 过时计数残留（旧默认 518 / all-features 527）。

## 4. G18-07 可见性口径改写清单

统一口径：**当前为私有仓库；公开时点待定（留白）**。以下为实际改动位置（不改上游 `deepseek-ai/deepseek-harness` 的“公开仓库”、公开 npm registry、公开联系方式、公开 API/接口/字段/库接口与 `memory-core.md` 的“已公开的 `is_han`”）：

| 文件 | 改写摘要 |
|---|---|
| `docs/deliveries/T-L04/release-checklist.md` | 标题改为“当前私有；公开时点待定；本轮不判定发布”；顶栏/主仓库行/当前发布判定/§0.1 改私有口径；S5-03 状态改为“待定（保持私有；用户未定公开时点；本轮不要求签字）”，S5-01/02/04 标“本轮不要求签字（历史 PENDING）”；§6 标题与签字说明改为历史签字项、本轮不要求签字；§7 改为“仓库可见性变更预案与回滚（仅预案；当前私有，公开时点待定；本轮不执行）”；§9.1 改为“本轮不判定发布”；删除旧公开门措辞（正则 `不[得可]公开|公[开]前|公[开]后|先[私]有|后[公]开|私有→公[开]`；发布门规则改为“未关闭不得判定通过发布门”）；文末 Context 同步 |
| `docs/rust-rewrite/license-provenance.md` | 仓库状态改为“当前为私有仓库，接入中；公开时点待定（留白）”；状态声明与 §1/§5 的旧措辞（`不[可]公开`/发布前需…）改为“当前为私有仓库（公开时点待定）；未获法律批准；T-L04 本轮不要求签字/不做发布判定”；“T-L04 签字 PENDING”改为本轮不要求签字/历史 PENDING 留档外置 |
| `docs/deliveries/T-L05/naming-consistency-report.md` | R4 事实基线“（GitHub，公开）”改为“（GitHub，当前为私有仓库；公开时点待定（留白））”；清理旧措辞（`换环境/公[开]后`、`须在公[开]前`、`若对外发布`）；R4.1 过期自述改为历史快照并加 T-G18R 校正（见 §6.1） |
| `verification/T-VL01-license-release-verify.md` | 增加“历史验证结论说明（2026-12-20 T-G18R）”；清理旧阻断表述（`不[得]公开`）并补注裁定后口径；独立验证事实/哈希/证据未改动 |
| `verification/T-VL01R-license-release-reverify.md` | 增加历史验证结论说明；`FAIL（旧“不[得]公开”表述）` 改为“FAIL（历史验证结论；2026-12-20 裁定后：公开时点待定，本轮不判定发布）”；正文与汇总表同步；事实记录未改动 |
| `verification/T-VL01R-final-minimal.md` | 顶部增加历史验证结论说明（当前私有、公开时点待定、本轮不判定发布） |
| `verification/T-VL01R-incremental-reverify.md` | 顶部增加历史验证结论说明（同上） |
| `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` | **未改动**（历史治理快照例外；其中“公开”等为 G18 发现原文引用，见 §5.3） |

保留未改的合法语境：上游“公开仓库/公开可达/公开 npm registry/公开联系方式/公开 API/公开库接口/公开导出”与 `docs/rust-rewrite/memory-core.md` 的“已公开的 `is_han`”。

## 5. G18-10/G18-11 路径引用与本地路径重扫口径

### 5.1 扫描范围与解析规则（可复跑口径）

- **范围（标记扫描）**：全部 tracked `*.md` 与 `NOTICE`（`git ls-files '*.md'` 实测 **61** 个，另含 `NOTICE`；不是仅 `docs/`、`docs/rust-rewrite/` 或 `verification/`）；覆盖裸目录名 `evidence/`、`deliveries/` 以及 `T-L04/scripts/release-check.sh`、`T-L04/scripts/check-doc-consistency.sh` 引用。 【外部历史】
- **路径前缀（文件型路径扫描）**：`docs/`、`deliveries/`、`evidence/`、`fixtures/`、`scripts/`、`verification/`、`governance/`。 【外部历史】
- **候选提取**：匹配上述前缀后接 `[A-Za-z0-9_./+\-]+` 的连续 token；去除末尾标点、`:line` / `:line-line` 行号后缀、`#fragment`；跳过含 `< > $ { } * ? … | % \` 的模板/通配/占位符。围栏代码块的开/闭围栏行本身不抽取。
- **解析规则**：去尾部 `/` 后按**仓库根相对** `os.path.exists` 判断（目录型引用用目录存在性）。`deliveries/<任务>/<文件>` 若在 `docs/deliveries/<任务>/<文件>` 存在则修正为 `docs/deliveries/...`；`docs/rust-rewrite/contract-baseline.md` 等短路径若仓库内有对应文件则修正；其余不存在路径统一视为“外部/历史证据（不在仓库）”。 【外部历史】
- **可复跑命令/逻辑**（逻辑等价于自检脚本；不新增脚本文件）：
  ```bash
  # 1) 路径引用扫描（Python 3，仓库根执行；与本次自检同口径的伪代码见下方）
  python3 - <<'PY'
  import os, re
  PREFIXES = ('docs/', 'deliveries/', 'evidence/', 'fixtures/', 'scripts/', 'verification/', 'governance/')  # 【外部历史】
  CAND = re.compile(r'(?<![A-Za-z0-9_./-])((?:' + '|'.join(re.escape(p) for p in PREFIXES) + r')[A-Za-z0-9_./+\-]+)')
  MARK = '【外部历史】'
  # 逐行抽取；clean = 去尾部标点/:line/#fragment；含 < > $ { } * ? … | % \ 则跳过
  # exists = os.path.exists(path.rstrip('/'))
  # marked = MARK in line 或 (在围栏块内 且 开围栏行或其上一行含 MARK)
  PY
  ```
  本次实际自检脚本逻辑：按上述规则抽取并按行记录；围栏块内缺失引用由“开围栏行或其上一行含 `【外部历史】`”整体视为已标记；行级缺失引用由“所在行含 `【外部历史】`”视为已标记。
- **裸目录/脚本行级扫描（独立验证口径，必须可复现）**：
  - 正则：`(?<![A-Za-z0-9_./-])(evidence|deliveries)/`；脚本引用：`T-L04/scripts/(release-check|check-doc-consistency)\.sh`。 【外部历史】
  - 判定：行级含 `【外部历史】` 视为已标；或处于围栏代码块内且“开围栏行或其上一非空行含 `【外部历史】`”视为已标。 【外部历史】
  - 例外：`governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 历史快照按“不改原文”约定保留；其未标行继续作为已声明例外单列。
- **标记语法（统一、可机检）**：
  1. 行级：在同一行（行尾或表格最后单元格内）附 `【外部历史】`；
  2. 围栏代码块级：在开围栏行前一行插入 `> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。`；块内引用视为已标记；
  3. 历史治理快照例外：`governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 按“不修改原文”约定保留原样，不计入本仓库修复后的未标记缺失（单独列为快照例外）。
- **Markdown 链接**：重扫真实相对链接 broken=**0**（排除代码块内自检正则/示例字符串 2 处：`governance/T-G18/...:253` 的示例链接文本与 `docs/deliveries/T-C01/contract-baseline.md:1145` 的 `[:, 'EMBEDDING_[A-Z0-9_]+'` 正则示例）。

### 5.2 before/after 指标（同口径）

- **before 基线**（`main` `6be4456` 导出到临时目录后用同一扫描器运行）：
  - missing（按仓库根不存在）**352 distinct / 1164 occurrences**；`missing_by_first_segment`：`deliveries` 590、`docs` 143、`evidence` 334、`fixtures` 16、`governance` 4、`scripts` 5、`verification` 72。
  - 与 T-G18 原报告“340 distinct / 990 occurrences”的差异：本次口径还计入了目录型引用（带/不带尾斜杠去重不同）、`governance/`、`verification/` 及部分代码/表格 token（T-G18 口径未逐项公开脚本）；两者均为“按仓库根解析不存在”的同一判定方向，不将不同口径数字混用。
  - 本地绝对路径/旧 ID：**299 行 / 43 个 Markdown**（与 T-G18 报告在 main 上 299/43 一致）。
- **独立复核（`0a401db` 实测；文件型路径扫描）**：
  - tracked `*.md` = **61**（原报告所写 60 已更正为 61）；
  - 总路径引用 `2147` occurrences / `406` distinct；missing（按仓库根仍不存在）`856` occurrences / `317` distinct；marked_external `809`；原报告 `2112/405`、`854/317`、`810` 为旧口径自检数字，已由独立复核数字取代；
  - 裸目录/脚本行级扫描（独立验证规则，排除 T-G18 快照）：`evidence/` 338 行中未标 **41** 行、`deliveries/` 292 行中未标 **28** 行、`T-L04/scripts` 未标 **2** 行。 【外部历史】
- **after（本次复核修复后实测；分开列两种口径，不混为同一数字）**：
  - **文件型路径扫描**（本报告 §5.1 自检脚本复算，distinct 去尾斜杠归并）：总路径引用 `2230` occurrences / `405` distinct（T-G18G 复核修复后实测；本轮新增交付副本横幅/当前权威指针引用使 occurrences 由 2153 增至 2230，§8.2 口径改写移除 1 个旧伪路径 token 使 distinct 由 406 变为 405）；missing `855` occurrences / `316` distinct；marked_external `811` occurrences / `308` distinct；unmarked_missing `44` occurrences / `25` distinct（全部位于 T-G18 快照，剔除后 = 0）。 【外部历史】
  - **裸目录/脚本行级扫描**（全仓 tracked `*.md` + `NOTICE`，排除 T-G18 快照）：`evidence/` 未标 **0** 行、`deliveries/` 未标 **0** 行、`T-L04/scripts` 未标 **0** 行；`unmarked_missing = 0`（剔除 T-G18 快照）。 【外部历史】
  - **T-G18 快照例外（两种口径不同，分列）**：裸目录/脚本行级扫描未标 = `evidence/` **13** 行、`deliveries/` **12** 行、`T-L04/scripts` **2** 行（按类别命中计，同一行可同时命中两类）；文件型路径扫描缺失 = **44** occurrences / **25** distinct（旧口径说明保留；仅 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`，未改原文例外）。 【外部历史】
  - **corrected_in_repo_paths = 369** occurrences（48 类目标；含 `deliveries/...`→`docs/deliveries/...`、`docs/rust-rewrite/contract-baseline.md`→`docs/deliveries/T-C01/contract-baseline.md`、`docs/rust-rewrite/ui-contract-baseline.md`→`docs/deliveries/T-C02/ui-contract-baseline.md` 等）； 【外部历史】
  - **本地绝对路径 旧共享盘/工作区绝对路径与旧共享 ID（正则见下方）**：除 T-G18 报告历史快照原文 4 行（记为快照例外）外，全仓文本 **0 残留**（`local/workspace/host` 为产品 scope 字段默认值，不是绝对路径，未误改）。
- **根文件 `USER-SIGNOFF.tsv`**：虽非前缀路径（无一元前缀/斜杠），提及行也统一标记 `【外部历史】`（按 G18-09 不纳管；除 T-G18 历史快照外）。
- **重扫命令（本地绝对路径/旧 ID）**：
  ```bash
  grep -RInP --exclude-dir=.git --include='*.md' \
    '(?<![A-Za-z0-9_-])/(?:trae/shared|workspace)/|agv2_35be5[0-9a-f]{4}' .
  # 预期：仅 governance/T-G18 历史治理快照原文（4 行）命中；其他为 0
  ```

### 5.3 例外与标记说明

- `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`：历史治理快照，按要求未改原文；其中路径/旧术语/本地路径引用保留为当时证据，标记为文件级历史快照例外。
- `docs/deliveries/T-L05/naming-consistency-report.md`：历史治理报告，正文中明确引用旧异名/旧路径/旧仓库名的分析语境保留（见 §6.2）；其中可修正路径已改写，其余外部历史引用已按行标记。
- `docs/deliveries/T-L04/release-checklist.md`：历史外部扫描正则字面量（如旧异名/旧名扫描命令）与历史旧称引文保留（见 §6.2）；其余外部路径与本地路径按规则标记/占位。
- 未修改任何被裁定排除的文件；未新增 `scripts/` 或其他非文档文件。

## 6. G18-14 登记口径与 G18-15 术语

### 6.1 G18-14 新登记 ID 与 T-L05 过期自述

- **经理裁定**：新登记 ID **`registration39e154cab930f59df933c3a49482a4ee0ae82cf1`** 不写入 README / NOTICE 等对外文件；写入本次 T-G18R 修复报告作为仓库登记口径记录（即本节）。仓库内其他位置不新增该 ID。
- **T-L05 R4.1 过期自述修正**（`docs/deliveries/T-L05/naming-consistency-report.md`）：原“`:245` 旧名 1 处已替换”的现状描述改为历史快照，并标注当前 `:245` 行号已漂移、现为附录 A 映射表行、不含旧仓库名字面；补充 T-G18R grep 口径。
- **旧名有效残留状态（grep 复核）**：
  - 模式：完整旧名 `AIxue/DSH-DAO[-]memory`；裸旧名 `(?<!AIxue/)DSH-DAO[-]memory`；对照保留 `AIxue/AIDao`。
  - `docs/deliveries/T-L05/naming-consistency-report.md`：有效旧仓库名残留 **0**（旧标识以拆分/规则/历史引文形式出现，不构成旧仓库名字面残留）。
  - 当前仓库内旧仓库名字面仅存在于：`docs/deliveries/T-L04/release-checklist.md` 4 行（作废声明/扫描规则/D4-04 历史记录/证据索引说明，属规则或作废声明语境）与 `governance/T-G18/...` 历史快照引文；`docs/` 其余、`verification/`（非 T-G18）、`governance/`（非 T-G18）、README/SECURITY 无有效残留。
  - 旧登记 ID/旧提交哈希：本报告未新增；T-G18 历史快照保留。
  - 新登记 ID：本报告记录 1 处（本节），不写入 README/NOTICE。

### 6.2 G18-15 术语统一口径与计数（历史口径；已被 2026-12-20 官方基线修正取代）

> **历史口径，已被 2026-12-20 官方基线修正取代**：本节下述规范、替换规则、计数与例外清单均为 G18-15 首轮（2026-12-20 早先）的历史记录，其中「参照本体/参照包/9 个 TS 参照包（参照本体）」术语方案已由 `96cf09e` 与 §9 的新口径取代；现行规范见 §9 与 `docs/rust-rewrite/dsh-official-baseline.md`。本节原文与数字保留作历史追溯。

- **规范（历史）**：整体称“参照本体”（首次/需要可写“参照本体（9 个 TS 参照包）”或“9 个 TS 参照包（参照本体）”）；单个 TS 包称“参照包 `<pkg>`”；压缩包称“参照本体压缩包”；禁止再用旧异名（正则 `交[接]包|9 ?个 ?(DAO ?)?包|9 ?包|DAO ?包|移植交[接]包`）指代 9 个 TS 参照包。
- **替换规则**（按 T-L05 附录 A 与语境）：
  - `交[接]包` → 整体 `参照本体`；具体包 `参照包 \`<pkg>\``；压缩包 `参照本体压缩包`；
  - `9 ?个 ?DAO ?包` / `9 ?个 ?包` → `9 个 TS 参照包`；
  - `9 ?包` → `参照本体`；`DAO ?包` → `参照本体`；
  - `移植交[接]包` → `参照本体`；
  - 保留 T-L04/T-L05 的扫描正则、历史引文与 T-G18 历史快照原文（例外见下）。
- **before/after 计数（`*.md`，按含旧异名行数 / 出现次数；before 为 `main` `6be4456`，after 含本报告）**：
  - 全仓（`docs/` + `verification/` + `governance/` + `README.md` + `SECURITY.md`）：before **35 文件 / 356 行 / 504 次** → after **3 文件 / 70 行 / 163 次**（均为下述例外）；
  - `docs/rust-rewrite/*.md`：before **80 行 / 94 次** → after **0 行 / 0 次**；
  - `docs/deliveries/`：before **230 行 / 355 次** → after **65 行 / 147 次**（仅 T-L05 历史治理报告 62 行 + T-L04 3 处规则/引文）；
  - `verification/`：before **5 行 / 6 次** → after **0 行 / 0 次**；
  - `governance/`：before **41 行 / 49 次** → after **5 行 / 16 次**（仅 T-G18 历史治理快照原文）；
  - `README.md` / `SECURITY.md`：before/after 均 **0**。
- **例外清单（口径：正常行文 0 命中；下列为规则/正则字面量、历史报告明确引用旧异名或不可改历史快照）**：
  1. `docs/deliveries/T-L05/naming-consistency-report.md`（62 行）：历史治理报告，逐项分析/T-L05-02 旧异名清单/自检正则/附录 A 映射表必须引用旧异名，保持原文（R4/R4.1 已按 T-G18R 校正）；
  2. `docs/deliveries/T-L04/release-checklist.md`（3 处）：D4-01 扫描正则（2 行）与历史旧称说明（1 行）；属规则/历史引文；
  3. `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`（5 行）：历史治理快照原文，按要求不修改。
- **复核命令**：
  ```bash
  grep -RInP --include='*.md' \
    '交[接]包|9[ \t]*个[ \t]*(DAO[ \t]*)?包|9[ \t]*包|DAO[ \t]*包|移植交[接]包' \
    docs verification governance README.md SECURITY.md
  # 预期：仅命中上述 3 个例外文件（T-L05 / T-L04 规则与历史引文 / T-G18 快照）
  ```

## 7. G18-09：发布门自动化的影响与替代做法

- **影响**：按用户裁定，仓库只放源码与文档；以下发布门工件/脚本**不纳管**（外置/历史证据）：`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 下的补丁（`*.patch` 等）、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/`。因此 T-L04 原“一键复跑 / 链序 apply=0 / verify 日志 / 签字表”不再可从仓库执行或复核；T-L04 §0.2 已改标为历史外部命令记录，§9 已标“外部历史不纳管”。 【外部历史】
- **替代方案**：
  1. **CI 内联只读检查**：`.github/workflows/ci.yml` 内联只读检查/现有仓库脚本（依赖预算、unsafe、SPDX 头、许可证策略、负向样例、`cargo deny --all-features`、`cargo audit`）；GitHub Actions run 日志与导出日志作为外置证据（本次取证 run `50618365638`，main `6be4456`，CI success）。
  2. **外部发布脚本与外部证据归档**：由独立私有运维目录/仓库保存发布脚本（`release-check.sh`、`check-doc-consistency.sh`）、`evidence/`、`USER-SIGNOFF.tsv`、真实夹具 `fixtures/rust-rewrite-real/` 及 `SHA256SUMS.txt`/清单。外置留档形式建议：`<外部发布归档根>/scripts/`、`evidence/`、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/`、`SHA256SUMS.txt`（记录全部外置文件 SHA-256 与取证 run/commit），由运维目录版本控制或私有归档介质保管。 【外部历史】
- **仓库内引用方式**：仓库只保留对历史证据路径的引用并统一标记 `【外部历史】`；T-L04 §0.4/§9 与 `verification/T-VL01*.md` 已标明证据外置；不新增被裁定排除的文件（仓库内无 `scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`*.patch`、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/`）。

## 8. T-L04 事实刷新与 T-G18G 重扫入口

### 8.1 T-L04 刷新与“不判定发布、不要求签字”

- `docs/deliveries/T-L04/release-checklist.md` 顶部新增“2026-12-20 裁定刷新（T-G18R；重开冻结窗口）”显著区块；主表、§0.1、§0.4、§3、§6、§7、§8、§9、§9.1、文末 Context 均已对齐：
  - 事实基线：main `6be4456`；run `50618365638`；CI success；suites=74 / passed=519 / failed=0 / ignored=1；all-features 静态推导 528（CI run 仅默认特性 519）；
  - 当前发布结论：**本轮不判定发布**（不做发布判定、不要求签字；不写 PASS/FAIL 发布判定）；历史外部门禁记录仅留档、不纳管；
  - C2-09 托管 CI 改为 **PASS（托管 CI success；证据外置归档，不写入仓库）**；
  - S5-03 当前状态：**待定（保持私有；用户未定公开时点；本轮不要求签字）**；S5-01/02/04 标“本轮不要求签字（历史 PENDING）”；
  - §7 改为“仓库可见性变更预案与回滚（仅预案；当前私有，公开时点待定；本轮不执行）”；
  - §9 交付物/证据索引明确外部历史不纳管。
- 其他文件同步：`docs/rust-rewrite/license-provenance.md`、`docs/deliveries/T-L05/naming-consistency-report.md` 与 `verification/T-VL01*.md` 按 §4 同步；本报告 §4/§8 记录 T-L04 刷新口径。 【外部历史】

### 8.2 T-G18G 后续重扫入口

合并本分支后，由 T-G18G 按以下入口全量复扫并归档结果（不依赖被排除脚本）：

1. **路径引用与标记重扫**：在仓库根对全部 tracked `*.md`（61 个）与 `NOTICE` 按 §5.1 口径重跑，验证：范围前缀解析、`deliveries/<任务>/<文件>`→`docs/deliveries/...` 可修正项已为 0、剩余缺失均为 marked_external（除 T-G18 快照例外）、`unmarked_missing = 0`（剔除 T-G18 快照后）、裸目录/脚本行级扫描（`evidence/`、`deliveries/`、`T-L04/scripts/release-check.sh`、`T-L04/scripts/check-doc-consistency.sh`）未标 = 0（剔除 T-G18 快照后）、真实相对 Markdown 链接 broken=0； 【外部历史】
2. **本地路径/旧 ID 重扫**：`(?<![A-Za-z0-9_-])/(?:trae/shared|workspace)/|agv2_35be5[0-9a-f]{4}`，验证除 T-G18 快照原文外 0 命中；
3. **术语重扫**：按 §6.2 旧异名正则实测 `docs/rust-rewrite` 0 命中（`dsh-official-baseline.md` 术语映射表/历史称谓与关联文档行文已按现行规范改写，见 §11）；全范围命中仅余历史例外：T-L05 62 行、T-L04 5 行（历史规则/引文）、本报告 T-G18R 历史对照与 §6.2 正则示例、T-G18 历史快照 5 行；README/SECURITY/NOTICE 与 verification 0； 【外部历史】
4. **旧名/登记 ID 重扫**：`AIxue/DSH-DAO[-]memory` / `(?<!AIxue/)DSH-DAO[-]memory` 仅规则/作废声明/T-G18 快照语境；`registration39e154cab930f59df933c3a49482a4ee0ae82cf1` 在现行可维护文档中仅在 T-G18R 报告出现；T-G18 历史快照另有 grep 命令/表格引文（历史例外，未改原文），不写入 README/NOTICE；
5. **G18-13 事实**：确认 T-L04 仍为“本轮不判定发布”，无 PASS/FAIL 发布判定、无旧公开门措辞（`不[得可]公开|公[开]前|公[开]后`）；CI run `50618365638` / main `6be4456` / suites=74 / 519/0/1 与 all-features 528 口径。
6. 重扫发现的例外仅在报告中登记；不得修改 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 原文。

### 8.3 自检摘要（本报告提交前及 2026-12-20 复核修复后）

- `git status`：提交后工作区干净；`git log --oneline -6` 展示既有 cherry-pick、本分支提交与本次复核修复提交（复核自检明细与 `git diff --stat 0a401db..HEAD` 见 §10）。
- 旧 518/527 测试计数：无过时计数残留（除 T-G18 历史快照引文与 T-V18 校正说明中的“原 518/527”字样）；当前 519/528 与 `standalone.md` 一致。
- 旧共享盘/工作区绝对路径与旧共享 ID（正则 `(?<![A-Za-z0-9_-])/(?:trae/shared|workspace)/|agv2_35be5[0-9a-f]{4}`）：除 T-G18 历史快照原文外 0 残留（`local/workspace/host` 为产品默认 scope 值，未误改）。
- 旧异名（T-G18G 复核修复后实测）：`docs/rust-rewrite` 0；全范围仅余 T-L05（62 行）、T-L04（5 行，规则/历史引文）、本报告 T-G18R 历史对照（见 §6.2/§9.3）、T-G18 快照（5 行）；verification 0、README/SECURITY/NOTICE 0。
- **2026-12-20 T-G18G 复核修复自检**（仓库根执行）：`scan_paths.py` total 2230 occurrences / 405 distinct、missing 855/316、marked_missing 811、unmarked_missing 0（剔除 T-G18 快照；快照 44/25）；裸目录/脚本行级扫描 `evidence/`、`deliveries/`、`T-L04/scripts` 未标（剔除 T-G18 快照）均为 0；`scan_links.py` 125 条相对链接 broken=0；详见 §11。 【外部历史】
- 旧仓库名：`docs/deliveries/T-L05` 有效 0；仅 T-L04 规则/作废声明与 T-G18 快照引文。
- **2026-12-20 复核修复自检**：全部 tracked `*.md`（61 个）+ `NOTICE` 按独立验证规则复扫，排除 T-G18 快照后 `evidence/`、`deliveries/`、`T-L04/scripts` 未标均为 **0**；`unmarked_missing = 0`（剔除 T-G18 快照）；T-G18 快照例外命中 `evidence/` 13 行、`deliveries/` 12 行、`T-L04/scripts` 2 行；文件型路径扫描 after 指标见 §5.2。 【外部历史】
- **RES-01 复核**：T-L04 中 `0d22f0b1`/`48851` 仅出现在明确“历史（T-L02 v5）”语境；`7 个 crate 根`/`未覆盖 dao-migrate` 不再作为当前状态；当前 `SECURITY.md` 为 `da518a65…` / 53618B / 8 成员（含 `dao-migrate`）。
- 未运行 `cargo`；未新增/修改 Rust 代码或脚本；未改动被裁定排除的文件及 T-G18 历史快照原文。
- **T-G18G 复核修复轮**：本轮仅改文档（`*.md`），未运行 `cargo`；`docs/rust-rewrite/workspace-skeleton.md` 文档计数、5 份交付副本历史快照横幅、`SUPERSEDED.md` 实测哈希、`ledger-lifecycle.md` 阶段快照标注与术语/链序口径均为文档变更；`scan_paths.py`/`scan_links.py` 同口径实测见 §11。 【外部历史】

### 8.4 限制与说明

- **CI run 与测试事实来源**：run `50618365638`、main `6be4456`、CI success 与默认 `suites=74 / passed=519 / failed=0 / ignored=1` 采信用户/派单提供与既有文档（`docs/rust-rewrite/standalone.md`）；本沙箱无法独立查询私有仓库的 GitHub Actions（未登录），未运行 `cargo test`；all-features 528 为静态推导口径，未由该 run 单独实测。
- 历史外部脚本/证据不在仓库，无法在仓库内复跑；本报告对本仓库文档执行了路径/术语/本地路径/链接扫描并给出指标；T-G18 历史快照原文未改。
- **标记扫描口径限制**：独立验证的标记扫描覆盖全部 tracked `*.md` + `NOTICE`（不是仅 `docs/rust-rewrite/`、`verification/`），并包含裸目录名与脚本引用；它与文件型前缀路径扫描口径不同，两者数字在 §5.2 分列、不混用。T-G18 历史快照未标行继续作为已声明例外（裸目录/脚本行级：`evidence/` 13 行、`deliveries/` 12 行、`T-L04/scripts` 2 行；文件型缺失：44 occurrences / 25 distinct）。 【外部历史】
- 外部证据归档（脚本、`evidence/`、`USER-SIGNOFF.tsv`、真实夹具与 SHA256 清单）需按 §7 由外部私有运维目录/仓库保存；本报告不声称已在外部完成归档动作。 【外部历史】

---

## 9. 官方 DSH 对照面修正（2026-12-20 追加裁定）

### 9.1 官方事实输入（用户确认，作为权威输入）

- **官方仓库**：`deepseek-ai/deepseek-harness`（`https://github.com/deepseek-ai/deepseek-harness`），公开、非 fork、MIT，版权行 `Copyright (c) 2026 DeepSeek`；默认分支 `master`。
- **固定快照坐标**：HEAD `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`；最新 release tag `dsh-v0.3.0-rc.4`（2026-12-17）。固定版本原则：后续引用固定到该 tag 或 commit 并记录快照，不跟浮动 `master`（官方对照基线详见新增文档 `docs/rust-rewrite/dsh-official-baseline.md`）。
- **官方无 memory/vector 一等 TS 包**：`packages/` 与最早 tag 均无 memory/vector 一等 TS 包；npm `@deepseek-ai/dsh-memory`、`@deepseek-ai/dsh-vector` 均为 404；官方检索使用 SQLite FTS5 而非向量。
- **官方实际对照面**：
  - UI：`apps/web/`、`apps/desktop/`、`packages/client/`（67 个 `ui-*` 包）、`packages/extensions/ui-cordis/`；
  - MCP：`packages/mcp/mcp-{client,manager,resources,account}/`，另有 `packages/computer-use/cua-mcp/` 等；
  - 记忆：官方只有 `docs/user/guide/mcp-memory.md` 与默认关闭的第三方 MCP 示例，不是官方实现。 【外部历史】
- **记忆/向量 Rust 侧**：按现有基线自证，不再等待官方参照。

### 9.2 9 个 TS 包定性、依据与经理裁定

- **包清单**：T-C01 §1 已列明 9 个包为 `dao-memory-store`、`dao-memory-cold`、`dao-substrate`、`dao-memory`、`dao-bundle`、`dao-agent-bundle`、`client-ui-dao-memory`、`dao-memory-mcp`、`dao-tier-b-preview`。
- **出处判断**：T-B03 已证明该 9 个包全部 **ABSENT** 于官方仓库；该历史快照压缩包 MANIFEST 记录的源 commit `f021872327827989da576a8d7e58def98444ec55` 在公开仓库不可达。
- **经理裁定**：该 9 个包为**历史非官方 TS 包快照（9 个 TS 包）**（来源不可核验、非官方公开仓库）；不得再称旧称或视为官方参照，不再据此排期新任务；既有由它们导出的契约保留为**历史契约输入**，并在文档中如实标注历史非官方来源。

### 9.3 术语映射（现行；取代 §6.2 旧方案）

| 语境 | 被取代的旧术语（仅历史引用） | 现行规范术语 |
|---|---|---|
| 9 包整体 | 参照本体；9 个 TS 参照包（参照本体）；9 个 TS 参照包 | **历史非官方 TS 包快照**（需要数量时写“历史非官方 TS 包快照（9 个 TS 包）”） |
| 单个包 | 参照包 `<pkg>` | **历史非官方 TS 包 `<pkg>`** |
| 压缩包 | 参照本体压缩包 | **历史非官方 TS 包快照压缩包** |

- 旧术语不得再作为现行规范术语；历史报告/旧规则必须引用旧名时保留原文并标注“历史口径，已被 2026-12-20 官方基线修正取代”（T-L05 顶部、T-L04 §5、本报告 §6.2 已标注）。
- 未误改“官方公开基线/公开仓库/deepseek-harness”等合法语境。

### 9.4 新增文档与 README / T-L04 同步

- 新增权威说明文档 `docs/rust-rewrite/dsh-official-baseline.md`：记录官方仓库坐标/许可/固定快照、官方实际对照面、官方无 memory/vector 一等 TS 包与 SQLite FTS5 事实、9 包清单/出处判断/经理裁定、新旧术语映射、记忆/向量 Rust 侧自证与 T-I19/T-I20/T-I21 按官方 UI/MCP 排期。
- `README.md`：详细说明与目录树文档计数由“共 14 篇”改为“共 15 篇”，新增 `dsh-official-baseline.md` 条目，并补充官方对照基线与历史快照边界摘要；后续任务落点改为按官方 UI/MCP 对照面排期。
- `docs/deliveries/T-L04/release-checklist.md`：主表“口径”行与 §5 统一口径改为引用 `docs/rust-rewrite/dsh-official-baseline.md` 的新术语与最新事实（官方无 memory/vector 一等 TS 包；记忆/向量自证）；§5.1/§5.2/§5.4 与 §8 将 D4-01 旧术语扫描规则与 274 行等历史数字标注为历史规则/历史取证，注明“历史口径已按 2026-12-20 官方基线修正调整”；“本轮不判定发布、不要求签字/当前私有/公开时点待定”口径未改。
- `docs/deliveries/T-L05/naming-consistency-report.md`：历史原文保留，顶部新增“历史口径，已被 2026-12-20 官方基线修正取代”说明。
- `NOTICE`、`docs/rust-rewrite/*.md`、`docs/deliveries/*.md`、`verification/*.md`、`governance/*.md`（T-G18 历史治理快照除外）中可由语境无歧义替换的旧术语已统一改为新术语；`governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 原文未改；Rust 源码未改（仅文档范围）。

### 9.5 替换前后计数

- **口径**：统计范围仅 Markdown 与 `NOTICE`；`*` 为文件数/行数/出现次数。
- **before**（`0b93d78`，上一轮术语统一后状态）：
  - 全范围合计：`参照本体` 38 文件 / 342 行 / 439 次；`参照包` 16 文件 / 95 行 / 125 次；`9 个 TS 参照包` 11 文件 / 48 行 / 61 次；新术语“历史非官方 TS 包快照/历史非官方 TS 包”均为 0。
  - 分目录：`docs/rust-rewrite` `参照本体` 14/89/101、`参照包` 5/19/21；`docs/deliveries` `参照本体` 15/207/286、`参照包` 7/61/88；`governance` `参照本体` 7/41/46、`参照包` 2/8/8；`verification` `参照本体` 2/5/6、`参照包` 1/2/2；根文件（README/SECURITY/NOTICE）`参照本体` 0、`参照包` 1/5/6。
- **after**（`96cf09e` + 本报告补充提交后实测）：
  - `docs/rust-rewrite`：`参照本体` **0/0/0**、`参照包` **0/0/0**、`9 个 TS 参照包` **0/0/0**；新术语 `历史非官方 TS 包快照` 与 `历史非官方 TS 包`（含包含关系）已落地。
  - 全范围：`参照本体` 与 `参照包` 残留仅位于历史引用/历史规则说明文件：`docs/deliveries/T-L05/naming-consistency-report.md`（顶部已标注历史口径）、`docs/deliveries/T-L04/release-checklist.md`（§5.1 历史外部脚本/规则原文，已标注历史口径）、`docs/deliveries/T-G18R/T-G18R-fix-report.md`（本节 9.3 与 §6.2 历史对照，已标注历史口径）、`governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`（历史治理快照原文，按要求未改）；`verification/`、`README.md`、`SECURITY.md`、`NOTICE` 为 0。
  - after 精确计数：旧术语三类合计 4 文件 / 59 行 / 109 次（T-L05 40 行/78 次、T-G18R 15 行/27 次、T-L04 2 行/2 次、T-G18 2 行/2 次）；新术语两类合计 `历史非官方 TS 包快照` 41 文件 / 330 行 / 406 次、`历史非官方 TS 包`（含前者包含关系）41 文件 / 345 行 / 433 次。

### 9.6 G18-15 口径变更与状态

- **G18-15 原口径**（“参照本体/参照包/9 个 TS 参照包（参照本体）”）已被本次 2026-12-20 官方基线修正取代；G18-15 仍记为“已覆盖（文档层）”，但“已覆盖”仅指文档层修改已落地，不宣称独立验证通过。
- 保留 G18-03/07/09/10/11/13/14 的全部既有结果与限制说明；本轮未改 `governance/T-G18/` 原文、未运行 `cargo`、未修改 Rust 代码、未推送、未切分支、未改 `main`。
- 后续 T-I19/T-I20/T-I21 参照面按官方 UI/MCP 排期；记忆/向量按现有 Rust 基线自证；不再据历史非官方 TS 包快照排期新任务。

## 10. 2026-12-20 复核修复记录（独立验证 FAIL 项关闭）

- **新提交**：本次新增提交 `docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）`（基于 `0a401db`；未 amend 既有提交、未切分支、未 push、未合并/改 `main`；仅改文档/配置，未改 Rust 代码与脚本，未改 T-G18 历史快照原文）。
- **G18-09 标记补齐（唯一阻塞项）**：
  - 范围：全部 tracked `*.md`（61 个）+ `NOTICE`；独立验证规则覆盖裸目录名 `evidence/`、`deliveries/` 与 `T-L04/scripts/release-check.sh`、`T-L04/scripts/check-doc-consistency.sh`；行级含 `【外部历史】` 或处于“开围栏行或其上一非空行含 `【外部历史】`”的围栏块内视为已标。 【外部历史】
  - `0a401db` 实测未标（排除 T-G18 快照）：`evidence/` 41 行、`deliveries/` 28 行、`T-L04/scripts` 2 行；本次逐行补齐（普通正文行尾、表格最后单元格、围栏内 shell/Python 行尾注释或开围栏行标记），`README.md` 目录树中 `deliveries/` 误命中改写为 `deliveries（docs 内归档，非仓库根目录）`。 【外部历史】
  - 复核后：排除 T-G18 快照，`evidence/`、`deliveries/`、`T-L04/scripts` 未标均 = **0**；`unmarked_missing = 0`；T-G18 快照例外未改动，继续为 `evidence/` 13 行、`deliveries/` 12 行、`T-L04/scripts` 2 行未标（文件型缺失 44 occurrences / 25 distinct，口径不同分列）。 【外部历史】
- **报告口径更正（RES-02 关闭）**：tracked `*.md` 数量由 60 更正为实测 **61**；§5.1 补充全部 tracked `*.md` + `NOTICE` 的标记扫描范围、裸目录/脚本正则与围栏判定规则、T-G18 快照例外；§5.2 采纳独立复核 `0a401db` 文件型路径扫描数字（2147/406、缺失 856/317、marked 809）并分列本次实测 after 指标；§8.3/§8.4 同步自检与限制说明。
- **RES-01 关闭（T-L04 SECURITY.md 当前快照刷新）**：`docs/deliveries/T-L04/release-checklist.md` 中“当前取件快照/当前 SECURITY.md/当前状态”统一刷新为实测 `da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / 53618B / 8 个成员 crate 根（含 `dao-migrate`），并注明校验命令 `sha256sum SECURITY.md`、`wc -c SECURITY.md`；历史 T-L02 v5 记录（`0d22f0b1…` / 48851B / 7 个 crate 根 / 159 处引用 bad=0）逐项标注“历史时点”，不再作为当前状态；未虚构新引用计数，引用行号以当前 `SECURITY.md` 为准。

---

## 11. 2026-12-20 T-G18G 复核修复记录

- **本轮提交**：新增提交（基于 `cc33633`；提交信息 `docs: 按 T-G18G 复扫修复文档漂移与历史快照口径`；未 amend 既有提交、未切分支、未 push、未合并/改 `main`；仅改 `*.md` 文档，未改 Rust 代码/脚本，未改 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 原文）。
- **输入**：T-G18G 重扫报告（`T-G18G-rescan-report.md`，结论 CONDITIONAL：原 15 条 14 CLOSED、G18-04 PARTIAL；新增 T-G18G-01…08）。
- **逐条处置**：
  1. **T-G18G-01（已修复）**：`docs/rust-rewrite/workspace-skeleton.md:100,104` 文档计数由 14 份/14 篇改为 15 份/15 篇，清单补齐 `dsh-official-baseline.md`，与 `README.md` 一致。
  2. **T-G18G-02 + G18-04 PARTIAL（已关闭，待 T-G18G 复扫）**：
     - 按经理裁定不删除交付副本，5 份同名交付副本顶部（标题后、表格前）统一加“历史快照声明（2026-12-20 T-G18G 复核修复）”横幅，明确历史快照不再维护并指向当前权威 `docs/rust-rewrite/<同名文档>`；
     - `docs/deliveries/T-I11/workspace-skeleton.md`：横幅说明 4 成员/31 外部/35 包为 T-I11 阶段值，当前 8 成员/68 包（8+60）/`gathered_crates=43` 见 `docs/rust-rewrite/workspace-skeleton.md`；`:8` 自称“权威副本…逐字节一致”改为当前权威 `docs/rust-rewrite/workspace-skeleton.md`、本文件为历史副本不再逐字节一致；
     - `docs/deliveries/T-I11/ledger-format.md`：横幅说明 `workspace_members=4` 等为 T-I11 阶段值；§7 标题与“31 包全量明细/唯一权威明细”改为“T-I11 交付时点快照（31 包）；非当前权威；当前 60 包明细见 docs/rust-rewrite/ledger-format.md §7（机器权威 Cargo.lock + CI 输出）”；
     - `docs/deliveries/T-I16/config-extensions.md`：横幅统一说明“待登记”为交付时点状态；`### 4.1 待登记清单（…）` 改为“交付时点待登记清单（…；2026-12-20 已登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.2，当前权威见 docs/rust-rewrite/config-extensions.md）”，历史表格保留；
     - `docs/deliveries/T-I22/ledger-lifecycle.md`：横幅统一说明“待裁定”为交付时点状态；`## 7. 错误码与待裁定清单` 改为“错误码与交付时点待裁定清单（2026-12-20 已裁定/登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.1，当前权威见 docs/rust-rewrite/ledger-lifecycle.md）”；§7.2 表前新增“下表状态列为 T-I22 交付时点记录；当前登记状态见 docs/deliveries/T-C01/contract-baseline.md §6.6.1”；
     - `docs/deliveries/T-I25/mcp-tools.md`：顶部横幅指向 `docs/rust-rewrite/mcp-tools.md`，基线链补当前指针与交付时点说明；
     - 不新增 `docs/rust-rewrite/` 下的 `contract-baseline.md` 镜像（单一权威保留 `docs/deliveries/T-C01/contract-baseline.md`）；`docs/rust-rewrite/config-extensions.md`（250/252/528/529）与 `docs/rust-rewrite/ledger-lifecycle.md`（29/148/226/227/262）中 `T-C01 §6.6.x` 简称统一为全路径 `docs/deliveries/T-C01/contract-baseline.md §6.6.x`（历史快照原文不改）。
  3. **T-G18G-03（已修复）**：改写 `docs/deliveries/T-I10/SUPERSEDED.md`：当前权威为 `docs/rust-rewrite/workspace-skeleton.md`（8 成员基线）；T-I11 交付副本为历史快照（加横幅后与当前权威不再逐字节一致）；更新实测值（T-I11 交付时点历史副本，T-G18G 修复后实测）：`workspace-skeleton.md` 36829B / `f9d88b4a052367cc4e3e17e8a4f669f105d943b4eba434db87c732cdd06465f5`、`ledger-format.md` 45689B / `4613c9fb49e4b7a8c2e2831675844161981341e64347fbe244639d0cb530927f`；消除旧失效哈希与逐字节一致断言，历史作废哈希列表保留；末尾事实指针改为 `docs/rust-rewrite/workspace-skeleton.md` 与当前 CI 输出。
  4. **T-G18G-04（已修复）**：`docs/rust-rewrite/ledger-lifecycle.md` 顶部新增“历史阶段快照声明”横幅（4 成员/31 外部/52 passed 为 T-I22 阶段值；当前 8 成员基线 68 包 = 8+60、74 suites / 519 passed / 0 failed / 1 ignored、all-features 静态推导 528 见 `docs/rust-rewrite/workspace-skeleton.md`、`docs/rust-rewrite/standalone.md`）；`:30` 改为当前权威指针口径；§7、§8、§9.1、§9.3、§10 标题标注“T-I22 阶段快照”。
  5. **T-G18G-05（已修复）**：`docs/deliveries/T-L04/release-checklist.md:397,492` 改为历史时点（T-L04 冻结时）2 处命中记录 + **当前 tracked 仓库有效旧仓库名残留 0**（T-L05 报告 `:245` 现为术语映射行不含旧名；`T-L05-*.patch` 按 G18-09 外置不在仓库；旧名仅余 T-L04 规则/作废声明与 T-G18 快照）；历史 D4-04 FAIL 仅作历史时点存档、不构成当前判定；两行保留 `【外部历史】`。
  6. **T-G18G-06/07（已修复）**：`docs/rust-rewrite/dsh-official-baseline.md:80` 改为“整体（9 个 TS 包）”；`:84` 改为不含旧异名的表述（“禁止再以上一轮旧称谓作为现行规范术语指代这 9 个 TS 包；旧称谓仅保留在历史治理报告中”）；`:105` 改为“T-C01 契约基线 §1（历史非官方 TS 包快照清单，9 个 TS 包）”；`docs/rust-rewrite` 旧异名正则命中 0。§8.2 两条口径按实测修正（术语 0 命中与例外清单；新登记 ID 在现行可维护文档中仅本报告出现、T-G18 快照另有 grep 命令/表格引文）。
  7. **T-G18G-08（已修复）**：`docs/rust-rewrite/mcp-tools.md:6` 基线链补“本行为 T-I25 补丁应用基线，止于 T-I24；当前 8 成员发布链见 `license-provenance.md` 基线起点”；`:56` 表头 `TS 参照` 改为 `历史非官方 TS 包快照`（全文件无其它 `TS 参照` 简写）；T-I25 交付副本加历史快照横幅并对齐基线链当前指针。
- **验证（2026-12-20，仓库根，只读）**：
  - `python3 <T-G18G>/evidence/scan_paths.py`：`files_scanned 62 md 61 plus_NOTICE 1`；`total_refs_occurrences 2230 distinct 405`；`missing_occurrences 855 distinct 316`；`marked_missing_occurrences 811`；`snapshot_unmarked_missing_occurrences 44 distinct 25`；`unmarked_missing_occurrences 0 distinct 0`；裸目录/脚本行级扫描 `evidence/`、`deliveries/`、`T-L04/scripts` 未标（剔除快照）均 0，快照例外 13 / 12 / 2 行。 【外部历史】
  - `python3 <T-G18G>/evidence/scan_links.py`：`total_relative_links 125 broken 0`。
  - 独立同口径裸目录/脚本扫描（全部 tracked `*.md` 61 个 + `NOTICE`；排除 T-G18 快照）：`evidence/`、`deliveries/`、`T-L04/scripts` 未标均为 0。 【外部历史】
  - 复核：`docs/rust-rewrite` 旧异名正则 0 命中（全范围例外仅 T-L05 62 行、T-L04 5 行、T-G18R 6 行历史对照、T-G18 快照 5 行）；`docs/rust-rewrite` 含 `14 份|14 篇|当前 14` 0；T-L04 无“当前 2 命中/待 T-L05 清理”；`SUPERSEDED` 无旧失效哈希与逐字节一致断言；`ledger-lifecycle` 已标历史阶段快照；`mcp-tools` 链序已补；5 份交付副本均有历史快照横幅。
