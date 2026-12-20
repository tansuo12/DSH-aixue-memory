# T-G10 治理复核报告：账本层（T-I10 骨架 + T-I11 账本 + T-I22 状态机/清理）

| 项 | 值 |
|---|---|
| 任务卡 | T-G10 — 治理复核（契约/核心/迁移阶段；合规/一致性，只发现不修复） |
| 复核日期 | 2026-12-20（Asia/Shanghai） |
| 复核范围 | T-I10 工作区骨架、T-I11 SQLite 新格式账本、T-I22 账本状态机/清理；三份文档（`ledger-format.md` / `ledger-lifecycle.md` / `workspace-skeleton.md`）与契约基线/裁定记录/任务图/T-V11/T-V22 的交叉一致性；目录卫生与哈希清单 |
| 锁定输入核对（实测） | T-I11 补丁 `358505B / 281d4a48bc38d09a374798c2a6622ed19904776fc38c53e3ebea733808db42ba`；`ledger-format.md` `43939B / 7e2e997b0bef5258e167eb707e9334fc526f52e96323c2a41a345e1073f35a2c`；`workspace-skeleton.md` `37081B / 8827f5277c25f7a3a4293ff5da58e21be0bf6e917f1a77db9f19aedda7c0fe52`；24 文件 / 462753B。T-I22 补丁 `200217B / 305d8a47222939f4a16a058cf6834ff626de1abfe65e8b212f07495bc033cde9`；`ledger-lifecycle.md` `54081B / 845d53d4adff81fc71c2ae4c1d4f46df39ff766c8e7d68ca20618bc97a7d310a`；24 文件 / 292397B。契约基线 `131867B / 3d69092dbf96abb7347ff3d230fcceb657b2e9aa8137d800b45692d6209cdbd7`；裁定记录 `16918B / 715280278ba91fff8e3e80568d68744d223065d9c05c37793cced7bd846dd76e`；任务图 `77444B / e26a855c28db2aa2b73808b810afe145a8efe4ac723559416cd967da397a18ef`；T-V11 `74324B / fac1302a4108dc6b945766a777fdc92650b523f8342d6c8732ca486bb7f5cc65`；T-V22 `19781B / f3b5cc74c1725d2beb02b867eb4b9561b38c2a4066ee2231dcb0cddaaa9790ff` |
| 锁定输入偏差 | **2 处与共享实测不符**（见 G10-01）：T-I10 补丁实际 `09e56adf…`（57513B），`4a1aef82…` 是已作废的 T-I10 `workspace-skeleton.md` 快照；当前权威 `workspace-skeleton.md` 实际 `8827f527…`，`661742ea…` 是 SUPERSEDED 列明的上一版作废哈希 |
| 唯一主交付物 | `governance/T-G10/T-G10-core-migration-review.md`（本文件；发布共享 `governance/T-G10/`） |
| 结论 | **仍有发现**（6 项：中 3 + 低 3；均属文档/台账/测试覆盖一致性，非实现阻塞，**不能直接标注“干净”作为本轮交付基线**）。核心实现、补丁链、清单哈希、契约基线/错误码、T-V22 独立验证及 U-01/U-02/U-03 记录均已核对通过或如实记录 |

---

## 1. 结论摘要

- **哈希/清单/链条主体通过**：T-I11（24/462753B，22 条清单全匹配，SHA 22/22 OK）、T-I22（24/292397B，22 条清单全匹配，SHA 22/22 OK）、T-C01（131867B，补丁重建内容与基线 md `cmp` exit 0）、T-V11/T-V22 报告、任务图、裁定记录哈希全部与锁定输入一致；T-I10 清单 42 条全部匹配（另有 4 个清单文件自身未列入，含嵌套 `T-G11-08/FILES.tsv`、`SHA256SUMS.txt`，嵌套清单校验 OK）。
- **三条应用链实测通过**：① T-I10 单补丁 → 20 文件；② T-I10 → T-I11 → 30 文件；③ T-I10 → T-I11 → T-I22 → 38 文件（`git apply --check`/`apply` 全 exit 0；T-I22 反向 `--check` exit 0）；应用后 `ledger-format.md`/`workspace-skeleton.md`/`ledger-lifecycle.md` 与交付副本逐字节一致（`cmp` exit 0）。
- **R-01/R-03 及契约基线保持通过**：`ledger-format.md §7` 31 行/31 唯一包名、版本与 `Cargo.lock` 一致、许可证与 `deps.log` 一致、类别 3+13+4+6+5=31；`workspace-skeleton.md` 仅单向指引；`deny.toml` 注释 6 包名与 metadata 相符；L97 可选字段与 contracts 一致；契约基线 §6.6 5 个新码齐全、内嵌自检脚本实跑 `MEMORY=40 ledger_new=5 governance=21 refusal=4 embedding=10` exit 0。
- **仍见 6 项发现（见 §5）**：G10-01 锁定输入 2 处哈希标注错误；G10-02 T-I22 文档“唯一主交付物”口径与任务图/裁定记录不一致；G10-03 三份文档重复维护的测试计数/错误码实现状态分叉（22/23 vs 52/53；#29/#32 未实现 vs 已实现）；G10-04 T-I22 文档依赖版本笔误 `1.0.25` 与 helper“口径一致”误述；G10-05 T-I22 `error.rs` 注释仍写 pending adjudication 未被 §7.2 覆盖；G10-06 错误码测试覆盖缺口（`LIFECYCLE_IMPLEMENTED` 未断言、两码字符串仅 T-V22 外部探针断言）及 T-G11-13 已知技术债仍开放。

---

## 2. 哈希、清单与目录卫生复算

### 2.1 清单核对（独立脚本逐项字节/SHA）

```text
T-I10: rows=42, 缺文件=[]，违规=[]；实际 46 文件 = 42 + FILES.tsv + SHA256SUMS.txt + T-G11-08/FILES.tsv + T-G11-08/SHA256SUMS.txt
       T-I10 root SHA256SUMS.txt: all-listed-ok；T-G11-08 嵌套 SHA: ok（10 文件）
T-I11: rows=22, 缺文件=[]，违规=[]；实际 24 = 22 + 2 清单；SHA256SUMS 22/22 OK
T-I22: rows=22, 缺文件=[]，违规=[]；实际 24 = 22 + 2 清单；SHA256SUMS 22/22 OK
T-C01: 2 文件（patch 133396B / 355f2b4f…，contract-baseline 131867B）；T-C01 patch 应用到空仓库后
       docs/deliveries/T-C01/contract-baseline.md = 3d69092d…（131867B），与交付 md cmp exit 0
```

> 注：T-I10 `T-I10-workspace-skeleton.patch` 实际 `57513B / 09e56adf…`；`FILES.tsv:11` 与 `SHA256SUMS.txt:10`、T-V10 `:75` 均一致。`4a1aef82…` 是历史旧文档快照（31369B），见 `SUPERSEDED.md:9,15`。

### 2.2 干净应用链（实测）

| 链条 | 结果 |
|---|---|
| A：T-I10 单补丁（空 git 仓库） | `git apply --check` / `apply` exit 0；20 文件 |
| B：T-I10 → T-I11 | exit 0；30 文件；两份文档 `cmp` 与 T-I11 交付副本一致（`7e2e997b…`/`8827f527…`） |
| C：T-I10 → T-I11 → T-I22 | exit 0；38 文件；三份文档 `cmp` 与交付副本一致（新增 `ledger-lifecycle.md` `845d53d4…`） |
| 回滚检查：`git apply -R --check T-I22-ledger-lifecycle.patch` | exit 0 |

T-I22 补丁范围复核：12 个 `diff --git` = 8 新增（3 个新源码 `erasure.rs`/`lock.rs`/`outbox.rs` + 4 个新测试 + `ledger-lifecycle.md`）+ 4 修改（`error.rs`/`mod.rs`/`store.rs`/`lib.rs`）；未改 `ledger-format.md`/`workspace-skeleton.md`/`schema.rs`/`Cargo.toml`/`Cargo.lock`，与 T-V22 条件 8 一致。

### 2.3 目录卫生

- T-I10 目录内无 `workspace-skeleton.md` 副本（`find docs/deliveries/T-I10 -name workspace-skeleton.md` 无命中；仅历史补丁 `T-I10-workspace-skeleton.patch` 及 `SUPERSEDED.md` 指向权威 `docs/deliveries/T-I11/workspace-skeleton.md`，`SUPERSEDED.md` 哈希 `9a303852…` 与 T-I10 清单一致）。
- 共享仅一份权威 `workspace-skeleton.md`（T-I11 / `8827f527…`）。
- T-V22 报告 §2 条件 7 核对 T-I22 文档 49 处反引号文件引用 0 处无法解析；本复核抽查 T-I22 文档中 `evidence/*` 路径全部存在于交付目录，T-I11 文档无幽灵引用（`clean-verify.log` 仅保留“已移除”说明）。 【外部历史】
- `cargo` 依赖/unsafe 复跑：`check-deps.py` 三档 `direct=3 / tier1 external=16 / tier2=31 / tier3=16 MATCH`、`RESULT=PASS`；`check-unsafe.sh` `RESULT=PASS`（4/4 crate，token 0）。

---

## 3. 文档、术语与数字一致性核对

### 3.1 已一致项

1. **依赖数字**：三份文档与 contract baseline/evidence 的 direct=3、tier1=16、tier2=31、tier3=16、未过滤 26、Windows 16/31/16、5 build-only、deny 双目标、wasm32 未覆盖均一致；`ledger-lifecycle.md:28` 数字与 T-I11 三档一致，`ledger-lifecycle.md:348` 除 `unicode-normalization` 版本笔误（G10-04）外，其余数字一致。
2. **别名/容量/字段术语**：`ledger-format.md:96-97,155` 与 `ledger-lifecycle.md:239-246` 的六维 alias 身份 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang))` 与代码 `store.rs`、TS `aliasPrefix` 一致；`ledger-lifecycle.md` 中 tombstone、erasure receipt、outbox 状态名与 `contracts.ts` 枚举一致。
3. **Windows 术语**：三份文档均明确 Windows 未实测；T-I22 §6.3 六类未验证项与任务图 T-V30 承接项一致；`ledger-lifecycle.md:283` 状态声明明确不构成 Windows 通过结论。
4. **契约基线 §6.6/DR-02**：`contract-baseline.md:594-608` 5 个新格式码及来源（T-I11 1 + T-I22 4）完整；`:600` DR-02 对齐说明指向 `ledger-lifecycle.md` `845d53d4…`；`ledger-lifecycle.md:328-330` 已给出 4 个新码的裁定指引，并声明本文内联“待裁定”仅为历史状态；§6.1 仍为 40 个 `MEMORY_*`，未混入新码；`ledger_new=5` 自检通过。
5. **T-I22 内联“待裁定”覆盖**：文档内 `:29,148,226,227,262,319,328,336-339,537` 的“待裁定/错误码与待裁定清单”均被 §7.2 `:330` 的“本文（含 §7.2 表及 §2.7/§3.4/§5.1/§11.1 等处）……以 §6.6 与裁定记录为准”总括覆盖；文档层面覆盖完整（源码注释残留见 G10-05）。

### 3.2 发现（文档/台账/测试覆盖）

> 以下均为**非实现阻塞**；核心实现与测试由 T-V22 独立验证通过。

#### G10-01【中｜锁定输入与共享事实不符】T-I10 补丁与 workspace-skeleton 的锁定哈希写错

- **位置**：任务卡锁定输入；`deliveries/T-I10/FILES.tsv:11`、`SHA256SUMS.txt:10`、`docs/deliveries/T-I10/SUPERSEDED.md:5,9,12,15`、`governance/T-V10/T-V10-workspace-skeleton-verify.md:70-75`。 【外部历史】
- **证据**：
  - 实测 T-I10 补丁 `sha256sum deliveries/T-I10/T-I10-workspace-skeleton.patch` = `09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1`（57513B）；锁定输入写 `4a1aef82…`，而 `4a1aef82…` 是 `SUPERSEDED.md:9` 记录的旧 T-I10 `workspace-skeleton.md` 快照（31369B），不是补丁。 【外部历史】
  - 实测权威 `docs/deliveries/T-I11/workspace-skeleton.md` = `8827f5277c25f7a3a4293ff5da58e21be0bf6e917f1a77db9f19aedda7c0fe52`（37081B）；锁定输入“文档版以 661742ea… 为准”错误，`661742ea…` 是 `SUPERSEDED.md:12` 已声明作废的 R-01/R-03 修订前版本（36609B）；同一任务卡 T-I11 段也写的是 `8827f527…`。
- **影响**：按锁定输入无法校验 T-I10 补丁与 workspace 文档；下游若机械 `sha256sum -c` 会误报失败。不改变交付内容事实，但属复核基线/任务卡台账漂移。
- **建议归属**：`dsh-eng-manager`（更正任务卡/输入台账：T-I10 补丁用 `09e56adf…`，workspace 用 `8827f527…`；`4a1aef82…`/`661742ea…` 仅标历史）。

#### G10-02【中｜交付物口径】T-I22 文档“唯一主交付物”仍写“补丁 + 本文件”，与任务图/裁定记录不一致

- **位置**：`docs/deliveries/T-I22/ledger-lifecycle.md:8` vs `docs/dao-rust-task-graph-routing-2026-12-19.md:8,378`、`docs/dao-rust-adjudication-t-g11-2026-12-20.md:37,161-163`。 【外部历史】
- **证据**：
  - `ledger-lifecycle.md:8`：“唯一主交付物 | 可干净应用补丁 `T-I22-ledger-lifecycle.patch`（……）+ 本文件 `docs/rust-rewrite/ledger-lifecycle.md`”。
  - 任务图 `:8`：“T-I22 唯一主交付物为 `ledger-lifecycle.md`”；`:378`：“唯一主交付物：`docs/rust-rewrite/ledger-lifecycle.md`（交付副本 `docs/deliveries/T-I22/ledger-lifecycle.md`，T-I22 唯一主文档；实现载体为 `deliveries/T-I22/T-I22-ledger-lifecycle.patch`……）”。 【外部历史】
  - 裁定记录 `:37,163` 同任务图；并已注明 §1.3 旧口径已按 §6.4 更正。
- **影响**：T-I22 自身唯一主文档与裁定记录/任务图冲突；若按“唯一主交付物”校验提交物会出现两个口径。
- **建议归属**：`dsh-eng-manager` + T-I22 文档负责人（将 line 8 改为“唯一主交付物：`docs/rust-rewrite/ledger-lifecycle.md`；实现载体：patch……”，如需改文档按交付规则重卷补丁/更新 FILES/SHA）。

#### G10-03【中｜同一事实多处维护分叉】三份文档对测试计数与 #29/#32 实现状态口径不一致，且冻结声明未覆盖 workspace

- **位置**：
  - 测试计数：`workspace-skeleton.md:10,16,31,171,389,396,435`（22 passed / 1 ignored，23 用例）；`ledger-format.md:9,280,494`（23 用例，22/1）；`ledger-lifecycle.md:10,357-366,415,502`（53 用例，52/1）；T-V22 报告确认最终 53/52/1。
  - 错误码状态：`ledger-format.md:213,216`（#29 `MEMORY_PURGE_INCOMPLETE`、#32 `MEMORY_SCOPE_DENIED` 均“未实现属后续任务”）vs `ledger-lifecycle.md:321-326`（本卡实现 2 基线码）与 `crates/core/dao-core/src/ledger/error.rs:61-62`（已实现）。
  - 冻结说明：`ledger-lifecycle.md:30` 仅声明 `ledger-format.md` 冻结、后续扩展以本文件为准，未覆盖 `workspace-skeleton.md`；`workspace-skeleton.md`/`ledger-format.md` 无指向 `ledger-lifecycle.md` 的反向指引。
- **证据**：上述行号文本；当前 T-I22 树实际测试汇总由 T-V22 §2 条件 3 实测为 53 用例（52 passed/0 failed/1 ignored），且 `error.rs` 已含 `MemoryPurgeIncomplete`/`MemoryScopeDenied` 并测试。
- **影响**：同一事实（工作区测试数量、2 个基线码是否已实现）在三份规范文档中并存两套数值/状态；读者仅看 T-I11 文档会得到过期结论，且需要跳到 T-I22 文档才知道冻结规则。属于重复维护导致的文档漂移风险（实现本身正确）。
- **建议归属**：`dsh-eng-manager` 派 T-I11/T-I22 文档负责人统一：为 workspace-skeleton/ledger-format 加“T-I22 后状态/计数见 ledger-lifecycle.md”的交叉指引或阶段标注，或在 T-I22 中明确 workspace 同属冻结并给出一处权威计数（避免多处维护）。

#### G10-04【低｜文档事实错误】T-I22 依赖版本笔误 + helper 处理“与 T-I11 口径一致”误述

- **位置**：`ledger-lifecycle.md:348`、`:368`；对照 `workspace-skeleton.md:201`、`ledger-format.md:410`、`Cargo.lock`；`ledger_concurrency.rs:179-181`、`erasure_lifecycle.rs:704-708`、`ledger_writer_lock.rs:157-161`、T-V22 U-03。
- **证据**：
  - `ledger-lifecycle.md:348` 写“`unicode-normalization 1.0.25`”，实际 `Cargo.lock`、`ledger-format.md`、`workspace-skeleton.md` 均为 `0.1.25`。
  - `ledger-lifecycle.md:368` 写 `erasure_crash_child_helper` 与 `writer_lock_child_helper`“无环境变量时直接返回并计为通过……与 T-I11 `crash_child_helper` 口径一致”；实际 T-I11 `crash_child_helper` 已标 `#[ignore = ...]`（`ledger_concurrency.rs:180`）且不计入 passed；T-I22 两个 helper 无 `#[ignore]` 并计入 passed；T-V22 U-03 明确记载“与 T-I11 `crash_child_helper` 的 ignored 处理不一致”。
- **影响**：版本登记错误会误导依赖核对；helper 口径说明与代码及 T-V22 相互矛盾（U-03 已如实记录，但文档未如实描述）。
- **建议归属**：T-I22 文档负责人（低优先；或随 G10-02 一并重卷文档/补丁）。

#### G10-05【低｜源码注释残留】`error.rs` 多处仍写 “pending adjudication”，§7.2 指引仅覆盖文档不含源码注释

- **位置**：`crates/core/dao-core/src/ledger/error.rs:6,34,38,42,46,83-85`。
- **证据**：`grep -n 'pending adjudication' error.rs` 命中上述 6 处（注释/文档注释）；`ledger-lifecycle.md:330` 的裁定指引范围是“本文（含 §7.2 表及 §2.7/§3.4/§5.1/§11.1 等处）”；T-V22 U-02 只列文档行号，未提源码注释。
- **影响**：代码公共枚举注释与已登记/已裁定状态不一致，未来读者从源码看仍会认为 4 码“待裁定”；属低优先文档漂移。
- **建议归属**：T-I22 后端维护（后续版本更新注释；不影响当前功能/验收）。

#### G10-06【低｜错误码测试/常量覆盖缺口 + T-G11-13 已知债】`LIFECYCLE_IMPLEMENTED` 无测试引用；两新码字符串仅外部探针；旧未测试 API/冗余仍开放

- **位置**：`error.rs:86-93`（`LIFECYCLE_IMPLEMENTED`）；`ledger-lifecycle.md:341`；测试 `ledger_fixtures.rs:1134-1154`、`outbox_lifecycle.rs:448`、`ledger_writer_lock.rs:31`、`erasure_lifecycle.rs:191,289,...,496,502,506`；`governance/T-V22/T-V22-ledger-lifecycle-verify.md:163`；旧 T-G11-13 项（`store.rs` 未测试 API/重复分支）。
- **证据**：
  - `grep -RIn 'LIFECYCLE_IMPLEMENTED' tests` = **0**；T-I11 `IMPLEMENTED` 在 `ledger_fixtures.rs:1134-1148` 有完整字符串/顺序断言，T-I22 新常量无对应断言。
  - 交付测试对 `LEDGER_PURGE_ALREADY_COMPLETED`/`LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` 断言的是枚举变体（`erasure_lifecycle.rs:339,496,502,506` 等），未见 `as_str()` 字符串断言；T-V22 §2 条件 5 明写这两码字符串由验证方独立探针断言，交付测试未直接断言字符串。`LEDGER_OUTBOX_TRANSITION_INVALID`/`LEDGER_WRITER_LOCKED` 字符串在交付测试有断言（`outbox_lifecycle.rs:448`、`ledger_writer_lock.rs:31`）。
  - T-G11-13 的旧技术债（5 个公共 API 无测试、嵌套 `validate` 无调用、`map_*_error` 无差别分支、alias 身份 SQL 重复）源码身份未变，仍开放（此前 T-V11 U-08 已记非阻塞技术债；本轮 T-I22 未处理）。
  - 正向核对：`LedgerErrorCode` 13 变体（8 个 `MEMORY_*` = T-I11 6 + T-I22 2；5 个 `LEDGER_*`）与 `contract-baseline.md §6.6` 5 行、`ledger-format §5.2/§5.3`、`ledger-lifecycle §7.1/§7.2` 字符串一致；`ViolationCode` 18 写侧码与 21 治理码文档中“18 已实现/3 未实现”一致；40 个 `MEMORY_*` 在 contract baseline §6.1 与 ledger-format §5.3 保持 40 项；4 个 refusal 与 10 个 EMBEDDING 在 T-C01 §6.3/§6.5 有表，本阶段 Rust 枚举/测试未实现（文档未声称已实现，属后续任务；无冲突）。
- **影响**：新公共常量与两码字符串无交付测试回归保护（由独立探针补足）；旧技术债继续累积。不阻塞当前 T-V22 结论。
- **建议归属**：T-I22/T-I11 测试维护（低优先，随技术债批次处理；`LIFECYCLE_IMPLEMENTED` 补断言、两码字符串断言或明确由验证探针覆盖的长期口径）。

---

## 4. 错误码三处一致性核对结果

| 类别 | 数量/范围 | 代码枚举（加入 T-I22 后） | 文档表 | 测试断言 | 结论 |
|---|---|---|---|---|---|
| `MEMORY_*` | 40（`contract-baseline §6.1`、`ledger-format §5.3`） | `LedgerErrorCode` 含 8 个：T-I11 6 + T-I22 `MemoryPurgeIncomplete`/`MemoryScopeDenied`（`error.rs:61-62`） | 契约 40 行；ledger-format 40 行（但 #29/#32 仍标未实现，见 G10-03）；lifecycle §7.1 明确 2 基线码 | T-I11 断言 7 个 IMPLEMENTED 字符串；T-I22 断言 2 基线码枚举+as_str（`erasure_lifecycle.rs:481,614`） | **实现/文档/测试内容一致，但 ledger-format #29/#32 状态滞后** |
| 新格式 `LEDGER_*` | 5（contract §6.6、T-I22 4 + T-I11 1） | `error.rs:27,35-47` 5 个枚举；as_str 与 §6.6 逐字一致 | ledger-format §5.2/§5.3 + lifecycle §7.2 完整 | T-I11 1 个有字符串断言；T-I22 4 个均有枚举断言，2 个有交付 as_str 断言，另 2 个由 T-V22 独立探针断言字符串（G10-06） | **一致（测试字符串覆盖有低优先缺口）** |
| `ViolationCode` | 21（contract §6.2） | `ViolationCode` 18 个写侧（`error.rs:104-141`），3 个读侧未实现 | ledger-format §5.4 21 行（18 已实现/3 未实现）；lifecycle 沿用不新增；contract 21 | T-I11 18 码全触发+顺序；T-I22 enqueue 校验复用 `MISSING_SOURCE`/`MISSING_CHANGE_REASON` | **一致** |
| ADR-001 refusal | 4（contract §6.3） | 当前 T-I10/T-I11/T-I22 源码无枚举/实现 | contract §6.3 仅契约表；三份 ledger 文档未声称实现 | 无测试 | **不在本阶段实现范围，无虚假声明；待 T-I17 等后续任务** |
| `EMBEDDING_*` | 10（contract §6.5） | 无枚举/实现 | contract §6.5 契约表；ledger 文档未声称实现 | 无测试 | **不在本阶段实现范围，无虚假声明；待后续任务** |

- T-C01 内嵌自检脚本实跑（新基线 `3d69092d…`）：`OK ... codes: MEMORY=40 ledger_new=5 governance=21 refusal=4 embedding=10`，exit 0。
- 说明：T-I22 文档 §7.2 第 341 行称 `IMPLEMENTED` 保持 7 项、`LIFECYCLE_IMPLEMENTED` 6 项，与 `error.rs:71-93` 一致。

---

## 5. 已知遗留 U-01/U-02/U-03 核对（只确认，不修复）

| 编号 | T-V22 记录 | 独立核对事实 | 结论 |
|---|---|---|---|
| U-01 | `T-V22:248`：旧基线 `60e9af86…` 补丁未入共享，环境仅有 `281d4a48…`；以基线 blob 等价+T-I22 不改文档论证 | 本沙箱 `find deliveries -type f -exec sha256sum {} + | grep '^60e9af86'` 无文件；`grep -rl 60e9af86` 仅命中 SUPERSEDED/裁定/任务图/T-V11/T-V22/旧报告文本；当前 T-I11 补丁为 `281d4a48…`；T-I22 在 T-I10+T-I11(`281d4a48…`) 上 apply 成功 | **如实记录**；非阻塞 |
| U-02 | `T-V22:249`：`lifecycle.md:29,148,226,227,262,537` 仍有“待裁定”内联历史措辞，§7.2 `:330` 总括声明已覆盖 | 实际上述行仍含“待裁定”；`:330` 明确覆盖本文各处并指向 §6.6/裁定记录；文档层面的内联表述均被指引覆盖。源码 `error.rs` 英文 “pending adjudication” 不在文档 §7.2 覆盖范围（见 G10-05） | **如实记录（文档层）**；非阻塞 |
| U-03 | `T-V22:250`：`ledger_writer_lock.rs:158 writer_lock_child_helper`、`erasure_lifecycle.rs:705 erasure_crash_child_helper` 未 `#[ignore]`，空跑计 passed；T-I11 helper 为 ignored | 实测两文件测试体均 `let Some(...)=env::var_os(...) else { return; }`；`#[test]` 前无 `#[ignore]`；`ledger_concurrency.rs:179-181` 的 `crash_child_helper` 有 `#[ignore]`；文档 `lifecycle.md:368` 误称“与 T-I11 口径一致”（G10-04） | **如实记录**；非阻塞；文档误述见 G10-04 |

T-V22 报告自身（`19781B / f3b5cc74…`）与上述记录一致；T-V11 报告（`74324B / fac1302a…`）头部已加最终版指引（R-02 已闭合，旧节标注历史）。

---

## 6. 零命中与范围说明

- `grep -RIn 'TODO\|FIXME\|unimplemented!\|todo!'`（`crates/core/dao-core/src`、`tests`、`docs/rust-rewrite/ledger-lifecycle.md`）：0 命中。
- `grep -RIn 'allow(dead_code)' crates/core/dao-core/src`：0 命中（仅 `tests/common/mod.rs` 原有一处）。
- `grep -RIn '#\[ignore\]' crates/core/dao-core/tests`：仅 `ledger_concurrency.rs:180` 1 处（U-03 两个 helper 未标）。
- `grep -In 'unsafe'`（`crates/` 除 `forbid(unsafe_code)`）：0；`check-unsafe.sh` PASS。
- `crates/` 检出 `CAPABILITY_*`/`EMBEDDING_*` 枚举：0（不在本阶段范围；见 §4）。
- 未复跑 `cargo check/test/deny/audit`（本沙箱无 gcc/cc；T-V22 已独立执行 53 用例/52 passed/1 ignored、deny/audit 通过；本复核只跑通补丁链、清单/SHA、check-deps、check-unsafe、T-C01 自检脚本与静态扫描）。

---

## 7. 下一步与交付判定

- **判定：仍有发现（6 项，均为文档/台账/测试覆盖一致性；无实现阻塞）**。在 G10-01～G10-04 修正或由 `dsh-eng-manager` 明确裁定为“历史冻结/输入笔误”后，可再出干净基线；当前不标“干净”，不作为本轮最终交付基线。
- 归属汇总：G10-01/02/03/04 → `dsh-eng-manager` 任务卡/台账 + T-I22/T-I11 文档负责人；G10-05 → T-I22 后端维护；G10-06 → T-I22/T-I11 测试维护（低优先，与 T-G11-13 技术债合并处理）。
- 核心账本实现（T-I10 骨架、T-I11 基础账本、T-I22 状态机/清理）与契约/测试主体、T-V22 独立验证结论未发现实现层阻塞缺陷；U-01/U-02/U-03 已如实记录，不由治理代修。
