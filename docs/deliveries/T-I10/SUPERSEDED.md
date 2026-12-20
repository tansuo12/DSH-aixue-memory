# SUPERSEDED — T-I10 workspace-skeleton.md

- **权威版本（唯一）**：`docs/deliveries/T-I11/workspace-skeleton.md`
  - 字节数：**36002B**
  - SHA-256：`8accfdb2666aded3daa095a109cfd3e0208c5a2385c3f1844482beca5248b722`
  - 与 T-I11 补丁内 `docs/rust-rewrite/workspace-skeleton.md` 逐字节一致（`cmp` exit 0）；同批 `ledger-format.md` 为 44720B / `f7761dfd4a28a10b92e405398566c9bcb52ecff7c433e911f0395d21fe8870cd`，补丁 `T-I11-sqlite-ledger.patch` 为 358251B / `0e2e678464c159683764e8fe3411fc70eebeb50da728f64bfc13b2c96b580eb5`。
- 本目录（`docs/deliveries/T-I10/`）**不再保留任何 workspace-skeleton.md 副本**：已按收口要求移除 `T-I10/workspace-skeleton.md`、`T-I10/T-G11-08/workspace-skeleton.md` 与 `T-I10/skeleton/docs/rust-rewrite/workspace-skeleton.md`；本文件是 T-I10 目录内唯一指向权威版本的说明。
- 历史快照哈希（仅作审计追溯，均已作废，不得作为当前事实）：
  - T-I10 骨架期快照：`4a1aef82fa88fe5103460536274c03aa386953b2c3acb0ab0582f4dac79d8098`（31369B）；
  - T-G11-08 合并期草稿：`12f6304dd6deb15a0a2ec4c20ffc4826be4f0310fa5cfa3e79b12d86edc09e71`（42580B）；
  - 冲突前 T-I11 版本：`5de438b3746b13cb5ce5627f2eb46cb60a8e5dcb2014ca058568ef4bc5bad586`（36414B）；
  - 上一轮合并版 T-I11 固定哈希（R-01/R-03 文档修订前）：`workspace-skeleton.md` `661742ea…`（36609B）、`ledger-format.md` `914ee72f…`（42562B）、补丁 `60e9af86…`（356510B），已作废；
  - R-01/R-03 修订版 T-I11 哈希（G10-03 文档修订前）：`workspace-skeleton.md` `8827f527…`（37081B）、`ledger-format.md` `7e2e997b…`（43939B）、补丁 `281d4a48…`（358505B），已作废；
  - G10-03 文档修订版 T-I11 哈希（冻结快照收口前）：`workspace-skeleton.md` `77d5783d…`（38428B）、`ledger-format.md` `af0caf18…`（46477B）、补丁 `833f3d7b…`（362398B），已作废；
  - 冲突前两方补丁：`1ed98fa80bd820a9973e77909d0509cd2e979ea2f0ffda31207edeceafef624b` 与 `68a04ce6a3684351202dca3ec981344016e0ea6705c1049828969fbf28dcbb89` 均作废。
- T-G11-08 修复件：`T-I10/T-G11-08/check-deps.py`（13336B，sha256 `4c69fae51257dd2eb79958ed95148164e64acc6b8e1ad975c7c266c29119e34b`）已合入 T-I11 最终补丁（`scripts/check-deps.py` 同哈希）；`T-I10/T-G11-08/report.md` 与相关证据保留为 T-I10 侧历史修复记录。
- 说明：`T-I10/T-I10-workspace-skeleton.patch` 作为历史补丁仍按原样内嵌 T-I10 骨架期旧文档（`4a1aef82…`）；在空仓库依次应用 T-I10 与 T-I11 补丁后，仓库内的 `docs/rust-rewrite/workspace-skeleton.md` 即上述权威版本。
- 当前依赖/测试/审计事实以 T-I11 权威副本与最终补丁为准；本目录顶层不再提供 `workspace-skeleton.md`。
