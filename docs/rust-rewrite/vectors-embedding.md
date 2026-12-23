# T-I23 — 向量与别名向量 + embedding 抽象与语义唤醒

> **状态标注：历史快照 / 已被取代（GOV-04/GOV-05 治理标注，2026-12-23）**
> 本文是 2026-12-20 T-I23 阶段冻结快照；文中 8 成员 / 68 包（60 外部）/ 依赖上限 60 / “不引入 N-API” / Windows 未实测 / 默认 362 passed、all-features 370 passed 等均为当时口径，已被 2026-12-21 N-API 集成与后续提交取代；历史结论原文保留不改写。当前权威来源：`docs/rust-rewrite/workspace-skeleton.md`（10 成员 / 87 包 = 10 工作区 + 77 外部 / 外部上限 80 / `deny.toml` 仅禁 `tokio`、`sqlx` / CI `linux-x64`+`windows-x64`）、`SECURITY.md`、`.github/workflows/ci.yml`、`docs/rust-rewrite/napi-integration.md`（2026-12-22 Windows x64 验证记录）与最新 CI run 原始输出。**当前测试数以 CI run 原始输出为唯一事实源**；本文内测试数（362/370、169/177 等）为 2026-12-20 T-I23 阶段历史值，无对应 CI run 原始输出，属未锚定历史值。

> **边界更新（2026-12-21）**：本文 T-I23 交付时点的“不引入 N-API”约束仅描述当时范围；
> 2026-12-21 新增独立 N-API 适配层 `crates/adapters/dao-napi`，并在 `build-native.mjs` 默认启用
> `embedding` feature 供 N-API/standalone/sidecar 使用本地 OpenAI-compatible HTTP 端点。
> 详见 `napi-integration.md` 与 `build-and-release.md`。

| 项 | 值 |
|---|---|
| 任务卡 | T-I23 向量与别名向量 + embedding 抽象与语义唤醒（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 基线链 | T-I10 骨架 → T-I11 账本 → T-I22 账本生命周期 → T-I12 冷索引（`f67907e8…`）→ T-I16 配置体系（修订件，35 文件）→ T-L03 v4（`8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`，119013B；v3 已作废）→ T-I14 记忆核心修订件（`650d533f…`）→ T-I15 基底/P2/遗忘（`aa9692e6…`）；**本行为 T-I23 补丁应用基线（止于 T-I15），当前 8 成员发布链见 `license-provenance.md` 基线起点** |
| 输入 | 历史非官方 TS 包 `dao-memory`（`vector-index.ts`、`vector-index-file.ts`、`alias-vector-index.ts`、`embedding.ts`、`wake-semantic.ts` 及 `tests/vector-index.spec.ts`、`tests/alias-vector-index.spec.ts`、`tests/embedding.spec.ts`、`tests/wake-semantic.spec.ts`、`tests/wake-semantic-multilingual.spec.ts`、`tests/fixtures/wake-semantic-multilingual.json`）；T-C01 §4.4/§5.1（embedding）/§6.5/§7 行 29/37/64/69/70；T-I10/T-I11/T-I12/T-I16/T-L03/T-I14/T-I15 当前交付件；T-V23 独立验证报告（F-01/F-02/F-03/F-05/F-07/F-08/F-04）；T-B02 合成夹具（vector-index / alias-vector / corrupted，只读） |
| 唯一主交付物 | 可干净应用补丁 `T-I23-vectors-embedding.patch`（交付副本 `deliveries/T-I23/T-I23-vectors-embedding.patch`）；本文件为七项工件、行为/差异/验证说明与手工步骤 【外部历史】 |
| 依赖 | T-I10、T-I14、T-I16、T-I15（顺序 T-I15 → T-I23；以基线链当前件为准） |
| 允许操作 | 仅后端实现/测试/补丁；新增/修改 `dao-memory` 向量、别名向量、embedding、语义唤醒模块与测试；HTTP/TLS 作为可选 feature；不改主仓库根、不合并、不修改他人交付物 |
| 结论 | 向量索引 v2、别名向量 v1（默认容量 20000）、4 Provider embedding 客户端（默认关闭、无网络 I/O，HTTP/TLS 受 `embedding` feature 门控）、语义唤醒通道与多语向量行为全部落地并通过测试；T-V23 FAIL 项 F-01/F-02/F-03/F-05/F-07/F-08/F-04 已修复，并 rebase 到 T-I15（`aa9692e6…`）；新增稳定错误码 0；`unsafe` 0；未新增任何外部 crate（含 optional）；新增 93 个测试（默认构建 85 + `embedding` feature 8），在 T-I15 基线（277）之上全工作区默认 `362 passed / 0 failed / 1 ignored`、`--all-features` `370 passed / 0 failed / 1 ignored`（2026-12-20 T-I23 阶段历史值，未锚定历史值）；依赖/unsafe/deny/audit/SPDX/license-policy 门禁通过；Windows、真实外部端点/HTTPS 未实测（详见 §8） |

---

## 1. 七项工件

| # | 工件 | 本任务口径 |
|---:|---|---|
| 1 | 目标 | 实现 Rust 向量索引 v2、别名向量缓存 v1、embedding 客户端抽象（4 Provider、配置/凭据/批处理/重试/缓存/维度校验/错误码）及语义唤醒排序/跨语向量门控，保持向量空间隔离与有界性 |
| 2 | 输入 | 见上表「输入」；以卡片原文与 T-C01 为唯一规范 |
| 3 | 依赖 | T-I10、T-I14、T-I16；T-I12 冷索引与 T-I22 为链上基线 |
| 4 | 允许操作 | 仅后端实现/测试/补丁；新增 `dao-memory` 模块与测试；`embedding` HTTP/TLS 作为可选 feature（启用时直接依赖 5 ≤ 14）；不引入 tokio/sqlx/N-API；不改主仓库根、不合并 |
| 5 | 验收条件 | 卡片 5 条：①向量索引 v2 与别名向量 v1 文件头/版本/模型/维度/scope 分区/容量/淘汰/损坏与旧 v1 兼容及向量空间隔离；②embedding 默认关闭且未启用不产生网络 I/O，4 Provider 配置/环境回退/凭据仅引用/批处理/重试/缓存/归一化/维度/`truncate`/稳定错误码；③语义唤醒相似度下限/RRF/门控/超时/缓存回退/多语向量身份与宽度；④依赖预算/unsafe/日志脱敏；⑤补丁干净可应用 + 手工步骤（独立验证 T-V23 待执行） |
| 6 | 唯一主交付物 | `deliveries/T-I23/T-I23-vectors-embedding.patch` 【外部历史】 |
| 7 | 责任角色 | `dsh-backend` |

---

## 2. 实现范围与模块

| 文件 | 职责 |
|---|---|
| `crates/core/dao-memory/src/vector_index.rs` | 向量索引 v2（`VectorIndex`、`VectorEntry`、`VectorIndexHit`、`cosine_similarity`、`scope_key`、`OrderedStore`）；v1 升级读取；损坏/未知版本容忍 |
| `crates/core/dao-memory/src/alias_vector_index.rs` | 别名向量缓存 v1（`AliasVectorIndex`、`AliasVectorEntry`、`DEFAULT_ALIAS_VECTOR_CAPACITY=20000`）；实现 T-I14 `AliasVectorCache`；`ScopedAliasVectorCache` 绑定 scope 供语义通道使用 |
| `crates/core/dao-memory/src/embedding.rs` | `EmbeddingClient`、`EmbeddingClientOptions`、`EmbeddingError/EmbeddingErrorCode`、`CancelToken`、`EmbeddingTransport`、4 Provider 请求构造/响应解析、批处理/去重/重试/缓存/归一化/维度校验/`probe`/`list_models`、复用 T-I16 配置解析；禁用态三入口零连接；非 2xx 不回显响应体 |
| `crates/core/dao-memory/src/embedding_http.rs` | `#[cfg(feature = "embedding")]` 最小同步 HTTP/1.1 + TLS 传输（rustls ring + 平台根证书 `rustls-native-certs`，读取 `SSL_CERT_FILE`/`SSL_CERT_DIR`）；响应头严格 ≤64 KiB；默认构建不编译、不联网 |
| `crates/core/dao-memory/src/wake_semantic.rs` | `SemanticChannel`、`SemanticWakeOptions`、`SemanticSurface`、`script_of`、`semantic_ranking`、`fuse_rankings`、`normalize_input`、`DurableAliasVectors`、共享遥测与超时/回退 |
| `crates/core/dao-memory/src/service.rs` | `MemoryService` 接入语义通道：`with_semantic` / `set_semantic_channel` / `telemetry_handle`；`wake_semantic && enabled` 强制门控语义通道，关闭时仅关键词通道；遥测句柄改为共享 `Rc<RefCell<WakeTelemetry>>` |
| `crates/core/dao-memory/src/lib.rs` | 新增模块与公开导出 |
| `crates/core/dao-memory/Cargo.toml` | `[features] default=[]`、`embedding = ["dep:rustls","dep:rustls-native-certs"]`；可选依赖 `rustls =0.23.49`、`rustls-native-certs =0.8.4` |
| `deny.toml` | **不修改**（新依赖许可证均落在 T-L03 的 7 项宽松白名单内） |
| `Cargo.lock` | 新增可选 rustls/ring/平台根证书依赖链（外部包 31 → 60，仍 ≤60） |
| `tests/*.rs` | 新增 5 个测试文件 + 1 份多语录制夹具（来源见 §6.3） |

### 2.1 关键语义（与历史非官方 TS 包快照逐项对齐）

- **向量空间隔离**：一个文件只属一个 `(model, dimensions)` 空间；`scope` 是文件内 `scopeKey = JSON.stringify([tenantId, workspaceId, ownerId])` 分区。头不匹配时整份忽略且不重写；下次写入替换为新空间头。
- **向量索引 v2**：`{version:2, model, dimensions: number|null, entries:[{scopeKey, memoryId, revisionId, vector}]}`；`put` 校验非空有限向量与维度；`search` 同 scope 同长度余弦、降序稳定排序、`limit<1`/空查询返回空；`removeMemory` 只删同 scope 同 memoryId；`clear` 清空并持久化空 v2 文件。
- **旧 v1 兼容**：`{version:1, entries:[... 每条带 model ...]}` 只保留当前 model（且当实例声明维度时向量长度匹配）的条目；下次写入升级为 v2。
- **别名向量 v1**：`{version:1, model, dimensions, entries:[{scopeKey, aliasText, vector}]}`；`put` 同键先删后插（移到最新）；超过容量（默认 20000，最小 1）从最旧淘汰；`remove` 返回是否命中并持久化；写失败保留常驻缓存不抛错。
- **损坏容忍**：非法 JSON/截断/非对象/未知版本/外部空间整份按空；条目逐条校验跳过；不重写原文件（与 T-B02 corrupted 夹具逐项一致）。
- **Embedding 客户端**：
  - 配置解析复用 T-I16 `dao-config::resolve_embedding`（显式 > `DSH_DAO_EMBEDDING_*` 环境 > Provider 默认；Qwen3 离散维度；`truncate`；Azure 必填；凭据仅 `env:`/`credential:`/`apiKeyEnv` 引用、不落盘、递归脱敏）。
  - 构造不做 I/O；`enabled=false` 时 `embed`/`probe` 立即 `EMBEDDING_DISABLED`，`list_models` 立即返回本地空结果，三入口均不解析凭据、不创建传输线程、不发起任何连接；默认构建使用 `UnavailableTransport`（`EMBEDDING_REQUEST_FAILED`，无网络栈）。
  - 4 Provider：`openai`（Bearer + `/embeddings`，body `model/input/dimensions[/truncate]`）、`azure-openai`（`api-key` + `/openai/deployments/{enc}/embeddings?api-version={enc}`，body `input/dimensions`）、`ollama`（`/api/embed`，body `model/input`，无凭据）、`cohere`（Bearer + `/embed`，body `model/texts/input_type/embedding_types`）。
  - 批处理按 `batchSize` 分批、去重、保序；缓存键 `provider\0model\0dimensions\0text`，LRU + TTL（0 禁用/0 TTL 禁用），统计 `size/hits/misses/evictions`；归一化 L2（零向量不变）；响应维度校验 `EMBEDDING_DIMENSION_MISMATCH`。
  - 重试：408/429/≥500 或网络/超时（`maxRetries`，指数退避 `retryBaseDelayMs * 2^attempt`）；400/响应结构/维度错误不重试；取消 `EMBEDDING_ABORTED`；超时 `EMBEDDING_TIMEOUT`；失败请求不缓存。
  - 非 2xx 错误消息只保留 Provider 名与 HTTP 状态码（可选 request-id 未输出）；**任何上游响应体都不进入错误消息、Debug、Display 或日志/detail**。
  - `probe` 返回实际维度与模型（不强制配置维度）；`listModels` 仅 openai/cohere，过滤畸形/重复 id，失败 `EMBEDDING_MODELS_UNAVAILABLE`。
  - 额外 `EmbeddingClient` 实现 `SemanticEmbedder`，可直接注入语义通道。
- **语义唤醒**：
  - 服务接入由 `config.wake_semantic && config.enabled` 强制门控：`with_semantic` 关闭时不安装通道，`awaken` 即使被 `set_semantic_channel` 绕过也忽略通道，embedder 调用数为 0，结果与纯关键词通道逐项一致；`wake_semantic=true` 时仍保留 T-I14 词法 `signals`，仅语义新项 `signals=None`。
  - 文本为空/词法最好 rank ≥ `gateRank`/无别名 → 直接词法（记录 `lexical`）；别名上限 `max(1, maxAliases)`，隐藏别名不参与；每候选文本 = 非隐藏别名 + objectId + facet。
  - 输入归一化（NFKC/小写/空白折叠/trim），缓存键 `model\0归一化文本`；先查持久别名向量再走进程内缓存；只把缺失文本送一次 embedding 批次；返回长度不符/空向量/失败/超时全部回退词法（记录 `semanticFallbacks`）。
  - 相似度下限 `minSimilarity`，跨文字系统别名使用 `crossScriptMinSimilarity`（`script_of`：任一 Han/假名→Han，Cyrillic→Cyrillic，Latin→Latin，否则 Other）；每候选取最好别名（不累加）；RRF `1/(k+rank)` 融合，同分按词法位置；`topK` 截断；词法已有项保留 `signals` 只更新 `rank`；仅语义新项 `signals=None`。
  - 遥测计数公式与 T-I14 `WakeTelemetry` 一致（`wakes/semanticWakes/fusedWakes/semanticAttempts/semanticFallbacks/embeddingCalls/embeddingTexts`）。

---

## 3. 错误码与登记

**新增稳定错误码：0（无）。** 全部复用契约基线已登记者：

| 码 | 归属 | 本卡用途 |
|---|---|---|
| `EMBEDDING_CONFIG_INVALID` | §6.5 #1 | 配置解析非法（数字/provider/env/模型/baseUrl/Azure/维度/`truncate`）；运行时非 ollama 无可用凭据 |
| `EMBEDDING_RESPONSE_INVALID` | §6.5 #2 | 非 JSON/非对象/缺 data/畸形向量/非有限数/Cohere 缺 float/无 probe 向量 |
| `EMBEDDING_DIMENSION_MISMATCH` | §6.5 #3 | 返回向量长度与配置维度不一致（含缺失向量按长度 0 处理） |
| `EMBEDDING_MODELS_UNAVAILABLE` | §6.5 #4 | 非 openai/cohere、HTTP 失败或响应无 data 数组 |
| `EMBEDDING_DISABLED` | §6.5 #5 | 客户端未启用时 `embed`/`probe`（`list_models` 返回本地空结果，零连接） |
| `EMBEDDING_INPUT_INVALID` | §6.5 #6 | 空文本/仅空白 |
| `EMBEDDING_ABORTED` | §6.5 #7 | 请求前/请求中外部取消 |
| `EMBEDDING_TIMEOUT` | §6.5 #8 | 单次请求超过 `timeoutMs` |
| `EMBEDDING_REQUEST_FAILED` | §6.5 #9 | 传输不可达/HTTP 非 2xx/默认构建未启用 HTTP feature |
| `EMBEDDING_TEST_FAILED` | §6.5 #10 | 仅枚举保留（UI 兜底，客户端不发射） |
| `EMBEDDING_CREDENTIAL_MISSING` | §6.6.2 #23（T-I16） | 配置解析阶段 `enabled=true` 且非 ollama 缺引用/显式引用无法解析 |
| `CONFIG_FIELD_ENUM` / `CONFIG_FIELD_RANGE` / `CONFIG_FIELD_STEP` / `CONFIG_SECRET_REFERENCE_INVALID` | §6.6.2（T-I16） | 配置 schema 阶段拒绝非法枚举/范围/内联字面量密钥 |

**差异说明（配置阶段与 TS 解析器的码位不同）**：
1. TS `resolveEmbeddingConfig` 对配置对象内非法 `provider` 报 `EMBEDDING_CONFIG_INVALID`；本链经 T-I16 schema 先报 `CONFIG_FIELD_ENUM`（路径 `plugins.dao-memory.embedding.provider`），环境变量 `DSH_DAO_EMBEDDING_PROVIDER` 非法仍报 `EMBEDDING_CONFIG_INVALID`。
2. TS 允许配置内联 `apiKey` 字面量；本链硬约束/T-I16 只接受 `env:`/`credential:`/`apiKeyEnv`，内联字面量报 `CONFIG_SECRET_REFERENCE_INVALID` 且不回显。
3. TS 缺 API key 统一报 `EMBEDDING_CONFIG_INVALID`；本链配置解析阶段拆分为 `EMBEDDING_CREDENTIAL_MISSING`（§6.6.2 #23），客户端运行时未解析到凭据仍报 `EMBEDDING_CONFIG_INVALID`（§6.5 #1）。
上述均为 T-I16 已登记口径，本卡未新增或改写任何稳定码。

---

## 4. 与历史非官方 TS 包快照的已知差异

| 主题 | 历史非官方 TS 包快照 | Rust 实现 | 等价性与影响 |
|---|---|---|---|
| 异步/同步 | Promise/AbortSignal | 同步 API；超时/取消由工作线程 + 通道轮询实现 | 行为等价；阻塞线程在取消/超时后仍按内部超时退出，不阻塞调用方 |
| 配置解析 | `embedding.ts` 内自解析（允许字面量 apiKey） | 复用 T-I16 `dao-config::resolve_embedding` | 默认值/环境回退/4 Provider/Qwen 维度/`truncate` 等价；密钥引用策略与部分错误码见 §3 |
| HTTP/TLS | 全局 `fetch`（自动重定向/代理/证书） | `embedding` feature 内最小 HTTP/1.1 + rustls（ring + 平台根证书 `rustls-native-certs`） | 端点请求/响应形状等价；不跟随 3xx、不读代理/系统代理、不实现 HTTP/2；无应用级 CA 配置键，但平台/环境根证书生效（`SSL_CERT_FILE`/`SSL_CERT_DIR` 按 `rustls-native-certs` 语义读取，独立验证自建 CA 实测 200）；未对真实外部 HTTPS Provider 实测 |
| 禁用态入口 | `embed` 检查 `enabled`，`probe`/`listModels` 不检查 | `embed`/`probe` 返回 `EMBEDDING_DISABLED`，`list_models` 返回本地空结果 | 三入口禁用态均零连接、零凭据解析（T-V23 F-01 修复） |
| 非 2xx 错误 | 错误消息含响应正文前 200 字符 | 错误消息仅含 Provider 名与 HTTP 状态码，不含任何上游正文 | 防止上游回显凭据进入错误/日志（T-V23 F-02 修复）；可选 request-id 暂未输出 |
| 请求超时 | `AbortController` + 定时器 | 外层等待 + 传输层读写超时；`listModels` 也受 `timeoutMs` 约束 | 有界性更强；`EMBEDDING_TIMEOUT`/`EMBEDDING_ABORTED` 分类一致 |
| 向量索引写失败 | `VectorIndex.put` 抛错；`AliasVectorIndex` 吞错 | 两者均吞错并保留常驻条目（`put` 返回是否接受） | 避免唤醒路径被磁盘故障打断；解析内容与持久化结果一致 |
| 余弦相似度畸形输入 | 零向量返回 0；长度不等时 JS 语义产生 NaN | 空/长度不等/非有限/零向量统一返回 0 | 常规向量逐值一致；畸形输入更保守 |
| 多语夹具 | 录制 Qwen3-Embedding-4B 向量文件 | 测试复制同一录制夹具（静态、离线） | 维度/身份/排序/阈值断言等价；真实在线推理与延迟未测 |
| JSON 键/数字格式 | `JSON.stringify` 紧凑输出 | 手写有序紧凑 JSON；`f64` 序列化（如 `1.0`） | 解析后语义等值；字段顺序与 TS 一致，整数字面量带 `.0` 不构成契约差异 |
| 别名向量持久缓存回调 | `aliasVectors.get/put(text)` | `DurableAliasVectors` + `ScopedAliasVectorCache`（内部复用 T-I14 归一化） | 键与归一化行为等价 |
| 服务遥测 | 通道与服务共享 `WakeTelemetry` 引用 | `SharedWakeTelemetry = Rc<RefCell<WakeTelemetry>>`，`MemoryService::with_semantic` 绑定 | 计数与派生率等价；单线程语义（与核心同步模型一致） |

---

## 5. 依赖、许可与安全

- **默认构建**：`dao-memory` 运行时外部直接依赖仍为 1（`serde_json`）；全工作区 tier1 direct=3、external=16；不编译网络栈。本次 T-V23 修复与 T-I15 rebase **未新增任何外部 crate（含 optional）**；`Cargo.lock` 工作区成员 6 → 7（新增 T-I15 `dao-substrate` 内部成员），外部包保持 60。
- **启用 `embedding` feature**：`dao-memory` 直接依赖 +2（`rustls =0.23.49`、`rustls-native-certs =0.8.4`）；全工作区 tier1 direct=5（≤14）、external=29（≤60）；`Cargo.lock` 外部包 60（≤60，触顶；以上为 T-I23 历史值，当前外部 77 / 上限 80，见 `workspace-skeleton.md`）；`tokio/sqlx/napi` 0 命中（历史口径；2026-12-21 起 `dao-napi` 引入 `napi`/`napi-derive`，`deny.toml` 仅禁 `tokio`/`sqlx`）；全部依赖 `rust-version ≤ 1.100.1`。
- **新增依赖清单（全部仅在 `embedding` feature 下进入构建，许可证均在 T-L03 的 7 项宽松白名单内，最终清单仍待用户确认）**：

| 包 | 版本 | 用途 | 许可证 |
|---|---|---|---|
| `rustls` | 0.23.49 | TLS 1.2/1.3 实现 | Apache-2.0 OR ISC OR MIT |
| `rustls-native-certs` | 0.8.4 | 读取平台根证书库 | Apache-2.0 OR ISC OR MIT |
| `ring` | 0.17.14 | rustls 密码学后端 | Apache-2.0 AND ISC |
| `rustls-webpki` / `untrusted` | 0.103.17 / 0.9.0 | 证书路径校验 | ISC |
| `subtle` | 2.6.1 | 常量时间比较 | BSD-3-Clause |
| `rustls-pki-types` / `zeroize` | 1.16.0 / 1.9.2 | 证书类型/清零 | MIT OR Apache-2.0 / Apache-2.0 OR MIT |
| `openssl-probe` | 0.2.2 | Linux 根证书路径探测 | MIT OR Apache-2.0 |
| `schannel` / `security-framework*` / `core-foundation*` | 锁定版本 | Windows/macOS 平台根证书 | MIT / MIT OR Apache-2.0 |
| `ring` 传递（`cfg-if`/`getrandom`/`libc`/`once_cell`/`wasi`/`windows-*`） | 锁定版本 | 平台/随机数/工具链 | MIT OR Apache-2.0（或 Apache-2.0 WITH LLVM-exception） |

- **`deny.toml` 不改动**：T-L03 白名单（MIT、Apache-2.0、BSD-2-Clause、BSD-3-Clause、ISC、Zlib、Unicode-3.0）已覆盖上表全部许可证；许可证清单与拒绝族仍待用户最终确认。
- **日志/错误脱敏**：`EmbeddingClient`/请求的 `Debug` 不输出 URL、头与正文；错误消息 URL 经 T-I16 `safe_base_url` 去除 userinfo/query/fragment；非 2xx 仅保留 Provider 名与状态码，任何上游响应体不进入错误、日志或 detail；不写盘任何凭据。
- **`unsafe`**：0（`scripts/check-unsafe.sh` 7/7 crate 根 `forbid(unsafe_code)`、token 0）。
- **有界性**：别名缓存默认 20000（可配）、进程内语义缓存 `max(1, cacheEntries)`、`maxAliases`、`topK`、`batchSize`、`cacheMaxEntries`、`maxRetries`、`timeoutMs`；HTTP 响应头严格 ≤64 KiB（剩余预算限长读取，无越界窗口）、正文 ≤64 MiB、连接/读写超时。

---

## 6. 测试与验证证据

### 6.1 新增测试（默认构建 85 个 + feature 8 个 = 93 个）

| 测试文件 | 用例数 | 覆盖映射 |
|---|---:|---|
| `crates/core/dao-memory/tests/vector_index.rs` | 13 | spec 64 `vector-index.spec.ts` 全部场景 + T-B02 `vector-index/*` 与 `corrupted/vector-index/*` 5 类；scope 键、余弦畸形输入、v1 升级、向量空间重建、畸形头/条目、clear |
| `crates/core/dao-memory/tests/alias_vector_index.rs` | 15 | spec 29 `alias-vector-index.spec.ts` 全部场景 + T-B02 `alias-vector/*` 与 `corrupted/alias-vector/*` 5 类；默认容量 20000、淘汰/覆盖、写失败保留常驻、T-I14 `AliasVectorCache` 调用点 |
| `crates/core/dao-memory/tests/embedding.rs` | 36 | spec 37 `embedding.spec.ts`：4 Provider 配置/环境回退/凭据引用与内联拒绝/脱敏、4 Provider 适配器、批处理去重保序、缓存 TTL/LRU/清零、重试/超时/取消、畸形响应、归一化、`probe`/`listModels`、`truncate`、稳定错误码；禁用三入口零 transport 调用；401 正文哨兵字符串零命中（T-V23 F-01/F-02） |
| `crates/core/dao-memory/tests/wake_semantic.rs` | 21 | spec 70 `wake-semantic.spec.ts` 全部场景（下限/单别名下限/RRF/门控/超时/缓存回退/隐藏别名/裸句柄/topK/遥测/服务融合/持久缓存）+ spec 69 `wake-semantic-multilingual.spec.ts` 录制夹具排序/宽度/阈值；`wake_semantic=false`/`enabled=false` 强制门控且 embedder 调用数 0、与 T-I14 关键词通道逐项一致（T-V23 F-03） |
| `crates/core/dao-memory/tests/embedding_http.rs` | 8（feature） | `embedding` feature 本地回环 HTTP：POST 头/体、分块响应、HTTP 错误无正文、禁用态三入口本地监听连接数=0、响应头严格 64 KiB 上限、超时、URL/头校验、错误消息去除 userinfo；不访问外部网络 |
| `crates/core/dao-memory/tests/fixtures/wake-semantic-multilingual.json` | — | 历史非官方 TS 包快照录制夹具（Qwen3-Embedding-4B / 1536 维 / 10+ 条）只用于离线断言 |

### 6.2 全工作区真实输出（2026-12-20，Linux x86_64，新链 T-I15 基线 277）

```text
$ cargo check --workspace --all-targets --locked            # exit 0（默认）
$ cargo check --workspace --all-targets --all-features      # exit 0（含 embedding）
$ cargo test --workspace --locked                           # exit 0：362 passed / 0 failed / 1 ignored（277 + 新增 85）
$ cargo test --workspace --all-features --locked            # exit 0：370 passed / 0 failed / 1 ignored（277 + 新增 93）
$ cargo test -p dao-memory --locked                         # 169 passed（T-I15 基线 84 + 新增 85）
$ cargo test -p dao-memory --all-features --locked          # 177 passed（169 + embedding_http 8）
```

分组：`dao-config` 60、`dao-core` 104 passed + 1 ignored（T-I11 既有子进程辅助）、`dao-memory` 169（`--all-features` 177）、`dao-substrate` 26、`dao-ipc-protocol` 1、`dao-plugin-sidecar` 1、`dao-standalone` 1；默认合计 362，`--all-features` 370（默认构建下 `embedding_http` 0 个用例，feature 下 8 个）。（以上均为 2026-12-20 T-I23 阶段历史值，未锚定历史值；**当前测试数以 CI run 原始输出为唯一事实源**。）

门禁（证据见 `evidence/`）： 【外部历史】

```text
$ python3 scripts/check-deps.py
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier2_external_total=60 (limit=60 conservative reference) PASS
tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
forbidden_dependencies=none (tokio/sqlx/napi/napi-derive) PASS
dependency_rust_version_compat=OK (all 60 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS

$ python3 scripts/check-deps.py --all-features
tier1_direct_runtime_dependencies=5 (limit=14) PASS
tier1_external_total=29 (limit=60) PASS
tier2_external_total=60 (limit=60) PASS
tier3_external_total=29 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
RESULT=PASS

$ bash scripts/check-unsafe.sh
crates_checked=7
forbid_unsafe_code=OK (7/7 crate roots)
unsafe_token_occurrences=0
RESULT=PASS

$ python3 scripts/check-spdx-headers.py   # spdx_header_files=OK (131/131) RESULT=PASS
$ python3 scripts/check-license-policy.py # all_package_licenses_allowed=OK RESULT=PASS
$ cargo deny check            # advisories ok, bans ok, licenses ok, sources ok（exit 0）
$ cargo audit                # exit 0，扫描 67 crate dependencies（7 工作区 + 60 外部），无审计失败
```

环境说明：本沙箱无系统 `gcc`，使用预装 `python-zig 0.16` 包装为 `CC/AR`（仅环境适配，不写入仓库）；Rust 1.100.1；Linux x86_64。

### 6.3 夹具说明

- T-B02 合成夹具（`vector-index/*`、`alias-vector/*`、`corrupted/*`）由测试只读引用；改动性测试复制到临时目录后执行，不改共享夹具。
- 多语录制夹具 `wake-semantic-multilingual.json` 来自历史非官方 TS 包快照（原始路径 `packages/experimental/dao-memory/tests/fixtures/`），作为离线静态输入复制进测试夹具目录；不包含 TS 实现源码。

---

## 7. 手工步骤

### 7.1 应用补丁（主仓库根只读，按基线链顺序）

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-t23 && mkdir -p <历史工作区>/dsh-dao-rust-t23
cd <历史工作区>/dsh-dao-rust-t23
for p in \
  T-I10/T-I10-workspace-skeleton.patch \
  T-I11/T-I11-sqlite-ledger.patch \
  T-I22/T-I22-ledger-lifecycle.patch \
  T-I12/T-I12-cold-index.patch \
  T-I16/T-I16-config-extensions.patch \
  T-L03/T-L03-ci-gate.patch \
  T-I14/T-I14-memory-core.patch \
  T-I15/T-I15-substrate-p2-forgetting.patch; do
  git apply --check "$DELIVERY/$p" && git apply "$DELIVERY/$p" || exit 1
done
# 本卡补丁（在 T-I15 之后 rebase）
git apply --check "$DELIVERY/T-I23/T-I23-vectors-embedding.patch" && git apply "$DELIVERY/T-I23/T-I23-vectors-embedding.patch" || exit 1
```

反向校验（应用后干净目录）：

```bash
git apply --check -R "$DELIVERY/T-I23/T-I23-vectors-embedding.patch"
```

### 7.2 验证命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo test -p dao-memory --features embedding --locked
python3 scripts/check-deps.py
python3 scripts/check-deps.py --all-features
bash scripts/check-unsafe.sh
cargo deny check
cargo audit
```

期望（2026-12-20 T-I23 阶段历史值，未锚定历史值；当前测试数以 CI run 原始输出为唯一事实源）：check/test 退出 0（新链默认 362 passed / 0 failed / 1 ignored，`--all-features` 370 passed / 0 failed / 1 ignored；`dao-memory` 169/177 passed）；deps 默认 `direct=3/tier1=16/tier2=60/tier3=16`，全 feature `direct=5/tier1=29/tier3=29`，均 `RESULT=PASS`；unsafe `7/7`、token 0；`check-spdx-headers.py` 与 `check-license-policy.py` 均 `RESULT=PASS`；deny 四类 ok；audit exit 0。

### 7.3 回滚

```bash
git apply -R "$DELIVERY/T-I23/T-I23-vectors-embedding.patch"
```

不修改主仓库根与既有交付物；构建产物不进入补丁。

---

## 8. 风险与未决

1. **Windows 未实测（历史快照）**：路径/文件写入、TLS 平台相关依赖（`windows-sys` 等）仅锁定与编译目标过滤验证，未在 Windows x64 实测（归 T-V30 条件执行）。当前 Windows x64 已由 CI run `51211404603`（2026-12-23 main `81f3033`，两 runner 与 Dependency budget 均 success）与 `napi-integration.md` §5（2026-12-22）记录覆盖（未独立安全审计），见 `workspace-skeleton.md` §7。
2. **真实外部端点/HTTPS 未实测**：测试全部离线；`embedding` feature 的 HTTP 路径仅用本地回环服务器验证；TLS 配置构造/编译通过，独立验证以 `SSL_CERT_FILE` 自建 CA 本地 HTTPS 实测 200，但未对真实外部 HTTPS Provider 发起请求；真实 Provider 模型名/响应边界、代理/重定向未覆盖。
3. **多语夹具为静态录制**：`wake-semantic-multilingual.json` 来自历史非官方 TS 包快照录制结果；未在真实 Qwen3-Embedding-4B 端点复跑，也未测模型漂移。
4. **配置解析复用 T-I16**：配置阶段错误码与内联密钥策略见 §3（与 TS 存在已列差异）；若后续 T-I16 配置契约变更，本卡客户端需随之回归。
5. **许可证白名单待确认**：本卡不修改 `deny.toml`；新增 TLS 依赖许可证全部落在 T-L03 的 7 项宽松白名单内（MIT/Apache-2.0/BSD-2-Clause/BSD-3-Clause/ISC/Zlib/Unicode-3.0），但该白名单与 `Cargo.lock` 外部包上限（历史值 60/60；当前外部 77 / 上限 80，见 `workspace-skeleton.md`）仍需用户最终确认；本次修复未新增任何外部 crate，后续任务若再引入依赖需先腾出预算。T-V23 F-06 指出的 `check-license-policy.py` 默认图覆盖范围（37 包）属 T-L03 脚本范围，本卡未改动该脚本；独立清单核对当时 60 个外部包许可证均合规（历史值；当前 77 个外部包以 `Cargo.lock` 与 CI 输出为准）。
6. **T-I15 rebase 与 T-I14 修订**：本卡补丁仅在新链 `T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4(8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562)→T-I14 修订件(650d533f)→T-I15(aa9692e6)→T-I23` 上验证与复现（v3 已作废）；旧链 `T-I14 85833e…` 已不存在，旧链验证声明已删除。本卡不修改 `wake_event.rs` / T-I14 关键词通道，`wake_semantic.rs` 直接调用 `dao_core::cold::is_han`。
7. **同步实现边界**：取消/超时后后台工作线程按内部超时自然退出；不会阻塞调用方，但极端缓慢的 DNS/连接会占用一个线程直到超时。无 tokio、无并发池。
8. **未做数值性能门槛**：按卡片要求不做吞吐/延迟基准；仅保留有界断言（条目/别名/缓存/批次/重试/超时/字节上限）。
9. **未覆盖 T-I24 范围**：12 工具注册与处理器未在本卡实现；P2/对象向量/注意力/梦/遗忘由 T-I15 基线承接，本卡只保留语义排序候选，不改正文/提示/权限/指标。
10. **可选 request-id 未输出**：非 2xx 错误消息仅含 Provider 名与 HTTP 状态码；传输响应面未暴露响应头，故未附加 request-id（仍满足“任何上游响应体不进入错误/日志/detail”）。

---

## 9. T-V23 FAIL 修复记录（rebase 后）

| 编号 | 修复内容 | 新增/更新测试 |
|---|---|---|
| F-01 | `probe()` 禁用态返回 `EMBEDDING_DISABLED`；`list_models()` 禁用态返回本地空结果；三入口都在凭据解析与创建传输线程之前短路 | `embedding::disabled_embedding_refuses_at_call_time_without_network_or_key`；`embedding_http::disabled_client_makes_zero_connections_from_all_three_entrypoints`（本地监听端口 accept 为 `WouldBlock`，连接数 0） |
| F-02 | 非 2xx 错误消息改为仅 Provider 名 + HTTP 状态码，删除响应正文 snippet；响应体仅在成功路径解析 | `embedding::provider_errors_keep_status_and_provider_without_response_body`；`embedding_http::default_transport_reports_http_failure_without_upstream_body`（401 正文含 `probe-secret-value`，embed/probe 错误、Display、Debug、Client Debug 零命中） |
| F-03 | `MemoryService::with_semantic` 仅在 `wake_semantic && enabled` 时安装通道；`awaken` 再次按同一配置门控，`set_semantic_channel` 也不能绕过；关闭时结果与 T-I14 纯关键词通道逐项一致 | `wake_semantic::wake_semantic_flag_gates_embedder_and_keeps_lexical_channel_intact`（默认/绕过/禁用/启用四路径，embedder 调用数与遥测断言） |
| F-05 | 文档更正：无应用级 CA 配置键，但 `rustls-native-certs` 读取平台/环境根证书，`SSL_CERT_FILE`/`SSL_CERT_DIR` 生效 | 文档 §4/§8 更新 |
| F-07 | 响应头读取按剩余预算限长（≤64 KiB），不再出现 64 KiB + 4 KiB 越界窗口 | `embedding_http::rejects_oversized_response_headers_at_the_exact_limit` |
| F-08 | 文档哈希/计数按最终件更新；链与计数不再自相矛盾 | 本文件与 `FILES.tsv`/`SHA256SUMS.txt` |
| F-04 | 删除旧链 `85833e…` 验证声明，只保留当前可复现新链（T-I15 基线） | §7 手工步骤与 §6 证据 |
| Rebase | 按 `T-I15 → T-I23` 重放：`Cargo.lock` 手工合并（保留 `dao-substrate` 成员与 T-I23 依赖新增，外部包仍 60）；`dao-memory/Cargo.toml` 合并 T-I15 description/`dao-substrate` 与本卡 features/可选依赖；`lib.rs` 合并 T-I15 模块导出与本卡模块导出；`service.rs` 无冲突 | `evidence/rebase-conflict.log`、`evidence/clean-apply.log` 【外部历史】 |
