# T-I22 — 账本状态机与清理（outbox / erasure mark-purge / alias 级联 / 单写者锁 / Windows 说明）

> **历史阶段快照声明（2026-12-20 T-G18G 复核修复）**：本文件为 T-I22 阶段（2026-12-20）交付说明，文中 4 成员、31 个外部包（35 包 = 4 工作区 + 31 外部）、52 passed 等为 T-I22 阶段值，不代表当前全量。当前 8 成员基线（68 包 = 8 工作区 + 60 外部，74 suites / 519 passed / 0 failed / 1 ignored，all-features 静态推导 528）见 `docs/rust-rewrite/workspace-skeleton.md`、`docs/rust-rewrite/standalone.md`；T-I22 之后的能力与测试计数以对应当前权威文档/交付记录为准。 【外部历史】

| 项 | 值 |
|---|---|
| 任务卡 | T-I22 — 账本状态机与清理（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 前置输入 | T-I10 骨架（`docs/deliveries/T-I10/`）、T-I11 账本（`deliveries/T-I11/T-I11-sqlite-ledger.patch`，交付时 T-I11 基线快照 `281d4a48…`；此后 T-I11 若有更新不构成本文档漂移，当前权威以 `docs/deliveries/T-I11/` 为准）、T-C01 契约基线（含 §6.6 新格式码）、T-B02 合成夹具、T-B01 环境基线 §8 【外部历史】 |
| 唯一主交付物 | `docs/rust-rewrite/ledger-lifecycle.md`（交付副本 `docs/deliveries/T-I22/ledger-lifecycle.md`）；实现载体为可干净应用补丁 `T-I22-ledger-lifecycle.patch`（T-I11 基线增量：新增 outbox/erasure/lock 模块与测试、更新说明） |
| 交付副本 | `<历史工作区>/rust-rewrite/deliveries/T-I22/` |
| 结论 | 在不改六表结构、不改 T-I11 基础读写语义、不新增依赖、无 `unsafe` 的前提下补齐 T-G11 拆出的五项能力；新增 4 个测试文件 30 个测试（含 2 个子进程辅助），与 T-I11 基线（23 个用例：22 passed / 1 ignored）合计 **53 个用例（52 passed / 0 failed / 1 ignored）**；`cargo deny`、`cargo audit`、依赖预算与 unsafe 检查全部 0 错误；Windows 未实测，差异、未验证项与风险见 §6 并交由 T-V30 采集 |

---

## 1. 范围与边界

### 1.1 本卡实现

1. **outbox 状态机**：`enqueue`/`lease`/`extract`/`stage`/`settle`/`complete`/`record_dedupe`/`fail`/`reconcile`，覆盖 `pending`/`leased`/`extracted`/`candidate`/`committed`/`review`/`retry_wait`/`dead_lettered` 八状态；合法迁移、非法迁移稳定拒绝码、重启恢复、失败退避与死信、重复投递幂等，主路径对齐历史非官方 TS 包快照 `dao-memory-store/src/memory-store.ts`。
2. **erasure mark/purge**：`mark_erasure`（规则 + 根标记 `deleted` + 结构化 receipt，同事务原子）、`rollback_erasure_mark`（purge 前可回滚）、`purge_erasure`（物理清除正文 + 无正文 tombstone head + receipt `purged`，purge 后不可恢复）；保留/容量语义按历史非官方 TS 包快照；越权、未标记、重复 purge、purge 后回滚均返回稳定错误码。
3. **alias purge 级联**：purge 时按“非删除 root 的 revision 链覆盖关系”级联删除失去覆盖的 facet 级/主题级 alias（含 candidate/active/retired），共享 facet/主题的 alias 保留；禁止悬挂 alias；级联任一步失败整事务回滚并返回 `MEMORY_PURGE_INCOMPLETE`。
4. **单写者拒绝**：账本目录级独占文件锁（`<canonical-ledger-dir>/.dao-ledger.writer.lock`，`std::fs::File::try_lock` + 进程内目录登记）；同进程/跨进程第二个写者立即返回 `LEDGER_WRITER_LOCKED`，不排队等待 `busy_timeout`；正常 `drop` 或进程崩溃退出均由 OS 释放锁，不留死锁。
5. **Windows 路径与锁行为说明**：分隔符、NTFS 大小写不敏感、长路径、`flock`/`LockFileEx` 差异、WAL/共享冲突和未验证风险写入 §6；不宣称 Windows 已验证（实测归 T-V30）。

### 1.2 明确不做 / 边界约束

- **不改 T-I11 已冻结的六表结构与基础读写语义**：`roots`/`revisions`/`ingest`/`erasure_rules`/`facet_schemas`/`aliases` 的 DDL、主键/唯一索引/触发器/延迟外键不变；不新增业务表；`ledger_meta` 仍为 `formatVersion=1, domainVersion=12`；`PRAGMA user_version=1` 不变。
- **不做迁移工具**（T-I13）；不碰 UI、Remote、冷索引/向量索引实现、业务工具。
- **不新增依赖**：`Cargo.toml`/`Cargo.lock` 不变；仍 direct=3；T-I11 三档口径 tier1（目标过滤 normal 外部）16、tier2（lockfile 外部）31、tier3（Linux x64 实际编译）16（未过滤 metadata normal=26 仅解释差额，不作判定）；无 `tokio`/`sqlx`/`napi`；核心 crate 保持 `#![forbid(unsafe_code)]`，全仓 `unsafe` token 0。
- **新错误码不静默新增**：4 个不在基线 `40+1` 内的码在 §7 逐条列明并标注“待裁定”（交付时状态；2026-12-20 已裁定并登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.1，见 §7.2）；2 个基线码按基线语义实现。
- **冻结文档说明**：`docs/rust-rewrite/ledger-format.md` 保持 T-I11 冻结基线原样，本补丁不改写其中 §5.2/§5.5/§6.1 的 T-I11 范围表述；T-I22 之后的生命周期能力、错误码扩展与测试计数按当前权威口径执行：当前 8 成员基线（68 包 = 8 工作区 + 60 外部，74 suites / 519 passed / 0 failed / 1 ignored，all-features 静态推导 528）见 `docs/rust-rewrite/workspace-skeleton.md`、`docs/rust-rewrite/standalone.md`；T-I22 之后的能力与测试计数以对应当前权威文档/交付记录为准。
- 说明：历史非官方 TS 包快照方法对越状态调用较宽松（如 `extract`/`stage`/`fail`/`complete` 仅部分检查状态）；本卡按任务要求把“合法迁移”显式化，非法迁移返回 `LEDGER_OUTBOX_TRANSITION_INVALID`，主流程行为与 TS 契约一致（差异见 §2.6）。

### 1.3 代码与文档落点

| 文件 | 类型 | 职责 |
|---|---|---|
| `crates/core/dao-core/src/ledger/outbox.rs` | 新增 | outbox 状态机、SHA-256 确定性 `operation_id_for`、退避/死信/重启 reconcile |
| `crates/core/dao-core/src/ledger/erasure.rs` | 新增 | 两阶段 mark/rollback/purge、无正文 tombstone、alias 级联、事务回滚 |
| `crates/core/dao-core/src/ledger/lock.rs` | 新增 | 账本目录单写者锁（OS 文件锁 + 进程内登记） |
| `crates/core/dao-core/src/ledger/error.rs` | 修改 | 新增生命周期错误码与构造方法；`IMPLEMENTED` 保持 T-I11 7 项，新增 `LIFECYCLE_IMPLEMENTED` |
| `crates/core/dao-core/src/ledger/store.rs` | 修改 | `LedgerOptions.outbox`、打开时获取写锁、`read_history` 对 tombstone 返回空历史、内部可见性 |
| `crates/core/dao-core/src/ledger/mod.rs` | 修改 | 模块声明与公开导出 |
| `crates/core/dao-core/tests/{outbox_lifecycle,erasure_lifecycle,alias_cascade,ledger_writer_lock}.rs` | 新增 | 30 个生命周期测试（含 2 个子进程辅助） |
| `docs/rust-rewrite/ledger-format.md` | 不改 | 保持 T-I11 冻结基线原样；T-I22 扩展见本文件 |
| `docs/rust-rewrite/ledger-lifecycle.md` | 新增 | 本文件 |

---

## 2. outbox 状态机

### 2.1 状态与等价语义

`IngestStatus` 沿用 `contracts.ts` 的 8 个枚举值不变：

| 状态 | 任务术语等价 | 含义 |
|---|---|---|
| `pending` | queued / pending | 刚入队或 reconcile 退回队列，等待租约 |
| `leased` | in-flight | 已被 worker 租用；`leaseUntil` 到期后可被其他 worker 回收 |
| `extracted` | in-flight（已产出） | 已 extract/stage 或提交了候选正文/结果 revision id，等待 complete 或 reconcile |
| `candidate` | in-flight（候选） | 已生成候选根、等待提交/收敛（本卡无新迁移入口，保留 reconcile/complete 合法迁移） |
| `retry_wait` | failed / retry-wait | 失败后等待指数退避（`nextAttemptAt`），到期可再次 lease |
| `dead_lettered` | dead-letter | 达到 `maxAttempts` 后的死信，`lease`/`reconcile` 跳过，不可再自动重试 |
| `review` | review | 人工/宿主复核状态，`lease`/`reconcile` 跳过；`settle`/`complete` 可人工收口 |
| `committed` | completed | 终态；重复 `complete`/`settle`/`record_dedupe` 返回既有记录（幂等） |

### 2.2 状态图

```text
                 enqueue (幂等 operationId)
                               |
                               v
                         +-----------+
                         |  pending  |--settle--------------------------+
                         +-----------+                                |
                          |      ^                                    |
                    lease |      | reconcile(无已提交 result)          |
                          v      |                                    |
                         +-----------+   extract (或 stage)   +-----------+
                         |  leased   |----------------------->| extracted |
                         |(in-flight)|                        +-----------+
                         +-----------+                         |    |    |
                          |      |                             |    |    |
                    fail  |      | complete                    |    |    |
                          v      |                             |    |    |
                     +------------+                            |    |    |
                     | retry_wait |<---- fail (同左) -----------+    |    |
                     +------------+                                 |    |
                          |  attempt >= maxAttempts                 |    |
                          v                                         |    |
                     +---------------+                              |    |
                     | dead_lettered |                              |    |
                     +---------------+                              |    |
                                                                    v    v
                                                              +-----------+
                                                              | committed |
                                                              +-----------+

reconcile: leased/extracted/candidate
  ├─ resultRevisionId 已存在 revisions 表 -> committed（计数 +1）
  └─ 否则 -> pending（清 leaseUntil，nextAttemptAt=0，attempt=max(0,attempt-1)，保留 candidates）
```

### 2.3 迁移表（API 契约）

所有写操作都在一个 `BEGIN IMMEDIATE` 事务内完成；失败自动 `ROLLBACK`。`operationId = sha256("tenantId|workspaceId|ownerId|sourceRef|extractorVersion")` 小写十六进制（与历史非官方 TS 包快照 `operationIdFor` 一致）。

| API | 允许的起始状态 | 目标状态 | 字段/行为 | 幂等/拒绝 |
|---|---|---|---|---|
| `enqueue(scope, sourceRef, extractorVersion, changeReason, candidate?)` | 无（按 operationId 新建） | `pending` | 写治理检查（`MISSING_SOURCE`/`MISSING_CHANGE_REASON`）；`attempt=0`；`candidate` 可空；容量 `max_ingest` 满返回 `MEMORY_QUEUE_FULL` | 同 operationId 已存在则原样返回 id（即使候选不同也不改写） |
| `lease(now, leaseMs)` | `pending`（`nextAttemptAt<=now`）；`retry_wait`（`nextAttemptAt<=now`）；`leased` 且 `leaseUntil<=now` | `leased` | 按 `rowid` 插入顺序选最旧可租记录；`leaseUntil=now+leaseMs`；`attempt+=1`；只返回 1 条 | 无可租返回 `Ok(None)`；`now/leaseMs<0` → `MEMORY_INPUT_INVALID` |
| `extract(op, resultRevisionId)` | `leased`；`extracted` 且 result 相同 | `extracted` | `resultRevisionId=Some(..)`；`leaseUntil=None` | `extracted` 同 result 幂等返回；其他起始状态 → `LEDGER_OUTBOX_TRANSITION_INVALID` |
| `stage(op, candidates[1..8], resultRevisionId)` | `leased`；`extracted` | `extracted` | 校验每个候选（正文/别名上限等）；`candidates=Some(..)`；`leaseUntil=None` | 空列表或 >8 → `MEMORY_INPUT_INVALID`；其他状态 → `LEDGER_OUTBOX_TRANSITION_INVALID` |
| `settle(op, reason)` | 任意非 `committed` | `committed` | `reason ∈ {NoCandidate, Erased}` 写入 `error` 为 `MEMORY_NO_CANDIDATE`/`MEMORY_ERASED_SOURCE`；清 `leaseUntil`/`nextAttemptAt`/`resultRevisionId` | `committed` 幂等返回原记录（不改写原 error） |
| `complete(op, resultRevisionId)` | `leased`/`extracted`/`candidate`/`review` | `committed` | `resultRevisionId=Some(..)`；`error=None`；按 TS 契约保留既有 `leaseUntil`/`nextAttemptAt`（extract/stage/settle 会清 `leaseUntil`） | `committed` 幂等返回首次结果（后续 result 被忽略）；`pending`/`retry_wait`/`dead_lettered` → `LEDGER_OUTBOX_TRANSITION_INVALID` |
| `record_dedupe(op, canonicalMemoryId, at)` | 任意非 `committed` | 不变 | `dedupe.canonicalMemoryId` 合并：首次直接写入，相同 canonical 不重复追加，不同则逗号连接；`at` 覆盖 | `committed` 幂等返回原记录；空 canonical 或 `at<0` → `MEMORY_INPUT_INVALID` |
| `fail(op, error, now)` | `leased`/`extracted` | `retry_wait` 或 `dead_lettered` | `attempt >= maxAttempts` → `dead_lettered`（`nextAttemptAt=None`）；否则 `retry_wait` 且 `nextAttemptAt = now + baseBackoffMs * 2^(attempt-1)`（attempt>=1，饱和计算）；`leaseUntil=None`；`error`≤512 字符（UTF-16 口径） | 其他状态 → `LEDGER_OUTBOX_TRANSITION_INVALID`；`error>512`/`now<0` → `MEMORY_INPUT_INVALID` |
| `reconcile()` | `leased`/`extracted`/`candidate` | `committed` 或 `pending` | 若 `resultRevisionId` 在 `revisions` 存在 → `committed`（`leaseUntil=None`，计数 +1）；否则 → `pending`（`leaseUntil=None`，`nextAttemptAt=Some(0)`，`attempt=max(0,attempt-1)`，保留 `candidates`） | 其他状态跳过；返回“转 `committed` 的个数”（退回 pending 不计入，与 TS 一致） |

**选项**：`LedgerOptions.outbox = OutboxLimits { max_attempts, base_backoff_ms }`，默认 `max_attempts=3`、`base_backoff_ms=1000`（对齐 `DEFAULT_STORE_LIMITS`）；容量仍用 `LedgerOptions.capacity.max_ingest`。

### 2.4 重启恢复

- 文件库重新 `Ledger::open` 后 ingest 表持久化不变；`lease(now, leaseMs)` 在 `leaseUntil <= now` 时可回收崩溃 worker 留下的 `leased` 记录（attempt 继续递增，不依赖先调用 `reconcile`）。
- 崩溃在“结果 revision 已提交、ingest 尚未 complete”窗口时，`reconcile()` 看到 `resultRevisionId` 已存在，将记录置 `committed`，不重复生成记忆（测试用真实文件库重启 + 已提交 revision 验证）。
- 崩溃在“已 stage candidates、根尚未提交”窗口时，`reconcile()` 把记录退回 `pending`，保留 `candidates` 供重试复用，不丢暂存内容。
- 过期 lease 回收与 `reconcile` 都不需要额外锁文件；由 SQLite 事务与账本目录单写者锁共同保证单写者串行。

### 2.5 重复投递幂等

- **入队**：相同 `(scope, sourceRef, extractorVersion)` 的 `enqueue` 始终返回同一个确定性 `operationId`，不改写已有记录，不占新容量。
- **完成/收口/去重**：`complete`、`settle`、`record_dedupe` 对 `committed` 记录直接返回既有记录（`complete` 不改写首次 `resultRevisionId`；`settle` 不改写既有 error；`record_dedupe` 不改写 dedupe）。
- **重复 extract**：`extracted` 上以相同 `resultRevisionId` 再次 `extract` 幂等返回；不同 result 视为非法迁移。
- **重复 stage**：`extracted` 上再次 `stage` 以新批次替换暂存（允许工作重放）；非法起始状态返回稳定码。

### 2.6 与历史非官方 TS 包快照的差异（诚实说明）

| 点 | 历史非官方 TS 包快照 | T-I22 Rust | 原因 |
|---|---|---|---|
| 越状态调用 `extract`/`stage`/`fail`/`complete` | 多数只查记录存在/committed，未逐状态拒绝 | 按 §2.3 迁移表拒绝并返回 `LEDGER_OUTBOX_TRANSITION_INVALID` | 任务明确要求“完整状态与合法迁移”“非法迁移返回稳定拒绝码” |
| `complete` 字段 | 保留既有 `leaseUntil`/`nextAttemptAt` | 对齐 TS（不额外清） | 行为等价基线 |
| `record_dedupe` 重复 canonical | 与整串比较，合并后重复追加 | 对齐 TS（同串不重复，合并后传子项会追加） | 与 TS 源实现一致，测试按契约断言 |
| outbox 锁 | 进程内 `serialize` Promise 链 | SQLite `BEGIN IMMEDIATE` + 目录单写者锁 | Rust 同步单连接/单写者模型 |

### 2.7 outbox 错误码断言

| 场景 | 稳定码 |
|---|---|
| 非法状态迁移（pending 上 extract/stage/fail/complete；committed 上 extract/stage/fail；dead_lettered 上 fail/complete 等） | `LEDGER_OUTBOX_TRANSITION_INVALID`（新码，已登记 docs/deliveries/T-C01/contract-baseline.md §6.6.1） |
| operationId 不存在（extract/stage/settle/complete/record_dedupe/fail） | `MEMORY_NOT_FOUND` |
| 空 source/changeReason | `MEMORY_INPUT_INVALID` + `violations=[MISSING_SOURCE, MISSING_CHANGE_REASON]` |
| 候选非法（aliases>4、长度越界等）、空 extractorVersion、空 stage 列表、>8 候选、`error>512`、负时间/租期 | `MEMORY_INPUT_INVALID` |
| `ingest` 容量已满且非重复 operationId | `MEMORY_QUEUE_FULL` |
| 持久化记录损坏（JSON/枚举/越界） | `MEMORY_STORE_QUARANTINED` |
| SQLite 忙且重试耗尽 | `MEMORY_CONFLICT` |

---

## 3. erasure mark / purge

### 3.1 两阶段语义

```text
active/other ──mark_erasure──► deleted + erasureReceipt{state:"marked", ruleId,
                               previousStatus, previousReceipt, markedAt}
        ▲                                  │
        │                                  ├──rollback_erasure_mark──► 恢复 previousStatus/
        │                                  │                            previousReceipt，删除规则，
        │                                  │                            generation+1
        │                                  └──purge_erasure──► deleted + receipt{state:"purged",
        │                                                         purgedAt, counts, tombstoneRevisionId}
        │                                                         head=__ledger_purged__/<memoryId>
        │
        └── purged 为终态：重复 purge / purge 后回滚 / purge 后 mark
            均返回 LEDGER_PURGE_ALREADY_COMPLETED（不可恢复）
```

**Phase 1 — `mark_erasure(scope, memoryId, rule, markedAt)`**（单事务，规则先写后标记）：

1. 校验 scope、rule（`targetType=memory` 且 `targetId=memoryId`，否则 `MEMORY_INPUT_INVALID`）、`markedAt>=0`。
2. 查当前 scope 的 root：不存在时若同 `memoryId` 存在于其他 scope 返回 `MEMORY_SCOPE_DENIED`，否则 `MEMORY_NOT_FOUND`。
3. receipt 已是 `purged` → `LEDGER_PURGE_ALREADY_COMPLETED`；已是 `marked` 且同 ruleId → 幂等返回既有 mark；同目标不同 ruleId → `MEMORY_CONFLICT`。
4. 容量：目标无既有规则且 `erasure_rules` 达到 `max_erasure_rules` → `MEMORY_CAPACITY_EXCEEDED`；同 target 替换不占新容量。
5. 写入/替换 erasure rule；更新 root：`status='deleted'`、`generation+1`、`erasureReceipt=Some(mark JSON)`；**保留全部 revision 正文与 aliases**，因此仍可 `rollback_erasure_mark`。
6. `read_memory`/`read_history`/`commit_revision`/`put_alias` 经既有擦除门立即不可见/被拒绝（`MEMORY_NOT_FOUND`），不复活。

**Phase 1.5 — `rollback_erasure_mark(scope, memoryId)`**（仅 purge 前）：

- 要求 root 存在且 receipt `state="marked"`；恢复 `previousStatus`/`previousReceipt`，`generation+1`，删除 receipt 中记录的 memory 规则（`ruleId` 匹配）；正文/alias 未动，恢复后可正常读写。
- receipt 无 mark（未标记或已 CAS 删除未走 mark）→ `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`；receipt `state="purged"` → `LEDGER_PURGE_ALREADY_COMPLETED`；跨 scope → `MEMORY_SCOPE_DENIED`。

**Phase 2 — `purge_erasure(scope, memoryId, purgedAt)`**（单事务，任一步失败全量回滚）：

1. 查 root：不存在时同 `memoryId` 在其他 scope → `MEMORY_SCOPE_DENIED`，否则 `MEMORY_NOT_FOUND`。
2. receipt `state="purged"` 或 head 已是 tombstone → `LEDGER_PURGE_ALREADY_COMPLETED`。
3. root 必须 `status='deleted'`（mark 之后或历史非官方 TS 包快照 `compareAndSetRoot(deleted)` 之后）；否则 `MEMORY_NOT_FOUND`（对齐 TS `purgeCommitted`，不提前清正文）。
4. 沿 `headRevisionId -> supersedesRevisionId` **直接遍历 revision 链**（绕过擦除读门，支持“擦除规则不阻止自己的 purge”）；成环/缺链 → `MEMORY_STORE_QUARANTINED`。收集全部待删 revision id、`(subjectId, facetId)` 对、subject 集合。
5. 遍历同 scope 所有 `status <> 'deleted'` 的 root 的 revision 链，计算仍被覆盖的 `(subject, facet)` 与 subject 集合。
6. 计算孤儿 alias 集合：对 purged 链出现过的 `(subject, facet)` 不再被任何存活 root 覆盖 → 删该 facet 的 alias；对 purged 链出现过的 subject 不再被任何存活 root 覆盖 → 删该 subject 的全部 alias（含 subject 级与所有 facet、所有状态 `candidate/active/retired`）；仍被覆盖的 facet/主题 alias 保留。
7. 在内存中构造无正文 tombstone revision（`revisionId="__ledger_purged__/<memoryId>"`，冲突时加 `#n`；`subjectId="erased"`、`facetId="erased"`、`value={"type":"text","text":""}`、`sourceRefs=["erasure:purged"]`、`changeReason="erasure purge tombstone"`、`contentHash="sha256:purged"`、`observedAt=recordedAt=purgedAt`）；校验为合法 `RevisionRecord`。
8. 事务内顺序：插入 tombstone → 更新 root `headRevisionId=tombstoneId`、`erasureReceipt=purged JSON`（保留 `status=deleted` 与 identity）→ 逐个 `DELETE FROM revisions WHERE revisionId=?` 删除原链全部正文 → 逐个删除孤儿 aliases。
9. 任一步 DML 失败（如触发器/约束拒绝、alias 级联失败）映射为 **`MEMORY_PURGE_INCOMPLETE`**（若为 SQLite 忙则保留可重试的 `MEMORY_CONFLICT` 路径），并整事务 `ROLLBACK`：原正文、aliases、root head、receipt（仍为 `marked`）、tombstone 全部回到 purge 前状态。
10. 成功后 root 作为身份证据保留（`roots` 行仍在、`status=deleted`、计数仍占 `maxRoots`）；原 revision id 全部查不到（`get_revision=None`）；`get_revision(tombstoneId)` 只返回无正文标记；`read_memory` 永远 `MEMORY_NOT_FOUND`；`read_history`：有擦除规则 → `MEMORY_NOT_FOUND`，无规则（CAS 删除路径）→ `Ok(vec![])`；重开账本不复活。

### 3.2 崩溃恢复

| 崩溃点 | 恢复后状态 | 处理 |
|---|---|---|
| `mark_erasure` 事务内（规则已写、root 未更新之间） | 事务回滚：规则与 root 均未变 | 重试 `mark_erasure` |
| 仅旧式 `apply_erasure` 已提交、尚未 `mark`（规则先写后标记的间隙） | 规则持久化、读已隐藏（`MEMORY_NOT_FOUND`），root 仍 `active` | 调用 `mark_erasure` 补齐标记（root 存在、规则复用不占新容量），再 `purge_erasure`；测试见 `erasure_recovers_when_crash_happened_between_rule_and_mark` |
| `mark_erasure` 已提交、purge 未开始 | root `deleted` + `marked` receipt，正文仍在但读隐藏 | 可 `rollback_erasure_mark`，或 `purge_erasure`；重启后状态保持 |
| `purge_erasure` 事务内进程崩溃（未提交） | SQLite WAL 回滚整个 purge（子进程 `exit(0)` 实测）：正文/alias/root=marked 完好，无半清理 | 重开后 `purge_erasure` 成功；`erasure_crash_mid_purge_recovers_without_resurrection` |
| `purge_erasure` 已提交后崩溃/重启 | root=purged+tombstone，原正文已删，规则仍在 | 读/历史仍不可见，不复活；重复 purge/rollback 返回 `LEDGER_PURGE_ALREADY_COMPLETED` |

### 3.3 容量与保留策略（按历史非官方 TS 包快照语义）

- **容量按驻留表**：`maxRoots` 含 deleted 身份——purge 后 root 行保留，仍占 `maxRoots`（测试 `erasure_capacity_retention_and_alias_slot_semantics` 断言后续新记忆返回 `MEMORY_CAPACITY_EXCEEDED`）；`maxRevisions` 含历史与 tombstone——purge 删除原链 `N` 条并写入 1 条无正文 tombstone，驻留 revision 数由 `N` 变为 `1`，容量按驻留行计；`maxAliases`/`maxAliasesPerFacet` 在级联删除后释放槽位（同一测试断言新 alias 可写入）；`maxErasureRules` 满时新目标 `mark_erasure` 返回 `MEMORY_CAPACITY_EXCEEDED`，回滚删除规则后槽位可复用；替换同 target 规则不占新容量。
- **保留策略**：`revision.retentionClass` 与 `revision.expiresAt` 是读取/召回策略（历史非官方 TS 包快照 `contracts.ts` 注释“TTL expiry is separate from physical purge”），**不阻止显式擦除 purge**；`permanent` 且 `expiresAt` 很远的记录在 `mark_erasure` + `purge_erasure` 下仍被物理清除（测试覆盖）。本卡不实现自动 TTL 清理/保留期扫描（属后续维护任务）。
- 删除已存在记忆（retire/purge）不受 `maxRoots` 上限阻止；新增记录在容量满时按上表返回稳定码。

### 3.4 erasure 错误码断言

| 场景 | 稳定码 |
|---|---|
| 内存存在但不在绑定 scope（mark/rollback/purge） | `MEMORY_SCOPE_DENIED`（基线码 #32） |
| memory 不存在（任意 scope）/ purge 未标记的 active root / 未删除 root | `MEMORY_NOT_FOUND` |
| purge 已成功后再 purge；purge 后再 rollback 或 mark | `LEDGER_PURGE_ALREADY_COMPLETED`（新码，已登记 docs/deliveries/T-C01/contract-baseline.md §6.6.1） |
| 未标记/无 mark receipt 的 root 执行 rollback | `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`（新码，已登记 docs/deliveries/T-C01/contract-baseline.md §6.6.1） |
| 标记时同一 memory 已被不同 ruleId 标记 | `MEMORY_CONFLICT` |
| 非 memory 目标规则用于 `mark_erasure`、负时间戳、非法规则字段 | `MEMORY_INPUT_INVALID` |
| `max_erasure_rules` 超限 | `MEMORY_CAPACITY_EXCEEDED` |
| purge 中 revision/alias 删除或 tombstone 写入失败（级联失败） | `MEMORY_PURGE_INCOMPLETE`（基线码 #29），整事务回滚 |

---

## 4. alias purge 级联

### 4.1 引用关系与级联规则

- 账本内 alias 的身份为 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang), kind, normalized)`，语义上引用 `revisions.subjectId` / `revisions.facetId`（同 scope）；schema 未建跨表 FK（历史非官方 TS 包快照六表原样），因此由 purge 事务按引用覆盖关系应用级联。
- 覆盖判定（与历史非官方 TS 包快照 `stillCovered` 等价）：同 scope 内所有 `status <> 'deleted'` 的 root，沿其 head revision 的 `supersedesRevisionId` 链收集 `(subjectId, facetId)` 对与 `subjectId` 集合。
- 级联删除：
  - 对被 purge 链出现过的 `(subject, facet)`，若没有任何存活 root 覆盖该对，删除该 subject+facet 的全部 alias；
  - 对被 purge 链出现过的 subject，若没有任何存活 root 覆盖该 subject，删除该 subject 的全部 alias（含 `facetKey=""` 主题级与所有 facet 级）；
  - 仍被存活记忆覆盖的 facet/主题 alias 保留（如另一个记忆仍覆盖 `desk/color`，`desk/color` 的 alias 不删；另一 facet 仍存在时主题级 alias 保留）；
  - 删除不区分 alias 状态：`candidate`/`active`/`retired` 的孤儿 alias 均物理删除；
  - 其他 subject 的 alias 不受影响。
- **索引条目**：ledger 内没有独立的 alias 索引表；`aliases` 表的唯一索引 `aliases_identity(... lower(lang) ...)` 由 SQLite 随 `DELETE` 原子维护，不会留下悬挂索引项。冷索引/别名向量索引（`dao-memory/src/alias-vector-index.ts` 等）属于上层存储/后续任务，不在六表账本 patch 内；上层在调用 purge 后仍按 `admin.ts` 的 `dropIndexed` 逻辑清理，文档与测试明确不冒充其已验证。
- **facet schema**：`facet_schemas` 是按 `objectType/facetId/version` 共享的版本化定义表，不被单个 memory 拥有；purge 不删除 `facet_schemas`，也不存在 alias→facet_schema 的悬挂引用（schema 无 scope/memory 外键）。
- **禁止悬挂引用**：测试用原生 SQLite 在 ledger 关闭后独立检查：`PRAGMA integrity_check == ok`，且每条剩余 alias（含主题级）都被至少一个非删除 root 的 revision 链覆盖；同时断言被删记忆的 facet/主题 alias 计数为 0。
- **整事务回滚**：alias 删除发生在同事务内的 revision 删除之后；测试通过注入 `BEFORE DELETE ON aliases` 的 `RAISE(ABORT)` 触发器使级联失败，验证返回 `MEMORY_PURGE_INCOMPLETE` 且 root head/receipt（仍 `marked`）、全部原 revision、全部 alias、tombstone 全部回滚，无半清理；移除触发器后重试 purge 成功。

---

## 5. 单写者拒绝与文件锁

### 5.1 机制

- 锁文件：`<canonical-ledger-dir>/.dao-ledger.writer.lock`（常量 `WRITER_LOCK_FILE`）；目录经 `create_dir_all` 后 `std::fs::canonicalize` 规范化，**锁作用域为账本目录**（同一目录下第二个写者——包括同一路径不同拼写或同目录另一 db 文件——均被拒绝；内存库不取锁）。
- 获取时机：`Ledger::open_with_options` 在创建 SQLite `Connection` 与 `initialize` **之前**获取锁；锁 guard 存入 `Ledger.writer_lock`，随 `Ledger` 释放；打开失败（版本不兼容/损坏等）时局部 guard 自动 drop 释放。
- 获取方式：`std::fs::File::try_lock()`（Rust 1.100.1 标准库稳定 API；Linux 底层 `flock`，Windows 底层 `LockFileEx` 风格字节锁），配合进程内 `Mutex<HashSet<PathBuf>>` 目录登记；遇到占用立即返回 `LEDGER_WRITER_LOCKED`，**不进入 `busy_timeout`/重试睡眠**。
- 释放：`Drop` 从进程内登记移除并 `unlock`；进程退出/崩溃时 OS 自动释放文件锁；锁文件本身不删除（避免 unlink 竞争，残留空文件不影响下次 `try_lock` 成功）。
- 稳定码：`LEDGER_WRITER_LOCKED`（新码，已登记 docs/deliveries/T-C01/contract-baseline.md §6.6.1）；非 `WouldBlock` 的 I/O 错误映射为 `MEMORY_STORE_QUARANTINED`（不误报锁占用）。

### 5.2 行为矩阵

| 场景 | 结果 | 证据（测试） |
|---|---|---|
| 同进程第二次 `Ledger::open` 同目录 | 立即 `LEDGER_WRITER_LOCKED` | `single_process_second_writer_is_rejected_and_drop_releases_lock` |
| 第一个 `Ledger` `drop` 后重开 | 成功，可读写 | 同上 |
| 同一目录不同拼写 `nested/../ledger.sqlite` | 规范化后同目录 → 拒绝 | `lock_is_directory_scoped_and_in_memory_ledgers_do_not_conflict` |
| 同目录另一个 `other.sqlite` | 目录级锁 → 拒绝 | 同上 |
| 两个 `open_in_memory` 并发 | 不冲突、不取锁、`has_writer_lock()==false` | 同上 |
| 第二个写者存在时尝试，`busy_timeout=5000ms` | <500ms 内拒绝，不等待超时 | `writer_lock_rejection_is_immediate_not_busy_wait` |
| 第一次打开因格式不兼容/损坏失败 | 失败时锁已释放，同目录合法库可打开 | `failed_open_releases_the_writer_lock` |
| 子进程持有锁，父进程打开 | `LEDGER_WRITER_LOCKED` | `second_process_writer_is_rejected_and_lock_recovers_after_crash_exit` |
| 子进程在持有锁时 `std::process::exit(0)`（模拟崩溃不跑 Drop） | 父进程重开成功，数据完好，锁文件可残留 | 同上 |
| 文件库重开（正常/崩溃） | 锁可重复获取，不留死锁 | 同上与所有重启测试 |

---

## 6. Windows 路径与锁行为（说明；Windows 未实测）

> **状态声明**：本卡所有构建、测试、锁实验均在 Linux x86_64（Debian 13，内核 6.18.5）执行；**Windows x64 未构建、未运行、未实测**。以下为设计与风险说明，不构成 Windows 通过结论；Windows 实际证据归 T-V30（用户本地 Windows x64）。

### 6.1 路径行为差异

| 主题 | Unix/Linux（本卡实测） | Windows 预期/差异 | 风险与未验证项 |
|---|---|---|---|
| 分隔符 | `/`；`Path` 原生拼接 | `\` 为主，`/` 多数 API 也接受；`std::path::Path` 处理分隔符，文档与代码均用 `Path`/`PathBuf`，不手拼字符串路径 | 测试字符串含 `/`；混合分隔符、相对路径与 `.`/`..` 仅经 `canonicalize` 部分覆盖；Windows 归一化未实测 |
| 大小写敏感 | 区分大小写（`Ledger.sqlite` 与 `ledger.sqlite` 是不同文件） | NTFS 默认大小写不敏感（`Ledger.sqlite` 与 `ledger.sqlite` 同一文件）；本卡锁键取 `canonicalize(parent)` 的目录路径，目录大小写差异规范到同一目录；锁文件固定小写 `.dao-ledger.writer.lock`，NTFS 上不同大小写写法指向同一文件，OS 锁仍生效 | 进程内登记键依赖 `canonicalize` 返回的实际目录大小写；不存在的目录/网络盘/大小写保留目录（per-directory case sensitivity）行为未验证；建议 T-V30 用大小写混合路径实测 |
| 长路径 | 无 260 限制；本卡临时目录路径短 | 默认 `MAX_PATH=260`；需 `longPathAware` 清单或 `\\?\` 前缀；Rust `canonicalize` 在 Windows 通常返回 `\\?\` 扩展前缀，锁文件路径也继承；SQLite（`libsqlite3-sys` bundled）与 Windows API 对长路径/扩展前缀支持需实测 | **完全未验证**：>260 字符路径、深层目录、UNC 路径、网络共享路径可能打开/建锁失败或行为不同；建议部署使用短根目录或启用系统长路径策略，T-V30 覆盖 |
| 保留名/结尾字符 | 普通文件名 | Windows 保留设备名（`CON`, `PRN`, `AUX`, `NUL`, `COM1` 等）、结尾点/空格、8.3 短名、符号链接/重解析点（junction）有特殊规则 | 代码未特殊规避；未验证；风险为路径别名指向同一物理目录时可能绕过进程内登记（OS 文件锁仍按底层文件生效） |
| 文件锁文件同目录 | `.dao-ledger.writer.lock` 与 SQLite 的 `-wal`/`-shm` 同目录 | 锁文件与 WAL/SHM 同目录；Windows 打开文件后重命名/删除可能因共享模式失败；备份/同步工具（OneDrive/杀软）可能临时持句柄 | 未验证；锁文件常驻（不 unlink），不会因删除竞争出错，但清理/备份需知晓该文件 |
| `canonicalize` | 解析 symlink 与 `..` | Windows 解析 junction/symlink 并返回 `\\?\` 前缀；对不存在目标可能失败（本卡先建父目录再规范化） | 网络映射盘/权限受限目录的规范化行为未验证 |

### 6.2 文件锁语义差异

| 维度 | Linux `flock`（本次实测） | Windows `std::fs::File::try_lock`（LockFileEx 风格） | 影响/未验证风险 |
|---|---|---|---|
| 锁类型 | 建议性（advisory）：不阻止未加锁进程直接读写文件 | Windows 字节范围锁通常为**强制**语义（其他进程读写被锁区域可能失败），且受共享打开模式影响 | 我们的锁文件独立于 SQLite 数据文件，不锁正文；但外部工具若直接打开锁文件/数据文件行为不同；未实测 |
| 同进程二次打开 | 独立 open file description 的 `try_lock` 返回 `WouldBlock`（已实测），并叠加进程内目录登记 | 预期 `WouldBlock`/OS 错误；叠加同一进程内目录登记 | Windows 同进程行为依赖 std 实现，未实测 |
| 崩溃释放 | 进程退出/被杀后内核自动释放；锁文件可残留（测试验证） | 进程退出/终止后 OS 关闭句柄并释放字节锁；锁文件可残留 | 预期一致但未实测；断电/BSOD 后文件系统恢复属 OS 责任 |
| 跨主机/网络文件系统 | 本地 ext4/xfs 实测；NFS 等未测 | SMB/UNC 上 LockFileEx 语义、延迟、断线释放不确定 | **高风险未验证**：不建议把账本目录放网络共享；若必须使用需 T-V30/部署专项验证 |
| 与 SQLite `busy_timeout` 关系 | 目录锁先于 SQLite；被拒绝立即返回，不进入 busy 等待 | 同上 | 两把锁正交：目录锁防第二实例；SQLite 锁防同一连接外的底层并发（如外部工具/旧测试 raw 连接） |
| 杀软/索引器/同步器 | 未遇到 | 可能临时持有/扫描锁文件或 SQLite 文件，导致 `WouldBlock` 或延迟 | 未验证；错误映射：锁占用 → `LEDGER_WRITER_LOCKED`，其他 I/O 错误 → `MEMORY_STORE_QUARANTINED` |
| WAL/-shm 共享冲突 | WAL 文件同目录；多连接另由 SQLite 管理 | Windows 上文件句柄共享/mandatory lock 可能导致 `SQLITE_BUSY`/共享冲突；`busy_timeout=5000` 与重试逻辑保留 | 未验证；Windows 实测需观察 `-wal`/`-shm` 清理与重命名 |

### 6.3 Windows 未验证项清单（交 T-V30）

1. `cargo test --workspace` 在 Windows x64 + Rust 1.100.1 + MSVC 的完整结果（含 bundled SQLite 编译）。
2. 大小写不敏感路径（不同大小写拼写同一库/同目录锁）、长路径（>260）、UNC/映射盘、junction/symlink 下锁与打开行为。
3. 进程持有锁期间被强杀/崩溃后，第二进程锁恢复与 WAL 恢复；锁文件残留不阻塞。
4. Windows `LockFileEx` 强制锁与杀软/同步器/备份工具（VSS）并发下的行为与错误码映射。
5. 多进程并发写同一目录（应恰好一个成功、其余 `LEDGER_WRITER_LOCKED`）与并发读/管理工具交互。
6. 路径含非 ASCII/中文、空格、结尾点/空格、保留设备名时的错误处理（应为明确错误，不得静默换文件）。

---

## 7. 错误码与交付时点待裁定清单（T-I22 阶段快照；2026-12-20 已裁定/登记于 docs/deliveries/T-C01/contract-baseline.md §6.6.1，当前权威见 docs/rust-rewrite/ledger-lifecycle.md）

### 7.1 基线 `40+1` 内本卡新实现的码（2 个，沿用基线语义，非新码）

| 基线编号 | 稳定字符串 | 枚举 | 本卡触发 |
|---:|---|---|---|
| §6.1 #29 | `MEMORY_PURGE_INCOMPLETE` | `MemoryPurgeIncomplete` | purge 事务内 revision/tombstone/alias 删除写入失败（含级联失败），整事务回滚 |
| §6.1 #32 | `MEMORY_SCOPE_DENIED` | `MemoryScopeDenied` | mark/rollback/purge 的 `scope` 与目标 memory 所属 scope 不一致（且目标 memory 存在于其他 scope） |

### 7.2 不在基线 40 个 `MEMORY_*` 内的新格式新增码（4 个；交付时待裁定，2026-12-20 已裁定登记）

> **裁定指引（2026-12-20，DR-02）**：本文所列 4 个生命周期稳定码已于 2026-12-20 由管理侧裁定（见 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.1），并已作为**新格式新增码**登记于 `contract-baseline.md` §6.6；该表共 **5 个新格式码**：T-I11 的 `LEDGER_FORMAT_VERSION_UNSUPPORTED` + 本任务 4 个（`LEDGER_OUTBOX_TRANSITION_INVALID`、`LEDGER_PURGE_ALREADY_COMPLETED`、`LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`、`LEDGER_WRITER_LOCKED`）。本文（含 §7.2 表及 §2.7/§3.4/§5.1/§11.1 等处）出现的「待裁定」表述**仅记录交付当时状态**；如有冲突，以 `contract-baseline.md` §6.6 与上述裁定记录为准。 【外部历史】
>
> 以下 4 个为 T-I22 账本生命周期新增稳定码，**不在 T-C01 §6.1 基线 40 个 `MEMORY_*` 内**，按任务要求逐条列明、不静默新增；实现与测试已按稳定字符串固化，调用方可按枚举/字符串分支。

| # | 稳定字符串 | 枚举变体 | 触发条件 | 状态 |
|---:|---|---|---|---|
| 1 | `LEDGER_OUTBOX_TRANSITION_INVALID` | `LedgerOutboxTransitionInvalid` | outbox 操作在非法起始状态执行（如 pending 上 extract/stage/fail/complete、committed 上 extract/stage/fail、dead_lettered 上 fail/complete） | **已登记**（`docs/deliveries/T-C01/contract-baseline.md` §6.6.1；新格式新增，来源 T-I22） |
| 2 | `LEDGER_PURGE_ALREADY_COMPLETED` | `LedgerPurgeAlreadyCompleted` | 已 purge（receipt `purged`/tombstone head）后再次 purge、rollback 或 mark | **已登记**（同上，§6.6.1） |
| 3 | `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` | `LedgerErasureRollbackUnavailable` | 对未 mark 或 receipt 非 `marked` 的 root 调 rollback | **已登记**（同上，§6.6.1） |
| 4 | `LEDGER_WRITER_LOCKED` | `LedgerWriterLocked` | 同账本目录已有活动写者（同进程或跨进程），第二个写者被拒绝 | **已登记**（同上，§6.6.1） |

- `LedgerErrorCode::IMPLEMENTED` 保持 T-I11 的 7 项不变（兼容既有断言）；新增 `LedgerErrorCode::LIFECYCLE_IMPLEMENTED` 列出上述 6 项（2 基线 + 4 新码）。
- 未实现/未新增其它码；不修改任何既有基线 `MEMORY_*` / `LEDGER_FORMAT_VERSION_UNSUPPORTED` 语义。

---

## 8. 依赖、`unsafe` 与审计（T-I22 阶段快照）

- **依赖**：未新增任何直接或传递依赖；`Cargo.toml`/`Cargo.lock` 与 T-I11 相同。第三方直接依赖 **3**（`rusqlite 0.44.0`、`serde_json 1.0.157`、`unicode-normalization 0.1.25`，≤10）；按 T-I11 同步后的 `check-deps.py` 三档口径：**tier1 硬预算（判定用）目标过滤 normal 外部 16**（直接 3 + 纯传递 13，≤60）、**tier2 全量审计 lockfile 外部 31**（含 5 个 build-only，≤60）、**tier3 实际编译 16**（与 tier1 MATCH）；未过滤 metadata normal=26 仅用于解释差额、不作判定；无 `tokio`/`sqlx`/`napi`/`napi-derive`。SHA-256 使用本文件内纯 Rust 实现（`outbox.rs`），不引入哈希 crate。
- **`unsafe`**：核心 crate 维持 `#![forbid(unsafe_code)]`；`scripts/check-unsafe.sh` 报 `crates_checked=4`、`unsafe_token_occurrences=0`、`RESULT=PASS`。
- **审计**：`cargo deny check` 退出 0（`advisories ok, bans ok, licenses ok, sources ok`）；`cargo audit` 退出 0（扫描 Cargo.lock 35 个包，0 漏洞）。T-I22 交付时许可证清单按 T-I10/T-I11 口径“待用户确认”；T-L03 沿用 T-B04 的 7 项 SPDX 白名单与 copyleft 拒绝族后，当前状态为**许可证清单与拒绝族待用户最终确认**，以 `workspace-skeleton.md` §6、`deny.toml` 与 `deliveries/T-L03/evidence/` 为准。 【外部历史】
- 未写入密钥、`.env*`、个人数据或未脱敏日志；测试数据全部为合成构造或 T-B02 合成夹具。

---

## 9. 测试与真实输出

### 9.1 测试清单（T-I22 阶段快照；T-I22 新增 30 个，与 T-I11 基线合计 53 个用例）

| 测试文件 | 用例数 | 分类（正常 / 边界·拒绝 / 辅助） | 覆盖摘要 |
|---|---:|---|---|
| `tests/outbox_lifecycle.rs` | 9 | 7 正常·边界 / 2 拒绝 | T-B02 `outbox-natural.json`/`outbox-boundary.json` 直读回环与确定性 `operationId`；enqueue 幂等；lease→extract→stage→complete；退避/死信；文件库重启、过期 lease 回收、stage 保留、reconcile（已提交 revision → committed；无 revision → pending 保留 candidates）；settle/dedupe 幂等；非法迁移 `LEDGER_OUTBOX_TRANSITION_INVALID`；治理/容量/输入错误码与具体 `violations`；`OutboxLimits` 可配置 |
| `tests/erasure_lifecycle.rs` | 10 | 7 正常·崩溃 / 2 拒绝 / 1 子进程辅助 | mark 保留正文但读隐藏；rollback 恢复状态/规则；purge 物理删除+不可逆+重启不复活；T-B02 `ledger-v12-boundary.json` 已删除根 purge 与 CAS 删除路径；规则先写后标记崩溃间隙恢复；`retentionClass=permanent/expiresAt` 不阻止 purge；`maxRoots`/`maxAliases`/`maxErasureRules` 容量语义；越权/未标记/重复/回滚拒绝码；级联失败整事务回滚（`MEMORY_PURGE_INCOMPLETE`）；子进程未提交 purge 崩溃回滚 |
| `tests/alias_cascade.rs` | 5 | 3 正常 / 2 拒绝 | 孤儿 facet/主题 alias 删除、共享 facet/主题保留；retired/candidate/active 全状态级联；其他 subject 不受影响；拒绝/回滚操作不触发级联；alias 删除失败整事务回滚；原生 SQLite `PRAGMA integrity_check` + 覆盖关系校验“无悬挂 alias” |
| `tests/ledger_writer_lock.rs` | 6 | 3 正常 / 2 拒绝 / 1 子进程辅助 | 同进程第二写者 `LEDGER_WRITER_LOCKED`、drop 释放；目录级锁（不同拼写/同目录另一 db 文件）、内存库不冲突；拒绝耗时 <500ms（不等待 5000ms busy_timeout）；打开失败释放锁；跨进程子写者拒绝、子进程 `exit(0)` 崩溃后锁恢复且数据完好 |
| T-I11 基线（5 文件） | 23 | — | 既有 23 个用例保持通过（22 passed / 1 ignored：六表夹具 13、并发 6 中 5 passed + 子进程辅助 1 ignored、骨架自检 4） |
| **合计** | **53** | 30 新增 | **52 passed / 0 failed / 1 ignored** |

说明：`erasure_crash_child_helper` 与 `writer_lock_child_helper` 是子进程辅助测试（无环境变量时直接返回并计为通过，真实行为在父测试 spawn 的子进程中发生）。本卡这两个辅助**未标 `#[ignore]`、空跑计入 passed**，与 T-I11 已标 `#[ignore]` 的 `crash_child_helper` 口径**不一致**；该不一致已登记为 `U-03`。计数口径按实测 **52 passed / 0 failed / 1 ignored**（T-I11 侧的 1 ignored 仅为其 `crash_child_helper`）。

### 9.2 测试夹具与等价构造

- 直接读取 T-B02 合成夹具（不修改/不复制，定位顺序同 T-I11 `common::fixture_root`）：`outbox/outbox-natural.json`、`outbox/outbox-boundary.json`、`ledger/ledger-v12-boundary.json`（另 `erasure` 夹具既有路径由 T-I11 测试覆盖）。
- 其余状态/容量/锁/崩溃/级联场景用等价构造（`RevisionRecord`/`IngestCandidate`/`AliasRecord` JSON 构造、临时 SQLite 文件、原生触发器注入失败、子进程崩溃）覆盖；不冒充真实旧数据验收。
- 每个测试类均满足“≥3 正常 + ≥2 边界/拒绝”，并逐项断言具体稳定错误码（字符串/枚举）。

### 9.3 真实命令与输出摘要（T-I22 阶段快照）

环境按 T-B01 §8 复现：`sudo ... apt-get install -y build-essential`（代理），Rust 1.100.1 使用 `/home/trae/.cargo/bin`（`RUSTUP_HOME=/home/trae/.rustup`）。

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

`cargo check --workspace --all-targets --locked`（exit=0）：

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.86s
```

`cargo test --workspace --locked`（exit=0）：

```text
dao-core unittests src/lib.rs                 1 passed; 0 failed; 0 ignored
dao-core tests/alias_cascade.rs               5 passed; 0 failed; 0 ignored
dao-core tests/erasure_lifecycle.rs          10 passed; 0 failed; 0 ignored
dao-core tests/ledger_concurrency.rs          5 passed; 0 failed; 1 ignored
dao-core tests/ledger_fixtures.rs            13 passed; 0 failed; 0 ignored
dao-core tests/ledger_writer_lock.rs          6 passed; 0 failed; 0 ignored
dao-core tests/outbox_lifecycle.rs            9 passed; 0 failed; 0 ignored
dao-ipc-protocol unittests src/lib.rs         1 passed; 0 failed; 0 ignored
dao-plugin-sidecar unittests src/main.rs      1 passed; 0 failed; 0 ignored
dao-standalone unittests src/main.rs          1 passed; 0 failed; 0 ignored
doc-tests dao_core / dao_ipc_protocol          0 passed; 0 failed; 0 ignored
合计                                          52 passed; 0 failed; 1 ignored（53 个用例）
```

`python3 scripts/check-deps.py`（exit=0）：

```text
TARGET=x86_64-unknown-linux-gnu
workspace_members=4
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 4/4)
[tier1:hard_budget] tier1_direct_runtime_dependencies=3 (limit=10) PASS
[tier1:hard_budget] tier1_external_total=16 (limit=60) PASS
[tier2:lock_audit]  tier2_external_total=31 (limit=60 conservative reference) PASS
[tier3:actual_build] tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
forbidden_dependencies=none (tokio/sqlx/napi/napi-derive) PASS
dependency_rust_version_compat=OK (all 31 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS
```

`bash scripts/check-unsafe.sh`（exit=0）：

```text
crates_checked=4
forbid_unsafe_code=OK (4/4 crate roots)
unsafe_token_occurrences=0
RESULT=PASS
```

`cargo deny check`（exit=0）：

```text
advisories ok, bans ok, licenses ok, sources ok
```

`cargo audit`（exit=0）：

```text
Loaded 1663 security advisories
Scanning Cargo.lock for vulnerabilities (35 crate dependencies)
（0 vulnerabilities）
```

干净应用与验证记录见交付 `evidence/clean-apply.log`、`evidence/clean-verify.log`、`evidence/sha256sums-clean.txt`。 【外部历史】

---

## 10. 手工步骤（T-I22 阶段快照）

### 10.1 环境复现（新沙箱）

按 `docs/deliveries/T-B01/env-baseline.md` §8：

```bash
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 install -y build-essential
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_HOME=/home/trae/.rustup CARGO_HOME=/home/trae/.cargo
rustc --version && cargo --version && gcc --version | head -1 && make --version | head -1
```

### 10.2 应用补丁与验证

前置：空仓库或功能分支；依次应用 T-I10 骨架、T-I11 基础账本、本卡 T-I22 增量补丁（不修改主仓库根）。

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-clean && mkdir -p <历史工作区>/dsh-dao-rust-clean
cd <历史工作区>/dsh-dao-rust-clean
git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply       "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply       "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply --check "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply       "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
cargo deny check
cargo audit
```

期望：check/test 退出 0（52 passed / 0 failed / 1 ignored，共 53 个用例）；deps `direct=3 / tier1=16 / tier2=31 / tier3=16 / RESULT=PASS`；unsafe `RESULT=PASS`；deny 四类 ok；audit 0 漏洞。夹具路径若不同，设置 `DAO_SYNTHETIC_FIXTURES` 或将 T-B02 夹具复制到 `fixtures/rust-rewrite-synthetic/`（定位顺序见 T-I11 `ledger-format.md` §6.2）。

### 10.3 回滚

```bash
git apply -R "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
```

或丢弃干净验证目录；未改主仓库根与历史非官方 TS 包快照/既有交付物。

### 10.4 失败重试速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `LEDGER_WRITER_LOCKED` | 同账本目录已有活动 `Ledger` 写者（含同进程/同目录另一 db/崩溃进程锁未释放前的极短窗口） | 先关闭旧实例/等待持锁进程退出；崩溃进程退出后 OS 自动释放，无需手删 `.dao-ledger.writer.lock` |
| `LEDGER_OUTBOX_TRANSITION_INVALID` | 在非法状态调用 extract/stage/fail/complete（如未 lease 先 extract、committed 再 fail） | 按 §2.3 迁移表先 lease/重置 |
| `MEMORY_PURGE_INCOMPLETE` | purge 事务内 revision/alias 删除失败（触发器、损坏、磁盘错误）；已整事务回滚 | 修复根因/移除故障触发器后重试；状态仍为可重试的 `marked` |
| `LEDGER_PURGE_ALREADY_COMPLETED` | 重复 purge / purge 后 rollback / purge 后 mark | 终态不可逆；如需新记忆使用新 `memoryId` |
| `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` | root 未 mark 或无 `marked` receipt | 仅对 `mark_erasure` 成功且未 purge 的 root 回滚 |
| `MEMORY_SCOPE_DENIED` | scope 与 memory 所属 scope 不一致 | 使用宿主绑定的正确 scope |
| 夹具未找到 panic | T-B02 共享路径不同且未设环境变量 | 设 `DAO_SYNTHETIC_FIXTURES` 或复制 `fixtures/rust-rewrite-synthetic/` |
| `cargo deny` 报许可证 | `deny.toml`/白名单不匹配 | 使用当前 `deny.toml`（7 项 SPDX 白名单；拒绝 copyleft 族）并运行 `python3 scripts/check-license-policy.py`；许可证清单与拒绝族待用户最终确认（见 `workspace-skeleton.md` §6） |

---

## 11. 交付物、约束核对与风险

### 11.1 约束核对

| 约束 | 结果 | 证据 |
|---|---|---|
| 核心 crate 禁 `unsafe` | 通过：4/4 crate 根 `#![forbid(unsafe_code)]`，`unsafe` token 0 | `check-unsafe.sh` |
| 不引入 tokio/sqlx/napi | 通过：无这些直接/传递依赖 | `check-deps.py` |
| 新增依赖登记且 ≤10 直接 / ≤60 传递 | 通过：无新增依赖；直接 3、tier1 16、tier2 31、tier3 16（均 ≤60） | `check-deps.py`、`cargo metadata --locked` |
| `cargo deny`/`audit` 0 错误 | 通过：deny 四类 ok、audit 0 漏洞 | 证据日志 |
| 新码列明待裁定 | 通过：4 个新码在 §7 单列并标注“待裁定”；2 个基线码按基线语义实现 | 本文件 §7 |
| 不改六表结构与基础语义 | 通过：DDL/表/索引/触发器/版本不变；新增代码仅在既有表上做状态迁移/删除；唯一新增标记行是 `revisions` 中的无正文 tombstone（不新增表/列） | `schema.rs` 未改；T-I11 测试全通过 |
| 不做迁移工具/UI/Remote | 通过：未实现 T-I13/UI/Remote | 范围见 §1.2 |
| 每类 ≥3 正常 + ≥2 边界/拒绝 | 通过：outbox 7+2、erasure 7+2、alias 3+2、lock 3+2（+2 子进程辅助） | §9.1 |
| Windows 说明诚实标注未实测 | 通过：§6 明列未验证项与风险，未宣称 Windows 通过 | 本文件 §6 |

### 11.2 风险与未决

1. **Windows 全量未实测**：路径大小写/长路径/强制锁/WAL 共享/网络盘风险见 §6；需 T-V30 在 Windows x64 本地实测后再给平台结论。
2. **4 个新格式错误码已裁定登记**：`LEDGER_OUTBOX_TRANSITION_INVALID`、`LEDGER_PURGE_ALREADY_COMPLETED`、`LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`、`LEDGER_WRITER_LOCKED` 已于 2026-12-20 按 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.1 裁定，作为新格式新增码登记于 `contract-baseline.md` §6.6（共 5 个新格式码：T-I11 的 `LEDGER_FORMAT_VERSION_UNSUPPORTED` + 本任务 4 个）；本文「待裁定」表述仅记录交付当时状态，冲突时以 §6.6 与裁定记录为准。 【外部历史】
3. **tombstone 行占用 1 条 revision 驻留**：purge 后 root 身份保留且 FK 不悬挂，代价是 `revisions` 留下 1 条无正文 tombstone（`subjectId/facetId="erased"`），影响 `maxRevisions` 计数与 `get_revision(tombstoneId)` 可见性；原正文与原始 subject/facet 均已物理删除。
4. **alias 级联范围**：只覆盖 ledger 内 `aliases` 表；冷索引/别名向量索引等外部索引由上层/后续任务处理（不在六表账本内），上层仍需调用 `dropIndexed` 语义保证缓存/向量不悬挂。
5. **目录级锁粒度**：同一账本目录只允许一个 `Ledger` 实例（同目录不同 db 文件也会冲突）；这是按“同一账本目录第二个写者拒绝”的任务口径设计。若未来同目录需放多个独立账本，需改为按文件加锁并另立任务验收。
6. **`complete` 保留 `leaseUntil`**：为对齐 TS 契约未额外清理；若后续希望 completed 行清空租约字段，属行为变更需单独裁定/验收。
7. **许可证清单**：`Zlib`（`foldhash`）等许可证白名单在本卡交付时沿用 T-I11 标注“待用户确认”；T-L03 后以 `workspace-skeleton.md` §6 的 7 项 SPDX 白名单、copyleft 拒绝族与“许可证清单与拒绝族待用户最终确认”标注为准。

### 11.3 交付目录内容

`docs/deliveries/T-I22/`：

- `T-I22-ledger-lifecycle.patch`（基于 T-I10 + T-I11 的干净增量补丁）
- `ledger-lifecycle.md`（本文件，对应仓库 `docs/rust-rewrite/ledger-lifecycle.md`）
- `evidence/`：`env-versions.txt`、`cargo-check.log`、`cargo-test.log`、`deps.log`、`unsafe.log`、`cargo-deny.log`、`cargo-audit.log`、`clean-apply.log`、`clean-verify.log`、`sha256sums-clean.txt` 【外部历史】
- `FILES.tsv`、`SHA256SUMS.txt`（交付目录文件数与 SHA-256 清单；任务卡申报文件数与字节数以最终交付目录为准）

未修改主仓库根、历史非官方 TS 包快照与 T-I10/T-I11/T-B01/T-B02/T-C01 既有交付物；未写入密钥、`.env*`、个人数据或未脱敏日志。
