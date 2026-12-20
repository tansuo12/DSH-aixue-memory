# T-V23 独立验证报告 — T-I23 向量索引/别名向量/embedding/语义唤醒

| 项 | 值 |
|---|---|
| 任务卡 | T-V23 独立验证向量与别名向量（责任角色：dsh-test-engineer；独立于实现者） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `deliveries/T-I23/`：13 文件 / 507956B；补丁 `T-I23-vectors-embedding.patch` 385963B / `29a55f72039e42fd8ce65c1454be952751dc93b2df675bc837b5ef11df670f28`；文档 `vectors-embedding.md` 26077B / `b04454bf6ce876ca4d9e2cb9122eea950ab58152015d5191e4a0a7ff5bf1c5c2`；`FILES.tsv` `54520b9f…`；`SHA256SUMS.txt` `046d3257…` 【外部历史】 |
| 当前链（新链） | T-I10 → T-I11 → T-I22 → T-I12(`f67907e8…`) → T-I16(`e03ba31f…`) → T-L03 v3(`019cea4b…`) → T-I14 修订件(`650d533f…`, 483433B) → T-I23 |
| 旧链（派单链） | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-I14 旧件(`85833e00…`, 480406B) → T-I23；**旧件不在共享盘/本工作区，无法精确复现** |
| 环境 | Linux x86_64（Debian 系），rustc/cargo 1.100.1，cargo-deny 0.22.3，cargo-audit 0.23.0，Python 3.13，python-zig 0.16.0；无系统 gcc，使用临时 zig cc 包装（不进入仓库） |
| 唯一主交付物 | 本文件 `docs/deliveries/T-V23/T-V23-vectors-verify.md` + `deliveries/T-V23/evidence/` 【外部历史】 |

---

## 1. 结论

**不通过（FAIL）。**

T-I23 的主体实现质量较好：向量索引 v2、别名向量 v1、4 Provider 请求/解析、批处理/重试/缓存/归一化、语义排序/RRF/跨语阈值/回退均通过独立探针；新链补丁正反向干净应用；默认/all-features 全工作区测试均通过；依赖预算、unsafe、SPDX、deny、audit 门禁均 exit 0；未发现新增稳定错误码、TS 源码复制或密钥落盘。

但以下问题直接触及本卡验收条件或安全口径，故判 **FAIL**：

| 编号 | 级别 | 结论 | 证据 |
|---|---|---|---|
| F-01 | **高** | `embedding` feature 开启且 `enabled=false` 时，直接调用 `probe()` / `list_models()` 仍会发起网络连接；仅 `embed()` 检查 `enabled`。本地回环计数 `embed=0 probe=1 list_models=1`。与卡片“未启用不产生网络 I/O”和 T-C01 §5.1 客户端口径冲突 | `embedding.rs:579-586`（embed 检查）、`:653`（probe 无检查）、`:669`（list_models 无检查）；`evidence/probe-http.log` 【外部历史】 |
| F-02 | **中** | HTTP 非 2xx 时，上游响应正文前 200 字符原样进入 `EmbeddingError.message`；若上游回显 `Authorization`/API key，凭据会进入错误 detail。实测本地 401 回显时 `error.message` 含 `probe-secret-value`。`Debug`/配置/URL 脱敏均通过，但错误 detail 未对已知凭据二次脱敏 | `embedding.rs:866-878`；`evidence/probe-http.log` 【外部历史】 |
| F-03 | **中** | `wake_semantic` 配置布尔值未被 T-I23 强制消费：`MemoryCoreConfig::default().wake_semantic=false` 时，`MemoryService::with_semantic` + `awaken` 仍调用 embedder（实测 calls=1）。`recall_step` 在 `config.enabled=false` 时短路且 0 调用，但直接 `awaken` 不受 `wake_semantic`/`enabled` 闸门约束。T-I23 也没有 `MEMORY_DISABLED` 发射路径；该码仅存在于 T-I14 `registration_deferred_to_t24` | `service.rs:153,233-271,295-297`；`wake_semantic.rs:412-424`；`evidence/probe-default.log` 【外部历史】 |
| F-04 | **中（验证阻塞）** | 旧链精确件 `T-I14 85833e00…`（480406B）不在共享盘/工作区；仅存在 `650d533f…`（483433B）。因此旧链“干净应用/298 通过”声明无法由独立命令精确复现。可用 650d 在无 T-L03 链上仅因 `README.md:1` 冲突失败；`--exclude=README.md` 后 T-I23 正反向可干净应用（仅旧链近似证据） | `evidence/chain-old.log`；T-L03 report 第 10 行仅文字提及旧哈希 【外部历史】 |
| F-05 | **低（文档漂移）** | 文档称“不支持自定义 CA”，实际无应用级 CA 配置，但 `rustls-native-certs` 会读取平台/环境根证书：设置 `SSL_CERT_FILE=<自建 CA>` 后，自签叶子证书 HTTPS 请求实测成功（200），不设置时 `UnknownIssuer` | 文档 `vectors-embedding.md:102`；`evidence/probe-custom-ca-*.log` 【外部历史】 |
| F-06 | **低（门禁覆盖）** | `check-license-policy.py` 仅扫默认图 37 包（6 工作区+31 外部），`cargo deny check licenses` 仅 gathered 27 crates；新增可选 TLS 链 2历史非官方 TS 包快照未被这两个许可证门禁实际覆盖。独立用 `cargo metadata --all-features` 核对 60 个外部包许可证全部落在 T-L03 白名单，故合规事实成立，但门禁脚本覆盖不完整 | `evidence/gates.log`；`metadata-all-features-full.json` 核对输出 【外部历史】 |
| F-07 | **低（边界口径）** | 响应头名义上限 `MAX_HEADER_BYTES=64KiB`，但检查在读取 4096B 块之前，若终止符落在下一块内，可接受约 64KiB+4KiB 的头部；与“头部 ≤64 KiB”文档口径有轻微偏差 | `embedding_http.rs:23,348-360` |
| F-08 | **低（文档/证据漂移）** | `vectors-embedding.md:7,221` 仍把 `85833e` 写成 T-I14 当前件；实际共享盘为 `650d533f…`。标题计数 `298/304`、`131/137` 对应旧链；新链实测 `299/305`、`132/138`（文档 §7.2 已注明含修订件额外 +1，但标题未更新） | 文档 `:7,:12,:158,:221,:253`；`evidence/tests-summary.log` 【外部历史】 |

> 说明：F-01/F-03 若按“上层永不暴露 disabled 客户端 / 仅在 `wakeSemantic=true` 时安装语义通道”的装配假设，可视为潜在缺陷而非当前服务路径缺陷；但本卡验收条件写的是“未启用不产生网络 I/O”，且 Rust 侧未提供强制该假设的入口，因此按严格口径判 FAIL。

---

## 2. 范围与任务

- 验证范围：T-I23 交付物的取件完整性、两条基线链干净应用、依赖预算、测试计数与新增测试质量、TLS/HTTP 安全面、4 Provider 语义、向量索引 v2、别名向量 v1、语义唤醒、错误码与门禁。
- 只读验证：未修改共享盘交付物；在 `<历史工作区>/verify/new`、`<历史工作区>/verify/base` 等验证副本操作；临时探针测试运行后已删除，仅保留日志。
- 非范围：不修复任何问题；不做性能基准；不连接真实外部 Provider；不覆盖 Windows。

---

## 3. 交付物

- 本报告：`docs/deliveries/T-V23/T-V23-vectors-verify.md`
- 证据目录：`deliveries/T-V23/evidence/` 【外部历史】
  - `delivery-integrity.log`、`chain-new.log`、`chain-old.log`
  - `deps-independent.log`、`check-deps-default.log`、`check-deps-all-features.log`、`tree-default.log`、`tree-all-features.log`
  - `tests-summary.log`、`test-default-final.log`、`test-all-features-final.log`、`dao-memory-*.log`
  - `probe-default.log`、`probe-http.log`、`probe-tls.log`、`probe-custom-ca-noenv.log`、`probe-custom-ca-env.log`
  - `gates.log`、`env.txt`

---

## 4. 验证证据（逐项）

### 4.1 取件哈希/清单、共享盘与工作区 cmp — **通过**

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
共享盘 vs <历史工作区>/verify/delivery/T-I23：diff -rq exit 0（无差异）
cd deliveries/T-I23 && sha256sum -c SHA256SUMS.txt：12/12 OK，exit 0
FILES.tsv：11 数据行，bad=0；declared=11 actual=11 extra=[] missing=[]
总文件 13，总字节 507956
补丁 29a55f72039e42fd8ce65c1454be952751dc93b2df675bc837b5ef11df670f28（385963B）
文档 b04454bf6ce876ca4d9e2cb9122eea950ab58152015d5191e4a0a7ff5bf1c5c2（26077B）
FILES.tsv 54520b9fd1279cd4760bd8f3117a467a82b43a08761f606403c24575f0889aa3
SHA256SUMS.txt 046d3257ffbc0680acae4ec6133ab5a0a08c106f8c79d372da0abed02ae01ccc
```

证据：`evidence/delivery-integrity.log`。实现方声明的 9 份 evidence 实际齐全（`cargo-audit/check/deny/test`、`clean-apply`、`deps`、`env-versions`、`t-l03-gates`、`unsafe`）。 【外部历史】

### 4.2 两条链干净应用与改动面 — **新链通过；旧链精确验证阻塞**

**新链**（`evidence/chain-new.log`）： 【外部历史】

```text
T-I10  CHECK=0 APPLY=0
T-I11  CHECK=0 APPLY=0
T-I22  CHECK=0 APPLY=0
T-I12  CHECK=0 APPLY=0
T-I16  CHECK=0 APPLY=0
T-L03  CHECK=0 APPLY=0
T-I14  CHECK=0 APPLY=0   （650d533f…）
T-I23  CHECK=0 APPLY=0
T-I23 reverse --check -R：0
应用后文件 136
```

**改动面**：`git apply --numstat` 16 文件，全部落在声明范围：
- `Cargo.lock`、`crates/core/dao-memory/Cargo.toml`
- `src/lib.rs`、`src/service.rs`
- 新增 `src/{vector_index,alias_vector_index,embedding,embedding_http,wake_semantic}.rs`
- 新增 `tests/{vector_index,alias_vector_index,embedding,wake_semantic,embedding_http}.rs` 与 `tests/fixtures/wake-semantic-multilingual.json`
- `docs/rust-rewrite/vectors-embedding.md`

`deny.toml` 与基线逐字节相同（`a705af85…`）；未改 `dao-config`、`dao-core`、其他 crate 或既有测试文件。基线/新链树 diff 与声明清单一致（fixture 目录展开后 16 文件）。

**旧链**（`evidence/chain-old.log`）： 【外部历史】
- 共享盘/工作区仅存在 `T-I14-memory-core.patch` `650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f`（483433B）；`85833e00…`（480406B）不存在。
- 将 650d 直接用于无 T-L03 链：`git apply --check` exit 1，唯一冲突 `README.md:1`；`--exclude=README.md` 后 check/apply exit 0。
- 在该 old-like 基线上应用 T-I23：check/apply/reverse 均 exit 0；**但这不是精确的 85833e 旧链，不能据此宣称旧链已验证**。

### 4.3 依赖预算 — **通过但 tier2 零余量**

独立统计（不采信脚本输出，交叉核对 `Cargo.lock`、`cargo tree`、`cargo metadata`）：

| 口径 | 默认 | `--all-features` | 上限 | 余量 |
|---|---:|---:|---:|---:|
| 工作区直接外部运行时依赖（tree depth=1） | 3 | 5 | 10/14 | 7 / 9 |
| 实际构建外部包（tier1/tier3，Linux） | 16 | 29 | 60 | 44 / 31 |
| `Cargo.lock` 外部包（tier2，全部目标/构建依赖） | 60 | 60 | 60 | **0（触顶）** |
| 工作区成员 | 6 | 6 | — | — |

- 基线（T-I14 650d 链）lock 37 包 = 6 工作区 + 31 外部；T-I23 后 66 包 = 6 + **60 外部**；新增 29、删除 0、既有包版本未变。
- 新增 2历史非官方 TS 包快照：`rustls 0.23.49`、`rustls-native-certs 0.8.4`、`ring 0.17.14`、`rustls-pki-types 1.16.0`、`rustls-webpki 0.103.17`、`untrusted 0.9.0`、`subtle 2.6.1`、`zeroize 1.9.2`、`cfg-if`、`getrandom`、`libc`、`once_cell`、`openssl-probe`、`wasi`、`schannel`、`core-foundation(-sys)`、`security-framework(-sys)`、`windows-sys`/`windows-targets`/9 个 `windows_*`。
- 默认构建确认：`cargo tree --workspace --locked --edges normal --target x86_64-unknown-linux-gnu` 无 `rustls`（`rustls_present=False`）；`cargo metadata` 默认 resolve 无 rustls；默认测试 `embedding_http` 0 个用例。`--all-features` 才出现 rustls 树。
- 直接依赖：默认 `rusqlite`/`serde_json`/`unicode-normalization`；all-features 增加 `rustls`/`rustls-native-certs`，`dao-memory` 默认运行时外部直接依赖仍为 1（`serde_json`）。
- **结论**：tier2=60/60，**零余量**。`T-I24` / `T-I25` / `T-I17` 及后续任何卡都**不能再新增外部 crate**（哪怕 optional；optional 也会进 `Cargo.lock` 把 tier2 推至 61，`check-deps.py` 会失败），除非先移除等量依赖或由用户裁定提高上限。若只看 tier1 实际构建（29/60）尚有 31 余量，但当前保守 lock 门禁是硬顶。

证据：`evidence/deps-independent.log`、`tree-default.log`、`tree-all-features.log`、`check-deps-*.log`。 【外部历史】

### 4.4 测试自数与新增测试抽查 — **通过**

```text
cargo test --workspace --locked                 exit 0：299 passed / 0 failed / 1 ignored
cargo test --workspace --all-features --locked  exit 0：305 passed / 0 failed / 1 ignored
cargo test -p dao-memory --locked -- --list     ：132 个测试（基线 48 + 新增 84）
cargo test -p dao-memory --all-features --list  ：138 个测试（132 + embedding_http 6）
基线 dao-memory 48，新链 132；新增测试名 84，删除测试名 0
```

- 新增 5 个测试文件：`vector_index` 13、`alias_vector_index` 15、`embedding` 36、`wake_semantic` 20、`embedding_http` 6（feature）= 90；默认 84。
- **增量 84 真实**：基线 48 → 新链 132；`comm` 对比新增 84、删除 0；T-I23 补丁未修改任何既有测试文件（仅修改 `service.rs`/`lib.rs`/Cargo 配置）。
- 绝对数比文档标题的 298/304、131/137 各多 1：新链含 T-I14 修订件 `650d533f…` 额外 1 个测试（文档 §7.2 已注明“含 T-L03 与 T-I14 修订件链额外 +1”）；旧链 298/304 无法精确复现（F-04）。
- 5 个新增测试抽查（断言强度）：
  1. `vector_index::treats_one_file_as_one_vector_space_and_rebuilds_for_another_model_or_length`：强；断言跨 model/dim size=0、写新空间后旧空间 size=0、搜索命中唯一。
  2. `alias_vector_index::drops_the_oldest_name_once_capacity_is_reached`：强；断言容量、淘汰键、覆盖移到最新、再次淘汰。
  3. `embedding::rejects_invalid_json_shapes_numbers_and_dimensions_without_retry`：强；5 类畸形响应 + 维度不符，逐项断言错误码且 transport 调用数=1（不重试）。
  4. `embedding_http::default_transport_validates_urls_and_headers_without_leaking`：中；断言非法 scheme、CRLF 头注入与消息不含 `Bearer`；未覆盖 3xx/TLS/disabled，由本次独立探针补齐。
  5. `wake_semantic::channel_falls_back_when_embedder_fails_or_times_out`：强；失败与 5ms 超时两条路径均断言返回空，超时若未生效会命中候选而失败。

证据：`evidence/tests-summary.log`、`test-*-final.log`、`dao-memory-*.log`。 【外部历史】

### 4.5 TLS/HTTP 安全面 — **大部分通过；发现 F-02/F-05/F-07**

代码审阅 + 本地独立探针（`evidence/probe-http.log`、`probe-tls.log`、`probe-custom-ca-*.log`）： 【外部历史】

| 检查 | 实际行为 | 结论 |
|---|---|---|
| 证书校验 | 使用 rustls 默认 `ClientConfig` + `with_root_certificates` + `ServerName`，无 `danger_accept_invalid_certs`/自定义 no-op verifier；自签证书被拒（`CaUsedAsEndEntity`/`UnknownIssuer`） | 通过 |
| HTTPS 降级 | `parse_url` 明确 `https=>tls=true`；本地明文监听收到首字节 `0x16`（TLS ClientHello），无 `POST` 明文；TLS 失败直接返回 Network 错误，无回落 | 通过 |
| 3xx 跟随 | 本地 302 + `Location`：`embed_one` 返回 `EMBEDDING_REQUEST_FAILED` status 302；目标监听未收到连接 | 通过（不跟随） |
| 超时 | 本地挂起服务，40ms 超时实测 40ms 返回 `EMBEDDING_TIMEOUT`；传输层连接/读写超时 + 外层等待 | 通过（后台线程可能继续至内部超时，文档已说明） |
| 代理 | 代码不读取 `HTTP(S)_PROXY`；无代理实现 | 与文档一致（未实测真实代理） |
| 自定义 CA | 无应用级 CA 配置；但设置 `SSL_CERT_FILE=<自建 CA>` 后自建 CA 签发叶子证书握手成功（200），未设置时失败 | **与文档“不支持自定义 CA”不一致（F-05）** |
| HTTP/2 | 仅 HTTP/1.1 请求行，不设 ALPN；无 h2 实现 | 与文档一致 |
| 头部/正文上限 | 头部名义 64KiB、正文 64MiB；头部检查在块读取前，可超读至约 64KiB+4KiB（F-07） | 轻微偏差 |
| 凭据脱敏 | `EmbeddingClient`/`EmbeddingHttpRequest` Debug 脱敏；URL 去 userinfo/query/fragment；错误消息 URL 安全；**但 200 字符响应正文 snippet 原样进入错误消息，可回显凭据（F-02）** | **部分不通过** |

### 4.6 Provider 语义 — **通过（附 disabled 方法缺陷 F-01）**

独立探针覆盖 4 Provider（`evidence/probe-default.log`）： 【外部历史】

- `openai`：`POST {base}/embeddings`，`Authorization: Bearer`，body `model/input/dimensions[/truncate]`；`data[].embedding` 按 `index` 排序解析。
- `azure-openai`：`POST {base}/openai/deployments/{enc}/embeddings?api-version={enc}`，`api-key` 头，body `input/dimensions`；解析同 OpenAI。
- `ollama`：`POST {base}/api/embed`，无凭据头，body `model/input`；解析 `embeddings`。
- `cohere`：`POST {base}/embed`，`Authorization: Bearer`，body `model/texts/input_type/embedding_types`；解析 `embeddings.float`。
- 归一化：L2 归一化 `[3,4] -> [0.6,0.8]`；零向量不变。
- 畸形/非有限：非 JSON、空向量、`1e999`、错误结构均 `EMBEDDING_RESPONSE_INVALID`；维度不符 `EMBEDDING_DIMENSION_MISMATCH`；4xx 不重试，408/429/5xx/网络/超时可重试。
- 批处理去重保序、缓存 TTL/LRU、`truncate`、`probe` 不强制维度、`list_models` 仅 openai/cohere 均通过。
- 凭据：`enabled=true` 非 ollama 且无引用 → `EMBEDDING_CREDENTIAL_MISSING`；`apiKey: env:ABSENT` / `credential:absent` → 同码；`apiKeyEnv` 显式设置但环境变量暂缺时配置解析成功（T-I16 延迟解析契约），运行时无解析器则 `EMBEDDING_CONFIG_INVALID`，不发起网络。
- `embed` 禁用时立即 `EMBEDDING_DISABLED` 且 0 网络；**`probe`/`list_models` 未检查 `enabled`（F-01）**。

### 4.7 向量索引 v2 与别名向量 v1 — **通过**

独立探针（`evidence/probe-default.log`）与测试清单共同确认： 【外部历史】

- 向量索引 v2：`version=2`、`model`、`dimensions`、`entries`；`scopeKey=JSON.stringify([tenantId,workspaceId,ownerId])` 分区；`put` 拒绝空/非有限/维度不符；`search` 同 scope 同长度余弦、降序稳定；`remove_memory` 只删同 scope/memory；`clear` 持久化空 v2。
- 向量空间隔离：文件头 model/dim 不匹配时整份不读、不重写；下次写入替换为新空间；v1 旧文件只保留当前 model 且（声明维度时）长度匹配的条目，下次写入升级 v2。
- 损坏/截断/未知版本：按空读取且不重写；畸形条目跳过。
- 别名向量 v1：默认容量 20000（最小 1）；`put` 同键先删后插移到最新；超容量从最旧淘汰；`remove` 返回是否命中并持久化；写失败保留常驻；损坏/版本不符/外部空间按空。
- T-I14 `AliasVectorCache` 调用点：`cache_alias_vector` 归一化 `ＣＯＬＯＲ` 后可按 `color` 读取；`remove_alias_vector_on_retire` 可删除。
- 回填/重放：`ScopedAliasVectorCache` 归一化并持久化；`SemanticChannel` 首轮写入 durable，第二轮新通道 0 次 embedding 命中同一结果。

### 4.8 语义唤醒 — **算法通过；关闭路径不完整（F-03）**

- 阈值默认：`gateRank=0.25`、`minSimilarity=0.3`、`crossScript=0.6`、`rrfK=60`、`timeoutMs=1500`、`maxAliases=32`、`cacheEntries=256`。
- 独立探针：门控命中（lexical rank 0.9 ≥ 0.25）0 次 embedding；跨语/同语候选按最佳别名（不累加）；相似度下限/单别名下限；RRF `1/(k+rank)` 融合与同分词法优先；隐藏别名不进入 embedding；`maxAliases` 上限；超时/失败/空结果回退词法；遥测计数；与 T-I14 关键词通道并存时保留 lexical `signals`，仅语义新项 `signals=None`。
- 多语夹具：Qwen3-Embedding-4B / 1536 维 / ≥10 case 静态录制，排序/宽度/阈值断言通过；未连接真实端点。
- 关闭路径：`MemoryService::recall_step` 在 `config.enabled=false` 时返回 `None` 且 embedder 0 调用；未安装 `SemanticChannel` 时保持纯词法。**但 `MemoryService::with_semantic`/`awaken` 不检查 `config.wake_semantic` 或 `config.enabled`（F-03）**。T-I23 未提供语义唤醒关闭时的 `MEMORY_DISABLED` 错误路径；`MEMORY_DISABLED` 仅由 T-I14 `registration_deferred_to_t24` 返回。

### 4.9 错误码 — **通过（新增 0）**

- 新模块实际出现的错误码字符串：`EMBEDDING_{CONFIG_INVALID,RESPONSE_INVALID,DIMENSION_MISMATCH,MODELS_UNAVAILABLE,DISABLED,INPUT_INVALID,ABORTED,TIMEOUT,REQUEST_FAILED,TEST_FAILED,CREDENTIAL_MISSING}`。
- 前 10 个为契约 §6.5 基线；`EMBEDDING_CREDENTIAL_MISSING` 为 T-I16 §6.6.2 #23 已登记。**T-I23 新增稳定码 0，无需新增 §6.6 登记。**
- 未改 `dao-config`/`dao-core` 错误码枚举；`deny.toml` 未改。

### 4.10 门禁 — **命令全部通过；策略门禁覆盖有缺口（F-06）**

| 门禁 | 退出码 | 关键输出 |
|---|---:|---|
| `python3 scripts/check-deps.py` | 0 | direct=3, tier1=16, tier2=60, tier3=16, MATCH, RESULT=PASS |
| `python3 scripts/check-deps.py --all-features` | 0 | direct=5, tier1=29, tier2=60, tier3=29, MATCH, RESULT=PASS |
| `bash scripts/check-unsafe.sh` | 0 | 6/6 crate roots forbid, token 0, RESULT=PASS |
| `python3 scripts/check-spdx-headers.py` | 0 | scanned=104, 104/104, RESULT=PASS |
| `python3 scripts/check-license-policy.py` | 0 | 37 packages all allowed（仅默认图；见 F-06） |
| `cargo deny check` | 0 | advisories/bans/licenses/sources ok（gathered 27 crates；见 F-06） |
| `cargo deny --log-level info check licenses` | 0 | gathered 27 crates, licenses ok |
| `cargo audit --no-fetch` | 0 | 1663 advisories, scanning 66 deps, 无漏洞 |

独立核对：`cargo metadata --all-features` 的 60 个外部包许可证全部可被 T-L03 7 项白名单接受（含 `ring` Apache-2.0 AND ISC、`subtle` BSD-3-Clause、`wasi` Apache-2.0 WITH LLVM-exception OR …）。故许可证事实合规，但 `check-license-policy.py`/`cargo deny` 默认图未覆盖 29 个可选 TLS 包，门禁覆盖不足（F-06）。

**无网络环境运行方式**：本环境使用 `CARGO_NET_OFFLINE=true`，依赖已预热在 `$CARGO_HOME/registry`；`cargo audit --no-fetch` 读取本地 `~/.cargo/advisory-db`；`cargo deny` 使用本地 registry/advisory 缓存；无系统 gcc 时用临时 `python3 -m ziglang cc` 包装并将 `--target=x86_64-unknown-linux-gnu` 转成 `x86_64-linux-gnu`（仅环境适配，不写入仓库）。全新无网环境需先提供 vendored crates 与 advisory-db，否则无法离线复现。

---

## 5. 未覆盖项

1. **Windows x64**：路径/文件写入、`schannel`/`windows-sys` 平台根证书加载、平台编译与运行均未实测。
2. **真实 HTTPS 端点**：仅本地回环 HTTP、本地自签 TLS、自建 CA + `SSL_CERT_FILE`；未连接真实 OpenAI/Azure/Cohere/Ollama HTTPS 服务，未验证真实证书链/代理/超时。
3. **真实 Qwen3-Embedding-4B 端点**：仅使用历史非官方 TS 包快照静态录制夹具（1536 维）；未复跑在线推理、模型漂移、延迟。
4. **旧链精确复现**：`T-I14 85833e00…` 补丁不可得，旧链 298/304 声明未独立复核（F-04）。
5. **真实代理/HTTP2 服务**：代码不读代理、仅 HTTP/1.1；未接真实代理或 h2-only 服务验证。
6. **性能/吞吐**：按卡片不做数值性能门槛。

---

## 6. 下一步（只报告不修）

1. 交回 T-I23 实现方处理 F-01（`probe`/`list_models` 在 `enabled=false` 时拒绝且不联网）、F-02（对已知凭据在错误正文 snippet 中二次脱敏）、F-03（明确 `wake_semantic` 关闭闸门/是否提供 `MEMORY_DISABLED` 语义）、F-05/F-07/F-08 文档与边界修正。
2. 交回 T-L03/门禁维护方处理 F-06（许可证/deny 门禁覆盖 optional feature 图，建议 lockfile/`--all-features` 口径）。
3. 补齐 `T-I14 85833e00…` 旧补丁或在后续验证中撤销旧链声明；否则旧链保持“未验证”。
4. 修复后全量重跑 T-V23（含新链正反向、独立探针、全部门禁）；Windows/真实 HTTPS/真实 Qwen3 由 T-V30 或条件任务承接。

---

[Context: 约 78%｜状态摘要：T-V23 独立验证完成，结论 FAIL；主因 F-01 disabled 客户端 probe/list_models 仍联网、F-02 provider 错误正文回显凭据、F-03 wake_semantic 关闭闸门未强制、F-04 旧链 85833e 补丁缺失；向量/别名/Provider/语义算法、新链应用、测试计数与门禁主体通过。报告与证据已落盘。]

---

# 复审段（T-I23 修复 + T-I15 rebase 限定复审）

| 项 | 值 |
|---|---|
| 复审日期 | 2026-12-20（Asia/Shanghai） |
| 复审对象 | 新 `deliveries/T-I23/`：15 文件 / 539126B；补丁 `a2f0a95310dcc99656f4ced9d946741bc262fee9f3a86a616d14ad13047dcb58` / 400278B；文档 `541d65bf4f30f4eed6de3a495f302a2de144c30ae3891a49f262a7818b2fb4c4` / 30955B；`FILES.tsv` `d6d9d3e6…`；`SHA256SUMS.txt` `3548832d…` 【外部历史】 |
| 复审链 | T-I10 → T-I11 → T-I22 → T-I12(`f67907e8…`) → T-I16(`e03ba31f…`) → T-L03 **当前 v4**(`8ea044d5…`) → T-I14 修订件(`650d533f…`) → T-I15(`aa9692e6…`) → T-I23(`a2f0a953…`) |
| 复审结论 | **PASS（限定复审通过）**；F-01/F-02/F-03/F-07 均已独立复现修复；rebase 链正向/反向/再应用 exit 0；测试/依赖/门禁一致。仅余 2 条低优先文档注记（见 §R6）。 |

## R1. 取件哈希/清单与旧件差异面 — PASS

```text
sha256sum -c SHA256SUMS.txt：exit 0（全部 OK）
FILES.tsv：13 数据行，bad=0；总文件 15，总字节 539126
patch a2f0a953…（400278B）；doc 541d65bf…（30955B）
共享盘 vs <历史工作区>/verify/delivery2/T-I23：diff -rq exit 0
```

与旧件 `29a55f72…` 的差异面（`evidence/reverify-delivery.log`）： 【外部历史】
- **改动**：`embedding.rs`（F-01/F-02）、`embedding_http.rs`（F-07）、`service.rs`（F-03）、`tests/embedding.rs`、`tests/embedding_http.rs`、`tests/wake_semantic.rs`、`docs/rust-rewrite/vectors-embedding.md`；`Cargo.lock`/`Cargo.toml`/`lib.rs` 因 rebase 到 T-I15 同步更新（`dao-substrate`、T-I15 模块/导出）。
- **未改**：`vector_index.rs`、`alias_vector_index.rs`、`wake_semantic.rs`（源码）、`tests/vector_index.rs`、`tests/alias_vector_index.rs`、多语夹具。
- 新增 evidence：`fix-evidence.log`、`rebase-conflict.log`；补丁文件清单仍为 16 文件。

## R2. F-01 禁用态三入口 — PASS

独立探针（`evidence/reverify-probes.log`）： 【外部历史】

```text
REVERIFY_F01 embed_connections=0 probe_connections=0 list_connections=0
probe_code=EMBEDDING_DISABLED probe_is_baseline=true list_empty=true
```

- 本地监听端口分别计数，`embed`/`probe`/`list_models` 均 **0 连接**。
- `probe()` 返回 `EMBEDDING_DISABLED`；`is_baseline()==true`；独立核对契约 §6.5 恰好 10 个码且包含 `EMBEDDING_DISABLED`（非新码）。
- `list_models()` 返回 `Ok(vec![])`，不解析凭据、不建传输。
- 代码：`embedding.rs:655-682` 在 `probe`/`list_models` 入口先判 `!self.config.enabled`。

## R3. F-02 401 正文哨兵零命中 — PASS

独立探针（哨兵 `SENTINEL_T23_SECRET_9f3a`，`evidence/reverify-probes.log`）： 【外部历史】

```text
REVERIFY_F02 sentinel_hits=0
embed_message="openai embedding provider returned HTTP 401"
probe_message="openai embedding provider returned HTTP 401"
```

- 覆盖 `embed`、`probe` 的 `message()`/`Display`/`Debug`、`EmbeddingClient` Debug；日志文件 grep 哨兵 0 命中；源码无 `println!/eprintln!/log::` 调用。
- 错误仅含 Provider 名 + HTTP 状态码，不再包含上游响应体；`embedding.rs:878-891`。

## R4. F-03 语义关闭三路径与绕过 — PASS

独立探针（`evidence/reverify-probes.log`）： 【外部历史】

```text
REVERIFY_F03 calls default=0 set_channel=0 enabled_false=0 enabled_true=1
base_len=0 enabled_len=1 lexical_base=1 lexical_enabled=1 overlap=1
```

- 默认 `wake_semantic=false` + `with_semantic`：embedder 0 调用，结果与 T-I14 纯关键词通道逐项相等。
- `set_semantic_channel` 外部强装通道：`awaken` 仍按 `config.wake_semantic && config.enabled` 门控，0 调用、结果与关键词通道一致。
- `enabled=false`（即使 `wake_semantic=true`）：0 调用，结果与关键词通道一致。
- 开启（`wake_semantic=true && enabled=true`）：1 次调用并产出语义候选；与关键词重叠项保留原 `signals`。
- 代码：`service.rs:153-180` 构造门控 + `:271-280` `awaken` 二次门控；`wake_semantic.rs` 源码未改。

## R5. F-07 响应头严格 64 KiB — PASS

独立探针（`evidence/reverify-probes.log`）： 【外部历史】

```text
REVERIFY_F07 exact_64k=accepted over_64k=rejected
over_message="embedding response headers are too large"
```

- 头部总计恰好 65536B（含终止 `\r\n\r\n`）成功；65537B 被拒，返回 `Network`/`headers are too large`。
- `embedding_http.rs:349-367` 按剩余预算 `remaining.min(chunk.len())` 读取，`raw.len() >= MAX_HEADER_BYTES` 即拒绝，无 +4 KiB 越界窗口。

## R6. Rebase 链、冲突处理与 T-I15 语义 — PASS

`evidence/reverify-chain.log`： 【外部历史】

```text
T-I10…T-I15：每步 CHECK/APPLY exit 0
T-I23(a2f0a953)：CHECK=0 APPLY=0 REVERSE_CHECK=0 REVERSE_APPLY=0 REAPPLY=0
base2 files=153；rebase2 files=165
```

- 旧补丁 `29a55f72…` 在干净 T-I15 基线上冲突面仅 `Cargo.lock:47`、`dao-memory/Cargo.toml:10`、`lib.rs:19`；`service.rs` 无冲突（新增 F-03 门控属于新补丁修改）。
- `base2 → rebase2` 树 diff 恰好 16 项（T-I23 声明文件）；T-I15 的 `config.rs`、`error.rs`、`p2_*`、`forgetting_proposals.rs`、`object_vector.rs`、`dao-substrate` 均未改。
- `Cargo.toml` 保留 T-I15 description/`dao-substrate` 并叠加 T-I23 features；`lib.rs` 在 T-I15 导出之上仅追加 T-I23 模块/导出；`Cargo.lock` 保留 `dao-substrate`，外部包不变。
- 注：复审链使用共享盘当前 T-L03 **v4** `8ea044d5…`；T-I23 文档两处仍写 T-L03 v3 `019cea4b…`（见 §R8 低优先注记）。

## R7. 测试自数与依赖 — PASS

```text
cargo test --workspace --locked                  exit 0：362 passed / 0 failed / 1 ignored
cargo test --workspace --all-features --locked   exit 0：370 passed / 0 failed / 1 ignored
dao-memory：基线 84 → 默认 169（+85）；all-features 177（+93）
新增测试名 85，删除 0；feature-only 新增 8；既有测试文件逐字节未改
```

- 新增 5 个测试文件：`embedding_http` 8（feature）、`wake_semantic` 21、`embedding` 36、`vector_index` 13、`alias_vector_index` 15；合计 93（默认 85）。
- 依赖：`Cargo.lock` 67 包 = 7 工作区（新增 `dao-substrate`）+ **60 外部**；与旧 T-I23 锁文件相比仅新增工作区 `dao-substrate`，外部包新增 0、删除 0；未新增任何外部 crate。
- 门禁（`evidence/reverify-gates.log`）：deps 默认/all、unsafe 7/7、SPDX 131/131、license-policy（当前 T-L03 v4 已覆盖 67 包/60 外部、gathered 42）、deny、audit 67 依赖，全部 exit 0。 【外部历史】

## R8. 旧链声明与文档自洽 — PASS（2 条低优先注记）

- 旧链 `85833e…` 的“验证通过/298/304”声明已删除；§7 手工步骤仅保留 T-I15 新链，§6 计数仅新链。
- 文档哈希 `541d65bf…`、FILES/SHA 清单、362/370、169/177、93/85、SPDX 131/131、unsafe 7/7、audit 67 依赖均与独立实测一致。
- **R-01（低）**：`vectors-embedding.md:7,274` 仍引用 T-L03 v3 `019cea4b…`；共享盘当前为 T-L03 v4 `8ea044d5…`（v3 已被 T-L03 报告标为失效），且 §8.5 仍称 F-06 许可证覆盖属 T-L03 未改，实际 v4 已覆盖 all-features。建议更新为 v4/删除旧注。
- **R-02（低）**：`85833e…` 在文档 `:274` 与 `:292` 仍各出现一次，均为“已不存在/声明已删除”的说明性注记，**无验证通过声明残留**；若要求哈希字面量彻底清零，可再清理这两处。

## R9. 复审证据

- `evidence/reverify-delivery.log`、`reverify-chain.log`、`reverify-probes.log`、`reverify-tests.log`、`reverify-gates.log` 【外部历史】
- `evidence/reverify-test-default.log`、`reverify-test-all-features.log` 【外部历史】

[Context: 约 85%｜状态摘要：T-V23 限定复审完成，结论 PASS；F-01/F-02/F-03/F-07 均独立复现修复，rebase 链正反向/再应用与测试 362/370、dao-memory 169/177、依赖 60 外部无新增均通过；仅余 T-L03 v3/v4 引用与 85833e 历史注记两条低优先文档项。]
