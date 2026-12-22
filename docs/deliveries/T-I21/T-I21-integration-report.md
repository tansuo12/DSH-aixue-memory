# T-I21 — 双形态联调报告

> **历史快照声明（2026-12-21 补充）**：本报告记录 2026-12-20 在 `trae/agent-i21-dual-form` 分支上的
> Linux 双形态联调（sidecar 插件形态 + standalone 独立形态），保留原文，不代表当前 main 的 N-API 主路径。
> 2026-12-21 起 DSH 接入主路径为 N-API 原生插件（`docs/rust-rewrite/napi-integration.md`），
> 旧 MCP/sidecar/standalone 保留为独立形态/外部进程接口；Windows x64 已完成本机测试。
> 该集成分支未合并 main、未改动；构建/测试步骤见 `docs/rust-rewrite/build-and-release.md`。

| 项 | 值 |
|---|---|
| 任务 | T-I21 双形态联调（插件形态 sidecar + adapter；独立形态 standalone serve + dao-ui-host） |
| 责任角色 | DSH-DAO 全栈（dsh-fullstack） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 基线 | `main` `cc336336d8bcb0636edce60260898868243b2b6e`（`cc33633`） |
| 集成分支 | `trae/agent-i21-dual-form`（基于 `cc33633`，未合并 main、未改 main） |
| 合入来源 | `trae/agent-i19-plugin-adapter` `dae36495872af0a29d85dd466d0cde3da6068c54`（merge `121cd4c`）；`trae/agent-i20-ui-host` `883ec023a122525181259c78688fcd80d6ee1caf`（merge `2f2919a`） |
| T-I21G 复核修正 | 在 `fcca3ea` 上仅做文档/交付包卫生面修正（T-I21G-01～04）；代码/测试/契约 `git diff = 0`；新 tip 与 bundle SHA 见 `MANIFEST.md` |
| 唯一主交付物 | 集成分支 + 本报告 + 联调证据包（bundle 与 SHA256 见共享 `T-I21/MANIFEST.md`） |
| 状态声明 | **实现者自检/联调记录，非独立验证结论；真实 DSH 宿主、TS/Cordis 壳、React UI、Windows x64、Node ≥24.9 均未具备，不宣称“可用”；未经用户实测不得标为可用** |

---

## 1. 结论

- 已从 `main` `cc33633` 建立集成分支 `trae/agent-i21-dual-form`，按 `--no-ff` 顺序合入 T-I19 与 T-I20，两条分支 tip 均为当前 HEAD 祖先；**未合并 main、未改 main**。两条分支无文件级文本冲突；T-I20 更新后的文档口径（9 成员 / 69 包 / 16 条内部边，含 `dao-ui-host`）在合并树中保持成立。
- 固定工具链 **rustc/cargo 1.100.1**（仓库 `rust-toolchain.toml` 钉死版本，未使用 `--ignore-rust-version`）复跑结果：`cargo test --workspace --locked` **84 suites / 608 passed / 0 failed / 1 ignored**（74+5+5、519+40+49）；`cargo check --workspace --all-targets --locked` **0 warning**；`check-deps.py` / `check-unsafe.sh` / `check-spdx-headers.py` 均 **PASS**；`git diff --check main...HEAD` exit 0。集成分支 bundle 已在空目录干净检出（非浅克隆、完整历史：`fcca3ea` 时点 23 提交，含本次 T-I21G 文档复核提交后为 24 提交、`origin/main` 为 HEAD 祖先），并在克隆内复跑 `cargo test --workspace --locked` 同样得 **84/608/0/1**（`fcca3ea` 时点，见 `evidence/19-*`、`evidence/20-*`；T-I21G 修正代码 diff=0，未重跑测试）。
- Linux x64 双形态联调五组场景全部执行并通过断言：① sidecar 直接生命周期/双实例/单写者/强杀重启；② `dao-standalone serve` + `dao-ui-host` 代表性方法（Tier A 读写、P2、别名、`runtimeInfo`/`testEmbedding`/`rebuildVectorIndex`）与落盘核对；③ `PluginAdapter` 对真实 sidecar 的启动/监督/让出/降级/18 方法桥；④ 4 配置键严格 JSON 与 `0600`；⑤ 重启/强杀恢复/降级路径。原始日志与 SQLite 落盘证据见证据包。
- **关键边界（如实披露）**：真实 DSH 宿主与 TS/Cordis 壳、React UI/五视图/locale/6 spec、Windows x64、Node ≥24.9 不可用或未提供；`dao-ui-host` 目前只有 Rust 库契约，没有本地 RPC 传输暴露 30 个 UI 方法，因此②以联调夹具**在独立进程内**驱动 `UiHost` 并对同一磁盘配置/路径核对落盘（与 `serve` 通过单写者锁顺序交接，不并发持有账本）；`write_facet`/`dao_memory_remember` 当前仅产生 `pending` ingest 行，现仓库二进制无 ingest 处理器将其提升为候选根，故②的候选确认/驳回使用落盘候选夹具根，不宣称“独立形态写入→UI 候选列表”已闭环。详见 §5/§6。

---

## 2. 集成分支与提交可追溯性

```text
* <T-I21G 复核提交> docs: 处理 T-I21G 治理发现（报告路径占位/提交计数/外部历史标注）  [最终 tip]
* fcca3ea docs: 补充 T-I21 集成分支 bundle 干净检出与复跑证据说明
* f9480e4 docs: 添加 T-I21 双形态联调报告
*   2f2919a merge: 合入 T-I20 UI 宿主契约与管理面（883ec023a122525181259c78688fcd80d6ee1caf）到 T-I21 集成
|\
| * 883ec02 chore(ui-host): 清理 T-I20G 复扫残留（报告计数、死导出、重复断言）
| * 85cccbf chore(ui-host): 处理 T-I20G 治理发现（文档 9 成员/16 边、配置单一来源、死码与重复清理）
| * a50aba5 fix(ui-host): 修复 T-I20 验证缺陷——删未使用依赖、补版本化 RPC 协商、统一计数
| * 1775dd1 feat(ui-host): 实现 T-I20 Rust 侧 UI 宿主契约与管理面（30 方法/47 类型/双层信封）
* |   121cd4c merge: 合入 T-I19 插件适配薄层（dae36495872af0a29d85dd466d0cde3da6068c54）到 T-I21 集成
|\ \
| * dae3649 docs(test): 清理 T-I19 第二轮治理观察项（T-I19G-09 / OBS-I19-3cb-01..03）
| * 3cb6504 fix(adapter): 处置 T-I19 治理复核 8 项发现
| * 1e3709d fix(adapter): 收紧已存在配置权限并清理尾部空行（OBS-I19-01/02）
| * fb2815c feat(adapter): 实现 T-I19 DSH 插件适配薄层
* cc33633 docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）  [main]
```

合并事实：

| 项 | 结果 |
|---|---|
| 输入 bundle SHA-256 校验 | T-I19 `07c91c63b8a5e086c47fb5afa326198f758acfc054346d4b2b91bf9fa08e54fc`；T-I20 `6cd4e6912192154f5cd1f24116cfe75463b2388371ce22ee7fef4e64257deac1`（与输入一致） |
| 合并顺序 | 先 T-I19（`--no-ff`），再 T-I20（`--no-ff`）；两次均无冲突 |
| 文件重叠 | `git diff --name-only main...I19` 与 `main...I20` 交集为空 |
| 文档冲突 | 无文本冲突；根文档采用 T-I20 更新口径：9 成员 / 69 包（9 工作区 + 60 外部）/ 16 条内部边；`README.md`、`SECURITY.md`、`docs/rust-rewrite/workspace-skeleton.md` 的数字与合并后 `check-deps.py` 实测一致 |
| 历史口径保留 | `docs/deliveries/T-I19/T-I19-impl-report.md` 与 `docs/deliveries/T-I20/T-I20-impl-report.md` 各自报告内的基线条目（T-I19 8 成员/559 passed、T-I20 201/201 SPDX 等）为各自分支时点历史事实【外部历史】，未改写他人交付物；合并后 SPDX 扫描为 **213/213**（两分支新增文件合并后的实际计数） |
| 未改动内容 | 未改 T-I19/T-I20 源码/测试/报告；未改 `SIDECAR_METHODS`（22 方法）、契约文档、依赖与 `Cargo.lock`（仅 T-I20 原有变更）、`rust-toolchain.toml`；未新增外部 crate/npm 依赖 |
| T-I21G 复核（本提交） | 仅文档/交付包卫生面修正（T-I21G-01～04）；`git diff fcca3ea..HEAD -- '*.rs' '*.toml' '*.lock'` 为空，代码/测试/契约零改动；T-I21G-01/02 的报告与夹具路径改为占位符，MANIFEST 补充夹具替换步骤 |

---

## 3. 固定工具链与门禁

### 3.1 环境

- Linux x86_64（`uname` 见证据 `00-environment.log`）；仓库 `rust-toolchain.toml` 为 `channel = "1.100.1"`。本环境已安装 `1.100.1-x86_64-unknown-linux-gnu`，**直接使用 1.100.1，未传 `--ignore-rust-version`**（与 T-I19/T-I20 实现沙箱的 1.96.0 适配不同）。
- 沙箱无系统 `cc/gcc`：使用环境变量（不写入仓库）指向本地 zig 包装器 `<zig-cc-wrapper>`、`<zig-ar-wrapper>`（`python3 -m ziglang` 0.16.0，clang 21.1.0；包装器仅把 `--target=x86_64-unknown-linux-gnu` 规范为 `x86_64-linux-gnu`）。仅用于 `libsqlite3-sys` 的 C 编译与链接，不改变 Rust 代码/依赖/锁文件。
- `CARGO_NET_OFFLINE=true`、`CARGO_TERM_COLOR=never`、`NO_COLOR=1`。

复现命令（在集成分支工作区）：

```bash
export PATH="$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$PATH"
export CC_x86_64_unknown_linux_gnu=<zig-cc-wrapper> \
       AR_x86_64_unknown_linux_gnu=<zig-ar-wrapper> \
       CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=<zig-cc-wrapper>
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
git diff --check main...HEAD
```

### 3.2 结果摘要（原始日志在证据包 `01-*`～`07-*`）

| 命令 | 退出码 | 结果 |
|---|---:|---|
| `cargo check --workspace --all-targets --locked` | 0 | **0 warning**（日志中 `warning` 计数 0） |
| `cargo test --workspace --locked` | 0 | **84 suites / 608 passed / 0 failed / 1 ignored**（基线 74/519/0/1；T-I19 +5/+40；T-I20 +5/+49） |
| `python3 scripts/check-deps.py` | 0 | `RESULT=PASS`；`workspace_members=9`，内部边 16；tier1 直接 3/16 限制、tier2 60/60、tier3 16 MATCH |
| `bash scripts/check-unsafe.sh` | 0 | `RESULT=PASS`；`crates_checked=9`，`forbid_unsafe_code=OK (9/9)`，`unsafe_token_occurrences=0` |
| `python3 scripts/check-spdx-headers.py` | 0 | `RESULT=PASS`；`scanned_files=213`，`213/213` |
| `git diff --check main...HEAD` | 0 | 无输出（无空白错误） |

> `cargo-deny` / `cargo-audit` / `check-license-policy.py` 本任务未要求，未运行；未新增外部依赖与特性，`Cargo.lock` 外部包仍 60。

---

## 4. 联调场景与原始证据（Linux x64）

联调夹具源码随证据包提供（`harness/Cargo.toml`、`harness/src/*.rs`），为仓库外临时 Cargo 工程，仅通过公开 API/真实可执行体驱动，不改仓库代码；编译与运行日志在 `evidence/`。

### 4.1 ① sidecar 直接生命周期与写者约束（`evidence/10-sidecar-direct.log`）

被测可执行体：`target/debug/dao-plugin-sidecar`（SHA-256 `9d836d8704efd2bb822e82312be5408141265bd6afcf06b7711ff8f5553a143d`）。

| 场景 | 命令/操作 | 退出码/关键响应 | 断言结果 |
|---|---|---|---|
| 启动/initialize 1.0 | Unix socket + `initialize {"protocolVersion":"1.0"}` | result `protocol=dsh-dao-sidecar`、`protocolVersion=1.0`、`serverVersion=0.1.0`、methods 22、ADR 4 项、limits 见日志 | PASS |
| 同连接二次 initialize | 再次 `initialize` | JSON-RPC error `-32600` | PASS |
| 版本不匹配/未初始化 | `initialize 9.9`；初始化前 `status/get` | `-32602` + `data.supportedProtocolVersions=["1.0"]`；`-32002` | PASS |
| ping / status | `ping`、`status/get` | `{"pong":true,"protocolVersion":"1.0"}`；`pid` 与子进程一致、transport `unix`、scope `tenant:t/workspace:w/owner:o` | PASS |
| 优雅停止 | `shutdown` → 等退出 | exit `0`；stdout **0 字节**；socket 删除；lock 文件 `0600` | PASS |
| stdin EOF | `--watch-stdin`，关闭 stdin | exit `0`；stdout 0 字节；socket 删除 | PASS |
| 双实例拒绝 | 同 socket/lock 启动第二实例 | 第二实例 exit `1`，stdout 0 字节，stderr `sidecar: startup failed: already running (single instance lock held)`，无绝对路径；第一实例继续服务 | PASS |
| 单写者错误 | 同 ledger、不同 socket/lock 启动第二实例 | exit `1`，stderr 含 `LEDGER_WRITER_LOCKED`，无绝对路径；第一实例继续服务 | PASS |
| 强杀恢复 | `write_facet` 入队候选后 `SIGKILL` → 重启同路径 | 残留 socket 存在；OS 释放锁后账本可打开，`ingest` 含 `source-kill-1` 1 行；重启后 `initialize 1.0`/ping 成功，优雅停止 exit 0、stdout 0、socket 清理 | PASS |

`write_facet` 响应：`{"entry":"write_facet","ok":true,"result":"candidate queued: <sha256> (candidate only; not active memory)","tokenId":"cap-1"}`。

### 4.2 ② `dao-standalone serve` + `dao-ui-host`（`11-standalone-serve-begin.log`、`12-ui-host.log`、`13-standalone-after.log`、`17-sqlite-persistence.log`）

被测可执行体：`target/debug/dao-standalone`（SHA-256 `380f869ca5f1329b5b58cc3e655345bc67ac522bb1b9825c3fd4d1dc259a3911`），配置由 `BridgedConfig` 生成（`0600`，含 `dao-memory`、`dao-memory-cold`、`client-ui-dao-memory` 4 键，`p2Enabled=true`、`p2DreamEnabled=true`、scope `t/w/o`、embedding 关闭）。

**A. standalone serve 阶段**

- `dao-standalone config validate` exit `0`，输出 `ok=true`、`plugins=["client-ui-dao-memory","dao-memory","dao-memory-cold"]`、`p2Enabled=true`、`wakeSemantic=false`。
- `dao-standalone self-check` exit `0`，`selfCheck` 全部 `initialize`、路径均 `configured`。
- `serve` 启动后 `initialize 1.0` 成功（22 方法、4 ADR 项）；`tools/list` `registeredCount=12`、`exposedCount=7`（P2 扩展工具关闭）。
- `capability/issue` 取得绑定 scope 的 token；ADR `write_facet` 成功入队候选（`source-standalone-1`）；`tools/call dao_memory_remember` 成功入队候选（`source-standalone-2`）。
- 优雅 `shutdown`：exit `0`、stdout 0 字节、socket 清理、stderr 空；账本 73,728 字节、冷库 28,672 字节；账本 `ingest` 落盘 2 行（`status=pending`，见 `17-sqlite-persistence.log`）。

**B. `dao-ui-host` 阶段（联调夹具进程内驱动，同配置/同账本路径）**

说明：当前仓库没有把 30 个 UI 方法经本地 RPC 暴露的独立形态客户端（`docs/deliveries/T-I20/T-I20-impl-report.md` §8 GAP-T-I20-01，外部依赖【外部历史】），且单写者锁禁止 `serve` 与 UI 宿主同时持有账本，因此阶段 B 在 `serve` 退出后打开同一配置/账本/向量/P2 状态路径，用 `UiHost::from_parts` 装配真实磁盘运行时并调用代表性方法。确认/驳回候选使用在真实账本上预置的两条候选根夹具（`fixture-confirm`、`fixture-reject`，日志中有 `seeded_fixture` 标注），不把它们算作 standalone 写入产物。

| 代表方法 | 调用/落盘结果 |
|---|---|
| `list` | 返回 2 条候选夹具（`fixture-confirm`、`fixture-reject`），形状含 `status/memoryId/revisionId/generation/subjectId/facetId/kind/authority/preview/changeReason/sourceRefs/observedAt/recordedAt/tags` |
| `confirm` / `reject` | `confirm(fixture-confirm)` → `{"ok":true}`，账本根 `status=active`、`generation=2`；`reject(fixture-reject)` → `{"ok":true}`，`erasure_rules.reason` 逐字节为 `用户在 DAO 记忆面板驳回候选`（hex `E794A8…`，见 SQLite 证据） |
| `create` / `memories` | 新建 `desk.finish=oak`（`authoritative`、`producer=dao-memory-ui`、`sourceRefs=["ui:dao-memory-manager"]`）；`memories(query="oak",tag="wood",limit=10,offset=0)` 返回 1 条、`total=1`、`hasMore=false` |
| `update` / `tags` | 更新为 `walnut`（`generation=2`、`relationType=supersede`）；`tags` 返回 `home:2`、`updated:1`、`wood:1`、`candidate-tag:1` |
| `renameTag` / `deleteTag` | `wood→timber` 更新 1 条；`deleteTag("home")` 更新 2 条；落盘 revision `changeReason="标签管理：home"`、`relationType="supersede"` |
| `deleteMemory` | 删除刚创建记忆（`created_id`）→ `{"ok":true}`；`erasure_rules.reason` 逐字节为 `用户在 DAO 记忆管理中删除记忆` |
| `create`（持久记忆） | 新建 `desk.note="saffron note"`（`authoritative`），保留为活动记忆供跨形态读取 |
| `backfillAliases` / `aliases` / `retireAlias` | 通过注入 completion 接缝（GAP-I20-01；夹具返回固定 JSON 仅用于驱动）`backfillAliases(["en"],10)` → `examined=2, proposed=6, skipped=0, failed=0`；`aliases("desk","color")` 返回 preferred `颜色` 与 alternative `色彩`；`retireAlias("desk","color","颜色")` → 退役 1 行；再次 `aliases` 只剩 `色彩`；重开账本后 `get_alias` 行 `status=retired`、`retiredAt=1700000000000` |
| P2 方法 | `p2Status` 返回 10 字段；`proposeP2Dream` 创建 `pending_approval`；`p2DreamProposals` 列出；`decideP2Dream("approve")` → `approved`；`recordP2Feedback`（`preference`/`desk`/`likes oak`）成功；`runP2Maintenance` → `ran=["tree-rebuild","distribution-recalc","calibration-update","feedback-apply"]`、`skipped=["hot-cold-migration"]`、`failed=[]`；`p2-state.json` 落盘 6,987 字节 |
| `runtimeInfo` | 关闭 embedding 部署：`{"ok":true,"startedAt":123456,"embedding":{"enabled":false,...}}`（免 scope） |
| `testEmbedding` | 关闭部署：`null` → `{"ok":false,"code":"EMBEDDING_DISABLED"}`；内联 `apiKey` 草稿 → `EMBEDDING_CONFIG_INVALID`，响应不回显 `inline-secret` |
| `testEmbedding`（注入解析后配置 + 回环 HTTP 传输的真实本地 TCP 服务器） | `runtimeInfo` 返回 `enabled=true, provider=openai, model=configured-model, dimensions=3, baseUrl=http://127.0.0.1:<port>/v1`（userinfo/query 已脱敏，无密钥）；`testEmbedding(null)` → `{ok:true,dimensions:3,model:"configured-model",models:["m","m2"]}`；未保存草稿 → `{ok:true,dimensions:3,model:"probe-model",models:["m","m2"]}` |
| `rebuildVectorIndex` | 预置真实磁盘向量索引 1 条与别名向量 1 条；调用 → `{"ok":true,"cleared":1,"clearedAliasVectors":1}`；重载磁盘文件均为空（`entries:[]`，文件各 61 字节）；账本根数前后均为 4（不动记忆） |
| `wakeTelemetry` | 接线遥测投影 `{"wakes":0,"fallbackRate":0,"embeddingCalls":0}` |
| 版本化 UI RPC/信封 | `invoke_rpc_json`（`protocolVersion/apiVersion=1.0`）成功；`2.0` → `{"ok":false,"code":"MEMORY_INPUT_INVALID"}`；`initialize_ui_rpc(Some("1.0"))` → `protocol=dsh-dao-ui, protocolVersion=1.0, apiVersion=1.0, methods=30`；缺版本拒绝；`invoke_remote` 外层 `{ok:true,value:<payload>}`、未知方法 `{ok:false,error:{code:"MEMORY_PANEL_UNAVAILABLE"}}` |
| 重开账本落盘断言 | `fixture-confirm` 为 `active`、值 `shared confirmed memory about oak desk`；`saffron note` 活动记忆可读；驳回/删除固定中文 `reason` 字节一致；`aliases` 中 `色彩` 仍 active、`颜色` 为 `retired`；standalone 的 2 条 `ingest` 行仍在 |

**C. standalone 恢复/跨形态（`13-standalone-after.log`）**

- 重启 `serve`：`initialize 1.0` 成功；第二实例同 lock/socket 启动 exit `1`、stdout 0、stderr JSON `{"error":{"code":"MEMORY_CONFLICT","kind":"already_running",...}}`、无绝对路径。
- 跨形态单写者：`serve` 持账本时，另起 `dao-plugin-sidecar`（同 ledger、不同 socket/lock）exit `1`、stdout 0、stderr 含 `LEDGER_WRITER_LOCKED`、无路径。
- 跨形态读取：`tools/call dao_memory_search`（query `saffron`）返回
  `hot fixture-confirm.color=shared confirmed memory about oak desk [inferred]` 与
  `hot <id>.note=saffron note [authoritative]`，证明 standalone `serve` 读到 `dao-ui-host` 创建/确认的活动记忆。
- 写入 → `SIGKILL` → 直接重开账本：`ingest` 3 行（`source-standalone-1/2`、`source-kill-standalone`），活动记忆与 `saffron note` 仍在，`roots` 4 行（2 active、2 deleted，删除根带 erasure 收据与 `__ledger_purged__` 墓碑）。
- 重启 `serve`（清理残留 socket）：`initialize 1.0`、再次 `write_facet`（`source-after-restart`）成功、ping 成功；优雅停止 exit `0`、stdout 0、socket 清理；最终账本 `ingest` 4 行、`aliases` 5 行（4 candidate + 1 retired）、`erasure_rules` 2 行，见 `17-sqlite-persistence.log`。

### 4.3 ③ `PluginAdapter` 对真实 sidecar（`14-adapter.log`）

配置经 `BridgedConfig` 严格 JSON 写入（`0600`）并由 `AdapterOptions::from_bridged` 载入（4 键默认 20/500/20/5）。策略：`max_restarts=1`、`restart_backoff_ms=50`、`startup_timeout_ms=5000`。

| 场景 | 结果 |
|---|---|
| `apply()` / `start()` | `Created → Starting`（非阻塞，立即返回）→ `Running`；`status` `state=running, protocolVersion=1.0, panelLimits={20,500,20,5}, recallOwner=host-memory, telemetry.code=MEMORY_TELEMETRY_DISABLED, p2.code=MEMORY_DISABLED`；状态摘要无私有路径；`status/get.pid` 与 `sidecar_pid` 一致；`ping` 成功 |
| 18 方法桥 | `SIDECAR_METHODS` 22 项过滤 4 项生命周期/通知后为 **18**：`ping, status/get, config/get, capability/issue, recall/assemble_context, recall/awaken, tools/list, tools/call, admin/capability/{grant,revoke,release,list,check}, admin/p2/status, write_facet, assemble_context, awaken, check_capability`。逐一实际调用 18/18：17 个返回 Ok（`tools/list` 12/7；`write_facet`/`assemble_context`/`awaken`/`check_capability` 经 ADR 成功；`recall/assemble_context` 5 sections；`recall/awaken` 返回 items；`tools/call remember` 入队）；`admin/p2/status` 返回既有码 `MEMORY_DISABLED` |
| 桥本地拒绝 | `daoMemoryPanel.list` 与 `shutdown` 均本地返回 `MEMORY_INPUT_INVALID`（`rpcCode=null`），不发送帧 |
| 让出/恢复 | `yield_recall()` → `Yielding`、`recallOwner=substrate-agent`、`preStepRecallInjected=false`、`toolsAvailable=true`、`pointerEnabled=true`、桥仍可 `ping`；`resume_recall()` → `Running`、注入恢复 |
| 手动降级/恢复 | `degrade(P2Disabled)` → `Degraded`，`remote_call` → `MEMORY_PANEL_UNAVAILABLE`；`recover()` → `Running`，桥可用 |
| 崩溃监督 | 强杀子进程 → `poll` 观察到 `Degraded / SidecarUnavailable`（桥拒绝 `MEMORY_PANEL_UNAVAILABLE`）→ 到退避时间后 `poll` 重启成功（`restarted=true`，新 PID，`restarts=1`，桥恢复）；再次强杀 → `Degraded / SidecarRestartExhausted`，后续 `poll` 不再重启；`stop()` → `Stopped`、清除子进程 |
| 耗尽后恢复 | 在残留 socket 的同路径上新建 adapter：`start` 清理陈旧 socket 并 `Running`、ping 成功、`stop` 后 socket 清理 |
| 缺失可执行体降级 | `start()` 错误码 `MEMORY_PANEL_UNAVAILABLE`、`spawn_failed (entity not found)`、无绝对路径；状态 `Degraded`；`remote_call` 拒绝；`stop` → `Stopped` |

### 4.4 ④ 4 配置键严格 JSON 与 `0600`（`15-config-gates.log`、`16-standalone-validates-bridged-config.log`）

| 检查 | 结果 |
|---|---|
| 默认值（未给 `client-ui-dao-memory`） | `20/500/20/5`，规范化 JSON `plugins.client-ui-dao-memory` 补齐 4 键 |
| 显式值 + 别名 | `dao-memory-ui` 的 `7/42/3/9` 归一为 `client-ui-dao-memory` 并生效 |
| 非正整数 | `0/-1/0/-5` 分别报 `CONFIG_FIELD_RANGE`，路径 `plugins.client-ui-dao-memory.<key>` |
| 类型错误 | `"5"` → `CONFIG_FIELD_TYPE`，路径同上 |
| 严格 JSON | 注释、尾逗号 → `CONFIG_PARSE_ERROR`；内联 `apiKey` → `CONFIG_SECRET_REFERENCE_INVALID`，错误文本不回显 `sk-secret-value` |
| `UiPanelConfig` 未知键 | `dao-memory-panel: bogusKey is not a supported configuration key` |
| 权限位 | 新写文件 `0600`；预置 `0666` 文件覆写后收紧为 `0600`；重载 4 键一致；文件无注释/密钥 |
| standalone 加载桥产物 | `dao-standalone config validate --config <BridgedConfig 输出>` exit `0`，`ok=true`（`16-standalone-validates-bridged-config.log`） |

### 4.5 ⑤ 重启/强杀恢复/降级路径汇总

| 路径 | 证据位置 | 结果 |
|---|---|---|
| sidecar 强杀 + 重启（同 socket/lock/ledger） | §4.1、`10-sidecar-direct.log` | 陈旧 socket 存在；锁由 OS 释放；ingest 落盘保留；重启初始化/服务/优雅停止正常 |
| sidecar 崩溃 → adapter 降级 → 退避重启 → 重启耗尽 | §4.3、`14-adapter.log` | 全部状态/拒绝码/新 PID/不再无限重启断言通过 |
| adapter 缺失可执行体降级 | §4.3、`14-adapter.log` | `MEMORY_PANEL_UNAVAILABLE` + `spawn_failed`，无路径泄漏，`Degraded` → `Stopped` |
| standalone `serve` 强杀 + 重启 | §4.2C、`13-standalone-after.log` | 陈旧 socket 存在；活动记忆/ingest 落盘保留；重启后写入/ping/停止正常 |
| 双实例 / 跨形态单写者 | §4.1、§4.2C | sidecar 双实例 `already running`；standalone 双实例 `MEMORY_CONFLICT`；sidecar vs standalone `LEDGER_WRITER_LOCKED` |
| 降级路径（未启动/手动/耗尽/缺失） | §4.3 | `remote_call` 均返回 `MEMORY_PANEL_UNAVAILABLE`，不含私有路径/正文 |

---

## 5. 明确限制与未覆盖项（不宣称可用）

1. **真实 DSH 宿主与 TS/Cordis 壳不可用**：未挂载 `deepseek-ai/deepseek-harness` 宿主（固定基线 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`，tag `dsh-v0.3.0-rc.4`）【外部历史】；Cordis `apply/dispose`、`ctx.tools.register`、`agent/pre-step`、`sessionQuery` 真实宿主实现未联调；T-I19 仅以 Rust `PluginAdapter` 宿主无关门面验证。
2. **React UI/五视图/locale/6 spec 不可用**：TS/React UI 包为外部依赖；五标签交互、设置页、locale（panel 162 key/8 语言、settings 156 key/2 语言）、6 spec 118 用例、`panel.host/manager/panel/mount/settings/store` 均未运行；本仓库无 `.ts/.tsx/package.json`。
3. **无独立形态 UI 本地 RPC**：`dao-ui-host` 为 Rust 库契约（30 方法/47 类型/49 测试），没有把 30 方法经本地 RPC 暴露的传输层；本次②以联调夹具进程内调用 `UiHost`，未验证浏览器/最小客户端跨进程调用 30 方法。
4. **ingest 未被提升为候选根**：`write_facet` 与 `dao_memory_remember` 在当前 sidecar/standalone 二进制中只入队 `pending` ingest 行（无 ingest 处理器/worker 将其转为候选根）；故 standalone 写入→`UiHost.list` 候选列表未闭环，②的 confirm/reject 使用落盘候选夹具根；跨形态已验证「UiHost 活动记忆 → standalone `tools/call` 搜索可见」与「两边共享账本单写者锁/落盘」。
5. **Windows x64 不可用**：未在 Windows 构建/运行；Unix socket/权限位/文件锁/`--parent-pid` 仅 Linux 实测；TCP 回环+令牌路径本次未加联调用例（沿用既有测试）。
6. **Node ≥24.9 不可用**：未安装/未运行 Node 构建链、TS 测试与 DSH 官方对照宿主【外部历史】。
7. **真实外部 embedding Provider 未测**：embedding feature 关闭；`testEmbedding` 成功分支使用夹具内真实回环 TCP/HTTP 传输（非外部 Provider、非 mock 逻辑）；`wakeSemantic`/向量检索语义未实测。
8. **P2 状态与遥测**：`p2-state.json` 落盘已验证，`wakeTelemetry` 仅验证接线投影（全 0）；真实后台 P2 定时执行与维护运行器仍由宿主注入（T-I19 边界）。
9. **别名补齐 completion 为夹具替身**：`backfillAliases` 的 completion 接缝注入固定 JSON 夹具，仅验证编排与落盘，未验证真实 LLM 路由。
10. **既有未决项**：DEC-09 `contentHash` 跨语言规范化待裁定（本次仅用 UiHost 自算 hash 落盘，未与历史 TS 包快照做跨语言 golden 对照）【外部历史】；`tags()` 同数排序使用 Rust 字典序近似 `localeCompare`（GAP-I20-03）；单实例单 scope、单写者、无静态加密等既有基线限制保持。
11. **未运行的检查**：`cargo-deny`、`cargo-audit`、`check-license-policy.py` 本任务未要求，未执行；`docs/deliveries/T-I20/T-I20-impl-report.md` 与 `docs/deliveries/T-I19/T-I19-impl-report.md` 的独立验证/治理结论不因本联调自动改变。
12. **验证独立性**：本报告与证据均为实现者联调自检，不构成独立验证（T-V21）或治理复核结论；未经用户实测不得声称可用。

---

## 6. 风险、观察与下一步

| 项 | 说明/建议 |
|---|---|
| OBS-I21-01（范围缺口） | `dao-ui-host` 无本地 RPC 暴露，独立形态最小客户端/TS Host Remote 仍缺失（GAP-T-I20-01）；需 manager/用户裁定是否另派跨层任务补 RPC 传输与 TS/React 联调 |
| OBS-I21-02（写入管线） | standalone/sidecar 写路径仅产出 `pending` ingest 行，未见 ingest 处理器提升候选根；若独立形态 UI 需展示 standalone 写入的候选，需明确 ingest 处理归属（不属本任务修改范围） |
| OBS-I21-03（文档口径） | 合并后 SPDX 文件数由 T-I20 分支口径 201/201 变为 213/213；本报告记录实际 213/213，未改写 `docs/deliveries/T-I20/T-I20-impl-report.md` 历史数字 |
| 下一步（manager） | ① 独立验证（T-V21）复跑固定 1.100.1 全量测试/门禁与本证据包；② 治理复核（T-I21G）；③ 用户实测真实 DSH 宿主/React UI/Windows/Node 环境；④ 对 OBS-I21-01/02 决定后续任务与验收条件 |

---

## 7. 证据包与复现

证据包位于共享 `T-I21/`（bundle、本报告副本、`MANIFEST.md`、`SHA256SUMS`、`evidence/`、`harness/`）并同步一份到工作区 `docs/deliveries/T-I21/delivery/`（不纳入 git 提交，保持分支只含源码与文档）。

| 文件 | 内容 |
|---|---|
| `evidence/00-environment.log` | 时间、uname、rustc/cargo 1.100.1、zig 包装器、分支/提交/合并祖先、二进制 SHA-256、工作区状态 |
| `evidence/01-*`～`06-*`、`07-exit-codes.txt` | cargo check/test、check-deps/unsafe/spdx、diff-check 原始日志与退出码、测试计数 |
| `evidence/10-sidecar-direct.log` | 场景①原始输出（命令行为与 `##EVIDENCE##` JSON 行） |
| `evidence/11-standalone-serve-begin.log`、`12-ui-host.log`、`13-standalone-after.log`、`17-sqlite-persistence.log` | 场景②与⑤：standalone serve、UiHost 代表性方法、跨形态读/单写者/强杀恢复、SQLite 落盘行 |
| `evidence/14-adapter.log` | 场景③ PluginAdapter 启动/监督/让出/降级/18 方法桥 |
| `evidence/15-config-gates.log`、`16-standalone-validates-bridged-config.log` | 场景④ 4 键严格 JSON/0600/拒绝路径与 standalone 加载 |
| `evidence/18-vector-files.log` | 重建后向量/别名向量文件内容（`entries:[]`）与 P2 状态文件大小 |
| `evidence/19-clean-clone-bundle-verify.log`、`20-clean-clone-cargo-test.log` | 集成 bundle 头/verify、空目录克隆检出（`fcca3ea` 时点 23 提交；T-I21G 修正后最终 tip 24 提交、非浅克隆）与克隆内 `cargo test --workspace --locked` 计数（84/608/0/1；代码 diff=0，未重跑） |
| `evidence/21-t-i21g-fix-verification.log` | T-I21G-01～04 修正自检：`fcca3ea..HEAD` 仅改报告（代码/测试/契约 diff=0）、报告本地绝对路径 0 命中、外部历史标注与占位符检查、交付包私有绝对路径检查 |
| `harness/Cargo.toml`、`harness/src/*.rs` | 联调夹具源码（仓库外临时工程，仅公开 API/真实二进制；依赖路径为 `<repo-root>` 占位，按 MANIFEST「夹具使用步骤」替换后编译） |

复跑联调夹具（示例）：

```bash
# 先构建被测二进制（固定 1.100.1，按 §3.1 设置 CC/AR/LINKER）
cargo build --workspace --bins --locked
# 在 harness/ 目录将 <repo-root> 替换为集成分支检出路径（见 MANIFEST「夹具使用步骤」），再离线编译
sed -i 's#<repo-root>#<repo-checkout>#g' Cargo.toml
cargo build --offline
WORK=<work-dir>
i21-harness config-gates "$WORK"
i21-harness sidecar-direct <repo>/target/debug/dao-plugin-sidecar "$WORK"
i21-harness standalone-begin <repo>/target/debug/dao-standalone "$WORK"
i21-harness ui-host "$WORK"
I21_SIDECAR_BIN=<repo>/target/debug/dao-plugin-sidecar \
  i21-harness standalone-after <repo>/target/debug/dao-standalone "$WORK"
i21-harness adapter <repo>/target/debug/dao-plugin-sidecar "$WORK"
```

> 各场景退出码均为 `0`，日志末行 `[i21] ... scenario complete`；每个断言均输出 `[i21] PASS ...`。

---

## 8. 变更说明

- 新增：`docs/deliveries/T-I21/T-I21-integration-report.md`（本报告）。
- 合并提交：`121cd4c`（T-I19 `dae3649`）、`2f2919a`（T-I20 `883ec02`）；分支 `trae/agent-i21-dual-form`；未合并 main、未改 main。
- 未修改 T-I19/T-I20 代码、测试、报告与契约；未新增依赖或锁文件改动；未在仓库内放脚本/evidence/夹具源码。

[Context: 使用率约 60%；状态摘要：T-I21 集成分支基于 fcca3ea 完成 T-I21G-01～04 文档/交付包卫生面修正（报告本地路径占位、外部历史标注、提交计数与谱系补齐、夹具/说明可移植占位 + MANIFEST 替换步骤），代码/测试/契约 diff=0；固定 1.100.1 下 84/608/0/1、cargo check 0 warning、三项门禁 PASS 证据保留，测试未重跑；bundle/MANIFEST/SHA256SUMS 已重导并同步共享与工作区副本。]

---

## 9. 联调契约核对补充（T-C02 §12–§15 / gap §7.3 对照）

| 契约条目 | 本次覆盖 | 未覆盖/说明 |
|---|---|---|
| T-C02 §12 解耦点（`remote` 挂载/`daoMemoryPanel` 30 方法/活动源/llm 目录/slots/locale/connection.generation/configForms/ui-primitives/dsh-client-store/Cordis/宿主侧） | Rust `dao-ui-host` 30 方法、47 wire 类型、双层信封、版本协商、固定中文串、4 键配置、scope 矩阵由既有 49 测试 + 本联调代表性方法覆盖 | TS Host Remote、React UI、五标签/slots/locale/configForms/ui-primitives、最小客户端本地 RPC 外部依赖未测 |
| T-C02 §13 六 spec 118 用例 | 无 | 无 TS/React 环境与外部包，未运行 |
| T-C02 §14 既有已知限制 | 单实例单 scope、单写者、候选确认后编辑、别名逐 facet、补齐按上限、P2 opt-in 关闭返回 `MEMORY_DISABLED` 在联调中体现 | 页面级分页/批量 UI 行为未测 |
| T-C02 §15 静态检查 S1–S20 | 无 | 属历史非官方 TS 包快照检查【外部历史】，本仓库无该快照 |
| gap §7.3 验收② 固定中文串/五标签/设置页真实宿主可见 | 固定中文串在账本 `erasure_rules` 落盘 hex 断言；设置/`runtimeInfo`/`testEmbedding`/`rebuildVectorIndex` 后端行为验证 | 五标签/设置页真实宿主 UI 不可见（外部依赖） |
| gap §7.3 验收④ Windows x64 实测 | 无 | 平台不可用，未测 |
| gap §7.3 验收⑤ 独立形态无 DSH 依赖等价/显式降级 | `dao-standalone serve` 独立运行、`UiHost` 同磁盘落盘、无 DSH 依赖；`testEmbedding` 禁用/失败返回既有码 | 独立形态最小客户端与本地 UI RPC 未交付，显式记录为限制 |
| gap §7.3 验收⑥ 不宣称可用 | 本报告与状态声明显式不宣称可用 | 待用户实测与独立验证 |
