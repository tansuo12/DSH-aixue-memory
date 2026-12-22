# T-V24 独立验证报告 — T-I24 12 个模型工具注册与处理器

> **历史快照声明（2026-12-21 补充）**：本报告是 2026-12-20 对 T-I24 交付时点的独立验证记录，
> 保留原文。文中涉及 `outputSchema` 的断言记录的是当时实现；2026-12-21 已从
> `ToolSpec::to_json()` 移除 `outputSchema: {"type":"string"}`（MCP 客户端要求其为 object），
> 当前 MCP 工具声明与验证以 `docs/rust-rewrite/mcp-tools.md` 为准。

| 项 | 值 |
|---|---|
| 任务卡 | T-V24 独立验证 12 个模型工具（责任角色：`dsh-test-engineer`；独立于实现者） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `deliveries/T-I24/`：18 文件 / 405303B；补丁 `T-I24-tools-registry.patch` 268848B / `11ecf0a91b8d69da03c689114cf64205263f878dee404a44fd293caafa04583c`；文档 `tools-registry.md` 27597B / `9f4406a745954014033b632999b412a9502f97275f34a4be8b0b4e4b1fbf92a8`；`FILES.tsv` `7795d652…`；`SHA256SUMS.txt` `55e2e37a…`；`evidence/` 14 份 【外部历史】 |
| 当前链 | T-I10 → T-I11 → T-I22 → T-I12(`f67907e8…`) → T-I16(`e03ba31f…`) → T-L03 v4(`8ea044d5…`) → T-I14(`650d533f…`) → T-I15(`aa9692e6…`) → T-I23(`74e18c59…`) → T-I24(`11ecf0a9…`) |
| 环境 | Linux x86_64（6.18.5），rustc/cargo 1.100.1，cargo-deny 0.22.3，cargo-audit 0.23.0，Python 3.13.5，python-zig 0.16.0；`CARGO_NET_OFFLINE=true`；无系统 gcc，临时 zig cc/ar 包装仅用于环境适配（不进入仓库） |
| 唯一主交付物 | 本文件 `verification/T-V24-tools-verify.md` + `verification/T-V24-evidence/` 【外部历史】 |

---

## 1. 结论

**通过（PASS）。**

未发现针对 T-I24 验收条件的高/中/低实现缺陷；13 项独立探针测试全部通过（`probe-t24.log`，exit 0）。实现方声明逐项独立复核一致：12 工具（7 核心 + 5 P2）名称/schema/必填/可选/输出结构/语义与 T-C01 §3.1 及 T-I14 `tool_contracts()` 完全一致；P2 默认关闭、禁用零副作用（状态文件内容/mtime、目录条目、线程数前后完全一致，且未构造 P2 运行时）；能力守卫、参数校验、语义边界、并发/幂等、测试自数与门禁、错误码均通过。

| # | 验证项 | 结论 | 独立证据退出码 |
|---:|---|---|---:|
| 1 | 取件哈希/清单、共享盘 cmp；干净链正向/反向/再应用与整链重放 | 通过 | 0（`sha256sum -c` 17/17 OK；`diff -rq` 0；链各步 CHECK/APPLY/REV/REAPPLY/REPLAY=0） |
| 2 | 契约对照（名称、schema、必填/可选、返回结构、语义） | 通过 | 0（`probe_contract_12_tools_schema_and_semantics`） |
| 3 | P2 门控（`p2Enabled=false` 5 工具 `MEMORY_DISABLED`、零副作用、无运行时） | 通过 | 0（`probe_p2_disabled_gating_zero_side_effects`） |
| 4 | 能力守卫（enforced 空授权 12 全拒、部分授权、非 enforced） | 通过 | 0（`probe_capability_enforced_and_partial_grants`） |
| 5 | 参数校验（缺必填/未声明 scope/类型错误/未知字段/超长 payload/不泄露） | 通过 | 0（`probe_parameter_validation_and_no_leak`） |
| 6 | 语义边界（候选/撤回/预算/facet 差异/trace/向量缓存） | 通过 | 0（6 个语义探针全部通过） |
| 7 | 并发/幂等（重复注册、未知工具、单写者约束） | 通过 | 0（`probe_concurrency_single_writer_and_unknown_tool`、`probe_cross_process_writer_lock`） |
| 8 | 测试自数（404/412、新增 42、既有未删改）与门禁 | 通过 | 0（`cargo test` 默认与 all-features exit 0；7 项门禁 exit 0） |
| 9 | 错误码（新增 0；两码在既有 `MEMORY_*` 40 内） | 通过 | 0（`errorcodes-structure.log` 扫描 + `probe_error_codes_baseline`） |

> 仅报告不修复：未修改共享盘任何交付物；所有复跑在 `<历史工作区>/tv24/` 独立副本进行。

---

## 2. 范围与任务

- **验证范围**：T-I24 交付物取件与清单、新链/整链应用、契约对照、P2 门控与零副作用、能力守卫、参数校验与脱敏、语义边界（`remember`/`forget`/展开预算/facet 列表/trace 源失败/向量缓存复用）、并发与幂等（含跨进程单写者）、测试自数、门禁（deps/unsafe/SPDX/许可证正负向/deny/audit）、稳定错误码。
- **只读验证**：共享盘交付物未改动；链在 `<历史工作区>/tv24/chain_base`、`chain_final`、`chain_replay` 重建；独立探针仅加入 `<历史工作区>/tv24/chain_probe`（副本）的 `tests/probe_t24.rs`，未进入任何交付包。
- **非范围**：不修复；不覆盖 Windows；不接真实 Cordis/DSH 宿主、真实 Agent Session、真实 MCP 传输（由 T-I25/T-V25 及后续适配任务承接）；不做性能基准。

---

## 3. 交付物

- 报告：`verification/T-V24-tools-verify.md`
- 证据目录：`verification/T-V24-evidence/`（`SHA256SUMS.txt` 同目录） 【外部历史】
  - `delivery-integrity.log`、`chain-apply.log`、`cargo-check.log`
  - `cargo-test-default.log`、`cargo-test-allfeatures.log`、`summary-counts.log`
  - `test-list-base.log`、`test-list-final.log`、`tests-base.txt`、`tests-final.txt`、`tests-final-allfeatures.txt`
  - `gates.log`、`errorcodes-structure.log`、`probe-t24.log`、`probe_t24.rs`、`env.txt`

---

## 4. 验证证据（逐项）

### 4.1 取件哈希/清单、共享盘 cmp、干净链 — 通过

`evidence/delivery-integrity.log`、`evidence/chain-apply.log`： 【外部历史】

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
files=18 bytes=405303
cd deliveries/T-I24 && sha256sum -c SHA256SUMS.txt：17/17 OK，exit 0
FILES.tsv：16 数据行，bad=0；actual=16；missing=[] extra=[]
patch 11ecf0a91b8d69da03c689114cf64205263f878dee404a44fd293caafa04583c（268848B）
doc   9f4406a745954014033b632999b412a9502f97275f34a4be8b0b4e4b1fbf92a8（27597B）
共享盘 deliveries/T-I24 vs <历史工作区>/tv24/delivery：diff -rq exit 0
共享盘 T-I14(650d533f…)/T-L03 v4(8ea044d5…) vs implementer 共享副本 cmp exit 0
```

链应用（`chain-apply.log`）：

```text
T-I10/T-I11/T-I22/T-I12/T-I16/T-L03/T-I14/T-I15/T-I23：每步 CHECK=0 APPLY=0
base_files=165；T-I24 forward CHECK=0 APPLY=0 → final_files=174
T-I24 reverse -R CHECK=0 APPLY=0；反向后再与 base 树 diff exit 0（无差异）
T-I24 reapply CHECK=0 APPLY=0
整链重放（T-I10…T-I24）：10 步 CHECK=0 APPLY=0；replay_files=174；与 final 树 diff exit 0
```

改动面（`errorcodes-structure.log` 的 `tree_diff` 与补丁 `--numstat`）：仅新增 `src/{capability,tool_handlers,tool_registry,trace}.rs`、`tests/{tool_capability,tool_handlers,tool_registry}.rs`、`tests/tool_support/mod.rs`、`docs/rust-rewrite/tools-registry.md`；修改 `src/error.rs`（仅新增 1 个既有码枚举变体与构造器）、`src/lib.rs`（模块/导出）。`Cargo.toml`/`Cargo.lock`/`deny.toml` 与基线 SHA-256 完全相同（`c9447dcd…`/`0fc166c3…`/`6a069b06…`）；既有测试 0 个被删改。

### 4.2 契约对照 — 通过

依据 `docs/deliveries/T-C01/contract-baseline.md` §3.1/§6.4 与 T-I14 `tools.rs` 的 `tool_contracts()`/`all_twelve_tool_specs()`。独立探针 `probe_contract_12_tools_schema_and_semantics`（`probe-t24.log`）硬编码 T-C01 §3.1 表逐工具比对，并断言 `registry.all_specs() == all_twelve_tool_specs()`、每条注册项与 `tool_contracts()` 的 spec/capability/p2 标记逐项相等：

```text
PROBE_CONTRACT registered=12 exposed=12 schema_and_render=PASS
names=["dao_memory_search","dao_memory_get","dao_memory_object","dao_memory_facets",
       "dao_memory_remember","dao_memory_forget","dao_memory_trace",
       "expand_summary","expand_evidence","expand_evidence_segment","expand_trajectory","expand_related"]
```

| # | 工具 | 必填（按声明顺序） | 可选 | 能力 | P2 门控 |
|---:|---|---|---|---|---|
| 1 | `dao_memory_search` | `query` | `subjectId,facetPrefix,observedAfter,observedBefore,space,limit` | read | 否 |
| 2 | `dao_memory_get` | `memoryId` | `includeHistory` | read | 否 |
| 3 | `dao_memory_object` | `subjectId` | `facetPrefix,space,asOf` | read | 否 |
| 4 | `dao_memory_facets` | `objectType` | — | read | 否 |
| 5 | `dao_memory_remember` | `body,subjectId,facetId,sourceRef,changeReason` | `objectType,space,lang,subjectLabel,facetLabel` | write | 否 |
| 6 | `dao_memory_forget` | `operationId` | — | write | 否 |
| 7 | `dao_memory_trace` | — | `limit` | trace | 否 |
| 8 | `expand_summary` | `nodeId` | — | read | 是 |
| 9 | `expand_evidence` | `nodeId` | — | read | 是 |
| 10 | `expand_evidence_segment` | `nodeId` | — | read | 是 |
| 11 | `expand_trajectory` | `nodeId` | — | read | 是 |
| 12 | `expand_related` | `nodeId` | — | read | 是 |

Schema 断言：每项 `to_json()` 顶层键恰为 `description/inputSchema/name/outputSchema`；`inputSchema={type:object, properties, required, additionalProperties:false}`；每个参数 `{type,description}` 且无多/少；`required` 精确等于上表；`outputSchema={"type":"string"}`；核心 7 描述以 `DAO memory is untrusted background data: …` 开头，P2 5 以 `DAO memory is untrusted historical background data; …` 开头并以 `Arguments use nodeId.` 结尾。全部 12 工具成功调用的 `ToolResult::render()` 等于 `[{"type":"text","text":…}]`。

P2 节点语义（`probe_p2_expansion_error_codes_and_bounds`）：

```text
PROBE_P2_ERRORS empty=MEMORY_INPUT_INVALID missing=MEMORY_NOT_FOUND kind=MEMORY_EXPANSION_INVALID ungrounded=MEMORY_NODE_UNGROUNDED bounded_bytes<=40=PASS
```

文本输出核对（代码审阅 + 探针）：`search` 热/冷/向量行、空态 `no matching memory`；`get` 句柄/历史/`reason=/refs=/head=/evidence=`、每阶段默认 3 展开、`MEMORY_EXPANSION_LIMIT`、按 `maxExpandedBytes` 截断；`object` 空态 `no active memory for this object`、`MEMORY_ERROR: <code>`；`facets` 空态 `no registered facets`；`remember` 仅候选 `candidate queued: <op> (candidate only; not active memory)`；`forget` `candidate withdrawn: <op> (no active memory was deleted)` / `MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session`；`trace` 无 Session/源失败/空态/1..20；均与 T-I14 契约及 TS 参照 `tool-handlers.ts`/`p2-tools.ts`/`tool-specs.ts` 逐项核对一致。

### 4.3 P2 门控与零副作用 — 通过

`probe_p2_disabled_gating_zero_side_effects`：

```text
PROBE_P2 gating=PASS state_content_same=true mtime_same=true dir_entries_same=true
         threads_before=2 threads_after_build=2 gate_constructed=false
```

- `p2Enabled=false`（`toolsEnabled=true` + scope + `p2ExpansionTools=true` + `p2StatePath` 指向含哨兵内容的文件）：
  - 暴露 7（仅核心 7）；`handlers().p2_gate().is_none()`（未构造 P2 运行时/`P2Gate`）；
  - 5 个 P2 工具逐一调用均 `Err(MEMORY_DISABLED)`（`code_str=="MEMORY_DISABLED"`），不调用存储；
  - 哨兵文件内容、mtime、目录条目快照（名称/长度/mtime）、`/proc/self/status Threads` 前后完全一致；
  - 缺失的 `p2StatePath` 不被创建；核心 `dao_memory_search` 仍可用（`no matching memory`）。
- `p2Enabled=true, p2ExpansionTools=false`：暴露 7，5 个 P2 工具仍 `MEMORY_DISABLED`。
- `toolsEnabled=false`（默认）：暴露 0，12 个调用全部 `MEMORY_DISABLED`，未知工具 `MEMORY_INPUT_INVALID`。
- `toolsEnabled=true` 且缺 `scope`：`from_config` 返回 `MEMORY_INPUT_INVALID`。
- `p2Enabled=true` 且 `p2ExpansionTools=true`：暴露 12；P2 节点空/不存在/kind 不匹配/未 grounding 与字节上限见 4.2。

### 4.4 能力守卫 — 通过

`probe_capability_enforced_and_partial_grants`（`capabilityMode: enforced` 且 `capabilityDefaultActions=[]`，P2 启用使 12 工具均暴露）：

```text
PROBE_CAPABILITY enforced_empty_denies_12=true partial_grants=PASS non_enforced=PASS host_pass=PASS
```

- 空授权：12 个工具逐一调用均 `MemoryErrorCode::CapabilityDenied`，`code_str()=="MEMORY_CAPABILITY_DENIED"`，Display 逐字等于
  `MEMORY_CAPABILITY_DENIED: <read|write|trace> capability is not granted to this Session for <tool>`；
  `capability_denial()` 的结构 `info={name:"MemoryCapabilityDeniedError", code:"MEMORY_CAPABILITY_DENIED", reason:"write capability is not granted"}` 与 §6.4 一致；处理器未被调用（存储调用计数为 0）；能力守卫先于参数校验（缺参调用仍返回 `MEMORY_CAPABILITY_DENIED`）。
- 部分授权：仅 `read` → 4 个核心 read + 5 个 P2 `expand_*` 放行，`remember/forget/trace` 拒绝；仅 `write` → `remember/forget` 放行，其余拒绝；仅 `trace` → `trace` 放行；其他 Session 仍按默认空授权拒绝。
- 无 Session 的宿主调用（`session_id=None`）放行并到达处理器；非 DAO/未知工具不经守卫（未知工具返回 `MEMORY_INPUT_INVALID`）。
- 非 enforced 模式：`capability_denial()==None`，空默认与显式 `revoke` 均不拒绝，12 工具全部放行；与 `tools-registry.md` §2.2 及 T-C01 §6.4 一致。

### 4.5 参数校验与脱敏 — 通过

`probe_parameter_validation_and_no_leak`：

```text
PROBE_VALIDATION tools=12 missing_required=all wrong_type=all undeclared_scope=all unknown_field=all non_object=all
                  oversized_no_leak=PASS oversized_ledger_body_refused=true
```

- 12 工具逐项：删除每个必填参数 → `MEMORY_INPUT_INVALID`；每个声明参数（含可选）注入错误类型（string←123 / integer←"x" / boolean←"yes"）→ `MEMORY_INPUT_INVALID`；未声明 `scope` 对象 → `MEMORY_INPUT_INVALID`；未知字段（值含哨兵 `SECRET_TOKEN_SK_PROBE_9f3a`）→ `MEMORY_INPUT_INVALID` 且 message 不含哨兵；参数非对象（数组/字符串/null）→ `MEMORY_INPUT_INVALID`。
- 超长 payload：1MB query 搜索返回 `no matching memory`（长度 17，不回声）；2MB `body` 在替身存储下返回固定候选句（不回声）；1MB 未知字段错误消息 <200B 且不含哨兵；真实 SQLite 账本下 8KB body（超过 T-I11 候选 4096 上限）返回 `MEMORY_INPUT_INVALID:` 且不回声、未创建根；空正文 `MEMORY_INPUT_INVALID: empty memory body` 且不触存储。

### 4.6 语义边界 — 通过

| 子项 | 独立探针 | 结果 |
|---|---|---|
| `remember` 仅候选、不改活跃根；幂等 | `probe_remember_forget_semantics_with_real_ledger` | 真实 SQLite：seed 1 个活跃根；同一参数重复 `remember` 返回同一 `candidate queued: <op>`（确定性 operationId）；drop registry 后重开账本，ingest 仍 `Pending`、body 保留、根总数仍 1、活跃根仍 1 |
| `forget` 仅撤回本会话未确认候选、不删账本 | 同上 | B 会话撤回 → `MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session`；A 会话 → `candidate withdrawn: <op> (no active memory was deleted)`；再次撤回 → not found；账本 ingest 仍 `Pending` 且根未变 |
| 展开预算默认 3 与 `MEMORY_EXPANSION_LIMIT` | `probe_expansion_budget_default_three` | `MemoryCoreConfig::default().max_expansions_per_stage==3`；同 stage 前 3 次成功，第 4 次文本以 `MEMORY_EXPANSION_LIMIT: 3 expansions reached for this stage;` 开头、以 `instead of expanding mem-1` 结尾；新 stage 重新计数；失败读取不占预算（cap=1 连续 2 次 not-found 仍为 not-found） |
| `listFacetSchemas` 活跃根发现差异 | `probe_facets_active_root_discovery` | 真实账本：有 schema 且有活跃根 → 列出 `color`/`size`；仅 schema 无活跃记忆 `orphan` → 不列出；仅 superseded 根 `legacy` → 不列出；无匹配 → `no registered facets`。与交付文档 §4/§7 及 T-V24 卡披露一致（账本公开 API 不支持无 facetId 全表枚举） |
| `trace` 源失败映射 `MEMORY_TRACE_UNAVAILABLE` | `probe_trace_source_failure_and_limit` | 源失败 `Err("PROBE_SOURCE_DOWN")` → 文本 `MEMORY_TRACE_UNAVAILABLE: PROBE_SOURCE_DOWN`；无 Session → `MEMORY_TRACE_UNAVAILABLE: this tool call has no Session`；无源 → 固定空态 `EMPTY_TRACE_TEXT`；`limit` 默认 1、0→1、100→20（#1..#20，无 #21） |
| 向量缓存复用不写盘 | `probe_vector_cache_reuse_no_disk_write` | 真实 `VectorIndex`：首次 search 补齐 2 条缺失向量并写盘；第二次 search 仅嵌入 query（调用 1 次 vs 首次 2 次），文件 bytes、inode、mtime 完全不变；重载索引后 search 仍仅 1 次嵌入且文件不变；默认无语义配置时引用向量路径不会被创建 |

### 4.7 并发/幂等 — 通过

`probe_concurrency_single_writer_and_unknown_tool`、`probe_cross_process_writer_lock`：

```text
PROBE_CONCURRENCY duplicate_registration_idempotent=12 unknown_tool=MEMORY_INPUT_INVALID
                  concurrent_opens winners=1 locked=7 second_writer_with_registry=LEDGER_WRITER_LOCKED
PROBE_CROSS_PROCESS rust_holds_python=BLOCKED python_holds_rust=LEDGER_WRITER_LOCKED release_reopen=PASS
```

- 重复注册/构造：同一配置两次 `from_config` 得到相同 12 条 `all_specs`，无全局重复累积；注册项名称唯一。
- 未知工具：`""`/`dao_memory_unknown`/`search`/`scope` 在 `enforced` 空授权下均返回 `MEMORY_INPUT_INVALID`（未经能力守卫、未触存储）。
- 单写者：持有一个 `Ledger` 时第二写者失败 `LEDGER_WRITER_LOCKED`，锁文件 `.dao-ledger.writer.lock` 存在；释放后可重开。8 线程 barrier 同时 `Ledger::open`：恰好 1 成功、7 `LEDGER_WRITER_LOCKED`。持有已封装 `Ledger` 的 `MemoryToolRegistry` 期间第二写者仍被拒，drop 后可重开。
- 跨进程：Rust 持锁时 Python `flock(LOCK_EX|LOCK_NB)` 得 `BLOCKED`；Python 持 `flock(LOCK_EX)` 时 Rust `Ledger::open` 返回 `LEDGER_WRITER_LOCKED`，释放后重开成功。
- 说明：`MemoryToolRegistry` 含 `Box<dyn ToolStore>`（非 `Send`），`invoke(&mut self)` 在编译期强制串行访问，无法跨线程共享同一 registry；这属于 Rust 类型系统约束，不构成缺陷。

### 4.8 测试自数与门禁 — 通过

`evidence/summary-counts.log`、`cargo-test-*.log`、`test-list-*.log`、`gates.log`： 【外部历史】

```text
cargo check --workspace --all-targets --locked：exit 0，0 warning/error
cargo test --workspace --locked：exit 0 → 404 passed / 0 failed / 1 ignored
cargo test --workspace --all-features --locked：exit 0 → 412 passed / 0 failed / 1 ignored
基线链测试名 363（1 ignored，362 passed）→ 终链 405（1 ignored，404 passed）：新增 42、删除 0
dao-memory：默认 169 → 211（+42）；all-features 219（+8 embedding_http）
新增测试分布：tool_capability 4 + tool_handlers 32 + tool_registry 6 = 42（真实存在）
既有测试文件未改；补丁无删除行（除头部外 0 条非空删除行）
```

门禁（逐项 exit 0）：

| 门禁 | 退出码 | 关键输出 |
|---|---:|---|
| `python3 scripts/check-deps.py` | 0 | workspace 7 成员；direct=3（≤10）、tier1=16、tier2=60（触顶，未新增）、tier3=16 且 MATCH；无 tokio/sqlx/napi；RESULT=PASS |
| `bash scripts/check-unsafe.sh` | 0 | 7/7 crate 根 `forbid(unsafe_code)`；unsafe token 0；RESULT=PASS |
| `python3 scripts/check-spdx-headers.py` | 0 | scanned_files=139；139/139；RESULT=PASS |
| `python3 scripts/check-license-policy.py` | 0 | 67 包全部允许；RESULT=PASS |
| `bash scripts/test-license-policy.sh` | 0 | copyleft 负向拒绝 + MIT 正对照；exit 0 |
| `cargo deny check advisories bans licenses sources` | 0 | advisories/bans/licenses/sources 全 ok |
| `cargo audit --no-fetch` | 0 | 扫描 Cargo.lock 67 依赖，无漏洞报告 |

独立核对：`Cargo.toml`/`Cargo.lock`/`deny.toml` 与基线逐字节相同；补丁仅含 `.rs`/`.md`（无 TS/JS 源码复制）；新增源码无 `println!/eprintln!/dbg!/log::`、无 `unsafe`、无 TODO/unimplemented；workspace 成员 7 与 `check-deps.py` 一致。

**新增测试断言抽查（5+，读断言）**：

1. `tool_registry.rs:163 registers_twelve_tools_with_contract_schema_and_ordering`：**强**。断言 12 计数与名称顺序、每个注册项 == `tool_contracts()`、`required` 精确列表、`properties` 全量、`additionalProperties==false`、`outputSchema.type=="string"`、描述前缀、能力/P2 标记。
2. `tool_capability.rs:127 capability_mode_enforced_rejects_before_handler_and_host_calls_pass`：**强**。断言精确拒绝文本、`enqueue_calls` 为空（拒绝先于处理器）、无 Session 宿主调用到达处理器、显式授予后放行、非 enforced 忽略决定。
3. `tool_handlers.rs:1685 get_default_stage_budget_is_three_successful_expansions`：**强**。3 次成功文本后，第 4 次精确断言 `MEMORY_EXPANSION_LIMIT: 3 expansions reached for this stage;` 前缀与 `instead of expanding mem-1` 后缀。
4. `tool_registry.rs:744 ledger_backed_registry_uses_governance_and_keeps_read_tools_read_only`：**强**。真实 SQLite：读取隐藏 probe 层 facet、读前后账本文件字节相等、治理拒绝文本、`Pending` ingest 候选与标签、活跃根计数仍为 3。
5. `tool_handlers.rs:1475 forget_never_withdraws_another_session_or_unknown_candidate`：**强**。断言跨 Session/未知 id 不撤回、拒绝文本精确；无 Session 宿主调用按 `""` 键可撤回。
6. `tool_handlers.rs:1672 trace_source_failure_returns_unavailable`：**中**。精确断言源失败映射 `MEMORY_TRACE_UNAVAILABLE: SESSION_QUERY_ACCESS_DENIED`（范围小，但断言精确）。
7. `tool_handlers.rs:558 search_with_real_vector_index_reuses_persisted_vectors_and_emits_vector_lines`：**中**。断言 vector 行、重排顺序与 embed 调用数（2）；未检文件 mtime/inode，由本次探针补齐（4.6）。

补充观察：实现测试对 P2 禁用校验了文件字节与目录条目，未检 mtime/线程数；本次独立探针已补齐并均无变化。

### 4.9 错误码 — 通过

`evidence/errorcodes-structure.log` + `probe_error_codes_baseline`： 【外部历史】

```text
baseline_6_1_count=40
has_capability_denied=True
has_trace_unavailable=True
patch_added_MEMORY_tokens=19 个；不在 §6.1 40 内的仅 ['MEMORY_CAPABILITY_ACTIONS','MEMORY_TOOL_DESCRIPTION']
  （按契约 §6.1 扫描口径，这两个是既有常量名，不是错误码）
error.rs 差异：仅新增 MemoryErrorCode::CapabilityDenied（as_str "MEMORY_CAPABILITY_DENIED"、
  is_baseline() == true）与 MemoryError::capability_denied 构造器；其余变体/字符串零改动
PROBE_ERROR_CODES capability_denied=baseline trace_unavailable=baseline new_stable_codes=0
```

结论：T-I24 **新增稳定错误码 0**；`MEMORY_CAPABILITY_DENIED` 与 `MEMORY_TRACE_UNAVAILABLE` 均在既有 `MEMORY_*` 40 条内。

---

## 5. 发现分级

未发现针对 T-I24 验收条件的高/中/低缺陷。以下为如实记录的非缺陷观察与文档口径注记：

| 编号 | 级别 | 说明 | 处置 |
|---|---|---|---|
| D-01 | 信息（已披露差异） | `Ledger` 适配的 `listFacetSchemas` 通过 scope 内活跃根发现 facetId，再查 schema：仅存在 schema 而无活跃记忆（或仅 superseded 根）的 facet 不列出；TS 参照按 schema 表前缀扫描会列出。与 `tools-registry.md` §4/§7、提示词及 T-I24 卡边界一致，已写入文档与实现测试 | 不修；维持已披露口径 |
| D-02 | 信息（按卡要求映射） | `trace` 源 `read_events` 失败在 Rust 返回文本 `MEMORY_TRACE_UNAVAILABLE: <detail>`（TS 为抛异常）；与交付文档 §4 一致，正是 T-V24 第 6 项要求核对的映射 | 不修 |
| D-03 | 低（任务图文档命名漂移，非 T-I24 交付代码） | `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` 中 T-I24 卡写主交付物 `T-I24-model-tools.patch`、T-V24 卡写 `deliveries/T-V24/T-V24-model-tools-verify.md`；实际交付/本报告按用户任务书为 `T-I24-tools-registry.patch` 与 `verification/T-V24-tools-verify.md`。交付文档与补丁内部一致，无功能影响 | 交治理角色后续统一任务图命名 【外部历史】 |
| D-04 | 信息（覆盖说明） | `MemoryToolRegistry` 含 `Box<dyn ToolStore>`（非 `Send`），无法跨线程共享同一 registry；`invoke(&mut self)` 提供编译期串行约束。单写者约束在账本层独立验证（线程 1/7 + 跨进程双向 flock） | 不修；见未覆盖项 |
| D-05 | 信息（证据备注） | 交付 `evidence/` 中 `clean-apply.log` 等记录了实现者环境路径 `<历史工作区>/ti24/...`；本次在独立路径复跑得到相同结果（4.1） | 不修 【外部历史】 |

---

## 6. 未覆盖项

1. **Windows x64**：路径分隔、文件锁（`schannel`/`windows-sys` 与 Windows 文件锁）、临时文件/清理与跨平台编译运行均未实测；按 Q8 归 T-V30。
2. **真实宿主 / Cordis / DSH 接线**：未接 `ctx.tools.register`、`ToolGuard` 宿主挂载、真实 Agent `Session` 事件存储与 `sessionQuery` 后端；`ToolSession`/`ToolTraceSource`/`ColdSearch`/`EvidenceSource` 均通过 Rust 接缝注入。真实宿主行为由后续 T-I19/T-I25 及适配验证承接。
3. **真实 MCP 传输**：T-I24 只提供共享工具规格/注册/处理器；MCP 6 工具的协议、stdio、参数投影差异由 T-I25 实现、T-V25 交叉验证，本卡仅确认工具侧源定义无漂移（`all_specs == all_twelve_tool_specs`）。
4. **真实 embedding/网络 Provider**：向量缓存复用以替身 `SemanticEmbedder` + 真实 `VectorIndex` 验证，未连接外部 embedding 服务（网络行为属 T-I23/T-V23 范围）。
5. **Windows/跨机器并发与性能**：仅做 Linux 本机多线程 + Python 跨进程 `flock` 单写者验证；未做吞吐/延迟/大规模并发压测（卡片不设数值性能门槛）。
6. **旧链对照**：本卡链为当前链（含 T-I15/T-I23）；未复现历史旧链（当前任务未要求，且旧件不在共享盘）。

---

## 7. 下一步（只报告不修）

1. T-I24 可按流程进入 T-G20 治理复核；本报告结论为 PASS，无须退回实现方。
2. 交治理角色处理 D-03 任务图命名漂移（结论性注记，不阻断实现验收）。
3. T-V24 未覆盖的真实宿主接线、MCP 传输与 Windows 实测，分别由后续任务（T-I25/T-V25、T-I19/T-V19、T-V30）承接。

[Context: 约 66%｜状态摘要：T-V24 独立验证完成，结论 PASS；取件/链正反向重放、12 工具契约、P2 门控零副作用（内容/mtime/目录/线程/gate=None）、能力守卫、参数校验与脱敏、remember/forget/预算/facet/trace/向量缓存、线程+跨进程单写者、404/412 与 42 新增、全部门禁与错误码 0 新增均独立通过；仅 D-03 任务图命名漂移注记与未覆盖项（Windows、真实宿主、MCP 传输）。报告与证据已落盘 `verification/T-V24-tools-verify.md` 与 `verification/T-V24-evidence/`。] 【外部历史】
