# T-I19P — T-I19/T-I20 输入清点与跨层差距分析（只读）

| 项 | 值 |
|---|---|
| 任务 | T-I19P：T-I19/T-I20 输入清点与跨层差距分析（只读） |
| 责任角色 | DSH-DAO 全栈（dsh-fullstack） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 性质 | 只读分析；未改代码、未改契约、未进入实现、未新增依赖、未推送 |
| 仓库基线 | `6be4456`（`T-I00: Rust 基线（workspace + ledger + memory + tools + MCP + sidecar + standalone）`），分支 `trae/agent-bd0dec1008501816` |
| 唯一主交付物 | `docs/deliveries/T-I19/T-I19-T-I20-gap-analysis.md` |
| 输入基线 | 见 §2.1；**9 个 TS 参照包在当前沙箱不可用**（详见 §2.3） |

**结论**：契约侧 30 个 Remote 方法、47 个 wire 类型、协议版本/信封与固定中文串在 T-C01/T-C02 中均可逐项清点；实现侧当前 Rust workspace 只提供 sidecar JSON-RPC 基础面（22 个方法，`dsh-dao-sidecar` / `1.0`），**30 个 UI Remote 方法 0 个已暴露、47 个 UI wire 类型 0 个具名 DTO 落地、5 条持久化固定中文串 0 条存在于 Rust**。多数 P2/遗忘/embedding/向量/账本原语已存在于核心 crate，缺口集中在：admin 管理面（视图投影、分页/过滤、写入编排、校验、别名退役、标签改写、tag 聚合、review 计数）、运行时身份、sidecar 装配未保留并暴露 admin 所需句柄、UI 版本化 RPC 契约与 DTO、以及 TS 适配层与 UI 宿主接线本身。存在 5 项必须先由用户/manager 裁定的仓库边界或契约问题（§6），其中「30 个 UI 方法落在 Rust sidecar 还是 TS 适配层」与「T-C02 失败信封两种写法」直接阻塞 T-I19/T-I20 派单实现。

---

## 1. 结论摘要

### 1.1 计数结论

| 项 | 契约冻结数 | 当前 Rust 实现 | 说明 |
|---|---:|---|---|
| `@Remote` 方法 | 30 | **0 个**经 RPC 暴露 | `SIDECAR_METHODS` 22 个方法中无 UI 方法（`crates/adapters/dao-ipc-protocol/src/lib.rs:72-95`）；`dao-standalone serve` 复用同一 `SidecarService`（`crates/bins/dao-standalone/src/rpc.rs:277-287`） |
| wire 类型 | 47（22 interface + 25 type） | **0 个**具名 UI DTO | 内部结构可部分映射：2 个近似直接对应（`FacetValue`、`ForgettingProposal.to_json()`），其余为结构差异或完全缺失（§3.2） |
| 宿主配置键 | 4（`maxCandidates=20`、`maxMemories=500`、`maxBackfillFacets=20`、`reviewAlertThreshold=5`） | 配置校验已有（`crates/core/dao-config/src/plugins.rs:286-292`），**未被运行期消费** | sidecar/`MemoryCoreConfig` 无这 4 个键 |
| 协议版本 | sidecar：`dsh-dao-sidecar` / `1.0`；UI 现状无版本 | sidecar 已有（`dao-ipc-protocol/src/lib.rs:47-51`）；UI 版本化 RPC **零** | T-I20 需新增版本字段并保持 30 方法签名/信封兼容 |
| 固定中文 `changeReason` 串 | 5（4 条整串 + 1 条模板前缀） | **0 条**在 Rust 中命中 | `grep` 全 `crates/` 无命中（§3.4） |
| UI 本地错误码（Rust 侧） | 见 §3.6 | `MEMORY_SCOPE_UNBOUND`、`MEMORY_PANEL_UNAVAILABLE`、`MEMORY_TELEMETRY_DISABLED`、`MEMORY_VECTOR_INDEX_UNAVAILABLE` 在 Rust **0 处** | `EmbeddingErrorCode` 已含 10 个基线码 + `EMBEDDING_CREDENTIAL_MISSING`（`embedding.rs:34-80`） |
| 本地化 key | panel 162 / settings 156 | 无 Rust 侧职责 | 8 语言分域已裁定：panel 8、settings 仅 2（zh/en） |

### 1.2 关键发现（阻塞/待决）

1. **UI 30 方法的 Rust 承接点未定**：`sidecar-ipc.md:122` 与 `:197` 明确「sidecar 提供基础 admin/召回/工具/配置/状态/ADR 方法，不把 UI 专有 DTO 写死进 sidecar；30 个 UI 方法签名与 `{ok,...}` 信封由 T-I20 适配层保持」；但当前 Rust 侧没有对等 `daoMemoryAdmin` 管理面，也没有其他进程提供这些能力。若不裁定，T-I20 无法实现大部分方法（§6 DEC-01/DEC-02）。
2. **失败信封存在两种契约写法**：`ui-contract-baseline.md:91` 写 `{ ok, value }` / `{ ok:false, code }`；`:468` 写 `{ok,value}` / `{ok:false,error:{code}}`（`RemoteResult<T>` 外层信封）。两者字段层级不同，需澄清哪一层是冻结契约（§6 DEC-03）。
3. **TS 侧承接物不在本仓库**：`README.md:58`、`workspace-skeleton.md:110` 写明 `dsh-plugin-adapter`（T-I19）与 `client-ui-dao-memory`（T-I20）在 DSH 仓库内，不在本 Rust workspace。本任务要求产出「可直接派单的输入清单」，但落盘位置、交付方式（DSH 仓库补丁 / 分支 / 双向契约）需用户裁定（§6 DEC-04）。
4. **9 个 TS 参照包未挂载**：输入要求的只读参照包在当前沙箱不存在（仅交接包描述，sha256 `bcee2666…` 见 T-C02 头表），因此本报告不引用任何 TS 源码行号或包内文件内容，只引用 T-C01/T-C02 已冻结事实（§2.3）。
5. **T-C01 当前副本与治理基线哈希不一致**：本工作区 `contract-baseline.md` 为 143774 字节 / 1411 行 / sha256 `f56d2718…`；治理 T-G20 记录为 128169 字节 / 1284 行 / sha256 `8489a997…`。T-C02 与 T-G20 后一轮记录一致（70855 字节 / 953 行 / `91d9a951…`）。需确认哪一份 T-C01 为当前权威，避免派单依据漂移（§2.3）。
6. **写路径内容哈希口径风险**：`create` 约定 `contentHash=sha256(JSON.stringify(value))`（`ui-contract-baseline.md:258`）。Rust `serde_json::Map` 默认按键字典序（非插入序），若由 Rust 计算 `contentHash`，键序可能与 TS `JSON.stringify` 不一致，必须在契约中明确规范化口径（§4.2 GAP-08）。

---

## 2. 输入清单与验收口径建议

### 2.1 输入文件清点表

| # | 输入 | 路径 | 存在性 | 规模 / sha256（本工作区实测） | 本次读取范围 |
|---:|---|---|---|---|---|
| 1 | 后端契约基线 | `docs/deliveries/T-C01/contract-baseline.md` | 存在 | 1411 行 / 143774 B / `f56d2718de1fca3760ff116cb2feeebfff7d2ae14d4639fe092e6964ff257fe9` | §0、§1、§2、§3、§5.5、§6.1、§9.1、§10 |
| 2 | UI 契约基线 | `docs/deliveries/T-C02/ui-contract-baseline.md` | 存在 | 953 行 / 70855 B / `91d9a9510c6fe16c600ba4595b61306b226d71a7b4c95742857a2d762bb6ae28` | §1–§16（含 §3/§4/§10/§11/§12/§13/§16.4） |
| 3 | sidecar IPC 说明 | `docs/rust-rewrite/sidecar-ipc.md` | 存在 | 335 行 / `f1c1b4eb194ac642e5839e626474edae2bbc8ad8f448e357726786a73015bb8b` | §0–§9 |
| 4 | 独立形态装配说明 | `docs/rust-rewrite/standalone.md` | 存在 | 345 行 / `110b7006473a8efc292ecc92d1f55e474b89b4bf90df8693de3e7004832543a5` | §0–§10 |
| 5 | 工具注册说明 | `docs/rust-rewrite/tools-registry.md` | 存在 | 236 行 / `9f4406a745954014033b632999b412a9502f97275f34a4be8b0b4e4b1fbf92a8` | §0–§8 关键段 |
| 6 | MCP 工具说明 | `docs/rust-rewrite/mcp-tools.md` | 存在 | 94 行 / `1ff27799a62903cbca68ef45e9225824177a5d364706fff7d93b92a60ceff449` | 全文 |
| 7 | 9 个 TS 参照包 | 交接包内 `packages/experimental/*`（`dao-memory-store`、`dao-memory-cold`、`dao-substrate`、`dao-memory`、`dao-bundle`、`dao-agent-bundle`、`client-ui-dao-memory`、`dao-memory-mcp`、`dao-tier-b-preview`） | **不可用** | 交接包 `dao-rust-handoff-2026-12-19.zip` sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`（T-C02 头表） | 未读取；本沙箱无该目录/压缩包（§2.3） |
| 8 | 当前 Rust 实现面 | `crates/**`（只读核对） | 存在 | 8 个 workspace crate | 协议、sidecar、standalone、dao-memory、dao-config、dao-core 相关模块 |
| 9 | 既有任务说明 | `README.md`、`docs/rust-rewrite/workspace-skeleton.md`、`standalone.md`、`sidecar-ipc.md`、`T-C02`、`T-C01` | 存在 | — | 用于 T-I19/T-I20/T-I21 边界与交接点 |

### 2.2 逐项输入：提供的事实、对后续任务的约束、验收口径建议

| 输入 | 提供的关键事实 | 对 T-I19/T-I20/T-I21 的约束 | 验收口径建议（供派单/验证） |
|---|---|---|---|
| `docs/deliveries/T-C01/contract-baseline.md` | 9 包基线、9 个 Cordis 服务、12 模型工具 + 6 MCP 工具、持久化布局、配置默认值（§5.5 UI 4 键：20/500/20/5）、40 个 `MEMORY_*` 码、21 个治理拒绝码、4 个 ADR 拒绝码、10 个 `EMBEDDING_*` 码、ADR-001 边界与双形态要求（§0.1） | T-I19/T-I20 不得新增 `MEMORY_*`/`EMBEDDING_*` 稳定码，不得改 scope 绑定语义（浏览器不传 scope；无绑定 `MEMORY_SCOPE_UNBOUND`）；双形态均需验证；不得以静态断言替代行为等价 | ① 逐条对照 §5.5 默认值与 40+21+4+10 错误/拒绝码集合，新增码数=0；② T-I19 的 sidecar 启动/生命周期与 12 工具宿主门控按 §0.1/§3.1 验收；③ T-I20 的 30 方法与 UI 错误码映射覆盖 §6.1 的 UI 本地码；④ 独立验证 T-V19/T-V20 复核，不以实现者自述为证据 |
| `docs/deliveries/T-C02/ui-contract-baseline.md` | 47 wire 类型、30 Remote 方法（含 4 个免 scope）、4 宿主配置键、十常量、5 标签交互、10 组 102 字段、3 预设、7 态保存、错误码→本地化映射、五标签/卡片/设置页状态机、162+156 locale key、6 spec 118 用例、§12 独立形态解耦点、§16.4 已裁定项 | 方法签名、参数顺序、显式传尾参、`{ok,...}` 信封兼容；逐字等值仅限 5 条中文串；不得新增运行时 npm 依赖；8 语言断言分域（panel 8 / settings 2）；`hasMore` 过滤前口径与 `loadMore` offset 现状冻结不修 | ① 独立执行 T-C02 §15 的 S1–S20 静态检查，全数命中期望值；② 30 方法签名/参数/scope/拒绝码逐项对照 §4；③ 47 类型字段级对照 §3.2；④ 5 条中文串逐字节断言；⑤ 本地化 key 数与 8/2 语言分域断言；⑥ 6 spec 118 用例行为等价；⑦ 新增运行时 npm 依赖=0；⑧ 版本化 RPC 新增字段后旧方法签名与信封兼容 |
| `docs/rust-rewrite/sidecar-ipc.md` | 协议名 `dsh-dao-sidecar`、版本 `1.0`、严格版本协商、JSON-RPC 2.0 请求/成功/错误信封、`protocolVersion`/`timeoutMs` 可选字段、22 个方法、错误 `data.code` 约定、取消/有界队列/单实例锁/权限位、与 T-I20 兼容口径 | T-I19 启动/监督 sidecar 时必须 `initialize` 且协商 `1.0`；T-I20 使用同一 `protocolVersion` 字段与 `error.data.code`；如新增 UI 方法或改信封，属接口契约变更，必须另立验收（§6 DEC-01/DEC-02） | ① 握手/版本拒绝/未初始化/重复初始化/超时/取消/队列满/断连行为沿用 T-I17 测试口径；② T-I19 生命周期测试：启动、stdout 为空、stdin EOF、关停清理、双实例拒绝、单写者锁；③ T-I20 客户端对 `protocolVersion:"1.0"` 与 `error.data.code` 的解析测试；④ 协议常量单一来源（`dao_ipc_protocol::PROTOCOL_VERSION`）无第二处硬编码 |
| `docs/rust-rewrite/standalone.md` | CLI 子命令与退出码、严格 JSON 配置与路径优先级、`serve` 复用 `SidecarService` 与 `1.0`、单实例锁与账本单写者、MCP stdio、迁移委托、已知限制（真实 DSH 宿主未接归 T-I19/T-I20/T-I21） | 独立形态 UI 最小客户端必须走同一版本化 RPC/协议，不得自建第二套协议；同账本单写者约束对 T-I21 双形态联调生效；T-I20 的独立形态等价客户端适配层是必需范围（T-C02 §12） | ① `dao-standalone serve` 的 `initialize` 返回同一协议名/版本；② 独立形态 UI 适配层走同一本地 RPC 端口/方法语义；③ 单写者/单实例冲突码与退出码不变；④ T-I21 双形态分别给出运行证据（含重启/关停/失败路径） |
| `docs/rust-rewrite/tools-registry.md` | 12 工具契约、门控矩阵、能力守卫、参数 schema、P2 禁用零副作用；`sessionQuery`/证据后端为接缝，真实宿主接线归 T-I19 | T-I19 负责把宿主 `sessionQuery`、证据源、trace 记录与 12 工具接线；不得改 T-I24 工具契约；T-I20 不改工具面 | ① T-I19 接线后 12 工具门控矩阵与 P2 禁用零副作用保持一致；② 宿主 sessionQuery/证据/轨迹接缝有真实适配测试；③ 不新增工具名/参数 |
| `docs/rust-rewrite/mcp-tools.md` | MCP 六工具、stdio、版本协商 `2025-06-18/2025-03-26/2024-11-05`、固定 scope、已知投影差异不修、生命周期归 T-I18/T-I19 | T-I19 不得改动 MCP 六工具或用 MCP 版本号替代 sidecar 协议版本；MCP 启动生命周期归 T-I18/T-I19，但不属 T-I20 UI 范围 | ① 现有 29 个 MCP 测试保持通过；② MCP 协议版本与 sidecar `1.0` 不混用；③ T-I19 若接 launcher，保持 stdout 仅协议帧 |
| 9 个 TS 参照包（缺失） | 仅知基线 commit `f0218723…`、包版本 `0.3.0-rc.2`、9 包职责与 T-C01/T-C02 冻结计数 | T-I19/T-I20 的「行为等价」若无参照包，只能对 T-C01/T-C02 冻结事实做静态比对，不能确认未冻结细节；真实等价验收须在参照包可用环境执行 | ① 派单前把交接包解压到只读目录并校验 sha256；② 依次执行 T-C01 §9.2 与 T-C02 §15 静态脚本；③ 6 个 UI spec 118 用例与 80 个总 spec 在达标 Node（≥24.9）环境运行；④ 参照包不可用时验证报告不得写「行为等价已验证」 |

### 2.3 输入缺失与基线漂移（只记录事实，不做假设）

1. **TS 参照包缺失**：本沙箱 `/workspace` 仅有本 Rust 仓库；全局搜索未发现交接包解压目录或 `packages/experimental`。任务输入列的 9 个 TS 参照包无法在本环境读取。因此本报告所有「TS 基线事实」均转引 T-C01/T-C02，不引用未读取的源码。
2. **T-C02 与治理记录一致**：本工作区 T-C02 70855 B / 953 行 / `91d9a951…`，与 `governance/T-G20/T-G20-governance-rescan-2026-12-20.md:195` 一致；其中 L195 记录 T-C01 为 128169 B / 1284 行 / `8489a997…`，而本工作区 T-C01 为 143774 B / 1411 行 / `f56d2718…`。两份 T-C01 差异原因未在本环境找到说明，**不得假定本工作区副本较新或较旧**；派单前请 manager 指定权威版本。
3. **MCP 相关文档版本差异**：`docs/rust-rewrite/mcp-tools.md:84` 仍写「默认内存账本」，而 `docs/rust-rewrite/standalone.md:345` 记录 T-I18 已移除该兼容行为、MCP 要求严格配置与显式路径。本次以 T-I18 当前实现与 `standalone.md:345` 为准，建议治理复核该文档漂移（非本任务修复）。
4. **T-C01 与当前实现面范围差**：T-C01 冻结的是 TS 参考实现；当前 Rust workspace 无 `daoMemoryAdmin` 管理面与 UI Remote 实现，二者不能按「已迁移」对待。

---

## 3. 契约冻结项逐项清点

### 3.1 30 个 Remote 方法逐项映射

**契约事实**（`docs/deliveries/T-C02/ui-contract-baseline.md:217-263`）：
- 宿主类 `DaoMemoryPanelController extends TypertRemoteService`，Remote 名 `daoMemoryPanel`，`static inject = ['daoMemory','daoMemoryAdmin','daoMemoryStore']`。
- **4 个方法免 scope**：`runtimeInfo`、`rebuildVectorIndex`、`testEmbedding`、`wakeTelemetry`；其余 **26 个**要求 scope，未绑定一律 `MEMORY_SCOPE_UNBOUND`（`memories` 经 `active()`、`confirmMany`/`rejectMany`/`deleteMany` 经 `readBatch()` 间接取 scope）。
- 浏览器不传 scope；方法参数为裸位置参数，尾参必须显式传（不得改省略尾参语义）。
- `confirmMany`/`rejectMany` 上限 `BATCH_LIMIT=100`；`deleteMany` 上限 `config.maxMemories`。
- 批量方法逐项执行、单项失败不中止；未捕获异常映射 `MEMORY_PANEL_UNAVAILABLE`；`readIds` 判空用 `trim()` 但保留原始 id，单 id 长度 ≤256。

**实现现状**：以下 30 个方法在 `SIDECAR_METHODS`（22 项）与 `SidecarService::dispatch`（`crates/adapters/dao-plugin-sidecar/src/service.rs:689-727`）中均**无对应 RPC 方法**；`dao-standalone serve` 复用同一服务，亦无。下表的「Rust 现状」是底层能力清点，「缺口分级」定义：
- **A**：核心能力已具备，缺装配暴露/RPC 投影/序列化（薄适配）。
- **B**：有部分原语，缺编排、校验、视图投影、配置上限或写路径。
- **C**：无直接原语，需新增核心实现。

| # | 方法（签名） | scope | 契约数据通道/要点 | 当前 Rust 实现面 | 缺口分级 | 建议落点 |
|---:|---|---|---|---|---|---|
| 1 | `list()` | 需要 | `admin.listCandidates` + `admin.listReview`，各限 `maxCandidates`，先候选后评审 | `Ledger::list_roots_in_scope` + `read_memory` 可遍历 root（`dao-core/src/ledger/store.rs:826-844,852-896`），`RootRecord.status` 含 `Candidate`/`Review`；`preview_of_value` 存在（`dao-memory/src/source.rs`）；**无 listCandidates/listReview 管理 API、无 `CandidateView` 投影、未消费 `maxCandidates`** | B | Rust 管理面 + UI RPC 适配层（待 DEC-01） |
| 2 | `memories(query?, tag?, limit?, offset?)` | 需要（经 `active()`） | `store.listActive` 分页；宿主侧 query/tag 过滤、`total` 为过滤后本页数、`hasMore` 为过滤前页满 | 可从 roots + read_memory 组合；`format_value` 在 `tool_handlers.rs` 公开；**无 `listActive(scope,pageSize,start)` 等价分页、无 UI 过滤语义实现、无 `maxMemories` 消费** | B | 同上 |
| 3 | `tags()` | 需要 | 活动 + 候选标签聚合；只取第一页；count 降序、同数 `localeCompare` 升序 | 无聚合函数；可由 1/2 数据组合；**`localeCompare` 排序与页上限未实现** | B | 同上 |
| 4 | `runtimeInfo()` | **免** | `admin.readRuntime`：`startedAt` + 已生效 embedding 路由（enabled/provider/model/dimensions/去凭据 baseUrl） | `ResolvedEmbeddingConfig` 可给 provider/model/dimensions/`safe_base_url()`/`redacted_json()`（`dao-config/src/embedding.rs:206-262`）；sidecar `status/get` 有 `startedAt`（`service.rs:641-660`）；**`AssembledRuntime` 未保留 resolved embedding 配置/客户端句柄（`assembly.rs:1251-1269`）；无 `RuntimeEmbedding`/`RuntimeInfoResult` 与 admin 方法** | B | Rust 管理面/装配 + UI RPC |
| 5 | `rebuildVectorIndex()` | **免** | 清空部署向量索引（不动记忆），返回 `cleared`、`clearedAliasVectors` | `VectorIndex::clear`（`vector_index.rs:348-351`）与 `AliasVectorIndex::clear`（`alias_vector_index.rs:143-147`）存在，但返回 `()`、无计数、`&mut`；**索引被移入工具依赖/语义通道，管理面无句柄；无 `MEMORY_VECTOR_INDEX_UNAVAILABLE` 码** | B | Rust 管理面 + UI RPC |
| 6 | `testEmbedding(draft?)` | **免** | 探针（可用未保存草稿）；返回 `{ok:true,dimensions,model,models}` 或 `{ok:false,code,message?}`；错误含 `EMBEDDING_DISABLED`/`EMBEDDING_CONFIG_INVALID`/`EMBEDDING_TEST_FAILED`/provider 透传 | `EmbeddingClient::probe`/`list_models` 存在（`embedding.rs:655-745`），`EmbeddingErrorCode` 11 个码齐全（`embedding.rs:34-80`）；`resolve_embedding_config`/`validate_embedding` 存在；**无「全可选 16 字段草稿」解析入口、无 RPC、装配未保留 embedding 客户端句柄** | B | Rust 管理面 + UI RPC |
| 7 | `confirm(memoryId)` | 需要 | `admin.confirmCandidate` | `Ledger::commit_revision` 支持指定 `root_status`（`store.rs:1428-1519`），可写入 supersede 候选的新 revision 并将 root 置 `Active`；**无 confirmCandidate 编排（读当前候选、构造新 revision/关系、保留头字段）** | B | Rust 管理面 + UI RPC |
| 8 | `reject(memoryId)` | 需要 | `admin.erase`，`changeReason` 固定串 `用户在 DAO 记忆面板驳回候选` | `mark_erasure`/`purge_erasure`（`dao-core/src/ledger/erasure.rs`）与 P2 适配层私有 `erase`（`p2_adapters.rs:198-236`）；**无 admin erase 封装/方法；固定中文串 0 命中** | B | Rust 管理面（写路径与固定串须逐字） |
| 9 | `confirmMany(ids)` | 需要（经 `readBatch()`） | 上限 100；逐项、单项失败不中止；异常→`MEMORY_PANEL_UNAVAILABLE` | 可组合 #7；**无批量编排、上限校验、单项错误收集** | B | Rust 管理面/适配层 |
| 10 | `rejectMany(ids)` | 需要（经 `readBatch()`） | 上限 100；固定串 `用户在 DAO 记忆面板批量驳回候选` | 可组合 #8；**批量编排与固定串缺失** | B | 同上 |
| 11 | `aliases(subjectId, facetId)` | 需要 | `admin.listAliases` → `AliasView`（subjectId/facetId/text/lang/kind/status/changeReason/createdAt） | `Ledger::list_aliases(scope, subject_key, facet_key)`（`ledger/store.rs:1675-1710`）与 `AliasRecord`（`model.rs:1507-1522`）存在；`alias.rs` 有名称规范化/校验；**键为 `subjectKey`/`facetKey`，需确认与 UI `subjectId`/`facetId` 编码一致；无 RPC/视图投影** | B | Rust 管理面 + UI RPC |
| 12 | `retireAlias(subjectId, facetId, text)` | 需要 | `admin.retireAlias`：同规范化形式整行退役，返回退役行数 | `AliasRecord.status` 支持 `Retired` + `retired_at`；`remove_alias_vector_on_retire` 仅清向量缓存（`alias.rs:223-229`）；**无 ledger 退役写 API（`put_alias` 以外无更新/退役函数）、无规范化整行退役编排、无 RPC** | C | Rust 后端新增别名退役写路径 + UI RPC |
| 13 | `backfillAliases(langs, limit?)` | 需要 | `admin.backfillAliases`；上限 `maxBackfillFacets`；返回 `{examined,proposed,skipped,failed}` | `backfill_facet_aliases`（`alias.rs:353-431`）与 `AliasBackfillOutcome`（`:327-332`）存在，但要求注入 completion 回调/model/scope；**无宿主 LLM 路由/模型接线、无 `maxBackfillFacets` 消费、无 RPC** | B | Rust 管理面/宿主接线 + UI RPC |
| 14 | `wakeTelemetry()` | **免** | `admin.readWakeTelemetry` → 只投影 `wakes`/`fallbackRate`/`embeddingCalls`；未接线返回 `MEMORY_TELEMETRY_DISABLED` | `WakeTelemetrySnapshot` 有 `wakes`/`fallback_rate`/`embedding_calls`（`telemetry.rs:33-51`）；`MemoryService::snapshot_telemetry` 存在（`service.rs:212-216`）；**sidecar/standalone 无对应 RPC；`MEMORY_TELEMETRY_DISABLED` 不在 Rust 枚举** | A/B | Rust 管理面/RPC + UI RPC |
| 15 | `reviewAlert()` | 需要 | `admin.listReview` 截断到 `maxCandidates`；`count >= threshold` 告警 | `RootRecord.status` 含 `Review`，cold 评审队列只有 `enqueue_review`/`claim_review`/`complete_review`/`fail_review`（`dao-core/src/cold/service.rs:814-900`），`stored_reviews` 私有；**无 listReview/计数、无阈值配置消费、无 RPC** | B | Rust 管理面 + UI RPC |
| 16 | `forgettingProposals()` | 需要 | `admin.listForgettingProposals` | `ForgettingProposalAdmin::list_forgetting_proposals`（`forgetting_proposals.rs:546-557`）与 `ForgettingProposal::to_json`（`:87-104`，字段与 `ForgettingProposalView` 逐一对应）；**`AssembledRuntime` 未实例化/暴露 admin（`assembly.rs:1251-1269`），sidecar 无 RPC** | A | Rust 装配/管理面 + UI RPC |
| 17 | `confirmForgetting(proposalId, consent?)` | 需要 | 仅 `consent === true` 透传；返回 `{proposalId,action,memoryId,revisionId?,purged?}` | `ForgettingProposalAdmin::confirm_forgetting_proposal`（`:559-654`）+ `ForgettingConfirmationOutcome`（`:238-244`）具备；**无装配/序列化/RPC** | A | 同上 |
| 18 | `dismissForgetting(proposalId)` | 需要 | 丢弃提议不动记忆；未知项 `MEMORY_NOT_FOUND` | `dismiss_forgetting_proposal` 返回 `bool`（`:656-693`），`false` 需由管理面映射 `MEMORY_NOT_FOUND`；**无装配/RPC** | A | 同上 |
| 19 | `p2Status()` | 需要 | `admin.readP2Status` → 10 项计数 | `P2Gate::read_p2_status`（`p2_surface.rs:139-141`）+ sidecar `admin/p2/status` 已输出逐字段一致的 camelCase JSON（`service.rs:932-958`）；**缺 UI 侧 scope 绑定语义与统一 UI 方法名/信封** | A（部分已有 RPC 投影） | 复用/扩展现有 P2 管理面 + UI RPC |
| 20 | `p2DreamProposals()` | 需要 | `admin.listDreamProposals` | `P2Gate::list_dream_proposals`（`p2_surface.rs:210-212`）具备；`DreamProposal` 结构存在（`p2_terminal.rs:1034-1040`）但无 `to_json`；**无 RPC；`MemoryToolHandlers::p2_gate()` 仅返回 `&P2Gate`（`tool_handlers.rs:1301-1303`），无 `&mut` 访问器** | A | Rust 管理面/装配 + UI RPC |
| 21 | `proposeP2Dream(input)` | 需要 | 校验摘要 1..=512、来源 1..=32、单来源 ≤256；`MEMORY_INPUT_INVALID` | `P2Gate::propose_dream`（`p2_surface.rs:171-207`）已做同等校验；**输入 DTO/JSON/RPC 与 `&mut` 暴露缺失** | A | 同上 |
| 22 | `decideP2Dream(proposalId, decision)` | 需要 | 批准/驳回；非 pending/未知行为按 admin | `P2Gate::decide_dream_proposal`（`:215-231`）+ `DreamDecision` 存在；**RPC 与 decision 字符串解析缺失** | A | 同上 |
| 23 | `recordP2Feedback(input)` | 需要 | kind 5 值、subject ≤128、body ≤1024 | `P2Gate::record_experience_feedback`（`:234-253`）已校验；`ExperienceFeedbackKind` 5 字面量与 wire 一致（`p2_terminal.rs:911-936`）；**RPC/视图序列化缺失** | A | 同上 |
| 24 | `runP2Maintenance()` | 需要 | 返回 `{ran,skipped,failed[{kind,error}]}` | `P2Gate::run_p2_maintenance`（`:162-168`）+ `P2RunOutcome`（`p2_terminal.rs:627-637`）具备；**需 `&mut` 暴露、枚举转字符串与 RPC** | A | 同上 |
| 25 | `create(draft)` | 需要 | `admin.commit`；写入语义：authority/sourceRefs/producer/producerVersion/observedAt/contentHash/randomUUID；标签 ≤8、单标签 ≤32 | `Ledger::commit_revision` + `random_uuid`（`idgen.rs:16-37`）+ `validate_revision` 具备；**无 admin commit 编排、draft 校验与固定元数据填充；`contentHash` 规范化风险见 GAP-08** | B | Rust 管理面（写路径）+ UI RPC |
| 26 | `update(memoryId, draft)` | 需要 | `store.read` + `admin.commit`；保留头版本不受管字段；非 active → `MEMORY_CONFLICT` | 同上；`RootRecord.status`/`MemoryStatus` 可判非 active；**无编排/校验/RPC** | B | 同上 |
| 27 | `deleteMemory(memoryId)` | 需要 | `admin.erase`；固定串 `用户在 DAO 记忆管理中删除记忆`；不存在 `MEMORY_NOT_FOUND` | erasure 原语具备；**固定串与管理面封装缺失** | B | 同上 |
| 28 | `deleteMany(ids)` | 需要 | 上限 `maxMemories`；固定串 `用户在 DAO 记忆管理中批量删除记忆` | 同上；**批量编排、上限与固定串缺失** | B | 同上 |
| 29 | `renameTag(from, to)` | 需要 | `admin.commit` + 候选走 `store.commitRevision`（不确认候选）；`from===to` 返回 `{updated:0,failed:[]}`；`标签管理：${source}`（截断 256） | `commit_revision` 可写；**无跨记忆/候选遍历改写编排、无 `标签管理：` 文案、无 RPC** | B | Rust 管理面 |
| 30 | `deleteTag(tag)` | 需要 | 同上，删除标签 | 同上；**无编排、无固定前缀文案、无 RPC** | B | 同上 |

**补充冻结语义（实现前必须落到用例）**：
- `renameTag` 的候选改写必须走 `commitRevision` 语义：`expectedGeneration = generation+1`、`rootStatus:'candidate'`、`supersedesRevisionId` 指向旧版、`relationType:'supersede'`、`relationRefs:[旧版]`，**绝不顺带确认候选**（`ui-contract-baseline.md:261`）。
- `memories` 过滤/分页口径：先按 `limit`（`min(limit,maxMemories)`）与 `offset` 取页，再在宿主侧过滤；`total` 为过滤后本页匹配数，`hasMore` 为过滤前页满（`:299-307`）。带过滤时客户端 offset 口径不一致属**已冻结现状**，不得顺手修复（`:591`）。
- 未知/未声明异常统一兜底 `MEMORY_PANEL_UNAVAILABLE`（`:262,398`）。

### 3.2 47 个 wire 类型逐项映射

**契约事实**：`ui-contract-baseline.md:107-211` 冻结 47 个导出类型；本次用脚本对 §3.1 表格逐行计数复核为 **47 行 = 22 interface + 25 type**（其中 `MemoryValue` 标注「5 分支判别联合」、`ExperienceFeedbackKindView` 标注「5 字面量」），与 §1 冻结计数一致。字段级形状以 `ui-contract-baseline.md:161-211` 为唯一权威，下表不复制全部字段，只列生产端、Rust 对应物与缺口。

| # | wire 类型 | 种类 | 生产方法 | 当前 Rust 对应物 | 缺口与落点 |
|---:|---|---|---|---|---|
| 1 | `WakeTelemetryView` | interface | `wakeTelemetry()` | `WakeTelemetrySnapshot`（`telemetry.rs:33-51`）含 `wakes`/`fallback_rate`/`embedding_calls` | 仅 3 字段投影需裁剪；无 DTO/RPC（Rust 管理面映射） |
| 2 | `MemoryValue` | type（5 分支） | 客户端表单/宿主读回 | `FacetValue`（`dao-core/src/ledger/model.rs:487-548`）5 分支及 JSON 形状一致（`ref` 字段名一致） | 需作为 UI DTO 显式类型/校验（T-I20 或共享契约） |
| 3 | `CandidateView` | interface | `list()` | `RootRecord` + `RevisionRecord` 可组合；`preview_of_value` 存在 | 缺 `preview`/字段投影/字段名映射；无 RPC |
| 4 | `MemoryView` | interface | `memories()` | 同上；`RevisionRecord.tags: Option<Vec<String>>` | 缺 tags 默认 `[]`、value/preview 视图与 RPC |
| 5 | `MemoryDraft` | interface | `create`/`update` | 无 | 需输入校验结构（bounds 见 T-C02 §5）；落点取决于写路径归属 |
| 6 | `PanelRefusal` | interface | 全部 Remote | 无；sidecar 为 JSON-RPC 错误信封 | T-I20/管理面适配层；见 §3.3.3 |
| 7 | `CandidateList` | type | `list()` | 无 | 结果信封，随 #1 方法一起补 |
| 8 | `ConfirmResult` | type | `confirm`/`reject`/`deleteMemory` | 无 | 结果信封 |
| 9 | `VectorIndexRebuildResult` | type | `rebuildVectorIndex()` | 无；`clear()` 无计数 | 需计数返回 + 结果类型 |
| 10 | `RuntimeEmbedding` | interface | `runtimeInfo()` | `ResolvedEmbeddingConfig` 可提供 provider/model/dimensions/`safe_base_url()`/`redacted_json()`（`dao-config/src/embedding.rs:227-262`） | 需固定 5 字段 DTO；装配需保留 resolved 配置 |
| 11 | `RuntimeInfoResult` | type | `runtimeInfo()` | sidecar `status/get` 有 `startedAt` 但形状不同 | 需专属结果类型/RPC |
| 12 | `MemoryPage` | interface | `memories()` | 无 | 分页结果类型 |
| 13 | `MemoryList` | type | `memories()` | 无 | 结果信封 |
| 14 | `MemoryMutation` | interface | `create`/`update` | 无（`commit_revision` 返回 generation） | 需 `memoryId/revisionId/generation` 视图 |
| 15 | `MemoryMutationResult` | type | `create`/`update` | 无 | 结果信封 |
| 16 | `EmbeddingTestResult` | type | `testEmbedding()` | `EmbeddingProbe` + `list_models` 结果可组合；`EmbeddingErrorCode` 已有 | 第二分支 `{ok:false,code,message?}` 与首分支形状特殊，需显式 DTO |
| 17 | `EmbeddingTestDraft` | interface | `testEmbedding()`（入参） | 无；`ResolvedEmbeddingConfig` 是解析后完整配置 | 需「16 字段全可选」草稿解析（适配 `resolve_embedding_config`） |
| 18 | `BatchItemResult` | interface | 批量方法 | 无 | 批量单项结果类型 |
| 19 | `BatchResult` | type | `confirmMany`/`rejectMany`/`deleteMany` | 无 | 批量结果信封 |
| 20 | `TagCount` | interface | `tags()` | 无 | 聚合视图 |
| 21 | `TagList` | type | `tags()` | 无 | 结果信封 |
| 22 | `TagMutationOutcome` | interface | `renameTag`/`deleteTag` | 无 | `updated`/`failed` 视图 |
| 23 | `AliasView` | interface | `aliases()` | `AliasRecord`（`model.rs:1507-1522`）语义相近 | 需 `subjectKey→subjectId`、`facetKey→facetId` 映射及字段命名 |
| 24 | `AliasList` | type | `aliases()` | 无 | 结果信封 |
| 25 | `AliasRetireResult` | type | `retireAlias()` | 无 | 需退役写 API 后返回行数 |
| 26 | `AliasBackfillResult` | type | `backfillAliases()` | `AliasBackfillOutcome`（`alias.rs:327-332`）字段一致（camelCase 需转换） | 需结果信封/JSON 映射 |
| 27 | `ReviewAlert` | interface | `reviewAlert()` | 无 | 需计数/阈值视图 |
| 28 | `ReviewAlertResult` | type | `reviewAlert()` | 无 | 结果信封 |
| 29 | `WakeTelemetryResult` | type | `wakeTelemetry()` | 无 | 结果信封 |
| 30 | `ForgettingProposalView` | interface | `forgettingProposals()` | **`ForgettingProposal::to_json()`（`forgetting_proposals.rs:87-104`）字段逐一对应** | 唯一已具直接 JSON 对应物的视图；仍需 RPC/结果信封 |
| 31 | `ForgettingProposalList` | type | `forgettingProposals()` | 无 | 结果信封 |
| 32 | `ForgettingConfirmationValue` | interface | `confirmForgetting()` | `ForgettingConfirmationOutcome`（`:238-244`）字段一一对应 | 需 camelCase JSON 序列化与可选字段省略语义 |
| 33 | `ForgettingConfirmResult` | type | `confirmForgetting()` | 无 | 结果信封 |
| 34 | `ForgettingDismissResult` | type | `dismissForgetting()` | 无 | `{ok:true}` 信封 |
| 35 | `P2StatusView` | interface | `p2Status()` | `P2Status` 10 项（`p2_runtime.rs:79-90`）+ sidecar `admin/p2/status` 已输出同构 camelCase JSON（`service.rs:932-958`） | 需抽为可复用 DTO 并补 UI 方法/信封 |
| 36 | `P2StatusResult` | type | `p2Status()` | 无 | 结果信封 |
| 37 | `DreamProposalView` | interface | `p2DreamProposals`/`proposeP2Dream`/`decideP2Dream` | `DreamProposal`（`p2_terminal.rs:1034-1040`）字段一致 | 缺 JSON 序列化与 RPC |
| 38 | `P2DreamList` | type | `p2DreamProposals()` | 无 | 结果信封 |
| 39 | `P2DreamResult` | type | `proposeP2Dream`/`decideP2Dream` | 无 | 结果信封 |
| 40 | `P2DreamDraft` | interface | `proposeP2Dream()`（入参） | 无独立类型；`P2Gate::propose_dream` 接两参数 | 需入参类型/校验对齐（512/32/256 已具备） |
| 41 | `ExperienceFeedbackKindView` | type（5 字面量） | `recordP2Feedback()` 入参 | `ExperienceFeedbackKind` 5 字面量一致（`p2_terminal.rs:911-936`） | 无 I/O 暴露 |
| 42 | `P2FeedbackDraft` | interface | `recordP2Feedback()`（入参） | 无独立类型；`P2Gate::record_experience_feedback` 接三参数 | 需入参类型/JSON 解析 |
| 43 | `ExperienceFeedbackView` | interface | `recordP2Feedback()` | `ExperienceFeedback`（`p2_terminal.rs:954-959`）字段一致 | 缺 JSON 序列化/RPC |
| 44 | `P2FeedbackResult` | type | `recordP2Feedback()` | 无 | 结果信封 |
| 45 | `P2MaintenanceOutcomeView` | interface | `runP2Maintenance()` | `P2RunOutcome`（`p2_terminal.rs:627-637`）结构一致；`P2TaskKind::as_str` 输出 `distribution-recalc` 等 kebab 串 | 需 ran/skipped 枚举→字符串、failed `{kind,error}` JSON 与 RPC |
| 46 | `P2MaintenanceResult` | type | `runP2Maintenance()` | 无 | 结果信封 |
| 47 | `TagMutationResult` | type | `renameTag`/`deleteTag` | 无 | 结果信封 |

**类型层结论**：
- 47 个**具名 wire DTO 在 Rust 中为 0**；直接可复用的内部结构只有 `FacetValue`（1）、`ForgettingProposal::to_json`（1 个视图）、`P2Status`（1 个视图，sidecar 已内联输出）、`AliasRecord`/`DreamProposal`/`ExperienceFeedback`/`P2RunOutcome`/`WakeTelemetrySnapshot`/`AliasBackfillOutcome`/`ResolvedEmbeddingConfig`/`EmbeddingProbe` 等**部分对应物**。
- 其余约 20 个为包装信封（`*List`/`*Result`/`Result` 联合）与 UI 专属入参/视图（`MemoryDraft`、`EmbeddingTestDraft`、`PanelRefusal`、`Batch*`、`Tag*`、`ReviewAlert`）。
- `EmbeddingTestDraft` 的 16 个全可选字段可与 `dao-config` 的 embedding 解析字段对齐（provider/model/baseUrl/apiKey/apiKeyEnv/dimensions/batchSize/timeoutMs/maxRetries/retryBaseDelayMs/cacheMaxEntries/cacheTtlMs/normalize/truncate/azureDeployment/azureApiVersion）；注意 `apiKey` 在 T-I16 口径只接受引用、内联字面量拒绝（`config-extensions.md:464`），UI 探针草稿若传字面量需按安全口径处理并留痕。

### 3.3 协议版本与信封

#### 3.3.1 sidecar 协议（Rust 已实现，T-I19 必须复用）

| 字段/常量 | 冻结值 | 实现依据 |
|---|---|---|
| 协议名 | `dsh-dao-sidecar` | `dao-ipc-protocol/src/lib.rs:46-47`；`sidecar-ipc.md:118` |
| 协议版本 | `1.0`（唯一受支持版本，严格匹配，不降级） | `lib.rs:49-61`、`negotiate_protocol_version`；`sidecar-ipc.md:118-120` |
| JSON-RPC 版本 | `"2.0"` | `jsonrpc.rs:13,99-106` |
| 请求信封 | `{"jsonrpc":"2.0","id":<string\|number\|null>,"method":"...","params":{...}?,"protocolVersion":"1.0"?,"timeoutMs":<正整数>?}` | `jsonrpc.rs:13-21,48-75`；`sidecar-ipc.md:110-112` |
| 成功响应 | `{"jsonrpc":"2.0","id":<同请求 id>,"result":{...}}` | `sidecar-ipc.md:113` |
| 错误响应 | `{"jsonrpc":"2.0","id":<同请求 id 或 null>,"error":{"code":<i64>,"message":"...","data":{...}?}}` | `error.rs:36-148`；`sidecar-ipc.md:114` |
| 错误 `data.code` | 领域码/拒绝码放 `data.code`；可附 `violations`；不回显 detail | `error.rs:115-137`；`sidecar-ipc.md:171-187` |
| 协议错误码 | `-32700`/`-32600`/`-32601`/`-32602`/`-32603`/`-32000`/`-32002`（未初始化） | `error.rs:13-27` |
| `initialize` 结果 | `protocol`、`protocolVersion`、`serverVersion`、`methods`、`adrEntries`、`limits{maxRequestBytes,maxResponseBytes,queueCapacity,maxConnections,requestTimeoutMs}` | `sidecar-ipc.md:120-121`；`service.rs:597-613` |
| 方法清单（22） | `initialize`,`ping`,`shutdown`,`status/get`,`config/get`,`capability/issue`,`recall/assemble_context`,`recall/awaken`,`tools/list`,`tools/call`,`admin/capability/{grant,revoke,release,list,check}`,`admin/p2/status`,`write_facet`,`assemble_context`,`awaken`,`check_capability`,`$/cancelRequest`,`notifications/initialized` | `lib.rs:72-95`；`service.rs:689-727`；`sidecar-ipc.md:124-149` |
| 令牌文件版本字段 | `{"token":"<64hex>","address":"127.0.0.1:<port>","protocolVersion":"1.0"}` | `sidecar-ipc.md:77`；`runtime.rs`/`auth.rs` |
| 版本引用来源 | `dao_ipc_protocol::PROTOCOL_VERSION`（单一来源） | `lib.rs:49`；`standalone/rpc.rs:315` 写令牌文件亦引用同一常量 |

补充：`initialize` 前除 `ping`/`initialize` 外返回 `-32002`；同连接重复 `initialize` 返回 `-32600`；请求 `protocolVersion` 不匹配返回 `-32602` + `data.supportedProtocolVersions=["1.0"]`（`sidecar-ipc.md:119-120`）。

#### 3.3.2 UI 版本化 RPC（契约要求 vs 现状）

| 项 | 契约/现状 | 依据 |
|---|---|---|
| 现状 | Remote 无协议版本字段、无版本协商；跨进程消息体为 `{ok,value}` / `{ok:false,code}`；方法参数为裸位置参数；`dao-ipc-protocol` 无 UI DTO/方法 | `ui-contract-baseline.md:91`；`lib.rs:72-95` |
| T-I20 必须保持 | 方法名、参数顺序、可选参数显式传参、`{ok,value}`/`{ok:false,code}` 信封兼容、参数原语义；不得改成省略尾参 | `ui-contract-baseline.md:91-92` |
| T-I20 引入 | 版本化、传输无关的 DTO/RPC 契约；插件形态经 DSH Remote 桥接；独立形态提供等价最小客户端适配层与本地 RPC | `ui-contract-baseline.md:90`、§12 |
| 与 sidecar 关系 | 使用同一 `protocolVersion:"1.0"` 字段与 JSON-RPC 2.0 信封/错误 `data.code` 约定；30 方法签名与 `{ok,...}` 信封由 T-I20 适配层保持；不把 UI 专有 DTO 写死进 sidecar | `sidecar-ipc.md:122,197` |
| 需澄清 | ① 新增版本字段的具体位置/形状（请求顶层 `protocolVersion` + `initialize` 协商，还是方法级 `v`/`apiVersion`）；② 失败信封见 §3.3.3；③ 30 方法由谁在 Rust 侧提供（§6） | T-C02 §2 C2、§12；§16.4 #4 |

#### 3.3.3 三层信封关系与契约歧义

当前契约同时出现三种「信封」，实现时必须区分，不得混用：

1. **传输层（sidecar）**：JSON-RPC 2.0 响应 `result` / `error{code,message,data}`；领域错误在 `error.data.code`（`sidecar-ipc.md:108-114,171-187`）。
2. **方法级业务信封**：每个 Remote 方法的返回值 `{ok:true, ...}` 或 `PanelRefusal {ok:false, code}`；`EmbeddingTestResult` 失败分支例外为 `{ok:false, code, message?}`（`ui-contract-baseline.md:170,180`）。`confirm`/`deleteMemory` 成功为 `{ok:true}`（无 `value`）；`rebuildVectorIndex`/`aliasBackfill` 成功把字段直接展开在顶层（`:172-173,190`）。
3. **Remote 外边层信封**：`ui-contract-baseline.md:468` 写 `RemoteResult<T>` 外层为 `{ok,value}` / `{ok:false,error:{code}}`；而同文档 `:91` 写跨进程消息体只有 `{ok,value}` / `{ok:false,code}`。**两者不一致**，T-I20 无法同时满足两种失败形状；本报告不自行选择，列为 DEC-03 请用户/manager/契约所有者裁定，并以裁定结果补测试。

### 3.4 固定中文串（逐字契约）

**契约事实**：逐字等价范围仅限 §4 已列明固定中文 `changeReason` 串；`ui-contract-baseline.md:260` 明确「持久化文案即契约……Rust 侧必须逐字等价」，`:594` 再次强调 4 条固定串与 `标签管理：{tag}` 前缀必须逐字保留，否则新写入数据与历史数据不可比。

| # | 触发场景 | 固定串（逐字） | 截断/条件 | 当前 Rust 实现 | 验收口径建议 |
|---:|---|---|---|---|---|
| 1 | `reject(memoryId)` 持久化 reason | `用户在 DAO 记忆面板驳回候选` | — | 全 `crates/` 0 命中 | Rust 写路径或 TS 适配层（按裁定归属）逐字节断言；落盘 revision 的 `changeReason` 读取比对 |
| 2 | `rejectMany(ids)` | `用户在 DAO 记忆面板批量驳回候选` | — | 0 命中 | 同上 |
| 3 | `deleteMemory(memoryId)` | `用户在 DAO 记忆管理中删除记忆` | — | 0 命中 | 同上 |
| 4 | `deleteMany(ids)` | `用户在 DAO 记忆管理中批量删除记忆` | — | 0 命中 | 同上 |
| 5 | 标签改写（`renameTag`/`deleteTag`） | `` `标签管理：${source}` ``（全角冒号 `：`） | 截断 256 | 0 命中 | 断言前缀与截断边界（255/256/257 字符） |
| —（关联，UI 层） | 新建表单默认 `changeReason` | `用户手动记录` | 表单默认值；`triggerLabel` 映射到 `trigger.manual` | 无 | UI 层文案/映射断言；若 T-I20 作为默认写入值传给 Rust，则落盘需一致 |

说明：除上表 5 条持久化串外，T-C02 不要求整体字节级相等（JSON 键序、空白、未列明字段不在约束内，`:91`）。

### 3.5 宿主配置、常量与上限

| 项 | 契约值 | 契约依据 | Rust 现状 | 缺口 |
|---|---|---|---|---|
| `maxCandidates` | 默认 20，正整数，构造期校验 `dao-memory-panel: <key> must be a positive integer` | `ui-contract-baseline.md:267-276`；`T-C01:370-379` | `dao-config/src/plugins.rs:286-292` 已校验默认值与 ≥1；无运行期字段 | 未传入 admin/sidecar，`list`/`reviewAlert` 无消费点 |
| `maxMemories` | 默认 500，正整数 | 同上 | 同上 | 未消费（`memories` 页大小、`deleteMany` 上限） |
| `maxBackfillFacets` | 默认 20，正整数 | 同上 | 同上 | 未消费（`backfillAliases` 上限） |
| `reviewAlertThreshold` | 默认 5，正整数 | 同上 | 同上 | 未消费（`reviewAlert` 阈值） |
| `TAG_LIMIT` | 8 | `ui-contract-baseline.md:282` | 无 UI 常量；`RevisionRecord.tags` 上限 8 已在校验层（`model.rs`） | 需管理面 draft 校验对齐 |
| `TAG_MAX_CHARS` | 32 | `:283` | 同上 | 同上 |
| `BATCH_LIMIT` | 100 | `:284` | 无 | `confirmMany`/`rejectMany` 上限 |
| `QUERY_MAX_CHARS` | 200（搜索串截断 `slice`） | `:285` | 无 | `memories` query 截断 |
| `DEFAULT_MAX_MEMORIES` | 见 T-C01 §5.5（500） | `:286` | 配置默认 500 存在 | 需桥接 |
| `DREAM_SUMMARY_MAX_CHARS` | 512 | `:287` | `p2_surface.rs:181-183` 已校验 UTF-16 ≤512 | 入参形状对齐即可 |
| `DREAM_SOURCES_MAX` | 32 | `:288` | `p2_surface.rs:184-188` 已校验 1..=32 | 同上 |
| `DREAM_SOURCE_MAX_CHARS` | 256 | `:289` | `p2_surface.rs:190-196` 已校验 ≤256 | 同上 |
| `FEEDBACK_SUBJECT_MAX_CHARS` | 128 | `:290` | `p2_surface.rs:241-246` 已校验 | 同上 |
| `FEEDBACK_BODY_MAX_CHARS` | 1024 | `:291` | `p2_surface.rs:241-246` 已校验 | 同上 |
| `MemoryValue` 边界 | text 1–4096；number 有限；unit 1–64；enum 1–128；ref 1–512 | `:295` | `FacetValue::from_json` 完全一致（`model.rs:495-520`） | 仅需复用/防漂移测试 |
| `MemoryDraft` 边界 | subjectId/facetId 1–128（trim 后）；changeReason 1–256（trim 后） | `:295` | 无 UI draft 校验 | 归管理面/draft 校验 |
| 写入语义 | authority=`authoritative`、sourceRefs=`['ui:dao-memory-manager']`、producer=`dao-memory-ui`、producerVersion=`1`、observedAt=`Date.now()`、contentHash=`sha256(JSON.stringify(value))`、memoryId=`randomUUID()` | `:258` | `commit_revision` 只校验/存字段；无这些默认值填充 | 管理面新增；GAP-08 键序风险 |
| 编辑语义 | 保留头版本除受管字段外的一切；kind/authority/sourceRefs/tags 重写；observedAt 沿用；值未变沿用原 contentHash | `:259` | 无 update 编排 | 管理面新增 |

### 3.6 错误码与本地化映射（与 Rust 现状对照）

**契约事实**（`ui-contract-baseline.md:390-411`）：
- UI 只按 `code` 选 locale key 并回填 `{code}`，不解析文案；未知码一律「阶段文案 + 码」；不新增码到文案映射。
- `MEMORY_SCOPE_UNBOUND` 是唯一有专属文案的码；`EMBEDDING_REQUEST_FAILED` 是唯一追加 `networkHint` 的码；`MEMORY_TELEMETRY_DISABLED` 整块隐藏不显示错误；`MEMORY_DISABLED` 仅令 P2 标签显示禁用态，不影响 Tier A。
- 所有码词汇见 `T-C01:479-531`（40 个 `MEMORY_*`，含 4 个 UI 本地拒绝码）与 `T-C01:577-592`（10 个 `EMBEDDING_*`）。

| 码 | 产生位置（契约） | Rust 现状 | 缺口 |
|---|---|---|---|
| `MEMORY_SCOPE_UNBOUND` | 所有 scope 检查（UI Host Remote） | 全仓 0 命中；`MemoryErrorCode`（`dao-memory/src/error.rs:16-53`）无该变体 | 若由 Rust 管理面发射需补（既属 §6.1 词汇，非新码）；否则 T-I20 适配层 | 
| `MEMORY_PANEL_UNAVAILABLE` | 客户端兜底（传输/抛出/缺省） | 0 命中 | 适配层/客户端处理 |
| `MEMORY_TELEMETRY_DISABLED` | 未接线计数器 | 0 命中 | 管理面/适配层 |
| `MEMORY_VECTOR_INDEX_UNAVAILABLE` | 设置页重建失败兜底 | 0 命中 | 管理面/适配层 |
| `MEMORY_INPUT_INVALID` | 入参/draft/标签/id 校验 | `MemoryErrorCode::InputInvalid` 已有 | 需管理面校验路径一并对齐 |
| `MEMORY_CONFLICT` | 编辑非 active | 已有 | 需 update 编排发射 |
| `MEMORY_NOT_FOUND` | 删除/忽略不存在项 | 已有 | 需管理面映射（如 dismiss 返回 false） |
| `MEMORY_DISABLED` | P2 关闭 | 已有；`P2Gate` 返回 | 需 UI 层映射到 P2 禁用态 |
| `MEMORY_CONSENT_REQUIRED` | 遗忘需同意 | 已有（`MemoryErrorCode::ConsentRequired`） | 需确认 `confirmForgetting` 对外映射是否折叠为 `MEMORY_INPUT_INVALID` 或透传（按参照行为，见 T-C02 §4 表未列该码） |
| `EMBEDDING_DISABLED` / `EMBEDDING_CONFIG_INVALID` / `EMBEDDING_TEST_FAILED` / `EMBEDDING_REQUEST_FAILED` | 探针 | `EmbeddingErrorCode` 11 个码齐全（`embedding.rs:34-80`） | 需 `testEmbedding` 错误到 `EmbeddingTestResult` 第二分支的映射 |
| 存储/治理码（透传） | `daoMemoryAdmin`/`store` | `MemoryErrorCode` 18 个变体 + 治理 `violations` 透传（`service.rs:113-120`） | 管理面需透传而非改为泛化错误 |
| `MEMORY_RUNTIME_UNAVAILABLE` / `MEMORY_FEEDBACK_UNAVAILABLE` / `MEMORY_VECTOR_INDEX_DISABLED` | `dao-memory/src/admin.ts` 侧 | `MemoryErrorCode` 无对应变体；字符串透传可承载 | 管理面实现时按既有词汇字符串发射，不新增码 |

### 3.7 本地化与 spec 映射（摘要，不复制键表）

| 项 | 契约事实 | 验收口径建议 |
|---|---|---|
| `daoMemoryPanel` | 162 keys，zh/en/ja/es/fr/de/ru/pt 8 语言 | 键数=162；8 语言字典齐全；21 条共享键按 T-C02 §11.2 复用英文 |
| `daoMemorySettings` | 156 keys，仅 zh/en 2 语言 | 键数=156；只断言 2 语言，不得按 8 语言断言 |
| `triggerLabel` / `handleLabel` | 7 个机器触发串→key（含 `用户手动记录`）；15 个句柄段→key（`_`→`-`，大小写不敏感） | 已知值本地化、未知值原样保留 |
| 6 个 UI spec | 118 用例：host 46 / manager.client 22 / panel.client 18 / panel.mount.client 16 / settings.client 13 / store.client 3 | 逐用例行为等价；`reject` 与 `rebuildVectorIndex` 宿主无直接断言（间接/有限，是否补测试留用户决定，T-C02:512） |
| 8 语言分域裁定 | 面板 8、设置 2（2026-12-20 裁定 §3） | T-V20 按分域断言 |

---

## 4. 当前 Rust 实现面与总体缺口

### 4.1 现有可复用面（按 crate）

| crate / 模块 | 已有能力（与本任务相关） | 依据 |
|---|---|---|
| `dao-ipc-protocol` | 协议名/版本/支持版本；JSON-RPC 2.0 解析/响应构造；`protocolVersion`/`timeoutMs`；有界帧；错误信封与领域码映射；ADR 能力 token 与四入口拒绝顺序；`SIDECAR_METHODS`（22） | `src/lib.rs`、`jsonrpc.rs`、`error.rs`、`frame.rs`、`capability.rs` |
| `dao-plugin-sidecar` | 同步 `SidecarClient`（Unix/TCP 令牌握手、`initialize`/`shutdown`）；`SidecarService` 22 方法分发；P2 状态、工具调用、召回、能力管理、配置/状态摘要；单实例锁/传输/认证/队列/取消/超时/关停 | `src/service.rs:536-727`、`client.rs:113-241`、`server.rs`、`runtime.rs` |
| `dao-standalone` | CLI/MCP/本地 RPC；`serve` 复用 `SidecarService::from_parts` 与同一 `PROTOCOL_VERSION`；严格配置/路径/单写者 | `src/rpc.rs:250-338`、`standalone.md:99-145` |
| `dao-memory` 核心 | 12 工具注册/处理器（`tool_registry.rs`、`tool_handlers.rs`）；唤醒/召回/上下文装配（`service.rs`、`context.rs`）；遥测快照（`telemetry.rs`）；别名规范化/回填/向量（`alias.rs`、`alias_vector_index.rs`）；向量索引与 `clear()`（`vector_index.rs`）；embedding 解析/探针/模型列表（`embedding.rs`）；P2 门控与管理面（`p2_surface.rs`、`p2_runtime.rs`、`p2_terminal.rs`）；遗忘提议管理（`forgetting_proposals.rs`）；工作记忆；装配（`assembly.rs`） | 各文件 |
| `dao-core` | 账本 SQLite（6 表）：`list_roots_in_scope`、`get_root`、`get_revision`、`read_memory`、`read_history`、`commit_revision`、`compare_and_set_root`、`mark_erasure`/`purge_erasure`、`put_alias`/`get_alias`/`list_aliases`、`put_ingest`/`list_ingest`、`put_facet_schema`/`list_facet_schemas`；冷检索服务与评审队列（仅 enqueue/claim/complete/fail）；`FacetValue`/`RootRecord`/`RevisionRecord`/`AliasRecord` 等模型 | `dao-core/src/ledger/{store,model,erasure,governance}.rs`、`cold/service.rs` |
| `dao-config` | 统一严格配置、9 包字段 schema 与默认值（含 `client-ui-dao-memory` 4 键）、embedding 解析与脱敏、persona/skill/扩展点 | `plugins.rs:286-329`、`embedding.rs:206-262`、`config-extensions.md` |

### 4.2 关键跨层缺口

| 编号 | 缺口 | 证据/影响 | 建议归属 |
|---|---|---|---|
| GAP-01 | **UI 30 方法 RPC 零暴露** | `lib.rs:72-95` 仅 22 方法；`service.rs:689-727` 无任何 UI 方法；sidecar 与 standalone serve 同源 | 视 DEC-01：Rust 管理面/协议扩展 + T-I20 适配层 |
| GAP-02 | **47 wire DTO 零具名类型** | 无 `CandidateView`/`MemoryView`/`MemoryPage`/`Batch*`/`Tag*`/`ReviewAlert`/`Runtime*` 等；仅内部结构可映射 | `dao-ipc-protocol`（共享 DTO）或 T-I20 TS 类型层（待裁定） |
| GAP-03 | **无 `daoMemoryAdmin` 管理面** | 缺 listCandidates/listReview、listActive 分页、confirmCandidate、erase 封装、commit 封装、tag 聚合/改写、reviewAlert；`AssembledRuntime` 只有 config/document/registry/memory_service/cold/ledger 等，不暴露管理服务 | Rust 后端新增管理服务模块（建议 `dao-memory::admin` 或 sidecar 管理服务层） |
| GAP-04 | **装配未保留/暴露 admin 所需句柄** | `AssembledRuntime`（`assembly.rs:1251-1269`）不保留 resolved embedding 配置/客户端、vector/alias 索引句柄、`ForgettingProposalAdmin`；`SidecarService::from_parts`（`service.rs:536-562`）只接收 config/registry/memory_service/document/issuer/transport/limits/metrics，不接收 ledger/cold/p2 管理句柄 | Rust 装配层 + sidecar 服务 |
| GAP-05 | **P2 管理面可变访问缺失** | `MemoryToolHandlers::p2_gate()` 仅 `&P2Gate`（`tool_handlers.rs:1301-1303`），无 `p2_gate_mut`；`propose_dream`/`decide_dream_proposal`/`record_experience_feedback`/`run_p2_maintenance` 需 `&mut P2Gate`（`p2_surface.rs:162-253`） | Rust 核心/管理面小改（接口变更需独立验收） |
| GAP-06 | **别名退役写路径缺失** | `AliasRecord.status=Retired` 有模型，无状态更新函数；`list_aliases` 过滤 retired；仅 `remove_alias_vector_on_retire` 清缓存 | Rust 后端新增退役 API（台账/别名层） |
| GAP-07 | **UI 4 个配置键无运行期消费** | `dao-config` 有校验默认值与 ≥1（`plugins.rs:286-292`），`MemoryCoreConfig` 无对应字段，sidecar 不读取 | Rust 管理面参数注入 + T-I19 配置桥接 |
| GAP-08 | **`contentHash=sha256(JSON.stringify(value))` 键序风险** | T-C02:258 固定该算法；Rust `serde_json::Map` 默认 BTreeMap 字典序（除非启用 preserve_order），与 JS 对象插入序可能不同；`FacetValue` 有固定字段顺序但通用 `Value` 序列化不保证 | 契约澄清/规范化实现 + 跨语言 golden 测试 |
| GAP-09 | **UI 本地错误码未进 Rust 枚举** | `MEMORY_SCOPE_UNBOUND`/`MEMORY_PANEL_UNAVAILABLE`/`MEMORY_TELEMETRY_DISABLED`/`MEMORY_VECTOR_INDEX_UNAVAILABLE` 全仓 0 命中 | 按发射点归属：管理面或 T-I20 |
| GAP-10 | **5 条固定中文串缺失** | 全 `crates/` 0 命中；写路径若在 Rust，必须逐字补齐 | Rust 写路径（T-C02:260,594 指定 Rust 侧等价） |
| GAP-11 | **UI 版本化 RPC 契约未设计** | 无版本字段/协商/传输无关 DTO；`dao-ipc-protocol` 仅 sidecar 协议；失败信封歧义（§3.3.3） | T-I20 + 契约澄清（DEC-03） |
| GAP-12 | **TS 适配层与 UI 宿主接线不在本仓库** | `README.md:58`、`workspace-skeleton.md:110` 明确在 DSH 仓库；本任务输入无 TS 参照包 | T-I19/T-I20 交付形态需 DEC-04 裁定 |
| GAP-13 | **P2 管理结果序列化未完成** | `DreamProposal`/`ExperienceFeedback`/`P2RunOutcome` 无 `to_json`；`P2TaskKind` 的 kebab 串未在 UI 契约中逐项冻结（T-C02 只写 `ran/skipped:string[]`，具体字符串取自参照实现，需参照包确认） | 管理面序列化 + 参照包确认 |
| GAP-14 | **真实宿主与 Windows 未测** | `sidecar-ipc.md:268-272`、`standalone.md:260-269`、`T-C02:595` 均记录未测；Node 环境版本不足 | T-I19/T-I20/T-I21 验收环境要求 |

### 4.3 不能复用/必须新增的清单（按层）

- **Rust 协议/类型层**：UI 版本字段/协商、47 个 DTO（或与 TS 共享的 DTO 定义）、30 方法名映射、版本化错误映射；`SIDECAR_METHODS` 与 `initialize` 结果在扩展时同步。
- **Rust 管理面**：候选/评审列表与视图、分页/过滤/标签聚合、确认/驳回/批量、commit/update/delete/批量删除、标签改写、别名列表/退役/回填、wakeTelemetry、reviewAlert、runtimeInfo、rebuildVectorIndex、testEmbedding、遗忘提议/确认/丢弃、P2 状态/梦/反馈/维护。
- **Rust 装配层**：在 `AssembledRuntime`/`SidecarService` 保留并注入 ledger/cold/embedding resolved config 与客户端/vector+alias index/P2 可变句柄/`ForgettingProposalAdmin`/UI 4 配置键。
- **TS 侧（T-I19）**：Cordis 插件壳、sidecar 启动/监督/退出/孤儿回收、配置桥（严格 JSON）、工具宿主接线（12 工具、`sessionQuery`/证据/trace）、P2 后台定时器、让出/降级。
- **TS 侧（T-I20）**：版本化 DTO/RPC、Host Remote 30 方法、独立形态最小客户端适配层、React UI 接线、6 spec 118 用例、8/2 语言、固定中文串所在层按裁定。
- **T-I21**：双形态联调（插件形态 + 独立形态）、跨形态一致性/重启/降级/单写者，真实宿主实测证据。

---

## 5. T-I19 / T-I20 / T-I21 三者边界

### 5.1 边界表（以仓库现行文档为准）

| 维度 | T-I19（DSH 插件薄适配层） | T-I20（UI 宿主接线） | T-I21（双形态联调） |
|---|---|---|---|
| 定位依据 | `README.md:58`、`workspace-skeleton.md:110`、`substrate-p2-forgetting.md:87`、`sidecar-ipc.md:268`、`standalone.md:263` | `T-C02:12,90-92`、`README.md:58`、`standalone.md:263` | `README.md:58`、`workspace-skeleton.md:110`、`standalone.md:263` |
| 代码落点 | DSH 仓库内 `dsh-plugin-adapter`（TS；本 Rust workspace 外） | DSH 仓库内 `client-ui-dao-memory`（React UI 保持 TS；本 Rust workspace 外） | 两形态联合验收（TS 插件/UI + Rust sidecar/standalone） |
| 核心职责 | Cordis 生命周期、sidecar 启动/监督/参数与配置传递、`initialize` 协商 `1.0`、退出/孤儿回收、配置桥（T-I16 严格 JSON 与 `client-ui-dao-memory` 4 键）、12 工具宿主接线（`sessionQuery`/证据/trace/能力守卫）、P2 后台定时器、让出与降级 | 版本化 DTO/RPC（30 方法/47 类型）、`daoMemoryPanel` Host Remote 实现、React 组件/五标签/设置页接线、独立形态最小客户端适配层与本地 RPC、locale（panel 8 / settings 2）、6 spec 118 用例、固定中文串所在层（按 DEC-05） | 双形态端到端联调：插件形态与独立形态各自启动、同一核心/同一协议 `1.0`、单写者/单实例/重启/失败降级、真实宿主与用户实测证据 |
| 不做/禁止 | 不改 React 组件与 `client-ui-dao-memory`；不实现 30 Remote 方法；不新增运行时 npm 依赖；不绕过 sidecar 协议 | 不改 Cordis 插件壳/sidecar 生命周期；不改工具契约/MCP；不写业务规则到 UI；不新增运行时 npm 依赖；不顺手修冻结缺陷（`hasMore` offset） | 不替代实现；不把静态检查当行为等价；不宣称未经用户实测的「可用」 |

### 5.2 跨层交接点（必须写进派单契约）

| 交接点 | 上游 | 下游 | 契约事实/风险 |
|---|---|---|---|
| sidecar 启动与连接 | T-I19 | T-I20 的 Host Remote/独立客户端 | sidecar 现有 `SidecarClient` 是 Rust 同步客户端，TS 侧需独立实现同协议客户端（JSON-RPC 2.0 + `protocolVersion:"1.0"` + Unix/TCP 令牌握手）；安装路径/socket/令牌文件约定（`sidecar-ipc.md:77,204-237`） |
| 30 方法的 Rust 后端能力 | Rust 管理面/桥接 | T-I20 | 若 Rust 不提供，T-I20 无法仅靠现有 22 方法实现 30 方法；见 DEC-01/DEC-02 |
| 配置桥 | T-I19（读取宿主/严格配置） | T-I20（设置页）、Rust 管理面 | 4 个 UI 键默认值/校验已有（`plugins.rs:286-292`）；设置页保存状态机依赖 `runtimeInfo().startedAt`（T-C02 §9.3），需 Rust runtimeInfo 或适配层提供 |
| 固定中文串写路径 | Rust 管理面 / T-I20 | 持久化数据 | T-C02 要求 Rust 侧逐字等价；若写路径在 Rust，T-I19/T-I20 均不得改写字符串 |
| 事件/活动源 | T-I19 / DSH 宿主 | T-I20 `refresh` | T-C02 §12 列 `remote.$on('api-session/activity')` 500ms 去抖、`connection.generation`；独立形态需等价活动源或显式降级记录 |
| 工具与 P2 定时 | T-I19 | Rust 核心 | 12 工具门控、P2 后台维护（`background_timer_enabled`/间隔）由宿主适配层接线（T-V15 F-05）；T-I19 不得改核心工具契约 |
| 独立形态本地 RPC | Rust `dao-standalone serve` | T-I20 最小客户端 | 现有 `serve` 复用 22 方法；若 UI 方法加在 sidecar，必须同时覆盖 standalone serve（两者共用 `SidecarService`，`standalone.md:95`） |

### 5.3 明确不建议的越界

- T-I19 不应修改 `client-ui-dao-memory` 或 30 个 `@Remote` 方法签名/本地化字典。
- T-I20 不应重写 Cordis 插件生命周期、sidecar 进程监督或配置加载器。
- T-I21 不应在联调期「顺手修复」T-C02 §6 已知缺陷或新增错误码/依赖。
- 任一角色不得绕过 `dao-ipc-protocol` 协议常量另立版本字符串或错误信封。

---

## 6. 需用户裁定的仓库边界与契约问题

| 编号 | 待裁定事项 | 事实依据 | 不裁定的影响 | 建议选项（仅供决策，不预设立场） |
|---|---|---|---|---|
| DEC-01 | **30 个 UI Remote 方法的后端落点**：Rust sidecar/管理面提供 UI 方法，还是 TS 适配层把 30 方法翻译到既有 22 + 新增核心 RPC？ | `sidecar-ipc.md:122,197` 说 sidecar 不写死 UI DTO、T-I20 保持 30 方法与信封；但当前 Rust 无 `daoMemoryAdmin`，现有 22 方法不含 list/memories/tags/confirm/create/alias/tag/forgetting/P2 管理等 | T-I20 大部分方法无后端可调；派单验收无法定义 | 选项 A：新增 Rust 管理面 + 委托 RPC（推荐给 `dsh-backend` 前置任务，T-I19/T-I20 消费）；选项 B：扩展 sidecar 直接暴露 30 方法（需修订 `sidecar-ipc.md` 边界与 T-I17 契约）；选项 C：在 TS 中直接实现管理面（违背 README「Rust 重写」目标且需在 DSH 仓库访问账本，不推荐） |
| DEC-02 | **sidecar 是否允许新增 admin/UI RPC 方法**，以及是否修订 `sidecar-ipc.md` 的「不把 UI 专有 DTO 写死进 sidecar」口径 | `sidecar-ipc.md:122,197`；`SIDECAR_METHODS` 22 项（`lib.rs:72-95`） | 后端任务无法确定允许操作范围与接口契约变更是否需另立任务 | 选项 A：保持 sidecar 通用，新增通用 admin RPC（如 `admin/memory/*`、`admin/alias/*`、`admin/tag/*`、`admin/embedding/*`）由 T-I20 映射；选项 B：修订边界面允许 UI DTO；需 manager 按「接口变更单独建任务验收」规范执行 |
| DEC-03 | **UI 失败信封的权威形状**：`{ok:false,code}` 还是 `{ok:false,error:{code}}`，以及 `EmbeddingTestResult` 的特殊分支与 `{ok:true}` 无 value 的成功形状如何统一 | `ui-contract-baseline.md:91` vs `:468`；`:170-172,180` | T-I20 无法同时满足两种信封，测试断言与客户端 `codeOf()` 行为会分叉 | 请契约所有者澄清分层：若 `RemoteResult<T>` 是生成式 Remote 外层、`PanelRefusal` 是方法返回值，则两者可共存；请明确各层字段并冻结测试；若二者指同一层，需修订 T-C02 并登记漂移 |
| DEC-04 | **T-I19/T-I20/T-I21 的代码与交付物仓库位置**：在 DSH 仓库（`dsh-plugin-adapter`/`client-ui-dao-memory`）开发并以补丁交付，还是在本 Rust 仓库新建目录承接？ | `README.md:58`、`workspace-skeleton.md:110`：TS 包「不在本 Rust workspace 内」；`sidecar-ipc.md:268`/`standalone.md:263` 将宿主接线归 T-I19/T-I20/T-I21 | 本仓库任务卡要求的「唯一主交付物」路径与允许操作无法确定；本任务输入 9 TS 包也不在本仓库 | 选项 A：TS 侧在 DSH 仓库功能分支开发、以补丁交付到本任务交付目录（与 T-C01/T-C02 一致）；选项 B：在本仓库建对应 TS 目录并纳入 workspace/CI（需明确许可证/CI/依赖预算影响）；选项 C：分为两份任务卡分别管理 |
| DEC-05 | **固定中文串与 UI 本地错误码的发射层**：由 Rust 管理面写入/发射，还是由 T-I20 Host Remote 在调用前填充/兜底？ | `ui-contract-baseline.md:260`「Rust 侧必须逐字等价」；`:594`；4 个 UI 本地码在 `T-C01:531` 归为 Host Remote/浏览器侧本地拒绝码 | 若双方都实现会产生双份事实源；若都不实现则写入数据不可比 | 建议：持久化 5 条串由实际执行写盘的一侧拥有且唯一（若 Rust 写盘则 Rust 必须内置并测试）；4 个 UI 本地码由 T-I20/Host Remote 发射，Rust 仅在需要时按既有词汇透传，不新增码；`MEMORY_SCOPE_UNBOUND` 需明确由哪层检查（Rust `scope=None` 或 TS 适配层） |
| DEC-06 | **T-C01 权威副本与 9 个 TS 参照包获取** | 本工作区 T-C01 `f56d2718…`（1411 行）vs T-G20 `8489a997…`（1284 行）；TS 包缺失 | 验收依据漂移；无法做行为等价与 §15/S1–S20 完整校验 | 请 manager/用户指定权威 T-C01 文件并挂载交接包（只读），在派单前校验 sha256 |
| DEC-07 | **engines/DSH 基线版本**：按交接包 commit `f0218723…`（rc.2）还是当前 DSH 最新（rc.2→HEAD 已发生接口变化） | `T-C02` 头表；`docs/deliveries/T-B03/dsh-baseline-recheck.md:197,200,326` 记录 `AgentRegistry.register` 移除、槽位契约变更 | T-I19/T-I20 可能使用已移除 API 或与最新槽位不兼容 | 请裁定目标 DSH 基线，并要求适配层按最新接口复核（T-B03 建议） |
| DEC-08 | **是否补充 `reject` 与 `rebuildVectorIndex` 的宿主直测** | `ui-contract-baseline.md:512`：2 个方法无宿主 spec 直接断言，证据强度为「间接/有限」，是否补测留用户决定 | T-V20 覆盖强度与「30/30」表述口径不确定 | 选项 A：不补测，验证报告按「间接/有限」标注；选项 B：另立任务补 2 条 host spec |
| DEC-09 | **`contentHash` 跨语言规范化口径** | `ui-contract-baseline.md:258`；Rust `serde_json::Map` 默认字典序（GAP-08） | 新建/编辑记忆的 `contentHash` 可能与 TS 历史值不可比 | 请裁定：按 JS 插入序固定字段序生成、或明确规范化 JSON 规则并加跨语言 golden 用例；不得仅由实现者自定 |

> 说明：T-C02 §16.4 的已裁定项（`EmbeddingVector` 不存在、`hasMore`/offset 现状冻结、8 语言分域、版本化 RPC 现状为零）在本文按已裁定事实使用，不列为待决。

---

## 7. 可直接派单的输入清单（按任务建议）

> 以下为「派单输入包」建议；最终是否拆分为独立 Rust 后端任务取决于 DEC-01/DEC-02/DEC-04 裁定。所有任务均须遵守七项工件齐全才派单（目标/输入/依赖/允许操作/验收条件/唯一主交付物/责任角色）。

### 7.1 T-I19（DSH 插件薄适配层）建议派单输入

| 项 | 内容 |
|---|---|
| 目标 | 在 DSH 仓库实现 Cordis 薄适配层：启动/监督/退出 sidecar，协商协议 `1.0`，桥接严格配置与 `client-ui-dao-memory` 4 键，接线 12 工具宿主（`sessionQuery`/证据/trace/能力守卫）与 P2 后台定时器，实现让出与降级。 |
| 必读输入 | `docs/rust-rewrite/sidecar-ipc.md`（协议/生命周期/CLI/权限/已知限制）；`docs/rust-rewrite/standalone.md`（配置/路径/失败矩阵/三开关/锁关系）；`docs/rust-rewrite/tools-registry.md`（12 工具/门控/接缝）；`docs/rust-rewrite/mcp-tools.md`（边界，不改 MCP）；`docs/deliveries/T-C01/contract-baseline.md` §0.1/§2/§3/§5/§6；`crates/adapters/dao-plugin-sidecar`（只读消费，`SidecarClient`/协议常量）；`crates/core/dao-config`（只读消费）。 |
| 前置依赖 | DEC-01/DEC-02（若需 Rust 侧配合）、DEC-04（仓库位置）、DEC-06（权威基线/参照包）；`dao-plugin-sidecar` 可执行体与 `dao-config` 已存在。 |
| 允许操作（建议） | 按裁决在 DSH 仓库/指定目录写 TS 适配层与测试；不改 `client-ui-dao-memory`、不改 Rust 核心契约、不新增运行时 npm 依赖、不改 MCP 工具契约。 |
| 验收口径（建议） | ① sidecar 启动/`initialize` 版本 `1.0`/stdout 为空/关停清理/stdin EOF/双实例拒绝/单写者错误；② 配置桥产生的严格 JSON 可被 `dao-standalone`/`dao-plugin-sidecar` 加载，4 个 UI 键默认值与 ≥1 校验正确；③ 12 工具门控矩阵与 P2 禁用零副作用不回退；④ `sessionQuery`/证据/trace 接缝真实适配有测试；⑤ 降级/让出路径有测试与明确日志（不含凭据/路径）；⑥ 交接包/参照包可用时行为对照；⑦ T-V19 独立验证通过。 |
| 唯一主交付物（建议） | 按 DEC-04 裁定的 T-I19 补丁/分支交付清单（含说明文档与测试证据）。 |
| 责任角色（建议） | 后端/适配（单层 TS 适配属已定边界；若跨 Rust 协议则按裁决拆给后端）。 |

### 7.2 T-I20（UI 宿主接线）建议派单输入

| 项 | 内容 |
|---|---|
| 目标 | 在 `client-ui-dao-memory` 实现版本化 DTO/RPC 与 Host Remote 30 方法（保持签名/位置参数/信封兼容），接入 React UI/五标签/设置页/本地化（panel 8 语言、settings 2 语言），提供独立形态最小客户端适配层与本地 RPC，保持 6 spec 118 用例行为等价。 |
| 必读输入 | `docs/deliveries/T-C02/ui-contract-baseline.md` 全文（重点 §2–§13、§15、§16.4）；`docs/deliveries/T-C01/contract-baseline.md` §5.5/§6/§10；`docs/rust-rewrite/sidecar-ipc.md` §4/§5/§8；`docs/rust-rewrite/standalone.md` §3–§6；`docs/rust-rewrite/mcp-tools.md`（不改）；9 个 TS 参照包（待挂载）。 |
| 前置依赖 | DEC-01/DEC-02（后端能力来源）、DEC-03（信封裁定）、DEC-04（仓库位置）、DEC-05（固定串/本地码归属）、DEC-06（基线/参照包）、DEC-07（DSH 基线）；以及 DEC-01 对应的 Rust 管理面/RPC 就绪。 |
| 允许操作（建议） | 按裁决在 DSH 仓库/指定目录修改 UI 包 TS/TSX 与测试；不改 Cordis 插件壳/sidecar 生命周期；不新增运行时 npm 依赖（仅 devDependencies 且单列理由）；不改工具/MCP 契约；不修冻结缺陷。 |
| 验收口径（建议） | ① 30 方法签名/参数顺序/显式尾参/scope 规则（4 免 scope、26 需 scope）逐项对照；② 47 wire 类型字段级一致；③ 版本化 RPC 字段/协商与 sidecar `protocolVersion:"1.0"` 兼容；④ 成功/失败/`EmbeddingTestResult` 特殊分支信封与裁定一致；⑤ 5 条固定中文串落盘/传输逐字一致（在最终归属层断言）；⑥ 4 配置键默认值与常量上限（8/32/100/200/512/32/256/128/1024）行为一致；⑦ 分页/过滤/`hasMore` 已知现状冻结；⑧ 10 组 102 字段/3 预设/7 态保存/五标签交互与 6 spec 118 用例；⑨ 本地化 162/156 key 与 8/2 语言分域；⑩ 独立形态最小客户端适配层覆盖 T-C02 §12 全部解耦点（含 `remote.llm.listConfigurableProviders`、活动源降级记录、`configForms` 缺失行为）；⑪ T-C02 §15 S1–S20 全过；⑫ T-V20 独立验证通过（含 2 个间接/有限方法口径按 DEC-08）。 |
| 唯一主交付物（建议） | 按 DEC-04 裁定的 T-I20 补丁/分支交付清单。 |
| 责任角色（建议） | 前端（UI 宿主接线）；若涉及 Rust DTO/协议扩展，拆给后端并单独立验收。 |

### 7.3 T-I21（双形态联调）建议派单输入

| 项 | 内容 |
|---|---|
| 目标 | 联调插件形态（DSH 插件 + sidecar + UI）与独立形态（`dao-standalone serve` + 最小客户端 UI 壳），验证双形态共享核心与协议版本一致、生命周期/重启/失败降级/单写者/单实例、真实宿主与用户实测。 |
| 必读输入 | `docs/rust-rewrite/standalone.md` §2–§6/§9；`docs/rust-rewrite/sidecar-ipc.md` §3–§6/§9；`docs/deliveries/T-C02/ui-contract-baseline.md` §12–§14；`docs/deliveries/T-C01/contract-baseline.md` §0.1（双形态均须验证、Windows 必含、未经用户实测不得称可用）；`README.md`。 |
| 前置依赖 | T-I19、T-I20 完成并可运行；Rust sidecar/standalone 可执行体；真实 DSH 宿主环境（含 Node ≥24.9）与 Windows 实测环境。 |
| 允许操作（建议） | 只做联调配置/测试/证据与必要缺陷报告；不绕过各自契约改条款；修复回各自任务卡。 |
| 验收口径（建议） | ① 双形态分别启动、完成 `initialize 1.0`、调用代表性 UI 方法（至少覆盖 Tier A 读/写、P2、别名、设置 runtimeInfo/testEmbedding/rebuildVectorIndex）并落盘核对；② 固定中文串与 5 标签/设置页行为在真实宿主可见；③ 单实例/单写者/重启/关停/强杀恢复/降级路径；④ Windows x64 与 Linux x64 实测记录（Windows 由用户本地实测反馈）；⑤ 独立形态无 DSH 依赖也可达成 T-C02 §12 的等价行为或显式降级记录；⑥ 不宣称“可用”除非用户实测通过。 |
| 唯一主交付物（建议） | T-I21 联调报告与证据包（含双形态运行命令、退出码、关键响应/落盘断言、已知限制）。 |
| 责任角色（建议） | 按裁决的跨层联调角色（需覆盖 TS 与 Rust 两侧）。 |

### 7.4 若 DEC-01/DEC-02 选 A（新增 Rust 管理面/RPC），建议前置后端任务包

| 项 | 内容 |
|---|---|
| 建议目标 | 在 Rust 核心/适配层新增 UI 管理面与 RPC 投影，完整覆盖 §3.1 30 方法底层能力、§3.2 可映射 DTO、§3.4 固定中文串、§3.6 错误码、§3.5 配置上限。 |
| 必读输入 | 本文 §3–§4；`docs/rust-rewrite/sidecar-ipc.md`；`docs/deliveries/T-C02/ui-contract-baseline.md:217-263,267-307,390-411`；`docs/deliveries/T-C01/contract-baseline.md:479-531,577-592`；相关 Rust 模块。 |
| 验收口径（建议） | ① 每个方法有请求/响应/错误测试与 JSON 形状断言；② `list`/`memories`/`tags` 分页过滤/排序边界（含 `hasMore` 冻结口径）；③ 5 条中文串逐字节；④ 批量上限/逐项失败/异常兜底；⑤ 别名退役与标签改写不改确认候选；⑥ 遗忘/P2 禁用与启用矩阵；⑦ `runtimeInfo`/`embedding` 探针草稿/`rebuildVectorIndex` 计数与失败码；⑧ 无新稳定错误码、无新外部依赖、无 `unsafe`；⑨ 独立验证通过；⑩ 若改 `SIDECAR_METHODS`/协议能力，按接口契约变更单独验收并同步 `sidecar-ipc.md`。 |
| 唯一主交付物（建议） | 后端补丁 + 说明文档 + 测试证据（由 `dsh-backend` 承担；跨层契约变更需 manager 协调）。 |

---

## 8. 验证命令与结果摘要（本分析报告自检，非独立验证）

```bash
# 输入清点与哈希
sha256sum docs/deliveries/T-C01/contract-baseline.md \
          docs/deliveries/T-C02/ui-contract-baseline.md \
          docs/rust-rewrite/sidecar-ipc.md docs/rust-rewrite/standalone.md \
          docs/rust-rewrite/tools-registry.md docs/rust-rewrite/mcp-tools.md
wc -l docs/deliveries/T-C01/contract-baseline.md docs/deliveries/T-C02/ui-contract-baseline.md

# 基线计数复核（只读解析）
python3 - <<'PY'
# 读取 T-C02 §3.1 类型表与 §4 方法表
# 实测：wire 类型 47（interface 22 + type 23 + 特殊 type 2）；Remote 方法 30
PY

# 实现面核对（只读）
grep -n 'SIDECAR_METHODS' crates/adapters/dao-ipc-protocol/src/lib.rs
grep -n '"status/get"\|"admin/p2/status"\|"tools/call"' crates/adapters/dao-plugin-sidecar/src/service.rs
grep -rn '用户在\|标签管理\|用户手动记录' crates
grep -rn 'MEMORY_SCOPE_UNBOUND\|MEMORY_PANEL_UNAVAILABLE\|MEMORY_TELEMETRY_DISABLED\|MEMORY_VECTOR_INDEX_UNAVAILABLE' crates
```

结果摘要：
- 输入 6 份文档全部存在，哈希与行数见 §2.1；T-C02 与 T-G20 记录一致，T-C01 不一致（§2.3）。
- T-C02 表格计数脚本输出：wire 类型 47（22 interface + 23 `type` + 1 `type（5 分支判别联合）` + 1 `type（5 字面量）`，合计 25 个 type）；Remote 方法 30；无重复名。
- `SIDECAR_METHODS` 为 22 项，不含任何 UI 30 方法；`SidecarService::dispatch` 匹配同 22 项（+通知/取消）。
- 5 条固定中文串与 4 个 UI 本地码在 `crates/` 均 0 命中；`client-ui-dao-memory` 4 配置键在 `dao-config` 存在（默认 20/500/20/5，≥1 校验）。
- 本报告未修改任何代码、契约、依赖或锁文件；仅新增本文档。

---

## 9. 风险与遗留

1. **未读取 TS 参照包**：当前结论基于 T-C01/T-C02 冻结文本与 Rust 代码；未冻结细节（如 `P2TaskKind` 的 UI 字符串、`triggerLabel` 其余 6 个机器串、`localeCompare` 的具体实现排序差异）需在参照包可用时确认。不得将本文视为行为等价结论。
2. **T-C01 权威版本未定**：本文引用行号基于本工作区副本（1411 行 / `f56d2718…`）；若 manager 指定其他版本，引用行号可能漂移，结论事实项需复核。
3. **契约内部歧义未决**：DEC-03（信封）与 DEC-01/DEC-02（后端落点）未决前，T-I19/T-I20 的实现与验收条件不完整，建议 manager 不派实现单，或先派契约澄清任务。
4. **真实宿主/Windows/Node 环境未具备**：T-C02 未运行测试（Node v22.23.4 < 24.9），Rust 侧真实 DSH 宿主与 Windows 均未实测（`sidecar-ipc.md:268-272`、`standalone.md:260-269`）；验收必须包含达标环境与用户实测，不得以静态检查替代。
5. **跨语言哈希/排序**：`contentHash=sha256(JSON.stringify(value))` 与 `localeCompare` 排序是中英/跨语言易漂移点（GAP-08、GAP-03），建议在 T-I20/管理面任务中显式加 golden 用例。
6. **写路径与固定串唯一事实源**：若 Rust 与 TS 两侧都拼装固定中文串或都发射 UI 本地码，会产生双份事实源风险；需按 DEC-05 明确唯一归属。
7. **装配层句柄扩展属接口变更**：若为 admin 暴露修改 `AssembledRuntime`/`SidecarService::from_parts`/`SIDECAR_METHODS`，按团队规范属接口变更，需单独任务验收并同步文档与测试；本次仅记录，不实施。
8. **MCP 文档漂移**（`mcp-tools.md:84` 与 `standalone.md:345`/T-I18 实现不一致）属治理范围，本次未修复。

---

[Context: 使用率约 82%；状态摘要：T-I19P 只读分析已完成，产出 `docs/deliveries/T-I19/T-I19-T-I20-gap-analysis.md`：清点 30 方法/47 类型/协议与信封/5 条固定中文串/4 配置键及 Rust 信息缺口，含 T-I19/T-I20/T-I21 边界、9 项待用户裁定（仓库边界与契约歧义）、分任务派单输入与验收口径；验证命令仅为只读哈希/计数/grep 自检，未独立验证。压缩建议：后续派单只需保留本文档路径、§3.1/§3.2 映射表、§6 待裁定项（DEC-01–DEC-09）与 §7 派单包；无需保留本会话中的长文件读取输出。]
