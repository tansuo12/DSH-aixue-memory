# T-G11 文档定向复核报告（R-01/R-03 + 契约基线/T-I22 交叉一致性）

| 项 | 值 |
|---|---|
| 任务卡 | T-G11 — 文档定向复核（合规/一致性，只发现不修复） |
| 复核范围 | 仅两项：① T-I11 R-01/R-03 文档收口；② 契约基线 §6.6（T-I22 4 个新码）、任务图/裁定记录/T-I22 交叉一致性与目录卫生。未重跑全量代码检查 |
| 复核日期 | 2026-12-20（Asia/Shanghai） |
| 核对版本（全部与申报一致） | T-I11：24 文件 / 462753B；补丁 `358505B / 281d4a48bc38d09a374798c2a6622ed19904776fc38c53e3ebea733808db42ba`；`ledger-format.md` `43939B / 7e2e997b0bef5258e167eb707e9334fc526f52e96323c2a41a345e1073f35a2c`；`workspace-skeleton.md` `37081B / 8827f5277c25f7a3a4293ff5da58e21be0bf6e917f1a77db9f19aedda7c0fe52`；`FILES.tsv` `2068B / 12847c859d3928795510de13855f39e999c16f864bbe59cb5e0186c2c1efaff8`；`SHA256SUMS.txt` `1980B / 84a4ac4416bcb6e05e67d03c12a1f7ece17964193ed61581c6b97cfa1cdbcb58`；契约基线 `131470B / cb4ee34bb61a1158d2912d9bb0cc7c082b5480c4bddd4c2e5ff5ed4150360430`；任务图 `77444B / e26a855c28db2aa2b73808b810afe145a8efe4ac723559416cd967da397a18ef`；T-G11 裁定记录 `15860B / a66aad5bf3f78124a8eeb0b54e4c8bf87db6bffce0b8a4d6a04efb98f88732eb` |
| 唯一主交付物 | `governance/T-G11/T-G11-governance-doc-review-2026-12-20.md`（本文件） |
| 结论 | **仍有发现（非阻塞，2 项低，均在管理/交叉文档层）**。R-01、R-03 已闭合；契约基线 §6.6/计数/脚本/输出自洽（`ledger_new=5`）；任务图 T-V22/T-V30 承接项与 T-I22→T-V22→T-G10 依赖链与裁定记录一致；目录卫生干净。剩余发现：DR-01 裁定记录 §1.3 第 37 行 T-I22 唯一主交付物旧口径未更新，与 §6.4/任务图矛盾；DR-02 T-I22 §7.2 仍写“待裁定/未在 §6.6 登记”且无指向管理侧裁定的指引，T-C01 §6.6 又引其为来源。 |

---

## 1. R-01 核对结果：已闭合

### 1.1 `ledger-format.md §7` 31 包全量明细表

- 位置：`docs/deliveries/T-I11/ledger-format.md:393-440`（表头 `402-406`，数据行 `408-438`）。
- 独立解析结果（Python 解析 Markdown 表 + 对照 `Cargo.lock` / `evidence/deps.log`）： 【外部历史】

```text
rows=31, unique names=31
categories:
  normal（直接）=3
  normal（Linux x64 目标编译传递）=13
  normal（非 Linux 目标条件边，wasm）=4
  normal（非 Linux 目标条件边，cfg(any())）=6
  build-only=5
  合计 3+13+4+6+5 = 31（即 3 + 13 + 10 + 5）
lock externals=31；missing_in_doc=[]；extra_in_doc=[]；version_mismatches=[]
deps.log tier2-lock=31；license_mismatches=[]；deps/docs 集合双向一致
```

- 版本与 `Cargo.lock` 31 个外部包逐项一致（`rusqlite` 行含 `bundled/libsqlite3-sys/SQLite` 附注，主版本 0.44.0 一致）；许可证与 `evidence/deps.log` 的 31 条 `tier2-lock` 逐项一致（含 `foldhash` Zlib、`unicode-ident` `(MIT OR Apache-2.0) AND Unicode-3.0`、5 个 build-only 的版本与许可证）。 【外部历史】
- `workspace-skeleton.md` 已改为单向指引：`:212` 与 `:260` 明确“逐包 31 包明细唯一权威表见 `docs/rust-rewrite/ledger-format.md` §7”，本文件 §5.2/§5.3 仅保留口径与汇总；独立 grep 确认 `workspace-skeleton.md` 中无 `bitflags/foldhash/serde_core/cc/vcpkg/sqlite-wasm-rs` 等逐包表格行（`none`）。`ledger-format.md:356` 亦改为“口径说明与汇总见 workspace §5.3，脚本逐包输出见 evidence/deps.log”，不再反向要求 workspace §5.3 提供逐包表。 【外部历史】
- `deny.toml:5-6` 注释的 6 个包名 `serde、serde_derive、proc-macro2、quote、syn、unicode-ident` 与 `cargo metadata` 中“10 个非 Linux 目标 normal 包减去 wasm 4 个（sqlite-wasm-rs/rsqlite-vfs/thiserror/thiserror-impl）”的 6 个包集合完全一致。措辞小注：元数据中直接 `cfg(any())` 边只有 `serde_json -> serde` 与 `serde_core -> serde_derive` 两条，其余 4 个经 `serde_derive`/wasm 链可达；注释把 6 个统称“cfg(any()) 条件边”略不精确，但包名集合与分类正确，不影响 deny 目标口径。

### 1.2 口径一致性

`ledger-format.md` 与 `workspace-skeleton.md` 中 3/16/31/16/26、Windows 16/31/16、deny 双目标、`wasm32-*` 未覆盖与 Zlib 待确认口径一致；本沙箱重跑 `check-deps.py` 与 `evidence/deps.log` `diff` 无差异（Linux tier1 3/16、tier2 31、tier3 16 MATCH；此前 Windows 同值）。R-01 判定：**闭合**。 【外部历史】

---

## 2. R-03 核对结果：已闭合

- 位置：`docs/deliveries/T-I11/ledger-format.md:97`（对照 `docs/deliveries/T-C01` 来源 `contracts.ts:307-333`、`model.rs:1372-1418`、`schema.rs:94-109`）。
- 逐项核对：
  - 必填 7 项：`operationId/tenantId/sourceRef/extractorVersion` 非空、`changeReason` 1..256、`status` 枚举、`attempt ≥ 0`，与 `ingestRecordSchema` 必填字段一一对应；
  - 可选 7 项：`candidate`、`candidates`（≤8）、`dedupe`、`leaseUntil`、`nextAttemptAt`、`resultRevisionId`（允许空串）、`error`（≤512），全部标明 `.optional()`/可空，与契约完全对应；
  - 候选内部：必填 `subjectId/facetId/body`；可选 `objectType/space`、`subjectLabel/facetLabel`、`lang`、`aliases`（最多 4 个、每个 1..64）——与 `ingestCandidateSchema` 一致。
- 未发现遗漏或多标。R-03 判定：**闭合**。

---

## 3. 契约基线核对结果：通过

- 位置：`docs/deliveries/T-C01/contract-baseline.md`（与 `docs/deliveries/T-C01/contract-baseline.md` 同为 `131470B / cb4ee34…`；`T-C01-contract-baseline.patch` 独立应用后重建文件哈希同为 `cb4ee34…`，`cmp` exit 0）。
- §6.6（`:594-606`）：
  - 标题“新格式账本稳定错误码（5 个，新格式新增，来源 T-I11/T-I22，非旧基线码）”；
  - 5 行齐全：`LEDGER_FORMAT_VERSION_UNSUPPORTED`（来源 T-I11）、`LEDGER_OUTBOX_TRANSITION_INVALID`、`LEDGER_PURGE_ALREADY_COMPLETED`、`LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`、`LEDGER_WRITER_LOCKED`（后 4 个均来源 T-I22、标注“新格式新增……非旧基线码”）；
  - `:598` 明确 T-I22 的 `MEMORY_PURGE_INCOMPLETE`/`MEMORY_SCOPE_DENIED` 按 §6.1 #29/#32 使用，不新增码。
- §6.1 独立性：独立解析 §6.1 得 **40 个 `MEMORY_*` 唯一码，0 个 `LEDGER_*`**，未混入新码。
- §9.1 计数行 `:825` 为 **5**，逐项列明来源 T-I11/T-I22；§9.2 脚本 `ledger_new_codes`（`:1095-1107`）为 5 个并断言来源/非旧基线码；本沙箱抽出文档内嵌自检脚本实跑（`HANDOFF=<历史工作区>/work/handoff DOC=.../contract-baseline.md`）：
  ```text
  OK: T-C01 static checks passed
  codes: MEMORY=40 ledger_new=5 governance=21 refusal=4 embedding=10
  exit=0
  ```
  与 §9.3 输出一致。契约基线条目判定：**通过**。

---

## 4. 交叉一致性与剩余发现

### 4.1 已核对一致项

1. **T-V22 承接项**：任务图 `:380-392` 的 T-V22 目标/输入/验收与裁定记录 §6.1、§6.4 一致；验收条件 4（`:390`）已写入“4 个 T-I22 新码已登记 §6.6、未登记则标「新码待裁定」退回”的处置口径，与裁定记录 `:142` 一致。
2. **T-V30 承接项**：任务图 `:606-618` 依赖 `T-V21、T-V22`、输入含 T-I22 `ledger-lifecycle.md` 与 T-V22 报告、验收条件 3（`:615`）逐项覆盖 T-I22 §6.3（`:308-315`）6 项未验证清单并加入 WAL/-shm 共享/清理项；与裁定记录 §6.3（`:152-159`）所列逐项一致。
3. **T-I22→T-V22→T-G10 依赖链**：任务图关键路径 `:172`、T-G10 输入（`:623`）与依赖（`:624` 含 T-V22）、裁定记录 `:39,164` 一致；T-G10 未通过 T-V22 前不得判干净已写明。
4. **T-I22 补丁基线版本差**：任务图 `:368` 与裁定记录 §6.2（`:145-150`）一致；T-I22 当前 `ledger-lifecycle.md` `d41fdfd9…`、补丁 `8e147f26…` 与裁定记录 §6.4 `:165` 快照一致；在最终 T-I11 树上 `git apply --check T-I22-ledger-lifecycle.patch` exit 0（本沙箱独立验证）。
5. **目录卫生**：T-I10 目录无 `workspace-skeleton.md`（`find` 仅命中历史补丁文件 `T-I10-workspace-skeleton.patch`）；全共享仅 `docs/deliveries/T-I11/workspace-skeleton.md` 权威副本；T-I11 `FILES.tsv` 22 数据行逐项字节/SHA 匹配、24 文件=22+FILES/SHA 自身、`SHA256SUMS.txt` 22/22 OK；最终 docs 引用的 19 个 evidence 文件全部存在，无 `clean-verify.log` 等幽灵引用（仅 `ledger-format.md:526` 保留“已移除”说明）。

### 4.2 发现 DR-01【低，管理台账内部矛盾】裁定记录 §1.3 的 T-I22 唯一主交付物仍为旧口径

- **位置**：`docs/dao-rust-adjudication-t-g11-2026-12-20.md:37` vs `:161-164`、`docs/dao-rust-task-graph-routing-2026-12-19.md:378`。 【外部历史】
- **证据**：
  - 裁定记录 `:37` 仍写：“**T-I22**：……唯一主交付物 `patches/T-I22-ledger-lifecycle.patch`（含 `docs/rust-rewrite/ledger-lifecycle.md` 说明）”。
  - 同一文件 §6.4 `:161-164`：“`ledger-lifecycle.md` 为 T-I22 唯一主交付物” / “任务图 T-I22 唯一主交付物**改为** `docs/rust-rewrite/ledger-lifecycle.md`（交付副本 `docs/deliveries/T-I22/ledger-lifecycle.md`；实现载体为 patch）”。
  - 任务图 `:378` 已按 §6.4 写 `docs/rust-rewrite/ledger-lifecycle.md`（交付副本为唯一主文档，patch 为实现载体）；T-V22 `:382-383` 亦核验该文档。
- **影响**：任务图本身与裁定记录 §6.4 一致；但裁定记录前半段仍保留相反口径，读者从 §1.3 取“T-I22 唯一主交付物”会得到与任务图/T-V22 不同的答案。属管理记录内部的未清理旧行。
- **建议归属**：`dsh-eng-manager`（管理侧台账）；在 §1.3 第 37 行补“唯一主交付物见 §6.4 更新”或直接同步为 `docs/rust-rewrite/ledger-lifecycle.md`。

### 4.3 发现 DR-02【低，交叉文档指引缺口】T-I22 §7.2 仍写“待裁定/未在 §6.6 登记”，管理侧有裁定但 T-I22 内无指引

- **位置**：`docs/deliveries/T-I22/ledger-lifecycle.md:29,148,226-227,262,328-337,535,544`；`docs/deliveries/T-C01/contract-baseline.md:603-606`（来源引用）；管理侧说明 `docs/dao-rust-adjudication-t-g11-2026-12-20.md:129-143`、任务图 `:8,390`。 【外部历史】
- **证据**：
  - T-I22 `:328-337` 标题/表格仍写“不在契约基线 `40+1` 内的新码（4 个，**待裁定**）”，行内状态均为“**待裁定**”；`:330` 称“未在 §6.6 登记的新格式码……建议由用户/经理裁定是否登记到 §6.6”；`:544` 仍写“**4 个新错误码待裁定**：……未在契约基线 §6.6 登记”。
  - 管理侧已有对应说明：裁定记录 §6.1（`:135-143`）裁定将 4 码登记为新格式码、§6 开头 `:131` 说明“按用户指示仅做管理侧裁定与文档同步；不修改 T-I22 实现或文档”；任务图 `:8` 顶部同步说明“4 个 `LEDGER_*` 新码已登记契约基线 §6.6”；T-V22 验收条件 4（`:390`）要求确认已登记。
  - 但 T-I22 全文 `grep '裁定|adjudication'` 无任何指向该管理侧裁定的指引；同时 T-C01 §6.6 四行均以 `T-I22 ledger-lifecycle.md §7.2` 为“来源与归属”引用（`:603-606`），读者从已登记基线按来源回溯到 §7.2 会直接读到“待裁定/未登记”，形成字面冲突，且 T-I22 文内无说明“以管理侧裁定/基线 §6.6 为准”。
- **影响**：管理侧已有裁定说明（不阻塞基线登记结论），但 T-I22 唯一主交付物仍是唯一对外流转文档，其 §7.2 与基线 §6.6 字面冲突且无页内指引；T-V22 核对时需读者自行找到裁定记录才能解释。
- **建议归属**：`dsh-eng-manager` 协调 T-I22 文档负责人（若变更 T-I22 文档需按交付规则重卷补丁/更新 FILES/SHA，或在管理台账中增加显式“T-I22 §7.2 已被 §6.1 裁定取代，以契约基线 §6.6 为准”指引并在 T-C01 §6.6 来源列加该指引）。属非阻塞低优先项。

---

## 5. 结论与归属汇总

- **R-01**：闭合（31 行/31 唯一/版本与 Cargo.lock 一致/许可证与 deps.log 一致/3+13+10+5=31；workspace 单向指引；deny 6 包名集合与 metadata 相符）。
- **R-03**：闭合（L97 必填 7 + 可选 7 + 候选必填/可选与 contracts 一一对应）。
- **契约基线**：通过（§6.6 5 码齐全、来源 T-I11/T-I22 正确、未混入 40 MEMORY_*、§9.1 计数 5、内嵌自检脚本实跑 `ledger_new=5`、patch 与 md 一致）。
- **目录卫生**：干净（T-I10 无 workspace-skeleton 副本；T-I11 清单 22/22；无幽灵证据引用）。
- **剩余发现**：DR-01（低，归属 `dsh-eng-manager`）、DR-02（低，归属 `dsh-eng-manager` + T-I22 文档负责人）。除此之外本轮范围干净。
- 未复跑项声明：本沙箱无 gcc/cc，未重跑 `cargo test/deny/audit`；本轮仅文档/清单/脚本/元数据静态与脚本核对，未冒充全量代码验证。
