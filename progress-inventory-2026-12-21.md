# DSH-DAO 进展盘点（只读审计，2026-12-21）

> 审计对象：`tansuo12/DSH-aixue-memory`（GitHub）
> 审计方式：独立完整只读克隆（`/tmp/dsh-audit`）+ GitHub API / PR / Actions 原始日志；未修改、未提交、未推送任何分支，未新建 PR。
> 当前 `main`：`cc336336d8bcb0636edce60260898868243b2b6e`（`cc33633`，2026-12-20 21:36 +0800，11 个提交）。
> 说明：本报告数字均取自本次可查的 commit、分支、PR 与 CI 原始日志；文档中与当前事实不一致的旧数字在 §4 单列，不直接转述。

---

## 1. 结论

1. **`main` 基线可确认**：8 个 workspace crate / 68 包；最新 `main` CI run `50633455038` **success**，原始日志实测 **74 suites / 519 passed / 0 failed / 1 ignored**；依赖预算、unsafe（8/8）、SPDX（187/187）、许可证策略与负向证明、`cargo-deny`、`cargo-audit` 全部通过。核心 Rust 底座（账本、冷检索、配置、基底/P2、记忆核心、工具、MCP、sidecar IPC、独立形态、迁移工具）已合并并在 `main` 上通过 Linux CI。
2. **适配线与后续工作尚未进入 `main`**：PR #1（文档/配置）、#2（T-I19 插件适配薄层）、#3（T-I20 UI 宿主契约）均 **OPEN、可合并、PR 事件 CI 已成功**；PR #4（T-L05 发布门备料，纯文档）与 `trae/agent-i21-dual-form`（T-I21 双形态联调）**CI 未实际执行**，原因是 GitHub Actions 账户计费/额度限制导致 job 未启动（`steps=0`，注解原文见 §4.1），不是代码测试失败。
3. **硬阻塞是 CI 计费而非代码**：14:50 之后的 push 事件运行及 PR #4、T-I21 的运行全部以 “The job was not started because recent account payments have failed or your spending limit needs to be increased” 失败；在恢复前，PR #4、T-I21 无法取得 CI 证据，合并后 `main` 也无法重新跑门禁。
4. **适配线 = `crates/adapters` 工作线（T-I17 → T-I19 → T-I20 → T-I21）**：仓库没有字面词「适配线」。T-I17（协议 + sidecar 运行时）已在 `main`；T-I19/T-I20 已在分支实现并有绿色 CI 但未合并；T-I21 已在集成分支合入两者并产出联调报告，但未开 PR、无 CI 实跑，且有两个未决能力缺口（无跨进程 UI 本地 RPC；写入仅入队 pending ingest）。
5. **对外口径出现一处重要漂移**：GitHub API 当前返回仓库 `visibility=public`（创建于 2026-12-20T11:17:05Z），而 `main` 文档、PR #1/#3/#4 与裁定 G18-07 均写「当前为私有仓库、公开时点待定」，且发布门/用户实测尚未通过。**需要用户立即确认是否有意公开**。
6. **没有用户实测**：Windows x64、Node ≥24.9、真实 DSH 宿主/Cordis TS 壳、React UI/locale/6 spec、真实旧数据迁移均未执行；按团队规则，当前任何部分都不能表述为「经用户实测可用」。

---

## 2. 范围与任务

### 2.1 盘点范围与方法

- 只读检查 `origin/main`、全部 12 条非 main 远端分支、4 个开放 PR、GitHub Actions 运行记录与原始日志、仓库内 `docs/` / `governance/` / `verification/` 文档。
- 独立 CI 日志核验（非引用文档）：`main` run `50633455038`；PR #1 run `50634803754`；PR #2 run `50639895570`；PR #3 run `50641611448`；失败运行逐一拉取 check-run 注解确认根因。
- 工作区仓库原本已检出 `cc33633`；完整历史与分支检视在 `/tmp/dsh-audit` 的独立克隆中完成，未改动工作区仓库任何分支/提交。

### 2.2 问题一：还有哪些任务需要继续完善

#### A. 待合并 PR（全部 OPEN，均无 review/审批）

| PR | 分支 / Head | 相对 `main` 实际差异 | CI 事实（独立核验） | 合并状态 | 说明 |
|---|---|---|---|---|---|
| [#1](https://github.com/tansuo12/DSH-aixue-memory/pull/1) | `trae/agent-g18r-fix` @ `f6aca68` | 13 个 `.md`，+88/-43，1 提交 | PR 运行 `50634803754` success：74/519，8 成员/68 包/187 SPDX | `CLEAN` / `MERGEABLE` | T-G18R/G18G 文档与配置收口；相对当前 `main` 只剩最后 1 个文档提交 |
| [#2](https://github.com/tansuo12/DSH-aixue-memory/pull/2) | `trae/agent-i19-plugin-adapter` @ `dae3649` | 14 文件，+4008/-0 | PR 运行 `50639895570` success：79 suites / 559 passed；8 成员/68 包/199 SPDX；`cargo-deny`/`cargo-audit` 通过 | `UNSTABLE` / `MERGEABLE` | T-I19 DSH 插件适配薄层。`UNSTABLE` 仅因同一提交的 push 运行被计费拦截失败，PR 运行本身成功 |
| [#3](https://github.com/tansuo12/DSH-aixue-memory/pull/3) | `trae/agent-i20-ui-host` @ `883ec02` | 21 文件，+6722/-49 | PR 运行 `50641611448` success：79 suites / 568 passed；9 成员/69 包/201 SPDX；`cargo-deny`/`cargo-audit` 通过 | `UNSTABLE` / `MERGEABLE` | T-I20 Rust 侧 UI 宿主契约（新增 `dao-ui-host`）。同上，push 运行被计费拦截 |
| [#4](https://github.com/tansuo12/DSH-aixue-memory/pull/4) | `trae/agent-release-gate` @ `567b813` | 1 文件 `docs/deliveries/T-L05/release-gate-prep.md`，+343 | **无实际 CI 执行**：push/PR 共 4 次运行全部因计费未启动（`steps=0`） | `UNSTABLE` / `MERGEABLE` | T-L05 发布门备料，纯文档；文档内含过时事实（见 §4.3） |

建议合并顺序（PR #4 文档自身建议）：**#1 → #2 → #3**，每次合并后确认 `main` CI success；T-I21 在三次合并后单独开 PR（§2.2.B）。

#### B. 已推送但未开 PR 的分支

| 分支 / Head | 状态 | 内容与证据 | 待办 |
|---|---|---|---|
| `trae/agent-i21-dual-form` @ `1f9fbcd` | 未开 PR、未合并；相对 `main` 36 文件 +11025/-49；分支自有提交 13 个（含 2 个 merge；总可达提交 24） | 以 `--no-ff` 合入 T-I19 `dae3649` 与 T-I20 `883ec02`，新增 `T-I21-integration-report.md`；报告自检 **84 suites / 608 passed / 0 failed / 1 ignored**、9 成员/69 包/16 边、SPDX 213/213 | **CI 两次运行均因计费未启动**（`50643870969`、`50644764337`），84/608 目前只是实现者自检数字；按备料文档应在 #1–#3 合并后单独开 PR 并跑远端 CI；处理 OBS-I21-01/02 |
| `trae/agent-93822c03671c96fc` @ `53060dc` | 未开 PR、未合并；相对 `main` 70 文件 +5065（均为验证/证据文档） | 含 T-G18V/T-G18R 终验报告、T-I19 独立验证报告（`dae3649`，**PASS**）、T-I20 独立验证报告（针对 `1775dd1`，**FAIL**：未使用依赖告警 + 范围缺口） | 该分支 CI run `50640236852` success；T-I20 后续修复提交（`a50aba5`→`883ec02`）不在该验证分支内，最终 tip 的独立验证报告不在仓库内，需补档/复验 |
| `trae/agent-4b1b6e0bee5dec50` @ `06d6f1c`、`trae/agent-Fel7W2` @ `a67e91c`、`trae/agent-bd0dec1008501816` @ `90c622a`、`trae/agent-dfb1bbdcad79679a` @ `78a681f` | 历史 T-G18V 分支，未合并、未开 PR | 分别承载 G18 文档修复、T-G18 治理快照、T-I19/T-I20 差距分析（`90c622a` 的 `I19-T-I20-gap-analysis.md` 不在 `main`） | 历史遗留；确认无独有内容后可清理，避免分支列表误导 |
| `trae/agent-61e78bd887d91342`、`trae/agent-a62addb063908772` @ `6be4456` | 停在旧 `main` 基线 | 无独有提交 | 可删除 |

#### C. 未完成任务项（按工作线）

| 工作线 | 未完成项 | 证据/出处 | 性质 |
|---|---|---|---|
| T-I19 适配 | 真实 DSH 宿主 / Cordis TS 壳（`apply`/`dispose`、`ctx.tools.register`、`sessionQuery`、`agent/pre-step`）未实现未实测；TCP 路径缺真实集成用例；P2 维护执行器依赖宿主注入；管理面写路径/固定中文串不在 T-I19 | PR #2 报告 §6、验证报告（`53060dc`） | 范围缺口 / 后续任务 |
| T-I20 UI 宿主 | TS Host Remote 30 方法桥、React UI 五标签/设置页、locale（panel 162/8 语言、settings 156/2 语言）、6 spec 118 用例、独立形态最小客户端与本地 RPC 未交付；`backfillAliases` 真实 LLM completion 未接；`tags()` 同数排序为 Rust 字典序近似 `localeCompare`；`DEC-09 contentHash` 跨语言规范化待裁定；若干上限边界/查询截断缺直接边界测试 | PR #3 报告 §6/§8/§9、T-I20 独立验证报告（`53060dc`，针对 `1775dd1`） | 范围缺口 + 待裁定 |
| T-I21 双形态联调 | 无 PR、无 CI 实跑；**OBS-I21-01**：`dao-ui-host` 只有 Rust 库契约，无跨进程本地 RPC 传输暴露 30 方法；**OBS-I21-02**：`write_facet`/`dao_memory_remember` 只产生 `pending` ingest 行，无处理器提升为候选根，standalone 写入→UI 候选列表未闭环 | T-I21 报告 §1/§5/§6 | 能力缺口 / 观察项 |
| 发布与验收 | T-L04 用户实测 U-1～U-6 全部 `NOT_RUN`：Windows x64、Node ≥24.9、真实 DSH 宿主、真实旧数据迁移（L2-受限，仅合成夹具）、独立形态/MCP 用户环境冒烟、用户确认可用；许可证白名单/拒绝族待用户最终确认；all-features 528 为静态推导未实测；签字本轮 N/A（G18-13） | `docs/deliveries/T-L04/release-checklist.md` §4/§8、PR #4 文档 §4/§5 | 发布门阻塞 |
| 证据归档 | 仓库内 `verification/` 无 T-V19/T-V20/T-V21 报告，`governance/` 无 T-I19G/T-I20G/T-I21G 报告；T-I20 最终 tip `883ec02`、T-I21 的独立验证/治理 PASS 目前只见于 PR/备料文档自述（外部归档），仓库内无法复核 | `verification/`、`governance/` 文件清单；PR #3/#4 正文 | 证据完整性待收口 |
| 文档与仓库治理 | PR #4 文档与事实漂移（见 §4.3）；`F-07`（`license-provenance.md` 仍写旧 T-L03 v3 哈希，Low）；`T-L05` 任务号被两套不同交付复用；`main` 无分支保护、无 ruleset；仓库实际 public 与「私有」口径冲突 | 本次 API / git 检查、T-VL01R 报告 §5 | 非阻塞，但需清理 |

#### D. 阻塞项分级

**硬阻塞（不解决无法推进合并/验收）**

1. **GitHub Actions 计费/额度限制**：新 job 无法启动。直接阻塞 PR #4、T-I21 的 CI 证据，以及合并后 `main` 的 CI 复跑。需用户处理账户 Billing & plans / spending limit。
2. **用户合并决策与执行**：仓库冻结中，PR #1–#4 均由用户合并；T-I21 须在 #1–#3 合并后单独开 PR（需用户解除冻结或授权开 PR）。
3. **OBS-I21-01 / OBS-I21-02**：跨进程 UI 本地 RPC 缺失、ingest 未提升候选根；不解决则「双形态/UI 联调闭环」「写入→候选可见」不能宣称完成。
4. **完整 T-I20 范围未交付**：TS Host Remote / React UI / locale / 6 spec / 独立客户端不在仓库，需用户裁定是拆分为后续任务还是重新定界（GAP-T-I20-01 / DEC-04）。
5. **用户实测全部未做**：Windows、Node、真实 DSH 宿主、真实旧数据、用户可用性确认是发布门硬条件。
6. **仓库可见性与发布门冲突**：当前实际 public，但文档/裁定仍为 private 且公开前三道门未完成；需用户确认是否立即切回私有或补走公开门禁。

**非阻塞（可随合并/后续任务收口）**

- DEC-09 `contentHash` 跨语言规范化裁定；`tags()` localeCompare 等价；T-I20 上限边界测试。
- T-I20 最终 tip 与 T-I21 的独立验证/治理报告补档或复验。
- 文档漂移（CI run id、私有口径、CI queued、提交数口径、T-L05 任务号复用）、历史分支清理、`main` 分支保护。

---

### 2.3 问题二：主要功能目前开发到什么程度

> 状态口径：**已完成（main）**＝代码已合入 `main` 且当前 `main` 的 Linux CI 实跑通过；**已实现待合并**＝分支/PR 上完成并有独立 CI 实跑证据但未入 `main`；**部分完成**＝有实现但存在未测/未闭环部分；**未开始/外部依赖**＝本仓库无实现。所有「已完成」均不等于用户实测可用。

| 功能线 / 模块 | 代码位置 | 状态 | 事实与证据 |
|---|---|---|---|
| SQLite 账本、outbox、擦除（mark/rollback/purge）、单写者锁、治理 | `crates/core/dao-core/src/ledger` | **已完成（main）** | 已合并；`main` CI 通过；`verification/` 与 `governance/` 有 T-V11/T-V22/T-G10 记录；SECURITY.md 披露明文落盘/无静态加密 |
| 冷检索（SQLite 投影、分词、BM25、Session 证据哈希、评审队列） | `crates/core/dao-core/src/cold` | **已完成（main）** | 已合并；`main` CI 通过；`docs/rust-rewrite/cold-index.md` |
| 一次性迁移引擎与 CLI（dry-run/备份/verify/回滚/反向导出/status） | `dao-core/src/migration`、`crates/bins/dao-migrate` | **部分完成** | 代码已入 `main` 且 CI 通过；仅用合成夹具验证，**真实旧数据夹具缺失，真实迁移/等价结论 L2-受限** |
| 配置体系（严格 JSON、schema/默认值/校验、`configVersion` 迁移、strategy/embedding、persona/skill、13 扩展点） | `crates/core/dao-config` | **已完成（main）** | 已合并；`main` CI 通过（dao-config 8 suites/54 passed）；`docs/deliveries/T-V16R` 复审记录在库 |
| 基底（Frame/四维/写门/闭合/遗忘规划/AgentState open loops/agent 模式） | `crates/core/dao-substrate` | **已完成（main）** | 已合并；`main` CI 通过；`verification/T-V15-substrate-p2-verify.md` 总体 PASS（含已披露限制） |
| 记忆核心（唤醒/召回、别名去重、工作记忆/摘要、上下文装配、冷块、遥测、遗忘提议） | `crates/core/dao-memory` | **已完成（main）** | 已合并；`main` CI 通过（dao-memory 18 suites/196 passed） |
| P2（默认关闭、终端/运行时/工具/门控） | `dao-memory` + `dao-substrate` | **已完成（main）** | 已合并；默认关闭行为有测试；P2 后台维护执行器仍需宿主注入（适配层仅做调度） |
| 向量/别名向量/对象向量与 embedding | `dao-memory`（`vector_index`、`alias_vector_index`、`object_vector`、`embedding*`） | **部分完成** | 代码已入 `main`，默认特性 CI 通过；`embedding` 为可选 feature，CI 仅默认特性（all-features 528 为静态推导，未由 CI 实测）；真实外部 embedding Provider、`wakeSemantic` 端到端未实测 |
| 12 个模型工具注册与处理器、能力守卫 | `dao-memory`（`tool_registry`、`tool_handlers`、`p2_tools`） | **已完成（main）** | 已合并；`main` CI 通过；`verification/T-V24-tools-verify.md` PASS |
| MCP 六工具服务（stdio、协议版本协商） | `dao-memory/src/mcp`、`dao-mcp` 二进制 | **已完成（main）** | 已合并；`main` CI 通过；`verification/T-V25-mcp-verify.md` 初判 FAIL 后复审 PASS（F-01/F-02 关闭） |
| Sidecar IPC 协议（JSON-RPC 1.0、有界帧、能力 token、随机源） | `crates/adapters/dao-ipc-protocol` | **已完成（main）** | 已合并；`main` CI 通过；22 个 sidecar 方法、4 个 ADR 入口 |
| Sidecar 运行时（UDS 主用、回环 TCP+令牌回退、单实例锁、鉴权、优雅停止） | `crates/adapters/dao-plugin-sidecar` | **已完成（main）** | 已合并；`main` CI 通过（6 suites/36 passed）；`verification/T-V17-sidecar-verify.md` PASS |
| 独立形态（CLI、配置校验、self-check、serve、MCP、本地 RPC） | `crates/bins/dao-standalone` | **已完成（main）** | 已合并；`main` CI 通过（3 suites/6 passed）；`verification/T-V18-standalone-verify.md` PASS；不含真实宿主集成 |
| T-I19 插件适配薄层（生命周期、监督/重启、配置桥、召回让出、降级、Remote 桥 18/22 方法、12 工具宿主接线、P2 定时器） | 分支 `dao-plugin-sidecar/src/adapter/` | **已实现待合并** | PR #2 `dae3649`；PR CI 79/559 通过；独立验证报告（`53060dc` 分支）对 `dae3649` 判 PASS；**未入 main** |
| T-I20 UI 宿主契约与管理面（30 方法、47 wire 类型、版本化 RPC/协商、双层信封、5 条固定中文串、4 配置键/9 上限/4 本地码） | 分支 `crates/adapters/dao-ui-host` | **已实现待合并** | PR #3 `883ec02`；PR CI 79/568 通过；**未入 main**；最终 tip 的独立验证 PASS 仅在 PR 自述，仓库内验证报告只覆盖旧 tip `1775dd1`（FAIL） |
| T-I21 双形态联调 | 分支 `trae/agent-i21-dual-form` | **部分完成 / 未验证** | 合入 T-I19+T-I20 并产出联调报告；实现者自检 84/608；无 PR、无 CI 实跑；OBS-I21-01/02 未闭环 |
| TS Host Remote / React UI / locale / 6 spec / 独立形态最小客户端与跨进程本地 RPC | 本仓库无 `.ts/.tsx/.js/package.json` | **未开始（外部依赖）** | T-I20 报告 §8、T-I21 报告 §5；需用户裁定归属与验收 |
| 真实 DSH 宿主 / Cordis TS 壳集成 | 仅 Rust 宿主无关门面 | **未开始 / 未实测** | 官方基线已固定为 `deepseek-ai/deepseek-harness @ 9e7a095…`（`dsh-v0.3.0-rc.4`），但未挂载宿主 |
| Windows x64 / Node ≥24.9 适配 | 仅清单与文档 | **未开始 / 未实测** | CI 仅 `ubuntu-latest`；Windows 不纳入 CI |
| 许可与发布门（T-L01–L05） | `LICENSE`、`NOTICE`、`licenses/`、`SECURITY.md`、`docs/deliveries/T-L04` | **部分完成** | 许可文件、SPDX/依赖/安全门禁在 `main` 通过；T-L05 发布门备料在 PR #4 未合并且无 CI；用户实测、白名单最终确认、公开门未完成 |

---

### 2.4 问题三：适配线现在怎么样

#### 适配线指什么

仓库内**没有字面词「适配线」**。按目录与任务链，它对应 **`crates/adapters` 适配层工作线**，即把 Rust 记忆核心接到宿主与 UI 的适配面：

- **T-I17（基础适配/协议，已入 main）**：`dao-ipc-protocol`（版本化 JSON-RPC、有界帧、能力 token）+ `dao-plugin-sidecar`（DSH 插件形态 sidecar 运行时）。
- **T-I19（DSH 插件适配薄层，PR #2 未合并）**：在 `dao-plugin-sidecar` 新增宿主无关 `adapter` 模块。
- **T-I20（UI 宿主契约与管理面，PR #3 未合并）**：新增 `dao-ui-host` crate。
- **T-I21（双形态联调，分支未开 PR）**：合并 T-I19+T-I20，验证 sidecar + standalone 两种形态。
- **官方宿主工具链适配**：`docs/rust-rewrite/dsh-official-baseline.md` 已把参照面固定为官方 `deepseek-ai/deepseek-harness @ 9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（`dsh-v0.3.0-rc.4`）的 UI/MCP 面；9 个历史 TS 包已定性为「历史非官方 TS 包快照」，不再作为官方参照。**但本仓库没有任何 TS/Node/pnpm 代码或宿主工具链适配实现**，这部分仍停留在参照基线文档层。

#### 当前进展

| 阶段 | 状态 | 覆盖内容 | 验证状态 |
|---|---|---|---|
| T-I17 协议 + sidecar | **已合并（main）** | 协议 1.0、22 方法、4 个 ADR 入口、UDS + 回环 TCP 令牌、单实例/单写者、优雅停止、客户端 | `main` CI 通过；T-V17 PASS |
| T-I19 插件适配薄层 | **已实现，待合并（PR #2）** | `PluginAdapter` 门面；Cordis 风格生命周期（Created/Starting/Running/Yielding/Degraded/Stopping/Stopped/Failed）；sidecar 启动/监督/退避重启/耗尽降级/孤儿回收；4 配置键严格 JSON 桥与 `0600`；召回让出/恢复；版本化 Remote 桥（18/22 业务方法，UI 方法本地拒绝）；12 工具宿主接线与门控；P2 后台定时器 | PR CI `50639895570` success（79/559）；独立验证报告在 `53060dc` 分支判 PASS；未入 main |
| T-I20 UI 宿主契约 | **已实现，待合并（PR #3）** | 新增 `dao-ui-host`：30 个 UI 方法、47 个 wire 类型、版本化 RPC 字段与协商（`protocolVersion`/`apiVersion`）、双层信封、5 条固定中文串、4 配置键/9 上限、4 个 UI 本地码 | PR CI `50641611448` success（79/568，9 成员/69 包/201 SPDX）；最终 tip 独立验证未在仓库留档 |
| T-I21 双形态联调 | **已实现，未开 PR、CI 未跑** | 集成分支合并 T-I19+T-I20；联调报告覆盖 sidecar 直接生命周期、standalone serve + UiHost、PluginAdapter 对真实 sidecar、配置门、重启/强杀/降级；报告自检 84/608、0 warning、SPDX 213/213 | CI 两次均因计费未启动；报告自述为「实现者自检/联调记录，非独立验证结论」 |
| 宿主工具链（Node/TS/Cordis/React） | **未开始 / 外部依赖** | 仅固定官方基线坐标与 UI/MCP 参照面 | 无 Node/TS 代码、无 package.json、无宿主实测 |

#### 已覆盖 vs 未覆盖

**已覆盖（代码与测试层面）**

- Rust 侧宿主无关适配核心：生命周期状态机、sidecar 监督与重启、降级/恢复、召回让出、配置桥（4 键默认 20/500/20/5、严格 JSON、`0600`）、Remote 桥 18 个业务方法、12 工具宿主门控与能力守卫、P2 定时调度。
- Rust 侧 UI 管理面：30 方法/47 类型/双层信封/固定中文串/版本协商；独立验证报告核对过 30 方法、47 类型、5 中文串、配置与错误码（针对 `1775dd1`，后续修复提交 `a50aba5`→`883ec02` 已补未使用依赖、版本化 RPC、死代码清理）。
- Linux x64 上两种形态的可执行体级联调（sidecar、standalone serve、真实账本/向量/P2 落盘、单写者锁、强杀恢复、降级）。

**未覆盖（不能宣称完成/可用）**

- 真实 DSH 宿主与 Cordis/TS 壳：`apply/dispose`、`ctx.tools.register`、`sessionQuery`、`agent/pre-step` 均未接真实宿主。
- TS Host Remote（`daoMemoryPanel` 30 方法桥）、React UI 五标签/设置页、locale（162/156 key，8/2 语言）、6 个 spec 118 用例。
- 独立形态最小客户端与跨进程本地 RPC：`dao-ui-host` 目前只有 Rust 库契约，**没有把 30 方法经本地 RPC 暴露的传输层**（OBS-I21-01 / GAP-T-I20-01）。
- 写入闭环：`write_facet` / `dao_memory_remember` 只写 `pending` ingest 行，无 ingest 处理器提升为候选根（OBS-I21-02）；T-I21 联调的 confirm/reject 使用预置候选夹具。
- 真实 embedding Provider、`wakeSemantic` 语义检索端到端；`backfillAliases` 真实 LLM completion（联调用固定 JSON 夹具）。
- P2 后台维护执行器真实运行（当前由宿主注入）；TCP 路径的适配层真实集成用例。
- Windows x64、Node ≥24.9、真实旧数据迁移、独立第三方安全审计。

---

## 3. 交付物

- 本报告：[progress-inventory-2026-12-21.md](computer:///workspace/DSH-aixue-memory-xv5gox5q/progress-inventory-2026-12-21.md)（工作区新增未跟踪文件，未提交、未推送）。
- 除本报告外，未修改仓库任何文件、分支、PR 或远端状态。

---

## 4. 验证证据

### 4.1 CI 原始运行核验

| 对象 | 提交 | 运行 | 事件 | 结论 | 原始日志核验 |
|---|---|---|---|---|---|
| `main` | `cc33633` | `50633455038` | push | **success** | 74 suites / 519 passed / 0 failed / 1 ignored；workspace 8；68 包（8+60）；SPDX 187/187；unsafe 8/8；`cargo-deny`/`cargo-audit` 通过 |
| PR #1 | `f6aca68` | `50634803754` | pull_request | **success** | 74 / 519 / 0 / 1；8 成员 / 68 包；SPDX 187；全部步骤 success |
| PR #2 | `dae3649` | `50639895570` | pull_request | **success** | 79 / 559 / 0 / 1；8 成员 / 68 包；SPDX 199；`cargo-deny` gathered 43；全部步骤 success |
| PR #3 | `883ec02` | `50641611448` | pull_request | **success** | 79 / 568 / 0 / 1；9 成员 / 69 包；SPDX 201；`cargo-deny` gathered 44；全部步骤 success |
| PR #4 | `567b813` | `50646131139` / `50646127628` | PR / push | failure（未启动） | `steps=0`、`runner_name=""`；注解：账户付款失败或 spending limit 需提高 |
| T-I21 | `1f9fbcd` | `50644764337` | push | failure（未启动） | 同上，`steps=0`；前序提交 `fcca3ea` 运行 `50643870969` 同样 |
| 历史 push 运行（PR #2/#3 的 push 事件等） | — | `50639891645`、`50640458803` 等 | push | failure（未启动） | 注解均为计费/额度限制，非测试失败 |
| 验证证据分支 | `53060dc` | `50640236852` | push | success | 16 步全部 success |

补充：`main` 最新成功运行的唯一注解是 `actions/checkout@v4` 的 Node 20 弃用警告，不是构建/测试告警；日志中 `cargo check` 无编译 warning（出现的 `warning:` 行是 rustup toolchain 覆盖与 Cargo.lock 中 yanked 包提示）。

### 4.2 合并与验证状态总表

| 对象 | 已合并 | 代码在 main | CI 实跑通过 | 独立验证在仓库内可查 | 用户实测 |
|---|---|---|---|---|---|
| main 基线（T-I10–T-I18、T-I22–T-I25、T-L01–L04 等） | 是 | 是 | 是（74/519） | 部分（T-V15/17/18/24/25/VL01 等） | 否 |
| PR #1 T-G18R | 否 | 否（仅文档） | 是 | 历史报告在 `53060dc` 分支 | 否 |
| PR #2 T-I19 | 否 | 否 | 是（79/559） | 是（`53060dc` 分支对 `dae3649` 判 PASS） | 否 |
| PR #3 T-I20 | 否 | 否 | 是（79/568） | **否**（仓库内仅旧 tip `1775dd1` 的 FAIL 报告） | 否 |
| T-I21 分支 | 否 | 否 | **否**（计费未启动） | **否**（仅 PR/备料文档自述 PASS） | 否 |
| PR #4 T-L05 | 否 | 否（仅文档） | **否**（计费未启动） | 不适用 | 否 |

### 4.3 文档与当前事实的差异（不转述旧数字）

| 文档说法 | 本次实测事实 | 影响 |
|---|---|---|
| PR #4 / T-L04 / T-G18R：「当前为私有仓库」 | GitHub API `visibility=public`、`private=false` | 与 G18-07 及公开门禁冲突，需用户确认 |
| PR #4 表格：`main cc33633` 对应 CI run `50618365638` | `50618365638` 对应 `main 6be4456`；`cc33633` 对应 `50633455038`（success） | 合并 PR #4 前应更正，避免证据指针错配 |
| PR #4：「PR #3 的 CI queued」 | PR #3 的 PR 事件运行 `50641611448` 已 success；其 push 运行因计费失败 | 口径过时 |
| T-I21 报告 / PR #4：「24 提交」 | 分支自有提交 13（含 2 merge）；总可达提交 24 | 口径需注明是总可达数 |
| T-L04 冻结记录：`main 6be4456`、run `50618365638` | 作为历史冻结快照仍成立；当前 `main` 已前进到 `cc33633` | 不应把冻结数字当作当前 `main` 数字 |
| PR #3：「独立终验 PASS、治理 0 阻塞」 | 仓库内可查的 T-I20 验证报告只针对 `1775dd1` 且为 FAIL；`883ec02` 只有 CI 通过，独立验证/治理报告未在仓库 | 证据链缺一环 |
| T-I21 报告：「治理复核待执行」/ PR #4 称 T-I21 治理 PASS | 提交 `1f9fbcd` 称处理 T-I21G 发现；仓库内无 T-I21G 报告 | 同上，需补档 |
| `T-L05` 任务号 | `main` 上 T-L05 是命名一致性治理报告；PR #4 又以 T-L05 交付发布门备料 | 任务号复用，易造成追溯歧义 |

---

## 5. 风险与未决

| 编号 | 风险 / 未决项 | 级别 | 说明与建议 |
|---|---|---|---|
| R-01 | GitHub Actions 计费/额度限制 | **高（阻塞）** | 14:50 后 job 均未启动；恢复前 PR #4、T-I21 无 CI 证据，合并后 `main` 也无法复跑门禁 |
| R-02 | 仓库实际 public 与「私有/公开门禁未过」口径冲突 | **高** | 需用户确认是否有意公开；若无，按 T-L04 §7 回滚预案切回私有并检查是否已有外部访问/派生 |
| R-03 | 4 个 PR 待用户合并，T-I21 尚未开 PR | **高（流程）** | 冻结期内只能由用户执行；建议顺序 #1→#2→#3，再 T-I21 独立 PR |
| R-04 | OBS-I21-01 无跨进程 UI 本地 RPC | **高（能力）** | 当前 UI 宿主仅是 Rust 库契约，不能宣称独立形态 UI 已闭环 |
| R-05 | OBS-I21-02 写入仅 pending ingest，无候选提升 | **高（能力）** | standalone/sidecar 写入无法在 UI 候选列表闭环；需明确 ingest 处理归属 |
| R-06 | T-I20 完整范围（TS Host Remote/React UI/locale/6 spec/本地 RPC）未交付 | **高（范围）** | 需用户裁定拆分后续任务或重新定界；当前不能标 T-I20 全量完成 |
| R-07 | 用户实测全部 NOT_RUN（Windows/Node/真实宿主/真实旧数据/可用性） | **高（发布门）** | 未经实测不得声称可用；Windows 不纳入 CI |
| R-08 | T-I20 最终 tip 与 T-I21 的独立验证/治理报告不在仓库 | 中 | 建议将验证证据分支 `53060dc` 归档/合并，或对最终 tip 重新独立验证 |
| R-09 | 发布门证据链：T-L05 文档未合并且 CI 未跑；许可证白名单待用户确认；all-features 528 为静态推导 | 中 | 合并 PR #4 前更正漂移；合并后按 T-L05 §3.3 全量复跑 |
| R-10 | DEC-09 `contentHash` 跨语言规范化待裁定；`tags()` localeCompare 近似 | 中 | 需契约裁定；不影响当前 Rust 内部一致，但影响与 TS 侧互操作 |
| R-11 | 真实旧数据迁移 L2-受限，仅合成夹具 | 中 | 需用户提供脱敏真实数据后复验 |
| R-12 | 明文落盘、无静态加密、无审计日志、单写者等既有安全边界 | 中 | SECURITY.md 已披露；依赖用户自保（全盘加密、权限、单写者） |
| R-13 | 文档漂移、历史分支堆积、`main` 无分支保护、GitHub 许可证识别为 `NOASSERTION` | 低-中 | 合并窗口后统一治理；建议对 `main` 加保护规则 |
| R-14 | Cargo.lock 含 yanked 版本（serde 1.0.229 等）提示 | 低 | 当前 `cargo audit`/`deny` 通过；升级依赖时一并处理 |

---

## 6. 下一步

1. **先解阻塞**：用户检查 GitHub Actions Billing & plans / spending limit，恢复 CI job 启动；同时确认仓库 public 是否为预期状态。
2. **按顺序合并**（由用户执行）：PR #1（`f6aca68`，CI 绿）→ PR #2（`dae3649`，PR CI 绿）→ PR #3（`883ec02`，PR CI 绿）；每步合并后等 `main` CI success，并核对实际测试/成员/包/SPDX 数字。
3. **处理 PR #4**：合并前更正「私有」「CI queued」「run 50618365638 对应 cc33633」「T-I21 提交数」等漂移，并在计费恢复后拿到 CI success。
4. **引入 T-I21**：在 #1–#3 合并后基于最新 `main` 整理 `trae/agent-i21-dual-form`，单独开 PR；等远端 CI 实跑 84/608（或按合并后实际输出）success，再按 T-L05 §3.3 全量复跑。
5. **裁定与拆任务**：对 OBS-I21-01（跨进程 UI 本地 RPC）、OBS-I21-02（ingest 提升候选根）、T-I20 的 TS/React/locale/6 spec/最小客户端范围、DEC-09 contentHash 给出裁定并另派任务；补档 T-I20 最终 tip 与 T-I21 的独立验证/治理报告。
6. **用户实测与发布门**：按 T-L04 §4 / T-L05 §4 执行 U-1～U-6（Windows、Node、真实 DSH 宿主、真实旧数据、独立形态/MCP 冒烟、可用性确认），补齐许可证白名单确认与公开前三道门；在实测前对外只陈述工程验证事实，不宣称可用。

---

[Context: 使用率约 78%；状态摘要：只读盘点完成——main cc33633（8 成员/68 包/74-519 CI success）、4 个 OPEN PR（#1/#2/#3 PR CI 绿，#4 无 CI）、T-I21 分支未开 PR 且 CI 因计费未跑；已识别 Actions 计费、OBS-I21-01/02、T-I20 范围缺口、仓库实际 public 与私有口径冲突等阻塞；压缩建议：保留 §1 结论、§2.2 阻塞分级、§2.4 适配线覆盖表、§4.1/4.3 证据与漂移表。]
