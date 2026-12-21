# DSH-DAO 本轮可执行任务图（公开合规 / 文档口径 / #1→#3 合并 / T-I21 / T-I20 剩余 / OBS / DEC-09）

- 编制日期：2026-12-21（Asia/Shanghai）
- 编制角色：dsh-eng-manager（只做规划与验收标准设计，不写实现、不直接联系用户）
- 授权依据：D-01（仓库 public 系用户有意为之，公开合规转为持续门禁）；D-02（解除冻结，授权功能分支提交、推送、开 PR，并在验证与治理通过后合并）
- 事实核对时点：2026-12-21 12:27–12:32 CST；仅只读查询仓库与 GitHub，未修改/提交/推送/新建 PR
- 基准事实：远端 `main` = `cc336336d8bcb0636edce60260898868243b2b6e`（`cc33633`）；仓库 `tansuo12/DSH-aixue-memory` 为 public；main CI run `50633455038` success（16 steps）

---

## 0. 已核实事实与前置未知

### 0.1 已核实事实（只读核对）

| 项 | 当前事实 | 证据 / 说明 |
|---|---|---|
| 仓库可见性与权限 | public；当前 token 账号 `tansuo12` 对仓库 API 显示 admin/maintain/push | `gh api repos/tansuo12/DSH-aixue-memory`；仍须 P-01 以 `git push --dry-run`/首次分支推送实证 |
| main | `cc33633`，8 个 workspace crate / 68 包（8 工作区 + 60 外部）；74 suites / 519 passed / 0 failed / 1 ignored | main CI run `50633455038` success，`linux-x64` 16 steps；测试计数以原始日志为准 |
| PR #1 | open，`f6aca68`，13 个 `*.md`，仅文档；`mergeable=MERGEABLE`；PR checks 两个 `linux-x64` 均 SUCCESS | `gh pr view 1`；预期合并后仍 8/68/74/519 |
| PR #2 | open，`dae3649`，4 commits；T-I19 Rust 适配层；`MERGEABLE`；PR 事件 run `50639895570` success，push 事件 run `50639891645` failure 且 **steps=0** | PR 自述 79 suites / 559 passed / 0 failed / 1 ignored；合并后预期 8 成员/68 包/79/559 |
| PR #3 | open，`883ec02`，4 commits；新增 `dao-ui-host`；`MERGEABLE`；PR 事件 run `50641611448` success，push 事件 run `50640458803` failure 且 **steps=0** | 分支单独为 79 suites / 568 passed / 0 failed / 1 ignored；**与 #2 合并后必须重测**，不是 568 |
| PR #4 | open，`567b813`，2 commits；仅新增 `docs/deliveries/T-L05/release-gate-prep.md`；`MERGEABLE`；相关 runs `50646014967/50646030249/50646127628/50646131139` 均 failure 且 **steps=0** | 未纳入默认合并顺序；见 U-02 |
| T-I21 分支 | `trae/agent-i21-dual-form` @ `1f9fbcd`，未开 PR；相对 main ahead 13、behind 0，含 #2/#3 的 8 个提交、2 个 merge commit、3 个 T-I21 文档提交 | T-I21 报告自述 84 suites / 608 passed / 0 failed / 1 ignored、SPDX 213/213；属实现者自检，须独立复跑 |
| 合并后预期事实 | #2 后 79/559；#3 后（含 #2）9 成员 / 69 包 / 16 条内部边、84 suites / 608 passed / 0 failed / 1 ignored、SPDX 213/213、0 warning | 由 74+5+5、519+40+49 推得，且 T-I21 自检为 84/608；**均需独立原始输出确认** |
| Actions 当前状态 | **不确定但可能已恢复**：2026-12-21 12:16–12:22 CST 分支 `trae/agent-f3a2aa91b9598c63` @ `96956e5` 的 push run `50726856765` success、16 steps；但该 run 不属 main/PR，PR #4 与 #2/#3 的 push run 仍是 steps=0 | 不能继续把“Actions 因计费未启动”当作必然；也不能把一次无关分支成功当成 PR CI 已恢复；以 B-01 新推送及 PR 事件 run 为探针 |
| 本地环境 | 本沙箱 `node v22.23.4`（<24.9）、`pnpm 10.12.4`；PATH 中无 `rustc/cargo/rustup`；仓库无 `.ts/.tsx/package.json` | 本地等价 Rust 全量验证与 TS/UI 验证都需先具备环境；不具备时标 BLOCKED，不得伪造本地通过 |
| 公开口径现状 | 仓库中仍有多处“当前为私有仓库 / 公开时点待定”等旧口径（如 `docs/rust-rewrite/license-provenance.md:10-11`、`docs/deliveries/T-L04/release-checklist.md:1-33`、`docs/deliveries/T-L05/naming-consistency-report.md:729`） | 与 D-01 冲突；由 A 审计确认范围后，B-01 修复当前态、保留历史留档并标【外部历史】 |

### 0.2 前置未知与验证动作

| 编号 | 未知项 | 影响节点 | 当前已知 | 验证动作 | 未成立时处理 |
|---|---|---|---|---|---|
| U-K1 | 仓库推送凭据/分支保护是否可用 | B-01/B-02、全部推送/PR/合并节点 | API 显示 push/admin，账号已登录；尚未实际推送 | P-01 执行 `git push --dry-run`、查询 branch protection（只读）；B-01 首次真实推送作为实证 | 无推送权限则停止所有写分支/合并节点，报协调入口补授权；不得改 main 绕过 |
| U-K2 | Actions 计费是否恢复、PR 事件能否运行 | B-03、全部合并节点 | 最新无关分支 run `50726856765` 成功 16 steps；#2/#3 push run、#4 仍 steps=0 | B-01 推送新分支后读新 run：是否启动、steps 是否 >0；合并后读 main push run | 若 steps=0：标 `CI_NOT_RUN (steps=0)`，用固定 1.100.1 本地等价全量验证并如实标注；不得写成 CI 通过 |
| U-K3 | PR #4 是否纳入本轮合并 | C 合并序列、C-4M 之后顺序 | open、可合并、仅文档，但内容与公开口径/当前基线可能过期，检查未跑 | 由协调入口向用户确认（U-02） | 未确认前不合并、不计入本轮；若纳入，先更新口径并走 V/G/合并门禁，不插队 |
| U-K4 | DEC-09 `contentHash` 跨语言规范化如何裁定 | R-03（涉及 hash 部分）、R-04、R-05/R-07 相关验收 | 待用户裁定；T-I21 报告仅记录未做跨语言 golden，未选方案 | U-01 由用户书面裁定并记录编号/日期 | 未裁定前 R-04 不启动，R-03 相关内容不默认实现；不得以任一方案作为既定事实 |
| U-K5 | TS Host Remote/React UI/locale/6 spec 的源材料、目标位置与 Node ≥24.9 环境 | R-02、R-05、R-06、R-07 | 仓库无 TS/package.json；现有报告称其为外部依赖；本地 Node v22.23.4 <24.9 | R-00 取证官方固定快照契约与历史 TS 包/6 spec 可用性；P-01 记录 Node/pnpm；缺口报协调入口 | 源材料/环境不可用则相关节点 BLOCKED，不把 mock 或旧快照当已交付 |
| U-K6 | 本地固定 Rust 1.100.1 与 `cargo-deny`/`cargo-audit` 是否可用于本地等价验证 | B-03、各 V 节点 | 当前沙箱无 rustc/cargo；CI 运行器可用 | P-01 只读检查工具链/二进制；若缺失，由执行环境准备固定工具链 | 无法本地等价且 CI steps=0：明确 BLOCKED/证据不足，不得标测试通过 |
| U-K7 | 真实 DSH 宿主、Windows、用户实测 U-1～U-6 | 最终“可用”声明 | 未执行、未具备 | 留作合并后的用户实测闸门 | 未经用户实测不得声称可用；本任务图只到工程验证与治理闭合 |

---

## 1. 角色、门禁与统一判定规则

### 1.1 角色约束
- 每个节点只绑一个执行角色，仅取：`dsh-backend`、`dsh-frontend`、`dsh-fullstack`、`dsh-test-engineer`、`dsh-consistency-governor`、`dsh-ai-researcher`。
- 外部/人工闸门（EXT-A、U-01～U-03）不属于执行派单节点，不计执行角色。
- 实现者不得验证自己的实现；审计/治理发现不得由治理者自己修复；修复后必须全量重扫。

### 1.2 强制门禁
- **V 门禁（独立验证）**：由 `dsh-test-engineer` 执行，必须附原始命令输出、退出码、commit SHA、工具链版本；不得引用实现者自述。标记为“必须独立验证”的对象见 §5 映射表。
- **G 门禁（治理复扫）**：由 `dsh-consistency-governor` 执行，输出 K-xx 编号、位置、证据、是否阻塞；修复后全量重扫（非抽样）。标记为“必须治理复扫”的对象见 §5。
- **合并硬条件**：每个合并节点执行前必须同时满足 **“测试通过 + 无合规隐私许可问题”**，且已验证的 head SHA 与当前 PR head 一致、PR mergeable。任一条件不满足不得合并。
- **合并后核对**：记录合并前后 main SHA/merge commit；读取 main push 事件 CI 原始日志（steps>0 且 success）或固定 1.100.1 本地等价全量输出（标 `CI_NOT_RUN`）；核对测试计数、门禁、`git diff --check` 与下一阶段预期；任何偏差立即停止后续合并并回退修复、重新验证/复扫。
- **CI 真实性**：Actions run 存在但 steps=0 时，必须写 `CI_NOT_RUN (steps=0)`，不得称为通过；本地等价必须说明与 CI 的差异及工具链。

### 1.3 统一全量门禁清单（实现者自检与 V 节点均适用）
命令与 `.github/workflows/ci.yml`/`scripts/verify.sh` 对齐：
1. `cargo check --workspace --all-targets --locked`（0 warning）
2. `cargo test --workspace --locked`（从原始输出提取 suites/passed/failed/ignored）
3. `python3 scripts/check-deps.py`
4. `bash scripts/check-unsafe.sh`
5. `python3 scripts/check-spdx-headers.py`
6. `python3 scripts/check-license-policy.py` + `bash scripts/test-license-policy.sh`
7. `cargo deny --all-features --log-level info check advisories bans licenses sources`
8. `cargo audit`
9. `git diff --check`；文档类另做可见性/历史标注/绝对路径/个人数据/密钥扫描
10. TS/UI 增量另跑：`pnpm`/Node ≥24.9 下 typecheck、lint、build、6 spec；并在真实本地 RPC 进程上跑跨进程集成。

### 1.4 优先级（详见 §2）
P0 用户决策/硬前置 > P1 基础打通与闭环 > P2 UI/体验补齐 > P3 回归固化。DEC-09 是 P0 人工决策闸门，未裁定前相关实现不得启动或默认选型。

---

## 2. 优先级排序与拆分理由（OBS-I21-01/02、DEC-09、T-I20 剩余）

| 优先级 | 工作项 | 节点 | 拆分理由与依赖 |
|---|---|---|---|
| P0 | DEC-09 `contentHash` 跨语言规范化裁定 | U-01（用户），之后 R-04 | 属待裁定项，必须单列人工决策前置；决定是否/如何对齐历史 TS 与 Rust UiHost 的 hash 语义、golden 范围与兼容边界。本图不预设、不默认任一方案；未落盘前 R-04 不启动，R-03/R-05/R-07 涉及 hash 的验收保持未闭合 |
| P1 | 本地 RPC 传输层 + 最小客户端（OBS-I21-01a） | R-01 | **最先启动的工程项**：`dao-ui-host` 目前只是 Rust 库，无跨进程本地 RPC；没有它，TS Host Remote/React UI/跨进程验收都无从验证。与 DEC-09 无硬依赖，可先做 |
| P1 | OBS-I21-02 ingest 处理器 | R-03 | 闭合“standalone/sidecar 写入仅入队 pending、无处理器提升候选根”的功能缺口，使写入→候选→UI 确认/驳回闭环。与 R-01 可并行；涉及 contentHash 的部分依赖 U-01，其余不阻塞 |
| P1（条件） | DEC-09 裁定落地 | R-04 | U-01 之后按裁定实现代码/契约/测试或纯文档澄清；避免跨语言语义漂移，不把“未做 golden”误写成对齐 |
| P2 | TS Host Remote（OBS-I21-01b / T-I20 剩余） | R-02 | 跨语言适配层，依赖 R-01 的本地 RPC 冻结并合并；是 React UI 的前置，所以排在 UI 前。OBS-I21-01 只有 R-01 + R-02 均验证合并后才闭合 |
| P2 | React UI（T-I20 剩余） | R-05 | 依赖 R-02；承载五标签管理、面板、设置、空/错/禁用/加载/分页状态；只消费 Host Remote，不写业务规则 |
| P2 | locale 8 语言补齐（T-I20 剩余） | R-06 | 基线设置页仅 2/8 语言、面板/管理 8 语言 162 key；key 冻结后可并行翻译，但合并依赖 R-05；独立验收“8 语言完整、无硬编码、错误本地化” |
| P2/P3 | 6 spec / 118 用例（T-I20 剩余） | R-07 | 需要 R-02+R-05+R-06 与 Node ≥24.9；作为回归固化放最后，可按 spec 并行编写；实现者写 spec，`dsh-test-engineer` 独立执行并审查断言，避免自证 |

**T-I20 剩余范围映射**：本地 RPC 最小客户端→R-01；TS Host Remote→R-02；React UI→R-05；locale→R-06；6 spec→R-07。  
**闭合口径**：OBS-I21-01 需 R-01 与 R-02 均通过 V/G 并合并；OBS-I21-02 需 R-03 通过 V/G 并合并且 U-01 相关未决已明确；DEC-09 只由 U-01 用户裁定关闭（R-04 验证落地），不得由实现者自行宣告关闭。

---

## 3. DAG 总览与依赖

### 3.1 主链（简图）

```mermaid
flowchart TD
  P01[P-01 前置核验] --> B01[B-01 合规与口径修复]
  P01 --> B02[B-02 候选分支阻断项修复]
  XA[EXT-A 合规盘点] --> B01
  XA --> B02
  B01 --> B03[B-03 独立验证]
  B01 --> B04[B-04 治理复扫]
  B02 --> B03
  B02 --> B04
  B03 --> B05[B-05 门禁修复]
  B04 --> B05
  B05 -. 全量重跑 .-> B03
  B05 -. 全量重扫 .-> B04
  P01 --> C1V[C-1V PR1 验证]
  XA --> C1V
  B02 --> C1V
  P01 --> C1G[C-1G PR1 治理]
  XA --> C1G
  B02 --> C1G
  C1V --> C1M[C-1M 合并 PR1]
  C1G --> C1M
  C1M --> C2V[C-2V PR2 + main#1]
  C1M --> C2G[C-2G PR2 + main#1]
  C2V --> C2M[C-2M 合并 PR2]
  C2G --> C2M
  C2M --> C3V[C-3V PR3 + main#2]
  C2M --> C3G[C-3G PR3 + main#2]
  C3V --> C3M[C-3M 合并 PR3]
  C3G --> C3M
  C3M --> B06[B-06 B 分支同步最新 main]
  B05 -. 如有 .-> B06
  B06 --> C4V[C-4V main#3 + B PR 验证]
  B06 --> C4G[C-4G main#3 + B PR 治理]
  C4V --> C4M[C-4M 合并 B PR]
  C4G --> C4M
  C4M --> T01[T-01 基于最新 main 开 T-I21 PR]
  T01 --> T02[T-02 T-I21 独立验证]
  T01 --> T03[T-03 T-I21 治理复扫]
  T02 --> T04[T-04 门禁修复]
  T03 --> T04
  T04 -. 全量重跑 .-> T02
  T04 -. 全量重扫 .-> T03
  T02 --> T05[T-05 合并 T-I21]
  T03 --> T05
  C3M -. 可并行开发 .-> R01[R-01 本地 RPC+最小客户端]
  C3M -. 可并行开发 .-> R03[R-03 ingest 处理器]
  U01{DEC-09 用户裁定} -. 条件 .-> R04[R-04 DEC-09 落地]
  T05 --> R1V[R-1V 独立验证 R-01/03/04]
  R01 --> R1V
  R03 --> R1V
  R04 --> R1V
  R1V --> R1M[R-1M 顺序合并并核对 main]
  R1M --> R02[R-02 TS Host Remote]
  R02 --> R2V[R-2V 独立验证]
  R02 --> R2G[R-2G 治理复扫]
  R2V --> R2M[R-2M 合并 R-02]
  R2G --> R2M
  R2M --> R05[R-05 React UI]
  R05 --> R06[R-06 locale]
  R05 --> R07[R-07 6 spec]
  R06 --> R07
  R05 --> R3V[R-3V 独立验证]
  R06 --> R3V
  R07 --> R3V
  R3V --> R3M[R-3M 顺序合并并核对 main]
  R3M --> GF[G-FINAL 终局治理复扫]
  T05 --> GF
  C4M --> GF
```

### 3.2 依赖与并行表

| 节点 | 直接依赖 | 可并行项 | 说明 |
|---|---|---|---|
| P-01 | 无 | R-00、EXT-A、U-01/U-02 | 只读核验；不产生远端改动 |
| R-00 | 无 | P-01、EXT-A、B 阶段前 | 外部机制/环境取证，不写生产实现 |
| B-01 | EXT-A、P-01 | B-02 | 新分支修复公开合规与口径 |
| B-02 | EXT-A、P-01 | B-01 | 条件触发；仅处理 A 指出的候选 PR 阻断项 |
| B-03 / B-04 | B-01、B-02（如触发） | 彼此并行 | V 与 G 独立执行 |
| B-05 | B-03、B-04 | — | 发现问题才触发；修复后重跑 B-03/B-04 |
| B-06 | C-3M、B-03、B-04、B-05（如有） | — | 合并 #3 后同步 B 分支，避免冲突与回退 |
| C-1V / C-1G | P-01、EXT-A、B-02（如触及 #1） | 彼此并行 | 针对 #1 head 验证/治理 |
| C-1M | C-1V、C-1G | — | 双门禁后合并 #1 |
| C-2V / C-2G | C-1M、EXT-A、B-02（如触及 #2） | 彼此并行 | 同时核对 main#1 与 PR#2 |
| C-2M | C-2V、C-2G | — | 合并 #2 并核对 main |
| C-3V / C-3G | C-2M、EXT-A、B-02（如触及 #3） | 彼此并行 | 必须验证 #2+#3 组合树（84/608），不得只用旧 568 run |
| C-3M | C-3V、C-3G | — | 合并 #3 并核对 main |
| B-06 | 见上 | — | 同步 B 分支（普通 merge，不强推） |
| C-4V / C-4G | C-3M、B-06 | 彼此并行 | 核对 main#3 与更新后的 B PR |
| C-4M | C-4V、C-4G | — | 合并 B PR 并核对 main |
| T-01 | C-4M、P-01 | R-01/R-03 开发（分支基于 C-3M 后 main） | 新建分支/cherry-pick 仅 T-I21 增量，单独开 PR |
| T-02 / T-03 | T-01 | 彼此并行 | 独立验证 / 治理复扫 |
| T-04 | T-02、T-03 | — | 条件修复，重跑 T-02/T-03 |
| T-05 | T-02、T-03、T-04（如有）、C-4M | — | 合并 T-I21 并核对 main |
| R-01 | C-3M（ui-host 已在 main）；合并门禁在 T-05 后 | 与 T-01..T-05、B-06 并行开发；与 R-03/R-04 并行 | 不在 T-I21 合并前抢跑合并 |
| R-03 | C-3M；涉及 contentHash 部分依赖 U-01 | 与 R-01、R-04、T-I21 并行开发 | 不得默认 contentHash 方案 |
| R-04 | U-01；必要取证 R-00 | 与 R-03 相关部分协调 | 仅按用户裁定落地 |
| R-1V / R-1G | R-01、R-03、R-04（适用项）、T-05 | 彼此并行 | 验证前将分支同步最新 main，确保 head 一致 |
| R-1M | R-1V、R-1G、T-05 | — | 按 R-01→R-03→R-04 顺序合并，每步核对 main |
| R-02 | R-1M、R-00；涉及 hash 部分依 U-01/R-04 | — | 依赖真实本地 RPC |
| R-2V / R-2G | R-02 | 彼此并行 | 独立验证/治理 |
| R-2M | R-2V、R-2G | — | 合并 R-02 并核对 main |
| R-05 | R-2M、R-00 | — | 只在 Host Remote 合并后 |
| R-06 | R-05（key 冻结） | 可在 R-05 后半段并行翻译，合并排 R-05 后 | 设置页 8 语言补齐 |
| R-07 | R-05、R-06、R-2M、Node ≥24.9 | 可按 spec 并行编写，最终验证依赖 R-05/R-06 | 6 spec / 118 用例 |
| R-3V / R-3G | R-05、R-06、R-07 | 彼此并行 | R-05/R-06/R-07 可按栈式分支/顺序合并；验证前同步 |
| R-3M | R-3V、R-3G | — | 顺序合并 R-05→R-06→R-07，每步核对 main |
| G-FINAL | C-4M、T-05、R-1M、R-2M、R-3M | — | 终局全量治理复扫与状态表 |

---

## 4. 节点卡（七项工件）

> 说明：`EXT-A`、`U-01`、`U-02`、`U-03` 为外部依赖/人工闸门，非本图执行派单节点，先列其输入输出约束；其余每个节点均给出七项工件。所有允许操作均受第 1 节规则约束：不改 main、不强推、不写密钥/个人数据/绝对共享路径、不改他人交付物（跨角色需协调入口转派原角色）。

### 4.1 外部依赖与人工决策闸门（不计执行角色）

- **EXT-A 公开合规盘点（合规司，已由协调入口另行派单）**
  - 目标：盘点公开仓库/候选分支的许可、版权头、隐私、个人数据、密钥、绝对路径、公开口径问题。
  - 输入：仓库 public 事实、D-01、PR #1～#3、main。
  - 依赖：无。
  - 允许操作：只读盘点；不得修复/提交/推送。
  - 验收条件：输出带编号的发现清单（含位置、证据、阻断级别、建议归口节点）。
  - 唯一主交付物：公开合规发现清单。
  - 责任角色：外部合规司（本图不重复派单）。

- **U-01 DEC-09 用户裁定（人工硬闸门）**
  - 目标：由用户裁定 `contentHash` 跨语言规范化策略（是否/如何对齐历史 TS 与 Rust UiHost、golden 范围、兼容与迁移边界）；本图不预设方案。
  - 输入：T-C02 §4 写入语义（`contentHash=sha256(JSON.stringify(value))`）、T-I21 报告未决项（DEC-09/OBS-I21-01/02）、R-00 取证（如需）。
  - 依赖：无（R-00 可并行供证）。
  - 允许操作：仅用户裁定；协调入口记录裁定编号/日期并写回知识；不得由执行角色代选。
  - 验收条件：裁定书面落盘并编号；明确关闭或继续保持 DEC-09；下游 R-03/R-04/R-05/R-07 按裁定更新依赖。
  - 唯一主交付物：DEC-09 用户裁定记录。
  - 责任角色：用户（人工闸门，不计执行角色）。

- **U-02 PR #4 是否纳入本轮（人工决策闸门）**
  - 目标：确认 PR #4 本轮是否合并/纳入范围，避免默认合并过期口径文档。
  - 输入：PR #4 `567b813` 内容、当前 main、公开口径与基线、检查 steps=0 事实。
  - 依赖：无。
  - 允许操作：用户/协调入口决策；不得由执行角色擅自合并。
  - 验收条件：书面“纳入/不纳入”；若纳入，指定更新口径与插入的合并位置，并要求走 V/G/合并门禁。
  - 唯一主交付物：PR #4 处置决定记录。
  - 责任角色：用户/协调入口（人工闸门）。

- **U-03 T-I20 剩余范围源材料/落点确认（条件决策闸门）**
  - 目标：确认 TS Host Remote/React UI/locale/6 spec 的源材料可用性、目标仓库/目录与 Node ≥24.9 执行环境；由 R-00 先取证，缺口由协调入口确认。
  - 输入：R-00 报告、T-C02/T-B03/T-I21 报告。
  - 依赖：R-00。
  - 允许操作：协调入口/用户确认边界；不得以不存在的包名或旧快照排期。
  - 验收条件：明确源包/文件、目标落点、依赖预算边界与运行环境；不可得项标 BLOCKED。
  - 唯一主交付物：T-I20 剩余范围前置确认记录。
  - 责任角色：用户/协调入口（条件人工闸门）。

### 4.2 前置与取证

#### P-01 前置事实与执行能力核验
- 目标：确认推送权限、Actions 当前可运行性、远端 main/PR 状态、PR #4 检查状态、本地工具链与 Node 版本，形成可用/不可用/未知结论。
- 输入：本图事实基线；仓库 `tansuo12/DSH-aixue-memory`；本地环境；GitHub 只读 API。
- 依赖：无。
- 允许操作：只读 API/命令、`git ls-remote`、无副作用的 `git push --dry-run`、`gh run view/list`、只读 branch protection 查询；不得 commit/push/建 PR/改文件。
- 验收条件：记录时间、命令、输出；逐项判定并给出证据：push 权限、分支保护/合并方式、Actions 最近 run（区分 main/PR/无关分支）、PR #4 steps=0 状态、本地 rust/cargo/deny/audit 与 Node/pnpm 版本；任何阻塞映射到下游节点；不得把未知写成已具备。
- 唯一主交付物：`preflight-evidence-2026-12-21.md`（原始输出摘要 + 未知/阻塞表）。
- 责任角色：dsh-test-engineer

#### R-00 T-I20 剩余范围外部接口与环境取证
- 目标：对官方 DSH UI Remote/slot 契约、历史 TS 包/6 spec/locale 源材料与 Node ≥24.9 环境做只读取证，明确 R-01～R-07 的输入与边界。
- 输入：`docs/rust-rewrite/dsh-official-baseline.md`（固定 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`/`dsh-v0.3.0-rc.4`）、T-C02、T-B03、T-I21 报告、本地环境。
- 依赖：无（可与 P-01/EXT-A 并行）。
- 允许操作：只读仓库/官方快照/本地环境检查；不得写生产实现、不得改仓库、不得新增依赖。
- 验收条件：给出官方 UI Remote/slot/config 契约的精确路径与行号；确认历史 TS 包、6 spec、locale 源文件是否可用及位置；记录 Node/pnpm 实测版本与 ≥24.9 缺口；列出 R-02/R-05/R-06/R-07 的阻塞/可开工结论；不编造上游 API 或元数据。
- 唯一主交付物：`research/T-I20-residual-evidence.md`
- 责任角色：dsh-ai-researcher

### 4.3 A 后修复与 B 文档口径

#### B-01 公开合规与文档口径修复（主基线分支）
- 目标：修复 A 审计中不特定归属 #1/#2/#3 分支的公开合规问题，并按 D-01/D-02 统一当前文档口径（public 有意为之、公开合规持续门禁；解除冻结与授权分支/PR/验证后合并），不篡改历史记录。
- 输入：EXT-A 发现清单；D-01/D-02；main `cc33633`；P-01；现有旧口径位置（例：`docs/rust-rewrite/license-provenance.md`、`docs/deliveries/T-L04/release-checklist.md`、`docs/deliveries/T-L05/naming-consistency-report.md`、`docs/deliveries/T-G18R/T-G18R-fix-report.md`、`verification/T-VL01*.md` 等）。
- 依赖：EXT-A 完成；P-01 确认推送凭据与 Actions 状态。
- 允许操作：从最新 main 新建功能分支（建议 `docs/public-compliance-baseline`）；仅修改文档/许可/版权/CI 口径等非行为内容；提交、推远端、开 PR；不得改 main、不强推、不改历史、不写密钥/个人数据/绝对共享路径；若 A 发现涉及 Rust/TS 行为缺陷，拆出 dsh-backend/dsh-frontend 节点，不在本节点改。
- 验收条件：A 的每条阻断/高优发现均有处置映射与证据；D-01/D-02 在唯一权威位置准确落地；当前状态不再出现“当前私有/公开时点待定”等与 D-01 冲突表述（历史留档保留并标【外部历史】）；不虚构历史；本地自检按 §1.3 执行并记录；`git diff --check` 为 0；PR 已开；新推送触发的 CI run 如实记录，若 steps=0 标 `CI_NOT_RUN`，不得声称通过。
- 唯一主交付物：PR-B（分支头 SHA + PR URL + A 发现闭环表 + 本地自检日志）。
- 责任角色：dsh-fullstack

#### B-02 候选 PR 分支阻断项修复（条件节点）
- 目标：若 A 判定 #1/#2/#3 分支头存在阻断性合规/隐私/许可/口径问题，在对应原 PR 分支做最小修复并推送更新，保证合并门禁前清零。
- 输入：EXT-A 发现；PR #1 `f6aca68`、#2 `dae3649`、#3 `883ec02` 分支；B-01 口径决定。
- 依赖：EXT-A；P-01。
- 允许操作：仅在对应 PR 分支追加最小文档/口径/元数据修复并推送，不改 main、不强推；代码行为缺陷不在本节点修复，停止并回协调入口转原角色（dsh-backend/dsh-frontend）处理；执行前确认不违反“不得改他人交付物”，需协调入口转派/授权。
- 验收条件：A 对 #1/#2/#3 的阻断项逐条闭合或有明确转派记录；记录各分支新 head SHA；受影响分支本地全量测试/门禁与口径检查有原始输出；PR 仍可合并；若无此类发现，出具 “N/A + EXT-A 证据引用”记录。
- 唯一主交付物：PR 分支闭环表 + 更新后的 PR 分支头 SHA（或 N/A 记录）。
- 责任角色：dsh-fullstack

#### B-03 B 门禁独立验证
- 目标：独立验证 B-01/B-02 各 PR 头，提供原始命令输出，不采信实现者自述。
- 输入：B-01/B-02 PR 头 SHA；固定工具链；EXT-A 清单；CI 状态。
- 依赖：B-01；B-02（如触发）。
- 允许操作：只读检出/临时工作树、运行全量测试与门禁、读取 CI 原始日志；不得修改分支/提交/推送。
- 验收条件：记录各 head SHA、工具链与每条命令退出码；按 §1.3 全量执行并附原始输出；提取 suites/passed/failed/ignored、警告数、SPDX 计数；B-01 仅文档时预期 8 成员/68 包/74 suites/519 passed/0 failed/1 ignored（实际偏差须解释）；CI run 如 started 且 steps>0 附 run ID 与原始日志；steps=0 时明写 `CI_NOT_RUN (steps=0)` 并说明本地等价及工具链差异；EXT-A 发现闭环逐条核对；无开放阻断。
- 唯一主交付物：`verification/B-01-independent-verification.md` + `evidence/` 原始日志。
- 责任角色：dsh-test-engineer

#### B-04 B 治理全量复扫
- 目标：对 B PR 头做治理全量复扫，以 K-xx 登记漂移/熵，确认 D-01/D-02 口径、事实与历史留档一致。
- 输入：B PR 头；EXT-A 清单；仓库文档/代码/依赖清单/历史记录。
- 依赖：B-01；B-02（如触发）。
- 允许操作：只读全量扫描、编号、出报告；不修复、不改文件；不得用“零命中”替代范围说明。
- 验收条件：全量重扫并列出检查范围；K-xx 含位置、证据、严重级别、是否阻塞；覆盖可见性/授权口径、唯一事实源、基线数字、历史【外部历史】标注、绝对路径/个人数据/密钥、许可证头与清单、依赖预算、死文档/冗余；每条发现闭合或有阻塞标记；结论明确能否进入合并闸门。
- 唯一主交付物：`governance/B-01/B-01-governance-rescan.md`（K-xx 状态表）。
- 责任角色：dsh-consistency-governor

#### B-05 B 门禁发现修复（条件节点）
- 目标：修复 B-03/B-04 发现的文档/口径/合规问题并更新 B PR。
- 输入：B-03 报告、B-04 报告、B PR 头。
- 依赖：B-03、B-04。
- 允许操作：在 B 对应分支追加提交并推送（不改 main、不强推）；仅限文档/口径/非行为配置；行为代码问题转 dsh-backend/dsh-frontend 节点；不得改他人交付物。
- 验收条件：每条 V/G 发现逐项闭合；记录新 head SHA；必须全量重跑 B-03 与 B-04（非仅变更点）并 PASS；PR 更新；无新增漂移。
- 唯一主交付物：修复提交列表 + 闭合矩阵 + 重跑后的 B-03/B-04 报告。
- 责任角色：dsh-fullstack

#### B-06 B 分支同步 #3 后 main
- 目标：在 #1→#2→#3 合并后，将 B 分支同步到最新 main，解决文档冲突且不回退已合入口径，保持 B PR 可合并。
- 输入：B 分支/B PR；C-3M 后 main SHA；B-03/B-04/B-05 结果。
- 依赖：C-3M、B-03、B-04、B-05（如有）。
- 允许操作：在 B 分支合并最新 main（普通 merge commit，不强推）；解决冲突仅限 B 范围文档；推送更新原 PR；不得改 main/行为代码。
- 验收条件：`git merge-base --is-ancestor main B-HEAD` 为真；B PR 相对最新 main 的 diff 仅含 B 修复；冲突解决不丢 D-01/D-02 与历史标注；`git diff --check` 为 0；记录新 head SHA；PR 更新。
- 唯一主交付物：同步后的 PR-B head SHA + 冲突解决记录。
- 责任角色：dsh-fullstack

### 4.4 C：按 #1→#2→#3 顺序合并并核对 main

> 合并节点统一硬条件：**测试通过 + 无合规隐私许可问题**；已验证 head SHA 与 PR 当前 head 一致；PR mergeable。合并方式建议 merge commit（保留已验证提交 SHA；若仓库策略不同，执行前记录实际方式并以合并后 main 全量验证为准）。每步合并后按 §1.2/§1.3 核对 main。

#### C-1V PR #1 合并前独立验证
- 目标：独立验证 PR #1 head 在当前 main 上可合并、全量测试/门禁通过，且交付物无隐私/许可/合规开放项。
- 输入：PR #1 head（`f6aca68` 或 B-02 更新后 SHA）；main `cc33633`；EXT-A 闭环；CI 日志。
- 依赖：P-01、EXT-A、B-02（如触及 #1）。
- 允许操作：只读检出/临时合并树验证、运行 §1.3、读原始 CI 日志；不得改分支。
- 验收条件：记录 head SHA；在干净工作树验证 PR #1 head（必要时与当前 main 合并树）；全量测试/门禁原始输出，预期 docs-only 8/68/74/519/0/1（以实际为准，偏差说明）；现有 PR checks success 或新 CI/本地等价；EXT-A 对 #1 的无阻断闭环；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-1V-pr1.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-1G PR #1 治理复扫
- 目标：对 PR #1 head 做公开合规与治理全量复扫，确认无阻塞 K-xx。
- 输入：PR #1 head；EXT-A；D-01/D-02；main 事实。
- 依赖：EXT-A、B-02（如触及 #1）；可与 C-1V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；公开合规（隐私/许可/版权头/依赖/绝对路径/引用）零阻断；口径与历史标注一致；列出 K-xx 与开放状态；给出允许/拒绝合并结论。
- 唯一主交付物：`governance/C-1G-pr1-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-1M 合并 PR #1 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 PR #1，并核对合并后 main 的验证结果。
- 输入：PR #1 已验证 head；C-1V/C-1G 通过报告；main 当前 SHA；D-02 授权。
- 依赖：C-1V、C-1G、P-01。
- 允许操作：执行已授权合并并记录方式/merge commit；合并后只读核对 main、观察或触发现有 CI（push 事件）/本地等价；不改代码、不强推、不跳过门禁。
- 验收条件：合并前核对“测试通过 + 无合规隐私许可问题”、head SHA 与已验证一致、mergeable；合并后记录 main 新 SHA；main push CI 原始日志成功且 steps>0（或标 `CI_NOT_RUN` 并附固定 1.100.1 本地等价全量输出）；核对 8/68/74/519/0/1、SPDX/门禁、`git diff --check`；若偏差立即停止后续合并并回退修复。
- 唯一主交付物：`merge/C-1-merge-record.md`（前后 SHA、run ID、main 验证原始证据）。
- 责任角色：dsh-fullstack

#### C-2V PR #2 合并前独立验证 + main#1 核对
- 目标：核对 PR #1 合并后的 main，并独立验证 PR #2 在当前 main 上可合并且全量测试/门禁通过。
- 输入：C-1M 后 main；PR #2 head（`dae3649` 或更新后）；EXT-A #2 闭环；CI 日志。
- 依赖：C-1M、EXT-A、B-02（如触及 #2）。
- 允许操作：只读验证、临时合并树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#1 实测状态与 PR #2 head SHA；在干净工作树验证 PR #2 head（与 main#1 合并树）；预期 8 成员/68 包/79 suites/559 passed/0 failed/1 ignored（以实际为准）；现有 PR 事件 run `50639895570` success 仅在 head 未变且与 main#1 组合未引入差异时可作参照，否则新跑 CI/本地等价；EXT-A 对 #2 无阻断；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-2V-pr2.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-2G PR #2 治理复扫 + main#1 漂移检查
- 目标：对 main#1 与 PR #2 head 做全量治理复扫，确认合规/口径/文档无漂移。
- 输入：main#1；PR #2 head；EXT-A；B-04/B-02 记录。
- 依赖：C-1M、EXT-A、B-02（如触及 #2）；可与 C-2V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：覆盖 main#1 与 PR #2 新增/修改文件；无公开合规阻断；无计数/口径漂移；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/C-2G-pr2-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-2M 合并 PR #2 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 PR #2，并核对合并后 main。
- 输入：PR #2 已验证 head；C-2V/C-2G 通过；main#1 已验证。
- 依赖：C-2V、C-2G。
- 允许操作：执行已授权合并；合并后只读核对 main、读取 push CI/本地等价；不改代码、不强推。
- 验收条件：合并前双条件满足且 head 一致、mergeable；合并后记录 main SHA；main 全量结果预期 8/68/79 suites/559 passed/0 failed/1 ignored、SPDX 计数与门禁以原始输出为准；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；`git diff --check` 零问题；偏差即停并回退修复。
- 唯一主交付物：`merge/C-2-merge-record.md`。
- 责任角色：dsh-fullstack

#### C-3V PR #3 合并前独立验证 + main#2 核对
- 目标：核对 PR #2 合并后的 main，并在 **main#2 + PR #3 组合树**上独立验证全量测试/门禁；不得只用 PR #3 旧的 568 run。
- 输入：C-2M 后 main；PR #3 head（`883ec02` 或更新后）；EXT-A #3 闭环；T-I20 报告。
- 依赖：C-2M、EXT-A、B-02（如触及 #3）。
- 允许操作：只读验证、干净工作树合并/临时工作树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#2 与 PR #3 head SHA；验证组合树（若分支需同步/解决冲突，先由对应执行角色同步并推送，再以新 head 重验）；预期 9 成员/69 包/16 条内部边、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning（全部以原始输出为准）；明确旧 PR run `50641611448`（79/568）不单独作为组合树证明；EXT-A 对 #3 无阻断；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-3V-pr3.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-3G PR #3 治理复扫 + main#2 漂移检查
- 目标：对 main#2 与 PR #3 head/组合树做全量治理复扫，核对契约、计数、公开合规与历史标注。
- 输入：main#2；PR #3 head；T-C02；T-I20 报告；EXT-A。
- 依赖：C-2M、EXT-A、B-02（如触及 #3）；可与 C-3V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：覆盖 main#2 与 PR #3 新增/修改文件；九成员/69 包/16 边口径一致；公开合规无阻断；K-xx 清单与允许/拒绝结论；未关闭项明确阻塞。
- 唯一主交付物：`governance/C-3G-pr3-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-3M 合并 PR #3 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 PR #3，并核对合并后 main（三 PR 合并完成态）。
- 输入：PR #3 已验证组合 head；C-3V/C-3G 通过；main#2。
- 依赖：C-3V、C-3G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 push CI/本地等价；不改代码、不强推。
- 验收条件：合并前双条件满足、head 一致、mergeable；合并后记录 main SHA；main 实测预期 9 成员/69 包/16 边、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning；CI steps>0 success 或 `CI_NOT_RUN` + 固定 1.100.1 本地等价；全量门禁与 `git diff --check` 通过；任何回退/计数偏差立即停止。
- 唯一主交付物：`merge/C-3-merge-record.md`。
- 责任角色：dsh-fullstack

#### C-4V main#3 验收 + B PR 合并前独立验证
- 目标：独立核对 #1→#2→#3 合并后的 main，并验证同步到最新 main 的 B PR head 全量测试/门禁与 A 发现闭环。
- 输入：C-3M 后 main；B-06 后 PR-B head；B-03/B-04/B-05 报告；EXT-A 清单。
- 依赖：C-3M、B-06。
- 允许操作：只读验证、临时工作树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#3 与 PR-B head SHA；分别验证 main#3（预期 9/69/16、84/608/0/1、213/213、0 warning）与 PR-B 合并树（docs-only 时计数不变，否则按实际并解释）；EXT-A 发现逐条核对；无隐私/许可/合规开放项；CI success（steps>0）或 `CI_NOT_RUN` + 本地等价。
- 唯一主交付物：`verification/C-4V-main-and-bpr.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-4G main#3 + B PR 治理复扫
- 目标：对 main#3 与 B PR head 做全量治理复扫，确认公开合规、口径与事实一致、无阻塞 K-xx。
- 输入：main#3；B-06 后 PR-B head；EXT-A；D-01/D-02；B-04/B-05。
- 依赖：C-3M、B-06；可与 C-4V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫 main#3 与 B diff；可见性/授权口径、唯一事实源、基线数字、历史标注、隐私/许可/路径扫描均通过；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/C-4G-main-and-bpr-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-4M 合并 B PR 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 B PR，并核对合并后的最新 main。
- 输入：PR-B 已验证 head；C-4V/C-4G 通过；main#3。
- 依赖：C-4V、C-4G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：双条件满足、head 一致、mergeable；合并后记录 main SHA；若 B 仅文档，核对仍为 9/69/16、84/608/0/1、213/213（如改配置/脚本则按实际并说明）；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；全量门禁与 `git diff --check` 通过；D-01/D-02 当前口径在 main 生效；偏差即停。
- 唯一主交付物：`merge/C-4-merge-record.md`。
- 责任角色：dsh-fullstack

### 4.5 T-I21：基于最新 main 单独开 PR 再验证

#### T-01 T-I21 基于最新 main 重构分支并开 PR
- 目标：把 T-I21 增量从旧分支 `1f9fbcd` 提取到最新 main 的新分支，去除与已合并 #2/#3 重复的提交/合并谱系，单独开 PR。
- 输入：旧分支 `trae/agent-i21-dual-form` @ `1f9fbcd`（含 `f9480e4`、`fcca3ea`、`1f9fbcd` 三个 T-I21 文档提交）；C-4M 后 main；T-I21 报告；D-02。
- 依赖：C-4M、P-01。
- 允许操作：从最新 main 新建分支（如 `docs/t-i21-integration-on-main`），仅 cherry-pick/重建 T-I21 文档增量并解决冲突、更新事实到最新 main；推新分支、开新 PR；不得向 main 提交、不得强推旧分支、不得改 #2/#3 既有代码或他人报告历史数字。
- 验收条件：新分支包含最新 main（`git merge-base --is-ancestor`）；相对 main 的 diff 仅 T-I21 文档/报告增量，不含重复的 #2/#3 代码提交；旧分支未被强推/破坏；PR 已开；报告如实保留 OBS-I21-01/02、DEC-09 未决与未经用户实测声明；本地自检记录但不得称独立验证；`git diff --check` 0。
- 唯一主交付物：PR-T21（新分支头 SHA + PR URL + 增量提交映射）。
- 责任角色：dsh-backend

#### T-02 T-I21 PR 独立验证
- 目标：独立验证 T-I21 PR head 的全量测试/门禁与报告事实，不采信自检 84/608。
- 输入：T-01 PR head；最新 main；T-I21 报告；固定工具链。
- 依赖：T-01。
- 允许操作：只读检出/干净克隆、运行 §1.3、读 CI 原始日志；不得修改分支。
- 验收条件：记录 head SHA/工具链；全量原始输出预期 9/69/16、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning（偏差即报）；核查报告中的路径占位、提交计数、历史标注、OBS/DEC 未决；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价并注明差异；无自述替代证据。
- 唯一主交付物：`verification/T-02-ti21-verification.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### T-03 T-I21 治理全量复扫
- 目标：对 T-I21 PR head 做全量治理复扫，登记漂移并核对报告与仓库事实。
- 输入：T-01 PR head；main 事实；T-C02/T-I21 报告；EXT-A。
- 依赖：T-01；可与 T-02 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；谱系无重复提交、口径与实际一致、无死链/绝对路径/隐私/许可问题；K-xx 清单与允许/拒绝结论；未决 OBS/DEC 不得被写成已解决。
- 唯一主交付物：`governance/T-03-ti21-governance-rescan.md`。
- 责任角色：dsh-consistency-governor

#### T-04 T-I21 门禁发现修复（条件节点）
- 目标：修复 T-02/T-03 发现并更新 T-I21 PR，修复后全量重跑/重扫。
- 输入：T-02/T-03 报告；T-I21 PR head。
- 依赖：T-02、T-03。
- 允许操作：在 T-I21 分支追加文档/口径修复并推送（不改 main、不强推）；若发现代码缺陷，拆出 dsh-backend 修复并重验；不修改他人历史报告。
- 验收条件：每条发现闭合；记录新 head SHA；T-02 与 T-03 全量重跑 PASS；PR 更新。
- 唯一主交付物：修复提交 + 闭合矩阵 + 重跑后的 T-02/T-03 报告。
- 责任角色：dsh-backend

#### T-05 合并 T-I21 PR 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 T-I21 PR，并核对合并后的 main。
- 输入：T-I21 已验证 head；T-02/T-03（及 T-04 重跑）通过；main#B。
- 依赖：T-02、T-03、T-04（如有）、C-4M。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：双条件满足、head 一致、mergeable；合并后记录 main SHA；全量预期 9/69/16、84/608/0/1、213/213、0 warning（以实际原始输出为准）；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；`git diff --check` 通过；偏差即停。
- 唯一主交付物：`merge/T-05-ti21-merge-record.md`。
- 责任角色：dsh-fullstack

### 4.6 T-I20 剩余、OBS-I21-01/02 与 DEC-09

> 执行顺序：U-01 先由用户裁定；R-01/R-03（及 R-04 如已裁定）可在 C-3M 后并行开发，但合并排在 T-05 之后；R-02 依赖 R-1M；R-05→(R-06/R-07) 依赖 R-2M。各分支合并前同步最新 main；新 head 需重验。

#### R-01 本地 RPC 传输层 + 最小客户端（OBS-I21-01a / T-I20 本地 RPC 最小客户端）
- 目标：把 `dao-ui-host` 的 30 个 UI 方法与版本/能力协商经本地 RPC 跨进程暴露，并提供独立形态最小客户端，补齐 OBS-I21-01 的 Rust 侧缺口。
- 输入：T-C02 契约；`dao-ui-host`（#3 已合入 main）；`dao-ipc-protocol`；T-I21 报告 OBS-I21-01；R-00 证据。
- 依赖：C-3M（可并行开发）；合并门禁等待 T-05。
- 允许操作：从 main 建分支，实现 Rust 本地 RPC 服务端/最小客户端、30 方法映射、版本协商、信封兼容、权限/能力拒绝、单写者/锁交接、有界帧/队列、测试与文档；提交、推远端、开 PR；不得新增运行时依赖或 unsafe、不得改 main、不得强推、不得改他人交付物。
- 验收条件：独立进程客户端可协商版本并调用全部 30 个 UI 方法，保持 `{ok,value}`/`{ok:false,code}` 兼容与双层错误语义；版本不兼容拒绝、鉴权/能力不足在写入前拒绝、单写者/关闭/边界有测试；30 方法契约矩阵与 `dao-ui-host` 一致；无安全/隐私路径泄漏；按 §1.3 自检并附原始输出；PR 已开；CI/本地状态如实标注；不宣称用户可用。
- 唯一主交付物：PR-R01 + 实现报告与 30 方法契约矩阵。
- 责任角色：dsh-backend

#### R-03 OBS-I21-02 ingest 处理器
- 目标：让 standalone/sidecar 写入产生的 pending ingest 行有确定处理器提升为候选根，使写入→候选→UI 确认/驳回可闭环。
- 输入：T-I21 报告 OBS-I21-02；写入路径/账本/outbox 现有实现；T-C01/T-C02 写入契约；U-01 裁定（涉及 contentHash 部分）。
- 依赖：C-3M；涉及 contentHash 的部分依赖 U-01；可与 R-01 并行开发。
- 允许操作：后端代码/测试/文档分支；实现/接线 ingest 处理器与必要契约文档；提交、推远端、开 PR；不得默认 DEC-09 任一方案、不得改 UI、不得新增运行时依赖/unsafe、不得改 main/强推。
- 验收条件：现有写入路径产生的 pending ingest 行可幂等、按 scope 隔离、可恢复地提升为候选根；候选可经 UiHost 列表读取并确认/驳回；冲突/失败/重启/重复投递有测试；未裁定 contentHash 相关验收明确标 BLOCKED 而非默认；全量 §1.3 原始输出；PR 已开。
- 唯一主交付物：PR-R03 + OBS-I21-02 闭合证据（测试与状态）。
- 责任角色：dsh-backend

#### R-04 DEC-09 裁定落地（条件节点）
- 目标：严格按 U-01 用户裁定落地 `contentHash` 规范化/兼容策略（代码、契约、测试或文档），不自行选型。
- 输入：U-01 裁定记录；T-C02 写入语义；R-00 取证；相关实现/测试。
- 依赖：U-01；必要时 R-00。
- 允许操作：在独立分支按裁定实现或仅更新契约/测试/文档；提交、推远端、开 PR；不得超出裁定范围、不得默认另一方案、不得改 main/强推。
- 验收条件：引用裁定编号；实现/文档/测试与裁定逐条对应；若要求跨语言对齐，提供可复现 golden 向量与对照原始输出；若不要求，则更新契约并纠正任何“已对齐”暗示；全量 §1.3 原始输出；PR 已开。
- 唯一主交付物：PR-R04 + 裁定落地映射与证据。
- 责任角色：dsh-backend

#### R-1V R-01/R-03/R-04 独立验证
- 目标：独立验证第一组残余 PR 头（同步最新 main 后），提供原始命令输出，重点验证跨进程 RPC 与写入闭环。
- 输入：R-01、R-03、R-04（适用项）PR head；T-05 后 main；U-01 状态；R-00 报告。
- 依赖：R-01、R-03、R-04（适用项）、T-05。
- 允许操作：只读检出/临时合并树、运行 §1.3 与额外跨进程集成测试、读 CI 原始日志；不得修改分支。
- 验收条件：逐个 PR 记录 head SHA、原始全量输出与退出码；R-01 真实跨进程调用 30 方法/版本与拒绝路径；R-03 端到端写入→pending→候选→UiHost 列表/确认/拒绝；R-04 按裁定 golden/文档验证；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；无实现者自述；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/R-1V-backend-increment.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-1G R-01/R-03/R-04 治理复扫
- 目标：对第一组残余 PR 头做全量治理复扫，登记 K-xx 并核对 OBS/DEC 状态。
- 输入：R-01、R-03、R-04 PR head；T-05 后 main；T-C02；U-01。
- 依赖：R-01、R-03、R-04（适用项）、T-05；可与 R-1V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；协议/方法/契约一致、无死代码与重复定义、无隐私/许可/路径问题；OBS-I21-01/02 状态按证据更新（OBS-I21-01 未含 R-02 不得标全闭）；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/R-1G-backend-increment-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-1M 顺序合并 R-01/R-03/R-04 并核对 main
- 目标：在各自满足“测试通过 + 无合规隐私许可问题”后顺序合并，并逐步核对 main 无回归。
- 输入：R-1V/R-1G 通过报告；各 PR 已验证 head；最新 main。
- 依赖：R-1V、R-1G、T-05。
- 允许操作：执行已授权合并；合并前按需将分支同步最新 main 并确保 head 与验证一致；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：逐个 PR 双条件满足且 head 一致、mergeable；合并顺序 R-01→R-03→R-04（R-04 未裁定则暂缓）；每次合并后记录 main SHA、原始全量测试/门禁输出、计数与 PR 验证一致且 0 failed、无回归；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；偏差即停。
- 唯一主交付物：`merge/R-1M-merge-records.md`（逐步记录）。
- 责任角色：dsh-fullstack

#### R-02 TS Host Remote（OBS-I21-01b / T-I20 剩余）
- 目标：在 TS 侧实现 Host Remote 适配层，连接真实本地 RPC，覆盖 30 方法、47 类型、版本协商与双层信封兼容。
- 输入：R-01 合入后的本地 RPC 协议与客户端；T-C02；R-00 取证；T-I20 报告；D-02。
- 依赖：R-1M、R-00；涉及 contentHash 的接口依 U-01/R-04。
- 允许操作：按 U-03 确认的落点新增/修改 TS Host Remote 与测试/文档；提交、推远端、开 PR；不得新增运行时 npm 依赖、不得把业务规则写入 UI/适配层、不得改 main/强推。
- 验收条件：连接真实本地 RPC 进程（非仅 mock）完成版本/能力协商与 30 方法调用，类型/信封/错误映射与 T-C02 一致；版本不兼容/拒绝码/关闭有测试；`panel.host` 主机方法契约在 TS 侧可测；Node ≥24.9 下 typecheck/lint/build/test 原始输出；CI/本地如实标注；PR 已开。
- 唯一主交付物：PR-R02 + 30 方法/47 类型契约对照表。
- 责任角色：dsh-fullstack

#### R-2V R-02 独立验证
- 目标：独立验证 TS Host Remote PR 与真实本地 RPC 的跨进程契约一致性。
- 输入：R-02 PR head；R-01 合并态 main；T-C02；Node ≥24.9 环境。
- 依赖：R-02。
- 允许操作：只读检出、启动真实本地 RPC 进程、运行测试/类型检查/lint、读原始日志；不得改分支。
- 验收条件：记录 head/Node/pnpm 版本；真实跨进程 30 方法、版本协商、信封与拒绝码原始输出；TS/Rust 契约对照无缺漏；全量 §1.3 及 TS 门禁通过；无自述替代证据；CI/本地状态如实标注。
- 唯一主交付物：`verification/R-2V-ts-host-remote.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-2G R-02 治理复扫
- 目标：对 R-02 PR head 做全量治理复扫，核对契约、依赖与文档一致性。
- 输入：R-02 PR head；T-C02；T-I20/T-I21 报告；EXT-A。
- 依赖：R-02；可与 R-2V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；30 方法/47 类型/信封/错误无漂移；无新增运行时依赖/死码/硬编码业务规则；无隐私/许可/路径问题；K-xx 清单与允许/拒绝结论；OBS-I21-01 可在 R-01+R-02 均合并后闭合的说明准确。
- 唯一主交付物：`governance/R-2G-ts-host-remote-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-2M 合并 R-02 并核对 main
- 目标：在“测试通过 + 无合规隐私许可问题”后合并 R-02，并核对 main。
- 输入：R-2V/R-2G 通过；R-02 已验证 head。
- 依赖：R-2V、R-2G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：双条件满足、head 一致、mergeable；记录 main 新 SHA；全量测试/门禁与 R-2V 预期一致、0 failed、无回归；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；偏差即停。
- 唯一主交付物：`merge/R-2M-merge-record.md`。
- 责任角色：dsh-fullstack

#### R-05 React UI（T-I20 剩余）
- 目标：实现 React UI 的面板、五标签管理弹窗与设置页，完整覆盖加载/空/错误/禁用/分页状态与用户交互。
- 输入：T-C02/T-C01 UI 契约；R-02 合并态 Host Remote；R-00 取证；U-01 对 create/update 的约定（如涉及）。
- 依赖：R-2M、R-00。
- 允许操作：按 U-03 落点新增/修改 React UI 组件与测试/文档；提交、推远端、开 PR；只经 Host Remote 调用；不复制业务规则、不新增运行时 npm 依赖、不改 main/强推。
- 验收条件：五标签管理弹窗、搜索过滤、分页/加载/空态、批量确认/驳回与二次确认、单条确认/驳回、错误展示；`MEMORY_DISABLED` 降级、Tier A 重载与 P2 变更刷新；设置四项预设、P2 设置组、保存后运行时身份/生效状态与错误本地化；所有状态可预测、无未处理错误；Node ≥24.9 下 typecheck/lint/build/test 原始输出；PR 已开；不宣称可用。
- 唯一主交付物：PR-R05 + UI 状态/契约映射报告。
- 责任角色：dsh-frontend

#### R-06 locale 8 语言补齐（T-I20 剩余）
- 目标：按 UI/管理/设置最终 key 补齐 8 语言（zh/en/ja/es/fr/de/ru/pt），关闭设置页 2/8 语言缺口，统一错误本地化。
- 输入：T-C02 locale 基线（panel/manager 162 key/8 语言；设置页 156 key/基线 2/8）；R-05 key 冻结；R-02 拒绝码。
- 依赖：R-05（key 冻结）；可在 R-05 后半段并行翻译，合并排在 R-05 后。
- 允许操作：仅改 locale 文案/测试/文档；提交、推远端、开 PR；不改行为/业务规则、不改 main/强推。
- 验收条件：面板/管理 162 key 与设置页 156 key 在 8 语言下无缺失/多余/占位符；无用户可见硬编码文本；Remote/UI 错误码均有本地化；回退语言确定；测试原始输出；PR 已开。
- 唯一主交付物：PR-R06 + 8 语言 key 覆盖矩阵。
- 责任角色：dsh-frontend

#### R-07 6 spec / 118 用例（T-I20 剩余）
- 目标：落地并跑通 6 个客户端 spec（manager.client、manager.store、panel.client、panel.host、panel.mount、settings.client）对应 118 用例，固化回归。
- 输入：T-C02 §13 与 `contract-baseline.md` 六 spec 清单；R-02/R-05/R-06；R-00 取证；Node ≥24.9 环境。
- 依赖：R-2M、R-05、R-06（可按 spec 提前编写，最终验证依赖全部完成）。
- 允许操作：新增/移植 6 个 spec 与必要测试配置；必要时修复测试暴露的缺陷（生产修复需单独标注并走对应角色复核）；提交、推远端、开 PR；不得放宽断言/跳过用例、不得无理由新增运行时依赖、不改 main/强推。
- 验收条件：6 个 spec 文件齐全并映射到 118 用例；Node ≥24.9 下实际执行且无 skip/only/放宽；覆盖五标签/过滤/批量与二次确认/分页加载、store P2/禁用/重载/刷新、panel 卡片与错误、panel.host 全方法与 runtimeInfo/embedding/向量重建/scope/P2、mount/入口/无候选稳定、settings 四预设/P2/保存身份/错误本地化；原始测试输出与失败为 0；PR 已开；由 R-3V 独立重跑与审计断言。
- 唯一主交付物：PR-R07 + 6 spec→118 用例映射表 + 原始测试输出。
- 责任角色：dsh-frontend

#### R-3V R-05/R-06/R-07 独立验证
- 目标：独立验证 UI/locale/6 spec 增量（同步最新 main 后），不采信实现者测试自述。
- 输入：R-05/R-06/R-07 PR head；最新 main；T-C02；Node ≥24.9 环境。
- 依赖：R-05、R-06、R-07。
- 允许操作：只读检出/临时合并树、启动真实 RPC、运行 UI 测试/类型检查/lint、审计断言强度、读原始日志；不得改分支。
- 验收条件：记录各 head/工具链；全量 §1.3 + UI 门禁原始输出；6 spec 全部运行、无 skip/only/断言放宽；118 用例可追溯；locale 8 语言覆盖矩阵实测；真实 Host Remote/RPC 集成验证；无实现者自述替代；CI/本地状态如实标注。
- 唯一主交付物：`verification/R-3V-ui-locale-spec.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-3G R-05/R-06/R-07 治理复扫
- 目标：对 UI/locale/spec PR 做全量治理复扫，检查契约漂移、死码/冗余、硬编码与文档一致性。
- 输入：R-05/R-06/R-07 PR head；T-C02；R-02；EXT-A。
- 依赖：R-05、R-06、R-07；可与 R-3V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；UI 状态/组件/契约与 T-C02 一致；locale key 与 UI 使用面一致、无硬编码；spec 无放水模式；无隐私/许可/路径/依赖预算问题；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/R-3G-ui-increment-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-3M 顺序合并 R-05→R-06→R-07 并核对 main
- 目标：在各自满足“测试通过 + 无合规隐私许可问题”后顺序合并，并逐步核对 main。
- 输入：R-3V/R-3G 通过；R-05/R-06/R-07 已验证 heads；最新 main。
- 依赖：R-3V、R-3G。
- 允许操作：执行已授权合并；若栈式分支，按序合并/同步 base，确保 head 与验证一致；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：每个 PR 双条件满足、head 一致、mergeable；合并顺序 R-05→R-06→R-07；每步记录 main SHA、原始全量测试/门禁、0 failed、无回归、locale/spec 计数与验证一致；CI steps>0 success 或 `CI_NOT_RUN` + 本地等价；偏差即停。
- 唯一主交付物：`merge/R-3M-merge-records.md`。
- 责任角色：dsh-fullstack

### 4.7 终局治理

#### G-FINAL 终局全量治理复扫
- 目标：在所有本轮合并完成后，对 main 做终局全量治理复扫，形成事实状态表并核对未决项。
- 输入：main 最终 SHA；C-4M/T-05/R-1M/R-2M/R-3M 合并记录与原始验证输出；EXT-A；U-01 裁定；OBS/DEC 清单。
- 依赖：C-4M、T-05、R-1M、R-2M、R-3M。
- 允许操作：只读全量扫描、K-xx 编号、状态汇总；不修复、不改文件。
- 验收条件：从原始 CI/本地日志核对最终 main 计数与门禁（预期 9/69/16、84/608 基线加残余增量，以实际为准）；K-xx 全部闭合或有明确接受依据；OBS-I21-01/02、DEC-09、T-I20 剩余范围、PR #4 状态准确列示；D-01/D-02 口径持续成立；明确“未经用户实测不得声称可用”；给出最终放行/阻塞结论。
- 唯一主交付物：`governance/final-round-governance-report.md`（含未决状态表）。
- 责任角色：dsh-consistency-governor

---

## 5. 独立验证 / 治理复扫 / 合并门禁映射表

| 对象 | 必须独立验证（dsh-test-engineer） | 必须治理复扫（dsh-consistency-governor） | 合并节点（dsh-fullstack） | 合并后核对 |
|---|---|---|---|---|
| B-01/B-02 修复分支 | B-03 | B-04 | C-4M（经 B-06 同步） | C-4V/C-4G 再验 main 与 B PR |
| PR #1 | C-1V | C-1G | C-1M | 记录 main SHA、push CI/本地全量、74/519、门禁 |
| PR #2 | C-2V | C-2G | C-2M | 记录 main SHA、push CI/本地全量、79/559、门禁 |
| PR #3 | C-3V（组合树） | C-3G | C-3M | 记录 main SHA、push CI/本地全量、84/608、9/69/16、213/213 |
| B PR | C-4V | C-4G | C-4M | 记录 main SHA、全量门禁、口径生效 |
| T-I21 | T-02 | T-03 | T-05 | 记录 main SHA、push CI/本地全量、84/608、213/213 |
| R-01/R-03/R-04 | R-1V | R-1G | R-1M | 每步 main SHA、原始全量测试/门禁、0 failed、无回归 |
| R-02 | R-2V | R-2G | R-2M | main SHA、原始全量、契约一致 |
| R-05/R-06/R-07 | R-3V | R-3G | R-3M | 每步 main SHA、原始全量、118 用例/locale 一致 |
| 终局 | 各增量 V | G-FINAL | — | 最终状态表与未决清单 |

**合并节点执行公式（所有合并节点一致）**：
1. 核对“测试通过”（对应 V 报告原始输出全部通过、0 failed、CI steps>0 success 或已标 `CI_NOT_RUN` 的本地等价）且“无合规隐私许可问题”（EXT-A 无开放阻断、G 报告无阻塞 K-xx、许可/SPDX/依赖/路径扫描通过）。
2. 核对 PR head SHA == 已验证 SHA，PR mergeable；否则不合并，重验新 head。
3. 执行合并并记录方式与 merge commit；不跳过门禁、不强推、不改 main 历史。
4. 合并后读取 main push CI 原始输出（要求 steps>0 且 success）或固定 1.100.1 本地等价全量输出；核对计数与预期、`git diff --check`、门禁；任何偏差停止后续步骤并退回修复、重新走 V/G。

---

## 6. 本轮完成定义与未决

- **本轮完成定义**：B 修复分支经 V/G 并合并；#1→#2→#3 按序合并且每步 main 有原始验证证据；T-I21 基于最新 main 新开 PR、经 V/G 并合并；OBS-I21-01（R-01+R-02）、OBS-I21-02（R-03）、DEC-09（按 U-01 与 R-04）、T-I20 剩余（R-02/R-05/R-06/R-07）按优先级推进到各自门禁；G-FINAL 状态表给出闭合/未决；所有“未知”未被写成已具备。
- **不宣称可用**：真实 DSH 宿主、TS/Cordis 壳、React UI 在真实宿主的集成、Windows、Node 环境与用户实测 U-1～U-6 均未在本轮自动成立；未经用户实测不得声称系统可用。
- **当前不改动**：本文件仅为规划交付；未修改仓库既有文件、未提交、未推送、未新建 PR。
