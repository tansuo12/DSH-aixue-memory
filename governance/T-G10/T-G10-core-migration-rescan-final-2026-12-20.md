# T-G10 最终复扫报告（文档收口后）

| 项 | 值 |
|---|---|
| 任务卡 | T-G10 — 账本层治理复核最终复扫（合规/一致性，只发现不修复） |
| 复核日期 | 2026-12-20（Asia/Shanghai） |
| 范围 | 按最新台账/交付当前件核对 G10-01～G10-05 闭合、三条应用链/文档 cmp/清单哈希、三份文档跨文档重复维护（裁定 §7.3 权责）、U-01/U-02/U-03 与 G10-06 是否如实记录且未被悄悄修掉 |
| 最终哈希（实测） | T-I10 补丁 `57513B / 09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1`；T-I11 补丁 `362398B / 833f3d7bd2e5c9d189374c4f65b08650d34b6f84219c676ed6240588b0bc9dc1`；`ledger-format.md` `46477B / af0caf180b2c858da6011c73059e75814b86d21465cf4969a75027ac7c123b37`；`workspace-skeleton.md` `38428B / 77d5783d7bfd2edf128da425facf6083064733601d9eabd1a353d8c23963a4e5`；24 文件 / 470147B。T-I22 补丁 `200960B / 9cc57cd52f7dd33a3d8bcd7a8a7d507278068ceb535617216ed01f248ffb026c`；`ledger-lifecycle.md` `54306B / 7c7c5fef25c93de61ea152a055d36396720c3f3d117a7f5b43ebdbe5cd3502c4`；24 文件 / 293365B。契约基线 `131918B / f3112104426d4bbcb956d141b1b53cd33e5ff7b08c39394e0cbded3793c8d637`；T-C01 补丁 `133447B / 6c7333c920166107c4e23fc6c12f7487e6e1203917e448dbfd02a766a5c483f1`；任务图 `78814B / 349a96c0b7e83e8d9dd4cd5f064e5a69545729721b54d902adaec9f32202de09`；裁定记录 `22931B / 8b5dbf4bcc48fb61532cde8480fe0a657371b474e8647a45148af4ebe32746ae`；T-V11 `74324B / fac1302a…`；T-V22 `19781B / f3b5cc74…` |
| 唯一主交付物 | `governance/T-G10/T-G10-core-migration-rescan-final-2026-12-20.md`（本文件） |
| 结论 | **仍有发现（2 项中/低，均属 §7.3 权责未完全落实的文档重复维护；无实现/验证/哈希阻塞）**：G10-01/02/04/05 已闭合；三条应用链、清单 22/22、文档 cmp、契约自检均通过；但 G10-03 未按裁定 §7.3 完全收口：`workspace-skeleton.md` 仍多处复制计数（§7.3 要求不再复制），`ledger-format.md` 把 #29/#32 改为已实现并多处复制当前总计数（§7.3 要求仅保留 T-I11 阶段冻结快照含当时未实现历史事实并交叉引用）。U-01/U-02/U-03 与原 `G10-06` 均如实保留、未被悄悄修复 |

---

## 1. G10-01～G10-05 闭合判定

| 发现 | 判定 | 实测证据 |
|---|---|---|
| G10-01 锁定输入哈希 | **闭合** | T-I10 补丁实测 `09e56adf…`（57513B）；任务图 `:9`、裁定记录 §7.1（`:181-184,88-95`）已更正为正确基准并声明“当前件为准、pin 仅历史”。T-I10 目录无 `workspace-skeleton.md` 副本；`SUPERSEDED.md` 指向权威 `docs/deliveries/T-I11/workspace-skeleton.md`（当前实测 `77d5783d…`，38428B），并保留历史哈希说明 |
| G10-02 唯一主交付物 | **闭合** | `ledger-lifecycle.md:8` 已改为“唯一主交付物 = `docs/rust-rewrite/ledger-lifecycle.md`（交付副本）；实现载体为 patch”；与任务图 `:378`、裁定记录 `:188-189` 一致；T-I22 文档第 7 行已改为 T-I11 交付时快照口径（`281d4a48…` 仅历史，当前以 deliveries 为准） |
| G10-03 分层计数/状态单一权威 | **未完全闭合（见 §4 G10R-01/G10R-02）** | 分层数字本身已统一（基线 23 用例 22 passed/1 ignored；叠加 T-I22 后 53 用例 52 passed/1 ignored；#29/#32 已实现，代码/测试确已实现）。但裁定 §7.3 的权责要求未落实：workspace 仍复制计数、ledger-format 未保持 T-I11 阶段冻结快照并复制当前状态/总计数 |
| G10-04 文档事实 | **闭合** | `ledger-lifecycle.md:348` 已改 `unicode-normalization 0.1.25`；`:368` 已如实写“本卡两辅助未标 `#[ignore]`、空跑计入 passed，与 T-I11 已标 `#[ignore]` 的 `crash_child_helper` 口径不一致，已登记 U-03”；`grep -RIn '1.0.25\|pending adjudication'`（docs + src + tests）0 命中 |
| G10-05 error.rs 注释 | **闭合** | `error.rs:6,35,40,45,50,89-90` 均改为 “adjudicated and registered in contract-baseline.md §6.6”；全树无 `pending adjudication` 残留；裁定 §7.2 与契约 §6.6 引用一致 |
| G10-06 错误码测试/旧债 | **仍开放（如实保留，未被悄悄修复）** | 当前树 `grep -RIn 'LIFECYCLE_IMPLEMENTED' tests` = 0；`grep -RIn 'LEDGER_PURGE_ALREADY_COMPLETED\|LEDGER_ERASURE_ROLLBACK_UNAVAILABLE' tests` = 0（交付测试仍只断枚举）；T-G11-13 旧 API/冗余未变。记录位置：共享 `governance/T-G10/T-G10-core-migration-review.md`（前轮报告 §G10-06），T-V22 报告只列 U-01/U-02/U-03；管理侧 §7 未复述该低优先项，但未被宣称修复 |

---

## 2. 哈希、清单与三条应用链实测

```text
链 A：空仓库 + T-I10 → 20 文件，git apply --check/apply exit 0
链 B：T-I10 → T-I11   → 30 文件，exit 0
      ledger-format.md = af0caf18…（46477B）
      workspace-skeleton.md = 77d5783d…（38428B）
链 C：T-I10 → T-I11 → T-I22 → 38 文件，exit 0
      ledger-format.md = af0caf18…；workspace-skeleton.md = 77d5783d…；ledger-lifecycle.md = 7c7c5fef…（54306B）
      git apply -R --check T-I22 → exit 0
cmp（重建树 vs 交付）：
      ledger-format fmt=0；workspace-skeleton ws=0；ledger-lifecycle lc=0
清单复算：
      T-I11 rows=22，bad=[]，实际 24 文件（+FILES/SHA 自身），470147B；SHA256SUMS 22/22 OK
      T-I22 rows=22，bad=[]，实际 24 文件（+FILES/SHA 自身），293365B；SHA256SUMS 22/22 OK
      T-I10 无 workspace-skeleton.md 副本；补丁 57513B / 09e56adf… 与 FILES/SHA 一致
T-C01：补丁 133447B / 6c7333c9… 应用到空仓库得到 contract-baseline.md 131918B / f3112104…，与交付 cmp exit 0
     内嵌自检脚本实跑：OK；codes: MEMORY=40 ledger_new=5 governance=21 refusal=4 embedding=10；exit=0
```

- `check-deps.py`/`check-unsafe.sh` 未重跑（T-I22 未改 Cargo.toml/Cargo.lock/scripts；T-I11/T-I22 文档与上一轮同口径；本沙箱无 gcc/cc 未跑 cargo test/deny/audit；引用 T-V22 独立验证与交付证据，不冒充全量复跑）。

---

## 3. 跨文档重复维护核对（裁定 §7.3 对照）

裁定 §7.3（`adjudication:191-204`）权责：
- `ledger-lifecycle.md`：当前累计/分层计数与错误码实现状态唯一权威；
- `ledger-format.md`：**仅保留 T-I11 阶段冻结快照（T-I11 层计数与 T-I11 当时实现状态，含 #29/#32 当时未实现的历史事实）**，明标“T-I11 阶段快照” + 交叉指引；不得另写当前总计数/最新状态；
- `workspace-skeleton.md`：仅维护骨架/依赖/构建/审计事实；**测试用例计数与错误码实现状态不再复制**，改为交叉引用 `ledger-lifecycle.md`；骨架期 4 测试仅作 T-I10 历史层标注；
- `contract-baseline.md`：仅错误码词汇与语义权威，不维护测试计数/实现阶段状态；
- 任务图/裁定记录：不复制测试计数与实现状态明细。

实测符合项：三份文档数字本身无矛盾（基线 23/22 pass/1 ignored；叠加后 53/52 pass/1 ignored；#29/#32 已实现且 lifecycle/契约/代码一致）；task graph 未复制计数明细（grep `53 用例\|52 passed\|23 用例\|22 passed` 0 命中）；contract-baseline 不维护计数。

实测不符合项（详见 §4）：
- `workspace-skeleton.md` 仍复制分层计数 8 行（`:10,16,31,171,175,391,398,437`）。
- `ledger-format.md` 仍复制当前总计数 5 行（`:9,284,286,340,500`），且 `:213/:216` 将 #29/#32 改写为“已实现（T-I22…）”、`:226` 称“上表状态为文档同步快照”，不再是 T-I11 阶段冻结快照（含当时未实现历史事实）。
- `ledger-lifecycle.md:30` 仍声明“`ledger-format.md` 保持 T-I11 冻结基线原样……本补丁不改写其中 §5.2/§5.5/§6.1 的 T-I11 范围表述；T-I22 之后……以本文件为准”，与当前 `ledger-format.md` 已写入 T-I22 #29/#32 已实现状态及叠加 53 计数的实际内容相互矛盾（T-I22 未改该文件，但内容已被 T-I11 侧同步改写）。

---

## 4. 本轮发现（编号与归属）

### G10R-01【中｜§7.3 权责未落实】`workspace-skeleton.md` 仍多处复制测试计数，未改为交叉引用

- **位置**：`docs/deliveries/T-I11/workspace-skeleton.md:10,16,31,171,175,391,398,437`；裁定 `adjudication:199,203`；对照唯一权威 `ledger-lifecycle.md:10,357-368,415,502`。
- **证据**：
  - §7.3 要求 workspace “测试用例计数与错误码实现状态不再复制；改为交叉引用 `ledger-lifecycle.md`；骨架期 4 测试仅作 T-I10 历史层标注”，执行要求再次写“workspace-skeleton 删除/改写重复计数为引用”。
  - 实测 `grep -nE '53 用例|52 passed|23 用例|22 passed' workspace-skeleton.md` 命中 8 行：`:10`（结论含“基线层 23 用例/22 passed/1 ignored”“叠加 T-I22 后全仓 53 用例/52 passed/1 ignored”）、`:16`、`:31`、`:171`（原始输出摘要 `total: 22 passed...`）、`:175`（整段分层统一口径）、`:391`、`:398`、`:437`（命令与期望输出再次列 53/52）。
  - 其中原始 `cargo test` 输出（`:171`）可视为证据，但 `:10/:16/:31/:175/:391/:398/:437` 属于主动维护/复述当前计数与基线计数，已超出“骨架/依赖/构建/审计事实”且在文档内多处重复。
- **影响**：同一事实仍由 lifecycle（唯一权威）与 workspace 多处并行维护；后续测试数变化时需同步修改多处，仍会派生出 G10-03 同样的分叉风险。属文档治理问题，不影响代码/测试/验收结论。
- **建议归属**：`dsh-eng-manager` 派 T-I11 文档负责人：workspace 删除/改写上述计数为“测试计数见 `ledger-lifecycle.md` §9.1（T-I11 基线层与 T-I22 叠加层均在该处维护）；本文件仅保留 T-I10 骨架期 4 测试历史标注”，并重卷 T-I11 补丁/更新清单哈希。

### G10R-02【中｜§7.3 权责未落实】`ledger-format.md` 未保留 T-I11 阶段冻结快照，改写当前错误码状态并复制当前总计数

- **位置**：`docs/deliveries/T-I11/ledger-format.md:9,213,216,226,283-284,286,340,500`；裁定 `adjudication:197-198,203`；`ledger-lifecycle.md:30`。
- **证据**：
  - §7.3 要求 ledger-format “仅保留 T-I11 阶段冻结快照（T-I11 层计数与 T-I11 当时实现状态，含 #29/#32 当时未实现的历史事实）”“明标 T-I11 阶段快照”“不得把旧状态当作当前状态”“其他文档不得另写当前总计数/最新状态”。
  - 实际 `:213`/`:216` 已将 #29 `MEMORY_PURGE_INCOMPLETE`、#32 `MEMORY_SCOPE_DENIED` 状态写成 **已实现**（T-I22 ledger-lifecycle…），与“保留 T-I11 当时未实现的历史事实”相反；`:226` 标注为“上表状态为文档同步快照”而非“T-I11 阶段快照”；这使当前实现状态同时在 lifecycle §7.1 与 ledger-format §5.3 两处维护。
  - `:9,:284,:286,:340,:500` 多处写入“叠加 T-I22 后全仓 53 用例 / 52 passed / 1 ignored”（grep `53 用例|52 passed` 命中 5 行），与 §7.3 “仅保留 T-I11 层计数、当前总计数不得另写”不符（虽附有“以 lifecycle 为准”指引，但仍复制了当前总计数）。
  - `ledger-lifecycle.md:30` 同时声明 `ledger-format.md` “保持 T-I11 冻结基线原样……T-I22 之后……以本文件 §2–§9 为准”，与 ledger-format 当前实际含 T-I22 已实现状态/叠加计数的内容矛盾。
- **影响**：错误码状态与当前总计数仍双写（lifecycle + ledger-format），并存在“阶段快照 vs 当前状态”术语冲突；§7.3 的“同一事实只在一处维护”目标未达成。属文档治理问题，不改变实现/测试事实（#29/#32 确实已实现；53/52/1 确为实测）。
- **建议归属**：`dsh-eng-manager` 派 T-I11/T-I22 文档负责人：ledger-format 恢复/保留 T-I11 阶段快照口径（#29/#32 当时未实现历史事实 + 显式“T-I11 阶段快照”标记 + 交叉指引“当前状态见 lifecycle §7.1/§7.2”），删除叠加 53/52 等当前总计数副本（仅在交叉指引中指向 lifecycle）；T-I22 文档 `:30` 同步说明“冻结基线以当时快照为准、当前状态以本文为准”，或明确不再声称 ledger-format 未含 T-I22 扩展；按交付规则重卷补丁/更新 FILES/SHA 后再复核。

---

## 5. U-01/U-02/U-03 与 G10-06 记录核对（只确认，不修复）

| 项 | 记录 | 独立事实核对 | 结论 |
|---|---|---|---|
| U-01 旧基线补丁 `60e9af86…` 不可得 | T-V22 `:23,248`（报告哈希 `f3b5cc74…` 未变） | `find "$SH" -type f -exec sha256sum {} + \| grep '^60e9af86'` 无匹配；当前 T-I11 补丁为 `833f3d7b…`；旧快照仅作文本历史引用 | **如实记录、未被静默修复** |
| U-02 文档内联“待裁定”历史措辞 | T-V22 `:249` | `ledger-lifecycle.md:29,148,226,227,262,319,336-339,537` 仍含“待裁定”；§7.2 `:330` 总括指引覆盖全文并指向 §6.6/裁定记录；`ledger-format.md` 未出现“待裁定” | **如实记录、未被静默修复** |
| U-03 两个子进程 helper 未 `#[ignore]`、空跑计 passed | T-V22 `:250` | `erasure_lifecycle.rs:704-705`、`ledger_writer_lock.rs:157-158` 无 `#[ignore]`；`ledger_concurrency.rs:179-181` 的 `crash_child_helper` 有 `#[ignore]`；`ledger-lifecycle.md:368` 已如实写明不一致；测试计数 52 passed 含 2 辅助 | **如实记录、未被静默修复** |
| G10-06 `LIFECYCLE_IMPLEMENTED` 无测试、两新码字符串仅外部探针；T-G11-13 旧债 | 前轮共享报告 `governance/T-G10/T-G10-core-migration-review.md`（G10-06） | 当前树 tests 中 `LIFECYCLE_IMPLEMENTED`=0、`LEDGER_PURGE_ALREADY_COMPLETED`/`LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` 字符串断言=0；源码/测试与上轮一致；T-V22 未单列 G10-06（仅 U-01/02/03），管理 §7 也未复述（低优先技术债，未声称修复） | **如实保留、未被悄悄修复**；如管理侧需归档可在技术债任务补记（非本轮阻塞） |

---

## 6. 结论与下一步

- **判定：仍有发现**（G10R-01 / G10R-02，均中，属 G10-03 文档收口未按裁定 §7.3 权责完全落实；无实现、测试、哈希、清单、契约基线阻塞）。
- **已闭合/通过**：G10-01、G10-02、G10-04、G10-05；三条应用链（20/30/38 文件）与文档 `cmp`、T-I11/T-I22 清单 22/22 及 SHA、T-C01 重建 `f3112104…` + 自检 `ledger_new=5`、U-01/U-02/U-03 记录真实且未修、T-V11/T-V22 哈希核对一致。
- **归属**：G10R-01/G10R-02 → `dsh-eng-manager` 派 T-I11/T-I22 文档负责人按 §7.3 重新收口（workspace 去重复计数改引用；ledger-format 恢复 T-I11 阶段快照并交叉引用；lifecycle `:30` 同步措辞），重卷 T-I11 文档/补丁并更新清单哈希后复审。
- 在两项文档权责收口前，本轮不标“干净”，不作为最终交付基线；实现与验证层结论不受影响。
