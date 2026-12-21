# T-I12 — 冷检索索引与 BM25（`dao-core::cold`）

> 计数口径：本文中的测试、包、头文件或依赖计数为对应阶段快照，非当前 main 计数；当前代码事实、版本、已验证环境与复现命令见仓库根 [PROGRESS.md](../PROGRESS.md)。

| 项 | 值 |
|---|---|
| 任务卡 | T-I12 — 冷检索索引与 BM25（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 前置输入 | T-I10 骨架、T-I11 新格式账本、T-I22 账本生命周期、T-C01 契约基线（§4.2 冷索引三表、§5.3 冷配置、§6.1 `MEMORY_COLD_*`）、历史非官方 TS 包 `dao-memory-cold` 9 个 spec、T-B02 合成夹具 |
| 唯一主交付物 | 可干净应用补丁 `patches/T-I12-cold-index.patch`（交付副本 `deliveries/T-I12/T-I12-cold-index.patch`）；本文件 `docs/rust-rewrite/cold-index.md` 为接口/行为/验收说明 【外部历史】 |
| 结论 | 在 `dao-core` 新增 `cold` 模块：三表 SQLite 投影、分词器（NFKC/拉丁/CJK/UTF-16 语义）、BM25（k1=1.2、b=0.75）、显式 Session 证据 SHA-256 校验、评审队列、`openAt` 三策略与 `(recordedAt, revisionId)` 复合游标对账；无新增依赖、`unsafe` 为 0；新增 5 个测试文件共 **55** 个用例（T-V12 后新增 1 个 Unicode 17 Han 边界用例；54 原有冷测试全部保留通过）与 T-B02 `cold/` 夹具对接（自然/边界/损坏/0 字节/版本忽略/重启/擦除）；**D-01**（ECMAScript `Number::toString` 规范化数字 + Node 黄金值对照）、**D-02**（Unicode 17.0 `Script=Han` 静态区间表）已修复，**D-03** 已按裁定接受并记录于 §4.1；加基线后 `cargo test --workspace --locked` 共 **107 passed / 0 failed / 1 ignored**（见 §6 与交付证据日志） |

---

## 1. 范围与边界

### 1.1 本卡实现

1. **冷索引持久化（三表）**：`ColdSqliteStore` 独立 SQLite 文件，`documents`/`reviews`/`state` 三表，值列为 JSON 文本；文件型 `journal_mode=WAL`、`mmap_size=256MiB`、`synchronous=NORMAL`、`busy_timeout=5000`；`:memory:` 进程内库；`putMany` 单 `BEGIN IMMEDIATE` 事务；打开/关闭幂等；关闭后一切访问返回 `is not open`；损坏记录与契约违反显式返回 `MEMORY_COLD_INDEX_CORRUPT`；不检查 `PRAGMA user_version`（与冷索引契约一致，冷索引是账本投影，无兼容承诺）。
2. **分词器**：ASCII 快路径与 Unicode NFKC + 小写通用路径；拉丁/数字连续串；CJK（Han）先单字再相邻双字；token 64 UTF-16 码元、默认 512 token 上限；`scan_ascii_tokens` 接受截断省略号 `…` 作为分隔符；Han 判定使用与参照 `\p{Script=Han}` 对齐的 Unicode 17.0 静态区间表（21 段、103351 码点，生成脚本见 §6.3），覆盖 `U+2EBF0`、`U+16FE3`、`U+323B0..=U+33479` 等新增区段。
3. **BM25**：内存倒排索引（`add`/`remove`/`search`/`size`），`k1 = 1.2`、`b = 0.75`，`idf = ln(1 + (N - df + 0.5) / (df + 0.5))`；同分按文档键 UTF-16 码元升序稳定排序；文档替换与旧文本倒排清理；空查询/非正 limit 返回空。
4. **文档投影**：`memory_document`（`mem:<revisionId>`）与 `session_document`（`evt:<sessionId>:<seq>`）；标签/值/别名/变更原因清洗（折叠控制符、`<>[]`、Unicode 空白）；512 字符上限（UTF-16 快判 + 码点回退，不拆代理对）；多个 active 别名去重追加；`truncate_text` 与 TS `truncateText` 等价。
5. **显式 Session 证据**：`parse_source_ref`（`session:<id>#<seq>` / `session:<id>@<from>-<to>`，安全整数、反序拒绝）；`collect_session_documents` 按 Session 分组只观察一次、episode/range 语义抽取、`evt:` 去重、缺失事件为 `missing`、不可读 Session 为 `unavailable`、不抛入检索路径；`episode_content_hash` 为规范化 JSON（键排序、ECMAScript `Number::toString` 数字、非有限数字 null、`data` 未定义省略）的 SHA-256 小写十六进制；检索时对 session 命中重读并比对哈希，得到 `verified`/`unavailable`，非 session 命中为 `not-session`。
6. **水位与增量对账**：`load_cold_index` 打开时一次性解码全部文档建索引；`reconcile_cold_index` 按复合游标 `(recordedAt, revisionId)` 分页；空页不写 state、不递增 generation；非空页先写文档/索引，再收集证据，最后写 state；任一步失败水位不前进；`docCount` 取自内存镜像，不额外 `COUNT(*)`。
7. **服务生命周期**：`ColdService` 暴露 `search`/`maintain`/`enqueue_review`/`claim_review`/`complete_review`/`fail_review`/`get_document`/`status`；`openAt` 三策略（`first-search` 默认、`startup` 启动尝试且失败记入 `status.lastError` 后下次搜索重试、`never` 全操作 `MEMORY_COLD_DISABLED`）；首个搜索绑定单 scope；并发首搜共享一次打开/对账（同步模型下等价为一次打开后复用已对账 scope）；`search` 以 `limit*3` 取 BM25 候选，过滤 scope/docType/status/erasure/asOf/minScore，limit 默认 10 上限 50，`one-hop` 关系扩展到 5 个邻居、半衰分、不递归；评审队列 pending/claimed/done/failed 状态机、同文档未终态去重、queueLimit、按分数降序/入队时间升序/身份升序 claim、三次失败转 `failed`、错误文本 512 上限、缺失评审报 `MEMORY_COLD_INDEX_CORRUPT`。
8. **账本适配**：`impl ColdLedger for Ledger` 对齐 `DaoMemoryStore.scanRevisions`/`checkErasure`：仅本 scope 未删除 root 的 revision 链、去重、按 `(recordedAt, revisionId)` 升序、跳过已擦除记忆、附带 active 别名文本；每次检索对记忆命中重新查询 `check_erasure`，已迷忘/擦除记忆不会从冷索引表面回来。
9. **配置契约**：`ColdConfig` 六字段默认值与校验（`path` 必填、`openAt=first-search`、`maxDocs=100000`、`reconcileBatch=500`、`queueLimit=1000`、`relationExpansion=off`；整数 ≥1、枚举校验）。

### 1.2 明确不做

- 不实现 Cordis 插件挂载/卸载壳与 Loader 组合（属 T-I19；本卡提供等价配置/生命周期核心）。
- 不实现 `dao-memory` 记忆核心（唤醒/召回/12 工具/工作记忆等，属 T-I14）与 P2/embedding（T-I15）。
- 不实现旧数据迁移（T-I13）、sidecar/JSON-RPC（T-I17）、独立形态 CLI/MCP（T-I18）。
- 不新增依赖、不改 `Cargo.lock`、不引 tokio/sqlx/ANN/搜索引擎；不改 T-I10/T-I11/T-I22 既有语义与交付物；不写密钥/个人数据。

---

## 2. 代码结构与接口

| 文件 | 职责 |
|---|---|
| `crates/core/dao-core/src/cold/error.rs` | `ColdErrorCode`（5 个既有 `MEMORY_COLD_*`，未新增码）与 `ColdError`/`ColdResult` |
| `crates/core/dao-core/src/cold/text.rs` | UTF-16 长度/前缀、JS 空白集合、清洗折叠、`truncate_text` |
| `crates/core/dao-core/src/cold/tokenize.rs` | `tokenize`、`scan_ascii_tokens`、Han 判定、64/512 上限 |
| `crates/core/dao-core/src/cold/bm25.rs` | `Bm25Index`、`IndexDocument`、`Bm25Hit`、`BM25_K1/BM25_B` |
| `crates/core/dao-core/src/cold/contracts.rs` | `ColdScope`、`ColdDocument`、`ColdReview`、`ColdState`、搜索请求/命中/结果与 JSON 校验/序列化 |
| `crates/core/dao-core/src/cold/documents.rs` | `SourceRevision`、`SourceValue`、`memory_document`、`session_document` |
| `crates/core/dao-core/src/cold/evidence.rs` | 引用解析、语义事件文本、规范化 JSON SHA-256、`collect_session_documents`、`sha256_hex` |
| `crates/core/dao-core/src/cold/sqlite_store.rs` | `ColdSqliteStore`（三表、PRAGMA、事务、契约解码与损坏硬错误） |
| `crates/core/dao-core/src/cold/storage.rs` | `ColdStorage`/`ColdDomain`/`ColdLedger` 面、`FnLedger` |
| `crates/core/dao-core/src/cold/index_store.rs` | `load_cold_index`、`reconcile_cold_index`、`ReconcileResult` |
| `crates/core/dao-core/src/cold/service.rs` | `ColdService` 及生命周期/检索/证据/队列 API |
| `crates/core/dao-core/src/cold/ledger_source.rs` | `ColdLedger for Ledger` 适配与 `RevisionRecord -> SourceRevision` |
| `crates/core/dao-core/src/cold/config.rs` | `ColdConfig`、`ColdOpenAt`、`RelationExpansion` 默认值与校验 |
| `crates/core/dao-core/src/cold/mod.rs` | 模块声明与公开导出 |
| `crates/core/dao-core/src/lib.rs` | 仅新增 `pub mod cold;` 与模块文档说明 |

对外主要入口：

```rust
use dao_core::cold::{ColdSearchRequest, ColdScope, ColdService, ColdServiceOptions, ColdSqliteStore};

let scope = ColdScope::new("tenant", "workspace", "owner");
let mut service = ColdService::new(
    Box::new(ledger),                                  // 任意 ColdLedger；Ledger 已实现
    Box::new(ColdSqliteStore::new("cold.sqlite")),     // 或 ":memory:"
    ColdServiceOptions::default(),
);
let result = service.search(&ColdSearchRequest::new(scope, "黑色 桌子"))?;
let status = service.status();
```

> 同步模型说明：TS `DaoMemoryCold` 方法返回 Promise；Rust 核心同步执行（无 tokio），返回 `ColdResult<T>`。`ColdSearchRequest.aborted` 为同步取消位，在打开存储前与对账后检查。

---

## 3. 错误码（沿用契约基线，不新增）

| 码 | 触发 | 来源 |
|---|---|---|
| `MEMORY_COLD_DISABLED` | `openAt = never` 时 search/maintain/评审队列全部拒绝，且不打开存储 | 契约基线 §6.1（`dao-memory-cold/src/errors.ts:11`） |
| `MEMORY_COLD_INDEX_STALE` | 打开/读取/对账/账本扫描失败，驱动错误与存储未打开；冷服务不返回空结果掩盖陈旧索引 | §6.1（`errors.ts:12`） |
| `MEMORY_COLD_INDEX_CORRUPT` | 持久化文档/评审/水位 JSON 不可解析或违反契约；缺失评审记录；打开/读取损坏记录 | §6.1（`errors.ts:13`） |
| `MEMORY_COLD_CAPACITY_EXCEEDED` | 常驻文档（memory+session）达到 `maxDocs`，或证据落盘前容量不足；失败时水位不前进 | §6.1（`errors.ts:14`） |
| `MEMORY_COLD_QUEUE_FULL` | pending + claimed 评审数达到 `queueLimit` | §6.1（`errors.ts:15`） |

说明：本卡不新增新格式码，不修改 `contract-baseline.md` §6.6；`MEMORY_COLD_SEARCH_DISABLED`/`MEMORY_COLD_SEARCH_FAILED` 属记忆层发射码（T-I14/T-I17），本模块不发射。

---

## 4. 等价行为要点与已知差异

| 主题 | 历史非官方 TS 包快照 | Rust 实现 |
|---|---|---|
| 分词/截断 | UTF-16 `String.length`/`slice`；NFKC；CJK 单/双字；`\p{Script=Han}`（Node/V8 Unicode 17.0）；64/512 | 同上；Han 判定用静态区间表（Unicode 17.0，21 段、103351 码点，与 Node/V8 `\p{Script=Han}` 逐码点扫描生成）；截断按 UTF-16 码元且**不拆分代理对**（极少数 astral token 边界与 JS 可切出孤立代理项不同）；BMP/ASCII/CJK 逐字等价 |
| BM25 | `k1=1.2, b=0.75`；同分按 key；`ln` | 同公式、同排序；累加顺序按查询 token 首次出现顺序 |
| 文档清洗 | 单遍折叠 `[\u0000-\u0008\u000e-\u001f\u007f<>[\]\s]+` | 同字符集（含 JS `\s` 全部空白与 BOM）并 trim |
| 归一化 JSON 哈希 | 键排序、`JSON.stringify` 数字（ECMAScript `Number::toString`）、非有限数字 null、`undefined` 省略 | serde_json 值等价；数字统一按 `f64` 走 ECMAScript `Number::toString`（最短往返数字；`1e-6 ≤ |x| < 1e21` 十进制，其余指数且指数带显式符号；`-0` 输出 `0`）；`None` data 省略键；SHA-256 手写纯 Rust 实现（标准向量 + Node 生成的数字/事件哈希黄金值对照） |
| 证据短缺 | `missing`/`unavailable` 不抛错 | 同；`SessionObserver::observe` 返回 `Result<_, String>` |
| 打开/对账 | Promise 并发合并 | 同步；首搜打开一次后复用已对账 scope；`startup` 构造时尝试打开，失败写入 `lastError`，下次搜索重试 |
| 取消 | `AbortSignal.throwIfAborted()`（DOMException 无 code） | `ColdSearchRequest.aborted=true` 返回 `MEMORY_COLD_INDEX_STALE`（不新增码；在打开前/对账后检查） |
| 评审 ID | `randomUUID()` | `sha256(现在-pid-原子计数)` 格式化为小写十六进制 UUID 形字符串（不用于安全令牌，仅本地队列键） |
| 评审同分同时间排序（D-03，已裁定接受） | `right.score - left.score || createdAt - createdAt || reviewId.localeCompare()` | 前两级相同后按 `reviewId` 的 UTF-16 码元字典序；仅外部注入混合大小写 `reviewId` 时可能与 `localeCompare` 顺序不同；详见 §4.1 |
| 账本扫描 | 进程内缓存时间线 + 二分 | 每次从 `Ledger` 列 root/历史构建并排序（行为等价；无性能数值门槛，后续可按需缓存） |
| Windows | 仅 Linux 实测 | 未实测，交由 T-V30；SQLite/Path 使用跨平台 API |

### 4.1 已裁定接受的偏差（D-03：评审同分同时间排序）

- **差异点**：`claim_review` 在 `score` 降序、`createdAt` 升序之后，Rust 用 `reviewId` 的 UTF-16 码元字典序（`encode_utf16().cmp`），TS 参照实现 `compareReviews` 用 `reviewId.localeCompare(right.reviewId)`。
- **影响范围**：仅当两条评审 `score` 完全相等且 `createdAt` 完全相等、且 `reviewId` 由外部写入并含大小写混合/非 ASCII 时，claim 顺序可能不同；正常检索/对账/证据/BM25/哈希排序不受影响（文档键排序两边均按码元/字典序一致）。冷索引数据与证据语义不受影响。
- **为什么接受**：`localeCompare` 依赖 ICU 区域设置（不同 locale/平台结果可能变化），引入 ICU/本地化依赖违背本项目零新增依赖与轻量约束；同分同时间本身是极窄边界，保持稳定、确定、跨平台的码元序更可预测；任务裁定接受该偏差。
- **自有生成 ID 不受影响的依据**：`enqueue_review` 生成的 `reviewId` 是 `sha256` 小写十六进制格式化（`0-9a-f` 与连字符，长度固定 36），对仅含 ASCII 小写/数字/连字符的等长字符串，UTF-16 码元序与 `localeCompare` 的默认排序一致；因此内部产生的评审记录不存在可观察差异。若后续外部工具注入混合大小写自定义 ID 并要求 TS 逐字顺序，可在上层规范化或另立接口任务裁定，无需改动当前存储/契约。

---

## 5. 与 T-B02 合成夹具对接

- **冷夹具正常/边界**：`synthetic/cold/cold-natural.sqlite`（2 文档、2 评审、水位 generation=3）与 `cold-boundary.sqlite`（3 文档、2 评审、generation=0）复制到临时目录后以 `ColdSqliteStore` 打开、全量解码，字段与计数一致；服务直接对 natural 夹具检索 `"black"` 得 `mem:rev-desk-color-1`（`not-session`）与 `evt:session-synth-alpha:0`（`unavailable`），`generation=3`、`total=2`。
- **冷夹具损坏**（`synthetic/corrupted/cold/`）逐项验证：
  - `invalid-json-documents`、`out-of-range-documents`、`truncated-json-document-row`、`invalid-json-state`、`out-of-range-state` → 服务 `MEMORY_COLD_INDEX_CORRUPT`；
  - `invalid-json-reviews`、`out-of-range-reviews` → 打开/检索成功（打开不读 reviews），队列操作/读取抛 `MEMORY_COLD_INDEX_CORRUPT`；
  - `truncated-file` → `MEMORY_COLD_INDEX_STALE`；
  - `version-error`（`PRAGMA user_version=99`）→ 被忽略、读取成功（冷契约无版本字段）；
  - `zero-bytes` → 视为新库创建三表，检索触发账本对账重建；与真实账本连接时从零重建成功。
- **T-B02 账本夹具对接**：`ledger/ledger-v12-natural.json` 写入内存 `Ledger` 后经 `ColdLedger for Ledger` 扫描并驱动 `ColdService::search` 成功（验证账本报价→冷索引投影链路）。
- 夹具定位沿用 `tests/common/mod.rs`：优先 `DAO_SYNTHETIC_FIXTURES`，其次仓库 `fixtures/rust-rewrite-synthetic/synthetic`、`<历史工作区>/fixtures/...` 与共享交付路径；测试只读取夹具并复制到临时目录，不修改夹具文件。 【外部历史】

---

## 6. 测试与验收证据

### 6.1 新增测试文件

| 文件 | 覆盖（对应 9 个 cold spec 与 T-B02） |
|---|---|
| `crates/core/dao-core/tests/cold_tokenize_bm25.rs` | `tokenize.spec`、`bm25.spec`、`contracts.spec`、`documents.spec`（分词/预算/NFKC/CJK、Unicode 17 Han 边界码点、BM25 排序/同分/增删/碰撞/扩容、契约校验、文档清洗/值形状/UTF-16 截断） |
| `crates/core/dao-core/tests/cold_evidence.rs` | `evidence.spec`（引用解析、规范化哈希/SHA-256 向量、Node 黄金值对照：ECMAScript 数字格式化与极端数值事件哈希、Session 观察一次/range/去重/语义抽取/缺失/不可用/截断） |
| `crates/core/dao-core/tests/cold_store_fixtures.rs` | `sqlite-store.spec` + T-B02 冷夹具（往返/逻辑键/WAL/幂等/关闭后失败/损坏硬错误；normal/boundary/corrupted 逐项） |
| `crates/core/dao-core/tests/cold_service.rs` | `index-store.spec`、`service.spec`、`loader-composition.spec` 核心等价（对账/水位/分页/空页/失败不推进/证据时机/容量/队列/关系扩展/证据校验/重启/配置默认与校验/持久化不重观察） |
| `crates/core/dao-core/tests/cold_ledger_integration.rs` | 账本适配、增量维护、擦除每次重查、T-B02 账本夹具、0 字节冷库从账本重建 |

### 6.2 验证命令与结果

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_HOME=$HOME/.rustup CARGO_HOME=$HOME/.cargo
# 本沙箱无系统 gcc/cc，使用预装 python-zig 0.16 作为 CC/AR 编译 bundled SQLite（仅环境适配，不改仓库）：
export CC=<历史工作区>/t-i12/bin/cc AR=<历史工作区>/t-i12/bin/ar
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
cargo deny check
cargo audit
```

实际输出保存在交付目录 `evidence/`（`cargo-test.log`、`deps.log`、`unsafe.log`、`cargo-deny.log`、`cargo-audit.log`、`clean-apply.log`、`clean-verify.log`）；结论见本文件顶部与交付报告。 【外部历史】

### 6.3 Node 黄金值与 Han 区间复跑脚本（D-01/D-02）

对照测试读取 `crates/core/dao-core/tests/fixtures/cold-number-golden.json`（覆盖 `1e21`、`1e20`、`1e-6`、`1e-7`、`1.5e300`、`5e-324` 次正规数、`-0`、`Number.MAX_VALUE` 等格式化字符串与规范化事件哈希）。复跑脚本：

```bash
# D-01：由当前 Node/V8 重新生成数字与事件哈希黄金值（脚本记录 node/v8/unicode 版本）
node crates/core/dao-core/tests/fixtures/generate-cold-number-golden.mjs \
  > crates/core/dao-core/tests/fixtures/cold-number-golden.json

# D-02：由当前 Node/V8 `\p{Script=Han}` 重新生成并比对静态区间表
node crates/core/dao-core/tests/fixtures/generate-cold-han-ranges.mjs
```

环境实测说明：黄金值与 Han 区间已由 **Node v24.24.0**（V8 `13.6.233.17-node.66`、Unicode **17.0**）生成，并记录在 fixture 的 `node`/`v8`/`unicode` 字段；本沙箱默认 `node` 为 v22.23.4，下载的 Node 24 仅用于生成/复核，不进入仓库。脚本不依赖专有 API，在任意 Node 24 环境可直接复跑重生成；ECMAScript `Number::toString` 规则在 ES2015+ 稳定，且与规范边界值一致。`generate-cold-han-ranges.mjs` 的扫描结果与 `tokenize.rs` 中 `HAN_RANGES` 逐项一致（Unicode 17.0、103351 码点、21 段；对应旧区间缺失的 L/N Han 码点恰为 4926 个）。

---

## 7. 手工步骤（应用补丁与验证）

前置：干净工作区或功能分支；依次应用 T-I10 + T-I11 + T-I22 + T-I12 补丁（主仓库根只读，不合并）。

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-t12 && mkdir -p <历史工作区>/dsh-dao-rust-t12
cd <历史工作区>/dsh-dao-rust-t12
git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply       "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply       "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply --check "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply       "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply --check "$DELIVERY/T-I12/T-I12-cold-index.patch"
git apply       "$DELIVERY/T-I12/T-I12-cold-index.patch"

export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
cargo deny check
cargo audit

# 可选：复跑 Node 黄金值/区间生成脚本（不修改仓库文件，除显式重定向）
node crates/core/dao-core/tests/fixtures/generate-cold-number-golden.mjs > /tmp/cold-number-golden.json
cmp /tmp/cold-number-golden.json crates/core/dao-core/tests/fixtures/cold-number-golden.json
node crates/core/dao-core/tests/fixtures/generate-cold-han-ranges.mjs | head -5
```

期望：`cargo test --workspace --locked` 全绿（含 T-I10/T-I11/T-I22 基线用例与新增冷索引用例）；`check-deps.py` 仍为 direct=3 / tier1=16 / tier2=31 / tier3=16 / `RESULT=PASS`；`check-unsafe.sh` `RESULT=PASS`；`cargo deny check` 四类 ok；`cargo audit` 0 漏洞。夹具路径不同时设置 `DAO_SYNTHETIC_FIXTURES` 或复制 T-B02 夹具到 `fixtures/rust-rewrite-synthetic/`。

回滚：`git apply -R "$DELIVERY/T-I12/T-I12-cold-index.patch"` 或丢弃验证目录；未改主仓库根、历史非官方 TS 包快照与 T-I10/T-I11/T-I22 既有交付物。

---

## 8. 风险与遗留

1. **无 Cordis 插件壳**：`index.ts` 的插件 `apply`/卸载关闭由 T-I19 承接；本卡提供 `ColdConfig`/生命周期等价核心与测试。
2. **账本扫描复杂度**：`ColdLedger for Ledger` 每次扫描重建 scope 时间线（行为等价，未缓存）；无性能数值门槛，大规模数据可后续缓存。
3. **评审 ID**：非密码学随机 UUID v4，仅本地去重键；如需跨机全局唯一可在上层改造（不影响契约字段）。
4. **取消错误码**：同步取消位复用 `MEMORY_COLD_INDEX_STALE`（不新增码）；如需专门取消码须按契约流程另行裁定。
5. **极端 Unicode 截断**：不拆分 UTF-16 代理对，与 JS 可切出孤立代理项的极端情形存在差异；常规 BMP/ASCII/CJK 等价。
6. **Windows**：未实测（真实路径/锁/并发归 T-V30）；冷库 SQLite 仅本地文件/内存，冷服务不获取账本目录写锁。
7. **许可证白名单**：沿用 T-I11/T-I22 标注“待用户确认”；本卡未新增依赖。
8. **D-01/D-02 修复验证环境**：数字黄金值与 Han 区间由 Node v24.24.0（V8 13.6 / Unicode 17.0）生成并写入 fixture；复跑脚本与命令见 §6.3，Rust 侧实现不依赖运行期 Node。
9. **D-03 已裁定接受**：评审同分同时间排序仅在外部混合大小写 `reviewId` 时可见差异；影响范围、接受理由与自有 ID 不受影响的依据见 §4.1。
