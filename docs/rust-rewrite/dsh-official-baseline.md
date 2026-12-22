# DSH 官方对照基线与历史非官方 TS 包快照边界

> 适用时点：2026-12-20（Asia/Shanghai）。本文是 G18-15 术语口径与后续排期参照面的权威说明；与旧报告/旧规则冲突时以本文与 2026-12-20 追加裁定为准。
>
> **2026-12-21 补充（不修改历史快照事实）**：官方公开基线（`9e7a095` / `dsh-v0.3.0-rc.4`）在 2026-12-20
> 快照时点无一等 memory/vector TS 包，这一结论仍作为历史事实保留。2026-12-21 本地 DSH 源码树
> `<DSH_REPO>/packages/experimental`（本机为 `D:/deepseek/packages/experimental`）包含 5 个官方实验 DAO 包
> `@deepseek-ai/dsh-dao-memory`、`dsh-dao-memory-cold`、`dsh-dao-memory-store`、`dsh-dao-substrate`、
> `dsh-client-ui-dao-memory`（版本 `0.3.0-rc.2`，MIT）；DSH N-API 插件在打包时以 `bundledDependencies`
> 内嵌这 5 个包、不从 npm 拉取，因此不依赖官方公开基线新增包；当前接入实现与边界见
> `napi-integration.md` 与 `build-and-release.md`。

## 1. 官方仓库坐标与固定快照

| 项 | 值 |
|---|---|
| 官方仓库 | `https://github.com/deepseek-ai/deepseek-harness` |
| 仓库性质 | 公开仓库、非 fork |
| 许可 | MIT；版权行 `Copyright (c) 2026 DeepSeek`（`LICENSE` 原文与许可时点见 `docs/rust-rewrite/license-provenance.md`） |
| 默认分支 | `master` |
| 固定快照 HEAD | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（提交时间 `2026-12-17T19:31:37+08:00`） |
| 最新 release tag | `dsh-v0.3.0-rc.4`（2026-12-17；tag 对象 `22a53e17f6b4c38096bfa655da76c46f2f9887b3`） |
| 固定版本原则 | 后续引用官方代码、文档或接口时，必须固定到上述 tag 或 commit 并记录快照（commit/版本/日期/取证命令）；**不跟浮动 `master`**。若需更新快照，须另行记录新 commit/tag 与变更说明，不得静默漂移。 |

> 说明：按 T-B03 实测记录，`dsh-v0.3.0-rc.4` tag 与 `master` HEAD `9e7a095…` 存在提交差（tag 落后 HEAD 258 个提交）；二者均作为**固定快照坐标**登记，默认以 HEAD `9e7a095…` 作为本轮官方对照快照，引用时必须写明所取坐标，不得混称“官方最新”。

## 2. 官方实际对照面

官方仓库可作为对照面的实际内容如下（以固定快照 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` 为准）：

### 2.1 UI

- `apps/web/`
- `apps/desktop/`
- `packages/client/`（含 67 个 `ui-*` 包）
- `packages/extensions/ui-cordis/`

### 2.2 MCP

- `packages/mcp/mcp-{client,manager,resources,account}/`
- `packages/computer-use/cua-mcp/` 等

### 2.3 记忆（非官方实现）

- 官方仓库没有记忆功能的一等实现；仅有文档 `docs/user/guide/mcp-memory.md` 与默认关闭的第三方 MCP 示例。该示例不是官方记忆实现，不能作为本仓库行为契约的官方上游参照。 【外部历史】
- 官方检索采用 SQLite FTS5，而非向量检索。

### 2.4 官方不存在 memory/vector 一等 TS 包

- 官方仓库没有 memory 或 vector 的一等 TS 包：`packages/` 与最早 tag 均不存在此类包。
- npm 上 `@deepseek-ai/dsh-memory`、`dsh-vector` 均为 404。
- 因此记忆/向量相关的行为不是从官方仓库比对得出；相关对照输入只能按第 3 节的历史快照边界处理。

## 3. 9 个历史非官方 TS 包快照

### 3.1 包清单

以下 9 个 TS 包名称见 `docs/deliveries/T-C01/contract-baseline.md` §1：

| # | 包目录 | npm 名 |
|---:|---|---|
| 1 | `dao-memory-store` | `@deepseek-ai/dsh-dao-memory-store` |
| 2 | `dao-memory-cold` | `@deepseek-ai/dsh-dao-memory-cold` |
| 3 | `dao-substrate` | `@deepseek-ai/dsh-dao-substrate` |
| 4 | `dao-memory` | `@deepseek-ai/dsh-dao-memory` |
| 5 | `dao-bundle` | `@deepseek-ai/dsh-dao-bundle` |
| 6 | `dao-agent-bundle` | `@deepseek-ai/dsh-dao-agent-bundle` |
| 7 | `client-ui-dao-memory` | `@deepseek-ai/dsh-client-ui-dao-memory` |
| 8 | `dao-memory-mcp` | `@deepseek-ai/dsh-dao-memory-mcp` |
| 9 | `dao-tier-b-preview` | `@deepseek-ai/dsh-dao-tier-b-preview` |

### 3.2 出处判断

1. **名称来源**：T-C01 §1 已列明上述 9 个 TS 包目录与职责摘要。
2. **官方仓库不存在**：T-B03 已逐包核实，官方仓库固定快照 `9e7a095…` 中这 9 个 TS 包路径全部 **ABSENT**（`packages/experimental/` 共 83 个包，`dao` 命中 0）。
3. **源 commit 不可达**：历史快照压缩包 `dao-rust-handoff-2026-12-19.zip`（sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`）的 `MANIFEST.json` 记录源提交 `f021872327827989da576a8d7e58def98444ec55`，该 commit 在官方公开仓库不可达（`git fetch` exit 128 `not our ref`，commit 页面 404）。

### 3.3 经理裁定（2026-12-20）

- 上述 9 个 TS 包定性为**历史非官方 TS 包快照（9 个 TS 包）**：均为历史非官方 TS 包快照，来源不可核验、非官方公开仓库。
- 不得再称旧称或视为官方参照；不得据此排期新任务。
- 既有由它们导出的契约保留为**历史契约输入**，并在引用处如实标注其历史非官方来源，不再作为官方行为对照或新增任务的排期依据。

## 4. 术语规范

| 语境 | 现行规范术语 |
|---|---|
| 整体（9 个 TS 包） | **历史非官方 TS 包快照**（需要数量时写“历史非官方 TS 包快照（9 个 TS 包）”） |
| 单个包 | **历史非官方 TS 包 `<pkg>`** |
| 压缩包 | **历史非官方 TS 包快照压缩包** |

- 禁止再以上一轮旧称谓作为现行规范术语指代这 9 个 TS 包；旧称谓仅保留在历史治理报告中。
- 历史报告或旧规则必须引用旧名时，保留历史原文并标注“历史口径，已被 2026-12-20 官方基线修正取代”；历史引文不构成现行规范。
- 不得误改“官方公开基线/公开仓库/deepseek-harness”等描述官方仓库的合法语境。

## 5. 记忆/向量 Rust 侧自证

- 记忆与向量 Rust 侧按现有基线自证：以 T-I14（记忆核心）、T-I15（基底/P2/遗忘）、T-I23（向量/embedding）及其既有交付/验证记录为事实来源，不再等待官方仓库提供 memory/vector TS 包作为对照。
- 本仓库既有测试、契约与验证结论继续作为现状记录；不得将“官方无对应包”表述为已获得官方对照验证，也不得据旧快照宣称官方背书。

## 6. 后续排期参照面

- 后续 **T-I19 / T-I20 / T-I21** 的参照面按**官方 UI 与 MCP** 排期：
  - UI：`apps/web/`、`apps/desktop/`、`packages/client/`（含 67 个 `ui-*` 包）、`packages/extensions/ui-cordis/`；
  - MCP：`packages/mcp/mcp-{client,manager,resources,account}/`、`packages/computer-use/cua-mcp/` 等。
- 引用官方接口时固定本文第 1 节快照 HEAD `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` 或 tag `dsh-v0.3.0-rc.4`；不得从历史非官方 TS 包快照排期新的官方对齐任务。
- 官方记忆/向量无对应 TS 包，记忆/向量实现与验收继续按第 5 节自证口径执行。

## 7. 关联文档

- 来源与许可台账：`docs/rust-rewrite/license-provenance.md`
- T-B03 官方基线重核：`docs/deliveries/T-B03/dsh-baseline-recheck.md`
- T-C01 契约基线 §1（历史非官方 TS 包快照清单，9 个 TS 包）：`docs/deliveries/T-C01/contract-baseline.md`
- T-L04 检查单 §5（术语与历史规则说明）：`docs/deliveries/T-L04/release-checklist.md`
- T-G18R 修复报告（追加裁定与替换计数）：`docs/deliveries/T-G18R/T-G18R-fix-report.md`
