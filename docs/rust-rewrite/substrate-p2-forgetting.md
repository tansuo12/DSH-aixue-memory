# T-I15 — 基底/闭合/遗忘 + P2 默认关闭

> **边界更新（2026-12-21）**：本文 T-I15 交付时点的“不引入 N-API”约束仅描述当时范围；
> 2026-12-21 新增独立 N-API 适配层 `crates/adapters/dao-napi`，见 `napi-integration.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I15 基底/闭合/遗忘 + P2 默认关闭（修订；责任角色：`dsh-backend`） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 基线链 | T-I10 骨架 → T-I11 账本 → T-I22 账本生命周期 → T-I12 冷索引（`f67907e8…`）→ T-I16 配置（修订件）→ T-L03 v3（`019cea4b…`，含 SPDX 头门禁；v3 已作废，当前门禁为 T-L03 v4 `8ea044d5…`）→ T-I14 记忆核心（`650d533f…`，已通过 T-V14 复验）；**本行为 T-I15 阶段交付时快照，当前 8 成员发布链见 `license-provenance.md` 基线起点**；均以 `deliveries/` 当前件为准 【外部历史】 |
| 输入 | 历史非官方 TS 包 `dao-substrate` 6 个 spec 与源码（`frame.ts`、`write-gate.ts`、`closure.ts`、`forgetting.ts`、`state.ts`、`agent.ts`、`types.ts`、`records.ts`）、`dao-memory` P2/遗忘参照（`p2-terminal.ts`、`p2-runtime.ts`、`p2-tools.ts`、`object-vector.ts`、`forgetting-proposals.ts`、`admin.ts` 的 collect/list/confirm/dismiss、`working-memory.ts::workingMemoryFocusFromVector`）、T-C01 契约基线 §2/§4.5/§5.1/§5.4/§6.1/§7 行 41/46/50/51/74–79、T-I14 记忆核心、T-I16 配置 |
| 唯一主交付物 | `deliveries/T-I15/T-I15-substrate-p2-forgetting.patch`（本文件副本 `deliveries/T-I15/substrate-p2-forgetting.md`） 【外部历史】 |
| 变更范围 | 新增 crate `crates/core/dao-substrate/`（依赖基线已有的 `serde_json`，无新增外部包）；新增 `crates/core/dao-memory/src/{p2_terminal,p2_runtime,p2_tools,object_vector,forgetting_proposals,p2_surface,p2_adapters,idgen}.rs` 与 5 个测试文件；修改 `crates/core/dao-memory/{Cargo.toml,src/lib.rs,src/config.rs,src/error.rs}`、根 `Cargo.toml`（+1 行 workspace 成员）、`Cargo.lock`（新增 `dao-substrate` 成员条目并在 `dao-memory` 依赖中加入 `dao-substrate`，无外部包版本变化）、`README.md`（新增 T-I15 说明）与本文件 |
| 结论 | substrate 6 spec 行为等价（26 个测试）、P2 默认关闭/启用两侧与 2C 对象向量/展开工具/梦/反馈/维护（28 个测试）、遗忘提议管理面与原子持久化/同意/重启保留（8 个测试）、配置读取与 `MEMORY_CONSENT_REQUIRED` 既有码复用；全工作区 `277 passed / 0 failed / 1 ignored`；`unsafe` 0；依赖/许可证/SPDX/deny/audit 全部通过；未实现 T-I23/T-I24 内容；新增稳定错误码 0（仅复用 §6.1 既有 `MEMORY_CONSENT_REQUIRED`） |

---

## 0. 七项任务工件

| # | 工件 | 内容 |
|---:|---|---|
| 1 | **目标** | 实现 Rust `dao-substrate` 纯函数（Frame/四维深度/动作提议/写门/闭合/遗忘/open loops 持久化）、遗忘提议持久化/确认/驳回、P2 默认关闭与按需启用核心逻辑（树/2C 对象向量视图/注意力/梦沙盒/反馈/维护），不含向量/embedding 指数（T-I23）与工具注册（T-I24）。 |
| 2 | **输入** | 历史非官方 TS 包 `dao-substrate` 6 spec、`dao-memory` P2/forgetting 相关源码与 spec（只读参照）、T-C01 契约基线 §2/§4.5/§5.1/§5.4/§6.1/§7 行 41/46/50/51/74–79、T-I10/T-I14/T-I16。 |
| 3 | **依赖** | T-I10、T-I14、T-I16（当前链含 T-I11/T-I22/T-I12/T-L03 基线）。 |
| 4 | **允许操作** | 仅后端实现/测试/补丁；新增 substrate/P2/forgetting 模块与测试；不引入 tokio/sqlx/N-API/未审计依赖；不修改主仓库根、不建分支/工作树、不合并。 |
| 5 | **验收条件** | 1) substrate 6 spec 行为等价（纯 `buildFrame` 不读 session/store/prompt、四维深度独立不合并标量、动作提议冲突→ask/未覆盖→search/其余→recall、`decideWrite` 四类、`assessClosure`、`planForgetting`、agent 模式闭合锁存与 open loops 上限/损坏停用）；2) forgetting proposals 压缩/同意/确认/驳回/持久化与 `forgetting-admin` 等价（无正文元数据、原子写、损坏显式错误、身份/关系显式同意、重启保留）；3) P2 默认关闭（`p2Enabled:false`），关闭时 P2 工具/后台任务/管理面返回 `MEMORY_DISABLED`；启用后树/2C/认知/注意力/梦/反馈/维护/快照错误与有界行为等价，2C 对象向量 as-of/冲突保留等价；4) 不实现 T-I23/T-I24 内容；依赖/unsafe/日志脱敏/无网络（未启用）检查通过；5) 补丁干净可应用+手工步骤；独立验证 T-V15 通过（由 test-engineer 执行）。 |
| 6 | **唯一主交付物** | `deliveries/T-I15/T-I15-substrate-p2-forgetting.patch`（附本说明 `substrate-p2-forgetting.md` 与 `evidence/`）。 【外部历史】 |
| 7 | **责任角色** | `dsh-backend`（后端实现；验证独立性由 `dsh-test-engineer` 在 T-V15 复核）。 |

---

## 1. 本卡实现

### 1.1 `dao-substrate`（新增 crate，纯函数 + agent 模式驱动）

- `types.rs`：`DepthLevel`、`FourDepth`、`FrameSignals`、`FrameCandidate`、`FrameInput`、`Frame`、`WriteGate*`、`Closure*`、`Forgetting*`、`AgentState`、`OpenLoop`、运行能力声明（`FrameCapabilities`）等契约类型；四维深度是粗标签，不合并成单一标量。
- `frame.rs`：`build_frame` / `four_depth_of` / `coverage` / `frame_to_json`。
  - 纯函数：输入仅 `FrameInput`，不读取 session/store/prompt/文件/时钟；只产出指针与决策标签，不含记忆正文。
  - 四维独立派生：`confidence`←authority（authoritative=high/inferred=medium/derived=low）；`accessibility`←signals.recency（缺失=unknown，≥0.9 high，≥0.5 medium，否则 low）；`coverage`←sourceRefs 数量（0=unknown，≥3 high，≥2 medium，否则 low）；`resolution`←facet 点分段数（≥4 high，3 medium，否则 low）；`source=derived`。
  - 动作提议：激活候选有冲突 → `ask/conflict`；无有效词项（小写去重后 UTF-16 长度≥2 为空）→ `search/no-terms`；有未覆盖词项 → `search/memory-missing`；否则 `recall/memory-covered`。词面覆盖诊断以 `objectId.facet` 小写包含判断。
  - `activated` 按输入顺序取 `memoryId@revisionId` 选中候选并截断 `maxActivated`；`omitted` 为未选中候选并截断 `maxOmitted`，`omittedCount` 保留截断前总数；`categorySkeleton` 去重顶层根并截断 `maxCategoryRoots`；`capabilities` 按 form 如实报告（plugin-form: `substrate: plugin-form`, `writeGate: not-implemented`, `closure: not-evaluated`；agent-form: `agent-form`/`explicit-statement`/`enforced-stop`）。
- `write_gate.rs`：`decide_write` 四类结果：缺触发器→`reject/no-trigger`；冲突→`review/conflict`（先于直写）；显式陈述且直接用户来源→`write/explicit-user-fact`；任务要求且 `taskRequires`→`candidate/task-requires`；矛盾→`review/conflict`；其余→`candidate/needs-confirmation`。
- `closure.rs`：`assess_closure` 五个信号、`closed` 条件（confidence-monotonic + sources-stable + single-hypothesis + no-new-evidence）、动作 `stop/ask/continue`。
- `forgetting.rs`：`plan_forgetting` 身份/关系无同意→`ask-consent/identity-needs-consent`；访问≥3→`keep/active-use`；有持久来源→`keep/sourced`；超阈值→`compress/low-access`；否则 `keep/active-use`。
- `state.rs`：`conflict_loop_id`（`conflict:[<json>]`）、`missing_loop_id`（`missing:<json>`）、`update_agent_state`（刷新未解决项保留 `createdAt`、已解决项丢弃、按 `createdAt` 排序截断 `maxOpenLoops`，0 清空）、`create_empty_agent_state`、`read_agent_state`（缺失 `None`；损坏显式错误 `dao-substrate: invalid agent state at …`）、`write_agent_state`（临时文件 + rename 原子替换，pretty 2 空格 + 换行）、`parse_agent_state_json`。
- `agent.rs`：宿主无关的 agent 模式驱动。
  - `mount_agent_substrate`：宿主记忆接缝缺失时不发布服务、记录警告、保留宿主召回；授予 Session `read/write/trace` 能力；`statePath` 为空不持久化；损坏 state 文件告警并使持久化保持停用（不覆盖原文件）。
  - `pre_step`：每 turn 首个 step 构建 agent-form Frame、注入有界 Frame 基座文本（头/缺失项/激活候选四维/冲突/open loops，`maxFrameBytes` 截断）、折叠 open loops、在同目录原子持久化并写 `plugin:dao-substrate/frame` 记录；同 turn 已注入则跳过。
  - `turn_stopping`：提出 `plugin:dao-substrate/closure` 记录；`stop` 锁存本 turn，后续同 turn pre-step 返回 `Reject`，下一 turn 清除锁存；`ask` 仅建议。
  - `render_frame_base`：精确行格式，UTF-8 字节上限截断行为对照参照实现。
- `records` 常量与 JSON：`plugin:dao-substrate/frame`（`dao-substrate-frame-v1`，含可选 `agentOpenLoops`）、`plugin:dao-substrate/closure`（`dao-substrate-closure-v1`）。

### 1.2 遗忘提议管理面（`forgetting_proposals.rs`）

- 文件格式 `{version:1, proposals:[{proposal, scopeKey}]}`；提议字段仅元数据（`proposalId/memoryId/revisionId/subjectId/facetId/kind/action/reason/requiresConsent/createdAt`），**不含记忆正文**；临时文件 + rename 原子写；缺失文件读为空队列；损坏 JSON/非对象/无 `proposals` 数组显式错误；管理面创建时损坏显式失败。
- `collect_forgetting_proposals`：扫描活跃记忆（上限 200），按 `objectType`/`tags`/facet 前缀推断 kind，经 `plan_forgetting` 生成 `compress`（仅 >160 UTF-16 码元文本）或 `ask-consent`；同 `scopeKey + memoryId@revisionId` 不重复；`requiresConsent = (action==ask-consent)`；队列上限 200 移除最旧；不写账本、不擦除。
- `confirm_forgetting_proposal`：未知→`MEMORY_NOT_FOUND`；跨 scope→`MEMORY_SCOPE_DENIED`；身份/关系未显式同意→`MEMORY_CONSENT_REQUIRED`；head 变化→`MEMORY_CONFLICT`；压缩构造新 revision（沿用除身份/代际/时间/证据快照外的字段；`generation+1`、`supersedesRevisionId`/`relationType=supersede`/`relationRefs=[head]`、`recordedAt=now`、value 为前 159 UTF-16 码元 + `…`（共 160）、`changeReason="forgetting compression confirmed"`、`contentHash=sha256(compressed)`、`evidenceSnapshot` 重写为压缩文本与当前时间），经账本 `commit_revision` 写治理后落盘并移除提议；同意擦除走 `mark_erasure` + `purge_erasure`，返回清理修订数。
- `dismiss_forgetting_proposal`：移除并持久化（scope 不符返回 false）；`list_forgetting_proposals` 保持插入顺序。
- `p2_adapters.rs`：`ForgettingLedger for Ledger`（走公开 `list_roots_in_scope`/`read_memory`/`commit_revision`/`check_erasure`/`mark_erasure`/`purge_erasure`，不绕过治理/擦除/容量检查）。

### 1.3 P2 默认关闭与启用核心（`p2_terminal.rs` / `p2_runtime.rs` / `p2_tools.rs` / `object_vector.rs` / `p2_surface.rs`）

- `p2_terminal.rs`（纯函数）：
  - 上下文树：`build_context_tree` 逐指针 grounding；重复 id/缺失父/环显式错误；未 grounding 节点 `expandable=false/ungrounded=true`；`expand_context_node` 遇 red 节点不 fan-out。
  - 语义树：`build_semantic_tree` / `navigate_semantic_tree`（preload 常驻 + JIT 触发词大小写不敏感；未 grounding 不入选；默认上限 8）。
  - `P2_EXPANSION_TOOLS` 5 个展开工具契约（名称/节点类别/描述/参数 `nodeId`）。
  - 注意力：`compute_usage_ppr`（正向边 + 降权反向边、usage 仅偏置 teleport、归一化秩、damping/边权校验）；`recency_factor`、`compute_five_factor_gravity`、默认五因子权重；`run_p2_tasks`（按优先级、预算、失败截断 200 UTF-16 码元、跳过无处理器/预算不足）；`P2_BACKGROUND_TASKS` 5 项。
  - 2C：`two_c_measure_key` / `two_c_score_key`（knower/scale/referenceFrame 进键）、`upsert_measure_kv`（只替换不更旧）、`append_score_history`（同键最新同分同 scale 不追加）、`recompute_score_distribution`（mean/stdDev/min/max/p25/median/p75）。
  - 认知：`project_cognition_profile`（facet 去重排序）、`should_apply_feedback`（correction 0 / reinforcement 60s / preference 300s / warning 600s / procedure 3600s）。
  - 梦沙盒：`create_dream_sandbox` / `propose_dream`（pending_approval、重复 id 忽略）/ `recallable_dreams`（仅 approved）/ `decide_dream`（仅 pending 可决策）/ `preemptable_task`（最低优先级）。
- `p2_runtime.rs`：
  - 快照 `P2StateSnapshot{version:1, contextTree, semanticTree, tables{measures,scoreHistory,scoreDistributions}, cognition{profiles,decisions,feedback,feedbackAppliedAt,appliedFeedbackKeys}, dreams}`；`read_snapshot` 严格校验（版本/缺失段/非数组/非字符串/非有限数/非布尔/枚举值/上下文/语义/行/梦/反馈字段；损坏显式错误 `dao-memory: P2 snapshot …`）；`create_file_p2_state_store` 原子写（mkdtemp + rename）、缺失 `None`、坏 JSON 显式错误。
  - `create_p2_runtime`：校验五因子权重；创建时立即校验持久快照（损坏显式失败）。
  - `P2Runtime`：`refresh`（从活跃记忆派生上下文/语义树、2C 表、认知画像与认知/梦节点；指针 grounding 前缀 `memory:/revision:/source:/subject:/dream:`；预览 120 UTF-16 码元；related 最多 3、source segment 最多 4、触发词最多 16；保留未变认知画像的 `updatedAt`；持久化仅变更时写）；`ensure_fresh`；`recalc_distributions`；`update_cognition`；`apply_feedback`（按 `kind\0subjectId` 速率门控、行键幂等、决策链与已应用键各上限 256）；`run_background`（5 任务优先级/预算/失败收集，无冷维护跳过迁移）；`expand`；`navigate`；`rerank`（语义选择 + usage 加权 PPR + 五因子，rank 降序稳定、并列按原顺序）；`record_decision`（上限 256）；`propose_dream`（`dream-<sha256(summary) 前 16 hex>`）；`list_dreams`；`decide_dream`（批准后使下次刷新可用）；`record_feedback`（上限 256）。
  - `P2MemoryStore/ObjectVectorStore for Ledger`（`p2_adapters.rs`）：活性/擦除/状态过滤，按 head 沿 revision 历史找 as-of 当前（generation 降序），同 facet 多条标记冲突。
- `object_vector.rs`：`read_object_vector` 输出 `ObjectVectorView{subjectId, asOf, computedAt, facets[], conflictFacets[]}`；measure 轨道按 `comparabilityKey ?? "measure"` 分离 `currents/history`（只含 `observedAt <= asOf`）；score 轨道按 `knowerId + scaleVersion + referenceFrame` 分离，分布仅在该轨道内计算（mean/stdDev/min/max/p25/median/p75，线性插值分位）；`working_memory_focus_from_vector` 生成有界 Focus 摘要（`measure=value unit [authority conflict]`、`knower score=… (scale/frame; mean=…, n=…)`）。
- `p2_tools.rs`：`bound_text`（UTF-8 字节截断不拆码点、尾部 `…`）、`description_of`、`expand_p2_node`（空 nodeId→`MEMORY_INPUT_INVALID`、未知→`MEMORY_NOT_FOUND`、类别不匹配→`MEMORY_EXPANSION_INVALID`、未 grounding/red→`MEMORY_NODE_UNGROUNDED`，返回有界 JSON 文本）。
- `p2_surface.rs`：`P2Gate` 默认关闭/启用门控与管理面：
  - `from_config`：`p2Enabled=false` 不创建运行时、不触碰 `p2StatePath`；启用时按配置构造五因子权重/PPR/梦开关/状态文件并尝试一次初始刷新（失败降级）。
  - 关闭时 `read_p2_status`、`expand_tool`、`run_p2_maintenance`、`propose_dream`、`list_dream_proposals`、`decide_dream_proposal`、`record_experience_feedback` 全部返回既有 `MEMORY_DISABLED`；`background_timer_enabled()=false`；`maybe_rerank` 原样返回。
  - 启用后：`p2ExpansionTools=false` 禁用展开工具、`p2DreamEnabled=false` 禁用梦提出/决策（状态/列表仍可读）、`p2Attention=false` 不重排、`p2BackgroundIntervalMs=0` 不启动定时器；梦摘要 ≤512/来源 1..=32 且单项 ≤256、反馈 subject ≤128/body ≤1024 等输入边界拒绝为 `MEMORY_INPUT_INVALID`。
- 配置/错误接缝：
  - `config.rs` 读取 §5.1 的 `metabolismIntervalMs`、`forgetting*`、`p2*` 全部字段与默认值（默认值对齐 T-C01 §5.1：`p2Enabled=false` 等）。
  - `error.rs` 增加 `MemoryErrorCode::ConsentRequired`，字符串为契约基线 §6.1 既有码 `MEMORY_CONSENT_REQUIRED`；**非新增稳定码**，不登记 §6.6；未新增其它错误码。

### 1.4 明确不做（边界）

- **T-I23**：不实现向量索引 v2、别名向量索引 v1、embedding 客户端/Provider/网络请求、语义唤醒通道与多语向量身份；`dao-memory::alias` 既有向量接口/调用点保持不动。P2 全程无网络 I/O。
- **T-I24**：不注册 12 模型工具、不实现工具处理器；`tools.rs` 的 `registration_deferred_to_t24` 仍返回 `MEMORY_DISABLED`；`p2_tools::expand_p2_node` 只是被门控调用的展开执行函数。
- **T-I19/T-I17/T-I20**：不接 Cordis/DSH 宿主（`agent.rs` 通过 trait 表达宿主能力，真正的 `agent/pre-step`、`agent/turn-stopping` 挂载与插件记录写入由适配层接入）；不实现完整 `daoMemoryAdmin`/Remote/UI；不修改主仓库根、不建分支/工作树。
- 不实现 DSH 基线 L1 差分（本卡按参照源码与 spec 完成行为测试；独立差分由 T-V15 在具基线环境执行）。Windows 未实测（归 T-V30）。不写密钥/`.env*`/个人数据/构建产物。

---

## 2. 6 个 substrate spec 逐条对照

| 参照 spec | 本仓测试文件（测试数） | 逐条断言对照 |
|---|---|---|
| `dao-substrate/tests/frame.spec.ts` | `crates/core/dao-substrate/tests/frame.rs`（4） | 1) 选中候选进入 activated、未选中进 omitted/rank-cutoff、`omittedCount`、`categorySkeleton`、`recall/memory-covered`、missingness none；2) 四维独立派生（derived/low/low/unknown/low）；3) 冲突→ask/openLoops、未覆盖词项→search/memory-missing/`unknownTerms=[mrr]`；4) plugin-form 与 agent-form 的 `capabilities` 如实报告。另 `frame_to_json` 输出同名 camelCase 字段（供记录/trace）。 |
| `dao-substrate/tests/write-gate.spec.ts` | `tests/write_gate.rs`（4） | 直写显式用户事实；outcome-feedback 保持 candidate/needs-confirmation；矛盾与显式但冲突都进 review/conflict；task-requirement+taskRequires→candidate/task-requires；缺 trigger→reject/no-trigger。 |
| `dao-substrate/tests/closure.spec.ts` | `tests/closure.rs`（3） | 置信度单调+来源稳定+单假设+无新证据→closed/stop；重复动作无新证据→ask；新证据或双假设→continue。 |
| `dao-substrate/tests/forgetting.spec.ts` | `tests/forgetting.rs`（3） | 身份无同意→ask-consent；关系有同意且活跃→keep/active-use；活跃或 sourced→keep；过期无来源→compress/low-access。 |
| `dao-substrate/tests/state.spec.ts` | `tests/state.rs`（5） | 冲突与缺失词项生成 loop 及 nextAction（ask/search）；未解决保留 createdAt、解决后丢弃且仍有 2 loop；上限 1 截断/上限 0 清空；缺失文件 `None`、读写往返、损坏文件 `invalid agent state`；loop id 精确形状与缺失词项解决条件。 |
| `dao-substrate/tests/agent.spec.ts` | `tests/agent.rs`（7） | 有界 Frame 注入（`[dao-substrate frame]`、`desk.color`、≤512 字节）、能力授予 `read/write/trace`、frame 记录版本；无 admin 仍挂载；missingness `no-handle-coverage unknown=[smell]`；statePath 持久化冲突 open loop 并在后续 agent Frame 文本显示 `open loop Resolve conflicting values for desk.color (ask)` 且记录 `agentOpenLoops`；闭合 `stop` 锁存同 turn 后续 pre-step 为 reject、下一 turn 恢复 enter；宿主记忆缺失不发布服务且 1 条告警；**损坏 state 文件告警且停用持久化、不覆盖原文件**（对应状态上限与损坏停用验收）。 |

补充：`dao-substrate` 6 个 spec 合计 20 个参照用例，本仓对应 26 个测试全部通过。

## 3. P2 / 2C / 遗忘 spec 对照

| 参照 spec | 本仓测试（测试数） | 对照要点 |
|---|---|---|
| `dao-memory/tests/p2-terminal.spec.ts` | `dao-memory/tests/p2_terminal.rs`（11） | 5 展开工具名；上下文树 grounding/red 节点/未知节点、环/缺父/重复；语义树 preload/JIT、grounding、重复；PPR usage 加权/反向边/归一化/空图/damping/边权错误；五因子重力与 recencyFactor 及错误；5 背景任务按优先级/预算/失败/跳过与任务数；2C key/upsert/append 去重/分布重算；认知画像与反馈速率门控；梦沙盒 pending 不可召回/重复 id/批准/驳回/未知；最低优先级抢占。 |
| `dao-memory/tests/p2-runtime.spec.ts` | `tests/p2_runtime.rs`（9） | 派生上下文/语义树、2C 表、认知画像与 `status`；语义选择+usage PPR+五因子重排；并行 score knower 与冲突 measure currents 分行；分布重算为 0、反馈按速率门控且逐行幂等、决策链记录；5 背景任务全执行/冷维护一次/无冷维护跳过迁移；跨运行时持久化树/2C/梦/反馈、批准梦生成视图与语义节点、驳回梦不进入语义树、状态读取 round-trip；损坏快照显式失败（`P2 snapshot`）；展开工具节点匹配/缺节点/类别不匹配/空 nodeId/red 节点；**新增有界上限**（related≤3、segment≤4、triggerTerms≤16、决策/反馈各≤256）。 |
| `dao-memory/tests/object-vector.spec.ts` | `tests/object_vector.rs`（3） | measure 历史与 as-of 分离、`working_memory_focus_from_vector` 含 `weight=4 kg`；score knower/scale 分离、分布 p25/median/p75、Focus 含 `alice score=0.6`/`bob score=0.3`；冲突 score 视图保留（`conflicts=true`、`conflictFacets=[trust]`、currents/history 保留 0.1 与 0.9）。 |
| `dao-memory/tests/forgetting-admin.spec.ts` | `tests/forgetting_admin.rs`（8） | 压缩/需同意提议且不改变账本、重复扫描不重复；确认压缩为 160 字符修订、changeReason 精确、历史 2 条、提议移除且 dismiss 为 false；身份未同意→`MEMORY_CONSENT_REQUIRED`、同意→purged=1 且不可读；重启后提议保留、同意门仍在、文件不含正文、确认后队列为空；驳回持久化、忽略非法存储行；损坏文件显式错误且 admin 初始化失败；**关系 facet 前缀同样需显式同意**；scope 不符拒绝、部署禁用收集返回 `MEMORY_DISABLED`、head 变化返回冲突。 |

## 4. 与历史非官方 TS 包快照的差异与限制（如实披露）

1. **JSON 键序**：`serde_json::Map` 默认按键排序，`frame_to_json`/`expand_p2_node` 等输出对象的键序与 Node `JSON.stringify` 的插入顺序不同；字段名、值与数组顺序一致。`FrameRecord` 顶层键序已按 `version/frame/agentOpenLoops` 用有序 Map 构造。持久化快照/提议文件解析不依赖键序。
2. **标识生成**：`random_uuid()` 以进程/时间/计数器经 SHA-256 派生 `8-4-4-4-12` 形状；不是密码学随机 UUID v4，仅用于提议/修订/决策标识，不作机密或不可预测令牌；碰撞概率由 SHA-256 截断保证。
3. **排序口径**：参照多处 `localeCompare` 排序（facet、subject、knower、measure 等）在 Rust 用码点 `cmp` 实现；ASCII、数字与常见 CJK 顺序一致，带变音符/大小写混合语言环境下的顺序可能与 `localeCompare` 不同（本卡测试数据为 ASCII/常规 CJK）。
4. **P2 快照数值类型**：内部时间/计数使用 `i64`，`read_snapshot` 接受整数及值为整数的 JSON 数字；非整数会在解析时报 `contains a non-integer number`（参照 `num` 接受任意有限浮点数）。本仓写出的快照均为整数，实际往返不受影响。
5. **`preview_of` 空白折叠**：用 `char::is_whitespace` 折叠连续空白到单空格；未使用参照 `/\s+/` 的完整 ECMAScript 空白集合（零宽/BOM 等极端字符）。常规空白与正文等价。
6. **UTF-16 截断**：压缩前 159 个 UTF-16 码元使用 `utf16_prefix` 不拆代理对；参照 `String.prototype.slice` 在极端边界可能切开代理对。ASCII/BMP 文本完全一致（测试 220 个 `x` 得 160 字符）。
7. **agent 宿主接线**：`agent.rs` 通过 trait 抽象宿主能力，`pre_step` 固定按 `enter` 继续、不建模参照的 `next()` 中间件链；未能处理“下一个中间件返回非 enter”的场景（由 T-I19 接入宿主时处理）。`source.wake`/`awaken` 为同步签名（参照为 async），不涉及真实 I/O，T-I19 适配层负责异步桥接。
8. **`bound_frame` 截断标记**：与参照一致，截断后的 `[dao-substrate frame truncated at N bytes]` 标记追加在截断正文之后，因此极端超限时的最终字节数可略大于 `maxFrameBytes`；常规小 Frame 严格 ≤ 上限（测试断言 ≤512）。
9. **P2 管理面范围**：`P2Gate` 覆盖 P2 状态/展开工具/梦/反馈/维护及开关门控，不等同完整 `daoMemoryAdmin`（候选/别名/能力/重复簇等属既有管理面/DTO/Remote 任务）；`FromConfig` 在启用且有 store+scope 时执行一次初始刷新并忽略失败（参照记录 warning，本层无 logger 仅降级）。
10. **遗忘擦除已擦除分支**：对已存在擦除规则的记忆再次确认擦除时按参照尝试标记后 purge；若已处于 purge 终态，账本返回 `LEDGER_PURGE_ALREADY_COMPLETED`（本卡未新增映射，沿账本既有语义）。
11. **`agent` 记录的 `viewId`**：参照 `randomUUID()`，本仓为 `view-<at:hex>-<seq:hex>`（唯一、可追溯、非机密）。
12. **Windows 未实测**：文件原子写（rename）与路径行为仅 Linux x64 验证；跨平台实测归 T-V30。真实夹具/DSH 基线差分未在本沙箱执行（T-V15 独立验证）。
13. **许可证清单**：沿用 T-L03 白名单，最终清单与拒绝族仍待用户确认。

---

## 5. 验证证据（Linux x64，Rust 1.100.1）

环境：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1`、`Python 3.13.5`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`；沙箱无系统 gcc，使用 `python3 -m ziglang cc` 包装为 `cc/ar`（仅环境适配，不写入仓库）。

| 检查 | 命令 | 结果 |
|---|---|---|
| 工作区检查 | `cargo check --workspace --all-targets --locked` | exit 0，无 warning/error |
| 全量测试 | `cargo test --workspace --locked` | **277 passed / 0 failed / 1 ignored**（278 用例；既有 215 + 新增 62：`dao-substrate` 26 + `dao-memory` 新测试 36） |
| 依赖预算 | `python3 scripts/check-deps.py` | PASS：workspace 7 成员、edition/rust-version 7/7 OK；direct=3（≤10）、tier1=16、tier2=31、tier3=16 与 tier1 MATCH；无 tokio/sqlx/napi；MSRV 兼容 |
| unsafe | `bash scripts/check-unsafe.sh` | PASS：7/7 crate 根 `forbid(unsafe_code)`，unsafe token 0 |
| SPDX 头 | `python3 scripts/check-spdx-headers.py` | PASS：`scanned_files=121`，`121/121` 首 5 行含 SPDX 与版权行 |
| 许可证策略 | `python3 scripts/check-license-policy.py` | PASS：38 包表达式允许；Linux/Windows 目标图 metadata OK；待用户最终确认标记保留 |
| 许可证负向样例 | `bash scripts/test-license-policy.sh` | exit 0（copyleft 拒绝 + MIT 正对照通过） |
| cargo-deny | `cargo deny check advisories bans licenses sources` | exit 0；`advisories ok, bans ok, licenses ok, sources ok` |
| cargo-audit | `cargo audit` | exit 0；扫描 Cargo.lock 38 个依赖，无漏洞报告 |
| 补丁应用 | 干净目录按基线链 `git apply --check`/apply + `-R --check`/`-R` | 全部 exit 0（见 `evidence/clean-apply.log`） 【外部历史】 |
| 边界自查 | `rg` 无 T-I23 embedding/向量索引实现、无工具注册调用、无网络 crate、无密钥/构建产物 | 见 `evidence/boundary.log` 【外部历史】 |

### 5.1 逐 spec 测试计数

- `dao-substrate`：`frame` 4、`write_gate` 4、`closure` 3、`forgetting` 3、`state` 5、`agent` 7 = **26 passed**。
- `dao-memory` 新增：`p2_terminal` 11、`p2_runtime` 9、`object_vector` 3、`forgetting_admin` 8、`p2_gate` 5 = **36 passed**。
- 合计新增 26 + 36 = **62**；基线 215（各 deliveries 当前件）+ 62 = **277 passed / 0 failed / 1 ignored**（`dao-memory` 既有 48 + 新增 36 = 84）。

### 5.2 P2 启用/禁用两侧与边界证据

- 禁用侧（`tests/p2_gate.rs::p2_defaults_disabled_and_every_p2_surface_returns_memory_disabled`）：`p2Enabled=false` 默认，状态/展开/维护/梦提出/梦列表/梦决策/反馈全部 `MEMORY_DISABLED`，不创建状态文件；`maybe_rerank` 原样返回。
- 启用侧（`p2_enabled_exposes_tree_dream_feedback_maintenance_and_persists_snapshot`）：树/2C/梦/反馈/维护可用、梦批准持久化到 `version:1` 快照、初始刷新可用。
- 子开关（`per_feature_switches_gate_expansion_dream_attention_and_timer`）：`p2ExpansionTools/p2DreamEnabled/p2Attention/p2BackgroundIntervalMs` 分别门控且反馈不受梦开关影响。
- open loops 上限/损坏停用：`state.rs::bounds_retained_loops`、`state.rs::round_trips_state_and_fails_loud_on_malformed_file`、`agent.rs::corrupt_state_file_disables_persistence_without_overwriting`。
- 遗忘提议确认/驳回/重启：`forgetting_admin.rs` 确认压缩、身份/关系同意拒绝与同意执行、重启加载保留、驳回持久化、损坏显式错误、文件不含正文。

### 5.3 边界自查

- 未新增外部 crate/版本；`Cargo.lock` 仅新增 `dao-substrate` 工作区条目与 `dao-memory -> dao-substrate` 内部依赖边。
- 未新增稳定错误码；仅复用契约基线 §6.1 既有 `MEMORY_CONSENT_REQUIRED`（`MemoryErrorCode::ConsentRequired`），不登记 §6.6。
- 无 `unsafe`；无 tokio/sqlx/N-API；无网络 I/O；错误/警告不写密钥与正文；遗忘提议文件仅元数据（测试断言不含正文 `Alex`）。
- 不实现 T-I23（向量/别名向量/embedding/语义唤醒）与 T-I24（12 工具注册/处理器）；`registration_deferred_to_t24` 保持 `MEMORY_DISABLED`。

---

## 6. 手工步骤

### 6.1 应用补丁（主仓库根只读；按基线链顺序）

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-t15 && mkdir -p <历史工作区>/dsh-dao-rust-t15
cd <历史工作区>/dsh-dao-rust-t15
for p in \
  T-I10/T-I10-workspace-skeleton.patch \
  T-I11/T-I11-sqlite-ledger.patch \
  T-I22/T-I22-ledger-lifecycle.patch \
  T-I12/T-I12-cold-index.patch \
  T-I16/T-I16-config-extensions.patch \
  T-L03/T-L03-ci-gate.patch \
  T-I14/T-I14-memory-core.patch; do
  git apply --check "$DELIVERY/$p" && git apply "$DELIVERY/$p" || exit 1
done
git apply --check "$DELIVERY/T-I15/T-I15-substrate-p2-forgetting.patch"
git apply "$DELIVERY/T-I15/T-I15-substrate-p2-forgetting.patch"
```

### 6.2 反向校验与回滚

```bash
git apply --check -R "$DELIVERY/T-I15/T-I15-substrate-p2-forgetting.patch"
git apply -R "$DELIVERY/T-I15/T-I15-substrate-p2-forgetting.patch"
```

或直接丢弃干净验证目录；不修改主仓库根与既有交付物。

### 6.3 验证命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny check advisories bans licenses sources
cargo audit
```

期望：check/test 退出 0（`277 passed / 0 failed / 1 ignored`）；deps `RESULT=PASS`（direct=3/tier1=16/tier2=31/tier3=16 MATCH）；unsafe `7/7` token 0 PASS；SPDX `121/121` PASS；license 38 包 PASS；deny 四类 ok；audit exit 0。

> 沙箱无系统 gcc 时需把 zig cc 包装成 `cc/ar` 并加入 `PATH`（仅环境适配）；`--offline` 可在缓存齐全时使用。

---

## 7. 风险与未决

1. **独立验证未执行**：本文件是后端自测证据；T-V15 需独立干净应用补丁并复跑测试、边界与故障替身，不得引用本文件自述作为通过结论。
2. **宿主接入未验证**：`dao-substrate` agent 模式与 P2 管理面的 Cordis/DSH 接线、异步事件与插件记录写入由 T-I19/T-I17 承接，目前通过 trait/纯函数测试验证核心语义。
3. **真实数据差分**：未在本沙箱运行 DSH 基线 T-I15 相关 spec 的 TS 对照（L1 差分）；差异项已在 §4 列明，需 T-V15 在具基线环境复核（特别是 `localeCompare` 排序、JSON 键序、随机 UUID 形状、宿主 middleware 行为）。
4. **P2 快照体积/性能**：未设数值性能门槛（按契约 Q7=B 仅有界断言：最多 3/4/16 子节点、256 决策/反馈、200 遗忘提议、触达预算/上限）；大规模状态文件的性能与压缩未评估。
5. **Windows、许可证最终确认、真实夹具缺失**：Windows 未实测（T-V30）；许可证白名单待用户最终确认；合成夹具复用 T-B02，缺少真实用户数据夹具。
