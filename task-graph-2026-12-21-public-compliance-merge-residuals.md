# DSH-DAO 本轮可执行任务图（公开合规 / 文档口径 / #1→#3 合并 / T-I21 / T-I20 剩余 / OBS / DEC-09）

- 编制日期：2026-12-21（Asia/Shanghai）
- 编制角色：dsh-eng-manager（只做规划与验收标准设计，不写实现、不直接联系用户）
- 授权依据：D-01（仓库 public 系用户有意为之，公开合规转为持续门禁）；D-02（解除冻结，授权功能分支提交、推送、开 PR，并在验证与治理通过后合并）
- 本版修订（2026-12-21，原地更新）：补充契约核对 C-01～C-09 / A-01～A-14 与契约边界裁定/接线节点；补充 handoff 内部治理材料边界；合并闸门扩为六条；保留 Actions 可能恢复但以新 run 实测 `steps>0` 为准，保留本地缺 Rust / Node<24.9 的 BLOCKED 规则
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
| U-K8 | C-01 的 30 个 UI 方法接入落点是否与 OBS-I21-01 方向相关并须用户确认 | C-00、C-01W、R-01、R-02 | 契约核对已确认 C-01 未接线；T-I20 30 个 UI 方法未接入 sidecar/RemoteBridge，T-I19 白名单仍只 18 个 sidecar 方法；落点不得自行选定 | 由 C-00 记录与 OBS-I21-01 方向的关系和选项；如相关，由协调入口按 U-04 提请用户确认 | 相关且未确认前，C-01 落点保持“待用户确认”，C-00 不拍板、C-01W 不实现该落点，R-01/R-02 相应部分阻塞 |

### 0.3 契约核对输入（协调入口 2026-12-21 补充）

- 已完成事实：T-I21 是 T-I19 + T-I20 最终文件树的**逐字节并集，但无跨线接线**。
- 冲突 9 项：`C-01`～`C-09`；对齐 14 项：`A-01`～`A-14`。全部纳入 C-00 逐项归口、C-01W（C-08 除外）/C-08W 落地与 C-1WV/C-1WG/C-1WM 验证/治理/合并门禁。

| 冲突编号 | 已知内容 | 优先级/归口 |
|---|---|---|
| C-01 | T-I20 的 30 个 UI 方法未接入 sidecar/RemoteBridge；T-I19 白名单仍只 18 个 sidecar 方法 | 高；C-00 裁定边界，**落点如与 OBS-I21-01 方向相关则标“待用户确认”（U-04），不自行选定**；C-01W 仅按确认结果接线 |
| C-02 | 两套 RPC 线格式不兼容且无翻译层 | 高；C-00 定边界/归属，C-01W 实现兼容或翻译层并测试 |
| C-03 | 4 键配置两套独立实现（u32/i64、错误口径不一致） | 高；C-00 定单一来源与错误口径，C-01W 统一 |
| C-04 | 协议身份不一致/未统一 | C-00 裁定，C-01W 统一协议身份与协商 |
| C-05 | 错误码映射不一致 | C-00 裁定映射表，C-01W 实现并测试 |
| C-06 | UiHost 生产装配缺失，T-I21 只用夹具驱动 | 高；C-00 定装配边界，C-01W 补生产装配并替换仅夹具路径 |
| C-07 | 方法命名/参数不一致 | C-00 裁定规范，C-01W 对齐并补契约测试 |
| C-08 | 插件 manifest 缺失 | **单列 C-08W**（不并入 C-01W 接线提交）；C-00 定边界，R-00/U-03 供外部条件 |
| C-09 | 双份信封类型 | C-00 定唯一信封类型/兼容层，C-01W 去重并测试 |

- 对齐 14 项 `A-01`～`A-14`：输入清单以协调入口/契约核对原始件为准；C-00 必须逐项建立“编号 → 归口节点 → 动作 → 验收 → 依赖”映射，C-01W 逐项落地，**不得漏项、不得用概述替代逐项验收**。
- 本图不把 C-01 落点写成既定方案；U-04 是条件人工确认闸门。

---

## 1. 角色、门禁与统一判定规则

### 1.1 角色约束
- 每个节点只绑一个执行角色，仅取：`dsh-backend`、`dsh-frontend`、`dsh-fullstack`、`dsh-test-engineer`、`dsh-consistency-governor`、`dsh-ai-researcher`。
- 外部/人工闸门（EXT-A、U-01～U-04）不属于执行派单节点，不计执行角色。
- 实现者不得验证自己的实现；审计/治理发现不得由治理者自己修复；修复后必须全量重扫。

### 1.2 强制门禁
- **V 门禁（独立验证）**：由 `dsh-test-engineer` 执行，必须附原始命令输出、退出码、commit SHA、工具链版本；不得引用实现者自述。标记为“必须独立验证”的对象见 §5 映射表。
- **G 门禁（治理复扫）**：由 `dsh-consistency-governor` 执行，输出 K-xx 编号、位置、证据、是否阻塞；修复后全量重扫（非抽样）；并检查公开仓库/PR 无内部治理材料。标记为“必须治理复扫”的对象见 §5。
- **合并硬条件（六条，缺一不可）**：每个合并节点执行前必须在验收条件中逐条写全并核对以下六条，同时已验证 head SHA 与当前 PR head 一致、PR mergeable：
  1. **意图一致（引裁定编号）**：对象、范围与 D-01/D-02 及对应任务/裁定编号一致，不夹带无关变更；
  2. **规范通过（命名/目录/许可头/NOTICE/无密钥隐私）**：命名、目录、SPDX/版权头、NOTICE/许可清单、无密钥/个人数据/敏感路径均通过；
  3. **文档与事实一致（README/SECURITY/handoff INDEX）**：README/SECURITY/发布文档与仓库事实一致；共享盘 handoff INDEX 只读核对一致（INDEX 不入公开仓库/PR）；
  4. **测试全量且有原始输出或 run**：全量测试/门禁有原始输出或 CI run；CI 未跑写明原因并补固定 1.100.1 本地等价（缺 Rust 工具链 / Node<24.9 则 BLOCKED，不得伪造通过）；
  5. **基于最新 main 无冲突且合规复核无漂移**：已验证组合树基于最新 main 无冲突，公开合规复核/治理复扫无开放阻断或漂移；
  6. **无内部治理材料入库**：确认公开仓库与 PR 均无 `docs/handoff`、handoff/交接文档或内部治理材料（只允许共享盘 `<root>/<team_agent_id>/handoff/`）。
- **合并后核对**：记录合并前后 main SHA/merge commit；读取本次合并触发的新 main push CI run 原始日志（**以新 run 实测 steps>0 且 success 为准**）或固定 1.100.1 本地等价全量输出（标 `CI_NOT_RUN`）；核对测试计数、六条门禁、`git diff --check` 与下一阶段预期；任何偏差立即停止后续合并并回退修复、重新验证/复扫。
- **CI 真实性与推送/合并节点**：Actions 可能已恢复的判断保留（见 §0.1），但**每个推送/合并节点以本次推送/合并新触发的 run 实测 steps>0 且 success 为准**；历史成功 run 不能替代本节点新 run；无新 run 或 steps=0 必须写 `CI_NOT_RUN (steps=0)` 并补本地等价、说明工具链差异，不得称为 CI 通过。本地缺少固定 Rust 1.100.1 或 `cargo-deny`/`cargo-audit`、或 Node<24.9 无法完成对应验证时标 BLOCKED，不得降格宣称通过。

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
P0 用户决策/硬前置 > P1 基础打通与闭环 > P2 UI/体验补齐 > P3 回归固化。DEC-09 是 P0 人工决策闸门，未裁定前相关实现不得启动或默认选型；契约边界裁定/接线（C-00/C-01W/C-08W）置于 R-01/R-02 等接线开发之前。

### 1.5 内部治理与交接材料边界（2026-12-21 改规）
- **存放位置**：交接文档属团队内部治理材料，只放共享盘 `<root>/<team_agent_id>/handoff/`（本环境共享根 `/trae/shared`），**不写入公开仓库、不进任何 PR、不安排 `docs/handoff` 入库**。
- **归属任务**：已另派任务 `6b28ad20` 落地 INDEX + T-I19/T-I20/T-I21；本图不重复派单、不接管该任务，只约束各节点不得把 handoff/内部治理材料写入仓库或 PR。
- **交接文档结构**：五段一页——①元信息；②方向与原则；③一句话现状与关键约束；④未决与风险；⑤下一步与待核实。
- **INDEX 顶部固定声明**：工作流唯一入口 `af_09143eb669b53eb2f42fa4e920f528508eabeb8e`（版本 3）；`af_e647acd49094ed4b13a0a4b71aeb6fa779cc1e37` 与 `af_ad9657e165ff14d92a813b4d93f1daa76e6e0ec5` 已停用，待创建者归档；**任何智能体不得在其中起执行**。
- **B-01 约束**：只改 README/SECURITY/发布文档等公开口径；不得创建/修改/提交 `docs/handoff` 或任何内部交接/治理材料。
- **合并前检查**：按 §1.2 第六条确认公开仓库与 PR 无内部治理材料；handoff INDEX 仅在共享盘只读核对（用于第 3 条文档与事实一致），不得复制进仓库/PR。

---

## 2. 优先级排序与拆分理由（OBS-I21-01/02、DEC-09、T-I20 剩余）

| 优先级 | 工作项 | 节点 | 拆分理由与依赖 |
|---|---|---|---|
| P0 | DEC-09 `contentHash` 跨语言规范化裁定 | U-01（用户），之后 R-04 | 属待裁定项，必须单列人工决策前置；决定是否/如何对齐历史 TS 与 Rust UiHost 的 hash 语义、golden 范围与兼容边界。本图不预设、不默认任一方案；未落盘前 R-04 不启动，R-03/R-05/R-07 涉及 hash 的验收保持未闭合 |
| P0/P1 | 契约边界裁定（C-01～C-09、A-01～A-14） | C-00（依赖 C-3M；C-01 落点相关时受 U-04 约束） | T-I21 是 T-I19+T-I20 最终文件树的逐字节并集但无跨线接线；必须先逐项裁定 9 项冲突与 14 项对齐的边界、归口、依赖和验收，才可接线。**C-01 落点如与 OBS-I21-01 方向相关，标“待用户确认”（U-04），不自行选定** |
| P1 | 契约接线实施（C-01～C-07、C-09、A-01～A-14） | C-01W（dsh-backend） | 独立接线节点，排在 R-01/R-02 等接线开发之前；落实 C-01 UI 方法接线（按 U-04 确认落点）、C-02 线格式兼容/翻译层、C-03 单一配置源、C-04 协议身份、C-05 错误映射、C-06 UiHost 生产装配、C-07 命名/参数、C-09 信封去重；C-08 单列不入本节点 |
| P1 | C-08 插件 manifest 单列 | C-08W（dsh-fullstack） | 插件 manifest 缺失单独成节点与独立 PR，避免与 C-01W 接线混提交；依赖 C-00、R-00/U-03（外部落点需要时） |
| P1 | 本地 RPC 传输层 + 最小客户端（OBS-I21-01a） | R-01 | UI 接线开发的首个工程项，但**必须排在 C-00/C-01W/C-08W 通过门禁并合并（C-1WM）之后**；`dao-ui-host` 目前只是 Rust 库，无跨进程本地 RPC，没有它 TS Host Remote/React UI/跨进程验收都无从验证。与 DEC-09 无硬依赖 |
| P1 | OBS-I21-02 ingest 处理器 | R-03 | 闭合“standalone/sidecar 写入仅入队 pending、无处理器提升候选根”的功能缺口，使写入→候选→UI 确认/驳回闭环。C-3M 后可并行开发；涉及 contentHash 的部分依赖 U-01，其余不阻塞 |
| P1（条件） | DEC-09 裁定落地 | R-04 | U-01 之后按裁定实现代码/契约/测试或纯文档澄清；避免跨语言语义漂移，不把“未做 golden”误写成对齐 |
| P2 | TS Host Remote（OBS-I21-01b / T-I20 剩余） | R-02 | 跨语言适配层，依赖 R-01 的本地 RPC 冻结并合并，且必须遵循 C-00/C-01W 的契约边界与 C-02 线格式/翻译层结论；是 React UI 的前置。OBS-I21-01 只有 R-01 + R-02 均验证合并后才闭合 |
| P2 | React UI（T-I20 剩余） | R-05 | 依赖 R-02；承载五标签管理、面板、设置、空/错/禁用/加载/分页状态；只消费 Host Remote，不写业务规则 |
| P2 | locale 8 语言补齐（T-I20 剩余） | R-06 | 基线设置页仅 2/8 语言、面板/管理 8 语言 162 key；key 冻结后可并行翻译，但合并依赖 R-05；独立验收“8 语言完整、无硬编码、错误本地化” |
| P2/P3 | 6 spec / 118 用例（T-I20 剩余） | R-07 | 需要 R-02+R-05+R-06 与 Node ≥24.9；作为回归固化放最后，可按 spec 并行编写；实现者写 spec，`dsh-test-engineer` 独立执行并审查断言，避免自证 |

**T-I20 剩余范围映射**：本地 RPC 最小客户端→R-01；TS Host Remote→R-02；React UI→R-05；locale→R-06；6 spec→R-07。  
**契约闭环口径**：C-01 落点相关时先经 U-04 用户确认，C-00 记录“待用户确认”不拍板；C-00 的 9 项冲突 + 14 项对齐必须逐项归口，C-01W/C-08W 逐项闭合或明确阻塞，C-1WV/C-1WG/C-1WM 验证、复扫、合并后才可进入 R-01/R-02 接线开发。  
**闭合口径**：OBS-I21-01 需 C-00/C-01W/C-08W 契约接线完成，且 R-01 与 R-02 均通过 V/G 并合并；OBS-I21-02 需 R-03 通过 V/G 并合并且 U-01 相关未决已明确；DEC-09 只由 U-01 用户裁定关闭（R-04 验证落地），不得由实现者自行宣告关闭。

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
  C3M --> C00[C-00 契约边界裁定]
  U04{C-01 落点待用户确认} -. 条件 .-> C00
  U04 -. 条件 .-> C01W[C-01W 契约接线实施]
  C00 --> C01W
  C00 --> C08W[C-08W 插件 manifest 单列]
  R00[R-00 外部接口取证] --> C08W
  C01W -. 可与 B/T-I21 并行开发 .-> T01[T-01 基于最新 main 开 T-I21 PR]
  C08W -. 可与 B/T-I21 并行开发 .-> T01
  C4M --> T01
  T01 --> T02[T-02 T-I21 独立验证]
  T01 --> T03[T-03 T-I21 治理复扫]
  T02 --> T04[T-04 门禁修复]
  T03 --> T04
  T04 -. 全量重跑 .-> T02
  T04 -. 全量重扫 .-> T03
  T02 --> T05[T-05 合并 T-I21]
  T03 --> T05
  C3M -. 可并行开发 .-> R03[R-03 ingest 处理器]
  U01{DEC-09 用户裁定} -. 条件 .-> R04[R-04 DEC-09 落地]
  C01W --> C1WV[C-1WV 独立验证 C-01W/C-08W]
  C08W --> C1WV
  C01W --> C1WG[C-1WG 治理复扫 C-01W/C-08W]
  C08W --> C1WG
  T05 --> C1WV
  T05 --> C1WG
  C1WV --> C1WM[C-1WM 顺序合并并核对 main]
  C1WG --> C1WM
  C1WM --> R01[R-01 本地 RPC+最小客户端]
  T05 --> R1V[R-1V 独立验证 R-01/03/04]
  R01 --> R1V
  R03 --> R1V
  R04 --> R1V
  R1V --> R1M[R-1M 顺序合并并核对 main]
  C1WM --> R02[R-02 TS Host Remote]
  R1M --> R02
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
| C-00 | C-3M；C-01 落点与 OBS-I21-01 相关时受 U-04 约束 | C-01W/C-08W 在裁定后启动；可与 B-06/C-4/T-01..T-05 并行 | 契约边界裁定（9 冲突 + 14 对齐逐项归口）；C-01 落点不自行选定 |
| C-01W | C-00；C-01 落点受 U-04（如相关）；P-01 | 与 C-08W、B/T-I21 并行开发；门禁/合并排 T-05 后 | Rust 接线：C-01～C-07、C-09、A-01～A-14（不含 C-08） |
| C-08W | C-00、R-00、U-03（外部落点需要时）、P-01 | 与 C-01W、B/T-I21 并行开发；门禁/合并排 T-05 后 | 插件 manifest 单列节点 |
| C-1WV / C-1WG | C-01W、C-08W、T-05 | 彼此并行 | 先同步最新 main；独立验证 / 治理复扫两个 PR |
| C-1WM | C-1WV、C-1WG、T-05 | — | 顺序合并 C-01W→C-08W 并逐步核对 main；是 R-01/R-02 的前置 |
| T-01 | C-4M、P-01 | C-00/C-01W/C-08W 开发（可与 B/T-I21 并行） | 新建分支/cherry-pick 仅 T-I21 增量，单独开 PR |
| T-02 / T-03 | T-01 | 彼此并行 | 独立验证 / 治理复扫 |
| T-04 | T-02、T-03 | — | 条件修复，重跑 T-02/T-03 |
| T-05 | T-02、T-03、T-04（如有）、C-4M | — | 合并 T-I21 并核对 main |
| R-01 | C-1WM（契约边界裁定 + 接线 + manifest 已按六条门禁合并）；P-01 | 与 R-03/R-04 并行开发；不得早于 C-1WM | 本地 RPC + 最小客户端；不再直接基于 C-3M 抢跑 |
| R-03 | C-3M；涉及 contentHash 部分依赖 U-01 | 可与 C-00/C-01W/C-08W 门禁/T-I21 并行开发；与 R-04 并行 | 不得默认 contentHash 方案；合并在 R-1M |
| R-04 | U-01；必要取证 R-00 | 与 R-03 相关部分协调 | 仅按用户裁定落地 |
| R-1V / R-1G | R-01、R-03、R-04（适用项）、T-05、C-1WM（R-01 前置已包含） | 彼此并行 | 验证前将分支同步最新 main，确保 head 一致；核对契约接线闭合 |
| R-1M | R-1V、R-1G、T-05、C-1WM | — | 按 R-01→R-03→R-04 顺序合并，每步核对 main |
| R-02 | R-1M、R-00、C-1WM；涉及 hash 部分依 U-01/R-04 | — | 依赖真实本地 RPC 与契约边界/线格式/翻译层结论 |
| R-2V / R-2G | R-02 | 彼此并行 | 独立验证/治理 |
| R-2M | R-2V、R-2G | — | 合并 R-02 并核对 main |
| R-05 | R-2M、R-00 | — | 只在 Host Remote 合并后 |
| R-06 | R-05（key 冻结） | 可在 R-05 后半段并行翻译，合并排 R-05 后 | 设置页 8 语言补齐 |
| R-07 | R-05、R-06、R-2M、Node ≥24.9 | 可按 spec 并行编写，最终验证依赖 R-05/R-06 | 6 spec / 118 用例 |
| R-3V / R-3G | R-05、R-06、R-07 | 彼此并行 | R-05/R-06/R-07 可按栈式分支/顺序合并；验证前同步 |
| R-3M | R-3V、R-3G | — | 顺序合并 R-05→R-06→R-07，每步核对 main |
| G-FINAL | C-4M、T-05、C-1WM、R-1M、R-2M、R-3M | — | 终局全量治理复扫与状态表 |

> 任务 `6b28ad20` 已另行派单落地 shared handoff INDEX + T-I19/T-I20/T-I21，不属本图执行节点；本图不安排任何 `docs/handoff` 入库，所有节点按 §1.5 与合并闸门第六条约束。

---

## 4. 节点卡（七项工件）

> 说明：`EXT-A`、`U-01`～`U-04` 为外部依赖/人工闸门，非本图执行派单节点，先列其输入输出约束；其余每个节点均给出七项工件。所有允许操作均受第 1 节规则约束：不改 main、不强推、不写密钥/个人数据/绝对共享路径、不改他人交付物（跨角色需协调入口转派原角色）、不把 `docs/handoff` 或内部治理材料写入公开仓库/PR。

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

- **U-04 C-01 UI 方法落点待用户确认（条件人工确认闸门）**
  - 目标：当 C-00 判定 C-01 的 30 个 UI 方法接入落点与 OBS-I21-01 方向相关时，由用户确认落点/边界；不自行选定 sidecar/RemoteBridge、本地 RPC 或 TS Host Remote 任一方向。
  - 输入：C-00 提出的落点选项、影响与依赖；契约核对 C-01；OBS-I21-01 定义；R-01/R-02 边界。
  - 依赖：无（条件触发；通常由 C-00 提请）。
  - 允许操作：仅用户确认；协调入口记录裁定编号/日期并落盘；执行角色不得代选或默认实现。
  - 验收条件：若与 OBS-I21-01 方向相关，明确“待用户确认”并取得书面确认后才解除；若不相关，C-00 记录判定依据；C-01W/R-01/R-02 按确认结果执行。
  - 唯一主交付物：U-04 用户确认记录（或 C-00 的不相关判定依据）。
  - 责任角色：用户（条件人工闸门，不计执行角色）。

### 4.2 前置与取证

#### P-01 前置事实与执行能力核验
- 目标：确认推送权限、Actions 当前可运行性、远端 main/PR 状态、PR #4 检查状态、本地工具链与 Node 版本，形成可用/不可用/未知结论。
- 输入：本图事实基线；仓库 `tansuo12/DSH-aixue-memory`；本地环境；GitHub 只读 API。
- 依赖：无。
- 允许操作：只读 API/命令、`git ls-remote`、无副作用的 `git push --dry-run`、`gh run view/list`、只读 branch protection 查询；不得 commit/push/建 PR/改文件。
- 验收条件：记录时间、命令、输出；逐项判定并给出证据：push 权限、分支保护/合并方式、Actions 最近 run（区分 main/PR/无关分支）、PR #4 steps=0 状态、本地 rust/cargo/deny/audit 与 Node/pnpm 版本；只读记录仓库是否已有 `docs/handoff` 或内部交接材料、共享盘 handoff INDEX 当前状态（确认任务 `6b28ad20` 另派、本图不接管）；任何阻塞映射到下游节点；不得把未知写成已具备。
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
- 目标：修复 A 审计中不特定归属 #1/#2/#3 分支的公开合规问题，并按 D-01/D-02 统一公开文档口径（public 有意为之、公开合规持续门禁；解除冻结与授权分支/PR/验证后合并），不篡改历史记录；**只改 README/SECURITY/发布文档等公开口径，不改交接/治理材料**。
- 输入：EXT-A 发现清单；D-01/D-02；main `cc33633`；P-01；现有旧口径位置（例：`docs/rust-rewrite/license-provenance.md`、`docs/deliveries/T-L04/release-checklist.md`、`docs/deliveries/T-L05/naming-consistency-report.md`、`docs/deliveries/T-G18R/T-G18R-fix-report.md`、`verification/T-VL01*.md` 等）；**不含 `docs/handoff` 或任何共享盘 handoff 内部治理材料**。
- 依赖：EXT-A 完成；P-01 确认推送凭据与 Actions 状态。
- 允许操作：从最新 main 新建功能分支（建议 `docs/public-compliance-baseline`）；仅修改 README/SECURITY/发布文档/许可/版权/CI 口径等公开非行为内容；提交、推远端、开 PR；**不得创建/修改/提交 `docs/handoff` 或任何内部交接/治理文档**；不得改 main、不强推、不改历史、不写密钥/个人数据/绝对共享路径；若 A 发现涉及 Rust/TS 行为缺陷，拆出 dsh-backend/dsh-frontend 节点，不在本节点改。
- 验收条件：A 的每条阻断/高优发现均有处置映射与证据；D-01/D-02 在唯一权威位置准确落地；当前状态不再出现“当前私有/公开时点待定”等与 D-01 冲突表述（历史留档保留并标【外部历史】）；不虚构历史；PR 中无 `docs/handoff`/handoff/内部治理材料；本地自检按 §1.3 执行并记录；`git diff --check` 为 0；PR 已开；**以本次推送新 run 实测 steps>0 且 success 为准**，若有新 run 但 steps=0 或未启动则标 `CI_NOT_RUN` 并补固定 1.100.1 本地等价（缺工具链则 BLOCKED），不得声称通过。
- 唯一主交付物：PR-B（分支头 SHA + PR URL + A 发现闭环表 + 本地自检日志）。
- 责任角色：dsh-fullstack

#### B-02 候选 PR 分支阻断项修复（条件节点）
- 目标：若 A 判定 #1/#2/#3 分支头存在阻断性合规/隐私/许可/口径问题，在对应原 PR 分支做最小修复并推送更新，保证合并门禁前清零。
- 输入：EXT-A 发现；PR #1 `f6aca68`、#2 `dae3649`、#3 `883ec02` 分支；B-01 口径决定。
- 依赖：EXT-A；P-01。
- 允许操作：仅在对应 PR 分支追加最小文档/口径/元数据修复并推送，不改 main、不强推；不得加入 `docs/handoff` 或内部治理材料；代码行为缺陷不在本节点修复，停止并回协调入口转原角色（dsh-backend/dsh-frontend）处理；执行前确认不违反“不得改他人交付物”，需协调入口转派/授权。
- 验收条件：A 对 #1/#2/#3 的阻断项逐条闭合或有明确转派记录；记录各分支新 head SHA；受影响分支本地全量测试/门禁与口径检查有原始输出；PR 仍可合并且无内部治理材料；以本次推送新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 本地等价，缺工具链 BLOCKED）；若无此类发现，出具 “N/A + EXT-A 证据引用”记录。
- 唯一主交付物：PR 分支闭环表 + 更新后的 PR 分支头 SHA（或 N/A 记录）。
- 责任角色：dsh-fullstack

#### B-03 B 门禁独立验证
- 目标：独立验证 B-01/B-02 各 PR 头，提供原始命令输出，不采信实现者自述。
- 输入：B-01/B-02 PR 头 SHA；固定工具链；EXT-A 清单；CI 状态。
- 依赖：B-01；B-02（如触发）。
- 允许操作：只读检出/临时工作树、运行全量测试与门禁、读取 CI 原始日志；不得修改分支/提交/推送。
- 验收条件：记录各 head SHA、工具链与每条命令退出码；按 §1.3 全量执行并附原始输出；提取 suites/passed/failed/ignored、警告数、SPDX 计数；B-01 仅文档时预期 8 成员/68 包/74 suites/519 passed/0 failed/1 ignored（实际偏差须解释）；**检查 PR 无 `docs/handoff`/handoff/内部治理材料，共享盘 handoff INDEX 仅只读核对且不被写入仓库**；CI 以本次推送新 run 实测 steps>0 且 success 为准，若 started 且 steps>0 附 run ID 与原始日志；steps=0 或未启动时明写 `CI_NOT_RUN` 并说明本地等价及工具链差异，本地缺 Rust/Node 条件则 BLOCKED；EXT-A 发现闭环逐条核对；无开放阻断。
- 唯一主交付物：`verification/B-01-independent-verification.md` + `evidence/` 原始日志。
- 责任角色：dsh-test-engineer

#### B-04 B 治理全量复扫
- 目标：对 B PR 头做治理全量复扫，以 K-xx 登记漂移/熵，确认 D-01/D-02 口径、事实与历史留档一致。
- 输入：B PR 头；EXT-A 清单；仓库文档/代码/依赖清单/历史记录。
- 依赖：B-01；B-02（如触发）。
- 允许操作：只读全量扫描、编号、出报告；不修复、不改文件；不得用“零命中”替代范围说明。
- 验收条件：全量重扫并列出检查范围；K-xx 含位置、证据、严重级别、是否阻塞；覆盖可见性/授权口径、唯一事实源、基线数字、历史【外部历史】标注、绝对路径/个人数据/密钥、许可证头与清单、依赖预算、死文档/冗余；**检查公开仓库/PR 无 `docs/handoff`、handoff/内部治理材料；只读核对共享盘 handoff INDEX 顶部工作流唯一入口 `af_09143eb669b53eb2f42fa4e920f528508eabeb8e`（版本 3）与已停用入口 `af_e647acd49094ed4b13a0a4b71aeb6fa779cc1e37`/`af_ad9657e165ff14d92a813b4d93f1daa76e6e0ec5`（待创建者归档、不得在其中起执行）及相关 T-I19/T-I20/T-I21 五段一页结构（缺失由任务 `6b28ad20` 负责，不在本节点修复，仅记录/阻塞门禁）**；每条发现闭合或有阻塞标记；结论明确能否进入合并闸门。
- 唯一主交付物：`governance/B-01/B-01-governance-rescan.md`（K-xx 状态表）。
- 责任角色：dsh-consistency-governor

#### B-05 B 门禁发现修复（条件节点）
- 目标：修复 B-03/B-04 发现的文档/口径/合规问题并更新 B PR。
- 输入：B-03 报告、B-04 报告、B PR 头。
- 依赖：B-03、B-04。
- 允许操作：在 B 对应分支追加提交并推送（不改 main、不强推）；仅限公开文档/口径/非行为配置；不得新增 `docs/handoff` 或内部治理材料；行为代码问题转 dsh-backend/dsh-frontend 节点；不得改他人交付物。
- 验收条件：每条 V/G 发现逐项闭合；记录新 head SHA；必须全量重跑 B-03 与 B-04（非仅变更点）并 PASS；PR 更新且无内部治理材料；以本次推送新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 本地等价，缺工具链 BLOCKED）；无新增漂移。
- 唯一主交付物：修复提交列表 + 闭合矩阵 + 重跑后的 B-03/B-04 报告。
- 责任角色：dsh-fullstack

#### B-06 B 分支同步 #3 后 main
- 目标：在 #1→#2→#3 合并后，将 B 分支同步到最新 main，解决文档冲突且不回退已合入口径，保持 B PR 可合并。
- 输入：B 分支/B PR；C-3M 后 main SHA；B-03/B-04/B-05 结果。
- 依赖：C-3M、B-03、B-04、B-05（如有）。
- 允许操作：在 B 分支合并最新 main（普通 merge commit，不强推）；解决冲突仅限 B 范围公开文档；推送更新原 PR；不得改 main/行为代码；不得引入 `docs/handoff` 或内部治理材料。
- 验收条件：`git merge-base --is-ancestor main B-HEAD` 为真；B PR 相对最新 main 的 diff 仅含 B 修复且无内部治理材料；冲突解决不丢 D-01/D-02 与历史标注；`git diff --check` 为 0；记录新 head SHA；PR 更新；以本次推送新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 本地等价，缺工具链 BLOCKED）。
- 唯一主交付物：同步后的 PR-B head SHA + 冲突解决记录。
- 责任角色：dsh-fullstack

### 4.4 C：按 #1→#2→#3 顺序合并并核对 main

> 合并节点统一硬条件为 §1.2 的**六条合并闸门**（每个合并节点验收条件逐条写全；含测试通过、无合规隐私许可问题与无内部治理材料入库）；已验证 head SHA 与 PR 当前 head 一致；PR mergeable。合并方式建议 merge commit（保留已验证提交 SHA；若仓库策略不同，执行前记录实际方式并以合并后 main 全量验证为准）。每步合并后按 §1.2/§1.3 核对 main，且以本次合并触发的新 run 实测 steps>0 为准。

#### C-1V PR #1 合并前独立验证
- 目标：独立验证 PR #1 head 在当前 main 上可合并、全量测试/门禁通过，且交付物无隐私/许可/合规开放项。
- 输入：PR #1 head（`f6aca68` 或 B-02 更新后 SHA）；main `cc33633`；EXT-A 闭环；CI 日志。
- 依赖：P-01、EXT-A、B-02（如触及 #1）。
- 允许操作：只读检出/临时合并树验证、运行 §1.3、读原始 CI 日志；不得改分支。
- 验收条件：记录 head SHA；在干净工作树验证 PR #1 head（必要时与当前 main 合并树）；全量测试/门禁原始输出，预期 docs-only 8/68/74/519/0/1（以实际为准，偏差说明）；确认 PR 无 `docs/handoff`/内部治理材料；以本次验证所对应 head 的新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）；EXT-A 对 #1 的无阻断闭环；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-1V-pr1.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-1G PR #1 治理复扫
- 目标：对 PR #1 head 做公开合规与治理全量复扫，确认无阻塞 K-xx。
- 输入：PR #1 head；EXT-A；D-01/D-02；main 事实。
- 依赖：EXT-A、B-02（如触及 #1）；可与 C-1V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；公开合规（隐私/许可/版权头/依赖/绝对路径/引用）零阻断；口径与历史标注一致；确认 PR 无 `docs/handoff`/内部治理材料，handoff INDEX 仅共享盘只读核对；列出 K-xx 与开放状态；给出允许/拒绝合并结论。
- 唯一主交付物：`governance/C-1G-pr1-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-1M 合并 PR #1 并核对 main
- 目标：在满足六条合并闸门后合并 PR #1，并核对合并后 main 的验证结果。
- 输入：PR #1 已验证 head；C-1V/C-1G 通过报告；main 当前 SHA；D-02 授权。
- 依赖：C-1V、C-1G、P-01。
- 允许操作：执行已授权合并并记录方式/merge commit；合并后只读核对 main、观察或触发现有 CI（push 事件）/本地等价；不改代码、不强推、不跳过门禁。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 PR #1 对应授权/任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head SHA 与已验证一致、mergeable；合并后记录 main 新 SHA；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**（否则标 `CI_NOT_RUN` 并附固定 1.100.1 本地等价全量输出，缺环境 BLOCKED）；核对 8/68/74/519/0/1、SPDX/门禁、`git diff --check`；若偏差立即停止后续合并并回退修复。
- 唯一主交付物：`merge/C-1-merge-record.md`（前后 SHA、run ID、main 验证原始证据）。
- 责任角色：dsh-fullstack

#### C-2V PR #2 合并前独立验证 + main#1 核对
- 目标：核对 PR #1 合并后的 main，并独立验证 PR #2 在当前 main 上可合并且全量测试/门禁通过。
- 输入：C-1M 后 main；PR #2 head（`dae3649` 或更新后）；EXT-A #2 闭环；CI 日志。
- 依赖：C-1M、EXT-A、B-02（如触及 #2）。
- 允许操作：只读验证、临时合并树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#1 实测状态与 PR #2 head SHA；在干净工作树验证 PR #2 head（与 main#1 合并树）；预期 8 成员/68 包/79 suites/559 passed/0 failed/1 ignored（以实际为准）；确认 PR 无 `docs/handoff`/内部治理材料；现有 PR 事件 run `50639895570` 仅在 head 未变且与 main#1 组合未引入差异时可作参照，且仍以组合 head 的新 run 实测 steps>0 且 success 为准，否则新跑/本地等价（缺工具链 BLOCKED）；EXT-A 对 #2 无阻断；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-2V-pr2.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-2G PR #2 治理复扫 + main#1 漂移检查
- 目标：对 main#1 与 PR #2 head 做全量治理复扫，确认合规/口径/文档无漂移。
- 输入：main#1；PR #2 head；EXT-A；B-04/B-02 记录。
- 依赖：C-1M、EXT-A、B-02（如触及 #2）；可与 C-2V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：覆盖 main#1 与 PR #2 新增/修改文件；无公开合规阻断；无计数/口径漂移；无 `docs/handoff`/内部治理材料入库，handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/C-2G-pr2-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-2M 合并 PR #2 并核对 main
- 目标：在满足六条合并闸门后合并 PR #2，并核对合并后 main。
- 输入：PR #2 已验证 head；C-2V/C-2G 通过；main#1 已验证。
- 依赖：C-2V、C-2G。
- 允许操作：执行已授权合并；合并后只读核对 main、读取 push CI/本地等价；不改代码、不强推。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 PR #2 对应授权/任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head SHA 与已验证一致、mergeable；合并后记录 main SHA；main 全量结果预期 8/68/79 suites/559 passed/0 failed/1 ignored、SPDX 计数与门禁以原始输出为准；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺环境 BLOCKED）；`git diff --check` 零问题；偏差即停并回退修复。
- 唯一主交付物：`merge/C-2-merge-record.md`。
- 责任角色：dsh-fullstack

#### C-3V PR #3 合并前独立验证 + main#2 核对
- 目标：核对 PR #2 合并后的 main，并在 **main#2 + PR #3 组合树**上独立验证全量测试/门禁；不得只用 PR #3 旧的 568 run。
- 输入：C-2M 后 main；PR #3 head（`883ec02` 或更新后）；EXT-A #3 闭环；T-I20 报告。
- 依赖：C-2M、EXT-A、B-02（如触及 #3）。
- 允许操作：只读验证、干净工作树合并/临时工作树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#2 与 PR #3 head SHA；验证组合树（若分支需同步/解决冲突，先由对应执行角色同步并推送，再以新 head 重验）；预期 9 成员/69 包/16 条内部边、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning（全部以原始输出为准）；确认 PR 无 `docs/handoff`/内部治理材料；明确旧 PR run `50641611448`（79/568）不单独作为组合树证明，组合树以新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）；EXT-A 对 #3 无阻断；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-3V-pr3.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-3G PR #3 治理复扫 + main#2 漂移检查
- 目标：对 main#2 与 PR #3 head/组合树做全量治理复扫，核对契约、计数、公开合规与历史标注。
- 输入：main#2；PR #3 head；T-C02；T-I20 报告；EXT-A。
- 依赖：C-2M、EXT-A、B-02（如触及 #3）；可与 C-3V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：覆盖 main#2 与 PR #3 新增/修改文件；九成员/69 包/16 边口径一致；公开合规无阻断；无 `docs/handoff`/内部治理材料入库，handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论；未关闭项明确阻塞。
- 唯一主交付物：`governance/C-3G-pr3-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-3M 合并 PR #3 并核对 main
- 目标：在满足六条合并闸门后合并 PR #3，并核对合并后 main（三 PR 合并完成态）。
- 输入：PR #3 已验证组合 head；C-3V/C-3G 通过；main#2。
- 依赖：C-3V、C-3G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 push CI/本地等价；不改代码、不强推。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 PR #3 对应授权/任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head SHA 与已验证一致、mergeable；合并后记录 main SHA；main 实测预期 9 成员/69 包/16 边、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价（缺环境 BLOCKED）；全量门禁与 `git diff --check` 通过；任何回退/计数偏差立即停止。
- 唯一主交付物：`merge/C-3-merge-record.md`。
- 责任角色：dsh-fullstack

#### C-4V main#3 验收 + B PR 合并前独立验证
- 目标：独立核对 #1→#2→#3 合并后的 main，并验证同步到最新 main 的 B PR head 全量测试/门禁与 A 发现闭环。
- 输入：C-3M 后 main；B-06 后 PR-B head；B-03/B-04/B-05 报告；EXT-A 清单。
- 依赖：C-3M、B-06。
- 允许操作：只读验证、临时工作树、运行 §1.3、读原始日志；不改分支。
- 验收条件：记录 main#3 与 PR-B head SHA；分别验证 main#3（预期 9/69/16、84/608/0/1、213/213、0 warning）与 PR-B 合并树（docs-only 时计数不变，否则按实际并解释）；确认 PR-B 无 `docs/handoff`/内部治理材料；EXT-A 发现逐条核对；无隐私/许可/合规开放项；以对应 head 的新 run 实测 steps>0 且 success 为准，否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价（缺工具链/Node 条件 BLOCKED）。
- 唯一主交付物：`verification/C-4V-main-and-bpr.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### C-4G main#3 + B PR 治理复扫
- 目标：对 main#3 与 B PR head 做全量治理复扫，确认公开合规、口径与事实一致、无阻塞 K-xx。
- 输入：main#3；B-06 后 PR-B head；EXT-A；D-01/D-02；B-04/B-05。
- 依赖：C-3M、B-06；可与 C-4V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫 main#3 与 B diff；可见性/授权口径、唯一事实源、基线数字、历史标注、隐私/许可/路径扫描均通过；无 `docs/handoff`/内部治理材料入库，handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/C-4G-main-and-bpr-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-4M 合并 B PR 并核对 main
- 目标：在满足六条合并闸门后合并 B PR，并核对合并后的最新 main。
- 输入：PR-B 已验证 head；C-4V/C-4G 通过；main#3。
- 依赖：C-4V、C-4G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 PR-B 对应授权/任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head SHA 与已验证一致、mergeable；合并后记录 main SHA；若 B 仅文档，核对仍为 9/69/16、84/608/0/1、213/213（如改配置/脚本则按实际并说明）；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺环境 BLOCKED）；全量门禁与 `git diff --check` 通过；D-01/D-02 当前口径在 main 生效；偏差即停。
- 唯一主交付物：`merge/C-4-merge-record.md`。
- 责任角色：dsh-fullstack

### 4.5 T-I21：基于最新 main 单独开 PR 再验证

#### T-01 T-I21 基于最新 main 重构分支并开 PR
- 目标：把 T-I21 增量从旧分支 `1f9fbcd` 提取到最新 main 的新分支，去除与已合并 #2/#3 重复的提交/合并谱系，单独开 PR。
- 输入：旧分支 `trae/agent-i21-dual-form` @ `1f9fbcd`（含 `f9480e4`、`fcca3ea`、`1f9fbcd` 三个 T-I21 文档提交）；C-4M 后 main；T-I21 报告；D-02；契约核对输入 C-01～C-09/A-01～A-14（仅用于如实披露未跨线接线，不越界实现）。
- 依赖：C-4M、P-01。
- 允许操作：从最新 main 新建分支（如 `docs/t-i21-integration-on-main`），仅 cherry-pick/重建 T-I21 文档增量并解决冲突、更新事实到最新 main；推新分支、开新 PR；**不得把任何 `docs/handoff` 或内部治理材料写入分支/PR**；不得向 main 提交、不得强推旧分支、不得改 #2/#3 既有代码或他人报告历史数字。
- 验收条件：新分支包含最新 main（`git merge-base --is-ancestor`）；相对 main 的 diff 仅 T-I21 文档/报告增量，不含重复的 #2/#3 代码提交、不含内部治理材料；旧分支未被强推/破坏；PR 已开；报告如实保留 OBS-I21-01/02、DEC-09 未决与未经用户实测声明，**不得把 T-I21 写成已完成跨线接线**（须写明 T-I19+T-I20 文件树并集但无跨线接线，C-01～C-09/A-01～A-14 待 C-00/C-01W/C-08W 处理）；本地自检记录但不得称独立验证；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺 Rust/Node 条件 BLOCKED）；`git diff --check` 0。
- 唯一主交付物：PR-T21（新分支头 SHA + PR URL + 增量提交映射）。
- 责任角色：dsh-backend

#### T-02 T-I21 PR 独立验证
- 目标：独立验证 T-I21 PR head 的全量测试/门禁与报告事实，不采信自检 84/608。
- 输入：T-01 PR head；最新 main；T-I21 报告；固定工具链。
- 依赖：T-01。
- 允许操作：只读检出/干净克隆、运行 §1.3、读 CI 原始日志；不得修改分支。
- 验收条件：记录 head SHA/工具链；全量原始输出预期 9/69/16、84 suites/608 passed/0 failed/1 ignored、SPDX 213/213、0 warning（偏差即报）；核查报告中的路径占位、提交计数、历史标注、OBS/DEC 未决，确认未把 T-I21 写成已跨线接线；确认 PR 无 `docs/handoff`/内部治理材料；CI 以本次推送新 run 实测 steps>0 且 success 为准，否则 `CI_NOT_RUN` + 本地等价并注明差异（缺工具链/Node 条件 BLOCKED）；无自述替代证据。
- 唯一主交付物：`verification/T-02-ti21-verification.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### T-03 T-I21 治理全量复扫
- 目标：对 T-I21 PR head 做全量治理复扫，登记漂移并核对报告与仓库事实。
- 输入：T-01 PR head；main 事实；T-C02/T-I21 报告；EXT-A。
- 依赖：T-01；可与 T-02 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；谱系无重复提交、口径与实际一致（含未跨线接线事实）、无死链/绝对路径/隐私/许可问题；无 `docs/handoff`/内部治理材料入库；只读核对共享盘 handoff INDEX 入口/停用声明与五段一页结构（缺失归任务 `6b28ad20`，仅记录）；K-xx 清单与允许/拒绝结论；未决 OBS/DEC 不得被写成已解决。
- 唯一主交付物：`governance/T-03-ti21-governance-rescan.md`。
- 责任角色：dsh-consistency-governor

#### T-04 T-I21 门禁发现修复（条件节点）
- 目标：修复 T-02/T-03 发现并更新 T-I21 PR，修复后全量重跑/重扫。
- 输入：T-02/T-03 报告；T-I21 PR head。
- 依赖：T-02、T-03。
- 允许操作：在 T-I21 分支追加公开文档/口径修复并推送（不改 main、不强推）；不得加入 `docs/handoff` 或内部治理材料；若发现代码缺陷，拆出 dsh-backend 修复并重验；不修改他人历史报告。
- 验收条件：每条发现闭合；记录新 head SHA；T-02 与 T-03 全量重跑 PASS；PR 更新且无内部治理材料；以本次推送新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 本地等价，缺工具链/Node 条件 BLOCKED）。
- 唯一主交付物：修复提交 + 闭合矩阵 + 重跑后的 T-02/T-03 报告。
- 责任角色：dsh-backend

#### T-05 合并 T-I21 PR 并核对 main
- 目标：在六条合并闸门满足后合并 T-I21 PR，并核对合并后的 main。
- 输入：T-I21 已验证 head；T-02/T-03（及 T-04 重跑）通过；main#B。
- 依赖：T-02、T-03、T-04（如有）、C-4M。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推；不得把内部治理材料带入 main/PR。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 T-I21 对应授权/任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head SHA 与已验证一致、mergeable；合并后记录 main SHA；全量预期 9/69/16、84/608/0/1、213/213、0 warning（以实际原始输出为准）；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺环境 BLOCKED）；`git diff --check` 通过；偏差即停。
- 唯一主交付物：`merge/T-05-ti21-merge-record.md`。
- 责任角色：dsh-fullstack

### 4.6 契约边界/接线、T-I20 剩余、OBS-I21-01/02 与 DEC-09

> 执行顺序：U-01 先由用户裁定；**C-00 契约边界裁定（C-3M 后可启动）→ C-01W 接线 / C-08W 插件 manifest（可并行、与 B/T-I21 开发并行）→ C-1WV/C-1WG/C-1WM（门禁与合并排在 T-05 后）→ R-01/R-02 等接线开发**。R-03 可在 C-3M 后与 C-00/C-01W 并行开发；R-04 依 U-01；R-01 必须晚于 C-1WM；R-02 依赖 R-1M、C-1WM、R-00；R-05→(R-06/R-07) 依赖 R-2M。各分支合并前同步最新 main；新 head 需重验。**任何节点不得把 `docs/handoff` 或内部治理材料写入公开仓库/PR**。

#### C-00 契约边界裁定（C-01～C-09、A-01～A-14）
- 目标：对 T-I19/T-I20 并集但无跨线接线的现状逐项裁定 9 项冲突 `C-01`～`C-09` 与 14 项对齐 `A-01`～`A-14` 的边界、归口、实施顺序与验收；为 C-01W/C-08W 提供可执行输入。不写实现、不替用户选 C-01 落点。
- 输入：协调入口提供的契约核对清单（C-01～C-09、A-01～A-14 原文）；T-I19/T-I20/T-I21 最终文件树与报告；T-C02；OBS-I21-01 定义；R-00（如涉及外部 UI 契约）。
- 依赖：C-3M（T-I19+T-I20 已在 main）；若 C-01 落点与 OBS-I21-01 方向相关，受 U-04 约束。可与 B-06/C-4/T-01..T-05 并行。
- 允许操作：只读分析、契约边界裁定、映射表编制；不得写生产代码、不得改仓库/main、不得创建 PR；**不得替用户决定 C-01 落点**；裁定记录作为团队内部治理材料只放共享盘 `<root>/<team_agent_id>/handoff/`，不写入公开仓库/PR。
- 验收条件：C-01～C-09 每条均有“归口节点（C-01W/C-08W）、边界、动作、验收、依赖”；A-01～A-14 逐条映射且不得漏项；C-08 明确单列 C-08W；C-01 落点若与 OBS-I21-01 方向相关，明确写“待用户确认（U-04）”、记录选项与影响而不选定；C-02 线格式翻译层边界、C-03 单一配置源/错误口径、C-06 UiHost 生产装配边界清晰可执行；裁定记录仅在共享盘 handoff，不入库；下游 C-01W/C-08W/R-01/R-02 可据此执行。
- 唯一主交付物：契约边界裁定记录（`<root>/<team_agent_id>/handoff/` 内部治理材料，不入公开仓库/PR；含 C/A 逐项归口矩阵）。
- 责任角色：dsh-fullstack

#### C-01W 契约接线实施（C-01～C-07、C-09、A-01～A-14；不含 C-08）
- 目标：按 C-00 裁定与 U-04（如适用）落实 T-I19/T-I20 的跨线接线与契约统一：C-01 UI 方法接入（按确认落点）、C-02 RPC 线格式兼容/翻译层、C-03 4 键配置单一实现（类型与错误口径统一）、C-04 协议身份、C-05 错误码映射、C-06 UiHost 生产装配、C-07 方法命名/参数、C-09 双份信封类型去重，以及 A-01～A-14 逐项对齐；**排在 R-01/R-02 等接线开发之前**。
- 输入：C-00 裁定与 C/A 归口矩阵；T-I19/T-I20 现有代码与测试；T-I21 报告；T-C02；U-04 确认（C-01 落点相关时）；P-01。
- 依赖：C-00；C-01 落点与 OBS-I21-01 相关时依赖 U-04；P-01。可与 C-08W、B-06/C-4、T-01..T-05 并行开发，但 C-1WV/C-1WG/C-1WM 排在 T-05 后并基于最新 main。
- 允许操作：从最新 main 建分支（可基于 C-3M 后 main，门禁前同步最新 main），实施 Rust 侧接线/去重/翻译层/配置统一/生产装配及测试、公开契约文档；提交、推远端、开 PR；不得改 main、不得强推、不得新增运行时依赖/unsafe、不得默认或自行选定 C-01 落点、不得吞并 C-08、不得把 handoff/内部治理材料写入仓库/PR。
- 验收条件：C-01～C-07、C-09 与 A-01～A-14 每项有“代码/测试/文档”闭合证据或明确 BLOCKED（C-01 落点未确认则不得标闭合）；C-01 按 U-04 确认落点将 30 个 UI 方法接入并验证白名单/方法数（确认前不默认改 18 方法白名单）；C-02 两套线格式有明确兼容或翻译层与双向/拒绝测试；C-03 单一配置源、类型一致、错误口径一致并有回归测试；C-04/C-05/C-07/C-09 有对应契约测试；C-06 UiHost 生产装配可运行、不再只靠夹具驱动并覆盖原夹具路径；全量 §1.3 原始输出；无隐私/许可/内部治理材料入库；PR 已开；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）。
- 唯一主交付物：PR-C01W + C-01～C-07/C-09 与 A-01～A-14 闭合矩阵（不含 C-08）。
- 责任角色：dsh-backend

#### C-08W 插件 manifest 单列
- 目标：按 C-00 裁定补齐/修正缺失的插件 manifest（C-08），作为独立 PR 落地，不混入 C-01W 接线提交。
- 输入：C-00 对 C-08 的边界裁定；R-00 外部接口/环境取证；U-03（落点依赖外部时）；T-I19/T-I20/T-I21 插件与 UI 入口事实。
- 依赖：C-00、R-00；外部落点需要时 U-03；P-01。可与 C-01W 并行开发，C-1WV/C-1WG/C-1WM 排在 T-05 后。
- 允许操作：按裁定落点新增/修改插件 manifest 与必要测试/公开文档；从最新 main 建分支、提交、推远端、开 PR；不得改 main/强推、不得写入 handoff/内部治理材料、不得越界改与 manifest 无关的业务代码。
- 验收条件：manifest 缺失项 C-08 闭合，字段/入口/权限/版本/宿主声明与 C-00 裁定及 T-I19/T-I20 契约一致；独立 PR 可单独验证与回滚；相关校验/测试原始输出；无隐私/许可/内部治理材料入库；以本次推送新 run 实测 steps>0 且 success 为准（否则 `CI_NOT_RUN` + 本地等价，缺工具链/Node 条件 BLOCKED）。
- 唯一主交付物：PR-C08W + C-08 manifest 对照与验证记录。
- 责任角色：dsh-fullstack

#### C-1WV C-01W/C-08W 独立验证
- 目标：独立验证 C-01W 与 C-08W 两个 PR 头（同步最新 main 后），以原始输出确认 C/A 冲突接线、配置/信封去重、生产装配与 manifest 闭合。
- 输入：C-01W、C-08W PR head；T-05 后 main；C-00 裁定与 C/A 矩阵；U-04 状态；R-00 报告。
- 依赖：C-01W、C-08W、T-05。
- 允许操作：只读检出/临时合并树、运行 §1.3 与跨线集成/契约测试、读 CI 原始日志；不得修改分支；只读核对共享盘 handoff INDEX，不写入仓库。
- 验收条件：逐 PR 记录 head SHA、工具链与原始全量输出/退出码；C-01 按 U-04 确认落点或明确挂起（不得默认）；C-02/C-03/C-04/C-05/C-06/C-07/C-09 与 A-01～A-14 逐项核对；C-06 生产装配验证非仅夹具；C-08 manifest 独立验证；确认两个 PR 无 `docs/handoff`/内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价（缺工具链/Node 条件 BLOCKED）；无实现者自述；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/C-1WV-contract-wiring.md` + 原始日志（逐 PR 分列）。
- 责任角色：dsh-test-engineer

#### C-1WG C-01W/C-08W 治理复扫
- 目标：对 C-01W/C-08W PR 头做全量治理复扫，核对 C/A 闭合、契约文档一致、无内部治理材料入库，并检查 T-I21 文档不因新接线产生漂移。
- 输入：C-01W、C-08W PR head；T-05 后 main；C-00 裁定；T-C02/T-I21 报告；EXT-A。
- 依赖：C-01W、C-08W、T-05；可与 C-1WV 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫两个 PR；C-01～C-09/A-01～A-14 归口与闭合可追溯（未闭合项明确阻塞）；C-02/C-03/C-09 无重复实现/双份类型残留；C-06 生产装配文档与事实一致；T-I21/OBS/DEC 文档口径无漂移；无 `docs/handoff`/内部治理材料入库；handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/C-1WG-contract-wiring-rescan.md`。
- 责任角色：dsh-consistency-governor

#### C-1WM 顺序合并 C-01W/C-08W 并核对 main
- 目标：在 C-01W 与 C-08W 各自满足六条合并闸门后顺序合并，并核对 main 无回归；作为 R-01/R-02 接线开发的前置。
- 输入：C-1WV/C-1WG 通过报告；C-01W/C-08W 已验证 head；最新 main。
- 依赖：C-1WV、C-1WG、T-05。
- 允许操作：执行已授权合并；合并前按需同步最新 main 并确保 head 与验证一致；合并顺序 C-01W→C-08W；合并后只读核对 main、读本次合并触发的新 CI/本地等价；不改代码、不强推。
- 验收条件：逐 PR 在合并前核对六条合并闸门：①意图一致（引 D-01/D-02、C-00 裁定与对应任务编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head 一致、mergeable；每次合并后记录 main SHA、原始全量测试/门禁、0 failed、无回归、**以本次合并触发的新 push run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺环境 BLOCKED）；偏差即停并回退修复。
- 唯一主交付物：`merge/C-1WM-contract-wiring-merge-records.md`（含每个 PR 六条闸门核对与 main 验证）。
- 责任角色：dsh-fullstack

#### R-01 本地 RPC 传输层 + 最小客户端（OBS-I21-01a / T-I20 本地 RPC 最小客户端）
- 目标：把 `dao-ui-host` 的 30 个 UI 方法与版本/能力协商经本地 RPC 跨进程暴露，并提供独立形态最小客户端，补齐 OBS-I21-01 的 Rust 侧缺口。
- 输入：T-C02 契约；C-00 裁定与 C-01W/C-08W 合并态；`dao-ui-host`（#3 已合入 main）；`dao-ipc-protocol`；T-I21 报告 OBS-I21-01；R-00 证据；U-04（如 C-01 落点相关）。
- 依赖：C-1WM（契约边界裁定 + 接线 + manifest 已按六条闸门合并）；P-01。不得早于 C-1WM 启动/合并。
- 允许操作：从最新 main 建分支，实现 Rust 本地 RPC 服务端/最小客户端、30 方法映射、版本协商、信封兼容、权限/能力拒绝、单写者/锁交接、有界帧/队列、测试与公开文档；提交、推远端、开 PR；不得新增运行时依赖或 unsafe、不得改 main、不得强推、不得改他人交付物、不得写入 handoff/内部治理材料；不得自行改变 C-01 已确认落点。
- 验收条件：独立进程客户端可协商版本并调用全部 30 个 UI 方法，保持 `{ok,value}`/`{ok:false,code}` 兼容与双层错误语义；遵循 C-00/C-01W/C-08W 的契约边界、线格式/翻译层、配置与错误映射，不另起第三套格式；版本不兼容拒绝、鉴权/能力不足在写入前拒绝、单写者/关闭/边界有测试；30 方法契约矩阵与 `dao-ui-host` 一致；无安全/隐私路径泄漏；PR 无 `docs/handoff`/内部治理材料；按 §1.3 自检并附原始输出；PR 已开；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）；不宣称用户可用。
- 唯一主交付物：PR-R01 + 实现报告与 30 方法契约矩阵。
- 责任角色：dsh-backend

#### R-03 OBS-I21-02 ingest 处理器
- 目标：让 standalone/sidecar 写入产生的 pending ingest 行有确定处理器提升为候选根，使写入→候选→UI 确认/驳回可闭环。
- 输入：T-I21 报告 OBS-I21-02；写入路径/账本/outbox 现有实现；T-C01/T-C02 写入契约；U-01 裁定（涉及 contentHash 部分）。
- 依赖：C-3M；涉及 contentHash 的部分依赖 U-01；可与 C-00/C-01W/C-08W 开发并行，合并在 R-1M。
- 允许操作：后端代码/测试/公开文档分支；实现/接线 ingest 处理器与必要契约文档；提交、推远端、开 PR；不得默认 DEC-09 任一方案、不得改 UI、不得新增运行时依赖/unsafe、不得改 main/强推、不得写入 handoff/内部治理材料。
- 验收条件：现有写入路径产生的 pending ingest 行可幂等、按 scope 隔离、可恢复地提升为候选根；候选可经 UiHost 列表读取并确认/驳回；冲突/失败/重启/重复投递有测试；未裁定 contentHash 相关验收明确标 BLOCKED 而非默认；全量 §1.3 原始输出；PR 无内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）；PR 已开。
- 唯一主交付物：PR-R03 + OBS-I21-02 闭合证据（测试与状态）。
- 责任角色：dsh-backend

#### R-04 DEC-09 裁定落地（条件节点）
- 目标：严格按 U-01 用户裁定落地 `contentHash` 规范化/兼容策略（代码、契约、测试或文档），不自行选型。
- 输入：U-01 裁定记录；T-C02 写入语义；R-00 取证；相关实现/测试。
- 依赖：U-01；必要时 R-00。
- 允许操作：在独立分支按裁定实现或仅更新公开契约/测试/文档；提交、推远端、开 PR；不得超出裁定范围、不得默认另一方案、不得改 main/强推、不得写入 handoff/内部治理材料。
- 验收条件：引用裁定编号；实现/文档/测试与裁定逐条对应；若要求跨语言对齐，提供可复现 golden 向量与对照原始输出；若不要求，则更新契约并纠正任何“已对齐”暗示；全量 §1.3 原始输出；PR 无内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 固定 1.100.1 本地等价，缺工具链 BLOCKED）；PR 已开。
- 唯一主交付物：PR-R04 + 裁定落地映射与证据。
- 责任角色：dsh-backend

#### R-1V R-01/R-03/R-04 独立验证
- 目标：独立验证第一组残余 PR 头（同步最新 main 后），提供原始命令输出，重点验证跨进程 RPC 与写入闭环。
- 输入：R-01、R-03、R-04（适用项）PR head；T-05 后 main；U-01 状态；R-00 报告。
- 依赖：R-01、R-03、R-04（适用项）、T-05。
- 允许操作：只读检出/临时合并树、运行 §1.3 与额外跨进程集成测试、读 CI 原始日志；不得修改分支。
- 验收条件：逐个 PR 记录 head SHA、原始全量输出与退出码；R-01 真实跨进程调用 30 方法/版本与拒绝路径，并核对遵循 C-00/C-01W/C-08W 契约边界（C-01 落点按 U-04 或明确挂起）；R-03 端到端写入→pending→候选→UiHost 列表/确认/拒绝；R-04 按裁定 golden/文档验证；确认 PR 无 `docs/handoff`/内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺工具链/Node 条件 BLOCKED）；无实现者自述；无隐私/许可/合规开放项。
- 唯一主交付物：`verification/R-1V-backend-increment.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-1G R-01/R-03/R-04 治理复扫
- 目标：对第一组残余 PR 头做全量治理复扫，登记 K-xx 并核对 OBS/DEC 状态。
- 输入：R-01、R-03、R-04 PR head；T-05 后 main；T-C02；U-01。
- 依赖：R-01、R-03、R-04（适用项）、T-05；可与 R-1V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；协议/方法/契约一致（含 C-00/C-01W/C-08W 边界、C-02/C-03/C-09 无重复残留）、无死代码与重复定义、无隐私/许可/路径问题；无 `docs/handoff`/内部治理材料入库；handoff INDEX 只读核对；OBS-I21-01/02 状态按证据更新（OBS-I21-01 未含 R-02 不得标全闭）；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/R-1G-backend-increment-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-1M 顺序合并 R-01/R-03/R-04 并核对 main
- 目标：在各自满足六条合并闸门后顺序合并，并逐步核对 main 无回归。
- 输入：R-1V/R-1G 通过报告；各 PR 已验证 head；最新 main。
- 依赖：R-1V、R-1G、T-05、C-1WM。
- 允许操作：执行已授权合并；合并前按需将分支同步最新 main 并确保 head 与验证一致；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：逐个 PR 在合并前核对六条合并闸门：①意图一致（引 D-01/D-02 与对应任务/裁定编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head 一致、mergeable；合并顺序 R-01→R-03→R-04（R-04 未裁定则暂缓）；每次合并后记录 main SHA、原始全量测试/门禁输出、计数与 PR 验证一致且 0 failed、无回归；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺环境 BLOCKED）；偏差即停。
- 唯一主交付物：`merge/R-1M-merge-records.md`（逐步记录）。
- 责任角色：dsh-fullstack

#### R-02 TS Host Remote（OBS-I21-01b / T-I20 剩余）
- 目标：在 TS 侧实现 Host Remote 适配层，连接真实本地 RPC，覆盖 30 方法、47 类型、版本协商与双层信封兼容。
- 输入：R-01 合入后的本地 RPC 协议与客户端；C-00/C-01W/C-08W 契约边界与线格式/翻译层/错误映射；T-C02；R-00 取证；T-I20 报告；D-02。
- 依赖：R-1M、C-1WM、R-00；涉及 contentHash 的接口依 U-01/R-04。
- 允许操作：按 U-03 确认的落点新增/修改 TS Host Remote 与测试/公开文档；提交、推远端、开 PR；不得新增运行时 npm 依赖、不得把业务规则写入 UI/适配层、不得改 main/强推、不得写入 handoff/内部治理材料。
- 验收条件：连接真实本地 RPC 进程（非仅 mock）完成版本/能力协商与 30 方法调用，类型/信封/错误映射与 T-C02 及 C-00/C-01W/C-08W 结论一致，不另起不兼容线格式；版本不兼容/拒绝码/关闭有测试；`panel.host` 主机方法契约在 TS 侧可测；Node ≥24.9 下 typecheck/lint/build/test 原始输出；PR 无内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺 Node<24.9/工具链 BLOCKED）；CI/本地如实标注；PR 已开。
- 唯一主交付物：PR-R02 + 30 方法/47 类型契约对照表。
- 责任角色：dsh-fullstack

#### R-2V R-02 独立验证
- 目标：独立验证 TS Host Remote PR 与真实本地 RPC 的跨进程契约一致性。
- 输入：R-02 PR head；R-01 合并态 main；T-C02；Node ≥24.9 环境。
- 依赖：R-02。
- 允许操作：只读检出、启动真实本地 RPC 进程、运行测试/类型检查/lint、读原始日志；不得改分支。
- 验收条件：记录 head/Node/pnpm 版本；真实跨进程 30 方法、版本协商、信封与拒绝码原始输出；TS/Rust 契约对照无缺漏且与 C-00/C-01W/C-08W 边界一致；确认 PR 无 `docs/handoff`/内部治理材料；全量 §1.3 及 TS 门禁通过；**以本次推送新 run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺 Node<24.9/工具链 BLOCKED）；无自述替代证据；CI/本地状态如实标注。
- 唯一主交付物：`verification/R-2V-ts-host-remote.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-2G R-02 治理复扫
- 目标：对 R-02 PR head 做全量治理复扫，核对契约、依赖与文档一致性。
- 输入：R-02 PR head；T-C02；T-I20/T-I21 报告；EXT-A。
- 依赖：R-02；可与 R-2V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；30 方法/47 类型/信封/错误无漂移且与 C-00/C-01W/C-08W 边界一致；无新增运行时依赖/死码/硬编码业务规则；无 `docs/handoff`/内部治理材料入库；无隐私/许可/路径问题；handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论；OBS-I21-01 可在 R-01+R-02 均合并后闭合的说明准确。
- 唯一主交付物：`governance/R-2G-ts-host-remote-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-2M 合并 R-02 并核对 main
- 目标：在六条合并闸门满足后合并 R-02，并核对 main。
- 输入：R-2V/R-2G 通过；R-02 已验证 head。
- 依赖：R-2V、R-2G。
- 允许操作：执行已授权合并；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与 R-02 对应任务/裁定编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head 一致、mergeable；记录 main 新 SHA；全量测试/门禁与 R-2V 预期一致、0 failed、无回归；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺环境 BLOCKED）；偏差即停。
- 唯一主交付物：`merge/R-2M-merge-record.md`。
- 责任角色：dsh-fullstack

#### R-05 React UI（T-I20 剩余）
- 目标：实现 React UI 的面板、五标签管理弹窗与设置页，完整覆盖加载/空/错误/禁用/分页状态与用户交互。
- 输入：T-C02/T-C01 UI 契约；R-02 合并态 Host Remote；R-00 取证；U-01 对 create/update 的约定（如涉及）。
- 依赖：R-2M、R-00。
- 允许操作：按 U-03 落点新增/修改 React UI 组件与测试/文档；提交、推远端、开 PR；只经 Host Remote 调用；不复制业务规则、不新增运行时 npm 依赖、不改 main/强推。
- 验收条件：五标签管理弹窗、搜索过滤、分页/加载/空态、批量确认/驳回与二次确认、单条确认/驳回、错误展示；`MEMORY_DISABLED` 降级、Tier A 重载与 P2 变更刷新；设置四项预设、P2 设置组、保存后运行时身份/生效状态与错误本地化；所有状态可预测、无未处理错误；Node ≥24.9 下 typecheck/lint/build/test 原始输出；PR 无 `docs/handoff`/内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺 Node<24.9/工具链 BLOCKED）；PR 已开；不宣称可用。
- 唯一主交付物：PR-R05 + UI 状态/契约映射报告。
- 责任角色：dsh-frontend

#### R-06 locale 8 语言补齐（T-I20 剩余）
- 目标：按 UI/管理/设置最终 key 补齐 8 语言（zh/en/ja/es/fr/de/ru/pt），关闭设置页 2/8 语言缺口，统一错误本地化。
- 输入：T-C02 locale 基线（panel/manager 162 key/8 语言；设置页 156 key/基线 2/8）；R-05 key 冻结；R-02 拒绝码。
- 依赖：R-05（key 冻结）；可在 R-05 后半段并行翻译，合并排在 R-05 后。
- 允许操作：仅改 locale 文案/测试/文档；提交、推远端、开 PR；不改行为/业务规则、不改 main/强推。
- 验收条件：面板/管理 162 key 与设置页 156 key 在 8 语言下无缺失/多余/占位符；无用户可见硬编码文本；Remote/UI 错误码均有本地化；回退语言确定；测试原始输出；PR 无 `docs/handoff`/内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺 Node<24.9/工具链 BLOCKED）；PR 已开。
- 唯一主交付物：PR-R06 + 8 语言 key 覆盖矩阵。
- 责任角色：dsh-frontend

#### R-07 6 spec / 118 用例（T-I20 剩余）
- 目标：落地并跑通 6 个客户端 spec（manager.client、manager.store、panel.client、panel.host、panel.mount、settings.client）对应 118 用例，固化回归。
- 输入：T-C02 §13 与 `contract-baseline.md` 六 spec 清单；R-02/R-05/R-06；R-00 取证；Node ≥24.9 环境。
- 依赖：R-2M、R-05、R-06（可按 spec 提前编写，最终验证依赖全部完成）。
- 允许操作：新增/移植 6 个 spec 与必要测试配置；必要时修复测试暴露的缺陷（生产修复需单独标注并走对应角色复核）；提交、推远端、开 PR；不得放宽断言/跳过用例、不得无理由新增运行时依赖、不改 main/强推。
- 验收条件：6 个 spec 文件齐全并映射到 118 用例；Node ≥24.9 下实际执行且无 skip/only/放宽；覆盖五标签/过滤/批量与二次确认/分页加载、store P2/禁用/重载/刷新、panel 卡片与错误、panel.host 全方法与 runtimeInfo/embedding/向量重建/scope/P2、mount/入口/无候选稳定、settings 四预设/P2/保存身份/错误本地化；原始测试输出与失败为 0；PR 无 `docs/handoff`/内部治理材料；**以本次推送新 run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺 Node<24.9/工具链 BLOCKED）；PR 已开；由 R-3V 独立重跑与审计断言。
- 唯一主交付物：PR-R07 + 6 spec→118 用例映射表 + 原始测试输出。
- 责任角色：dsh-frontend

#### R-3V R-05/R-06/R-07 独立验证
- 目标：独立验证 UI/locale/6 spec 增量（同步最新 main 后），不采信实现者测试自述。
- 输入：R-05/R-06/R-07 PR head；最新 main；T-C02；Node ≥24.9 环境。
- 依赖：R-05、R-06、R-07。
- 允许操作：只读检出/临时合并树、启动真实 RPC、运行 UI 测试/类型检查/lint、审计断言强度、读原始日志；不得改分支。
- 验收条件：记录各 head/工具链；全量 §1.3 + UI 门禁原始输出；6 spec 全部运行、无 skip/only/断言放宽；118 用例可追溯；locale 8 语言覆盖矩阵实测；真实 Host Remote/RPC 集成验证；确认 PR 无 `docs/handoff`/内部治理材料；无实现者自述替代；**以本次推送新 run 实测 steps>0 且 success 为准**，否则 `CI_NOT_RUN` + 本地等价（缺 Node<24.9/工具链 BLOCKED）；CI/本地状态如实标注。
- 唯一主交付物：`verification/R-3V-ui-locale-spec.md` + 原始日志。
- 责任角色：dsh-test-engineer

#### R-3G R-05/R-06/R-07 治理复扫
- 目标：对 UI/locale/spec PR 做全量治理复扫，检查契约漂移、死码/冗余、硬编码与文档一致性。
- 输入：R-05/R-06/R-07 PR head；T-C02；R-02；EXT-A。
- 依赖：R-05、R-06、R-07；可与 R-3V 并行。
- 允许操作：只读全量扫描、K-xx 编号；不修复。
- 验收条件：全量重扫；UI 状态/组件/契约与 T-C02 及 C-00/C-01W/C-08W 边界一致；locale key 与 UI 使用面一致、无硬编码；spec 无放水模式；无 `docs/handoff`/内部治理材料入库；无隐私/许可/路径/依赖预算问题；handoff INDEX 只读核对；K-xx 清单与允许/拒绝结论。
- 唯一主交付物：`governance/R-3G-ui-increment-rescan.md`。
- 责任角色：dsh-consistency-governor

#### R-3M 顺序合并 R-05→R-06→R-07 并核对 main
- 目标：在各自满足六条合并闸门后顺序合并，并逐步核对 main。
- 输入：R-3V/R-3G 通过；R-05/R-06/R-07 已验证 heads；最新 main。
- 依赖：R-3V、R-3G。
- 允许操作：执行已授权合并；若栈式分支，按序合并/同步 base，确保 head 与验证一致；合并后只读核对 main、读 CI/本地等价；不改代码、不强推。
- 验收条件：每个 PR 在合并前逐条核对六条合并闸门：①意图一致（引 D-01/D-02 与对应任务/裁定编号）；②规范通过（命名/目录/许可头/NOTICE/无密钥隐私）；③文档与事实一致（README/SECURITY/handoff INDEX，INDEX 仅共享盘只读核对、不入库）；④测试全量且有原始输出或 run（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤基于最新 main 无冲突且合规复核无漂移；⑥无内部治理材料入库（公开仓库与 PR 无 docs/handoff/handoff/内部交接材料）。另须 head 一致、mergeable；合并顺序 R-05→R-06→R-07；每步记录 main SHA、原始全量测试/门禁、0 failed、无回归、locale/spec 计数与验证一致；**以本次合并触发的新 push run 实测 steps>0 且 success 为准**（否则 `CI_NOT_RUN` + 本地等价，缺环境 BLOCKED）；偏差即停。
- 唯一主交付物：`merge/R-3M-merge-records.md`。
- 责任角色：dsh-fullstack

### 4.7 终局治理

#### G-FINAL 终局全量治理复扫
- 目标：在所有本轮合并完成后，对 main 做终局全量治理复扫，形成事实状态表并核对未决项。
- 输入：main 最终 SHA；C-4M/T-05/R-1M/R-2M/R-3M 合并记录与原始验证输出；EXT-A；U-01 裁定；OBS/DEC 清单。
- 依赖：C-4M、T-05、C-1WM、R-1M、R-2M、R-3M。
- 允许操作：只读全量扫描、K-xx 编号、状态汇总；只读核对共享盘 handoff INDEX；不修复、不改文件、不写入仓库。
- 验收条件：从原始 CI/本地日志核对最终 main 计数与门禁（预期 9/69/16、84/608 基线加残余增量，以实际为准，且必须有新 run steps>0 或已标 `CI_NOT_RUN` 的本地等价）；K-xx 全部闭合或有明确接受依据；C-01～C-09/A-01～A-14 逐项闭合或明确未决/用户确认状态（C-01 落点按 U-04），C-08 单列状态准确；OBS-I21-01/02、DEC-09、T-I20 剩余范围、PR #4 状态准确列示；D-01/D-02 口径持续成立；**公开仓库/PR 无 `docs/handoff` 或内部治理材料，handoff 仅 shared 盘且 INDEX 顶部唯一入口版本 3 / 停用入口声明准确，五段一页结构由任务 `6b28ad20` 负责（只读核对，不在本图修复）**；明确“未经用户实测不得声称可用”；给出最终放行/阻塞结论。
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
| C-00 契约边界裁定 | —（无代码；映射由 C-1WV 核对） | C-1WG 追溯归口/闭合 | — | C-01 落点按 U-04；C-08 单列 C-08W |
| C-01W / C-08W | C-1WV | C-1WG | C-1WM | 逐 PR 六条闸门；main 原始全量/新 run；C/A 闭合 |
| R-01/R-03/R-04 | R-1V | R-1G | R-1M | 每步 main SHA、原始全量测试/门禁、0 failed、无回归 |
| R-02 | R-2V | R-2G | R-2M | main SHA、原始全量、契约一致 |
| R-05/R-06/R-07 | R-3V | R-3G | R-3M | 每步 main SHA、原始全量、118 用例/locale 一致 |
| 终局 | 各增量 V | G-FINAL | — | 最终状态表与未决清单 |

**合并节点执行公式（所有合并节点一致，逐条写全六条）**：
1. 逐条核对六条合并闸门：①**意图一致（引裁定编号）**；②**规范通过（命名/目录/许可头/NOTICE/无密钥隐私）**；③**文档与事实一致（README/SECURITY/handoff INDEX）**（handoff INDEX 仅共享盘只读核对、不入库）；④**测试全量且有原始输出或 run**（CI 未跑写明原因并补固定 1.100.1 本地等价；缺工具链/Node<24.9 则 BLOCKED）；⑤**基于最新 main 无冲突且合规复核无漂移**；⑥**无内部治理材料入库**（公开仓库/PR 无 docs/handoff、handoff/内部交接材料）。
2. 核对 PR head SHA == 已验证 SHA，PR mergeable；否则不合并，重验新 head。
3. 执行合并并记录方式与 merge commit；不跳过门禁、不强推、不改 main 历史。
4. 合并后读取**本次合并触发的新 main push CI run**（以新 run 实测 steps>0 且 success 为准；否则标 `CI_NOT_RUN`）或固定 1.100.1 本地等价全量输出；核对计数与预期、`git diff --check`、六条门禁；任何偏差停止后续步骤并退回修复、重新走 V/G。

> 交接材料治理：本图**不安排任何 `docs/handoff` 入库**；handoff 属团队内部治理材料，只放共享盘 `<root>/<team_agent_id>/handoff/`；INDEX + T-I19/T-I20/T-I21 由任务 `6b28ad20` 另行落地（五段一页；INDEX 顶部工作流唯一入口 `af_09143eb669b53eb2f42fa4e920f528508eabeb8e` 版本 3；`af_e647acd49094ed4b13a0a4b71aeb6fa779cc1e37` 与 `af_ad9657e165ff14d92a813b4d93f1daa76e6e0ec5` 停用待创建者归档，任何智能体不得在其中起执行）。

---

## 6. 本轮完成定义与未决

- **本轮完成定义**：B 修复分支经 V/G 并合并；#1→#2→#3 按序合并且每步 main 有原始验证证据；T-I21 基于最新 main 新开 PR、经 V/G 并合并（不得写成已跨线接线）；**契约边界 C-00 完成，C-01W/C-08W 独立开 PR、经 C-1WV/C-1WG 并按 C-1WM 六条闸门顺序合并（C-01 落点按 U-04 或记录不相关；C-08 单列）**；之后才进入 R-01/R-02 等接线开发；OBS-I21-01（R-01+R-02）、OBS-I21-02（R-03）、DEC-09（按 U-01 与 R-04）、T-I20 剩余（R-02/R-05/R-06/R-07）按优先级推进到各自门禁；G-FINAL 状态表给出闭合/未决；所有“未知”未被写成已具备；**所有合并节点均按六条合并闸门验收，所有推送/合并节点以新 run 实测 steps>0 或 `CI_NOT_RUN` + 本地等价（缺 Rust 1.100.1/Node<24.9 则 BLOCKED）为准**。
- **治理材料边界**：公开仓库/PR 不得出现 `docs/handoff`、handoff 或内部交接/治理材料；交接文档只放共享盘 `<root>/<team_agent_id>/handoff/`，由任务 `6b28ad20` 负责 INDEX + T-I19/T-I20/T-I21；本图不安排入库；B-01 只改 README/SECURITY/发布文档等公开口径。
- **不宣称可用**：真实 DSH 宿主、TS/Cordis 壳、React UI 在真实宿主的集成、Windows、Node 环境与用户实测 U-1～U-6 均未在本轮自动成立；未经用户实测不得声称系统可用。
- **当前不改动**：本文件为规划交付的原地更新；未修改仓库代码/既有文档、未提交、未推送、未新建 PR，未新建其他任务图文件。
