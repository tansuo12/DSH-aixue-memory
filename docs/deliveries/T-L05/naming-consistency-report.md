# T-L05 命名统一与历史 Rust 路线隔离治理报告

> **历史口径说明（2026-12-20 官方基线修正）**：本报告为 T-L05 历史治理报告，原文保留。文中旧术语与旧规则（含 9 个 TS 包整体/单包/压缩包的旧称及“参照本体/参照包/9 个 TS 参照包（参照本体）”等写法）均为**历史口径，已被 2026-12-20 官方基线修正取代**。9 个 TS 包现定性为**历史非官方 TS 包快照**（来源不可核验、非官方公开仓库），不得再称旧称或视为官方参照；官方 DSH 实际对照面、现行术语与排期边界见 `docs/rust-rewrite/dsh-official-baseline.md`。以下旧术语仅作历史记录，不再作为现行规范或后续排期依据。

> **测试数口径（GOV-05，2026-12-23 治理标注）**：本报告内测试/计数（如 T-I16 `cargo-test.log` 112 passed / 0 failed / 1 ignored、SPDX 69/69 等）均为 2026-12-20 历史值，无对应 CI run 原始输出，属**未锚定历史值**；**当前测试数以 CI run 原始输出为唯一事实源**（当前成员/包/CI 事实见 `docs/rust-rewrite/workspace-skeleton.md`、`SECURITY.md`、`.github/workflows/ci.yml` 与 `docs/rust-rewrite/napi-integration.md`）。历史数字保留不撤。

| 项 | 值 |
|---|---|
| 任务 | T-L05 命名统一与历史 Rust 路线隔离（治理视角，只发现与提出改动清单，不改实现/不改他人交付物） |
| 责任角色 | 合规 `dsh-consistency-governor`（只发现不修复；不认证行为正确性） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 被扫描对象 | `docs/deliveries/T-I10/`、`docs/deliveries/T-I11/`、`docs/deliveries/T-I16/`、`docs/deliveries/T-I22/`、`docs/deliveries/T-C01/`、`docs/deliveries/T-C02/` 当前件；`docs/`（本地共享的 `rust-rewrite/docs/`，对应仓库 `docs/rust-rewrite/`）；rev2 任务图（按 `docs/dao-rust-task-graph-routing-2026-12-19.md` 当前件扫描）；`deliveries/T-L01/`、`docs/deliveries/T-L02/`（本工作区不存在，见 §1.1） 【外部历史】 |
| 性质 | 仅治理发现与可执行改动清单；**未修改任何他人交付物、未修改实现代码、未读取/克隆/建分支/建 PR**；修复后须全量重扫 |
| 结论 | **不干净，不可宣称命名统一完成**。`AIDao`/`AIxue/AIDao`/`Rust 移植交接包` 字面零命中，但现行文档仍普遍以「交接包」「9 个 DAO 包/9 包/DAO 包」指代 9 个 TS 参照包，任务指定的「参照本体/参照包」**0 命中**；历史产物仍有未隔离的旧哈希与旧路径；T-I16 新增稳定错误码未按 §6.6 口径登记（对外契约，升级经理）；T-L01/T-L02 材料缺失，覆盖未闭合 |

---

## 0. 结论摘要

1. **零命中不等于无漂移**：检索词 `AIDao`、`AIxue/AIDao`、`Rust 移植交接包`、`AIxue/AIDao-memory` 在全部 16 个 Markdown 扫描件中 **0 命中**，但文档仍用大量「交接包」「9 个 DAO 包」「9 包」「DAO 包」指代参照本体/参照包；「参照本体」「参照包」为 **0 命中**。命名目标**未落地**（见 T-L05-02）。
2. **对外契约漂移（高，需升级）**：T-I16 引入 24 个稳定错误码字符串，其中 23 个不在 T-C01 契约基线中（`EMBEDDING_CONFIG_INVALID` 已在 §6.5；`EMBEDDING_CREDENTIAL_MISSING` 及 `CONFIG_*`/`PERSONA_*`/`SKILL_*`/`EXTENSION_*` 共 23 个未登记），与「新码必须登记契约基线并标注来源/是否旧基线码」的口径不一致；T-I16 文档还把 `EMBEDDING_CREDENTIAL_MISSING` 误称为「沿用交接包稳定码」（见 T-L05-01）。
3. **历史路线隔离不彻底**：T-I10 `T-G11-08/report.md` 中段仍保留已作废哈希与不存在的 `T-G11-08/workspace-skeleton.md` 声明；T-I10 历史补丁/骨架副本未加显式历史横幅；rev2 任务图仍有多处旧交付路径（`patches/`、`verification/`）和旧工作区路径（见 T-L05-03/04/09/10/12）。
4. **事实漂移**：T-I16 将 workspace 扩为 5 个成员 crate 后，权威 `docs/deliveries/T-I11/workspace-skeleton.md` 仍写 4 个成员 / 4 个 crate / 35 包；T-I22 文档在已裁定登记后仍多处保留「待裁定」状态（见 T-L05-05/06）。
5. **术语不一致**：`standalone 形态` 与 `独立形态` 混用；`冷库`/`冷索引`/`冷检索` 混用；`sidecar` 被当作形态名（应为「DSH 插件形态/插件形态 sidecar 适配层」）（见 T-L05-07）。
6. **可移植性/旧路径**：当前交付文档仍内嵌沙箱绝对路径 `<历史工作区>`、`<历史工作区>/...`，非 `$DELIVERY` / 相对路径占位（见 T-L05-08）。
7. **覆盖未闭合**：本工作区不存在 `deliveries/T-L01/`、`docs/deliveries/T-L02/` 当前件；不存在独立「rev2」任务图文件（见 T-L05-11）。修复清单仅覆盖已存在文件，不能据此判 T-L05 干净。 【外部历史】
8. **合规声明**：本报告未写入密钥、`.env*`、个人数据或未脱敏日志；未修改任何既有交付物；本交付只新增本报告及其文档补丁。

---

## 1. 扫描范围、命令与未命中声明

### 1.1 扫描范围与路径映射

| 扫描对象 | 本工作区路径 | 状态 |
|---|---|---|
| `docs/deliveries/T-I10/` | `docs/deliveries/T-I10/`（`SUPERSEDED.md`、`skeleton/README.md`、`T-G11-08/report.md`、补丁/清单/证据） | 存在 |
| `docs/deliveries/T-I11/` | `docs/deliveries/T-I11/`（`ledger-format.md`、`workspace-skeleton.md` 等当前件） | 存在；SHA256SUMS 全量 OK |
| `docs/deliveries/T-I16/` | `docs/deliveries/T-I16/`（`config-extensions.md` 等当前件） | 存在；SHA256SUMS 全量 OK |
| `docs/deliveries/T-I22/` | `docs/deliveries/T-I22/`（`ledger-lifecycle.md` 等当前件） | 存在；SHA256SUMS 全量 OK |
| `docs/deliveries/T-C01/` | `docs/deliveries/T-C01/`（`contract-baseline.md` 与补丁） | 存在 |
| `docs/deliveries/T-C02/` | `docs/deliveries/T-C02/`（`ui-contract-baseline.md` 与补丁） | 存在 |
| `docs/rust-rewrite/` | 本地 `docs/` 即共享的 rust-rewrite 文档集（仓库内目标路径为 `docs/rust-rewrite/...`，见 T-C01/T-C02 补丁内路径） | 存在；无独立 `docs/rust-rewrite/` 子目录 |
| rev2 任务图 | 未发现文件名含 `rev2`/`Rev2` 的独立文件；按 `docs/dao-rust-task-graph-routing-2026-12-19.md` **当前件**（含 2026-12-20 T-C02/T-G11/T-I22 裁定同步段）扫描 | 以当前件覆盖 【外部历史】 |
| `deliveries/T-L01/` | 不存在 | **缺失，未验证** 【外部历史】 |
| `docs/deliveries/T-L02/` | 不存在 | **缺失，未验证** |

### 1.2 扫描命令

以下命令均在 `<历史工作区>/rust-rewrite` 执行（只读；不触仓库、不克隆、不建分支）：

```bash
cd <历史工作区>/rust-rewrite

# 1) 仓库名误认词零命中检查（排除二进制/补丁？本组只扫文本交付件）
grep -rnI -E 'AIDao|AIxue/AIDao|Rust 移植交接包|移植交接包|AIDao-memory' \
  docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md' --include='*.tsv' --include='*.txt'

# 2) 命名口径统计（16 个 Markdown 扫描件）
grep -rnI '交接包' docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md'
grep -rnI -E '9 个 DAO 包|9 个包|9 包|DAO 包|参照本体|参照包' \
  docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md'

# 3) 旧路线/历史哈希/旧路径/术语
grep -rnI -E '旧口径|待裁定|patches/|verification/|<历史工作区>/dao-rust-handoff|/trae/shared' \
  docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md'
grep -rnI -E '4a1aef82|12f6304d|5de438b3|661742ea|8827f527|77d5783d|281d4a48|305d8a47|845d53d4|60e9af86|1ed98fa8|68a04ce6|914ee72f|7e2e997b|af0caf18|833f3d7b|dea04434|942c2781|3814ca23' \
  docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md'
grep -rnI -E '冷库|冷索引|冷检索|standalone|sidecar' \
  docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 docs/deliveries/T-I22 \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs --include='*.md'

# 4) 错误码登记核对
grep -rnI -E 'CONFIG_|PERSONA_|SKILL_|EXTENSION_|EMBEDDING_CREDENTIAL|LEDGER_|MEMORY_' \
  docs/deliveries/T-C01/contract-baseline.md docs/deliveries/T-I16/config-extensions.md \
  docs/deliveries/T-I22/ledger-lifecycle.md docs/deliveries/T-I11/ledger-format.md | head -200

# 5) 交付清单完整性（独立只读核对）
for d in T-I10 T-I11 T-I16 T-I22; do (cd deliveries/$d && sha256sum -c SHA256SUMS.txt >/dev/null && echo "$d OK"); done  # 【外部历史】
```

### 1.3 命中统计

口径：`*.md`，共 **16** 个文件；命中数按出现次数（非行数）统计；同一词在不同文件有重叠属正常。

| 检索词 | 命中文件数 | 命中次数 | 说明 |
|---|---:|---:|---|
| `AIDao` | 0 | 0 | 零命中（见 §1.4） |
| `AIxue/AIDao` | 0 | 0 | 零命中 |
| `移植交接包` | 0 | 0 | 零命中（含「Rust 移植交接包」） |
| `交接包` | 12 | 220 | 现行文档主流指代方式，须统一改写 |
| `9 个 DAO 包` | 4 | 7 | 须统一为「9 个 TS 参照包」 |
| `9 个包` | 6 | 26 | 须按语境统一 |
| `9 包` | 8 | 92 | 须按语境统一 |
| `DAO 包`（含上列变体） | 多文件 | 另见 §1.2 | T-C01/dsh-baseline-recheck/intent 等 |
| `参照本体` | 0 | 0 | **目标术语尚未落地** |
| `参照包` | 0 | 0 | **目标术语尚未落地** |
| `standalone` | 7 | 21 | 多数为 `dao-standalone` 标识符；散文形式见 §3 |
| `sidecar` | 8 | 98 | 多数为当前架构组件名；形态名混用见 §3 |
| `冷库` | 2 | 8 | 与 `冷索引`/`冷检索` 混用 |
| `冷索引` | 6 | 36 | 现行术语 |
| `冷检索` | 7 | 23 | 现行术语 |
| `待裁定` | 7 | 27 | 集中在 T-I22（见 T-L05-06） |
| `T-L01` / `T-L02` / `rev2` | 0 | 0 | 语料中无引用，对应交付件缺失 |

### 1.4 未命中声明（零命中不等于无漂移）

- **检索词与覆盖范围**：`AIDao`、`AIxue/AIDao`、`AIxue/AIDao-memory`、`Rust 移植交接包`、`移植交接包`；覆盖 `docs/deliveries/T-I10`、`T-I11`、`T-I16`、`T-I22`、`T-C01`、`T-C02` 与 `docs/` 下全部 `.md`，另对 `.tsv`、`.txt`、补丁文件做过同词扫描（补丁文件命中同其内嵌文档，未出现上述词）。
- **结论边界**：零命中只说明上述字面词未出现；**不能**推出无漂移。语料实际使用的是 `交接包`/`9 个 DAO 包`/`9 包`/`DAO 包` 等价异名，以及旧路径/旧哈希/待裁定残留。
- **未覆盖**：`deliveries/T-L01/`、`docs/deliveries/T-L02/` 不存在（无法检验其是否已做过命名统一或文档同步）；`governance/`、`research/` 不在本卡指定扫描对象内（仅作为旁证，未纳入清单）；补丁内二进制/证据日志未逐字节审读。 【外部历史】

---

## 2. 发现总表

| 编号 | 级别 | 位置（证据） | 现状/影响 | 建议修复角色/任务 | 是否阻塞交付 |
|---|---|---|---|---|---|
| T-L05-01 | 高（对外契约，升级经理） | `docs/deliveries/T-I16/config-extensions.md:219-238`；T-I16 补丁 `dao-config/src/error.rs` 24 个字符串；`docs/deliveries/T-C01/contract-baseline.md:594-608`（仅 5 个 `LEDGER_*`） | T-I16 新增/暴露 24 个稳定码，其中 23 个不在 T-C01 §6.1/§6.5/§6.6；§6.6 只登记 T-I11/T-I22 的 5 个 `LEDGER_*`；`EMBEDDING_CREDENTIAL_MISSING` 被误标「沿用交接包稳定码」；新码前缀命名与登记口径不一致，调用方/验证方无单一权威词表 | **升级 dsh-eng-manager**；裁定向 §6.6 扩展登记或新增「配置域新码」节；`T-I16`（后端）改文档、`T-C01`（后端）更新契约基线；修复后 T-V16/T-G20 复核 | **是**（对外契约冻结前必须裁定） |
| T-L05-02 | 中 | 12 个文件 220 处 `交接包`、多处 `9 个 DAO 包`/`9 包`/`DAO 包`；`参照本体`/`参照包` 0 命中（详见 §3） | 命名未统一：可能把 9 个 TS 参照包误当作独立仓库/交付包；与任务要求「只称参照本体/参照包」不符 | `T-C01`/`T-C02`/`T-I11`/`T-I22`/`T-I16` 各改本交付文档并通知 `T-V*` 复核；`docs/` 由 `dsh-eng-manager` 维护；任务图同步 | **是**（T-L05 命名目标未达成） |
| T-L05-03 | 中 | `deliveries/T-I10/T-G11-08/report.md:3,54-60`（以及 `:8`） | 同一文件前半收口注已声明权威在 T-I11，后半 §3 仍写 `workspace-skeleton.md` 存在且与 T-I11 逐字节一致，并钉住 `12f6304d/42580B`、`dea04434/38495B`、`1ed98fa8/309155B` 已作废哈希；当前目录已无 `workspace-skeleton.md`（行 3 自证），构成文档内部矛盾与旧哈希 pin | `T-I10`（后端）标注/移入 `archive`，更新 `FILES.tsv`/`SHA256SUMS.txt`；`T-V11` 复核 | 否（历史目录，但发布前应清理） 【外部历史】 |
| T-L05-04 | 中 | `docs/dao-rust-task-graph-routing-2026-12-19.md:242,258,334,347,386,399,412,425,467,480,493,506,519,532,545,557,570,582,595,608,623,638,651,664,680`；另 `:52,206,281` | 任务图仍把交付物写成旧路径 `patches/...`、`verification/...`（实际为 `deliveries/<T>/...`、`governance/<T>/...`）；T-I16 卡唯一主交付物仍为 `patches/T-I16-config-extensions.patch`（实际 `deliveries/T-I16/T-I16-config-extensions.patch`）；旧工作区 `<历史工作区>/dao-rust-handoff` 未改为「参照本体解压目录（路径按环境替换）」 | `dsh-eng-manager`（任务图维护）统一改为实际交付路径并更新任务卡；`T-L02` 若承担同步则由经理转派 | 否（但误导路由/验收） 【外部历史】 |
| T-L05-05 | 中 | `docs/deliveries/T-I11/workspace-skeleton.md:10,16,19,21,72,119,135,138-144,224-225,270,301,311,318,323,428,444`；`docs/deliveries/T-I11/ledger-format.md:365-366`；T-I16 `evidence/deps.log:3`（`workspace_members=5`） | T-I16 引入第 5 个成员 crate `dao-config` 后，权威 `workspace-skeleton.md` 仍写 4 个成员/4 个 crate/`workspace_members=4`/35 包；`ledger-format.md` 阶段快照同样为 4（已标阶段快照）；README 已更新为含 `dao-config`。工作区结构事实分叉，后续 T-V16/T-G20 机械校验会误判 | `T-I11`（后端）与 `T-I16`（后端）同步：或更新权威骨架文档为 5 成员（lock 5+31=36 需复测确认），或在骨架文档明确「T-I16 起成员见 config-extensions.md」并加交叉引用；`T-V16`/`T-V11` 复核 | 否（发布前事实一致项） 【外部历史】 |
| T-L05-06 | 低 | `docs/deliveries/T-I22/ledger-lifecycle.md:29,148,226,227,262,336-339,537`（对照 `:330,546` 与 `T-C01/contract-baseline.md:594-608`） | 4 个 `LEDGER_*` 码已于 2026-12-20 裁定登记 §6.6，但 §7.2 表格状态列仍写「**待裁定**（建议登记入 §6.6）」，§2.7/§3.4/§5.1/§11.1 仍沿用「待裁定 §7」；虽 `:330` 有历史状态总注，但单看表格/条款仍会被当作当前未登记 | `T-I22`（后端）更新状态列为 `已登记（T-C01 §6.6，来源 T-I22，2026-12-20 裁定）`，在 `:148/:226/:227/:262/:537` 加「历史交付时状态，见 §7.2 裁定指引」；重卷补丁/清单 | 否（但降低误读） |
| T-L05-07 | 低 | `T-C02/ui-contract-baseline.md:463`；`task-graph:226,621`；`T-I11/ledger-format.md:9,30,118,119,120,124,269`；`T-I11/workspace-skeleton.md:445`；`T-I22/ledger-lifecycle.md:27,247,548` | 术语同义不同名：`standalone 形态` vs 规范「独立形态」；`冷库` vs `冷索引`/`冷检索`；`sidecar 形态` 偶见（sidecar 应指插件形态的可执行体/协议，非形态名） | `T-C02`（前端）改 §12 标题；`dsh-eng-manager` 在任务图统一形态名；`T-I11`/`T-I22`（后端）统一冷检索/冷索引表述；术语表见 §4 附录 C | 否 |
| T-L05-08 | 低 | `T-I22/ledger-lifecycle.md:9,482`；`T-I11/ledger-format.md:314,477-489`；`T-I11/workspace-skeleton.md:360-361,374,411`；`task-graph:52,206,281`；`docs/dao-rust-adjudication-t-c02-2026-12-20.md:5`；`T-C01/contract-baseline.md:1279` | 当前交付/任务图文档内嵌沙箱绝对路径（`<历史工作区>`、`<历史工作区>/...`），换环境后不可复现，且泄露内部目录约定 | 各归属任务改为相对路径或占位（`DELIVERY=deliveries`、`$SHARED_DELIVERIES`、`<参照本体解压根>`）；`dsh-eng-manager` 改任务图；关联 `T-I22`/`T-I11`/`T-C01` | 否 【外部历史】 |
| T-L05-09 | 低 | `docs/deliveries/T-C01/contract-baseline.md:600`；`docs/dao-rust-adjudication-t-g11-2026-12-20.md:54,65-67,71,88-90,95,154,156-157,174,183-184`；`task-graph:9,430`；`T-I22/ledger-lifecycle.md:7`；`T-I10/SUPERSEDED.md:8-17` | 旧哈希 pin 仍出现在当前面向文档/任务图中；多数已标「历史/时点/不作当前权威」，但读者仍可能机械引用；`T-C01` 契约基线正文夹带 DR-02 历史快照哈希，非契约内容 | `dsh-eng-manager` 精简任务图 `:9/:430` 为「仅保留 T-I10 补丁当前基准 + 指向裁定记录/交付目录清单」；`T-C01` 把 `:600` 历史哈希移入裁定记录引用；`T-I10` 把作废哈希清单移入 `archive/`；`T-I22` `:7` 改为指向裁定记录 §6.2 | 否 【外部历史】 |
| T-L05-10 | 信息 | `docs/dao-rust-proposal-2026-12-19.md:16-18,70,118,163,214` | 方案建议文档含 A/B/C 三方案，其中 B/C 为未采纳备选；虽标题为「方案建议（第 3 步）」，正文未在头部显式声明「现行路线为用户已采纳方案 A，B/C 仅备选记录」 | `dsh-eng-manager` 在文档头部加历史/已决策横幅（或移入 `archive/decisions/`）；不删备选内容以保留决策追溯 | 否 【外部历史】 |
| T-L05-11 | 中（覆盖缺口） | `deliveries/T-L01/`、`docs/deliveries/T-L02/` 不存在；`docs/` 无 rev2 文件名 | 任务要求的 T-L01/T-L02 当前件与 rev2 独立文件在当前工作区不可得；无法判断其是否已处理命名/旧路线，也无法对其出改动清单 | **升级 `dsh-eng-manager`**：提供 T-L01/T-L02 当前件或明确转派；rev2 任务图若另有文件请提供，否则以当前任务图件为准 | **是**（覆盖未闭合，不能判干净） 【外部历史】 |
| T-L05-12 | 低 | `deliveries/T-I10/skeleton/README.md:1-10,35`；`T-I10/T-I10-workspace-skeleton.patch:439-1010`（内嵌旧 `docs/rust-rewrite/workspace-skeleton.md`） | T-I10 历史骨架副本与补丁内嵌旧文档未带「历史快照、非当前事实」首行标注；虽 `SUPERSEDED.md:17` 有说明，但单看文件易当现行 | `T-I10`（后端）给 `skeleton/README.md` 加历史横幅；保持补丁可应用链不变，在补丁说明/任务卡标明内嵌文档为历史快照；如需归档则同步更新 `FILES.tsv`/`SHA256SUMS.txt` | 否 【外部历史】 |

---

## 3. 可执行改动清单（按文件分组）

> 说明：本节只给建议文本，**不直接修改他人交付物**；各文件归属角色执行后须重卷对应补丁（补丁内嵌同名文档需 `doc-cmp` 一致，并重算 `FILES.tsv`/`SHA256SUMS.txt`），再由对应 `T-V*`/治理复核。
> 通用替换口径（附录 A）：整体称「参照本体」；单个 TS 包称「参照包 `<pkg>`」；首次出现可写「参照本体（9 个 TS 参照包，压缩包文件名 `dao-rust-handoff-2026-12-19.zip`）」；不得再用「交接包」「9 个 DAO 包」指代它们。「交接包」若确指压缩包，改写为「参照本体压缩包」。

### 3.1 `docs/deliveries/T-I10/`

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `T-I10/T-G11-08/report.md:54-60` | §3 写 `workspace-skeleton.md` 与 T-I11 逐字节一致，钉住 `12f6304d…`/`dea04434…`/`1ed98fa8…` 等已作废哈希；与 `:3` 收口注矛盾 | 改写为：「以下为 T-G11-08 交付时点历史记录，哈希/文件状态已作废；当前唯一权威见 `:3` 所列 `docs/deliveries/T-I11/` 当前件与目录清单。」或把 `:54-60` 移入 `T-G11-08/archive/` 历史片段；不得再声称为当前事实 | `T-I10`（后端） |
| `T-I10/T-G11-08/report.md:3,8` | 历史哈希与「保留当时记录」说明 | 保留 `:3` 收口注；删除/降级 `:54-60` 与 `:8` 的「本次修复」为历史时点记录，加统一历史标注 | `T-I10`（后端） |
| `T-I10/T-G11-08/` | `check-deps.py` 与 T-I11 合入版同哈希（`4c69fae5…`），`report.md` 为历史修复记录 | 加 `HISTORICAL.md` 一行「本目录为 T-G11-08 历史修复记录，当前脚本见 T-I11 补丁 `scripts/check-deps.py`」；或整体移入 `T-I10/archive/T-G11-08/` 并同步 `FILES.tsv`/`SHA256SUMS.txt`/任务图引用 | `T-I10`（后端） |
| `T-I10/SUPERSEDED.md:8-17` | 已明确历史作废清单，但旧哈希表仍留在当前交付顶层 | 保留说明；建议把 `:9-15` 旧哈希清单移到 `T-I10/archive/historical-hashes.md`（或本文件明确「仅审计附录」段）；当前基准只保留 `:4-7` 与 `09e56adf…` | `T-I10`（后端） |
| `T-I10/skeleton/README.md:1-3` | 「本仓库为 DSH-DAO 的 Rust 重写底座，当前只包含 T-I10 工作区骨架…」无历史横幅 | 首行前加：「> 历史骨架期副本（T-I10）；不作当前事实，权威文档见 `docs/deliveries/T-I11/workspace-skeleton.md`。」；或整体移入 `archive/` | `T-I10`（后端） |
| `T-I10/T-I10-workspace-skeleton.patch:439-1010` | 内嵌旧 `docs/rust-rewrite/workspace-skeleton.md`（骨架期 `4a1aef82…` 内容），仍作为补丁链第一段 | 不改补丁内容（保持可干净应用链）；在 `SUPERSEDED.md` 与任务图 T-I10 卡明确「内嵌文档为历史快照，应用 T-I10+T-I11 后以 T-I11 当前件为准」；禁止把该内嵌文档当当前口径 | `T-I10`/`T-L02`（后端/文档同步）；经理同步任务图 |

### 3.2 `docs/deliveries/T-I11/`

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `ledger-format.md:7,74,150,179,262,507,531` | 以「交接包」指代参照本体/参照包（如 `交接包 dao-memory-store/src/...`、`交接包 contracts.ts`、`未修改主仓库根与交接包`） | 逐行按语境替换：`交接包`→`参照本体`（整体）或 `参照包`（具体包，如 `参照包 dao-memory-store`）；`:531` →「未修改主仓库根与参照本体/参照包」；保留压缩包文件名时写「参照本体压缩包 `dao-rust-handoff-2026-12-19.zip`」 | `T-I11`（后端） |
| `ledger-format.md:9,118,119,120,124` | 「冷库 `sqlite-store.ts`」「与冷库一致」「冷库 `BUSY_TIMEOUT_MS`」「冷库的 `mmap_size`」 | 「冷索引 SQLite（`dao-memory-cold`） `sqlite-store.ts`」「与冷索引 SQLite 配置一致」；统一术语见附录 C | `T-I11`（后端） |
| `ledger-format.md:30,269` | 「不实现回忆/检索/BM25/冷库/…」「回忆/冷库/业务工具」 | 改为「回忆/检索/BM25/冷检索（冷索引）/…」 | `T-I11`（后端） |
| `ledger-format.md:314,477-489` | 夹具候选与手工步骤写死 `<历史工作区>/rust-rewrite/deliveries`、`<历史工作区>/dsh-dao-rust-clean` | `:314` 改为「共享交付目录 `deliveries/T-B02/rust-rewrite-synthetic/synthetic`（路径按环境替换）」；`:477` 改为 `DELIVERY=${DELIVERY:-deliveries}`；工作目录用 `$WORKDIR` 占位 | `T-I11`（后端） 【外部历史】 |
| `ledger-format.md:365-366` | T-I11 阶段快照 `workspace_members=4`、`4/4` | 保留阶段快照；加脚注「T-I16 后 workspace 成员与 unsafe 检查数以 `config-extensions.md`/`workspace-skeleton.md` 当前件为准」并指向交叉引用（与 T-L05-05 联动） | `T-I11`（后端） |
| `workspace-skeleton.md:255,357,461` | 3 处「交接包」 | 分别改为「参照本体 UI 基线」「不修改主仓库根与参照本体」「未修改主仓库根、参照本体、T-B01/T-B02/T-C01 交付物」 | `T-I11`（后端） |
| `workspace-skeleton.md:10,16,19,21,72,119,135,138-144,224-225,270,301,311,318,323,428,444` | T-I16 后仍写 4 个成员/4 个 crate/35 包/`workspace_members=4`/`4/4` | 与 `T-I16` 联动：更新为 5 个成员 crate（含 `dao-config`）、lock 合计按 T-I16 复测（5 工作区 + 31 外部 = 36）、`unsafe` 5/5、`workspace_members=5`；或明确本文件仅 T-I10/T-I11 骨架事实并指向 `config-extensions.md` §11 当前事实（不再复制易漂移计数）。涉及文案/数字改动后重跑证据并重卷补丁 | `T-I11`（后端）+ `T-I16`（后端，提供实测数）；`T-V11`/`T-V16` 复核 |
| `workspace-skeleton.md:360-361,374,411` | 手工步骤 `DELIVERY=<历史工作区>/...`、`<历史工作区>/dsh-dao-rust-clean` | 改为 `DELIVERY=${DELIVERY:-deliveries}`、`WORKDIR=${WORKDIR:-/tmp/dsh-dao-rust-clean}` 等占位 | `T-I11`（后端） |

### 3.3 `docs/deliveries/T-I22/`

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `ledger-lifecycle.md:18,19,31,105,135,137,195,214,217,239,240,510,562` | 「交接包」13 处（如「对齐交接包 `dao-memory-store/...`」「与交接包 TS 的差异」「按交接包语义」） | 改为「参照本体」/「参照包」：如 `:135` 标题「与参照本体 TS 的差异（诚实说明）」；`:137` 表头「参照本体 TS」；`:562`「未修改主仓库根、参照本体与 T-I10/T-I11/T-B01/T-B02/T-C01 既有交付物」 | `T-I22`（后端） |
| `ledger-lifecycle.md:29,148,226,227,262,336-339,537` | 已登记后仍写「待裁定 §7」「**待裁定**（建议登记入 §6.6）」 | `:336-339` 状态列改为「**已登记**（`T-C01` §6.6，新格式新增，来源 T-I22，2026-12-20 裁定）」；`:29` 改为「4 个不在基线 `40+1` 内的码在 §7.2 逐条列明并按 2026-12-20 裁定登记」；`:148/:226/:227/:262` 去掉「待裁定」或改为「见 §7.2 裁定指引」；`:537` 改为「新码列明并按裁定登记：§7.2 列 4 个新码，均登记 §6.6；2 个基线码按基线语义实现」 | `T-I22`（后端） |
| `ledger-lifecycle.md:9,482` | 「交付副本」与 `DELIVERY=` 使用 `<历史工作区>` 绝对路径 | `:9` 改为「交付副本 `docs/deliveries/T-I22/`（仓库文档路径 `docs/rust-rewrite/ledger-lifecycle.md`）」；`:482` 改为 `DELIVERY="${DELIVERY:-deliveries}"`，临时目录用 `$WORKDIR` 占位 | `T-I22`（后端） |
| `ledger-lifecycle.md:27,247,548` | 使用「冷索引/别名向量索引」 | 保留「冷索引」为 SQLite 投影；首次出现处可写「冷检索（冷索引）」，避免与 `冷库` 混用；与附录 C 对齐 | `T-I22`（后端） |
| `ledger-lifecycle.md:7` | 前置输入引用 `281d4a48…` 时点快照 | 保留但统一为「历史时点快照，引用 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.2/§6.4；当前以交付目录清单为准」，减少独立哈希 pin 数量 | `T-I22`（后端） 【外部历史】 |

### 3.4 `docs/deliveries/T-I16/`

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `config-extensions.md:27,28,107,147,157,181,198,199,202,204,205,207,211,236,247,248,254,414` | 「交接包」18 处（含「交接包基线缺口」「交接包差异」「交接包 schema」等） | 按语境替换为「参照本体」或「参照包」：`:27`「参照本体基线缺口」；`:202` 标题「`embedding.truncate` 明确口径（参照本体差异）」；`:236` 见下行；`:414`「参照本体 schema 允许字面凭据」 | `T-I16`（后端） |
| `config-extensions.md:10,21,27,34,139,254` | 「9 包」6 处（如「9 包配置契约」「9 包内没有 skill 配置字段」） | 改为「9 个 TS 参照包」或「参照本体」；如 `:21`「参照本体 9 个 TS 参照包的配置契约」；`:254`「参照本体 9 个 TS 参照包内没有 skill 配置字段/加载器」 | `T-I16`（后端） |
| `config-extensions.md:225-236`（尤其 `:229`） | 错误码表把 6 个字段码简写为 `CONFIG_FIELD_UNKNOWN / TYPE / REQUIRED / RANGE / STEP / ENUM`，未写全前缀 | 改为完整稳定字符串逐项列名：`CONFIG_FIELD_UNKNOWN`、`CONFIG_FIELD_TYPE`、`CONFIG_FIELD_REQUIRED`、`CONFIG_FIELD_RANGE`、`CONFIG_FIELD_STEP`、`CONFIG_FIELD_ENUM`；其余行同样使用完整字符串 | `T-I16`（后端） |
| `config-extensions.md:236` | `EMBEDDING_CONFIG_INVALID / EMBEDDING_CREDENTIAL_MISSING` 标注「沿用交接包稳定码」 | 拆开写：「`EMBEDDING_CONFIG_INVALID` 沿用 T-C01 §6.5 基线码；`EMBEDDING_CREDENTIAL_MISSING` 为本卡新增稳定码（须按 T-L05-01 裁决定登记）」。在 `:219-238` 增加「新码登记」注记：本表 `CONFIG_*`/`PERSONA_*`/`SKILL_*`/`EXTENSION_*` 及 `EMBEDDING_CREDENTIAL_MISSING` 当前未列入 `contract-baseline.md` §6.6，待经理裁定登记口径 | `T-I16`（后端）+ `T-C01`（后端）+ 经理裁定 |
| `config-extensions.md:404-406` | 依赖/unsafe 写 5/5 crate，与 T-I11 骨架的 4/4 并存 | 与 T-L05-05 联动：以本文件/实测为当前数，T-I11 骨架同步或增加指向本文件的交叉引用 | `T-I16`（后端）+ `T-I11`（后端） |
| `T-I16-config-extensions.patch:7971+` | 内嵌 `docs/rust-rewrite/config-extensions.md` 当前副本 | 文档改动后由 `T-I16` 重卷补丁、重算 `FILES.tsv`/`SHA256SUMS.txt` 并重跑 `doc-cmp` | `T-I16`（后端） |

### 3.5 `docs/deliveries/T-C01/contract-baseline.md` 与 `docs/deliveries/T-C01/contract-baseline.md`（两份当前字节一致，须同步改）

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `contract-baseline.md:6,7,11,41,473,484,533,614,705,709,711,712,718,719,749,755,804,831,1294,1304,1306,1310` | 「交接包」22 处（含 `:6`「行为基线：交接包 `dao-rust-handoff-2026-12-19.zip`」、`:7,:11` 路径约定、`:533` 迁移错误码说明等） | 按语境替换为「参照本体」/「参照包」。示例：`:6`「行为基线：参照本体（9 个 TS 参照包，压缩包 `dao-rust-handoff-2026-12-19.zip`），源仓库 commit …」；`:7`「不在参照本体 `docs/` 内」；`:11`「均指参照本体内 `packages/experimental/<pkg>/...`；`docs/...` 指参照本体内 `docs/...`」；`:533`「参照本体未定义迁移错误码常量」；其余按附录 A 机械替换 | `T-C01`（后端）；`docs/` 副本由经理/文档维护角色同步 |
| `contract-baseline.md:19` | 「9 个 DAO 包全量交付（含 React UI）」 | 「参照本体 9 个 TS 参照包全量行为等价交付（含 React UI）」 | `T-C01`（后端） |
| `contract-baseline.md:47,191,918` | 「9 个包基线」「9 个包的配置字段与默认值」「9 个包基线」 | 「9 个 TS 参照包基线」「9 个 TS 参照包的配置字段与默认值」 | `T-C01`（后端） |
| `contract-baseline.md:34,35,41,42,481,705,711,718,719,721,739,749,751,1295,1311` | 「9 包」15 处 | 按语境改为「9 个 TS 参照包」或「参照本体」；如 `:34`「9 个 TS 参照包源码…」；`:41`「参照本体 `MANIFEST.json`」 | `T-C01`（后端） |
| `contract-baseline.md:594-608`（尤其 `:596`） | §6.6 只列 5 个 `LEDGER_*` 新码，无 T-I16 新码登记节 | 按 T-L05-01 裁定后扩展：新增/扩展「新格式/新配置域新增码」登记表，列明 23 个 T-I16 新码来源与「非旧基线码」；或明确指出这类内部配置码不入对外词表并说明理由。不得在未裁定前默认「已登记」 | `T-C01`（后端）+ 经理裁定 |
| `contract-baseline.md:600` | 契约基线正文夹带 DR-02 历史快照大小/哈希 `54081B / 845d53d4…` | 改为「T-I22 当前件以交付目录为准；历史时点快照与裁定见 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.4」，移除正文中的旧哈希数值 | `T-C01`（后端） 【外部历史】 |
| `contract-baseline.md:1279` | 自检示例写死 `<历史工作区>/work/handoff`、`<历史工作区>/docs/...` | 改为示意占位：`HANDOFF=<参照本体解压根> DOC=<docs/deliveries/T-C01/contract-baseline.md 路径> python3 <脚本>` | `T-C01`（后端） |

### 3.6 `docs/deliveries/T-C02/ui-contract-baseline.md`

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `ui-contract-baseline.md:7` | 表项「基线包」 | 改为「参照包」：`参照包 @deepseek-ai/dsh-client-ui-dao-memory v0.3.0-rc.2`（与术语表一致） | `T-C02`（前端） |
| `ui-contract-baseline.md:8,9,213,526,590` | 「交接包」5 处：`:9` 表项名「交接包」；`:8`「交接包所记录的 DSH 基线提交」；`:213`「交接包 `src/types.ts`」；`:526`「把交接包解压」；`:590`「交接包 `src/types.ts`」 | `:9` 表项名「参照本体压缩包」，值保留文件名/hash；`:8`「参照本体所记录的 DSH 基线提交」；`:213/:590`「参照包 `client-ui-dao-memory/src/types.ts`」；`:526`「把参照本体压缩包解压到验证者工作区」 | `T-C02`（前端） |
| `ui-contract-baseline.md:463` | 标题「standalone 形态需解耦的 DSH 客户端服务点」 | 改为「独立形态需解耦的 DSH 客户端服务点」（正文已用「独立形态」，无需改表内术语） | `T-C02`（前端） |
| `ui-contract-baseline.md:563-575` | 交付路径/命令使用 `docs/rust-rewrite/...` 相对路径，正常 | 无需改动；若后续加报告引用保持相对路径 | — |

### 3.7 `docs/dao-rust-task-graph-routing-2026-12-19.md`（rev2 当前件） 【外部历史】

| 位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `:52,58,59,121,122,130,205,208,210,220,222,234,236,246,247,249,251,265,280,281,287,352,365,378,391,430,445,459,463,472,485,498,511,515,524,550,562,567,575,579,587,592,600,604,613,628` | 「交接包」46 处（如 `:52`「交接包与调研输入（已解压）」、`:205`「基于交接包和 v8」、`:524` 输入「交接包配置字段清单」） | 机械替换为「参照本体」/「参照包」；`:52` 行改为「参照本体压缩包与调研输入（已解压）」；`:206,281` 的 `<历史工作区>/dao-rust-handoff` 改为「参照本体解压目录（路径按环境提供）」；`MANIFEST.json` 等保留 | `dsh-eng-manager`（任务图维护） |
| `:74,206,240,286,709` / `:210` | 「9 包」/「9 个包」 | 改为「9 个 TS 参照包」 | `dsh-eng-manager` |
| `:242,258,334,347,386,399,412,425,467,480,493,506,519,532,545,557,570,582,595,608,623,638,651,664,680` | 旧交付路径 `patches/...`、`verification/...`（共 11+15 处）；其中 `:519` T-I16 唯一主交付物仍为 `patches/T-I16-config-extensions.patch` | 统一改为实际交付路径：实现任务 `deliveries/<T>/<T>-<slug>.patch`（T-I16 = `deliveries/T-I16/T-I16-config-extensions.patch`）；验证任务 `governance/<T>/<T>-...-verify.md`；文档类按实际 `docs/deliveries/T-C01/contract-baseline.md` 等 | `dsh-eng-manager` 【外部历史】 |
| `:226,621` | 「standalone 形态」「standalone 最小客户端壳」 | 改为「独立形态」「独立形态最小客户端壳」；保留补丁文件名中的 `standalone` 作为标识符（或按命名规范统一改产物名，属接口变更需单独验收） | `dsh-eng-manager` |
| `:4` | 「用户已采纳的方案 A（统一核心 + sidecar 双形态并行）」 | 改为「统一核心 + 插件形态 sidecar + 独立形态双形态并行（用户已采纳方案 A）」；`sidecar` 保留为组件/协议名，不指代形态 | `dsh-eng-manager` |
| `:9,430` | 顶部/任务卡含多组旧哈希与历史快照 | `:9` 精简为当前基准（T-I10 补丁 `09e56adf…` + 「其余以交付目录 `FILES.tsv`/`SHA256SUMS.txt` 为准」），旧哈希转引裁定记录 §7.1；`:430` 历史基线差保留但引 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.2，不重复数字 | `dsh-eng-manager` 【外部历史】 |

### 3.8 其余 `docs/` 文档

| 文件/位置 | 现状 | 建议文本/处理 | 归属任务 |
|---|---|---|---|
| `docs/dao-rust-intent-clarification-2026-12-19.md:6,8,31,35,44,48,63,64,74,79,84,85,93,107,123,137,138,139,161,163,165,214,217,269,296,305,318,340,379,386,397,436,444,466,475` | 「交接包」35 处 | 按附录 A 替换为「参照本体」/「参照包」；`:107` 引文可改「参照本体 README 明列『必须保持的行为不变量』」 | `dsh-eng-manager` 或文档原维护角色（经理转派） 【外部历史】 |
| `docs/dao-rust-intent-clarification-2026-12-19.md:44,104`；`:44,61,67,73,74,105,126,150,210,215,216,296,308`；`:34,35,46,74,77,79,84,128,164,214,292,294,305,306,325,355,418,428` | 「9 个 DAO 包」2 处、「9 个包」13 处、「9 包」18 处 | 统一为「9 个 TS 参照包」/「参照本体」 | `dsh-eng-manager` 【外部历史】 |
| `docs/dao-rust-proposal-2026-12-19.md:237,245,255,261` | 「交接包」4 处 | 替换为「参照本体」/「参照包」；另在文档头部加「历史建议（第 3 步）；用户已采纳方案 A；方案 B/C 仅为备选记录」横幅（T-L05-10） | `dsh-eng-manager` 【外部历史】 |
| `docs/dao-rust-proposal-2026-12-19.md:16,70,94,214` | 「统一核心 + sidecar 双形态并行」等 | 保持方案 A 表达；补注「sidecar 指插件形态的 sidecar 可执行体/协议，不是形态名」；方案 B/C 保留历史标注 | `dsh-eng-manager` 【外部历史】 |
| `docs/dao-rust-adjudication-t-c02-2026-12-20.md:5,12,13,78,98` | 「交接包」5 处；`:5` `<历史工作区>/dao-rust-handoff` 绝对路径 | 替换为「参照本体」/「参照包」；`:5` 改为「参照本体解压目录（`dao-rust-handoff-2026-12-19.zip`，路径按环境替换）」 | `dsh-eng-manager` 【外部历史】 |
| `docs/dao-rust-adjudication-t-g11-2026-12-20.md:54,65-71,88-95,154-157,174,183-184` | 裁定记录内的历史时点哈希（已明确标历史） | 保留为审计记录；在文件头部增加「本文含历史时点快照，不作当前校验基准；当前以交付目录清单为准」，避免被机械引用；无需删除 | `dsh-eng-manager` 【外部历史】 |
| `docs/deliveries/T-B03/dsh-baseline-recheck.md:9,19,20,37,38,118,120,141,142,178,179,180,197,203,211,223,255,321,326,336` | 「交接包」20 处 | 替换为「参照本体」/「参照包」；`:223` 等保留压缩包文件名/hash；重述「行为验收基线仍以参照本体为准」 | `T-B03` 原角色或经理转派（本卡未列 T-B03 为当前件，仅 docs 镜像） |
| `docs/deliveries/T-B03/dsh-baseline-recheck.md:16,114,147`；`:16,17,141,147`；`:16,33,34,35,38,103,112,118,158,177,197,223,248,306,311` | 「9 个 DAO 包」/「DAO 包」/「9 个包」/「9 包」 | 统一为「9 个 TS 参照包」/「参照包」；`:116,185,397` 的「DAO 包」同样改「参照包」 | `T-B03`/经理 |

### 3.9 `docs/deliveries/T-C01/contract-baseline.md` 镜像

- 与 `docs/deliveries/T-C01/contract-baseline.md` 当前字节一致（`sha256 f3112104…`）；按 §3.5 清单**同一行号同步修改**；改后重跑 `cmp` 确认双份一致，并确认 `T-C01-contract-baseline.patch` 内嵌副本与两份一致（当前 patch 内嵌副本 `sha256 f3112104…` 已匹配）。
- 归属：`T-C01`（后端）+ `dsh-eng-manager`（docs 镜像维护）。

---

## 4. 附录

### 附录 A：命名映射规则（建议写进团队术语表）

| 概念 | 规范称谓 | 禁止/避免 | 首次出现写法 |
|---|---|---|---|
| 9 个 TS 源码包整体 | **参照本体**（9 个 TS 参照包） | 交接包、9 个 DAO 包、DAO 包、9 包 | `参照本体（9 个 TS 参照包，压缩包 dao-rust-handoff-2026-12-19.zip）` |
| 其中单个 TS 包 | **参照包 `<pkg>`** | 交接包 `dao-memory`、DAO 包 `dao-memory` | `参照包 dao-memory` |
| 参照本体压缩包文件 | 参照本体压缩包 | 交接包 | `参照本体压缩包 dao-rust-handoff-2026-12-19.zip` |
| 本仓库 | DSH-DAO（远程 `tansuo12/DSH-aixue-memory`） | AIDao、AIxue/AIDao、Rust 移植交接包 | 首次出现可写 `DSH-DAO` |
| 现行 Rust 路线 | 同步 Rust 核心 + SQLite 新格式 + 版本化 RPC + 双形态并存（DSH 插件形态 / 独立形态） | 旧 `docs/rust-rewrite` 口径、standalone 形态、sidecar 形态 | 见任务图 §2 |
| 参照本体的规范语句 | 「不得写成另一个仓库的名称；不得把 9 个 TS 包称作交付包/交接包」 | — | — |

### 附录 B：错误码登记口径核对（T-L05-01 明细）

- **已登记且口径一致**：
  - `MEMORY_*` 40 个 + `MEMORY_COLD_*` 子集 7 个：`T-C01 §6.1`；`T-I11 ledger-format.md §5.3`（阶段快照已注）；`T-I22 ledger-lifecycle.md §7.1`（#29/#32 已实现）。
  - 治理拒绝码 `ViolationCode` 21 个：`T-C01 §6.2`；`T-I11 §5.4`。
  - `EMBEDDING_*` 10 个：`T-C01 §6.5`。
  - 新格式账本码 5 个（`LEDGER_FORMAT_VERSION_UNSUPPORTED` + T-I22 4 个）：`T-C01 §6.6` 已登记；T-I11/I22 实现字符串与 §6.6 一致（T-I22 文案待清理见 T-L05-06）。
- **未登记（T-I16）**：T-I16 `config-extensions.md` §4 的 24 个稳定字符串中，除 `EMBEDDING_CONFIG_INVALID` 已在 §6.5 外，其余 **23** 个未在 `contract-baseline.md` 出现：
  - `CONFIG_*` 15 个：`CONFIG_PARSE_ERROR`、`CONFIG_ROOT_TYPE`、`CONFIG_VERSION_INVALID`、`CONFIG_VERSION_UNSUPPORTED`、`CONFIG_MIGRATION_FAILED`、`CONFIG_FIELD_UNKNOWN`、`CONFIG_FIELD_TYPE`、`CONFIG_FIELD_REQUIRED`、`CONFIG_FIELD_RANGE`、`CONFIG_FIELD_STEP`、`CONFIG_FIELD_ENUM`、`CONFIG_PLUGIN_UNKNOWN`、`CONFIG_SECRET_REFERENCE_INVALID`、`CONFIG_OVERRIDE_PRESERVE_MISSING`、`CONFIG_INVARIANT_VIOLATION`；
  - `PERSONA_*` 1：`PERSONA_CONFIG_INVALID`；
  - `SKILL_*` 2：`SKILL_CONFIG_INVALID`、`SKILL_LOAD_FAILED`；
  - `EXTENSION_*` 4：`EXTENSION_CONFIG_INVALID`、`EXTENSION_VERSION_INCOMPATIBLE`、`EXTENSION_ALREADY_REGISTERED`、`EXTENSION_POINT_UNKNOWN`；
  - `EMBEDDING_*` 新增 1：`EMBEDDING_CREDENTIAL_MISSING`（T-I16 `:236` 误称「沿用交接包稳定码」）。
- **建议口径（待经理裁定）**：沿用 U-04/T-I22 的先例，在 `contract-baseline.md` 增加「配置/扩展域新增稳定码」登记节（或在 §6.6 扩展），逐项列 `稳定字符串`、`来源 T-I16`、`非旧基线码`，并规定「新增稳定字符串必须同步登记；未登记码不得在实现/验证中固化」。裁定前 T-I16 文档不得把新码写为已沿用基线码。

### 附录 C：术语一致性对照（建议规范）

| 概念 | 规范用法 | 现存异名/位置 | 处理建议 |
|---|---|---|---|
| 冷检索服务 | 冷检索（`dao-memory-cold` 服务/能力） | `冷库`（T-I11 `:9,30,118,119,120,124,269`、`workspace-skeleton.md:445`） | 服务能力用「冷检索」；错误归属见 `MEMORY_COLD_*` |
| 冷检索存储 | 冷索引（独立 SQLite 三表投影） | `冷库`（同上）；`冷索引`（T-I22 `:27,247,548`、T-C01） | 存储/投影用「冷索引」；首次出现写「冷检索（冷索引）」 |
| 独立形态 | 独立形态 | `standalone 形态`（T-C02 `:463`、任务图 `:226,621`）；`dao-standalone` 标识符属代码名可保留 | 散文统一「独立形态」；代码/产物名改动属接口变更，另立任务验收 |
| 插件形态 | DSH 插件形态；其可执行体/协议称「插件形态 sidecar 适配层 / sidecar JSON-RPC」 | “sidecar 形态”“sidecar 双形态并行”（任务图 `:4`、提案 `:16,70,214`） | 形态名不用 sidecar；保留 sidecar 作为组件/协议名 |
| 账本 | 账本（SQLite 新格式账本；`dao-core::ledger` 为代码路径） | 正文偶用 `ledger 内`（T-I22 `:247,548`） | 散文用「账本」；代码标识符/路径保留 `ledger`，首次可注「账本（ledger）」 |
| 配置 | 统一配置（`configVersion` 文档）/配置体系/配置模型 | T-I16 混用「统一配置格式/配置体系/配置模型」 | 可选统一为「统一配置（`configVersion=1`）」；非阻塞 |
| 参照本体/参照包 | 见附录 A | 0 命中（当前未使用） | 全量替换见 §3 |

### 附录 D：改动归属与复核顺序（供 manager 转派）

1. `T-C01`（后端）：§3.5 + §3.9，重卷 `T-C01-contract-baseline.patch`；同步 `docs/deliveries/T-C01/contract-baseline.md`；新增 T-I16 新码登记需经理先裁定（T-L05-01）。
2. `T-C02`（前端）：§3.6，重卷 `0001-docs-rust-rewrite-add-ui-contract-baseline.patch`。
3. `T-I11`（后端）：§3.2（含 T-L05-05 与 T-I16 协同），重卷 `T-I11-sqlite-ledger.patch`。
4. `T-I22`（后端）：§3.3，重卷 `T-I22-ledger-lifecycle.patch`。
5. `T-I16`（后端）：§3.4（含 T-L05-01/05 协同），重卷 `T-I16-config-extensions.patch`。
6. `T-I10`（后端）：§3.1，历史隔离后更新 `FILES.tsv`/`SHA256SUMS.txt`。
7. `dsh-eng-manager`：任务图 §3.7、`docs/` 其余文件 §3.8、方案提案历史横幅、T-L01/T-L02 与 rev2 材料补齐（T-L05-11）。
8. 各原任务修复后：由 `T-V*` 独立复核 + 治理全量重扫（本报告清单条目逐条关闭；T-L05 不自行判定可用）。

---

## 5. 限制与后续

- 本报告未验证 T-I16/T-I22 行为正确性，仅检查文档/命名/事实一致性与登记口径；行为证据由 T-V16/T-V22 等独立验证任务负责。
- 本报告未读取或修改主仓库、未建分支/PR；本地语料是共享交付目录的只读副本，所有行号以本工作区当前件为准。
- `T-L01`/`T-L02` 当前件缺失、独立 rev2 任务图缺失；待经理提供后须对这两项全量重扫，并重新评估 T-L05-02/04 是否已被其覆盖。
- 所有建议修订涉及补丁内嵌文档，必须由原交付任务重卷补丁、重算 `FILES.tsv`/`SHA256SUMS.txt`，否则会产生新的交付副本/补丁不一致漂移。
- 本卡只新增 `docs/deliveries/T-L05/naming-consistency-report.md` 及向仓库新增 `docs/deliveries/T-L05/naming-consistency-report.md` 的自有文档补丁；不改任何他人交付物。

---

# T-L05-R2 限定复扫（2026-12-20，保留首轮条目编号）

> 本段为第二轮限定复扫追加；首轮发现编号 `T-L05-01`…`T-L05-12` 原样保留，不重编号。本轮只发现不修复，未修改他人交付物、未读/克隆仓库、未建分支/PR。

## R2.0 复扫输入、命令与材料限制

### R2.0.1 实际可见材料（独立实测）

| 对象 | 实测值 | 与所述新事实比对 |
|---|---|---|
| `docs/deliveries/T-C01/contract-baseline.md` | **138778B**；sha256 `a95e17e25c82693b6c0f4b5e8171b2072a4c9d5ecd0000c69f2cf92614e66bf3`；`docs/deliveries/T-C01/contract-baseline.md` 同哈希；补丁内嵌文档同哈希 | 一致：§6.6 拆为 §6.6.1（5 个 `LEDGER_*`）/§6.6.2（23 个 T-I16 新码）；§9 `config_ext=23` |
| `docs/deliveries/T-I16/config-extensions.md` | **46861B**；sha256 `a43248c916c283629004934c4727b582b462ad58fbe8d501a2976c840d881d3f` | 一致：§4 为 24 码完整表，§4.1 为 23 行待登记清单 |
| `deliveries/T-I16/T-I16-config-extensions.patch` | 345425B；sha256 `e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6`；`git apply --numstat` 汇总 **35 文件 / +8451 −6** | 一致 【外部历史】 |
| `deliveries/T-I16/evidence/cargo-test.log` | 各 `test result` 合计 **112 passed / 0 failed / 1 ignored**（`dao-config` 60 passed；2026-12-20 历史值，未锚定历史值） | 一致 【外部历史】 |
| `deliveries/T-I16/evidence/error-code-consistency.log` | `error_rs_as_str_codes=24`、`doc_main_table_codes=24`、`doc_pending_new_codes=23 (rows=23)`、`test_expected_codes=24`、`three_way_consistency=PASS` | 一致 【外部历史】 |
| `deliveries/T-I16/evidence/license-headers.log` | `license_headers_ok files=23`、`cargo_toml_headers_ok=true` | 一致（但 `scripts/check-license-registry.py` 因 T-L01 未入链不存在，见 R2.3） 【外部历史】 |
| `docs/deliveries/T-L03/` | 存在：`report.md`、`workspace-skeleton.md`（43432B）、`T-L03-ci-gate.patch`（80485B，sha256 `35104ba8715dae6c008b5150cfcbc69f8270ba0daa9a7322819ed82637dfcc54`）、`evidence/`、`FILES.tsv`、`SHA256SUMS.txt`（`sha256sum -c` 全 OK） | 材料到位；但补丁与新版 T-I16 冲突（见 R2.4/R2-02） 【外部历史】 |
| `deliveries/T-L01/`、`docs/deliveries/T-L02/` | **在共享盘 `<历史工作区>/rust-rewrite/deliveries/` 与 `<历史工作区>` 均不存在**；全盘 `find / -iname '*T-L01*' -o -iname '*T-L02*'` 0 命中 | **未到位，无法复扫** 【外部历史】 |
| rev2 任务图 `<历史工作区>/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` | **不存在**；全盘 `find` 0 命中；`docs/dao-rust-task-graph-routing-2026-12-19.md` 已于 08:54 更新（路径/命名改动，见 R2.3） | **未到位**；本轮以更新后的旧任务图当前件替代核对 【外部历史】 |
| `T-L04`、`T-VL01` | 共享盘当前无对应交付目录；任务图当前件未检索到 `T-L04`/`T-VL01` 卡 | 尚未落地；不影响本轮判定，但发布门禁承接文件需后续补 |
| `docs/deliveries/T-V16R/` | 复扫期间新出现（`T-V16R-config-extensions-reverify.md`），非本卡扫描对象 | 未纳入本报告结论；其冲突结论与我方独立复现一致 |

> 材料限制：用户所述 `deliveries/T-L01/`、`docs/deliveries/T-L02/` 与 rev2 文件在当前沙箱共享盘不可见；本报告不虚构其内容，凡依赖它们的项一律标「未验证/未闭合」。 【外部历史】

### R2.0.2 本轮复扫命令（只读；工作副本 `<历史工作区>/rescan` 为共享盘 2026-12-20 09:0x 当前件副本）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
# 新鲜复制共享盘交付集（只读源）
rm -rf <历史工作区>/rescan && cp -a <历史工作区>/rust-rewrite <历史工作区>/rescan
cd <历史工作区>/rescan

# 材料存在性与哈希
ls <历史工作区>/rescan/deliveries
find / -path /proc -prune -o -path /sys -prune -o \( -iname '*T-L01*' -o -iname '*T-L02*' -o -iname '*task-graph-rev2*' \) -print 2>/dev/null
sha256sum docs/deliveries/T-C01/contract-baseline.md docs/deliveries/T-I16/config-extensions.md deliveries/T-I16/T-I16-config-extensions.patch
wc -c docs/deliveries/T-C01/contract-baseline.md docs/deliveries/T-I16/config-extensions.md
git apply --numstat deliveries/T-I16/T-I16-config-extensions.patch | awk '{a+=$1;d+=$2;n++} END{print n,a,d}'

# 错误码独立三方比对（不引用自检输出）
python3 - <<'PY'
# 解析 T-C01 §6.6.2 / T-I16 §4 / T-I16 §4.1 / T-I16 补丁 error.rs 字符串，输出集合差与计数
# （脚本输出见 R2.1；§6.1 MEMORY 行=40，§6.2=21，§6.5=10，§6.6.1=5，§6.6.2=23）
PY

# 版本/证据核对
grep -E "^test result:" deliveries/T-I16/evidence/cargo-test.log
cat deliveries/T-I16/evidence/error-code-consistency.log deliveries/T-I16/evidence/license-headers.log

# T-L03 在新版 T-I16 链上的独立重放
rm -rf /tmp/tl03apply && mkdir /tmp/tl03apply && cd /tmp/tl03apply && git init -q
for p in T-I10/T-I10-workspace-skeleton.patch T-I11/T-I11-sqlite-ledger.patch T-I22/T-I22-ledger-lifecycle.patch T-I16/T-I16-config-extensions.patch T-L03/T-L03-ci-gate.patch; do
  git apply --check "<历史工作区>/rescan/deliveries/$p" && git apply "<历史工作区>/rescan/deliveries/$p"
done
# 实际结果：前 4 个 OK，T-L03 失败于 docs/rust-rewrite/config-extensions.md:403

# 命名/术语未收口统计（18 个 .md：6 组交付 + docs）
python3 - <<'PY'
# 对 docs/deliveries/T-C01|T-C02|T-I10|T-I11|T-I16|T-I22|T-L03 与 docs 下 *.md 统计
# 结果见 R2.5 表
PY
```

## R2.1 T-L05-01 闭合判定（独立比对，不引用 T-I16 自检声明）

| 检查项 | 独立结果 | 判定 |
|---|---|---|
| T-C01 §6.6.2 码集合 vs T-I16 §4.1 23 行 | 两表解析均 23 个；`set(§6.6.2) == set(§4.1)` 为真，双向差集均为空 | 一致 |
| T-I16 §4 完整表 vs 实现 `error.rs` 字符串 | §4 解析 24 个；`T-I16-config-extensions.patch` 的 `crates/core/dao-config/src/error.rs` 24 个字符串；两集合相等（双向差集空） | 一致 |
| §4 超出 §6.6.2 的项 | `{EMBEDDING_CONFIG_INVALID}`，仅为既有码引用；T-C01 §6.5 #1 仍保留（行 581），§6.6.2 表内不含该码 | 一致 |
| 旧基线规模未动 | `T-C01 §6.1` 表内 `MEMORY_*` 行 **40**（去重 40）；§6.5 `EMBEDDING_*` **10**；§6.2 治理拒绝码 **21**；§6.6.1 **5**；§6.6.2 **23**；§9 自检 `config_ext=23` | 一致 |
| `EMBEDDING_CREDENTIAL_MISSING` 归属 | T-C01 §6.6.2 #23（行 640）与 T-I16 §4 行 24/§4.1 行 23 均标「新能力新增，来源 T-I16，非旧基线码」；T-I16 §4.1 注（行 256）与 §3.2（行 198）说明交接包无此码 | 一致 |
| `EMBEDDING_CREDENTIAL_MISSING` 触发 vs 实现 | `embedding.rs` 两处：`enabled && provider != Ollama && api_key.is_none() && explicit_api_key_env.is_none()` 返回该码；`resolve_api_key` 对显式 `env:`/`credential:` 引用解析失败返回该码；对仅设 `apiKeyEnv` 而环境变量暂未设置返回 `Ok(None)` 并置 `has_credential_reference=true`；测试 `embedding_secret.rs::enabled_provider_requires_credential_reference` 同时断言首例报 `EMBEDDING_CREDENTIAL_MISSING` 与 `apiKeyEnv=DAO_LATER` 延迟解析通过 | 一致（与 T-I16 §3.2/§4.1 文案一致；T-C01 #23 未写「仅配置 apiKeyEnv 且环境变量未设置时解析通过」的边界，列 R2-01 低优先措辞项） |
| 「沿用交接包稳定码」错误表述 | 现存错误归属表述 0 处：`T-I16:254` 说的是 `EMBEDDING_CONFIG_INVALID`「交接包既有稳定码…同名同义沿用」（正确）；`T-I16:528` 是修订记录说明「旧归属表述错误…已改」；`T-C01:614` 为「不是沿用码」的否定说明；`grep -rn '沿用.*交接包稳定码'` 无肯定误用 | 一致 |
| 许可头与测试声明 | `git apply --numstat` 35 文件/+8451/−6；cargo-test 合计 112 passed/1 ignored；`error-code-consistency.log` 24/24/23 PASS；`license-headers.log` 23 个新 `.rs` 头通过；`FILES.tsv`/`SHA256SUMS.txt` 校验 OK | 与所述一致 |

**T-L05-01 判定：闭合（对外契约登记口径已一致）**。仅保留一条低优先措辞精度项 `T-L05-R2-01`（见 R2.4），不阻塞实现/不重开对外契约裁定。

## R2.2 T-L05-11 覆盖缺口判定

- **已闭合部分**：`docs/deliveries/T-L03/` 已到位并纳入本轮治理检查（见 R2.3/R2.4）；更新后的任务图当前件已核对（原 T-L05-04 的旧路径已修，见 R2.4）。
- **仍开部分**：`deliveries/T-L01/`、`docs/deliveries/T-L02/` 与 rev2 任务图文件在本沙箱均不可得（命令与 0 命中证据见 R2.0.1）；无法复扫其命名/旧路线内容，也无法核对 BSD-3 两时点与 SECURITY 陈述。 【外部历史】
- **T-L05-11 判定：仍开（部分闭合）**；阻塞 T-L05 全量干净结论，需经理提供 T-L01/T-L02 与 rev2 当前件（或确认所在路径/转派）。`T-L04`/`T-VL01` 承接文件亦未出现，发布前门禁尚未落地。

## R2.3 T-L01 / T-L02 / T-L03 治理视角检查

### T-L03（可见；事实与交付核对）

| 核查项 | 结论 | 证据 |
|---|---|---|
| 白名单 7 项 | **一致**：`T-L03-ci-gate.patch:98-125` 将 `deny.toml` `[licenses].allow` 精确设为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`；`scripts/check-license-policy.py` `ALLOWED_LICENSES` 同 7 项；`evidence/license-policy.log` 输出 `licenses_allow_exact=OK (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0)`；交付 `workspace-skeleton.md:270` 与 `report.md:10` 一致 | 补丁/脚本/证据/文档 【外部历史】 |
| GPL/AGPL/无许可证声明遗漏 | **T-L03 范围内未见遗漏**：脚本拒绝族为 `GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*` 且白名单外默认拒绝；`check-license-policy.py` 对 workspace/external 包缺 `license` 表达式均报错（`has no license expression`）；负向样例覆盖 7 个 copyleft 代表（`license-samples.log` 均 `cargo deny` exit 4、脚本 exit 2），MIT 正对照 exit 0。**低优先测试缺口**：负向样例未单列「无 license 表达式」crate 样例（代码路径存在） | `T-L03-ci-gate.patch:545+` 脚本；`report.md:83-164`；`evidence/license-samples.log` 【外部历史】 |
| 补丁可干净应用（事实与交付一致） | **不一致（新发现 R2-02，阻塞）**：按 T-L03 声明基线链 T-I10→T-I11→T-I22→T-I16（新版）独立重放，前 4 个 OK，`T-L03-ci-gate.patch` 在 `docs/rust-rewrite/config-extensions.md:403` 失败（`错误：打补丁失败：docs/rust-rewrite/config-extensions.md:403` / `补丁未应用`）；原因：T-L03 补丁 hunk 基于旧 T-I16 文档（index `e36c47b`），新版 T-I16 在 §11.1 插入「许可头：…」条目（现 `config-extensions.md:455`）并调整行号（现目标段 `:456`）。`report.md:63` 的「应用后 71 个源文件」与 `evidence/clean-apply.log` 亦为修订前时点结果 | 独立命令见 R2.0.2；T-L03 补丁 `:129-141`；T-I16 文档 `:454-457` 【外部历史】 |
| BSD-3 两时点事实 | **未验证**：T-L01/T-L02 缺失；T-L03 仅在白名单列 `BSD-3-Clause`，不涉及 BSD-3 两时点/NOTICE 归属；本沙箱无 `NOTICE`/`THIRD_PARTY_LICENSES.md`/`SECURITY.md` 可供核对 | 材料缺失；不得判通过 |
| SECURITY 陈述与账本行为一致 | **未验证**：全语料 `grep -rn 'SECURITY\|本地明文\|静态加密\|明文落盘'` 0 命中；T-L03 不涉及 SECURITY.md；无法与账本行为核对 | 材料缺失；不得判通过 |
| 术语漂移 | **仍开（发布前门禁）**：`deliveries/T-L03/workspace-skeleton.md` 仍含 3 处「交接包」（`:259,411,523`）；T-L03 报告未见该词；新版 T-I16 文档仍含 24 处、T-C01 25 处等（见 R2.5） | grep 统计 【外部历史】 |
| 同一事实多处维护 | **风险仍开**：白名单 7 项同时出现在 `deny.toml`（补丁）、`check-license-policy.py`、`README.md`（补丁）、4 份文档（补丁）、`report.md`、`workspace-skeleton.md` 与 `evidence/license-policy.log`；5 成员/36 包/三档口径又在 T-L03 workspace-skeleton、T-B04 workspace-skeleton、T-I16 文档、T-I11/I22 文档重复。因 R2-02 冲突，新版 T-I16 文档 `:456` 与 README 仍保留「`cargo deny`（MIT 白名单）」旧表述，T-L03 未能覆盖，形成当前分叉 | R2-02 + 多处副本 【外部历史】 |
| 本地路径/证据可移植性 | **仍开（低，发布门禁）**：`T-L03/evidence/clean-apply.log:18,20` 仍写 `<历史工作区>/deliveries/T-L03/...`；`report.md:57,59,188` 写 `<历史工作区>/clean-tl03`、`<历史工作区>/.toolchain-bin` 等本地路径 | 文件行号 |

### T-L01 / T-L02

- 目录与内容在本沙箱均不存在（共享盘与 `<历史工作区>` 全盘搜索 0 命中，见 R2.0.1）；**无法执行治理视角检查**。
- 因此以下问题一律「未验证，不得判通过」：BSD-3 两时点（仓库 MIT 与 npm BSD-3 时点差）表述、白名单 7 项在 T-L01/L02 中是否同源、SECURITY 陈述（本地明文落盘/无静态加密等）与账本行为是否一致、GPL/AGPL/无许可证声明遗漏、术语漂移、同一事实多处维护。
- 另：T-I16 文档 `:455` 与 `evidence/license-headers.log` 明确写「T-L01 的 `scripts/check-license-registry.py` 未入链」，本轮链上 `scripts/` 仅 `check-deps.py`/`check-unsafe.sh`/`verify.sh`，印证 T-L01 当前不可用。 【外部历史】

## R2.4 首轮条目逐项判定与新增发现

| 编号 | 首轮级别 | 本轮判定 | 本轮证据（未变的给出当前证据） | 建议责任/处理 | 阻塞交付 |
|---|---|---|---|---|---|
| T-L05-01 | 高（对外契约） | **闭合**（附低优先 `T-L05-R2-01`） | R2.1 独立集合比对 23/23、24/24、40 个 `MEMORY_*` 未动、实现触发与测试一致、无误用「沿用交接包稳定码」 | 无新增修复要求；`R2-01` 措辞可随后续文档更新顺带改 | 否（已闭合） |
| T-L05-02 | 中 | **仍开（按经理裁定降级为发布前门禁，不阻塞实现）** | 当前 18 个 md：`交接包` 9 文件 125 行/148 次；`9 个 DAO 包` 3/5；`9 个包` 3/10；`9 包` 4/51 行/60 次；`DAO 包` 4/9；详见 R2.5。另 docs 4 文件已改用「参照本体/参照包」（139 次）但为机械替换、存在重复语病（R2-03） | 并入 `T-L04` 发布检查单与 `T-VL01` 独立复核；**不要求他人重卷已冻结补丁**（T-I10/T-I11/T-I16/T-I22/T-C01/T-C02/T-L03 冻结件不因术语再重卷） | 否（实现门禁已解除；发布门禁仍开） |
| T-L05-03 | 中 | **仍开（未变）** | `deliveries/T-I10/T-G11-08/report.md:54-60` 仍钉 `12f6304d/42580B`、`dea04434/38495B`、`1ed98fa8/309155B` 且声称 `T-G11-08/workspace-skeleton.md` 与本目录一致；与 `:3` 收口注及当前目录矛盾 | `T-I10`（后端）历史标注/移档；发布前清理 | 否 【外部历史】 |
| T-L05-04 | 中 | **闭合** | 更新后 `docs/dao-rust-task-graph-routing-2026-12-19.md` 中 `patches/` 与 `verification/` 命中 **0**；T-I16 唯一主交付物已改 `deliveries/T-I16/T-I16-config-extensions.patch`（`:458`）；旧 `<历史工作区>/dao-rust-handoff` 已改 `rust-rewrite/dao-rust-handoff-2026-12-19.zip（解压到任务工作区）`（`:52,189`） | 无需修复；rev2 独立文件缺失另归 T-L05-11 | 否（已闭合） 【外部历史】 |
| T-L05-05 | 中 | **仍开（部分迁移到 T-L03，受 R2-02 阻断）** | `docs/deliveries/T-I11/workspace-skeleton.md:10,16,138` 仍写 4 成员/`workspace_members=4`；`deliveries/T-L03/workspace-skeleton.md:10,16,141` 已更新为 5 成员/`workspace_members=5`/36 包，但 T-L03 补丁因 R2-02 无法叠加到新版 T-I16，T-I16 文档 `:456` 仍为旧 MIT 白名单表述 | `T-L03` 按新版 T-I16 rebase（R2-02）；`T-I11` 冻结补丁**不需重卷**，以 T-L03/后续权威同步即可 | 否（但被 R2-02 连带阻塞） 【外部历史】 |
| T-L05-06 | 低 | **仍开（未变）** | `docs/deliveries/T-I22/ledger-lifecycle.md:29,148,226,227,262,336-339,537` 仍保留「待裁定」；`:330,546` 历史指引仍在 | `T-I22` 后续修订顺带清理（不要求本轮重卷） | 否 |
| T-L05-07 | 低 | **仍开（发布前门禁，未变）** | `T-C02/ui-contract-baseline.md:463` 仍为「standalone 形态」；任务图当前件仍含 `standalone 形态`/`sidecar 双形态并行`；`冷库` 3 文件 9 行/9 次；`standalone` 8 文件 25 行/31 次（含代码标识符） | 并入 T-L04/T-VL01 | 否 |
| T-L05-08 | 低 | **仍开（且新增 T-L03 证据路径；发布前门禁）** | `T-I11/workspace-skeleton.md:151-154,278,360-361,374,411`；`T-I11/ledger-format.md:313-314,477-489`；`T-I22/ledger-lifecycle.md:9,482-484`；`T-C01/contract-baseline.md:1279` 类似；新增 `T-L03/report.md:57,59,188` 与 `evidence/clean-apply.log:18,20` 的 `<历史工作区>/...` | 并入 T-L04/T-VL01；不要求冻结补丁重卷，后续文档同步时用占位符 | 否 【外部历史】 |
| T-L05-09 | 低 | **仍开（部分闭合：T-C01 已删旧哈希）** | `docs/deliveries/T-C01/contract-baseline.md:602` 已改为「DR-02 时点快照仅作历史」不含旧哈希；但 `docs/dao-rust-task-graph-routing-2026-12-19.md:9,369` 与 `docs/dao-rust-adjudication-t-g11-2026-12-20.md:54,67,88-95,154-157,174,183-184` 仍保留旧哈希/时点记录（已标历史） | 经理/裁定记录维护者清理或明确归档；低优先 | 否 【外部历史】 |
| T-L05-10 | 信息 | **仍开（未变）** | `docs/dao-rust-proposal-2026-12-19.md:1-6` 仍无「历史建议/已采纳方案 A、B/C 仅备选」横幅 | 经理加横幅或移档 | 否 【外部历史】 |
| T-L05-11 | 中 | **仍开（部分闭合：T-L03 已到位；T-L01/T-L02/rev2 仍缺）** | 见 R2.2；共享盘 deliveries 仅有 `T-L03`、`T-V16R`，无 `T-L01`/`T-L02`；全盘无 rev2 文件；`T-L04`/`T-VL01` 目录亦未出现 | **升级经理**补齐/确认材料路径后再复扫 | **是**（覆盖未闭合） |
| T-L05-12 | 低 | **仍开（未变）** | `deliveries/T-I10/skeleton/README.md:1-3` 仍无历史横幅；`T-I10/T-I10-workspace-skeleton.patch:439-1010` 仍内嵌旧文档（仅 SUPERSEDED 说明） | `T-I10` 后续标注/移档 | 否 【外部历史】 |
| **T-L05-R2-01**（新） | 低 | **新开** | `T-C01/contract-baseline.md:640` §6.6.2 #23 触发条件未写「仅配置 `apiKeyEnv` 而对应环境变量暂未设置时解析通过并标记 `has_credential_reference=true`」；`T-I16/config-extensions.md:198` 与实现/测试明确该延迟行为。属措辞精度，不影响已裁定的码归属与触发语义 | `T-C01` 后续修订 §6.6.2 #23 补该边界；不阻塞实现 | 否（发布前措辞项） |
| **T-L05-R2-02**（新） | 高（链完整性） | **新开** | 独立重放 T-I10→T-I11→T-I22→T-I16（新版）→T-L03：前 4 个 apply OK；`git apply --check deliveries/T-L03/T-L03-ci-gate.patch` 失败于 `docs/rust-rewrite/config-extensions.md:403`（补丁未应用）。T-L03 补丁 `:129-141` 基于旧 T-I16 文档（index `e36c47b`），新版 T-I16 在 §11.1 插入许可头条目（现 `:455`）导致上下文不匹配；`T-L03/report.md:63` 的 71 文件与 `evidence/clean-apply.log` 为修订前时点结果；另 `T-V16R` 独立记录同一冲突（C-V16R-03），与本轮复现一致 | `T-L03` 责任角色按新版 T-I16 文档 rebase `T-L03-ci-gate.patch` 并重跑干净应用/证据；经理路由决定是否同步 T-I16/更新 T-L03 交付清单。该 rebase 属功能链修复，**不属于术语统一重卷** | **是（阻塞 T-L03 链验收）** 【外部历史】 |
| **T-L05-R2-03**（新） | 中（发布前门禁） | **新开** | `docs/` 4 个文件已把术语机械替换为「9 个 TS 参照包（参照本体）」（`参照本体` 4 文件 119 行/139 次、`参照包` 同 139 次），出现重复/病句：`docs/dao-rust-intent-clarification-2026-12-19.md:44`「以9 个 TS 参照包（参照本体）所记录的 9 个 TS 参照包（参照本体）」、`:35`「无9 个 TS 参照包（参照本体）依据」、`:6`「输入9 个…」缺空格；`docs/dao-rust-task-graph-routing-2026-12-19.md` 同法 46 处 | 并入 `T-L04` 发布检查单与 `T-VL01` 独立复核做可读性/一致性清理；不阻塞实现、不要求重卷冻结补丁 | 否（发布前门禁） 【外部历史】 |

## R2.5 未收口清单、文件与命中数（当前快照）

口径：`<历史工作区>/rescan` 中 18 个 `.md`（`docs/deliveries/T-C01|T-C02|T-I10|T-I11|T-I16|T-I22|T-L03` 与 `docs/`）；`行` = 含该词的行数，`次` = 出现次数；`docs/deliveries/T-C01/contract-baseline.md` 与 `docs/deliveries/T-C01/contract-baseline.md` 为同一内容的两份当前副本，分别计入。

### 命名未收口（按文件）

| 文件 | `交接包` 行/次 | 其他异名（行/次） |
|---|---:|---|
| `docs/deliveries/T-C01/contract-baseline.md` | 25 / 33 | `9 包` 15/19；`9 个包` 3/3；`9 个 DAO 包` 1/1；`DAO 包` 1/1 |
| `docs/deliveries/T-C01/contract-baseline.md`（镜像） | 25 / 33 | `9 包` 15/19；`9 个包` 3/3；`9 个 DAO 包` 1/1；`DAO 包` 1/1 |
| `docs/deliveries/T-C02/ui-contract-baseline.md` | 5 / 5 | — |
| `docs/deliveries/T-I11/ledger-format.md` | 7 / 7 | — |
| `docs/deliveries/T-I11/workspace-skeleton.md` | 3 / 3 | — |
| `docs/deliveries/T-I16/config-extensions.md` | 24 / 29 | `9 包` 6/7（`参照本体`/`参照包` 0） |
| `docs/deliveries/T-I22/ledger-lifecycle.md` | 13 / 13 | — |
| `deliveries/T-L03/workspace-skeleton.md` | 3 / 3 | — 【外部历史】 |
| `docs/deliveries/T-B03/dsh-baseline-recheck.md` | 20 / 22 | `9 个 DAO 包` 3/3；`9 个包` 4/4；`9 包` 15/15；`DAO 包` 6/6 |
| `docs/dao-rust-intent-clarification-2026-12-19.md` | 0 | `DAO 包` 1/1；机械替换产物：`参照本体` 58 行、`参照包` 58 行（含病句见 R2-03） 【外部历史】 |
| `docs/dao-rust-task-graph-routing-2026-12-19.md` | 0 | 机械替换产物：`参照本体` 46 行、`参照包` 46 行（含病句/缺空格） 【外部历史】 |
| `docs/dao-rust-proposal-2026-12-19.md` | 0 | `参照本体` 8 行、`参照包` 8 行 【外部历史】 |
| `docs/dao-rust-adjudication-t-c02-2026-12-20.md` | 0 | `参照本体` 7 行、`参照包` 7 行 【外部历史】 |

汇总（18 文件）：`交接包` **9 文件 / 125 行 / 148 次**；`9 个 DAO 包` 3/5/5；`9 个包` 3/10/10；`9 包` 4/51/60；`DAO 包` 4/9/9；`参照本体` 4/119/139 与 `参照包` 4/119/139（均为 docs 机械替换，存在 R2-03 质量问题）；`standalone` 8/25/31（含代码标识符）；`冷库` 3/9/9。误认词 `AIDao`/`AIxue/AIDao`/`移植交接包` 全部 **0 文件 / 0 行 / 0 次**。

### 其他未收口（按类别）

| 项 | 文件与位置 | 命中/状态 |
|---|---|---|
| 旧哈希/历史 pin | `docs/dao-rust-task-graph-routing-2026-12-19.md:9,369`；`docs/dao-rust-adjudication-t-g11-2026-12-20.md:54,67,88-95,154-157,174,183-184`；`docs/deliveries/T-I10/SUPERSEDED.md:8-17`；`T-I22/ledger-lifecycle.md:7` | 仍开（低；多数已标历史） 【外部历史】 |
| T-L03 链冲突 | `T-L03-ci-gate.patch:129-141` ↔ `T-I16/config-extensions.md:455-456` | **R2-02 阻塞** |
| T-L03 旧证据路径 | `T-L03/evidence/clean-apply.log:18,20`；`T-L03/report.md:57,59,188` | 发布门禁项 |
| T-L01/T-L02/rev2 缺失 | 共享盘 deliveries（仅 `T-L03`、`T-V16R`）；全盘无 `T-L01`/`T-L02`/rev2 | **T-L05-11 仍开** |

### 可供 T-L04/T-VL01 直接复用的自检命令

```bash
cd <共享交付集当前件工作副本>   # 本轮为 <历史工作区>/rescan

# 1) 误认词零命中
grep -rnI -E 'AIDao|AIxue/AIDao|Rust 移植交接包|移植交接包' \
  docs/deliveries/T-C01 docs/deliveries/T-C02 docs/deliveries/T-I10 docs/deliveries/T-I11 docs/deliveries/T-I16 \
  docs/deliveries/T-I22 docs/deliveries/T-L03 docs --include='*.md'

# 2) 未收口术语按文件汇总（行/次）
python3 - <<'PY'
import os
roots=['docs/deliveries/T-C01','docs/deliveries/T-C02','docs/deliveries/T-I10','docs/deliveries/T-I11','docs/deliveries/T-I16','docs/deliveries/T-I22','docs/deliveries/T-L03','docs']
files=[os.path.join(dp,f) for r in roots for dp,_,fs in os.walk(r) for f in fs if f.endswith('.md')]
for term in ['交接包','9 个 DAO 包','9 个包','9 包','DAO 包','参照本体','参照包']:
    occ=sum(open(f,encoding='utf-8').read().count(term) for f in files)
    lines=sum(1 for f in files for l in open(f,encoding='utf-8') if term in l)
    nf=sum(1 for f in files if term in open(f,encoding='utf-8').read())
    print(f'{term}\tfiles={nf}\tlines={lines}\tocc={occ}')
PY

# 3) 错误码登记独立比对（应输出 set 相等与差集为空）
# 见 R2.0.2 脚本；重点：
#   T-C01 §6.6.2 23 == T-I16 §4.1 23；T-I16 §4 24 == error.rs 24；§4−§6.6.2={EMBEDDING_CONFIG_INVALID}

# 4) 链应用性复核（应仅 T-L03 在 config-extensions.md:403 失败）
rm -rf /tmp/tl03check && mkdir /tmp/tl03check && cd /tmp/tl03check && git init -q
for p in T-I10/T-I10-workspace-skeleton.patch T-I11/T-I11-sqlite-ledger.patch T-I22/T-I22-ledger-lifecycle.patch T-I16/T-I16-config-extensions.patch T-L03/T-L03-ci-gate.patch; do
  git apply --check "<历史工作区>/rescan/deliveries/$p" || echo "FAIL $p"
  git apply "<历史工作区>/rescan/deliveries/$p" 2>/dev/null || true
done
```

## R2.6 本轮结论

1. **T-L05-01：闭合**（独立三方集合比对通过；`EMBEDDING_CONFIG_INVALID` 仅作既有码引用；`EMBEDDING_CREDENTIAL_MISSING` 归属/触发与实现一致；误用「沿用交接包稳定码」0 处）；仅留低优先措辞项 `T-L05-R2-01`。
2. **T-L05-04：闭合**（任务图旧 `patches/`/`verification/` 路径已清零，T-I16 唯一主交付物路径已修正）。
3. **T-L05-02：按经理裁定降为发布前门禁，不再作为实现阻塞项**；当前未收口统计与文件见 R2.5，并入 `T-L04` 发布检查单与 `T-VL01` 独立复核；不要求他人重卷已冻结补丁。
4. **T-L05-11：仍开（部分闭合）**：T-L03 已复扫；`T-L01`/`T-L02`/rev2 文件在本沙箱不存在，BSD-3 两时点/SECURITY 陈述等**未验证**，不得判通过。
5. **新增阻塞项 `T-L05-R2-02`**：T-L03 补丁无法在新版 T-I16 上干净应用（`config-extensions.md:403`），需 T-L03 责任角色 rebase；与此连带，T-L05-05 的 5 成员/新白名单文档更新暂未落地。
6. **新增发布门禁项 `T-L05-R2-03`**：docs 4 文件机械替换「参照本体/参照包」产生重复病句（139 次），由 T-L04/T-VL01 清理。
7. 其余首轮条目 `T-L05-03/06/07/08/09/10/12` 仍开（低/信息级，详见 R2.4）；未变项已给当前证据。本报告未修改任何他人交付物。

---

# T-L05-R3 最终复扫（收尾轮，2026-12-20；保留全部原条目编号）

> 本段为第三轮（收尾轮）限定复扫追加；只发现不修复，未修改任何他人交付物、未改实现。工作副本 `<历史工作区>/rescan3` 为共享盘当前件副本（2026-12-20 09:3x）。

## R3.0 材料可见性与独立复核

### R3.0.1 材料核对（独立命令结果）

| 交付/文件 | 独立实测 | 结论 |
|---|---|---|
| `deliveries/T-L01/` | 33 文件 / **155391B**；`SHA256SUMS.txt` 全 OK；主补丁 `T-L01-source-license-registry.patch` **44511B** / `eb5e76ccb98f9cd53f2275d735ed4469677a8673ea59804788524f5237b387f3`，仅 **5 个新文件**（NOTICE、`docs/rust-rewrite/license-provenance.md`、`licenses/DSH-BSD-3-Clause.txt`、`licenses/DSH-MIT.txt`、`scripts/check-license-registry.py`）；`T-L01-manifest-headers.patch` 1998B / `f26f743b…`，6 个既有 manifest | 与所述一致 【外部历史】 |
| `docs/deliveries/T-L02/` | 12 文件 / **94615B**；`SHA256SUMS.txt` 全 OK；`SECURITY.md` **32379B** / `e33e5387089fd539967c03f6509cdfc064bdfe3e54280079e5b130858f5c22e2`；补丁 `1c6ddf61…` 仅新增根 `SECURITY.md` | 与所述一致 |
| `docs/deliveries/T-L03/` | 50 文件 / 283258B；`SHA256SUMS.txt` 全 OK；v3 `T-L03-ci-gate.patch` **110932B** / `019cea4b9d64244888a87dac0d065c49ca9ad68315cecbbe1b06c5088ef8ea62`；补丁 52 文件（44 个既有源文件补头 = 39 `.rs` + 5 既有脚本；其余 CI/README/deny/4 docs/3 新脚本）；报告顶部明确 v1 `35104ba8…`/v2 `b98470f1…` 已失效不得引用 | 与所述一致 【外部历史】 |
| `docs/deliveries/T-L04/` | 26 文件 / 340536B；`SHA256SUMS.txt` 全 OK；`release-checklist.md` 41103B / `3cfe58e6…`；证据生成于 09:32，**仍以旧 T-L03 v2 `b98470f1…`（80977B）与旧 T-L01 `43d98031…`（68502B）为链基准**（见 R3-01） | 存在新漂移 |
| `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` | **62881B** / `c828275caf5bfa693d2edc9c8c20c8d6701eab762f24bdf4a3487c2c49073287` | 到位；存在少量路径/术语/待确认口径漂移（见 R3-03/R3-06） 【外部历史】 |
| `T-C01/contract-baseline.md` | 138778B / `a95e17e25c82693b6c0f4b5e8171b2072a4c9d5ecd0000c69f2cf92614e66bf3`（与 R2 相同）；无 T-L03/T-L01 差异修改（T-L03 仅注释提到，不触该文件） | §6.6.2 事实未变 |
| `T-I16/config-extensions.md` | 46861B / `a43248c916c283629004934c4727b582b462ad58fbe8d501a2976c840d881d3f`（与 R2 相同） | 未变 |
| `T-I12/T-I12-cold-index.patch` | `f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96`，319947B | 与所述一致 |

### R3.0.2 独立复核命令（均可复现；不改他人交付物）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
# 0) 当前共享件副本
rm -rf <历史工作区>/rescan3 && cp -a <历史工作区>/rust-rewrite <历史工作区>/rescan3
cd <历史工作区>/rescan3
for d in T-L01 T-L02 T-L03 T-L04; do (cd deliveries/$d && sha256sum -c SHA256SUMS.txt >/dev/null && echo "$d SHA_OK"); done

# 1) 全链干净应用（独立空仓库）
rm -rf /tmp/fullchain && mkdir /tmp/fullchain && cd /tmp/fullchain && git init -q
for p in T-I10/T-I10-workspace-skeleton.patch T-I11/T-I11-sqlite-ledger.patch T-I22/T-I22-ledger-lifecycle.patch \
         T-I12/T-I12-cold-index.patch T-I16/T-I16-config-extensions.patch T-L03/T-L03-ci-gate.patch \
         T-L01/T-L01-source-license-registry.patch T-L01/T-L01-manifest-headers.patch T-L02/T-L02-security-md.patch; do
  git apply --check "<历史工作区>/rescan3/deliveries/$p" && git apply "<历史工作区>/rescan3/deliveries/$p" && echo "OK $p"
done
# 实测：9 补丁全部 check/apply=0；最终树 102 文件；Cargo.toml 成员 5 个（dao-core/dao-config/dao-ipc-protocol/dao-plugin-sidecar/dao-standalone）

# 2) T-L03 动态 SPDX 头门禁 + T-L01 registry 独立复核（最终链）
cd /tmp/fullchain
python3 scripts/check-spdx-headers.py    # scanned_files=69 spdx_header_files=OK (69/69) RESULT=PASS exit=0
python3 scripts/check-license-registry.py # source_files=69 own=46 dsh_derived=23 RESULT=PASS exit=0

# 3) 上游 BSD-3/MIT 两时点独立复核（只读 clone 到 /tmp；不碰仓库）
cd /tmp/upcheck
git show -s --format='author=%aI%ncommit=%cI%nsubject=%s' 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b c905c4694e317eff1f529f0fed047c2ce202d11a b67e81ac97647270b3002d78532baf3a5b68cbc3
git show <sha>:LICENSE | sha256sum
# 结果：9e7a095/c905c469 = MIT `ebb4f099…`；b67e81ac = BSD-3 `016b90d0…`；c905 父提交 e5819569 仍为 BSD-3 `016b90d0…`

# 4) §6.6.2 独立集合比对（确认 L01 去重/L03 v3 未动 23 码）
python3 - <<'PY'
# 解析 T-C01 §6.6.2 / T-I16 §4.1 / §4 / error.rs 字符串
# 结果：§6.6.2=23、§4.1=23，差集空；§4=24，超出集合 = {EMBEDDING_CONFIG_INVALID}
PY

# 5) T-L04 文档一致性门当前复跑（只读）
bash deliveries/T-L04/scripts/check-doc-consistency.sh --deliveries deliveries --docs docs
# 当前：doc_term_hard_fail=256 (ts_phrase=4, legacy_alias=252)；doc_path_hard_fail=97；advisory=86；exit=1
```

## R3.1 T-L05-11 闭合判定（材料已齐）

**判定：闭合（覆盖缺口已关闭）**。T-L01/T-L02/T-L03/T-L04 与 rev2 当前件均已到位；原先因材料缺失无法核对的项目现逐项结论如下：

### (1) BSD-3 两时点（`b67e81ac…` / `c905c469…`）

| 核对项 | 独立结果 | 判定 |
|---|---|---|
| `b67e81ac97647270b3002d78532baf3a5b68cbc3` | 独立 fetch 验证：author `2026-06-10T22:57:44+08:00`，commit `2026-06-10T22:58:56+08:00`，subject「Initialize repo with README, AGENTS.md, and CLAUDE.md symlink」；`:LICENSE` 为 BSD 3-Clause License，版权行 `Copyright (c) 2026, DeepSeek`，sha256 `016b90d00affcf71474b7b279100cdee80564014f57482f56d55ca0608219c99` | **已验证** |
| `c905c4694e317eff1f529f0fed047c2ce202d11a` | 独立 fetch 验证：commit `2026-08-13T13:07:24+08:00`（author `2026-08-13T01:46:57+08:00`），subject「Adopt MIT for DSH packages」；`:LICENSE` 为 MIT License，版权行 `Copyright (c) 2026 DeepSeek`，sha256 `ebb4f09972aee8608be255debaf78451a68e95c290f55c240dec2ecfa16ea6be`；父提交 `e5819569…` LICENSE 仍为 BSD-3 `016b90d0…` | **已验证** |
| `licenses/DSH-BSD-3-Clause.txt` / `licenses/DSH-MIT.txt`（T-L01 主补丁内文本） | 从补丁提取全文独立 hash：BSD-3 = `016b90d0…`（1495B），MIT = `ebb4f099…`（1065B），与上游两个时点 LICENSE 逐字节一致 | **已验证** |
| 「`b67e81ac` 为 `LICENSE` 历史中最后一个 BSD-3 提交」 | T-L01 `evidence/upstream-license-history.log` 的 `git log --follow -- LICENSE` 只有 `c905c469` 与 `b67e81ac` 两条；本轮独立 fetch 核对了这两个提交与 `c905` 父提交，但**未重跑完整 `git log --follow` 历史**；该“最后”措辞以交付日志为据，标「未独立复算完整历史」 | **部分未验证（单句）** 【外部历史】 |
| 交接包源提交 `f0218723…` 不可达 | T-L01 明示不可达、不编造元数据；本轮未重试 fetch 该 commit | 未验证（不影响时点登记） |

### (2) NOTICE 不背书表述

- `T-L01-source-license-registry.patch` 新增 `NOTICE` 第五节省：「本项目为独立项目，不隶属于 DeepSeek 及其 DeepSeek Harness 项目，亦无代理、赞助或官方背书关系（not affiliated with, endorsed by, or sponsored by DeepSeek or the DeepSeek Harness project）……不主张任何官方认可或官方背书。」
- 同时 `NOTICE` 第三节完整登记 MIT/BSD-3 两时点，第四节登记第三方/借鉴署名，并声明工程登记不构成法律意见。**判定：与团队规范一致，不构成官方背书暗示。**

### (3) SECURITY 陈述与 T-I11/T-I22 行为一致性

| SECURITY.md 陈述 | 对照 T-I11/T-I22/实现 | 判定 |
|---|---|---|
| 本地明文落盘、无静态加密、无 `PRAGMA key`/加密依赖/密钥管理 | `ledger-format.md` §4.1/§4.3；全链树 `grep 'PRAGMA key\|sqlcipher\|encrypt'` 在 `crates`/`scripts` 0 命中；`dao-core/Cargo.toml` 仅 rusqlite/serde_json/unicode-normalization | **一致** |
| WAL、`synchronous=NORMAL`、`busy_timeout=5000`、`foreign_keys=ON`、`user_version`/`quick_check` | `ledger-format.md` §2.1/§4.1、`store.rs` PRAGMA 配置与就绪校验 | **一致** |
| 目录级 `.dao-ledger.writer.lock`、第二写者立即 `LEDGER_WRITER_LOCKED`、Drop/崩溃释放、锁文件保留 | `ledger-lifecycle.md` §5.1/§5.2、`lock.rs` `WRITER_LOCK_FILE`/`try_lock` | **一致** |
| purge 物理删正文 + 无正文 tombstone、alias 级联、不可逆/不可重复、失败 `MEMORY_PURGE_INCOMPLETE`、`retentionClass/expiresAt` 不阻止 purge | `ledger-lifecycle.md` §3.1/§3.3/§3.4/§4.1 | **一致** |
| 逻辑 scope 隔离非物理隔离、无认证/授权/审计日志/只读模式/自动 TTL、Windows/网络盘未验证、`synchronous=NORMAL` 断电回滚风险 | `ledger-lifecycle.md` §5/§6、`ledger-format.md` §4.2、`schema.rs` 主键/表结构 | **一致** |
| 源码行号引用、crate 数、测试数 | 行为陈述一致，但见 **R3-04**：T-L03 v3 补头后行号偏移；SECURITY §14 只列 4 个 crate；T-L02 报告 4 crate/52 tests 为旧基线时点；最终链真实为 5 成员/167 tests | **行为一致，引用行号/计数已漂移（R3-04）** |

### (4) rev2 任务图

- 文件存在且可读（62881B / `c828275c…`）；明确 Rust 主线、9 个 TS 包仅参照本体、AIxue/AIDao 属外部仓库、T-L01–T-L05/T-VL01 职责；同时含 25 处「交接包」旧术语、若干交付物名与现状不符，及 Q5 待确认口径与 T-L01 冲突，分别列 **T-L05-02/R3-03/R3-06**。

**T-L05-11：闭合**（材料缺失缺口关闭；其暴露的事实漂移转列 R3-01～R3-06，不改变覆盖闭合结论）。

## R3.2 T-L05-01 保持闭合

- `T-C01/contract-baseline.md`（`a95e17e2…`）与 `T-I16/config-extensions.md`（`a43248c9…`）本轮哈希与 R2 一致；T-L03 v3 补丁不修改 `contract-baseline.md`（仅注释提及一次），T-L01 主补丁仅 5 个新文件、不触 `contract-baseline.md`/`config-extensions.md`。
- 独立重解析：`T-C01 §6.6.2` = **23** 码，`T-I16 §4.1` = **23** 码，集合完全相等；`T-I16 §4` = **24** 码，超出 §6.6.2 的集合仍仅为 `{EMBEDDING_CONFIG_INVALID}`；`§6.1 MEMORY_*` 仍 40、`§6.5 EMBEDDING_*` 仍 10。
- T-L01 去重（主补丁 5 文件、无既有源文件头 hunk）与 T-L03 v3（新增 44 文件头 + 动态门禁）均未新增/改写错误码字符串或契约表。
- **T-L05-01：保持闭合**；`T-L05-R2-01`（T-C01 §6.6.2 #23 触发边界措辞）仍为低优先文档项，未因新交付改变。

## R3.3 指定条目逐条判定

| 编号 | 本轮判定 | 本轮证据与说明 |
|---|---|---|
| **T-L05-05** | **闭合（附口径纠正）** | 当前 `T-L03/workspace-skeleton.md:10,16,141` 已为 **5 个成员 crate**、`workspace_members=5`、lock 36 包（5 工作区+31 外部）；全链独立应用后 `Cargo.toml` 成员 5 个（`dao-core`、`dao-config`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone`）——**实测为 5，不是 6**，请 manager 核对「6 成员」口径。`T-I11/workspace-skeleton.md:10,16,138` 仍写 4 成员（冻结件未改），但 `T-L03/report.md:259` 明确「T-I11/T-I22 文档中的历史阶段输出（如 `crates_checked=4`、35 包快照）作为历史记录保留」，且 T-L03 `workspace-skeleton.md` 头部写明「T-I10/T-I11/T-I16 历史快照保留在各自 `deliveries/` 供追溯」。结论：以 T-L03 当前权威件为准已闭合；T-I11 自身无横幅属冻结快照可接受。 【外部历史】 |
| **T-L05-06** | **仍开（低，未变）** | `T-I22/ledger-lifecycle.md:29,148,226,227,262,336-339,537` 仍保留「待裁定」；`:330,546` 的历史指引与 T-C01 §6.6.2 已登记事实并存。T-L03 v3/T-L01 未改该交付件。非阻塞（已被 §7.2/§6.6 覆盖）。 |
| **T-L05-08** | **仍开（发布前门禁，未变且随新文档扩大）** | T-L04 Gate D 当前独立复跑：`doc_path_hard_fail=97` 行 / 14 文件（T-L04 记录为 96 行，已过期 1 行）；含 `T-L01` 新交接件？当前列表：T-B01 27、T-B04 workspace 11、T-I11 workspace 10、T-L03 workspace 9、T-V16R 7、T-B02 5、T-I11 ledger-format 5、T-I12 cold-index 5、T-I22 4、T-L03 report 4、T-C01 3、T-L02 report 3、docs/contract-baseline 3、docs/intent 1。均按经理裁定归 T-L04/T-VL01 发布前门禁，不要求他人为术语/路径重卷冻结补丁。 【外部历史】 |
| **T-L05-09** | **仍开（低；被新交付改变：新增 T-L04 旧哈希 pin）** | `docs/deliveries/T-L04/release-checklist.md:95,97,165` 现把已作废的 T-L03 v2 `b98470f1…`（80977B）和旧 T-L01 `43d98031…`（68502B）标为「当前哈希/当前件」，见 R3-01；`T-L03/report.md:7` 已将 v1/v2 标「失效不得引用」（合规）；旧任务图 `:9,369` 与裁定记录仍保留历史哈希（已标历史）。T-C01 旧哈希已在 R2 清除。 |
| **T-L05-10** | **仍开（信息级，未变）** | `docs/dao-rust-proposal-2026-12-19.md:1-8` 仍无「历史建议/已采纳方案 A，B/C 仅备选」横幅；rev2 只声明取代旧 TS 任务图，未给 proposal 加横幅。 【外部历史】 |
| **T-L05-12** | **仍开（低；被 rev2 口径限定为“不归档”）** | `T-I10/skeleton/README.md:1-3` 与 `T-I10-workspace-skeleton.patch:439-1010` 仍无首行历史快照横幅。rev2 `:10` 明确 T-I10/T-I11/T-I22 恢复为 Rust 主线起点、**不作归档**；因此建议仅为 T-I10 历史副本/补丁加「历史快照」标注，而非移入 archive（原建议的归档选项按 rev2 作废）。 |
| T-L05-02 | **仍开（发布前门禁；按裁定不阻塞实现）** | 见 R3.5：T-L04 文档一致性门当前 `doc_term_hard_fail=256`（ts_phrase 4 + legacy_alias 252）、`doc_path_hard_fail=97`、advisory 86；T-L04 自己记录 257/96/86 已过期 1。T-L01 新文档新增 4 处 TS phrase + 14 处旧异名，已纳入清单；不要求冻结补丁重卷。 |
| T-L05-R2-03 | **仍开（发布前门禁）** | docs 机械替换可读性 advisory 仍 86 处（4 文件：旧任务图 41、intent 35、proposal 6、adjudication-t-c02 4）；见 R3.5。 |
| T-L05-01 | 闭合 | 见 R3.2。 |
| T-L05-03 | 仍开（低） | `T-I10/T-G11-08/report.md:54-60` 旧哈希/不存在文件声明未变。 |
| T-L05-04 | 闭合 | 旧任务图与 rev2 中 `patches/`、`verification/` 均 0 命中；rev2 交付物命名不符另列 R3-06。 |
| T-L05-R2-02 | **闭合** | 全链独立应用验证（R3.0.2）：T-L03 v3 在新版 T-I16 上 `check/apply=0`；T-L01 去重后按 T-L03 v3 链应用亦 `check/apply=0`；原冲突消除。 |
| T-L05-R2-01 | 仍开（低） | `T-C01 §6.6.2 #23` 措辞未补 `apiKeyEnv` 延迟边界；未变。 |

## R3.4 本轮新增发现

| 编号 | 级别 | 位置/证据 | 影响 | 建议责任 | 阻塞 |
|---|---|---|---|---|---|
| **T-L05-R3-01** | 高（发布门禁链） | `T-L04/release-checklist.md:95`（T-L03 写 `b98470f1…`/80977B）、`:97`（T-L01 写 `43d98031…`/68502B）、`:165`；`T-L04/evidence/clean-apply.log` 的 expected/actual 亦为 `b98470f1…`/`43d98031…`；`T-L04/evidence/results.tsv` D4-01=257、D4-02=96（当前复跑 256/97）；而当前件为 T-L03 v3 `019cea4b…`/110932B 与 T-L01 `eb5e76cc…`/44511B | T-L04 自己的硬规则 §1.1(2)（哈希不符即视为交付已更新，先更新检查单再重跑）已被触发；其 `RELEASE_GATE=FAIL` 结论基于旧链，不能作为当前件发布门禁证据；T-VL01 若照抄会复现错误链 | `T-L04`（后端）按当前 `019cea4b…`/`eb5e76cc…` 与最新 T-I12/T-I16 重跑并更新 §1.2/§5.2/证据；manager 通知 T-VL01 不得引用旧哈希 | **是（发布门禁）** |
| **T-L05-R3-02** | 中 | `T-L01/license-provenance.md:93-94` 仍列「`crates/**`…共 46 个…修改（仅首部注释）」「`scripts/check-license-policy.py` 等修改」，`:98` 仍写「只增加文件头与许可/登记文件」；实际主补丁仅 5 个新文件（无任何既有源文件头 hunk）；与同文件 `:24`、`:138`、`:163`、`:251`、`:307-309` 自相矛盾。另 `:89` 写 registry 扫描 `.rs/.mjs/.py/.sh`，而脚本 `SOURCE_SUFFIXES=(".rs",".py",".sh")` | 去重后未清理旧表，读者会误以为主补丁仍改 46 个源文件/3 个脚本；扫描范围表述与实现不符 | `T-L01`（后端）在后续修订中清理 §3.2 表与 `:89` 后缀描述（不属术语重卷，按事实修正） | 否（文档事实项） |
| **T-L05-R3-03** | 中 | `T-L01/license-provenance.md:19`「Q5 已按用户 2026-12-20 授权口径收口（不再标『待确认』）」与 `:223`「许可证清单仍未获最终批准…待用户最终确认」；`T-L01/evidence/license-registry.log` `q5_status=closed_by_user_authorization_2026-12-20` 但 `license_list_status=pending_user_final_confirmation`；`docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md:22`（及 `:103,:424`）要求「全部标『待用户最终确认』；T-L01/T-VL01 必须保留待确认标记」；`T-L04/release-checklist.md:157` S5-01 PENDING | Q5“已收口不再标待确认”与 rev2/发布门禁“必须保留待确认标记”口径分叉；若发布文档按 T-L01 去掉待确认标记，会与 S5-01 签字门冲突 | `dsh-eng-manager` 统一口径（建议拆为：BSD-3/MIT 归属与两时点已按用户授权登记；许可证清单/法律批准仍标待用户最终确认），`T-L01` 同步措辞 | 否（发布前口径项；本轮不判定发布，后续口径对齐项） 【外部历史】 |
| **T-L05-R3-04** | 中（发布门禁） | `T-L02/SECURITY.md:16,40,52,62,99,152,183-198` 的 `file:line` 引用基于 T-I10+T-I11+T-I22 时点；T-L03 v3 为所有源文件加 2/4 行头后偏移：例如 `lib.rs:6` 现为注释（`#![forbid(unsafe_code)]` 在 `:10`），`schema.rs:9` 现为文档注释（`LEDGER_FORMAT_VERSION` 在 `:13`），`store.rs:439` 现为 `Self::open_with_options(...)` 调用（`open_with_options` 定义在 `:441` 起）；36 处 `path:line` 仍范围合法（0 越界）但内容偏移；§14 只列 4 个 crate（缺 `dao-config` 第 5 crate 的 forbid 证据）；`T-L02/T-L02-security-report.md:87,102-103` 写 4 crate / 52 passed，当前链为 5 成员 / 167 passed / 1 ignored。语义陈述与 T-I11/T-I22 行为一致（R3.1） | 行为结论仍成立；但引用行号在最终链不可直接定位，证据索引缺第 5 crate；T-L02 报告数字为旧基线时点。T-L04 `:155` 已提示风险 | `T-L02`（后端）按最终链复核/更新 SECURITY.md 行号与 §14 第 5 crate；`T-L04` 记录为发布前复核项 | 否（发布前复核项） |
| **T-L05-R3-05** | 低-中（新技术债） | 头部事实由两套脚本维护：`T-L03` `scripts/check-spdx-headers.py`（CI 门禁；T-L03 链 68 文件，含 L01 脚本后 69/69）与 `T-L01` `scripts/check-license-registry.py`（登记分类 `own=46/dsh_derived=23`，69/69，**未接入 CI**，T-L04 C2-11=FAIL）；计数 `68/69/44/23/46` 同时写在 T-L03 报告、T-L01台账、T-I16 文档与 T-L04 证据 | “一处事实只维护一次”在头部/计数层仍是两处维护；新增源文件需同时满足两套扫描与多处静态数字；当前二者结果一致（69/69），但 registry 不在 CI 会随时间漂移 | `T-L03`/`T-L01` 明确单一权威（建议：T-L03 门禁负责存在性、T-L01 registry 负责分类；并在 CI 接入 registry 或由用户签字接受人工门禁，见 T-L04 C2-11） | 否（与 C2-11 合并跟踪） |
| **T-L05-R3-06** | 低 | rev2 任务图交付物命名/依赖与实际不符：`docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md:432` 写 `T-L01-license-registration.patch`（实际 `T-L01-source-license-registry.patch`）；`:446` 写 `T-L02-security.patch`（实际 `T-L02-security-md.patch`）；`:474` 写 `T-L04-release-checklist.patch`（实际 `release-checklist.md`+scripts）；`:487` 写 `T-L05-naming.patch`（实际为本报告+文档补丁）；另 rev2 仍含 25 处「交接包」旧术语；`T-L03/report.md:240-241,261` 仍称 T-L01 主补丁“会冲突”，但 T-L01 去重后已可干净应用 | 任务图对外/对内部路由仍可能按错误文件名取件；旧冲突陈述会误导复核 | `dsh-eng-manager` 同步 rev2 任务图路径与名称；`T-L03`/`T-L01` 后续修订注明去重后已无冲突；术语旧称并入 T-L05-02 发布门禁 | 否（低；rev2 为内部任务卡，T-L04 Gate D 按其设计排除 task graph） 【外部历史】 |

## R3.5 T-L05-02 / R2-03 最终未收口清单与自检命令（按裁定：发布前门禁，不要求重卷）

### 当前实测（独立执行 T-L04 脚本，2026-12-20）

```text 【外部历史】
scanned_markdown_files=28（排除 evidence/、T-L04/、T-L05/、DSH-DAO-Rust-task-graph-*.md）
doc_term_hard_fail=256   (ts_phrase_variant=4, legacy_alias=252)
doc_path_hard_fail=97    (14 文件；Windows staging 例外 1)
doc_readability_advisory=86 (4 docs 文件)
DOC_CONSISTENCY=FAIL exit=1
```

> 注：T-L04 `release-checklist.md:30-32` 与 `evidence/results.tsv` 记录 257/96/86，较当前实测 256/97/86 各差 1（与 R3-01 同源于 T-L04 证据过期）。以下按当前实测列清单。 【外部历史】

### 术语未收口（硬性，256 行）

| 文件（相对 rust-rewrite/） | 命中行 | 类别 | 归属/处置（不重卷冻结补丁，发布前由原角色/最终树清理） |
|---|---:|---|---|
| `docs/deliveries/T-C01/contract-baseline.md` / `docs/deliveries/T-C01/contract-baseline.md`（镜像） | 38 + 38 | legacy_alias | T-C01 + manager 镜像同步 |
| `docs/deliveries/T-B03/dsh-baseline-recheck.md` / `docs/deliveries/T-B03/dsh-baseline-recheck.md`（镜像） | 36 + 36 | legacy_alias | T-B03 + manager |
| `docs/deliveries/T-I16/config-extensions.md` | 28 | legacy_alias | T-I16 后续文档同步 |
| `deliveries/T-L01/license-provenance.md` | 14 + 4 TS 句式 | legacy + ts_phrase | **T-L01 新增文档**（本轮新增漂移，原 T-L04 记录 15，现实测 legacy 14 + ts 4） 【外部历史】 |
| `docs/deliveries/T-B01/env-baseline.md` | 15 | legacy_alias | T-B01/历史清理 |
| `docs/deliveries/T-I22/ledger-lifecycle.md` | 13 | legacy_alias | T-I22 后续 |
| `docs/deliveries/T-B02/fixtures-manifest.md` | 9 | legacy_alias | T-B02 |
| `docs/deliveries/T-I11/ledger-format.md` | 7 | legacy_alias | T-I11 后续 |
| `docs/deliveries/T-C02/ui-contract-baseline.md` | 5 | legacy_alias | T-C02 |
| `docs/deliveries/T-B04/workspace-skeleton.md`、`T-I11/workspace-skeleton.md`、`T-L03/workspace-skeleton.md` | 各 3 | legacy_alias | 各归属 |
| `deliveries/T-I12/cold-index.md` | 3 | legacy_alias | T-I12 【外部历史】 |
| `docs/dao-rust-intent-clarification-2026-12-19.md` | 1 | legacy_alias | manager 【外部历史】 |
| `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` | 25（Gate D 按设计排除） | legacy_alias | manager（内部任务卡；如未来公开需清理，公开时点待定） 【外部历史】 |

### 路径未收口（硬性，97 行 / 14 文件）

| 文件 | 命中行 | 说明 |
|---|---:|---|
| `docs/deliveries/T-B01/env-baseline.md` | 27 | 历史环境原始路径 |
| `docs/deliveries/T-B04/workspace-skeleton.md` | 11 | `/trae/shared`、`<历史工作区>` |
| `docs/deliveries/T-I11/workspace-skeleton.md` | 10 | 同上 |
| `deliveries/T-L03/workspace-skeleton.md` | 9 | 同上（T-L03 v3 仍保留） 【外部历史】 |
| `docs/deliveries/T-V16R/T-V16R-config-extensions-reverify.md` | 7 | 验证报告本地路径 |
| `docs/deliveries/T-B02/fixtures-manifest.md` | 5 | 示例输出 |
| `docs/deliveries/T-I11/ledger-format.md` | 5 | 手工步骤 |
| `deliveries/T-I12/cold-index.md` | 5 | 示例输出 【外部历史】 |
| `docs/deliveries/T-I22/ledger-lifecycle.md` | 4 | `:9,:482-484` |
| `docs/deliveries/T-L03/report.md` | 4 | `<历史工作区>/clean-tl03` 等 |
| `docs/deliveries/T-C01/contract-baseline.md` / `docs/deliveries/T-C01/contract-baseline.md` | 3 + 3 | 自检示例 |
| `docs/deliveries/T-L02/T-L02-security-report.md` | 3 | 本机路径 |
| `docs/dao-rust-intent-clarification-2026-12-19.md` | 1 | manager 【外部历史】 |

### 可读性 advisory（R2-03，86 行）

`docs/dao-rust-task-graph-routing-2026-12-19.md` 41；`docs/dao-rust-intent-clarification-2026-12-19.md` 35；`docs/dao-rust-proposal-2026-12-19.md` 6；`docs/dao-rust-adjudication-t-c02-2026-12-20.md` 4。机械替换产生的重复/缺空格，交由 manager/文档维护角色在发布前清理。 【外部历史】

### 可复用自检命令

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
cd <rust-rewrite 当前件工作副本>   # 本轮为 <历史工作区>/rescan3

# 1) T-L04 文档一致性门（硬性术语/路径 + advisory；当前预期 256/97/86，exit 1）
bash deliveries/T-L04/scripts/check-doc-consistency.sh --deliveries deliveries --docs docs

# 2) 等价 grep 快速核对
grep -RInP --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  '交接包|9[[:space:]]*个[[:space:]]*DAO[[:space:]]*包|9[[:space:]]*个[[:space:]]*包|9[[:space:]]*包|DAO[[:space:]]*包' deliveries docs \
  | grep -v '/DSH-DAO-Rust-task-graph-'
grep -RInP --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  '<历史工作区>/' deliveries docs | grep -v '/DSH-DAO-Rust-task-graph-'
grep -RInE --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  'AIDao|AIxue/AIDao|Rust 移植交接包' deliveries docs   # 预期 0 命中（排除任务图外；rev2 仅外部仓库合法提及）

# 3) T-L01/T-L03 头与许可门禁（只读；需已应用全链树）
python3 scripts/check-spdx-headers.py        # 预期 scanned_files=69 OK (69/69)
python3 scripts/check-license-registry.py    # 预期 source_files=69 own=46 dsh_derived=23 RESULT=PASS
python3 scripts/check-license-policy.py      # 预期 RESULT=PASS（7 白名单/36 包/双目标）
```

**T-L05-02 / R2-03 最终判定：仍开（发布前门禁，按经理裁定不阻塞实现）。** 不要求任何角色为本命名项重卷冻结补丁；发布前由 T-L04 检查单与 T-VL01 独立复核按上述清单关闭。

## R3.6 收尾结论

1. **T-L05-11：闭合**（材料齐备；BSD-3/MIT 两时点、许可全文哈希、NOTICE 不背书信、SECURITY 与 T-I11/T-I22 行为一致性均已独立核对；「最后 BSD-3 提交」单句已标部分未独立复算，SECURITY 行号时效另列 R3-04）。
2. **T-L05-01：保持闭合**（§6.6.2 23 码与 §4.1 23 码一致、`EMBEDDING_CONFIG_INVALID` 仅既有码、L01 去重/L03 v3 未改该事实）。
3. **T-L05-05：闭合**（T-L03 当前件 5 成员，T-L03 报告/头部将 T-I11/T-I22 历史输出标为历史快照；实测当前 **5** 成员而非 6，需经理核对口径）。
4. **仍开项**：T-L05-06（低）、T-L05-08（发布门禁，97 行）、T-L05-09（低，新增 T-L04 旧哈希）、T-L05-10（信息）、T-L05-12（低，按 rev2 不归档、仅建议加历史标注）、T-L05-02/R2-03（发布门禁，256/97/86）、T-L05-R2-01（低）；T-L05-03（低）；T-L05-R2-02 已闭合。
5. **新增项**：**T-L05-R3-01（高，发布门禁）** T-L04 仍 pin 旧 T-L03 v2/T-L01 哈希与旧 Gate D 计数，必须按当前件重跑；R3-02 T-L01 台账 §3.2 旧修改表与去重后事实矛盾；R3-03 Q5 待确认口径 T-L01 与 rev2/T-L04 分叉；R3-04 T-L02 SECURITY 行号/第 5 crate 时效漂移；R3-05 头门禁与 registry 两套维护且 registry 未入 CI；R3-06 rev2 任务图交付物命名/旧术语/T-L03 旧冲突陈述漂移。
6. 本报告未修改任何他人交付物；未要求他人为 T-L05-02/R2-03 重卷冻结补丁；修复后由 T-VL01/治理再复扫。

---

# T-L05-R4 仓库名更正与按新名全量重扫（2026-12-20，收尾补充）

> 事实基线：主仓库现为 **`tansuo12/DSH-aixue-memory`**（GitHub；历史时点为私有仓库，仓库已于 2026-12-21 起公开，D-2026-12-21-01）；原 `AIxue/DSH-DAO` + `-memory` 旧标识作废，属错误标识而非历史状态。`AIxue/AIDao` 是另一个独立全 Rust 仓库，**不得替换**。本轮只改本报告自身与自有补丁，未改任何他人交付物；**2026-12-20 T-G18R 补注**：当时私有；仓库已于 2026-12-21 起公开（D-2026-12-21-01），以公开口径为准；本轮不判定发布、不要求签字。

## R4.1 本卡自身清理（历史快照；T-G18R 校正）

> T-G18R 校正说明：上表原自述"`:245` 旧名 1 处已替换"为 R4 时点的过期描述；当前报告正文已无有效旧仓库名残留，且 `:245` 行号已漂移（现为附录 A 映射表行，不含旧仓库名字面）。下表保留为历史快照，不代表当前行号或当前仓库可见性。

| 项 | 历史处理（R4 快照） | 验证与 T-G18R 校正 |
|---|---|---|
| `docs/deliveries/T-L05/naming-consistency-report.md:245`（R4 时点） | 旧仓库名 1 处 → `tansuo12/DSH-aixue-memory` | 历史快照：R4 时点记录替换后 0 命中；**T-G18R 复核**：当前报告对旧名模式 `AIxue/DSH-DAO[-]memory` / `(?<!AIxue/)DSH-DAO[-]memory` 有效残留 **0**（对照词 `AIxue/AIDao`、规则/历史引文除外）；当前 `:245` 为附录 A 映射表行，不含旧仓库名字面 |
| `deliveries/T-L05/T-L05-naming-consistency-report.patch:251` | 随报告重卷补丁，旧 hunk 同步替换 | 历史快照：新补丁中旧名模式命中 **0**；按 G18-09 该补丁不入仓库（外部历史） 【外部历史】 |
| 补丁验证 | 空仓库 `git apply --check` → `git apply` → `cmp` | 历史快照：全部 exit 0（`PATCH_APPLY_OK`），补丁仅新增本报告副本；补丁按 G18-09 外置不留库 |

## R4.2 全量重扫：四根目录（`deliveries/`、`docs/`、`verification/`、`governance/`） 【外部历史】

### 扫描口径与命令

- 文件范围：`deliveries/`、`docs/`、`verification/`、`governance/` 全部文件；本轮共遍历 **1069 个文件**，其中 **1058 个 UTF-8 文本文件**（二进制/无权限/非 UTF-8 跳过；无 `.zip` 命中）。 【外部历史】
- 模式（为避免本报告与补丁自身再次命中旧名，报告正文用等价正则书写）：
  - 完整旧名：`AIxue/DSH-DAO[-]memory`
  - 裸旧名：`(?<!AIxue/)DSH-DAO[-]memory`（即不含前缀的独立旧名）
  - 保留对照：`AIxue/AIDao`

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
cd <历史工作区>/rescan4

# 1) 完整旧名（按文件 + 行号）
grep -rIn --binary-files=without-match -E 'AIxue/DSH-DAO[-]memory' deliveries docs verification governance

# 2) 裸旧名（排除已含 AIxue/ 前缀的同一命中）
grep -rIn --binary-files=without-match -P '(?<!AIxue/)DSH-DAO[-]memory' deliveries docs verification governance

# 3) AIxue/AIDao 保留对照
grep -rIn --binary-files=without-match -E 'AIxue/AIDao' deliveries docs verification governance

# 4) 任务图/管理文档旧名核对
sha256sum docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md
grep -RIn --binary-files=without-match -E 'AIxue/DSH-DAO[-]memory|(?<!AIxue/)DSH-DAO[-]memory' docs
```

### (1) 旧仓库名残留逐文件清单（本卡清理后）

| 文件 | 命中行 | 命中数 | 性质/处置（只登记不改） |
|---|---:|---:|---|
| `docs/deliveries/T-L05/naming-consistency-report.md` | — | **0** | 本卡第 245 行已替换为新名；本报告全文不再含旧名字面 |
| `deliveries/T-L05/T-L05-naming-consistency-report.patch` | — | **0** | 已重卷；旧 hunk 已清除 【外部历史】 |
| `verification/T-VL01-license-release-verify.md` | `9` | 1 | **已知残留**：约束遵守行“目标仓库”标识；**登记待原作者**加更正注记并改标识；本卡不改 |
| `verification/T-VL01R-license-release-reverify.md` | `12` | 1 | **已知残留**：同一性质；**登记待原作者**处理；本卡不改 |
| `docs/deliveries/T-L04/release-checklist.md` | `10,305,317,467` | 4 | **规则/扫描说明与已记录状态自指**：`:10` 作废旧名声明、`:305` 扫描命令、`:317` D4-04 结果表、`:467` 证据索引；D4-04 规则明确排除 T-L04 自身 |
| `deliveries/T-L04/scripts/release-check.sh` | `836,875` | 2 | **规则自指**：D4-04 扫描器 `old_literals` 与 PASS 记录文本含旧名；属检测规则定义 【外部历史】 |
| `deliveries/T-L04/evidence/old-repo-name-check.log` | `4,5` | 2 | **证据自指**：原记录 `T-L05` 两处残留（`:4` patch、`:5` md）；本卡修复后该日志已过时，需 T-L04 原作者重跑 D4-04 刷新 【外部历史】 |
| `verification/` 其余文件、`governance/` 全部 | — | **0** | `governance/` 全程 0 命中；T-VL01/T-VL01R 证据目录 0 命中 |
| `docs/` 全部（含 rev2 任务图、旧任务图、合同/裁定/提案/意图文档） | — | **0** | 管理文档与任务图旧名 0 命中 |

**汇总**：全量四根文本文件旧名残留共 **5 文件 / 10 行**（本卡 T-L05 已清零；T-VL01/T-VL01R 各 1 行按经理指示登记待原作者；T-L04 3 文件 8 行属规则/证据自指，建议经理确认是否按 D4-04 豁免或由 T-L04 原作者改写/分片以达成字面 0）。
**裸旧名**（不含 `AIxue/` 前缀的独立旧名）：**0 文件 / 0 行**；所有匹配均为完整旧名形式。
**说明**：T-L04 D4-04 脚本只扫应用树+deliveries+docs，且排除 `evidence/`、`T-L04/` 与 `verification/`、`governance/`；因此其记录的“2 命中（T-L05）”在修复后应重跑，但它不会看到 `verification/T-VL01*` 的 2 处残留（R4-01）。 【外部历史】

### (2) `AIxue/AIDao` 应保留对照（未替换）

| 文件 | 命中行 | 性质 |
|---|---|---|
| `docs/deliveries/T-L04/release-checklist.md` | `10,300,303,306,317,379,432,467` | 明确“AIxue/AIDao 是另一独立仓库，排除在旧名扫描外” |
| `deliveries/T-L04/scripts/release-check.sh` | `830,863,867,875,878,885` | 注释/输出/记录明确排除该独立仓库 【外部历史】 |
| `deliveries/T-L04/evidence/old-repo-name-check.log` | `3,4,5` | `excluded_pattern=AIxue/AIDao` 及原记录行 【外部历史】 |
| `deliveries/T-L04/evidence/release-check.log` | `25` | D4-04 记录带 `AIxue/AIDao excluded` 说明 【外部历史】 |
| `deliveries/T-L04/evidence/results.tsv` | `24` | 同上 【外部历史】 |
| `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` | `5,11,480,485,541` | 事实注记/任务边界明确该独立仓库不在本团队范围、不得替换 【外部历史】 |
| `docs/deliveries/T-L05/naming-consistency-report.md` 与自有补丁 | 本报告内多处 | 首轮零命中声明/对照检索词与规范表保留；属对照引用，非旧名残留 |

**确认**：上述 `AIxue/AIDao` 均为独立仓库对照/排除口径，**全部保留、未误替换为 DSH-DAO 或新主仓库名**；外部文件 6 个共 24 行 + 本报告对照引用；`verification/`、`governance/` 无 `AIxue/AIDao` 命中。

### (3) 任务图与管理文档确认

- `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` 实测 **63129B** / sha256 `d94d8b3c7fe3fb86c53943dfc4f3911db09bb5cdeff71a537c02b8c0b86810aa`，与所述 `d94d8b3c…` 一致；旧名模式在该文件 **0 命中**。 【外部历史】
- 该任务图 `:5` 明确“主仓库 `tansuo12/DSH-aixue-memory`”，`:11`/`:480`/`:541` 保留 `AIxue/AIDao` 独立仓库边界；`docs/` 全部文件（含旧任务图、合同基线、裁定、意图、提案、复核）旧名 **0 命中**。
- `governance/` 全部文件旧名 **0 命中**；`verification/` 仅上述 T-VL01/T-VL01R 各 1 行（待原作者处理）。

## R4.3 本轮新增观察（只登记不修复）

| 编号 | 级别 | 证据 | 影响/建议 |
|---|---|---|---|
| **T-L05-R4-01** | 低-中（门禁覆盖） | `T-L04/scripts/release-check.sh:831-861`：D4-04 仅扫应用树+deliveries+docs，且排除 `evidence/`、`T-L04/`；不扫 `verification/`、`governance/`（实际 `verification/T-VL01*` 2 处残留被漏掉） | 建议 `T-L04`/经理把 D4-04 扫描根扩到 `verification/`、`governance/`（保留 T-L04 规则/证据豁免说明），否则全量门禁无法发现验证报告/治理报告中的旧名 【外部历史】 |
| **T-L05-R4-02** | 低（证据时效） | `T-L04/release-checklist.md:317,379,432,467`、`evidence/old-repo-name-check.log:4,5`、`evidence/release-check.log:25`、`evidence/results.tsv:24` 均记录“旧名残留 2 命中，位于 T-L05 md/patch” | 本卡已清零 T-L05 两处；T-L04 原作者需重跑 D4-04 刷新 FAIL→（按登记口径）结果，不要引用旧记录 【外部历史】 |
| **T-L05-R4-03** | 信息 | `verification/T-VL01-license-release-verify.md:9`、`verification/T-VL01R-license-release-reverify.md:12` 各 1 处旧名 | 按经理指示仅登记，待原作者加更正注记后改标识；本卡不改 |
| **T-L05-01…12 状态因改名变化** | — | **无条目因改名改变闭合状态**（T-L05-01 保持闭合、T-L05-11 保持闭合、T-L05-05 保持闭合；T-L05-02/R2-03 仍为发布前门禁；T-L05-03/06/07/08/09/10/12 与 R2-01 仍开；R2-02 已闭合） | 改名仅清除旧仓库标识；不改变术语/路径/历史哈希等既有条目判定。注：T-L04 已更新为较新链（当前 Gate D 记录 274/119/86，非本轮改名引起，故不建议用 R3 旧数字 256/97/86 复核本轮） |

## R4.4 结论

1. 本卡自身两处旧名已清零（R4 历史快照；T-G18R 复核：当前报告有效旧名残留 0，规则/对照引文除外；补丁按 G18-09 外置不入库）。
2. 全量四根扫描：本卡 **0**；`docs/` **0**（含 rev2 任务图 d94d8b3c…）；`governance/` **0**；剩余 **5 文件/10 行** 为 `verification/T-VL01*` 2 行（已登记待原作者）与 `T-L04` 规则/证据自指 8 行（建议豁免或原作者处理）；裸旧名 0。 【外部历史】
3. `AIxue/AIDao` 对照保留确认：外部 6 文件 24 行 + 本报告对照引用，全部保留未替换。
4. T-L05-01…12 因改名状态变化：**0 条**；仍按 R3 判定与经理裁定口径执行（T-L05-02/R2-03 发布前门禁，不要求重卷冻结补丁）。
