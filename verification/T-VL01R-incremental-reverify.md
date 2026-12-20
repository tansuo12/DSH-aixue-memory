# T-VL01R 增量复核：新冻结快照（T-L01/T-L02 终改 + T-L04 刷新）

> 历史验证结论说明（2026-12-20 T-G18R）：本报告为历史独立验证快照，其判定、哈希与证据记录按当时快照保留；按 2026-12-20 用户裁定，当前仓库为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。

| 项 | 值 |
|---|---|
| 任务 | T-VL01R 增量复核（不整轮重来；只读核验） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 取件时点 | 10:39:16 复制到 `<历史工作区>/tvl01rR/snapshot`（677 文件，逐文件 SHA-256 清单）；结束校验 10:44:10 |
| 比对基线 | 上一轮冻结快照 `<历史工作区>/tvl01r/snapshot`（`verification/T-VL01R-license-release-reverify.md`） |
| 冻结件哈希（取件/结束均匹配） | T-L01 主 `0de9b95dac5fa880f6118c3ced273858f5ea52007945529f63155b8fba1cbece` / 44038B；T-L01 manifest `f26f743b…` / 1998B（不变）；T-L02 补丁 `fc8a3be1c0e67a2d4484da893fabdb5624e3577a16f945d27c9d4f37b3e6249f` / 47218B；`SECURITY.md` `5e446a53f4d28193c8854d97b88b9c75d7a2d181a55961839dc5cb1c2229b502` / 46843B；T-L03 `019cea4b…` / 110932B（不变）；T-I12 `f67907e8…`（不变）；T-I14 `650d533f…`（不变） |
| T-L04 取件记录哈希 | `release-checklist.md`=`6ac284159327bf741e87d60a52c405565fc689280e8f762bf1cfc2b1d59e303b` / 49256B；`release-check.sh`=`d52481a7b99d4783bdce113942955868925d965360f731d90db3b5e5237d857a` / 41187B；`check-doc-consistency.sh`=`906da167…` / 5984B（不变） |
| 附加实测 | 应用后 `NOTICE`=`7a4e2b8d18a88b81fd2504aa5720f5a0376d9d95d5c355fe8207948c12e14778` / **4297B**（与派单一致） |
| 证据目录 | `verification/T-VL01R-incremental-evidence/`（同步 `<历史工作区>/verification/T-VL01R-incremental-evidence/`） 【外部历史】 |
| 快照状态 | **冻结件无漂移**（10 件新旧/取件结束一致，`cmp=0`）；取件后 live 仅出现非冻结 `T-V23` 新增文件（不影响本判定，见 F-04） |

## 0. 增量结论

- **增量复核：PASS**（新冻结件、两处修复、T-L04 刷新的复核点均通过；链正逆 10 步全 0；冻结件无漂移）。
- **Low 关闭情况**：
  - **F-01 已关闭**：`SECURITY.md` 两处 `Cargo.toml` 引用均为 `12–15`，内容为 `[dependencies]` 三依赖；引用全查通过。
  - **F-02 已关闭**：NOTICE 明确出现「派生部分（derived work）」；两时点、BSD-3 全文/版权行、不隶属/不背书、不主张官方认可全部保留；provenance 无弱化派生关系的残句。
  - **F-03 未关闭**：`T-L03/report.md` 哈希与上一轮完全相同（`0796d3bf…`），仍保留旧 T-I14 `85833e00…` 与旧 T-L01 46 源文件冲突注记（未随新快照更新）。
  - **新增 F-06（Low）**：`T-L02/T-L02-security-report.md` 第 33、140 行仍写旧 T-L01 主补丁哈希 `3808da26…`（应为 `0de9b95d…`）。
- 因此**不满足“三项 Low 均可关闭”的前置条件**，不能给出该条件下的“三项 Low 均可关闭”声明；但就实质性判定而言：**许可与发布工件在冻结快照上仍为 PASS；发布门仍为 FAIL（用户侧事项 + 文档一致性门 D4 264/108）**，与上一轮结论一致。
- 本沙箱仍无 `gcc`/`make`：`release-check.sh` 复跑的 3 条环境性 FAIL（C2-04/C2-12/C2-07）照旧标注，167/215 未独立重跑。

## 1. 取件与旧件差异面

### 1.1 冻结件哈希与清单

- 冻结件哈希逐一匹配（见上表）；`NOTICE` 应用后 `7a4e2b8d…` / 4297B 匹配派单。
- 各交付 `SHA256SUMS.txt` 全部 exit 0：T-L01(29)、T-L02(14)、T-L03(48)、T-L04(29)、T-I10/I11/I22/I12/I14/I16 全 OK；T-I13(42) 亦 OK。
- `FILES.tsv` 复算 0 坏行：T-L01 29/29、T-L02 14/14、T-L03 48/48、T-L04 29/29、T-I13 41/41、其余链上交付全 OK。
- T-L01 主补丁仍为 5 个新增文件：`NOTICE`、`docs/rust-rewrite/license-provenance.md`、两份 license、`scripts/check-license-registry.py`。
- 证据：`01-manifests-chain.log`、`05-diff-surface.log`。

### 1.2 新旧冻结件差异面（与派单预期一致）

| 文件 | 旧 → 新 | 变更内容 |
|---|---|---|
| T-L01 主补丁 | `3808da26…`/43827B → `0de9b95d…`/44038B | 仅 `NOTICE` 来源声明改为「包含基于 DSH 的派生部分（derived work），以 Rust 重写实现」+ `license-provenance.md` §1/§A-01 两处同步改为派生表述；两份 license 与 `check-license-registry.py` 逐字节未变 |
| T-L01 manifest | `f26f743b…` 不变 | 无 |
| T-L02 补丁 / `SECURITY.md` | `9041de67…`/`a2801ef9…` → `fc8a3be1…`/`5e446a53…` | 仅新增两阶段擦除/迁移不自动 purge/备份导出冷库明文范围披露（§7.2/§8/§11/§12/§14）；`Cargo.toml` 两处 `10–13→12–15`；其余内容不变 |
| T-L03 / T-I12 / T-I14 | 哈希不变 | T-L03 report 亦未变（F-03） |
| T-L04 检查单 / `release-check.sh` | → `6ac28415…`/`d52481a7…` | 哈希常量更新为 T-L01 `0de9b95d`、T-L02 `fc8a3be1`、`SECURITY` `5e446a53`；文档计数 258/101→264/108；证明两处终改已落地 |
| T-L04 `check-doc-consistency.sh` | 不变 | — |
| T-L02 report / evidence | 更新为 v4 | 记录两阶段披露与 `refs_checked=150`；但 report 第 33/140 行残留旧 T-L01 哈希 `3808da26`（F-06） |

**应用树 diff（旧链 vs 新链）**：仅 3 个文件不同——`NOTICE`、`docs/rust-rewrite/license-provenance.md`、`SECURITY.md`；完全符合预期差异面。证据：`05-diff-surface.log`、`03c-ref-delta.log`。

## 2. NOTICE 新文本与 provenance

- NOTICE 全文断言（均通过）：
  - 「派生部分（derived work）」「以 Rust 重写实现」「相关派生内容保留上游版权与许可声明」——**存在**；
  - MIT 时点：`9e7a095…`、`0.3.0-rc.4`、`22a53e17…`、历史非官方 TS 包快照（9 个 TS 包）均 MIT ——保留；
  - BSD-3 时点：`b67e81ac…`、`2026-06-10`、`Copyright (c) 2026, DeepSeek`；MIT 切换 `c905c469…`、`2026-08-13` ——保留；
  - `licenses/DSH-MIT.txt`、`licenses/DSH-BSD-3-Clause.txt` 指向；BSD-3 全文/三条款/版权行、MIT 全文/版权行 ——均存在；
  - 「不隶属」「不主张任何官方认可或官方背书」「not affiliated with, endorsed by, or sponsored by」——全部保留。
- provenance：弱化派生关系检索（独立 Rust 重写/不构成派生/非派生/not derived/仅行为参照等）无命中；§1 与 A-01 均已改为「派生部分（derived work）」；命中“仅参照/未复制”的仅为 A-03/A-04/A-06 关于 vendor/历史非官方 TS 包与外部依赖，不是 DSH 派生关系弱化。
- 许可门禁：`check-license-registry.py` exit **0**（RESULT=PASS）；`check-spdx-headers.py` exit **0**（95/95）；`check-license-policy.py` exit **0**（37 包）；23 个派生头 4 行仍完整（`derived_header_bad=0`，cold 14 + ledger 9）；两份上游许可 SHA-256 未变（BSD `016b90d0…`、MIT `ebb4f099…`）。
- 证据：`02-notice-provenance-license.log`。

## 3. `SECURITY.md` 两阶段擦除披露与引用复算

### 3.1 两阶段事实逐条核对（23/23 检查通过）

| 事实 | 代码/契约证据 | 结论 |
|---|---|---|
| Phase 1 仅写无正文规则、保留 revision 正文与 alias | `store.rs:1567-1583` `apply_erasure` 仅 `upsert_erasure`；`erasure.rs:99-216` `mark_erasure` 仅 upsert rule/root status+receipt，无 revision/alias 删除；`store.rs:851-879` `read_memory` 命中 `erased()` 返回 `not_found` 而非删除 | 一致 |
| memory/scope 规则与 source 规则隐藏路径 | `store.rs:802-811` `erased()` 查 Memory+Scope；`store.rs:973-988` `check_source_erasure()` 查 SourceFingerprint+Scope；`read_memory` 返回 `MEMORY_NOT_FOUND` | 一致 |
| Phase 2 `purge_erasure` 单事务物理删除 revision 链、级联删孤儿 alias、写无正文 tombstone、receipt=purged、不可重复/回滚 | `erasure.rs:304-350`、`:448-469`（tombstone `__ledger_purged__`/`erased`/`text=""`/`sha256:purged`）、`:496-537`（`DELETE FROM revisions`、`DELETE FROM aliases`）；重复 purge 返回 `LEDGER_PURGE_ALREADY_COMPLETED` | 一致 |
| 迁移不自动 purge | T-I13 补丁无任何 `.mark_erasure(`/`.purge_erasure(` 运行时调用（call_lines=0）；`T-I13/migration.md` §5/§7/§9 明确「只迁移规则与记录，不会自动调用 mark_erasure/purge_erasure」 | 一致 |
| 备份 / `legacy-preserved/` / `export` 旧格式 JSON / `cold.sqlite` / 冷索引仍含明文 | `migration.md` §5/§7/§9：`legacy-preserved/` 字节原样保留；`export` 产物 `ledger/ledger.json` 与 `cold/cold.sqlite`；SECURITY §4.1/§7/§8/§15.2 覆盖面一致 | 一致 |
| 敏感数据处理要求 | SECURITY §8 要求访问控制/卷级加密/安全删除/轮换；与 T-I13 §9 F-03 一致 | 一致 |
| `Cargo.toml` 两处引用 | §4.3 链接 `第 12–15 行`、§14 `Cargo.toml:12-15`；实际第 12 行 `[dependencies]`、13–15 为 3 个直接依赖；无旧 `10–13` 残留 | 一致 |

### 3.2 引用复算与行号

- 独立脚本全量复算：`refs_checked=154 bad=0`（exit 0；文件存在、范围合法、端点非空）。
- 与 T-L02 自述 `refs_checked=150` 差异：v3 基线 138 → v4 150（+12 新引用）；本报告同一口径为 v3 142 → v4 154（+12），多出的 4 处是上一轮已说明的 3 处 `dao-config` 引用 + 1 处隐式测试引用（`cold_store_fixtures.rs:415-422`），均为有效引用。
- 引用增量（相对上一轮 142）：新增 `Cargo.toml:12-15` ×2（替换 `10-13` ×2）、`erasure.rs:99-216` ×3、`erasure.rs:304-350` ×2、`store.rs:851-879` ×4、`store.rs:1567-1583` ×3；删除 `Cargo.toml:10-13` ×2。
- 内容锚点：T-L02 `line-ref-audit.log` 的 92 个 `exact=True` 映射全部匹配（mismatches=0）；`new-v4-refs-audit.log` 4 个新增唯一引用全部匹配（含 `Cargo.toml:12-15` 首行 `[dependencies]`）。
- 证据：`03a-security-refs.log`、`03b-security-v4-facts.log`、`03c-ref-delta.log`。

## 4. T-L04 旧哈希与脚本复跑

### 4.1 旧哈希 grep（自跑）

- **T-L04 目录（含 `evidence/`，13 个旧哈希模式）全部 0 命中**：`eb5e76cc`、`3808da26`、`43d98031`、`3d7bf4dd`、`1c6ddf61`、`e33e5387`、`a2801ef9`、`9041de67`、`b98470f1`、`35104ba8`、`85833e00`、`3cfe58e6`、`c5e73ea6` → hits=0。当前新哈希在 T-L04 文档/脚本/证据中命中齐全。 【外部历史】
- **仓库级（排除 evidence 与 patch）并非零命中**（供追责/清理）：
  - `T-L02/T-L02-security-report.md:33,140` → 旧 T-L01 `3808da26…`（**新增 F-06 Low**）；
  - `T-L03/report.md:10,78,142,241,260,261` → 旧 T-I14 `85833e00…` 与旧 T-L01 46 源文件冲突注记（**F-03 仍未关闭**，T-L03 报告未变）；
  - `T-L05/naming-consistency-report.md` 历史旧哈希（F-05 Info，历史报告）；
  - `T-I23/vectors-embedding.md:7,221` 旧 T-I14 `85833e00…`（非冻结新交付、不在 10 步发布链，Info/范围外）。
- 证据：`04c-oldhash-grep.log`。

### 4.2 `check-doc-consistency.sh` 原样复跑（exit 1）

```text
scanned_markdown_files=33
doc_term_hard_fail=264  (unique 261; ts_phrase_variant=4, legacy_alias=260)
doc_path_hard_fail=108  (exceptions=1 Windows staging)
doc_readability_advisory=86
DOC_CONSISTENCY=FAIL
```

与刷新后的 T-L04 文档 **264/108/86 完全一致**（文档 §5.4 新增贡献分解亦与本次实测一致：256+7+1=264、97+7+3+1=108；新增来源 T-I13/T-I15/T-I23 等）。

### 4.3 `release-check.sh` 原样复跑（exit 1）

| 项 | 文档记载 | 本次复跑 | 说明 |
|---|---|---|---|
| L1-01～L1-08（门①） | PASS | **全部 PASS** | `GATE_LICENSE=PASS`；NOTICE 派生/不背书、registry、policy、负向证明、SECURITY sha 均通过 |
| C2-01 | PASS | PASS | 工具链齐；`gcc`/`make` 仍 NOT_FOUND |
| C2-02 / C2-03 | PASS | **PASS** | 不含/含 T-I14 链 `base/no-ti14`、`STRICT_CHAIN_EXIT=0` |
| C2-04 / C2-12 | PASS（215/167） | **FAIL（环境）** | `verify_exit=101`，`linker cc not found`；无 gcc |
| C2-05 / C2-06 | PASS | **PASS** | 37 包策略、7 copyleft + MIT 正对照 |
| C2-07 | PASS | **FAIL（环境）** | 因 verify 中断缺日志；独立运行 `cargo deny --offline` exit0、`cargo audit` exit0（37 deps） |
| C2-08 / C2-10 / C2-11 | PASS | **PASS** | CI 接线/泄露/registry 均通过 |
| C2-09 | NOT_RUN | NOT_RUN | — |
| D4-01 / D4-02 / D4-03 / D4-04 | FAIL 264 / FAIL 108 / INFO 86 / PASS | **一致** | — |
| U3-01～03 / S5-01～04 | NOT_RUN / L2 / NOT_RUN；PENDING×4 | **一致** | — |

```text
文档记载：SUMMARY PASS=20 FAIL=2 NOT_RUN=3 L2=1 PENDING=4 INFO=1
本次复跑：SUMMARY PASS=17 FAIL=5 NOT_RUN=3 L2=1 PENDING=4 INFO=1
差异恰为 3 项无 gcc 环境性 FAIL：C2-04、C2-12、C2-07
GATE_LICENSE=PASS  GATE_CI=FAIL  GATE_DOCS=FAIL  GATE_USER=FAIL  GATE_SIGNOFF=FAIL  RELEASE_GATE=FAIL（exit=1）
```

- `results.tsv` diff 仅这 3 行；`BASELINE_SHA_EXIT=0`；所有新哈希 expected/actual 匹配，无旧哈希冲突。
- 独立非编译门禁：`check-deps.py` exit0、`check-unsafe.sh` exit0、`cargo deny --offline` exit0、`cargo audit` exit0（扫描 37 deps）。
- 证据：`04a-check-doc-consistency.log/.exit`、`04b-release-check-rerun.log/.exit`、`release-check-rerun/`、`04d-independent-gates.log`、`04e-results-comparison.log`。

## 5. 链正向/逆向与冻结件漂移

- 新冻结链 10 步（T-I10→I11→I22→T-I12→T-I16→T-L03 v3→T-I14→T-L02→T-L01 主→manifest）：
  - 正向每步 `git apply --check`/`git apply` **全 0**，`FORWARD_ALL_EXIT=0`，应用后 130 文件；
  - 逆向 10→1 每步 check/apply **全 0**，`REVERSE_ALL_EXIT=0`，`REMAINING_FILES=0`。
- 冻结件无漂移：本地快照 677 文件 `sha256sum -c` exit 0；10 件冻结件在取件（10:39）与结束（10:44:10）哈希一致，与派单哈希一致。
- 取件后 live 仅出现非冻结 `T-V23` 新增（`T-V23-vectors-verify.md` 与 evidence），不影响冻结件与本次判定。
- 证据：`01-manifests-chain.log`、`06-final-integrity.log`。

## 6. 发现分级与关闭状态

| ID | 级别 | 归属 | 状态 | 发现 / 说明 | 处置建议 |
|---|---|---|---|---|---|
| F-01 | Low | T-L02 | **CLOSED** | `Cargo.toml` 两处 10–13→12–15；154/154 引用范围有效、92+4 内容锚点全通过 | 无 |
| F-02 | Low | T-L01 | **CLOSED** | NOTICE 明确「派生部分（derived work）」；两时点/BSD-3/不背书全保留；provenance 无弱化残句 | 无 |
| F-03 | Low/历史 | T-L03 | **OPEN** | `T-L03/report.md` 未变（`0796d3bf…`），仍保留旧 T-I14 `85833e00…` 与旧 T-L01 46 源文件冲突注记；不影响当前链/哈希（T-L04 §1.2 已加注） | 由 T-L03 Owner 标注历史/清理或 T-L04 持久澄清 |
| F-04 | Info/流程 | 共享盘 | INFO | 取件后非冻结新增 `T-V23`（另有此前已存在的 T-I15/T-I23/T-V13 等），冻结件未变 | 若纳入发布范围，重新冻结并重跑 |
| F-05 | Info | T-L05 | INFO | `naming-consistency-report.md` 仍引用旧哈希（历史报告，被文档门排除） | 历史标注或刷新 |
| F-06 | **Low（新增）** | T-L02 | **OPEN** | `T-L02-security-report.md` 第 33、140 行仍写旧 T-L01 主哈希 `3808da26…`（应为 `0de9b95d…`）；T-L02 补丁/`SECURITY.md` 本身正确，仅报告正文残留 | T-L02 Owner 修正两处哈希 |

**未覆盖/环境限制**：无 `gcc`/`make`，未独立重跑 `cargo test`/`verify.sh`，167/215 仅作结构对照（不采信实现者日志）；C2-04/C2-12/C2-07 环境性 FAIL 照旧；C2-09/Windows/真实夹具/DSH 宿主/S5 签字维持原状；T-I13/T-I15/T-I23/T-V23 等非冻结内容未纳入本增量判定。

## 7. 关闭结论

- 增量复核：**PASS**（冻结哈希、差异面、NOTICE/provenance、SECURITY 两阶段 + 引用、T-L04 刷新与零旧哈希、10 步正逆链全部通过）。
- 三项 Low：**F-01 关闭、F-02 关闭、F-03 未关闭**（另有新增 Low F-06）。因 F-03 未关闭，不满足“三项 Low 均可关闭”的前置条件，故不出具该条件措辞；但实质结论不变：**许可与发布工件在冻结快照上 PASS，发布门 FAIL 仅因用户侧事项与文档一致性（D4 264/108）**。修订 F-03/F-06 后即可满足全部 Low 关闭。

## 8. 证据索引（`verification/T-VL01R-incremental-evidence/`） 【外部历史】

| 文件 | 内容 |
|---|---|
| `01-manifests-chain.log` | 冻结件哈希/大小、`SHA256SUMS`/`FILES.tsv` 复算、10 步正向/逆向链、应用后 NOTICE 哈希 |
| `02-notice-provenance-license.log` | NOTICE 全文与断言、provenance 弱化检索、registry/SPDX/policy/派生头 |
| `03a-security-refs.log` | 154 处引用全查（bad=0） |
| `03b-security-v4-facts.log` | 两阶段擦除/迁移不自动 purge/备份导出冷库事实 23/23 检查与内容锚点 |
| `03c-ref-delta.log` | 引用旧→新增/删除明细 |
| `04a-check-doc-consistency.log/.exit` | 文档一致性复跑（264/108/86，exit 1） |
| `04b-release-check-rerun.log/.exit` + `release-check-rerun/` | release-check 原样复跑（exit1；PASS=17 FAIL=5；3 项环境性 FAIL） |
| `04c-oldhash-grep.log` | T-L04 旧哈希 0 命中与仓库级残留位置 |
| `04d-independent-gates.log` | 独立 deps/unsafe/deny/audit |
| `04e-results-comparison.log` | 文档 vs 复跑 `results.tsv` diff 与 GATE 汇总 |
| `05-diff-surface.log` | 新旧冻结件/应用树差异面、T-L02 report 旧哈希、T-L03 report 未变 |
| `06-final-integrity.log` | 结束冻结件哈希、本地快照完整性、非冻结 live delta |
| `validate_security_refs.py` | 引用复算脚本（154/154） |

[Context: 使用率约 75%；状态摘要：T-VL01R 增量复核 PASS；新冻结件哈希全部匹配无漂移；差异面仅 NOTICE/provenance、SECURITY 两阶段与 Cargo.toml 12-15、T-L04 常量；F-01/F-02 已关闭，F-03 仍开（T-L03 report 未变），新增 F-06 Low（T-L02 report 旧哈希 3808da26 ×2）；T-L04 自身旧哈希 0 命中、复跑 264/108 与文档一致（3 项无 gcc 环境性 FAIL）；链正逆 10 步全 0。]
