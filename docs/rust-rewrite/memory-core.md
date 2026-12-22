# T-I14 — 记忆核心（唤醒/召回/别名去重/工作记忆与摘要/工具契约骨架）

> **边界更新（2026-12-21）**：本文 T-I14 交付时点的“不引入 N-API”约束仅描述当时范围；
> 2026-12-21 按用户指令新增独立的 N-API 适配层 `crates/adapters/dao-napi`（核心仍为同步、无 tokio/sqlx）。
> 当前集成方式见 `napi-integration.md` 与 `build-and-release.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I14 记忆核心（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 基线链 | T-I10 骨架 → T-I11 账本 → T-I22 账本生命周期 → T-I12 冷索引（当前件 f67907e8…）→ T-I16 配置体系（修订件）→ T-L03 v3（`T-L03-ci-gate.patch`，019cea4b…；v3 已作废，当前门禁为 T-L03 v4 `8ea044d5…`）；**本行为 T-I14 阶段交付时快照，当前 8 成员发布链见 `license-provenance.md` 基线起点**（均以各 `deliveries/` 当前件为准） 【外部历史】 |
| 输入 | 历史非官方 TS 包快照 `packages/experimental/dao-memory`（`wake-event.ts`、`wake-scoring.ts`、`recall.ts`、`cold-block.ts`、`context-zones.ts`、`handoff.ts`、`pointer-section.ts`、`service.ts`、`source.ts`、`visibility.ts`、`wake-telemetry.ts`、`alias-labels.ts`、`alias-write.ts`、`alias-backfill.ts`、`working-memory.ts`、`working-memory-consolidation.ts`、`tool-specs.ts`、`tools.ts`、`p2-tools.ts`、`p2-terminal.ts`、`outbox.ts` 去重逻辑、`duplicate-clusters.ts`）、T-C01 契约基线、T-B02 合成夹具 |
| 唯一主交付物 | 可干净应用补丁 `T-I14-memory-core.patch`（交付副本 `deliveries/T-I14/T-I14-memory-core.patch`）；本文件 `docs/rust-rewrite/memory-core.md` 为行为/差异/验证说明 【外部历史】 |
| 变更范围（F-02） | **不只新增 crate**：新增 `crates/core/dao-memory/`（依赖 `dao-core`、`dao-config` 与基线已有的 `serde_json`；无新增外部依赖）与 `docs/rust-rewrite/memory-core.md`；并修改根 `Cargo.toml`（+1 行加入 workspace 成员）、`Cargo.lock`（+9 行新增 `dao-memory` 成员条目，无外部包版本变化）、`README.md`（+9/−6，合并 `dao-memory` 说明并保留 T-L03 的 SPDX 头门禁/许可证白名单/CI 门禁段落；F-02 裁定接受该 README 变更） |
| 结论 | 在 `dao-memory` 落地范围 1–5：唤醒/召回（分词、打分、别名退化、召回/冷块字节与条数上限、`assemble_context`、每阶段展开上限、热路径只读不写盘）、别名与去重（64/256 上限、规范化、行去重键与写入、回填、候选去重键/词面相似判重、别名向量接口与调用点）、工作记忆与摘要（条目录入/读取/淘汰、Timeline/Focus、`summaries/` 摘要生产与读取、保留期清理）、12 工具契约骨架（由 T-I24 实现注册，本卡不注册）、以及账本/冷检索/配置接缝；新增 48 个行为与边界测试，全工作区（各 deliveries 当前件）`215 passed / 0 failed / 1 ignored`（216 个用例）；不新增稳定错误码；`unsafe` 0；门禁四项全部 PASS |

---

## 1. 范围与边界

### 1.1 本卡实现

1. **唤醒与召回**
   - `terms_from_text` / `wake_event`：NFKC、小写、字母/数字词运行、Han 段相邻双字与单 Han 保留（`wake_event.rs`）；Han 判定直接复用 T-I12 公开的 `dao_core::cold::is_han`（Unicode 17.0 `Script=Han` 21 段 / 103351 码点，含 `U+16FE2..=16FE3`、`U+16FF0..=16FF6`、扩展 I `U+2EBF0..=2EE5D`、扩展 J `U+323B0..=33479`），本 crate 不复制第二份表。
   - `recency_score`、`term_overlap`、`score_candidate`、`combine_signals`、`wake`、`awakened_item`：时效下限 `MIN_RECENCY`、零信号否决、别名 kind 权重、共享 facet 折扣（`1 + log2(facets)`）、`degenerateFacets=4` 退化门槛、使用计数饱和提升（半饱和计数 5）、稳定排序与 `topK` 截断（`wake_scoring.rs`）。
   - 候选投影（`source.rs`）：`latest_wake_text`/`latest_user_text`（跳过 `dao-memory` 召回消息、工具结果按配置可选）、`preview_of_value`（32 字符含省略号，score/derived 不预览）、冲突键（score 按 knower 分轴）、`use` 白名单/禁用用途、facet-schema 可见性投影（`visibility.rs`）。
   - 有界渲染：`render_recall_block` / `validate_recall_block`（固定头与警告、`fact`/`measure`/`meta` 分区、score/derived 禁预览、meta 禁预览、标签清洗、UTF-8 字节上限默认 1024、条数默认 5、溢出优先丢预览再丢句柄）、`render_cold_block`/`cold_needed`/`dedupe_cold_hits`（默认 512 字节/3 条、score 分桶、按 `memoryId@revisionId` 与热召回去重）（`recall.rs`、`cold_block.rs`）。
   - `assemble_context`：P0–P4 分区、默认预算 800/2000/6000/4000/1500、稳定/易变标记、伪造标签中性化、整体超限按 P3→P2→P1→P0 裁剪且 P4 不重排、`render_handoff_payload`、`check_handoff_capabilities`、稳定指针段与 P1/P2 工具契约文本（`context.rs`，对照 `context-zones.ts`、`handoff.ts`、`pointer-section.ts`）。
   - 服务核心（`service.rs`）：`MemoryService` 的 `awaken`/`render`/`assemble`/`render_handoff`/`recall_step`、`DaoMemorySource`、`recall_with_gate`；`RecallGate` 实施 `maxRecallPerTurn`/`coldRecallPerTurn`、同一步去重与冷召回触发策略；`WakeTelemetry` 计数器与派生率（`telemetry.rs`）。
   - 每阶段展开预算：`ExpansionBudget`（默认上限 3，0 立即拒绝，负值不限，失败读取不占预算，阶段键 `sessionId\0stage`，最多跟踪 512 个阶段）（`tools.rs`）。
   - **热路径不写盘**：`LedgerSource` 只持有 `&Ledger`，仅调用只读 API；测试对文件账本在召回前后比对账本文件字节与目录条目并断言不变。
2. **别名与去重**
   - `alias_label_of`：trim、非空、≤64 UTF-16 码元、无控制字符（`alias-labels.ts`）。
   - `MAX_ALIAS_TEXT_CHARS=256` 与 `validate_alias_surface_text`：约束账本 `text`/`normalized` 上限（与 T-I11 账本一致）。
   - `candidate_alias_rows`：无 `lang` 不写；主体名/facet 名/备选别名；标签等于句柄则跳过；按 `facetKey\0kind\0normalized` 去重；每候选最多 6 行；保留原始表面文本与归一化键（`alias-write.ts`）。
   - `write_candidate_aliases`：经 `AliasWriteStore` 写入，只计被接受行；账本接缝将治理/容量/擦除拒绝映射为 `Ok(false)`（不致命）。
   - `parse_alias_proposal`、`valid_backfill_langs`、`backfill_facet_aliases`：严格回填协议、4 个别名上限、重复去重、按语言跳过已有名称、失败计数不中断、400 字符上下文（`alias-backfill.ts`）。
   - 去重键：`candidate_key` = `subjectId\0facetId\0candidateText(value)`、`candidate_text` 空白折叠+小写、`candidate_tokens` CJK 感知、`similarity` Jaccard、`duplicate`（exact/lexical）、`find_duplicate_clusters` 只读聚类与 canonical 推荐（`outbox.ts`、`duplicate-clusters.ts`）。
   - **别名向量**：`AliasVectorCache` 接口 + `NoopAliasVectorCache`；调用点 `cache_alias_vector`、`remove_alias_vector_on_retire`（归一化键）；具体文件缓存由 **T-I23** 实现，本卡不落地持久化。
3. **工作记忆与摘要**
   - 每 Session 文档：`working_memory_id` = `wm-<sha256(sessionId)>`，文档 `<hex>.json`，摘要 `summaries/<hex>.json`（`working-memory.ts`）。
   - 解析与校验：严格版本/字段/枚举/下界校验，错误消息与历史非官方 TS 包快照一致（含 T-B02 损坏样例的 4 类消息）；`document_to_json` 输出同名 camelCase 字段。
   - 观测与淘汰：直接用户消息（跳过 synthetic/recall/tool 来源）、assistant 最终结论（跳过含 tool-call 与 reasoning）、按 message id/seq 去重、pending 消息先记录并在事件到达后去重、按 `maxEntries`/`maxChars` 从最旧淘汰并在仅余一条时裁剪、`entryMaxChars` 裁剪、损坏文件隔离为 `.corrupt-<now>-...` 后重建、跨 Session/scope 身份拒绝。
   - Timeline/Focus：`timeline_snapshot_from_projection(_snapshot)` 解析与有界裁剪（活动树优先、报告按 end/start/id 降序、数量上限）；内容不变不重写；焦点按 subject 去重、条数上限与摘要裁剪；`seal`/`markConsolidated`/`suspend`/`setFocus` 状态转换与 revision 语义。
   - `render_working_memory`：固定头、Timeline 任务与最新报告、Focus、最近 3 条结论，UTF-8 字节上限，不输出原始用户转录。
   - `sweep`：仅清理超过 `retentionMs` 的 suspended/consolidated 文档（及对应 Summary）和无主的过期 Summary；不可解析文件保留并计数；`retentionMs=0` 不删。
   - 巩固：`build_working_memory_summary`（progress/openQuestions/blocked 任务/最近结论 8/用户请求 4/focusSubjects/sourceRefs 去重）；`write_summary` 原子写；`read_working_memory_summary` 完整读取；`WorkingMemoryService::consolidate` 封存、写 Summary、按 `maxCandidates` 排队结论候选（`dao-working-memory-v1` / `working-memory consolidation`）、按 `max2cCandidates` 从 Focus 当前 measure/score 生成确定性 2C 候选（`wm-2c-<digest>`、`rev-wm-2c-<digest>`）、`alreadyConsolidated` 幂等、入队失败保留 sealed 状态、写入后 mark consolidated。
4. **工具侧预留**
   - `all_twelve_tool_specs()`：7 个核心（`dao_memory_search/get/object/facets/remember/forget/trace`）+ 5 个 P2 展开（`expand_summary/evidence/evidence_segment/trajectory/related`）；描述、参数名、必填性、类型、能力映射（read/write/trace）逐项对照 `tool-specs.ts`、`tools.ts`、`p2-tools.ts` 与契约基线 §3.1。
   - `ToolSpec::to_json`（含 `additionalProperties:false`）、`validate_arguments`（拒绝未声明参数含 `scope`、缺必填与类型错误）、`ToolContract` 语义清单（含稳定错误码约束）、`render_text_output`。
   - `TOOL_IMPLEMENTATION_OWNER = "T-I24"`；**本卡不注册任何工具、不实现工具处理器**；`registration_deferred_to_t24` 明确返回 `MEMORY_DISABLED`。
5. **与既有模块接缝**
   - 账本：`LedgerSource` 实现 `SourceStore`（活跃根、擦除隐藏、liveness、活跃别名、facet-schema 投影）；`AliasWriteStore`/`AliasBackfillStore`/`WorkingMemoryCandidateStore`/`WorkingMemoryConsolidationStore` 全部走 `dao_core::ledger` 公开 API（`put_alias`、`enqueue`、`commit_revision`、`read_memory`、`list_aliases` 等），不直接写库、不绕过写治理/容量/擦除检查。
   - 冷检索：`search_cold`/`search_cold_block`/`cold_hits_to_block_hits` 调用 T-I12 `ColdService`；`ColdError::Disabled` → `MEMORY_COLD_SEARCH_DISABLED`，其余 → `MEMORY_COLD_SEARCH_FAILED`。
   - 配置：`MemoryCoreConfig::from_resolved_document` / `from_plugin_config` 只读取 T-I16 已解析的 `ResolvedConfigDocument`/`ResolvedPluginConfig`；默认值与边界对齐 T-C01 §5.1；`toolsEnabled=true` 缺 `scope` 拒绝；`working_memory_options()` 在路径为空或缺 scope 时返回 `None`。

### 1.2 明确不做（后续任务/不在本卡范围）

- **T-I23**：别名向量文件缓存（`alias-vector-index.ts`）的持久化实现；本卡只提供接口与调用点。
- **T-I24**：12 个工具的实际注册与处理器（含 search/get/object/facets/remember/forget/trace 与 P2 展开执行）；本卡只交付参数/语义契约骨架。
- **T-I15**：语义唤醒通道、embedding 客户端、P2 运行时/注意力/2C 树/梦、基底层与遗忘规划；本卡保留 `wake_semantic*`、`p2*`、`relationExpansion` 等配置读取但未实现相应执行逻辑。
- **T-I13**：旧数据迁移；**T-I17/T-I18/T-I19/T-I20**：sidecar/CLI/MCP/插件壳/UI。
- 未实现：`suffix.ts` 的 Session 区间抽取/对账（属抽取 worker）；`usage-counter.ts` 文件持久化（唤醒打分已支持外部计数提升接口）；`trace.ts` 影子诊断与 `admin.ts`/`index.ts` 管理/Remote/工作记忆加载钩子；Cordis 服务注册。
- 不改主仓库根、不合并；不引入 `tokio`/`sqlx`/N-API/YAML/JS 引擎；不写密钥、`.env*`、个人数据。

---

## 2. 代码结构与接口

| 文件 | 职责 |
|---|---|
| `src/lib.rs` | crate 入口、`#![forbid(unsafe_code)]`、公开导出 |
| `src/error.rs` | `MemoryError`/`MemoryErrorCode`（仅契约基线 §6.1 既有码）；`LedgerError`/`ColdError` 转换 |
| `src/types.rs` | `WakeEvent`/`CandidateFacet`/`AwakenedItem`/`WakeSignals`/`UsageBoost` 等 |
| `src/config.rs` | `MemoryCoreConfig` 从 T-I16 解析结果读取（默认值对齐 T-C01 §5.1） |
| `src/wake_event.rs` | `terms_from_text`、`wake_event`、Han 码点判定 |
| `src/wake_scoring.rs` | `recency_score`、`term_overlap`、`score_candidate`、`wake`、别名权重/退化 |
| `src/recall.rs` | `render_recall_block`、`validate_recall_block`、`safe_label` |
| `src/cold_block.rs` | `render_cold_block`、`cold_needed`、`dedupe_cold_hits` |
| `src/context.rs` | `assemble_context`、`render_handoff_payload`、稳定指针段/工具契约 |
| `src/visibility.rs` | facet-schema 可见性投影与探针后缀 |
| `src/telemetry.rs` | `WakeTelemetry` 与快照/派生率 |
| `src/source.rs` | `Message`/`SourceStore`/`SessionSource`/`project_candidates`/`preview_of_value` |
| `src/service.rs` | `MemoryService`、`RecallGate`、`DaoMemorySource` |
| `src/alias.rs` | 别名上限/规范化/候选行/回填/`AliasVectorCache` 接口与调用点 |
| `src/dedupe.rs` | 候选去重键/文本/相似度/重复判定/只读重复聚类 |
| `src/working_memory.rs` | 文档模型/解析/序列化/`WorkingMemoryManager`/渲染/清理/Summary 元数据 |
| `src/working_memory_consolidation.rs` | Summary 构建/读写、`WorkingMemoryService::consolidate`、2C 候选 |
| `src/tools.rs` | 12 工具契约骨架、`ExpansionBudget`、参数校验 |
| `src/seams.rs` | `LedgerSource`、账本 trait 适配、冷搜索与冷块映射 |

主要公开入口（详见 `src/lib.rs`）：

```rust
use dao_memory::{
    MemoryCoreConfig, MemoryService, LedgerSource, SessionSourceOptions,
    create_session_source, MemoryCoreConfig,
};
```

```rust
let loaded = dao_config::load_config_str(raw_json)?;
let config = MemoryCoreConfig::from_resolved_document(&loaded.document)?;
let source = LedgerSource::new(&ledger, now_ms);
let session_source = create_session_source(&source, SessionSourceOptions::new(scope.clone(), config.hot_limit));
let mut service = MemoryService::new(config, Some(scope), Some(WakeTelemetry::new()));
let trigger = session_source.wake(&step)?;
let items = service.awaken(&trigger);
let block = service.render(&items);
let context = service.assemble(&ContextAssemblyRequest {
    zones: ContextZones { p3: Some(vec![block]), ..Default::default() },
    ..Default::default()
});
```

工作记忆：

```rust
let options = config.working_memory_options().expect("path+scope configured");
let mut manager = WorkingMemoryManager::new(options);
let observed = manager.observe(&session, &pending_messages, timeline.as_ref())?;
let view = render_working_memory(&observed.document, 768);
let sweep = manager.sweep(Some(now_ms))?;
```

---

## 3. 错误码与待登记清单

**新增稳定错误码：0（无）。** 本卡未引入任何新格式/新能力码；所有对外错误均使用契约基线 §6.1 既有 `MEMORY_*` 码：

| 码 | 触发面 |
|---|---|
| `MEMORY_INPUT_INVALID` | 配置映射类型错误、工具参数非法、别名/工作记忆边界拒绝（工作记忆解析错误本身使用非稳定的 `WorkingMemoryError`，行为对应 TS `SyntaxError`/`TypeError`，不冒充 `MEMORY_*`） |
| `MEMORY_NOT_FOUND` | 工作记忆文档/摘要缺失、账本读不到、展开目标不存在 |
| `MEMORY_CONFLICT` | 巩固状态冲突、账本并发冲突 |
| `MEMORY_DISABLED` | 工具注册占位、源/能力不可用场景 |
| `MEMORY_CAPACITY_EXCEEDED` / `MEMORY_QUEUE_FULL` | 经账本接缝透传 |
| `MEMORY_EXPANSION_LIMIT` | 每阶段展开次数达到上限 |
| `MEMORY_EXPANSION_INVALID` / `MEMORY_NODE_UNGROUNDED` | 工具语义契约中约定（由 T-I24 实现时发射） |
| `MEMORY_EVIDENCE_UNAVAILABLE` / `MEMORY_TRACE_UNAVAILABLE` | 工具语义契约中约定 |
| `MEMORY_COLD_SEARCH_DISABLED` | T-I12 `ColdError::Disabled` 映射 |
| `MEMORY_COLD_SEARCH_FAILED` | 其余冷检索失败映射 |
| `MEMORY_SCOPE_DENIED` | 经账本错误映射/工具语义契约 |
| `MEMORY_STORE_QUARANTINED` | 回填列表拒绝、工作记忆文件读写错误（映射） |
| `MEMORY_ERROR` | 账本里不属上表语义码的透传（如 purge 不完整/格式版本相关在记忆层不直接分支） |

**待登记清单（新码）：空。** 若后续 T-I23/T-I24 需要新码，须按契约基线 §6.6 新格式/新能力新增口径单列登记，不得塞入旧 40 个 `MEMORY_*`。

---

## 4. 与历史非官方 TS 包快照的已知差异（为何仍等价）

| 主题 | 历史非官方 TS 包快照 | Rust 实现 | 等价性与影响 |
|---|---|---|---|
| 同步/异步 | Promise + Cordis 插件 | 同步 API、`&mut self` 串行；无 Cordis | 核心循环行为等价；宿主/并发壳由 T-I17/T-I19 承接 |
| Unicode Han 判定 | `/\p{Script=Han}/u`（Unicode 17.0） | 直接复用 T-I12 已公开的 `dao_core::cold::is_han`（唯一事实表：21 段 / 103351 码点，含扩展 I/J 与 `U+16FE2..=16FE3`、`U+16FF0..=16FF6`）；本 crate 不另存码点区间表、不复制第二份表 | 与历史非官方 TS 包快照 `\p{Script=Han}` 及 T-I12 分词器完全一致（F-01 已修复）；扩展 I/J 多字文本正确按相邻双字分词与匹配 |
| 词运行字符 | `[\p{L}\p{N}]` | `char::is_alphabetic() || char::is_numeric()` | 常规字母/数字/全角一致；Unicode 类别边界（如个别组合标记）可能差异 |
| UTF-16 截断/清洗 | JS `slice` 可切出孤立代理对 | `dao_core::cold` 的 `utf16_prefix` 不拆代理对 | ASCII/BMP/CJK 逐字等价；仅极端 astral 边界不同 |
| JSON 键顺序 | `JSON.stringify` 插入顺序 | `serde_json::Map`（BTreeMap）字典序 | 解析后的 JSON 值/字段语义等价；工作记忆/摘要/候选去重文本对非 text 值的 JSON 文本可能键序不同（去重键仅内部一致，不对外暴露） |
| 工作记忆解析错误 | 抛 `SyntaxError`/`TypeError` | `WorkingMemoryError{kind: Parse/Type/Io/Identity}` | 错误类别与关键消息与历史非官方 TS 包快照对齐（T-B02 损坏样例文案实测一致）；不伪造 `MEMORY_*` 码 |
| 临时/隔离文件名 | `randomUUID()` | pid + 原子计数 | 命名不属契约；隔离文件确实存在且保留原内容 |
| 2C 巩固候选 | `readObjectVector` 重建完整轨道/历史/分布 | 从 `read_object` 当前 revision 直接派生 measure/score 候选 | 常见当前值场景字段、确定性 ID、sourceRef、幂等与测试向量一致；多 knower 轨道分布/历史重放未在本卡重建（Focus 当前切片路径已覆盖） |
| 别名向量缓存 | `AliasVectorIndex` 文件读写 | `AliasVectorCache` trait + 调用点 + Noop | 接口/调用点等价，持久化归 T-I23（任务明确分工） |
| 工具注册 | Cordis `defineTool` 注册 7+P2 5 | 仅 `ToolSpec`/`ToolContract`/参数校验骨架 | 任务明确要求本卡不抢注册，注册与处理器归 T-I24 |
| 工具输出/处理器 | 文本格式化、冷/证据展开、capability 守卫 | 仅契约骨架与稳定文本/错误码约束常量 | 由 T-I24 实现，不改变本卡等价范围 |
| 遥测/警告文本 | 同左 | 固定字符串逐字复制 | 逐字一致 |
| `safeLabel`/`safeToken` 截断 | UTF-16 64 码元 | `utf16_prefix(64)` 不拆代理对 | 常规一致 |

**行为等价基线**：所有与本卡范围相关的常量（`MAX_RECALL_BYTES=1024`、`MAX_COLD_BYTES=512`、`MAX_COLD_ITEMS=3`、`MAX_LABEL_CHARS=64`、`MAX_ALIAS_LABEL_CHARS=64`、`MAX_ALIAS_TEXT_CHARS=256`、`MAX_ALIAS_ROWS_PER_CANDIDATE=6`、`DEFAULT_HALF_LIFE_MS=30d`、`MIN_RECENCY=2^-32`、`DEFAULT_ALIAS_WEIGHTS`、`USAGE_BOOST_HALF_COUNT=5`、`CONTEXT_ZONE_BUDGETS`、`P3=4000`、`DAO_POINTER_ORDER=20`）与固定文本逐项对齐历史非官方 TS 包快照。

---

## 5. 与 T-B02 合成夹具的对接

- **账本夹具**：`ledger/ledger-v12-natural.json` 写入内存/文件 `Ledger` 后，经 `LedgerSource` 读取活跃根并过滤 candidate/review；活跃别名（`书桌` 主体级、`颜色`/`colour` facet 级）投影到候选；`SessionSource` 用中文文本 `"桌子的颜色是什么"` 唤醒并渲染召回；facet-schema 版本投影与擦除规则生效；文件账本热路径前后字节与目录条目不变。
- **冷索引夹具**：复制 `cold/cold-natural.sqlite` 到临时目录，经 T-I12 `ColdService` 检索 `"black"`，命中 `mem:rev-desk-color-1`（`not-session`）与 `evt:session-synth-alpha:0`（`unavailable`），`generation=3`、`total=2`；经 `cold_hits_to_block_hits`/`render_cold_block` 渲染为 `mem-desk-color@rev-desk-color-1 ...` 与 `session-synth-alpha#0 user/message`；与热命中按 `memoryId@revisionId` 去重后只剩会话命中；`corrupted/cold/truncated-file.sqlite` 映射 `MEMORY_COLD_SEARCH_FAILED`，`openAt=Never` 映射 `MEMORY_COLD_SEARCH_DISABLED`。
- **工作记忆/摘要夹具**：`working-memory/natural` 与 `boundary` 的文档/摘要全部解析通过并断言字段；`corrupted/working-memory` 的 5 个文档与 4 个摘要样例按参照消息拒绝/计数；`version-2-tolerated.json` 元数据读取成功（与参照“不校验 version”一致）。
- 夹具通过 `DAO_SYNTHETIC_FIXTURES` 或共享交付路径解析（见 `tests/common/mod.rs`），只读不改写夹具。

---

## 6. 测试与门禁证据

### 6.1 新增测试（`cargo test -p dao-memory`，48 个用例，0 ignored）

| 测试文件 | 用例数 | 覆盖 |
|---|---:|---|
| `tests/wake_recall.rs` | 13 | 分词/事件、**F-01 Han 表复用断言（`U+16FE2..=16FE3`、`U+16FF0..=16FF6`、扩展 I `U+2EBF0..=2EE5D`、扩展 J `U+323B0..=33479`、常见 CJK 与边界非 Han；扩展 I/J 三字词相邻双字分词）**、时效/覆盖率/信号合并、排序/下限/topK/窗口/冲突/knower/来源、别名权重/退化/共享/对象侧、使用计数提升与平局、遥测、召回块渲染与校验/预算/转义、冷块渲染/去重/预算、上下文装配/裁剪/伪造标签/指针段、展开预算（含 512 阶段 LRU、0/负上限、失败不占预算）、轮次闸门 |
| `tests/alias_dedupe.rs` | 7 | 64/256 边界与控制字符、候选别名行（语言缺失/跳过句柄/归一化去重/6 行上限/保留表面文本）、写入计数、别名向量接口调用点、回填协议/跳过/失败/拒绝/限流、候选键/文本/相似度/重复判定/重复聚类 |
| `tests/working_memory.rs` | 16 | 路径/SHA-256 对齐夹具、自然/边界文档与摘要解析、9 类损坏夹具拒绝消息、观测/去重/不变不重写/pending 去重、缺失与损坏隔离重建、条数与字符淘汰、结论抽取（跳过工具调用/reasoning）、Timeline 裁剪/不变检测、Focus 有界/去重/状态、渲染预算与不泄露用户转录、身份拒绝、Summary 构建与字段、巩固幂等/入队失败保留 sealed/无文档、保留期清理与孤儿 Summary、Focus 2C 候选派生 |
| `tests/tools_contract.rs` | 1 | 12 工具名称/顺序/描述前缀/必填参数/能力映射/JSON Schema/参数校验（含 scope 拒绝）/语义清单/未注册占位 |
| `tests/seams_integration.rs` | 5 | T-B02 账本→源→唤醒→渲染→热路径不写盘、擦除与可见性隐藏、别名写入/回填经账本治理、巩固入队/提交走账本、T-B02 冷夹具检索→冷块→去重与错误映射、T-I16 配置文档读取/默认值/缺 scope 拒绝/未知字段拒绝 |
| `tests/source_visibility_telemetry.rs` | 6 | 预览形状/省略号/32 上限、冲突与并行 score 分轴、消息选择/召回跳过/工具开关、作用域与 hotLimit 读取、use 过滤、可见性投影与查询失败 fail-closed、可见性探针后缀、遥测计数与派生率 |

### 6.2 全工作区真实输出（2026-12-20，Linux x86_64）

```text
$ cargo check --workspace --all-targets --locked     # exit 0
$ cargo test --workspace --locked                    # exit 0
（分组：dao-config 60（含当前件 `tests/error_codes.rs` 2）、dao-core 104 passed + 1 ignored（含当前件 `cold_tokenize_bm25.rs` 18）、dao-memory 47、
 dao-ipc-protocol 1、dao-plugin-sidecar 1、dao-standalone 1）
合计：215 passed / 0 failed / 1 ignored（216 个用例）
```

忽略项说明：唯一 `ignored` 为 T-I11 基线 `tests/ledger_concurrency.rs::crash_child_helper` 子进程辅助测试（仅由父测试以 `--ignored` 拉起），本卡未修改。

门禁（证据文件见 `evidence/`）： 【外部历史】

```text
$ python3 scripts/check-deps.py
TARGET=x86_64-unknown-linux-gnu
workspace_members=6
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 6/6)
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier2_external_total=31 (limit=60 conservative reference) PASS
tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
forbidden_dependencies=none (tokio/sqlx/napi/napi-derive) PASS
dependency_rust_version_compat=OK (all 31 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS

$ bash scripts/check-unsafe.sh
crates_checked=6
forbid_unsafe_code=OK (6/6 crate roots)
unsafe_token_occurrences=0
RESULT=PASS

$ python3 scripts/check-spdx-headers.py
excluded=tests/fixtures/,target/
header_lines=first 5
scanned_files=94
spdx_header_files=OK (94/94)
RESULT=PASS

$ python3 scripts/check-license-policy.py
all_package_licenses_allowed=OK (37 packages)
target_graph=x86_64-unknown-linux-gnu cargo_metadata=OK
target_graph=x86_64-pc-windows-msvc cargo_metadata=OK
RESULT=PASS

$ bash scripts/test-license-policy.sh                   # 负向样例拒绝 + MIT 正对照通过，exit 0

$ cargo deny check advisories bans licenses sources  # exit 0
advisories ok, bans ok, licenses ok, sources ok

$ cargo audit                                        # exit 0
Scanning Cargo.lock for vulnerabilities (37 crate dependencies)
（0 vulnerabilities；37 = 6 工作区成员 + 31 外部包）
```

环境说明：本沙箱无系统 `gcc`，使用预装 `python-zig 0.16` 包装为 `CC/AR` 以编译 `rusqlite` bundled SQLite（仅环境适配，不写入仓库）；Rust 1.100.1。

### 6.3 依赖、许可与锁文件

- 新 crate `dao-memory` 的运行时依赖：`dao-core`、`dao-config`（工作区内部路径依赖）+ `serde_json = "1.0.157"`（MIT OR Apache-2.0；已在基线链 `Cargo.lock` 中，用于工作记忆/摘要 JSON 与工具参数契约，无需自实现 JSON 解析）。**未新增任何外部 crate 或外部版本**。
- workspace 直接第三方运行时依赖仍为 3（`rusqlite`、`serde_json`、`unicode-normalization`），tier1/tier3 仍 16，tier2 仍 31（**T-I14 阶段快照；当前 8 成员基线 tier2=60，见 `workspace-skeleton.md` §5**）；`cargo audit` 扫描包数由 35 变为 37 仅因新增工作区成员 `dao-config`（T-I16 已有）与 `dao-memory`；`cargo deny` 四类通过；许可证白名单按 T-L03 门禁（交付时为 v3，v3 已作废；当前为 T-L03 v4；7 项 SPDX 白名单 + copyleft 拒绝族）校验通过，最终清单仍待用户确认。
- **Cargo.lock 变更**：仅新增 `[[package]] name = "dao-memory"` 条目（依赖 `dao-config`、`dao-core`、`serde_json`），无外部包版本变化；补丁包含该 lock 变更，回滚时随补丁恢复。
- **README 变更（F-02）**：相对 T-L03 基线（交付时为 v3，v3 已作废）`+9/−6`；保留 T-L03 的 SPDX 头门禁、许可证白名单、负向样例与 CI 门禁段落，并合入 `dao-memory` crate、`memory-core.md` 与任务落点说明。
- 所有新增源文件（含测试）首行均含 `SPDX-License-Identifier: MIT` 与 `Copyright (c) 2026 DSH-DAO`，已通过 T-L03 `scripts/check-spdx-headers.py` 动态门禁（94/94）。

---

## 7. 手工步骤

### 7.1 应用补丁（按基线链顺序，主仓库根只读）

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-t14 && mkdir -p <历史工作区>/dsh-dao-rust-t14
cd <历史工作区>/dsh-dao-rust-t14
git init -q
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
```

反向校验（在应用后的干净目录）：

```bash
git apply --check -R "$DELIVERY/T-I14/T-I14-memory-core.patch"
```

### 7.2 验证命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test -p dao-memory --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny check advisories bans licenses sources
cargo audit
```

期望：check/test 退出 0（全工作区 215 passed / 0 failed / 1 ignored；`dao-memory` 48 passed）；deps `direct=3 / tier1=16 / tier2=31 / tier3=16 MATCH / RESULT=PASS`；unsafe `6/6 crate roots`、token 0、`RESULT=PASS`；deny 四类 ok；audit 0 漏洞。

### 7.3 回滚

```bash
git apply -R "$DELIVERY/T-I14/T-I14-memory-core.patch"
```

或丢弃干净验证目录；不修改主仓库根与既有交付物。

---

## 8. 风险与遗留

1. **工具注册/处理器未实现**：12 工具仅参数与语义契约骨架，`registration_deferred_to_t24` 明确返回 `MEMORY_DISABLED`；真实行为待 T-I24 与 T-V24/V14 验证。
2. **别名向量持久化未实现**：`AliasVectorCache` 接口/调用点已就位，文件缓存与向量空间校验由 T-I23 承接。
3. **2C 巩固简化**：Focus 当前值派生 measure/score 候选已覆盖；完整 `object-vector.ts` 轨道历史/多 knower 分布/重放未在本卡重建（属后续 T-I15/对象向量任务）。
4. **语义唤醒/P2/embedding 配置字段仅解析**：`wakeSemantic*`、`p2*`、`relationExpansion` 等从配置读取但执行逻辑未实现，由 T-I15 承接。
5. **Unicode/截断边界**：Han 判定已改为复用 T-I12 `dao_core::cold::is_han` 单表（F-01 修复，单一事实表）；剩余差异为 UTF-16 截断不拆代理对、JSON 键序与 JS 不同；已在 §4 逐项披露，常规 BMP/ASCII/CJK 等价。
6. **无 DSH 基线差分**：本卡自建行为测试依据历史非官方 TS 包快照源码与 spec 断言；L1 差分需 T-V14 在具 DSH 基线环境独立执行。
7. **Windows 未实测**：工作记忆文件 rename/清理与路径行为仅 Linux 验证；跨平台实测归 T-V30。许可证白名单仍待用户确认。
