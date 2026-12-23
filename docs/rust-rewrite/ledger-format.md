# T-I11 — SQLite 新格式账本（formatVersion = 1）规范与实现说明

> **状态标注：历史快照 / 已被取代（GOV-04/GOV-05 治理标注，2026-12-23）**
> 本文是 2026-12-20 T-I11 阶段冻结快照，文中 8 成员 / 68 包（60 外部）/ 依赖上限 60 / “无 `napi`”约束 / Windows 未实测等均为当时口径，已被 2026-12-21 N-API 集成与后续提交取代；历史结论原文保留不改写。当前权威来源：`docs/rust-rewrite/workspace-skeleton.md`（10 成员 / 87 包 = 10 工作区 + 77 外部 / 外部上限 80 / `deny.toml` 仅禁 `tokio`、`sqlx` / CI `linux-x64`+`windows-x64`）、`SECURITY.md`、`.github/workflows/ci.yml`、`docs/rust-rewrite/napi-integration.md`（2026-12-22 Windows x64 验证记录）与最新 CI run 原始输出。**当前测试数以 CI run 原始输出为唯一事实源**；本文内测试数（T-I11 基线 23 用例 / 22 passed / 0 failed / 1 ignored 等）为 2026-12-20 T-I11 阶段历史值，无对应 CI run 原始输出，属未锚定历史值。

| 项 | 值 |
|---|---|
| 任务卡 | T-I11 — SQLite 新格式账本（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 前置输入 | T-I10 工作区骨架（`docs/deliveries/T-I10/`）、T-C01 契约基线（`docs/deliveries/T-C01/contract-baseline.md`）、历史非官方 TS 包快照 `dao-memory-store/src/{contracts,domain,governance,alias,memory-store}.ts` 与 `dao-memory-cold/src/sqlite-store.ts`、T-B02 合成夹具（`deliveries/T-B02/rust-rewrite-synthetic/`）、T-B01 环境基线 【外部历史】 |
| 唯一主交付物 | 可干净应用补丁 `T-I11-sqlite-ledger.patch`（基于 T-I10 骨架增量）+ 本文件 `docs/rust-rewrite/ledger-format.md` |
| 结论 | Q3=B：**定义新格式、不做旧格式原地读取**。`dao-core::ledger` 以 SQLite 单库六表（+ `ledger_meta`）实现 `dao_memory_store` v12 语义；显式格式版本校验、单连接串行 `BEGIN IMMEDIATE` 事务、WAL/busy_timeout/synchronous 对齐冷库 `sqlite-store.ts`；测试：T-I11 基线层 **23 用例（22 passed / 0 failed / 1 ignored；2026-12-20 T-I11 阶段历史值，未锚定历史值）**；本文档为 T-I11 阶段冻结快照，后续状态见 `ledger-lifecycle.md`；补丁可在 T-I10 骨架之上干净应用。**G18-02 同步**：§1.1/§6.3/§7/§8.2 的依赖与许可证计数已按当前 8 成员基线（根提交 `6be44566bb9477b7ea39241e0722de756df6cfe6`）重新核对；易变计数以 CI 输出为准；§7 已补全为 60 个外部包明细快照（机器权威为 `Cargo.lock` + CI 输出） |

---

## 1. 范围与边界

### 1.1 本卡实现

1. 新格式 SQLite 单库事务账本：`roots`、`revisions`、`ingest`、`erasure_rules`、`facet_schemas`、`aliases` 六表 + `ledger_meta` 格式元数据表。
2. 字段实名、必填性、枚举、长度上限与嵌套对象约束严格对照 `dao-memory-store/src/contracts.ts`（含 ingest candidate `aliases` 元素 ≤64、最多 4 个；alias 记录 `text/normalized` ≤256 等）。
3. 显式格式版本字段 `formatVersion`（当前 `1`）与 `domainVersion`（`12`），并校验 `PRAGMA user_version`；版本不匹配返回稳定错误码 `LEDGER_FORMAT_VERSION_UNSUPPORTED`，不静默接受。
4. 事务与并发：单连接串行化写操作（写 API 需 `&mut self`）；`BEGIN IMMEDIATE`；文件型 `journal_mode=WAL`、`synchronous=NORMAL`、`busy_timeout=5000`、`foreign_keys=ON`；`SQLITE_BUSY` 重试；`commit_revision` 的 revision 插入与 root head 更新同事务原子提交。
5. 手写稳定错误码枚举（`LedgerErrorCode`）与治理拒绝码枚举（`ViolationCode`）；只实现本卡可达项，其余逐条列为未实现（后续任务）。
6. 测试：T-B02 v9–v12 natural/boundary 八个账本夹具数据驱动回环；损坏样例多断言具体错误码；长度上限（aliases 64 合法、65 拒绝）；重复键；外键/引用完整性；并发写重试；崩溃中断恢复（临时文件 + 子进程未提交事务）。
7. `cargo deny` / `cargo audit` 0 错误；无 `unsafe`；无 `tokio`/`sqlx`/`napi`；依赖预算按 T-G11-08 三档口径（默认 `TARGET=x86_64-unknown-linux-gnu`）。**当时硬约束**：默认运行时直接依赖 ≤10、启用 embedding/TLS 时直接依赖 ≤14、传递依赖 ≤60（已被外部 ≤80 取代，见 §7 当前口径说明）。**历史 8 成员基线实测（根提交 `6be4456`；已被当前 10 成员 / 87 包取代；易变计数以 CI 输出为准）**：`Cargo.lock` 68 包 = 8 工作区 + 60 外部；第三方直接依赖 3（`--all-features` 为 5，≤14）；tier1 硬预算（判定用）direct=3、external=16 ≤60；tier2 全量审计 lock 外部=60 ≤60；tier3 实际编译复核=16（与 tier1 MATCH）；`--all-features` tier1 external=29、tier3=29 MATCH；未过滤默认特性 metadata normal=26 仅解释差额不作判定；新增依赖登记于 `docs/rust-rewrite/workspace-skeleton.md` §5.2 与本文件 §7（60 包全量明细快照）。

### 1.2 明确不做（后续任务）

- **不做旧格式原地读取**：不解析旧 `per-record` / JSON 逻辑表落盘介质；旧数据迁移是 T-I13 独立任务（本卡只保证格式与读写语义可验证、可迁移）。
- 不实现迁移工具/导入 CLI、不实现业务工具/Remote、不改 UI。
- 不预判分页缺陷与 `reject`/`rebuildVectorIndex` 两项待裁定事项。
- 不实现回忆/检索/BM25/冷库/p2/embedding/协议/CLI/sidecar/UI 等后续任务能力。

---

## 2. 格式版本与 domain v12 语义映射

### 2.1 显式版本字段

格式版本独立于 `dao_memory_store` domain v12，物理上存于 `ledger_meta` 单行表，并同步写入 `PRAGMA user_version`：

```sql
CREATE TABLE ledger_meta (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    formatVersion INTEGER NOT NULL,
    domainVersion INTEGER NOT NULL
);
-- 新库初始化写入 (1, 1, 12)，并设置 PRAGMA user_version = 1
```

| 字段 | 含义 | 当前值 | 不匹配行为 |
|---|---|---:|---|
| `ledger_meta.formatVersion` | SQLite 账本物理/事务格式版本 | `1` | 打开失败，返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| `ledger_meta.domainVersion` | 本格式承载的记录契约语义版本（`dao_memory_store` v12） | `12` | 打开失败，返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| `PRAGMA user_version` | 外部可观察的格式版本镜像 | `1`（0 视为未设置） | 非 0 且 ≠1 时打开失败，返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED` |

打开规则（`Ledger::open*` → `configure` / `initialize`）：

1. 先执行 `PRAGMA busy_timeout`、`PRAGMA synchronous = NORMAL`、`PRAGMA foreign_keys = ON`；文件型数据库再置 `PRAGMA journal_mode = WAL`；随后执行 `PRAGMA quick_check(1)`，非 `ok` 映射为 `MEMORY_STORE_QUARANTINED`。
2. 若 `ledger_meta` 存在：读取 `(formatVersion, domainVersion)`，不匹配即拒绝；校验 `PRAGMA user_version`（0 或 1 允许，其他拒绝）；校验七张必需表存在，缺表返回 `MEMORY_STORE_QUARANTINED`。
3. 若 `ledger_meta` 不存在且数据库已有任意用户表或 `user_version != 0`：拒绝并返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED`，绝不把非账本库当新库接管。
4. 若为空库/0 字节文件/内存库：在 `BEGIN IMMEDIATE` 事务内创建全部 DDL、写入 `ledger_meta(1,1,12)`、设置 `user_version=1`，提交。

### 2.2 与 domain v12 语义的映射

`formatVersion = 1` 直接承载 `domain.ts` 的 `daoMemoryDomainSpec`（`name = dao_memory_store`, `version = 12`, `compatibleVersions = [11,10,9]`, 六张表）的记录契约：

| 旧 domain 语义 | 新格式承载方式 |
|---|---|
| v9：revision 增加可选 `evidenceSnapshot` / `tags` | `revisions.evidenceSnapshot` / `revisions.tags`（可空；tags JSON 数组 ≤8、元素 ≤32；Rust 全量校验） |
| v10：新增 `aliases` 表 | 物理 `aliases` 表，身份键 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang), kind, normalized)` |
| v11：根状态新增 `review` | `roots.status` CHECK 枚举包含 `review` |
| v12：revision/candidate 可选 `objectType`；facet 可见性投影字段 | `revisions.objectType`、`ingest.candidate/candidates` 内 `objectType`；`facet_schemas` 的 `visibilityLayer`/`defaultVisible`/`sensitivity`/`unit` |
| v9–v11 旧介质不重写读取 | **不支持原地读取**（Q3=B）；旧数据由 T-I13 迁移为 `formatVersion = 1` 新库。本卡测试将 v9–v12 逻辑表夹具经契约模型写入新库验证读写语义可迁移 |

字段名、枚举、必填/可选、长度上限来自历史非官方 TS 包快照 `contracts.ts`（schema 权威）与 T-C01 §4.1/§5.2；嵌套对象在 SQLite 中以 JSON 文本列保存并通过 `json_valid` 约束，同时在 Rust 读/写两个方向按契约全量校验（`from_json`/`to_json` 往返校验）。

---

## 3. 表结构与约束

DDL 位于 `crates/core/dao-core/src/ledger/schema.rs`（`SCHEMA_SQL`）。物理共七张表：六张业务表 + `ledger_meta`。所有标量字段为实名首列，枚举/长度/非负/正数使用 SQLite `CHECK`；复杂嵌套结构保留契约 JSON 形状。

### 3.1 六表与键

| 表 | 主键/唯一键 | 关键外键/触发器 | 对应契约 |
|---|---|---|---|
| `roots` | `PRIMARY KEY (tenantId, workspaceId, ownerId, memoryId)` | `headRevisionId REFERENCES revisions(revisionId) DEFERRABLE INITIALLY DEFERRED`；删除 root 时若仍有 revision 由触发器 `roots_block_delete_with_revisions` 拒绝 | `rootRecordSchema`（9 字段） |
| `revisions` | `PRIMARY KEY (revisionId)` | `supersedesRevisionId REFERENCES revisions(revisionId) DEFERRABLE INITIALLY DEFERRED`；`revisions_require_root` 触发器要求 `memoryId` 对应 root 已存在 | `revisionRecordSchema`（41 字段） |
| `ingest` | `PRIMARY KEY (operationId)` | 无跨表 FK | `ingestRecordSchema`（14 字段）+ `ingestCandidateSchema` + `dedupe` |
| `erasure_rules` | `PRIMARY KEY (targetType, targetId)`（对齐 `erasureKey`） | 无 | `erasureRuleSchema`（5 字段） |
| `facet_schemas` | `PRIMARY KEY (objectType, facetId, version)`（对齐 `facetSchemaKey`） | 无 | `facetSchemaRecordSchema`（8 字段） |
| `aliases` | `PRIMARY KEY (tenantId, workspaceId, ownerId, subjectKey, facetKey, lang, kind, normalized)` + 唯一索引 `aliases_identity(..., lower(lang), ...)`（对齐 `aliasKey` 的 `lang.toLowerCase()`） | 无 | `aliasRecordSchema`（14 字段） |

### 3.2 字段级约束摘要

- **roots**：`memoryId/tenantId/workspaceId/ownerId/headRevisionId` 非空；`generation ≥ 1`；`schemaVersion ≥ 1`；`status ∈ {candidate, review, active, superseded, retracted, deleted}`；`erasureReceipt` 可空字符串。
- **revisions**：**必填字段**：`revisionId/memoryId` 非空；`generation/schemaVersion ≥ 1`；`kind ∈ {observation, measure, score, claim, stance, episodeRef, procedureRef, derived}`；`authority ∈ {authoritative, inferred, derived}`；`value` 为 JSON 对象（`FacetValue` 判别联合：text ≤4096 / number+unit 1..64 / boolean / enum 1..128 / ref 1..512）；`subjectId/facetId` 1..128；`sourceRefs` 非空 JSON 数组且元素非空；`observedAt/recordedAt ≥ 0`；`changeReason` 1..256；`contentHash` 非空。**可选字段**（JSON 缺省/列为 NULL；显式 `null` 不被接受）：`objectType/space`（可空 1..128）；`knower`/`observer`（可空 JSON 对象 `Knower`）；`producer` 1..128、`producerVersion` 1..64；`derivation`（需 `derivedFrom` 数组至少 1 项且每项 1..256、`derivator` 1..128、`derivatorVersion` 1..64）；`comparabilityKey` 1..128；`fusionPolicyVersion/scaleVersion` 1..64；`computedAt/validFrom/validTo/expiresAt ≥ 0`；`relationType ∈ {supplement, supersede, contradict, derive}`；`relationRefs` 字符串数组（元素 1..256）；`supersedesRevisionId` 字符串；`confidence`（`value∈[0,1]` + `method` 1..128）；`allowedUses/forbiddenUses` 枚举数组；`retentionClass ∈ {session, short, long, permanent}`；`erasureRuleId` 1..128；`tags` 数组 0..=8 项且元素 1..32（`Some([])` 与 NULL/缺省可区分）；`evidenceSnapshot`（`{text:1..4096, capturedAt:≥0}`）；`sources/minorityViews` 为 `measureSource` 数组（`sourceSeqs` 若存在 1..64 项且非负）；`disagreement{ present, spread?:≥0 }`。
- **ingest**：**必填字段**：`operationId/tenantId/sourceRef/extractorVersion` 非空；`changeReason` 1..256；`status ∈ {pending, leased, extracted, candidate, committed, review, retry_wait, dead_lettered}`；`attempt ≥ 0`。**可选字段**（契约 `.optional()`；JSON 缺省/列为 NULL，显式 `null` 不被接受）：`candidate`（可空嵌套候选对象）；`candidates`（可空数组，≤8 个候选）；`dedupe`（可空对象 `{canonicalMemoryId:非空, at:≥0}`）；`leaseUntil`（可空 ≥0）；`nextAttemptAt`（可空 ≥0）；`resultRevisionId`（可空字符串，允许空串）；`error`（可空字符串，≤512）。候选必填 `subjectId/facetId` 1..128、`body` 1..4096；候选可选 `objectType/space` 1..128、`subjectLabel/facetLabel` 1..64、`lang` 1..35、**`aliases` 数组最多 4 个且每个 1..64**。
- **erasure_rules**：`ruleId` 非空；`targetType ∈ {memory, sourceFingerprint, scope}`；`targetId` 非空；`reason` ≤256（允许空串）；`createdAt ≥ 0`。
- **facet_schemas**：`objectType/facetId` 1..128；`dataType ∈ {text, number, boolean, enum, ref}`；`unit` 可空 ≤64；`sensitivity ∈ {public, internal, sensitive}`；`visibilityLayer ∈ {default, probe, unknown}`；`defaultVisible` 布尔；`version ≥ 1`。
- **aliases**：scope 字段非空；`subjectKey` 1..128；`facetKey` ≤128（允许空串）；`text` 1..256；`lang` 1..35（并做 BCP-47 子集治理校验）；`kind ∈ {pref, alt, hidden, translit}`；`normalized` 1..256；`sourceRef` 非空；`changeReason` 1..256；`status ∈ {candidate, active, retired}`；`createdAt/retiredAt ≥ 0`。

字符长度按 JS UTF-16 码元计数（与 zod `.max/.min` 一致）；SQLite `CHECK (length(...))` 作为数据库侧兜底。

### 3.3 引用完整性、重复键与损坏检测

- **引用完整性**：root 的 `headRevisionId` 与 revision 的 `supersedesRevisionId` 使用延迟外键；revision 插入触发器要求 root 已存在。除唯一/主键冲突映射为 `MEMORY_CONFLICT` 外，其余约束/FK/触发器失败统一映射为 `MEMORY_INPUT_INVALID`。
- **重复键**：`revisions` / `roots` / `ingest` / `erasure_rules` / `facet_schemas` 的批量插入或 `commit_revision` 重复 `revisionId` 返回 `MEMORY_CONFLICT`；domain 写入 API 的幂等替换语义（`put_alias`、`apply_erasure`、`put_facet_schema`、`put_ingest`）使用 upsert 并保持契约行为（重复 alias 身份替换而不重复行）。
- **损坏检测**：打开时 `PRAGMA quick_check(1)`；每张表读取时用 `from_json` 重新校验整条记录；任一失败映射 `MEMORY_STORE_QUARANTINED`，不跳过、不返回空记录、不部分修复。dangling head 在 `read_memory` 返回 `MEMORY_STORE_QUARANTINED`，同库其他记录仍可读（隔离而非清空全库）。

---

## 4. 事务模型与并发

### 4.1 PRAGMA（对齐 `dao-memory-cold/src/sqlite-store.ts`）

| PRAGMA | 值 | 说明 |
|---|---|---|
| `journal_mode` | `WAL`（仅文件型；内存库跳过） | 并发读性能；与冷库一致 |
| `synchronous` | `NORMAL`（`=1`） | 与冷库一致 |
| `busy_timeout` | `5000` ms（默认，可由 `LedgerOptions` 覆盖） | 与冷库 `BUSY_TIMEOUT_MS = 5_000` 一致 |
| `foreign_keys` | `ON` | 保证引用完整性 |
| `user_version` | `1` | 格式版本镜像 |

（冷库的 `mmap_size` 是整表顺序扫描优化；账本按主键/索引点查，不在 §4.2 约定的四项行为等价范围内，未设置。）

### 4.2 写事务与串行化

- `Ledger` 持有一个 `rusqlite::Connection`；写方法（`commit_revision`、`compare_and_set_root`、`apply_erasure`、`put_alias`、`put_ingest`、`put_facet_schema`、`write_batch`）签名均需 `&mut self`，在 Rust 类型层强制单连接串行化。
- 所有写操作统一走 `with_write_tx`：
  1. 执行 `BEGIN IMMEDIATE`（立即取得写锁）；
  2. 执行写逻辑（违规/容量/冲突检查与 DML）；
  3. 成功则 `COMMIT`；任一步失败则 `ROLLBACK`。
- 并发等待与重试：`SQLITE_BUSY`/`SQLITE_LOCKED` 先由 `busy_timeout` 等待；超时后按 `max_busy_retries`（默认 3）与 `retry_backoff_ms`（默认 100ms）重试整个事务；重试耗尽映射为 `MEMORY_CONFLICT`。
- **原子性**：`commit_revision` 在同一 `BEGIN IMMEDIATE` 事务内完成：
  1. 治理校验（写侧 18 条）与 schema 校验；
  2. 擦除门（memory/scope 规则命中 → `MEMORY_NOT_FOUND`）；
  3. 乐观并发：`generation = current.generation + 1`，与 `expected_generation` 不符或 `current.generation >= expected_generation` → `MEMORY_CONFLICT`；
  4. 已有 root 时要求 `supersedesRevisionId == current.headRevisionId`，否则 `MEMORY_INPUT_INVALID` + `violations=["SUPERSEDES_MISMATCH"]`；
  5. 容量检查（`max_roots`、`max_revisions`）；
  6. 重复 `revisionId` 检查（`MEMORY_CONFLICT`）；
  7. upsert root（generation/headRevisionId/status；`schemaVersion` 沿用当前或 1）→ 插入 revision → `COMMIT`（延迟外键在提交时校验）。
  任一步失败整体回滚：不会出现“revision 已写入但 root 未推进”或反向的半状态。
- **崩溃恢复**：未提交事务在进程退出后由 SQLite WAL 恢复回滚；测试用子进程在 `BEGIN IMMEDIATE` 中写入 root+revision 后直接 `exit(0)`（不 COMMIT），重开账本验证两者均不存在且既有提交数据完好。
- 锁文件与 `-wal`/`-shm` 由 SQLite 管理；账本不手工写文件。

### 4.3 读语义

- `read_memory(scope, memoryId)`：先查擦除规则（memory 或 scope）→ `MEMORY_NOT_FOUND`；root 不存在或 `deleted` → `MEMORY_NOT_FOUND`；head revision 缺失或 `revision.memoryId != root.memoryId` → `MEMORY_STORE_QUARANTINED`。
- `read_history(scope, memoryId)`：擦除/缺 root → `MEMORY_NOT_FOUND`；沿 `supersedesRevisionId` 回溯，缺链/成环 → `MEMORY_STORE_QUARANTINED`；结果按 `observedAt` 再 `generation` 升序。
- `check_erasure` / `check_source_erasure` 使用历史非官方 TS 包快照键规则：scope 规则匹配 `scopeSegment = keySegment(tenantId)+keySegment(workspaceId)+keySegment(ownerId)`（`<length>-<base64url>` 编码与 `memory-store.ts` 一致），能直接命中夹具中的 `scope-...` 规则。
- `list_aliases(scope, subjectKey, facetKey?)` 过滤 `retired`。

### 4.4 容量

`StoreCapacity` 默认值对齐 T-C01 §5.2：`maxRoots=10000`、`maxRevisions=50000`、`maxIngest=10000`、`maxErasureRules=10000`、`maxFacetSchemas=1000`、`maxAliases=50000`、`maxAliasesPerFacet=16`。超限分别返回 `MEMORY_CAPACITY_EXCEEDED`（ingest 为 `MEMORY_QUEUE_FULL`）；alias 每 facet/语言容量按 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang))` 六维聚合计数（与 TS `aliasPrefix(scope, subjectKey, facetKey)` 对齐）。

---

## 5. 错误码与拒绝行为

### 5.1 稳定枚举实现

错误码用手写枚举 `LedgerErrorCode`（`src/ledger/error.rs`）表示，测试与调用方只按枚举分支，不匹配错误文案。`LedgerError` 携带：

- `code: LedgerErrorCode`（稳定错误码）；
- `violations: Vec<ViolationCode>`（仅治理拒绝时非空，顺序与 TS 上报顺序一致）；
- `detail: String`（仅诊断用，不用于分支）。

### 5.2 本卡已实现错误码（7 个）

| 枚举变体 | 稳定字符串 | 触发条件 |
|---|---|---|
| `MemoryInputInvalid` | `MEMORY_INPUT_INVALID` | 记录字段缺失/类型错误/枚举非法/长度越界；FK/CHECK/NOT NULL/触发器约束失败；写治理拒绝（同时带 `violations`） |
| `MemoryNotFound` | `MEMORY_NOT_FOUND` | root/revision/record 不存在；root 为 `deleted`；memory 或 scope 擦除规则命中（读/commit/put_alias） |
| `MemoryConflict` | `MEMORY_CONFLICT` | 主键/唯一键重复；`expected_generation` 冲突；`compare_and_set_root` 代次不匹配；`SQLITE_BUSY` 重试耗尽 |
| `MemoryStoreQuarantined` | `MEMORY_STORE_QUARANTINED` | SQLite `quick_check` 失败/数据库损坏/截断；持久化记录 JSON 不可解析或违反契约；dangling head；revision 链缺失/成环 |
| `MemoryCapacityExceeded` | `MEMORY_CAPACITY_EXCEEDED` | `roots`/`revisions`/`erasure_rules`/`facet_schemas`/`aliases` 容量或 alias 每 facet/语言容量超限 |
| `MemoryQueueFull` | `MEMORY_QUEUE_FULL` | `ingest` 队列表容量超限 |
| `LedgerFormatVersionUnsupported` | `LEDGER_FORMAT_VERSION_UNSUPPORTED` | `ledger_meta.formatVersion/domainVersion` 或 `PRAGMA user_version` 不匹配；数据库不是新格式账本。**新格式自有稳定码，不属于基线 40 个 `MEMORY_*`**，因历史非官方 TS 包快照未定义格式版本错误码且 Q3=B 需要可辨别的稳定拒绝码；已按 U-04 裁定登记于契约基线 §6.6（新格式新增，来源 T-I11，非旧基线码） |

### 5.3 契约基线 40 个 `MEMORY_*` 对照

| # | 错误码 | T-I11 状态 |
|---:|---|---|
| 1 | `MEMORY_AUDIT_INCOMPLETE` | 未实现属后续任务 |
| 2 | `MEMORY_CAPABILITY_DENIED` | 未实现属后续任务 |
| 3 | `MEMORY_CAPACITY_EXCEEDED` | **已实现**（`LedgerErrorCode::MemoryCapacityExceeded`） |
| 4 | `MEMORY_COLD_CAPACITY_EXCEEDED` | 未实现属后续任务 |
| 5 | `MEMORY_COLD_DISABLED` | 未实现属后续任务 |
| 6 | `MEMORY_COLD_INDEX_CORRUPT` | 未实现属后续任务 |
| 7 | `MEMORY_COLD_INDEX_STALE` | 未实现属后续任务 |
| 8 | `MEMORY_COLD_QUEUE_FULL` | 未实现属后续任务 |
| 9 | `MEMORY_COLD_SEARCH_DISABLED` | 未实现属后续任务 |
| 10 | `MEMORY_COLD_SEARCH_FAILED` | 未实现属后续任务 |
| 11 | `MEMORY_CONFLICT` | **已实现**（`LedgerErrorCode::MemoryConflict`） |
| 12 | `MEMORY_CONSENT_REQUIRED` | 未实现属后续任务 |
| 13 | `MEMORY_DISABLED` | 未实现属后续任务 |
| 14 | `MEMORY_ERASED_SOURCE` | 未实现属后续任务（outbox 状态机后续任务） |
| 15 | `MEMORY_ERROR` | 未实现属后续任务 |
| 16 | `MEMORY_EVIDENCE_UNAVAILABLE` | 未实现属后续任务 |
| 17 | `MEMORY_EXPANSION_INVALID` | 未实现属后续任务 |
| 18 | `MEMORY_EXPANSION_LIMIT` | 未实现属后续任务 |
| 19 | `MEMORY_EXTRACTOR_FAILED` | 未实现属后续任务 |
| 20 | `MEMORY_EXTRACTOR_TIMEOUT` | 未实现属后续任务 |
| 21 | `MEMORY_EXTRACTOR_UNAVAILABLE` | 未实现属后续任务 |
| 22 | `MEMORY_FEEDBACK_UNAVAILABLE` | 未实现属后续任务 |
| 23 | `MEMORY_INDEX_STALE` | 未实现属后续任务 |
| 24 | `MEMORY_INPUT_INVALID` | **已实现**（`LedgerErrorCode::MemoryInputInvalid`） |
| 25 | `MEMORY_NODE_UNGROUNDED` | 未实现属后续任务 |
| 26 | `MEMORY_NOT_FOUND` | **已实现**（`LedgerErrorCode::MemoryNotFound`） |
| 27 | `MEMORY_NO_CANDIDATE` | 未实现属后续任务 |
| 28 | `MEMORY_PANEL_UNAVAILABLE` | 未实现属后续任务 |
| 29 | `MEMORY_PURGE_INCOMPLETE` | T-I11 阶段未实现，由 T-I22 承接 |
| 30 | `MEMORY_QUEUE_FULL` | **已实现**（`LedgerErrorCode::MemoryQueueFull`） |
| 31 | `MEMORY_RUNTIME_UNAVAILABLE` | 未实现属后续任务 |
| 32 | `MEMORY_SCOPE_DENIED` | T-I11 阶段未实现，由 T-I22 承接 |
| 33 | `MEMORY_SCOPE_UNBOUND` | 未实现属后续任务 |
| 34 | `MEMORY_SOURCE_UNAVAILABLE` | 未实现属后续任务 |
| 35 | `MEMORY_STALE_REFERENCE` | 未实现属后续任务 |
| 36 | `MEMORY_STORE_QUARANTINED` | **已实现**（`LedgerErrorCode::MemoryStoreQuarantined`） |
| 37 | `MEMORY_TELEMETRY_DISABLED` | 未实现属后续任务 |
| 38 | `MEMORY_TRACE_UNAVAILABLE` | 未实现属后续任务 |
| 39 | `MEMORY_VECTOR_INDEX_DISABLED` | 未实现属后续任务 |
| 40 | `MEMORY_VECTOR_INDEX_UNAVAILABLE` | 未实现属后续任务 |

> **阶段快照声明**：本文档为 T-I11 阶段冻结快照，错误码实现状态仅反映 T-I11 基线；后续状态见 `ledger-lifecycle.md`。

**新格式新增稳定错误码（1 个，不计入上方 40 个基线 `MEMORY_*`；U-04 裁定）**

| # | 错误码 | T-I11 状态 | 归属 |
|---:|---|---|---|
| 1 | `LEDGER_FORMAT_VERSION_UNSUPPORTED` | **已实现**（`LedgerErrorCode::LedgerFormatVersionUnsupported`） | 新格式新增，来源 T-I11，非旧基线码；契约基线 §6.6 |

注：`SCORE_AGGREGATION_FORBIDDEN`、`CROSS_TYPE_COMPARE_FORBIDDEN`、`PROFILE_COMPARISON_FORBIDDEN` 同时出现在治理拒绝码与 `memoryErrorCode` 枚举中，见 §5.4。

### 5.4 21 个治理拒绝码（`ViolationCode`）对照

| # | 拒绝码 | T-I11 状态 |
|---:|---|---|
| 1 | `MISSING_SOURCE` | **已实现**（revision/ingest/alias 写治理） |
| 2 | `MISSING_CHANGE_REASON` | **已实现**（revision/ingest/alias 写治理） |
| 3 | `SCORE_INTO_FACT` | **已实现**（authoritative score） |
| 4 | `DERIVED_INTO_FACT` | **已实现**（authoritative derived） |
| 5 | `MISSING_KNOWER` | **已实现**（score/stance） |
| 6 | `MISSING_SCALE` | **已实现**：score 缺 `knower.scaleVersion` 时触发；measure 仅在 `scaleVersion` 字段存在且为空白串时触发（measure 缺失该可选字段不触发，与 `governance.ts` 一致） |
| 7 | `MISSING_REFERENCE_FRAME` | **已实现**（score） |
| 8 | `MISSING_SOURCES` | **已实现**（measure） |
| 9 | `MISSING_DERIVATION` | **已实现**（measure/derived） |
| 10 | `MISSING_COMPARABILITY` | **已实现**（measure） |
| 11 | `MISSING_RELATION_REF` | **已实现**（stance/relationType） |
| 12 | `FORBIDDEN_USE` | **已实现**（score allowedUses） |
| 13 | `INVALID_VALUE_TYPE` | **已实现**（episodeRef/procedureRef 非 ref） |
| 14 | `INVALID_TIME_WINDOW` | **已实现**（validTo<=validFrom 或 computedAt<observedAt） |
| 15 | `SUPERSEDES_MISMATCH` | **已实现**（commit 时 `supersedesRevisionId != current.headRevisionId`） |
| 16 | `INVALID_ALIAS_TEXT` | **已实现**（blank/NFKC 归一化不一致） |
| 17 | `INVALID_LANGUAGE` | **已实现**（BCP-47 子集） |
| 18 | `INVALID_CHANGE_REASON` | **已实现**（score 四枚举） |
| 19 | `SCORE_AGGREGATION_FORBIDDEN` | 未实现属后续任务（读侧守卫/回忆层） |
| 20 | `CROSS_TYPE_COMPARE_FORBIDDEN` | 未实现属后续任务（读侧守卫/回忆层） |
| 21 | `PROFILE_COMPARISON_FORBIDDEN` | 未实现属后续任务（读侧守卫/回忆层） |

治理拒绝统一返回 `code = MEMORY_INPUT_INVALID`，`violations` 按历史非官方 TS 包快照 `governance.ts` 的上报顺序列出全部违反项（如 `["SCORE_INTO_FACT","MISSING_KNOWER","MISSING_SCALE","MISSING_REFERENCE_FRAME","FORBIDDEN_USE","INVALID_CHANGE_REASON"]`）。`ViolationCode` 枚举只声明本卡可达的 18 个写侧拒绝码（`ViolationCode::WRITE_SIDE_IMPLEMENTED`）；上表第 19–21 项读侧守卫未实现属后续任务，不在本卡枚举中声明。

### 5.5 写 API 与本卡覆盖

- 读/查：`get_root`、`list_roots_in_scope`、`get_revision`、`read_memory`、`read_history`、`get_alias`、`list_aliases`、`get_ingest`、`list_ingest`、`get_erasure_rule`、`list_erasure_rules`、`check_erasure`、`check_source_erasure`、`get_facet_schema`、`list_facet_schemas`。
- 写：`commit_revision`（含治理/擦除/乐观并发/容量/原子 head 更新）、`compare_and_set_root`、`apply_erasure`、`put_alias`、`put_ingest`、`put_facet_schema`、`write_batch`（六表单事务批量写入，夹具/迁移写入面）。
- T-I11 阶段未实现、由 T-I22 `ledger-lifecycle` 承接的能力：outbox lease/extract/stage/settle/complete/fail/reconcile 状态机、erasure lifecycle/purge、alias purge 级联、单写者拒绝；本文档为 T-I11 阶段冻结快照，后续状态见 `ledger-lifecycle.md`。
- 其余尚未实现（属后续任务）：回忆/冷库/业务工具等。

---

## 6. 测试与验证

### 6.1 测试清单

| 测试文件 | 用例数 | 覆盖 |
|---|---:|---|
| `src/lib.rs`（骨架自检） | 1 | 工具链/edition 2024 let-chain 自检 |
| `tests/ledger_fixtures.rs` | 13 | v9–v12 natural/boundary 8 个夹具回环：六表均断言表对象存在，roots/revisions/ingest/erasure_rules/facet_schemas/aliases 逐记录同时校验结构体相等与 `to_json() == 夹具原 JSON`；擦除/历史链/retired alias 专项在 v12 boundary 上断言；7 个损坏夹具中 3 个直接加载记录断言错误码、4 个直读/解析（invalid-json/truncated 语法拒绝；version-8/13 的 `domainVersion` 驱动 ledger_meta 拒绝）并配合等价新格式损坏构造；dangling head 隔离；版本不匹配（format/domain/user_version）；非账本库拒绝与 0 字节建库；持久化损坏（JSON/越界/截断/嵌套枚举）；aliases 64/65 与 alias 256/257 长度上限；NFKC/BCP-47/空白治理；重复键/外键/引用完整性/原子回滚；治理 18 码逐码触发与全量顺序断言；容量码；scope 擦除；稳定枚举字符串 |
| `tests/ledger_concurrency.rs` | 6（5 passed + 1 ignored） | PRAGMA（WAL/NORMAL/busy_timeout=5000/foreign_keys/user_version）；busy_timeout 等待；短超时重试恢复；重试耗尽返回 `MEMORY_CONFLICT`；子进程未提交事务崩溃恢复；`crash_child_helper` 标记 `#[ignore]`，仅由父测试以 `--ignored` 在子进程拉起，不计入普通通过数 |
| 其余三个骨架 crate | 3 | 保留 T-I10 自检 |
| **T-I11 基线合计** | **23 个用例（22 passed / 0 failed / 1 ignored）** | 全部通过，0 失败 |

**阶段快照与计数口径**：本文档为 T-I11 阶段冻结快照，测试计数仅覆盖 T-I11 基线层（23 用例：22 passed / 0 failed / 1 ignored；未锚定历史值）；后续测试用例计数与错误码实现状态以 `ledger-lifecycle.md` 为准；**当前测试数以 CI run 原始输出为唯一事实源**。

损坏样例具体错误码断言（≥8 项，实际列表）：

1. `corrupted/ledger/out-of-range-records.json`（**直读**）root/rev/ingest 解析 → `MEMORY_INPUT_INVALID`
2. `corrupted/ledger/out-of-range-erasure-alias-facet.json`（**直读**）erasure/facet/alias 解析 → `MEMORY_INPUT_INVALID`
3. `corrupted/ledger/dangling-head.json`（**直读**）批量提交缺 head → `MEMORY_INPUT_INVALID`
4. 持久化 dangling head 读取 → `MEMORY_STORE_QUARANTINED`（其他 root 仍可读）
5. `corrupted/ledger/version-8.json` / `version-13.json`（**直读** `domainVersion`）驱动 `ledger_meta.domainVersion` 8/13 → `LEDGER_FORMAT_VERSION_UNSUPPORTED`
6. formatVersion 8 / 13 → `LEDGER_FORMAT_VERSION_UNSUPPORTED`
7. `PRAGMA user_version=99` → `LEDGER_FORMAT_VERSION_UNSUPPORTED`
8. 非账本数据库（缺 `ledger_meta`）→ `LEDGER_FORMAT_VERSION_UNSUPPORTED`
9. 持久化 `revisions.value` 非法 JSON → `MEMORY_STORE_QUARANTINED`（等价新格式构造；`invalid-json.json` 另做直读 JSON 语法拒绝断言）
10. 持久化 root 越界（绕过 CHECK）→ `MEMORY_STORE_QUARANTINED`
11. 持久化嵌套枚举非法（SQL CHECK 通过）读取 → `MEMORY_STORE_QUARANTINED`
12. SQLite 文件截断 50% → `MEMORY_STORE_QUARANTINED`（等价新格式构造；`truncated.json` 另做直读 JSON 语法拒绝断言）

**损坏夹具覆盖口径（T-G11-05 明确披露）**：T-B02 `corrupted/ledger/` 共 7 个文件，采用“**3 直读记录 + 4 直读/解析断言**”：
- 3 个直接 `load_fixture` 并解析记录/提交断言错误码：`out-of-range-records.json`、`out-of-range-erasure-alias-facet.json`、`dangling-head.json`；
- 4 个做夹具文件直读/解析断言：`invalid-json.json` 与 `truncated.json` 直读文件文本并断言 JSON 语法解析失败；`version-8.json` 与 `version-13.json` 直读其 `domain`/`domainVersion`/`tables` 并把夹具 `domainVersion` 写入新账本 `ledger_meta` 驱动 `LEDGER_FORMAT_VERSION_UNSUPPORTED`；
- 因为 Q3=B 新格式是 SQLite 而非旧 JSON 介质，旧 JSON 语法损坏/截断不进入新库运行时；对应的新格式稳定错误码由等价构造断言（SQLite JSON 列非法 JSON、SQLite 文件截断 50% 等），原因与对应关系如上表。

### 6.2 夹具使用方式

测试不复制/改写 T-B02 合成夹具，直接读取共享交付目录。`fixture_root()` 实际 4 个候选（按顺序，首个存在 `ledger/ledger-v12-natural.json` 的目录生效）：

1. 环境变量 `DAO_SYNTHETIC_FIXTURES`：若该目录下存在 `ledger/` 则直接使用，否则追加 `/synthetic`（可指向 `rust-rewrite-synthetic` 或 `synthetic` 目录）；
2. 仓库内 `CARGO_MANIFEST_DIR/../../../fixtures/rust-rewrite-synthetic/synthetic`（若后续已集成 T-B02）；
3. `<历史工作区>/fixtures/rust-rewrite-synthetic/synthetic`；
4. 共享交付绝对路径 `<历史工作区>/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic/synthetic`。

测试仅使用 `synthetic/`（合成夹具）；未使用真实夹具，相关结论不冒充真实旧数据验证（真实迁移验收属 T-I13/后续任务）。

### 6.3 真实命令与输出摘要

环境复现按 T-B01 §8：`build-essential`（gcc 14.2.0 / make 4.4.1）+ Rust 1.100.1 工具链链接到 `/usr/local/bin`。实测版本：

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
$ gcc --version | head -1
gcc (Debian 14.2.0-19) 14.2.0
$ make --version | head -1
GNU Make 4.4.1
$ cargo deny --version
cargo-deny 0.22.3
$ cargo audit --version
cargo-audit-audit 0.23.0
```

`cargo check --workspace --all-targets --locked`（exit=0；输出见交付 `evidence/cargo-check.log`）。 【外部历史】

`cargo test --workspace --locked` 实际摘要（**T-I11 基线层**）：

```text
     Running unittests src/lib.rs (dao-core)
running 1 test
test result: ok. 1 passed; 0 failed

     Running tests/ledger_concurrency.rs
running 6 tests
test result: ok. 5 passed; 0 failed; 1 ignored

     Running tests/ledger_fixtures.rs
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored

     Running unittests src/lib.rs (dao-ipc-protocol) -> 1 passed
     Running unittests src/main.rs (dao-plugin-sidecar) -> 1 passed
     Running unittests src/main.rs (dao-standalone) -> 1 passed
     Doc-tests dao_core / dao_ipc_protocol -> 0 passed
exit=0
```

`python3 scripts/check-deps.py`（历史 8 成员基线根提交 `6be4456` 复跑 exit=0，T-G11-08 三档口径；已被当前 10 成员 / 87 包取代；易变计数以 CI 输出为准；T-I11 历史输出见 `deliveries/T-I11/evidence/deps.log`，口径说明与汇总见 `workspace-skeleton.md` §5.3）： 【外部历史】

```text
TARGET=x86_64-unknown-linux-gnu
workspace_members=8
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 8/8)
workspace_internal_runtime_edges=13 (...)

[tier1:hard_budget]
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier1_RESULT=PASS

[tier2:lock_audit]
tier2_external_total=60 (limit=60 conservative reference) PASS
tier2_RESULT=PASS

[tier3:actual_build]
tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
tier3_RESULT=PASS

forbidden_dependencies=none (tokio/sqlx/napi/napi-derive) PASS
dependency_rust_version_compat=OK (all 60 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS
```

Windows 目标复核：`python3 scripts/check-deps.py --target x86_64-pc-windows-msvc` 基线实测同样 `tier1 direct=3 / external=16 PASS`、`tier2 external=60 PASS`、`tier3 external=16 PASS` 且 `tier3_crosscheck_vs_tier1=MATCH PASS`、`RESULT=PASS`；`--all-features`（Linux x64）实测 `direct=5 (limit=14) / external=29`、`tier2=60`、`tier3=29 MATCH`、`RESULT=PASS`（以 CI 输出为准；T-I11 历史记录见 `evidence/deny-targets.log`）。 【外部历史】

`bash scripts/check-unsafe.sh`（exit=0）：`crates_checked=8`、`forbid_unsafe_code=OK (8/8 crate roots)`、`unsafe_token_occurrences=0`、`RESULT=PASS`。

`cargo deny --all-features --log-level info check advisories bans licenses sources`（基线复跑 exit=0）：`advisories ok, bans ok, licenses ok, sources ok`（`gathered 43 crates`；`licenses ok: 0 errors, 0 warnings, 45 notes`）；`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`（T-G11-09）。以上为当前 8 成员基线复跑；T-L03 v4（补丁 SHA-256 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`；v3 `019cea4b…` 已作废）沿用 T-B04 策略后的许可证配置、当前 8 工作区 + 60 外部包（68 包）判定与负向证明以 `workspace-skeleton.md` §6、CI 输出与 `deliveries/T-L03/evidence/` 历史证据为准。 【外部历史】

`cargo audit`（基线复跑 exit=0）：`Scanning Cargo.lock for vulnerabilities (68 crate dependencies)`，0 漏洞；`--json` 中 `"lockfile":{"dependency-count":68}`、`"vulnerabilities":{"found":false,"count":0}`。

---

## 7. 依赖登记（与 `workspace-skeleton.md` §5 同步；T-I11 历史 8 成员基线快照，已被当前 10 成员 / 87 包取代）

- **依赖预算硬约束（T-I11 历史口径；当前上限已改为外部 ≤80，且 `deny.toml` 仅禁 `tokio`/`sqlx`，见 `workspace-skeleton.md`）**：默认运行时直接依赖 **≤10**；启用 embedding/TLS 时直接依赖 **≤14**；传递依赖（目标过滤 normal 外部总数）**≤60**；禁止 `tokio` / `sqlx` / `napi` / `napi-derive`；UI 新增运行时 npm 依赖 **0**。
- **依赖计数口径（T-G11-08 三档统一，2026-12-20；`check-deps.py` 首行输出 `TARGET=x86_64-unknown-linux-gnu`，可用 `--target` 覆盖；以下为根提交 `6be4456` 基线实测，易变计数以 CI 输出为准）**：
  - **硬预算口径（判定用，tier1）**：`cargo metadata --locked --filter-platform TARGET` 正常运行时边 `dep_kinds.kind == null`，排除 dev/build 与工作区成员，目标过滤后外部去重。**基线实测**：默认 Linux x64 目标外部 **16 个**（直接 3 + 纯传递 13；直接 ≤10、外部 ≤60，**判定以本档为准**）；`--target x86_64-pc-windows-msvc` 同为 direct=3 / external=16；`--features embedding,tls` 或 `--all-features`（Linux x64）时 direct=5（≤14）/ external=29（≤60）。
  - **全量审计口径（许可证/供应链覆盖用，tier2，非判定用）**：`Cargo.lock` 全部外部包 **60 个** = 55 个 normal（all-features 全目标：默认 Linux x64 目标 16 + 可选 embedding/TLS Linux x64 目标 13 + Windows x64 目标可选 1（`schannel`）+ 非目标条件边 25（macOS/wasm/WASI/`cfg(any())`/Windows aarch64））+ **5 个 build-only**（`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`）；`Cargo.lock` 共 68 包 = 8 工作区 + 60 外部。按 ≤60 做保守上限比对并输出 PASS/FAIL；许可证覆盖以本档 60 为准。
  - **实际编译口径（独立复核用，tier3）**：`cargo tree --workspace --locked --edges normal --target TARGET` 实际解析的唯一外部包。**基线实测**：默认 Linux x64 为 **16 个**（`--target x86_64-pc-windows-msvc` 同为 16；`--all-features` Linux x64 为 29）；必须与 tier1 MATCH（脚本输出 `tier3_crosscheck_vs_tier1=MATCH PASS`），按 ≤60 比对并输出 PASS/FAIL。
  - 未按 target 过滤的默认特性 metadata normal 计数为 26（16 目标 + 10 非目标），仅用于解释默认子集差额，**不得作为判定口径**；三档均 ≤60，不改变预算结论；`workspace-skeleton.md` §5.2/§5.3/§6 已同步同一口径与汇总数字。
- **逐包明细入口（历史基线快照 + CI 交叉引用）**：下表为根提交 `6be4456` 基线的 **60 包全量明细快照**（包名/版本/用途类别/许可证；历史值，已被当前 77 个外部包取代）；当前机器可读权威为仓库 `Cargo.lock`，逐包判定与计数以 CI 的 `python3 scripts/check-license-policy.py`（当前实测 `packages_checked=87 (workspace=10 external=77)`）与 `python3 scripts/check-deps.py` 输出为准。`workspace-skeleton.md` §5.2/§5.3 仅保留口径说明与汇总数字，不复制逐包表。原“31 包唯一权威明细”已按 G18-02 补全为 60 包并降级为基线快照，不再声称唯一权威。

#### 60 包全量明细表（tier2 lockfile 外部包，T-I11 历史基线快照；已被当前 77 个外部包取代；机器权威为 `Cargo.lock` + CI 输出）

> 下表共 60 行 = tier2 全量审计口径（根提交 `6be4456`）。用途类别：`normal（直接）` 3 行；`normal（Linux x64 目标编译传递，默认特性）` 13 行（与直接 3 行合计 16 行即 tier1/tier3 默认目标集合）；`normal（Linux x64 目标可选 embedding/TLS 特性）` 13 行；`normal（Windows x64 目标可选特性）` 1 行；`normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64）` 25 行；`build-only` 5 行。许可证以 `cargo metadata --locked --all-features` 为准。

| 包名 | 版本 | 用途类别 | 许可证 |
|---|---|---|---|
| `rusqlite` | 0.44.0（`bundled`；libsqlite3-sys 0.41.0 / SQLite 3.54.1） | normal（直接） | MIT |
| `serde_json` | 1.0.157 | normal（直接） | MIT OR Apache-2.0 |
| `unicode-normalization` | 0.1.25 | normal（直接） | MIT OR Apache-2.0 |
| `bitflags` | 2.13.2 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `fallible-iterator` | 0.3.0 | normal（Linux x64 目标编译传递，默认特性） | MIT/Apache-2.0 |
| `fallible-streaming-iterator` | 0.1.9 | normal（Linux x64 目标编译传递，默认特性） | MIT/Apache-2.0 |
| `foldhash` | 0.2.0 | normal（Linux x64 目标编译传递，默认特性） | **Zlib** |
| `hashbrown` | 0.17.2 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `hashlink` | 0.12.3 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `itoa` | 1.0.19 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `libsqlite3-sys` | 0.41.0 | normal（Linux x64 目标编译传递，默认特性） | MIT |
| `memchr` | 2.8.4 | normal（Linux x64 目标编译传递，默认特性） | Unlicense OR MIT |
| `serde_core` | 1.0.230 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `smallvec` | 1.16.7 | normal（Linux x64 目标编译传递，默认特性） | MIT OR Apache-2.0 |
| `tinyvec` | 1.13.3 | normal（Linux x64 目标编译传递，默认特性） | Zlib OR Apache-2.0 OR MIT |
| `zmij` | 1.0.23 | normal（Linux x64 目标编译传递，默认特性） | MIT |
| `cfg-if` | 1.0.5 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `getrandom` | 0.2.17 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `libc` | 0.2.192 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `once_cell` | 1.21.4 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `openssl-probe` | 0.2.2 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `ring` | 0.17.14 | normal（Linux x64 目标可选 embedding/TLS 特性） | Apache-2.0 AND ISC |
| `rustls` | 0.23.49 | normal（Linux x64 目标可选 embedding/TLS 特性） | Apache-2.0 OR ISC OR MIT |
| `rustls-native-certs` | 0.8.4 | normal（Linux x64 目标可选 embedding/TLS 特性） | Apache-2.0 OR ISC OR MIT |
| `rustls-pki-types` | 1.16.0 | normal（Linux x64 目标可选 embedding/TLS 特性） | MIT OR Apache-2.0 |
| `rustls-webpki` | 0.103.17 | normal（Linux x64 目标可选 embedding/TLS 特性） | ISC |
| `subtle` | 2.6.1 | normal（Linux x64 目标可选 embedding/TLS 特性） | BSD-3-Clause |
| `untrusted` | 0.9.0 | normal（Linux x64 目标可选 embedding/TLS 特性） | ISC |
| `zeroize` | 1.9.2 | normal（Linux x64 目标可选 embedding/TLS 特性） | Apache-2.0 OR MIT |
| `schannel` | 0.1.31 | normal（Windows x64 目标可选特性） | MIT |
| `core-foundation` | 0.10.1 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `core-foundation-sys` | 0.8.7 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `proc-macro2` | 1.0.107 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `quote` | 1.0.47 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `rsqlite-vfs` | 0.2.0 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT |
| `security-framework` | 3.7.0 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `security-framework-sys` | 2.17.0 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `serde` | 1.0.230 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `serde_derive` | 1.0.230 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `sqlite-wasm-rs` | 0.7.1 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT |
| `syn` | 3.0.10 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `thiserror` | 2.0.21 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `thiserror-impl` | 2.0.21 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `unicode-ident` | 1.0.27 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `windows-sys` | 0.52.0 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows-targets` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_aarch64_gnullvm` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_aarch64_msvc` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_i686_gnu` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_i686_gnullvm` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_i686_msvc` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_x86_64_gnu` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_x86_64_gnullvm` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `windows_x86_64_msvc` | 0.52.6 | normal（非目标条件边：macOS/wasm/WASI/cfg(any())/Windows aarch64） | MIT OR Apache-2.0 |
| `cc` | 1.15.0 | build-only | MIT OR Apache-2.0 |
| `find-msvc-tools` | 0.1.18 | build-only | MIT OR Apache-2.0 |
| `pkg-config` | 0.3.34 | build-only | MIT OR Apache-2.0 |
| `shlex` | 2.0.1 | build-only | MIT OR Apache-2.0 |
| `vcpkg` | 0.2.15 | build-only | MIT/Apache-2.0 |
- `deny.toml` 变更：T-I11 阶段快照（T-G11-09）为 `[licenses] allow = ["MIT", "Zlib"]`；`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`，覆盖冻结平台矩阵（Linux x64 CI + Windows x64 必含平台）。**T-L03 v4（补丁 SHA-256 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`；v3 `019cea4b…` 已作废）沿用 T-B04 将白名单精确为 7 项（`MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`）并显式拒绝 `GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*` 等 copyleft**（`cargo-deny 0.22.3` 已移除 `[licenses] deny`，由白名单默认拒绝 + 拒绝族清单 + 负向样例验证保证）；当前配置、逐包判定与输出以 `workspace-skeleton.md` §6、`deny.toml` 与 CI 输出为准（历史证据见 `deliveries/T-L03/evidence/`），**许可证清单与拒绝族待用户最终确认**。`check-deps.py` 默认 `TARGET=x86_64-unknown-linux-gnu`，`--target x86_64-pc-windows-msvc` 基线实测 tier1/3=16、tier2=60 MATCH。**仍未覆盖部分**：`wasm32-*` 目标（wasm-only 可选链与 25 个非目标条件边中的 `unicode-ident` `(MIT OR Apache-2.0) AND Unicode-3.0` 等）不在 deny 目标图中，未接受 deny 四类检查，但已登记许可证清单；`cargo audit` 按 `Cargo.lock` 全量扫描（68 包）含这些包的漏洞公告。 【外部历史】
- 无 `tokio` / `sqlx` / `napi` / `napi-derive`（T-I11 历史口径；2026-12-21 起 `dao-napi` 引入 `napi`/`napi-derive`，`deny.toml` 仅禁 `tokio`/`sqlx`，见 `workspace-skeleton.md`）；无 UI/npm 新增依赖；核心 crate 保持 `#![forbid(unsafe_code)]`，全仓 `unsafe` token 0。

---

## 8. 手工步骤

### 8.1 环境复现（新沙箱）

按 `docs/deliveries/T-B01/env-baseline.md` §8：

```bash
PROXY=http://127.0.0.1:18080
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY install -y build-essential

export RUSTUP_HOME=/home/trae/.rustup CARGO_HOME=/home/trae/.cargo
export RUSTUP_DIST_SERVER=https://static.rust-lang.org
export RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup
# 若未安装 Rust 1.100.1，按 T-B01 §8.2 执行 rustup-init
for b in cargo rustc rustdoc rustup cargo-clippy clippy-driver cargo-deny cargo-audit; do
  sudo ln -sf /home/trae/.cargo/bin/$b /usr/local/bin/$b
done
rustc --version && cargo --version && cargo deny --version && cargo audit --version
```

### 8.2 应用补丁与验证

前置：空仓库或功能分支；先应用 T-I10 骨架补丁，再应用本卡增量补丁（不修改主仓库根）。以下 T-I10→T-I11 补丁步骤为 T-I11 阶段历史应用记录；T-I11 历史 8 成员基线为根提交 `6be4456`（树 `a8b4965…`；当前基线为 `main` `81f3033` 10 成员 / 87 包，见 `workspace-skeleton.md`），文档同步补丁为 `deliveries/T-I11/T-G18-doc-sync.patch`。 【外部历史】

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
mkdir -p <历史工作区>/dsh-dao-rust-clean && cd <历史工作区>/dsh-dao-rust-clean
git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
```

夹具定位：若共享目录路径不同，可设置 `DAO_SYNTHETIC_FIXTURES=/path/to/rust-rewrite-synthetic/synthetic`；或把 T-B02 夹具复制到仓库 `fixtures/rust-rewrite-synthetic/`（测试按 §6.2 顺序解析）。

```bash
cd <历史工作区>/dsh-dao-rust-clean
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-license-policy.py
cargo deny --all-features --log-level info check advisories bans licenses sources
cargo audit
```

期望（T-I11 历史 8 成员基线根提交 `6be4456` 实测；易变计数以 CI 输出为准；当前 10 成员 / 87 包事实见 `workspace-skeleton.md`）：check/test 退出 0（测试用例计数以 CI 输出为准；T-I11 阶段基线快照为 22 passed / 0 failed / 1 ignored，共 23 个用例，属未锚定历史值）；deps tier1 `direct=3 / external=16`、tier2 `lock=60`、tier3 `actual=16` 且 `MATCH`、`RESULT=PASS`；unsafe `RESULT=PASS`（8/8）；license policy `packages_checked=68 (workspace=8 external=60)`、`gathered_crates=43`、`RESULT=PASS`；deny 四类 ok（Linux+Windows 目标图）；audit 0 漏洞（68 包）。

### 8.3 回滚

```bash
git apply -R "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
```

或丢弃干净验证目录（未修改主仓库根与历史非官方 TS 包快照）。

### 8.4 失败重试速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `fixtures not found` panic | 共享 T-B02 未挂载且未设置环境变量 | 设置 `DAO_SYNTHETIC_FIXTURES` 或将夹具复制到 `fixtures/rust-rewrite-synthetic/` |
| `cargo deny` 报 `foldhash` license 未允许 | `deny.toml` 未包含 `Zlib` | 使用当前 `deny.toml`（T-L03 v4 沿用 T-B04 七项白名单，含 `Zlib`；补丁 SHA-256 `8ea044d5…`；v3 `019cea4b…` 已作废）并运行 `python3 scripts/check-license-policy.py`；许可证清单与拒绝族待用户最终确认（见 `workspace-skeleton.md` §6） |
| `cargo deny` 报 `unicode-ident`/`unicode-normalization` license | 升级到 `unicode-normalization 0.1.26` 或目标列表混入 wasm 目标 | 保持 `unicode-normalization = "=0.1.25"` 与 `[graph] targets=["x86_64-unknown-linux-gnu","x86_64-pc-windows-msvc"]` |
| `cargo test --locked` 报 lock 需更新 | `Cargo.toml` 变更未带 lock | 使用交付 `Cargo.lock`（`cargo generate-lockfile` 后核对 diff） |
| `SQLITE_BUSY` | 并发写锁持有超过 busy_timeout 与重试预算 | 增大 `LedgerOptions.busy_timeout_ms` / `max_busy_retries`，或按错误码 `MEMORY_CONFLICT` 重试 |

---

## 9. 交付物与证据

交付副本目录 `docs/deliveries/T-I11/` 实际包含（与 `FILES.tsv`/`SHA256SUMS.txt` 一致）：

- `T-G18-doc-sync.patch`（G18-01/G18-02 文档同步补丁，可干净应用于根提交 `6be4456`；仅改 `docs/rust-rewrite/workspace-skeleton.md` 与 `docs/rust-rewrite/ledger-format.md`）
- `T-I11-sqlite-ledger.patch`（T-I11 阶段基于 T-I10 骨架的增量补丁，历史交付文件名）
- `ledger-format.md`（本文件，对应仓库 `docs/rust-rewrite/ledger-format.md`，已按 8 成员基线同步）
- `workspace-skeleton.md`（对应仓库 `docs/rust-rewrite/workspace-skeleton.md`，已按 8 成员基线同步）
- `evidence/`（19 个 T-I11 阶段历史证据文件）：`env-versions.txt`、`cargo-check.log`、`cargo-check.exit`、`cargo-test.log`、`cargo-test.exit`、`deps.log`、`deps.exit`、`unsafe.log`、`unsafe.exit`、`cargo-deny.log`、`cargo-deny.exit`、`cargo-audit.log`、`cargo-audit.exit`、`cargo-audit.json`、`cargo-audit-json.exit`、`clean-apply.log`、`doc-cmp.log`、`deny-targets.log`、`sha256sums-clean.txt` 【外部历史】
- `FILES.tsv`、`SHA256SUMS.txt`（交付目录文件字节数与 SHA-256 清单）

（本文件此前列举的独立 clean-verify 日志项并不存在于交付目录，已移除并改为上列实际证据文件；T-I10 历史日志见 `deliveries/T-I10/evidence/`，该目录已 SUPERSEDED。）本交付未修改主仓库根、历史非官方 TS 包快照、T-B01/T-B02/T-C01 交付物；未写入密钥、`.env*`、个人数据或未脱敏日志。 【外部历史】
