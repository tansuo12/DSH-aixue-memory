# T-V15：基底/闭合/遗忘 + P2 默认关闭独立验证报告

| 项 | 值 |
|---|---|
| 任务 | T-V15 独立验证基底/P2/遗忘（责任角色：测试，独立于实现者；只报告不修复） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `deliveries/T-I15/`（补丁 `T-I15-substrate-p2-forgetting.patch` `aa9692e67ec697e19a5b07c9fa3289a7d0c3ce65c9ac11dfc0316ef3f4563296`；说明 `substrate-p2-forgetting.md` `7ff96d22200ba595f70574e715b5df9efa0a29431967829602307e1a16ff8845`；`FILES.tsv`、`SHA256SUMS.txt`、`evidence/` 15 个证据文件合计 17 个受清单文件） 【外部历史】 |
| 验证链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v3 → T-I14 → T-I15；在 `<历史工作区>/work/chain` 从空目录逐补丁干净构建 |
| 证据目录 | `verification/T-V15-evidence/`（全部为本任务独立执行输出；探针源码见 `probes/`） 【外部历史】 |
| 约束遵守 | 只读审查交付物；未修改任何交付物或实现代码；探针仅在临时工作树 `<历史工作区>/work/probe-tree` 添加独立测试文件运行，不进入交付或验证链；未替任何一方合并或决定 T-I23 顺序 |
| 环境 | Linux x86_64 6.18.5；rustc/cargo 1.100.1；Python 3.13.5；cargo-deny 0.22.3；cargo-audit 0.23.0；git 2.47.3；沙箱无系统 gcc，使用 `python3 -m ziglang cc/ar` 临时包装为 `cc/ar`（仅环境适配，不写入仓库）；`CARGO_NET_OFFLINE=true`，audit 用本地 advisory-db（1663 条）`--no-fetch` |

## 0. 结论

**T-V15 总体判定：PASS（无阻断项；有 1 项跨任务叠加冲突事实须交经理决策，另有若干已披露/低风险差异与未覆盖项）。**

实现方声明中可独立复现的部分全部成立：交付清单 17/17 自洽且无旧哈希残留；干净链正/反/再应用与 153 文件树哈希全一致；全量测试 **277 passed / 0 failed / 1 ignored**（基线 215 + 新增 62，原有测试无删改）；deps **3/16/31/16**、workspace 7 成员；unsafe token 0（7/7 forbid）；SPDX 121/121；deny/audit/许可证策略通过；P2 禁用时 7 个管理面均返回既有 `MEMORY_DISABLED` 且状态文件/目录内容与 mtime 前后一致、无新增线程；启用侧子开关/有界/严格快照校验成立；遗忘提议元数据-only、原子写、损坏显式错误、重启保留、身份/关系需 `MEMORY_CONSENT_REQUIRED`、159 UTF-16 码元+省略号成立。

**逐项判定：**

| # | 校验项 | 判定 | 关键退出码/证据 |
|---:|---|---|---|
| 1 | 取件：哈希、FILES.tsv/SHA256SUMS 逐行复算 | **PASS** | 逐行复算 17/17 OK，0 旧哈希；`01-manifest-check.log` |
| 2 | 干净链正向/反向/再应用、改动面 | **PASS** | apply/reverse/reapply 全 exit 0；36 文件（15 substrate + 17 memory + 4 其他）；与 `clean-tree-sha256.txt` 153/153 一致 |
| 3 | buildFrame 纯函数、四维独立、动作三分类 | **PASS** | 静态无 session/store/prompt/IO/时钟；探针 `03-substrate-probe.log` exit 0 |
| 4 | 闭合三态、stop 同轮锁存、open loops 上限/折叠/原子/损坏停用/重启 | **PASS** | 探针 substrate exit 0；跨重启与损坏不覆盖均实跑 |
| 5 | P2 默认关闭（重点）与启用侧 | **PASS** | 7 个面全 `MEMORY_DISABLED`；文件内容/大小/mtime/目录 mtime/文件名列表与线程数前后相等；探针 memory exit 0 |
| 6 | 遗忘提议：元数据/原子/损坏/重启/确认驳回/同意/截断 | **PASS** | 探针 memory exit 0；文件不含正文；身份/关系无同意返回 `MEMORY_CONSENT_REQUIRED` |
| 7 | 测试自数、新增 62 真实性、原有用例删改 | **PASS** | 基线 215/0/1；T-I15 277/0/1；+62=26+36；既有测试文件零修改 |
| 8 | 与 T-I23 叠加风险（必报） | **需经理决策（非本卡实现缺陷）** | 当前链上 `git apply --check` exit 1：Cargo.lock、dao-memory/Cargo.toml、dao-memory/src/lib.rs 3 文件；3way 仅 Cargo.lock 冲突 |
| 9 | 门禁：deps/unsafe/deny/audit/SPDX/策略 | **PASS** | 全部 exit 0；离线说明见 §9 |
| 10 | 文档 §4 差异逐条判断 | **PASS（含低风险差异）** | 见 §10；无规格用例等价性阻断 |

---

## 1. 取件与清单（逐行复算）

- 交付目录实际文件 19 个：`FILES.tsv`、`SHA256SUMS.txt` + 17 个受清单文件（含 `evidence/` 下 15 个日志，另 2 个为 patch 与说明 md）。 【外部历史】
- `FILES.tsv` 17 行（字节数 + sha256）与 `SHA256SUMS.txt` 17 行逐行复算：**17/17 大小与 SHA-256 全部一致**；两份清单无多余项、无缺失项（除清单自身）；`ALL_SELF_CONSISTENT True`。
- 关键哈希与派单一致：patch `aa9692e6…`（415272B）、说明 `7ff96d22…`（32713B）。
- 旧哈希残留检查：交付目录内每份清单的哈希均与当前文件实算一致，**无旧哈希行**。实现方消息中把这两份称为「旧清单」与目录内事实不符（目录内不存在第二份清单；当前两份自洽且指向当前产物）；若其指共享盘其它历史副本，不在本交付目录内。
- 与共享盘现件 `diff -rq`：exit 0（无漂移）。
- 证据：`verification/T-V15-evidence/01-manifest-check.log`（逐行输出 17 行 OK、`BAD_ROWS=0`、`RESULT=PASS`）、`01-env-versions.txt`。 【外部历史】

## 2. 干净链与改动面

- 在空 git 仓库按顺序 `git apply --check`/`git apply`：T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v3 → T-I14，全部 exit 0；随后 T-I15：
  - `git apply --check`、`git apply`、`git apply --reverse --check`、`git apply --reverse`、再次 `git apply`：全部 exit 0（`02-clean-apply.log`）。
- 干净树与实现方 `evidence/clean-tree-sha256.txt` 逐文件复算：expected=153 / actual=153 / missing=0 / extra=0 / mismatch=0，**PASS**（`02-tree-hash-compare.log`）。 【外部历史】
- 改动面 36 文件，全部在允许范围：
  - 新 crate `crates/core/dao-substrate/` 15 文件（`Cargo.toml` + 8 src + 6 tests）；
  - `crates/core/dao-memory/` 17 文件（8 个新 src：`forgetting_proposals/idgen/object_vector/p2_adapters/p2_runtime/p2_surface/p2_terminal/p2_tools`；5 个新 tests；修改 `Cargo.toml/src/lib.rs/src/config.rs/src/error.rs`）；
  - 其他 4 文件：根 `Cargo.toml`（仅 +1 workspace 成员）、根 `Cargo.lock`（仅新增 `dao-substrate` 包与 `dao-memory -> dao-substrate` 内部边，无外部包版本变化）、`README.md`、`docs/rust-rewrite/substrate-p2-forgetting.md`。
- 既有非测试文件零改动：`src/tools.rs`、`src/service.rs`、`src/alias.rs` 等均未触碰；改动面未越界到 T-I23/T-I24。
- 新增稳定错误码 0：仅 `MemoryErrorCode::ConsentRequired` 映射到契约 §6.1 既有 `MEMORY_CONSENT_REQUIRED`；未新增 §6.6 条目（已对照 `contract-baseline.md:497`）。

## 3. buildFrame 纯函数与四维深度、动作提议

- 静态检查（`05-boundary-static.log`）：
  - `frame.rs` 仅 `use std::collections::HashSet`、`serde_json` 与本地 `types`；无 `fs`/`env`/`SystemTime`/`Instant`/`read_to_string`/session/store/prompt 访问（注释中的“不读取 session、store 或 prompt”除外）。
  - `closure.rs`/`forgetting.rs`/`write_gate.rs` 无任何 IO/时钟调用。
- 独立探针（`03-substrate-probe.log`，3 tests passed，exit 0）：
  - `four_depth_of` 在基线（authoritative / recency 0.95 / 3 sources / 4 段 facet → 全 high+derived）；逐次只改一维输入（authority→low、recency→low、signals=None→unknown、1 source→low、0 source→unknown、facet 1 段→low）时，**只有对应维度改变**，其余三维持 high；四维存于 `FourDepth` 结构而非合并标量。
  - 动作三分类：冲突→`ask/conflict` 且 openLoops=1；存在未覆盖词项→`search/memory-missing` 且 `unknownTerms=[mrr]`；无有效词项→`search/no-terms`；全部覆盖→`recall/memory-covered`。
  - 同一输入两次 `build_frame` 的 `frame_to_json` 逐值相等（无全局/时钟状态）。
- 与参照源码 `dao-substrate/src/frame.ts` 静态对照：派生公式、截断、`omittedCount`、`categorySkeleton`、action 优先级、capabilities 完全同构。
- 证据：`03-substrate-probe.log`、`05-boundary-static.log`、归档探针 `probes/substrate_t15_probe.rs`。

## 4. 闭合与 open loops

- `assess_closure` 三态（探针 + `tests/closure.rs`）：四信号齐备→`closed=true, stop`；重复动作且无新证据→`closed=false, ask`；新证据或双假设→`closed=false, continue`；`closed` 仅在 stop 分支为真。
- `stop` 同轮锁存（探针 + `tests/agent.rs:264-290`）：turn 2 的 `turn_stopping` 提出 stop 后，同 turn step 2 `pre_step` 返回 `Reject`；下一 turn 清除锁存并正常 `Enter`。
- open loops：
  - 折叠/刷新：冲突与缺失词项生成 `conflict:[...]`/`missing:"..."`；未解决保留 `createdAt`，已解决丢弃；探针另以 3 条旧 loop（100/200/300）+ 新冲突（400）、`max=2` 验证按 `createdAt` 排序保留最新 2 条；`max=0` 清空。
  - 原子写：`write_agent_state` 临时文件 + rename；探针写后目录仅 `agent-state.json`，无 `.tmp-` 残留；读回与写入状态相等。
  - 损坏显式错误并停用持久化：写入 `{not-json` 后 `read_agent_state` 返回 `invalid agent state`；`mount_agent_substrate` 记录 `agent state unavailable` 警告、`state_persistent()==false`，`pre_step` 仍 `Enter` 但**不改写原文件**（内容保持 `{not-json`）；含旧测试 `agent.rs:309-333` 交叉验证。
  - 跨重启保留：新建第二个 `AgentSubstrate` 挂载同一 state 路径，注入文本含 `open loop Resolve conflicting values for desk.color (ask)`；状态文件仍含旧 loop。
- 证据：`03-substrate-probe.log`、`07-cargo-test.log`。

## 5. P2 默认关闭（重点）与启用侧

- 静态：新增代码无 `std::thread::spawn`/`tokio`/`async`/定时器/网络调用；`idgen.rs` 仅取 `thread::current().name()` 作哈希种子，不创建线程（`05-boundary-static.log`）。`P2Gate::from_config` 在 `p2Enabled=false` 时于任何状态路径处理之前直接返回 `runtime=None`（`p2_surface.rs:45-51`）。
- 独立探针 `probe_p2_disabled_returns_memory_disabled_and_touches_nothing`（`04-memory-probe.log`，passed）：
  - 默认配置 `p2_enabled=false`；预先写入合法 `p2.json`，采集快照：文件内容字节、大小、文件 mtime/mtime_nsec、**父目录 mtime/mtime_nsec**、目录文件名列表，以及 `/proc/self/task` 线程数。
  - 构造 `P2Gate::from_config`（含 `p2BackgroundIntervalMs=5000` 以证仅由 `p2Enabled` 门控）后，逐一调用：
    `read_p2_status`、`expand_tool`、`run_p2_maintenance`、`propose_dream`、`list_dream_proposals`、`decide_dream_proposal`、`record_experience_feedback` —— 全部 `Err`，且 `code==MemoryErrorCode::Disabled`、`code_str()=="MEMORY_DISABLED"`；`maybe_rerank` 原样返回输入；`background_timer_enabled()==false`、`expansion_tools_enabled()==false`、`attention_enabled()==false`。
  - 前后快照**完全相等**；线程数**完全相等**。
  - 禁用时把状态路径指向损坏 JSON：`from_config` 仍 `Ok`（证明未读取/解析）；文件前后快照相等。
  - 禁用时状态路径不存在：`from_config` 后仍不存在（未创建）。
- 启用侧（同一探针文件 + 既有 `tests/p2_gate.rs`/`p2_runtime.rs`）：
  - 子开关：`p2ExpansionTools=false`→展开 `MEMORY_DISABLED`；`p2DreamEnabled=false`→梦提出/决策 `MEMORY_DISABLED`、列表可读；`p2Attention=false`→不重排；`p2BackgroundIntervalMs=0`→timer false，`=1`→true；反馈不受梦开关影响。
  - 输入边界：梦摘要 512 通过/513 `MEMORY_INPUT_INVALID`；来源 0/33 拒绝、单项 256 通过/257 拒绝；反馈 subject 128 通过/129 拒绝、body 1024 通过/1025 拒绝；空白 proposalId 拒绝。
  - 有界上限（既有 `p2_runtime.rs:671-757` + 独立确认）：related≤3、source segment≤4、triggerTerms≤16（恰好 16）、决策/反馈各保留 256。
  - 严格快照校验（独立探针 10 类坏形态）：非法 JSON、version=2、缺 dreams、tables 非对象、measures 非数组、`feedbackAppliedAt` 非对象、context node 非整数 depth=1.5、id 非字符串、kind 非法枚举、expandable 非布尔；全部显式失败且详情含 `dao-memory: P2 snapshot`；合法空快照经 `P2Gate::from_config` 成功；损坏文件经 `from_config` 失败。
- 证据：`04-memory-probe.log`、`07-cargo-test.log`、`05-boundary-static.log`、`probes/memory_t15_probe.rs`。

## 6. 遗忘提议

- 文件格式与元数据-only：`{version:1,proposals:[{proposal,scopeKey}]}`；`proposal` 键精确为 `action/createdAt/facetId/kind/memoryId/proposalId/reason/requiresConsent/revisionId/subjectId`，无正文。探针写入含唯一正文 `SECRETBODY-…` 的记忆后读取提议文件：**不含 `SECRETBODY`、不含 `Alex`**；队列/条目结构正确。
- 原子写：临时文件 + rename；探针断言保存后目录无 `.tmp-` 残留。
- 损坏显式错误：坏 JSON 使 `FileForgettingProposalStore::load` 报 `forgetting proposal file`，`ForgettingProposalAdmin::new` 显式失败（探针 + `forgetting_admin.rs:374-395`）。
- 重启保留与同意门：探针与 `forgetting_admin.rs:281-332` 验证重启后提议仍在、无同意仍 `ConsentRequired`、同意后 `purged=Some(1)` 且不可读、队列清空。
- 确认/驳回：确认压缩生成新 revision（generation+1、supersedes、changeReason、contentHash=sha256(压缩文本)、evidenceSnapshot 若存在则重写）；驳回持久化并返回 false 于未知/重复/错 scope；错 scope 确认 `MEMORY_SCOPE_DENIED`；head 变化 `MEMORY_CONFLICT`；部署禁用收集 `MEMORY_DISABLED`（`forgetting_admin.rs:440-505`）。
- 身份/关系显式同意：`object_type=identity` 与 `facet=relationship.*` 都推断为 Identity/Relationship→`ask-consent`、`requiresConsent=true`；无同意返回 `MemoryErrorCode::ConsentRequired` / `MEMORY_CONSENT_REQUIRED`（探针 + 既有测试）；有同意擦除。
- 截断：ASCII/BMP 文本 `utf16_prefix(text,159)+"…"` → UTF-16 长度 160、末尾 `…`、前缀等于原文前 159 码元（探针用 220 字符与 `forgetting_admin.rs:231-236` 交叉验证）；`contentHash` 为新文本 SHA-256。**边界差异**：当第 159 码元落在非 BMP 字符的代理对中间时，Rust `utf16_prefix` 不拆代理对，输出 158 码元+`…`（共 159 单位），与 JS `slice(0,159)` 产生孤立高代理不同（探针实测；文档 §4.6 已披露，见 §10）。

## 7. 测试自数、新增真实性、原有用例删改

- 基线（T-I14 链，未应用 T-I15）：`cargo test --workspace --locked` → **215 passed / 0 failed / 1 ignored**（`07-baseline-test.log`）。
- 应用 T-I15 后：`cargo test --workspace --locked` → **277 passed / 0 failed / 1 ignored**（`07-cargo-test.log`），差值为 **+62**，与声明一致。
- 新增测试逐文件 `#[test]` 计数：`dao-substrate` frame 4 + write_gate 4 + closure 3 + forgetting 3 + state 5 + agent 7 = **26**；`dao-memory` p2_terminal 11 + p2_runtime 9 + object_vector 3 + forgetting_admin 8 + p2_gate 5 = **36**；合计 **62**。
- 原有用例删改：T-I15 补丁未修改任何既有 `tests/` 文件，也未在既有 `src/` 中插入/删除 `#[test]`；基线 215 与 +62=277 吻合，无删改迹象。
- 抽查 5 个新测试断言（均已阅读源码）：
  1. `dao-substrate/tests/frame.rs:122-150` `build_frame_asks_on_conflict_and_searches_when_terms_have_no_coverage`：断言冲突→Ask/Conflict 且 openLoops=1；未覆盖词→Search/MemoryMissing、`unknownTerms=["mrr"]`、`NoHandleCoverage`。断言有效。
  2. `dao-substrate/tests/state.rs:143-162` `bounds_retained_loops`：断言上限 1 截断、上限 0 清空。有效但未断言保留哪一条；独立探针已补“保留最新”断言。
  3. `dao-substrate/tests/agent.rs:264-290` `enforces_stop_closure_for_later_pre_steps_of_same_turn`：断言两轮 Enter、turn_stopping 返回 Stop/closed、写入 closure 记录、同 turn step2 Reject、下一 turn Enter。强断言。
  4. `dao-memory/tests/p2_gate.rs:68-113` `p2_defaults_disabled_and_every_p2_surface_returns_memory_disabled`：断言默认关闭、7 个面均为 `Disabled`/字符串 `MEMORY_DISABLED`、状态文件不存在、`maybe_rerank` 原样。有效；未覆盖“已存在状态文件 mtime 不变”，独立探针补齐。
  5. `dao-memory/tests/forgetting_admin.rs:243-278` `requires_explicit_consent_before_forgetting_identity_memory`：断言 AskConsent/requiresConsent、拒绝为 `ConsentRequired` 且无擦除规则、同意后 `purged=Some(1)` 且记忆为 `MEMORY_NOT_FOUND`。强断言。
- 证据：`07-cargo-test.log`、`07-baseline-test.log`。

## 8. 与 T-I23 的叠加风险（只报事实，不裁决顺序）

- T-I23 补丁：`deliveries/T-I23/T-I23-vectors-embedding.patch`，实算 SHA-256 `29a55f72039e42fd8ce65c1454be952751dc93b2df675bc837b5ef11df670f28`（与派单一致）。 【外部历史】
- 在 T-I14 基线（未叠 T-I15）上 `git apply --check`：**exit 0**（T-I15 无关冲突的前置对照）。
- 在当前链（T-I10…T-I14 + T-I15）上 `git apply --check`：**exit 1**，报错文件恰为：
  1. `Cargo.lock:47`
  2. `crates/core/dao-memory/Cargo.toml:10`
  3. `crates/core/dao-memory/src/lib.rs:19`
- 冲突性质（用临时工作树 `git apply --3way` 定性，未改任何交付或验证链）：
  - `Cargo.lock`：**真实文本冲突（UU）**。两方都在 `[[package]] name="dao-memory"` 的 `dependencies` 列表中相邻插入：T-I15 加 `"dao-substrate"`，T-I23 加 `"rustls"`、`"rustls-native-certs"`。其余 T-I23 新增外部包条目与 T-I15 新增 `dao-substrate` 包条目无重叠；合并语义为并集，但需解决该 hunk 标记。
  - `crates/core/dao-memory/Cargo.toml`：**上下文冲突（3way 可自动合入）**。T-I15 修改了 description 行并在 `[dependencies]` 中加 `dao-substrate`；T-I23 的 `[features]` hunk 上下文包含被 T-I15 改动的 description 行，且两方修改同一依赖列表相邻位置。
  - `crates/core/dao-memory/src/lib.rs`：**上下文冲突（3way 可自动合入）**。两方都在同一模块声明块与 `pub use` 导出块相邻插入（T-I15 插入 `forgetting_proposals/idgen/object_vector/p2_*`，T-I23 插入 `alias_vector_index/embedding*/vector_index/wake_semantic`）。
  - `crates/core/dao-memory/src/service.rs`：T-I23 修改，但 **T-I15 未触碰该文件**；3way 直接成功，**无冲突**。
  - 根 `Cargo.toml`：**T-I23 补丁未包含根 `Cargo.toml`**（派单描述“T-I23 也改了根 Cargo.toml”与补丁事实不符；T-I15 才改根 `Cargo.toml` 加 `dao-substrate` 成员）。根 `Cargo.lock` 两方都改，冲突如上。
  - 根 `README.md`、`docs/`：T-I23 改 `docs/rust-rewrite/vectors-embedding.md`（新文件），T-I15 改 `README.md` 与新 `substrate-p2-forgetting.md`，无冲突。
- 证据：`08-ti23-overlay-check.log`、`08-ti23-overlay-3way.log`。本任务未合并、未回退、未替任何一方选择先后顺序；交经理决策。

## 9. 门禁（全部独立复跑，离线）

| 检查 | 退出码 | 结果摘要 | 证据 |
|---|---:|---|---|
| `python3 scripts/check-deps.py` | 0 | workspace 7 成员；edition/rust-version 7/7 OK；direct=3；tier1=16；tier2=31；tier3=16（与 tier1 MATCH）；无 tokio/sqlx/napi；RESULT=PASS | `09-deps.log` |
| `bash scripts/check-unsafe.sh` | 0 | crates_checked=7；forbid 7/7；unsafe token=0；PASS | `09-unsafe.log` |
| `python3 scripts/check-spdx-headers.py` | 0 | scanned_files=121；121/121 首 5 行含 SPDX+版权；PASS | `09-spdx.log` |
| `python3 scripts/check-license-policy.py` | 0 | 38 包表达式允许；Linux/Windows 目标 metadata OK；待用户最终确认标记保留；PASS | `09-license-policy.log` |
| `bash scripts/test-license-policy.sh` | 0 | copyleft 全部拒绝、MIT 正对照通过；PASS | `09-license-policy-negative.log` |
| `cargo deny check advisories bans licenses sources` | 0 | advisories/bans/licenses/sources 均 ok | `09-cargo-deny.log` |
| `cargo audit --no-fetch` | 0 | 本地 advisory-db 1663 条；扫描 Cargo.lock 38 个依赖，无漏洞 | `09-cargo-audit.log` |
| `cargo check --workspace --all-targets --locked` | 0 | 无 warning/error | `07-cargo-check.log` |

- **网络说明**：本沙箱按无网络/离线方式运行（`CARGO_NET_OFFLINE=true`；`cargo audit --no-fetch`；依赖与 advisory-db 来自本地缓存）。未执行在线刷新 advisory DB，因此 audit 反映本地缓存快照；实现代码本身不含网络 I/O（静态 grep 无网络/HTTP/TLS 用法），P2 与遗忘路径均无网络调用。
- 新错误码与越界：无新增稳定码；未实现 T-I23（无 `alias_vector_index/embedding/embedding_http/vector_index/wake_semantic` 模块、无 features 开关、无网络/TLS）与 T-I24（既有 `src/tools.rs` 未改、`registration_deferred_to_t24` 仍 `MEMORY_DISABLED`、无工具注册调用）。补丁内无明显密钥/构建产物。
- 证据：`09-*.log`、`05-boundary-static.log`。

## 10. 差异复核（文档 §4 逐条判断行为等价影响）

判定口径：历史非官方 TS 包快照为历史非官方 TS 包快照 源码与 spec（本任务只读抽取到 `<历史工作区>/work/handoff` 对照，未安装依赖运行 vitest）。

| §4 条目 | Rust 实现 | 是否影响本卡行为等价 | 分级/说明 |
|---|---|---|---|
| 1 JSON 键序 | serde_json Map 按键排序 | **不影响功能** | JSON 对象语义无序；快照/提议/Frame 记录均按键解析；仅原始字节输出/文本 diff 有差异。Info |
| 2 标识生成 SHA 派生 UUID | `idgen.rs` 时间+pid+计数器+线程名 SHA-256 截断为 `8-4-4-4-12` | **不影响规格**；下游若强校验 UUID v4 版本位/不可预测性则有影响 | 形状正确、进程内唯一；非密码学随机、版本位不保证为 4；仅用于 proposal/revision/decision 标识，不作机密。Low |
| 3 `cmp` vs `localeCompare` | 排序调用点用码点 `cmp`（p2_runtime profiles、object_vector facets/knowers/measures、working_memory 相关顺序） | **部分影响排序顺序** | 对混合大小写/变音符/非 ASCII，`localeCompare` 与码点顺序可能不同（如 `"B"` vs `"a"`）；集合、数值、决策不变；参照 spec 数据均为小写 ASCII（实测无 CJK/大写排序断言），故规格用例等价。真实数据排序需知悉。Low |
| 4 P2 快照数值类型 | 时间/计数 `i64`，非整数 JSON 数字报错 | **不影响正常往返**；外部手改含小数时间快照会被拒 | 本仓写出的快照均为整数；参照 `num` 接受任意有限浮点。Low |
| 5 `preview_of` 空白折叠 | `char::is_whitespace` | **不影响常规空白**；零宽/BOM 等极端字符可能不同 | 常规空格/换行等价。Info |
| 6 UTF-16 截断 | `utf16_prefix(159)+…` 不拆代理对 | **BMP/ASCII 完全等价；代理对边界有差异** | 探针：158 个 `a`+`😀` 得 158 `a`+`…`（159 单位）；JS `slice(0,159)` 会保留孤立高代理+`…`。规格 220 个 `x` 用例等价。Low |
| 7 agent middleware 未建模 | `pre_step` 固定推进并返回 Enter/Next，不跑 `next()` 中间件链；先持久化/注入，无“后续中间件非 enter 则回滚”语义 | **规格用例等价；真实宿主接线有影响** | 参照是 `await next()`，若 `decision.kind!=='enter'` 则返回且不注入/不持久化/不写记录；Rust trait 驱动无中间件返回值可表达。属 T-I19 宿主接线范围，需在 T-I19 测试覆盖/桥接。Medium（范围外已知限制） |
| 8 `bound_frame` 截断标记位置 | 标记追加在被截断正文后，极端时总字节可略超 `maxFrameBytes` | **不影响等价（与参照完全一致）** | 已对照参照 `agent.ts:111-115` 同逻辑；属软上限，小 Frame（测试 ≤512 字节）严格满足。Info（契约若要求硬性 ≤maxBytes 则两本体都超） |
| 9 P2 管理面非完整 admin | `P2Gate` 仅覆盖状态/展开/梦/反馈/维护及开关；无完整 `daoMemoryAdmin`（候选/别名/能力/簇等） | **不影响 T-I15 验收面**；跨任务管理面需后续任务 | 另：参照 `index.ts:2033-2048` 在启用且间隔>0 时挂载定时任务、`mountMaintenance` 驱动代谢/遗忘收集；Rust 核心仅提供 `background_timer_enabled()` 与手动 `run_p2_maintenance`，未在核心起线程/定时器（同步无运行时设计），属 T-I19/T-I17 宿主接线；关闭路径无定时器已独立确认。Low（已知/需接线） |
| 10 已擦除分支 | 走账本既有 `LEDGER_PURGE_ALREADY_COMPLETED` | 不影响本卡主流程 | 仅对已 purge 终态重复确认的边缘路径；未新增映射。Info |
| 11 记录 `viewId` | `view-<at:hex>-<seq:hex>` | 不影响规格 | 参照 `randomUUID()`；records 测试只校验版本与结构，viewId 用于 trace 关联（形状不同但唯一可追溯）。Info |
| 12 Windows 未实测 | Linux x64 only | 未覆盖项 | 见 §12。Info |
| 13 许可证清单 | 沿用 T-L03 白名单 | 门禁通过，最终清单待用户确认 | 见 §9。Info |

额外静态观察（文档 §4 未列，均非阻断）：
- `state.rs` 解析 `openLoop.createdAt` 用 `as_f64` 后 `as i64` 截断；参照保留任意有限 number。正常写入均为整数毫秒；仅外部手改小数时间戳时行为略有差异（Info）。
- 配置 clamp（如 `p2MaxMemories.max(1)`、权重 clamp）为防御性范围处理；与参照 schema 校验的拒绝语义可能不同，属 T-I16 配置加载接口既有验收范围，本卡配置读取默认值与字段映射已核对一致（Info）。

## 11. 发现分级汇总

| 编号 | 级别 | 发现 | 所属 | 处置建议 |
|---|---|---|---|---|
| F-01 | 中（跨任务集成，非本卡实现缺陷） | T-I23 补丁无法在当前链（含 T-I15）直接 `git apply --check`：Cargo.lock、dao-memory/Cargo.toml、dao-memory/src/lib.rs 3 文件冲突；3way 仅 Cargo.lock 真冲突；根本原因是并行修改同一依赖/模块列表 | T-I15/T-I23 叠加 | 交经理决定合并顺序或指定手工解冲突责任人；本任务不修不裁 |
| F-02 | 低 | `cmp` 替代 `localeCompare`：混合大小写/非 ASCII 时排序结果可能不同（集合/数值/决策不变） | T-I15 p2_runtime/object_vector | 已披露；真实数据差分时注意，必要时后续统一排序口径 |
| F-03 | 低 | 代理对边界 UTF-16 截断：Rust 输出 158 码元+`…`，参照 JS 为 159 含孤立高代理 | T-I15 forgetting_proposals | 已披露；Rust 侧避免非法 Unicode 的合理取舍；若需严格 159 码元需设计替代语义 |
| F-04 | 低/中（范围外限制） | agent 中间件链未建模：pre_step 不执行 next() 的非 enter 分支，先持久化/注入；参照会在非 enter 时不注入不持久化 | T-I15 agent.rs / T-I19 接线 | 已披露；T-I19 接入宿主时必须验证并补齐中间件语义 |
| F-05 | 低 | P2 自动定时维护/代谢/遗忘收集调度未在核心实现，仅暴露标志与手动入口 | T-I15 核心 / T-I19·T-I17 接线 | 确认由宿主适配层按 `background_timer_enabled`/间隔接线；关闭路径已确认无定时器 |
| F-06 | 信息 | 文档 §4 其余差异（JSON 键序、SHA UUID、整数快照、空白折叠、bound_frame 标记、admin 子集、viewId、Windows）与额外小差异（createdAt 小数截断、配置 clamp） | T-I15 | 已知/已披露；不阻断本卡规格等价 |

**无阻断项。** 未发现：交付清单不自洽/旧哈希残留、补丁不干净、越界实现 T-I23/T-I24、unsafe/依赖/许可证违规、P2 关闭路径触碰状态文件或起线程/定时器、损坏状态静默重置、遗忘提议写正文或绕过同意、测试删改/虚报。

## 12. 未覆盖项与限制

1. **Windows**：未构建/运行/文件原子替换（rename）语义未实测（归 T-V30）。
2. **真实 DSH 宿主**：Cordis/DSH 的 `agent/pre-step`、`agent/turn-stopping`、plugin record 写盘、P2 定时任务与遗忘代谢维护的真实接线未验证（归 T-I17/T-I19 及后续验证）；本报告仅验证宿主无关 trait/API 行为。
3. **真实夹具**：未使用真实用户数据/真实嵌入/真实账本持久化文件；合成数据与内存账本。
4. **TS 基线实时差分**：已只读对照历史非官方 TS 包快照参照源码与 6+4 个 spec 的断言；未安装依赖运行 vitest/Node 测试（离线环境），因此是静态对照+独立 Rust 探针，不是双跑差分。
5. **在线审计**：`cargo audit --no-fetch` 使用本地 advisory-db 快照，未在线更新漏洞库。
6. **T-I23 叠加后的整体编译/测试**：按派单只做 `git apply --check` 与 3way 定性，未擅自合并运行组合测试。

## 13. 证据索引

| 文件 | 内容 |
|---|---|
| `verification/T-V15-evidence/01-manifest-check.log` | FILES.tsv/SHA256SUMS 逐行复算（17/17 OK，BAD_ROWS=0） 【外部历史】 |
| `verification/T-V15-evidence/01-env-versions.txt` | 实际工具链版本与环境 【外部历史】 |
| `verification/T-V15-evidence/02-clean-apply.log` | T-I15 check/apply/reverse/reapply 原始输出 【外部历史】 |
| `verification/T-V15-evidence/02-tree-hash-compare.log` | 与实现方 clean-tree-sha256 153/153 比对 【外部历史】 |
| `verification/T-V15-evidence/03-substrate-probe.log` | 独立 substrate 探针（3 tests passed） 【外部历史】 |
| `verification/T-V15-evidence/04-memory-probe.log` | 独立 dao-memory/P2/遗忘探针（3 tests passed） 【外部历史】 |
| `verification/T-V15-evidence/05-boundary-static.log` | 纯函数/线程/网络/边界静态检查 【外部历史】 |
| `verification/T-V15-evidence/07-cargo-check.log` | workspace all-targets check exit 0 【外部历史】 |
| `verification/T-V15-evidence/07-cargo-test.log` | 全量测试 277/0/1 【外部历史】 |
| `verification/T-V15-evidence/07-baseline-test.log` | 基线测试 215/0/1 【外部历史】 |
| `verification/T-V15-evidence/08-ti23-overlay-check.log` | T-I23 直接 check/冲突文件/根 Cargo.toml 事实 【外部历史】 |
| `verification/T-V15-evidence/08-ti23-overlay-3way.log` | T-I23 3way 定性输出 【外部历史】 |
| `verification/T-V15-evidence/09-deps.log` / `09-unsafe.log` / `09-spdx.log` / `09-license-policy.log` / `09-license-policy-negative.log` / `09-cargo-deny.log` / `09-cargo-audit.log` | 门禁原始输出 【外部历史】 |
| `verification/T-V15-evidence/probes/{substrate,memory}_t15_probe.rs` | 独立探针源码（仅临时工作树运行，不修改交付物） 【外部历史】 |

> 说明：取件的逐行清单复算见 `01-manifest-check.log`（17/17 受清单文件大小+SHA-256 与两份清单逐一相等、无缺失/多余）；与共享盘 `diff -rq` 会话内实测 exit 0。

## 14. 下一步（建议，本任务不修改任何交付物）

1. 经理就 **F-01 / T-I23 叠加冲突** 决定合并顺序或指定解冲突责任人；在最终顺序确定后重跑对应验证（尤其是 T-V23 与联合门禁）。
2. 对 F-04（agent 中间件语义）与 F-05（P2 定时/代谢接线）在 T-I19/T-I17 任务中明确验收点并补宿主测试。
3. F-02/F-03 为已披露低风险差异；若产品要求跨语言排序/截断字节级一致，可在后续裁定中统一口径。

[Context: 约 78% 使用率；已完成验证与报告，证据已归档。建议压缩上下文：本报告与证据目录已落盘，后续仅需保留结论、F-01 冲突事实与待决策项；无需保留大段源码与日志上下文。]
