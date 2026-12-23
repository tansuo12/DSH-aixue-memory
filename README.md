# DSH-DAO Rust 重写工作区

本仓库为 DSH-DAO 的 Rust 重写底座（10 个 workspace 成员 crate）：包含 T-I10 工作区骨架、T-I11/T-I12/T-I22 账本与冷检索/生命周期、T-I13 一次性迁移工具、T-I16 配置体系 crate、T-I14 记忆核心 crate（唤醒/召回、别名去重、工作记忆与摘要、工具契约）、T-I15 基底 crate/P2 默认关闭与遗忘提议、T-I23 向量/embedding、T-I24 工具注册与处理器、T-I25 MCP 工具、T-I17 sidecar JSON-RPC 协议与可执行体、T-I18 独立形态 CLI/MCP/本地 RPC、T-I20 Rust 侧 UI 宿主契约与管理面（`dao-ui-host`）、`dao-napi` N-API 原生绑定（`NativeMemoryStore` / `NativeMemoryEngine`）与 `js/dsh-dao-memory-napi` DSH 插件（memory + agent 两种 bundle 变体）；工具链固定、目录分层、依赖预算、SPDX 头门禁、许可证白名单、审计与 CI 门禁约束已落地。

> 2026-12-21 对齐交付：按用户指令引入 **N-API**（`napi 2.16.17` / `napi-derive 2.16.13`）以兼容 DSH 官方 Node.js/Cordis 技术栈；官方 `@deepseek-ai/dsh-dao-*` Cordis 包通过 N-API 运行在 Rust SQLite 账本之上。该指令取代此前“禁用 N-API”的约束；外部依赖上限相应从 60 调整为 80（当前 77）；详见 `docs/rust-rewrite/napi-integration.md` 与 `js/dsh-dao-memory-napi/README.md`。

- 许可：MIT（见 `LICENSE`，版权行 `Copyright (c) 2026 DSH-DAO`，联系方式行 `Contact: aixue.me/583208922@qq.com`）
- 工具链：`rust-toolchain.toml` 固定 `1.100.1`；各 crate 声明 `edition = "2024"`、`rust-version = "1.100.1"`
- 核心模型：同步、无 tokio；双形态共用核心（DSH 插件形态 + 独立形态）；React UI 保持 TypeScript
- 依赖上限（2026-12-21 N-API 例外后）：默认运行时直接依赖 ≤10，启用 embedding/TLS 时 ≤14，传递依赖 ≤80（N-API 前为 60；当前 tier1/3=35，lock=77）；UI 新增运行时 npm 依赖 0
- 内存安全：所有 Rust crate 根部启用 `#![forbid(unsafe_code)]`；平台适配例外申请流程见 `docs/rust-rewrite/workspace-skeleton.md`
- 详细说明（`docs/rust-rewrite/` 共 17 篇）：
  - 骨架/账本/配置：`workspace-skeleton.md`（骨架/依赖/审计）、`ledger-format.md`（T-I11 账本格式）、`ledger-lifecycle.md`（T-I22 生命周期）、`cold-index.md`（T-I12 冷检索）、`config-extensions.md`（配置格式、版本迁移、persona/skill 与扩展点）、`migration.md`（T-I13 迁移工具）
  - 记忆核心/基底/向量：`memory-core.md`（T-I14 记忆核心）、`substrate-p2-forgetting.md`（T-I15 基底/闭合/遗忘与 P2 默认关闭）、`vectors-embedding.md`（T-I23 向量与 embedding）、`tools-registry.md`（T-I24 工具注册）、`mcp-tools.md`（T-I25 MCP 工具）
  - 形态/协议/许可：`sidecar-ipc.md`（T-I17 sidecar IPC）、`standalone.md`（T-I18 独立形态）、`license-provenance.md`（T-L01 来源与许可登记）
  - N-API/构建发布：`napi-integration.md`（N-API 架构、接口、行为对齐与验证）、`build-and-release.md`（可复现构建/测试/打包/迁移/E2E/CI 步骤与环境变量）
  - 官方基线/边界：`dsh-official-baseline.md`（官方 DSH 固定快照、实际对照面与历史非官方 TS 包快照边界）
- 官方对照基线与历史快照边界（2026-12-20 追加裁定）：官方仓库 `deepseek-ai/deepseek-harness`（公开、非 fork、MIT、默认分支 `master`）固定快照为 HEAD `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` / tag `dsh-v0.3.0-rc.4`（2026-12-17），不跟浮动 `master`。官方实际对照面为 UI（`apps/web/`、`apps/desktop/`、`packages/client/` 67 个 `ui-*` 包、`packages/extensions/ui-cordis/`）与 MCP（`packages/mcp/mcp-{client,manager,resources,account}/`、`packages/computer-use/cua-mcp/` 等）；官方没有 memory/vector 的一等 TS 包（`@deepseek-ai/dsh-memory`、`dsh-vector` npm 404；检索用 SQLite FTS5），记忆面仅有 `docs/user/guide/mcp-memory.md` 与默认关闭的第三方 MCP 示例。9 个历史 TS 包定性为**历史非官方 TS 包快照**（来源不可核验、非官方公开仓库），不再据此排期；记忆/向量按现有 Rust 基线自证；后续 T-I19/T-I20/T-I21 的参照面按官方 UI/MCP 排期。详见 `docs/rust-rewrite/dsh-official-baseline.md`。
- 2026-12-21 补充：本地 DSH 源码树（`<DSH_REPO>/packages/experimental`）当前提供 5 个 `@deepseek-ai/dsh-dao-*@0.3.0-rc.2` MIT 实验包，DSH N-API 主路径在打包时内嵌（`bundledDependencies`）这 5 个包、不从 npm 拉取；这与官方公开基线“无一等 memory/vector 包”的 2026-12-20 快照结论不冲突。详见 `docs/rust-rewrite/napi-integration.md` 与 `docs/rust-rewrite/build-and-release.md`。

## 目录结构

```text
.
├── Cargo.toml                         # workspace 根（resolver = 3）
├── Cargo.lock                         # 锁文件（10 个工作区成员 + 77 个外部包 = 87 包；含 N-API 链）
├── rust-toolchain.toml                # 固定 channel = 1.100.1
├── deny.toml                          # cargo-deny 策略（7 项 SPDX 白名单；拒绝 copyleft；禁止 tokio/sqlx；N-API 为 DSH 兼容必需）
├── LICENSE                            # MIT 许可（含指定版权行与联系方式行）
├── crates/
│   ├── core/
│   │   ├── dao-core/                  # 同步核心基础库（T-I11 账本、T-I12 冷检索、T-I22 生命周期、T-I13 迁移引擎）
│   │   ├── dao-config/                # T-I16 配置体系、迁移、persona/skill 与扩展点
│   │   ├── dao-substrate/             # T-I15 基底纯函数（Frame/四维/写门/闭合/遗忘/open loops）
│   │   └── dao-memory/                # T-I14 记忆核心 + T-I15 P2/2C/遗忘提议 + T-I23 向量/embedding + T-I24 工具 + T-I25 MCP
│   ├── adapters/
│   │   ├── dao-ipc-protocol/          # T-I17 版本化 JSON-RPC 协议、有界帧、能力 token 与随机源
│   │   ├── dao-plugin-sidecar/        # T-I17 DSH 插件形态 sidecar 可执行体与 IPC 服务
│   │   ├── dao-ui-host/               # T-I20 Rust 侧 UI 宿主契约与管理面（30 方法/47 wire 类型/版本化 DTO/双层信封）
│   │   └── dao-napi/                  # N-API cdylib：NativeMemoryStore / NativeMemoryEngine（#![forbid(unsafe_code)]）
│   └── bins/
│       ├── dao-standalone/            # T-I18 独立形态可执行体（CLI/MCP/本地 RPC）
│       └── dao-migrate/               # T-I13 一次性迁移 CLI（dry-run/备份/verify/回滚/反向导出）
├── js/dsh-dao-memory-napi/            # DSH 插件包（N-API 存储 Provider + 官方 DAO Cordis 包；memory/agent 变体；脚本/测试/README）
├── scripts/
│   ├── check-deps.py                  # 依赖预算与 rust-version 检查
│   ├── check-license-policy.py        # SPDX 白名单/copyleft 拒绝族/全特性全量包表达式校验
│   ├── check-spdx-headers.py          # 源文件 SPDX/版权头存在性动态门禁
│   ├── check-unsafe.sh                # forbid(unsafe_code) 与 unsafe token 检查
│   ├── test-check-deps.py             # check-deps.py 解码/JSON 解析回归测试（unittest）
│   ├── test-license-policy.sh         # GPL/optional-feature 负向样例 + MIT 正对照
│   └── verify.sh                      # 本地全量校验
├── .github/workflows/ci.yml           # Linux x64 + Windows x64 CI 门禁（Rust/N-API/核心 JS 测试/合规）
├── docs/
│   ├── deliveries                     # 各任务卡交付文档归档（docs 内归档，非仓库根目录；T-*/…）
│   └── rust-rewrite/                  # 当前权威技术说明（17 篇）
│       ├── workspace-skeleton.md      # T-I10 骨架、依赖预算、审计输出与手工步骤
│       ├── ledger-format.md           # T-I11 SQLite 新格式账本规范（阶段快照）
│       ├── ledger-lifecycle.md        # T-I22 账本状态机与清理
│       ├── cold-index.md              # T-I12 冷检索索引与 BM25
│       ├── config-extensions.md       # T-I16 配置格式、版本迁移、persona/skill 与扩展点
│       ├── memory-core.md             # T-I14 记忆核心行为、差异与验证说明
│       ├── substrate-p2-forgetting.md # T-I15 基底/闭合/遗忘与 P2 默认关闭
│       ├── vectors-embedding.md       # T-I23 向量/别名向量与 embedding
│       ├── tools-registry.md          # T-I24 12 个模型工具注册与处理器
│       ├── mcp-tools.md               # T-I25 MCP 服务（现代 2026-07-28 + legacy，12 工具）
│       ├── sidecar-ipc.md             # T-I17 sidecar 运行时与 IPC 协议
│       ├── standalone.md              # T-I18 独立形态装配
│       ├── migration.md               # T-I13 一次性迁移工具与回滚/反向导出
│       ├── license-provenance.md      # T-L01 来源与许可登记台账（含 N-API 依赖 provenance）
│       ├── napi-integration.md        # N-API 架构、接口、行为对齐与验证
│       ├── build-and-release.md       # 可复现构建/测试/打包/迁移/E2E/CI 步骤
│       └── dsh-official-baseline.md   # 官方 DSH 对照基线与历史非官方 TS 包快照边界
├── governance/                        # 治理复核记录（T-G*/T-V*）
└── verification/                      # 独立验证记录（T-V*）
```

## 各 crate 职责与后续任务落点

| 分层 | 路径 / crate | 职责 | 后续任务落点 |
|---|---|---|---|
| 核心 | `crates/core/dao-core` | 同步核心基础库（无宿主依赖、无异步运行时）：T-I11 SQLite 账本、T-I12 冷检索/BM25、T-I22 outbox/erasure/单写者锁、T-I13 迁移引擎 | 后续任务见任务图 |
| 核心 | `crates/core/dao-substrate` | T-I15 基底：纯 Frame/四维深度/动作提议/写门/闭合/遗忘规划、AgentState open loops 持久化与 agent 模式驱动 | T-I19 DSH 适配层接入与生命周期 |
| 核心 | `crates/core/dao-memory` | T-I14 记忆核心（唤醒/召回、别名去重、工作记忆与摘要）+ T-I15 P2 终端/运行时/门控、2C 对象向量与遗忘提议 + T-I23 向量/别名向量/embedding + T-I24 12 工具注册与处理器 + T-I25 MCP（现代 2026-07-28 + legacy，共享 12 工具投影） | T-I19/T-I20 宿主与 UI 接线 |
| 核心 | `crates/core/dao-config` | 两形态共用配置模型：严格 JSON、schema/默认值/校验、`configVersion` 迁移、strategy/embedding、persona/skill、13 个扩展点契约与注册表 | T-I17/T-I18/T-I19/T-I20 配置消费；T-V16 独立验证 |
| 适配 | `crates/adapters/dao-ipc-protocol` | T-I17 版本化 JSON-RPC 协议、有界帧编解码、能力 token 与系统随机源 | T-I18 本地 RPC / MCP 复用；T-I20 UI 版本化 RPC 契约 |
| 适配 | `crates/adapters/dao-plugin-sidecar` | T-I17 DSH 插件形态 sidecar 适配可执行体与 IPC 服务（UDS 主用、回环 TCP 回退） | T-I19 插件形态接入与生命周期/让出/降级 |
| 适配 | `crates/adapters/dao-ui-host` | T-I20 Rust 侧 UI 宿主契约与管理面：30 个 UI 方法、47 个 wire 类型、版本化 DTO/RPC 字段与协商、双层信封、固定中文串/配置/错误码常量 | T-I21 双形态联调消费；TS Host Remote/React UI 仍为外部依赖 |
| 可执行 | `crates/bins/dao-standalone` | T-I18 独立形态可执行体：CLI / 严格配置 / MCP stdio / 本地 RPC | T-I19/T-I20 双形态联调 |
| 可执行 | `crates/bins/dao-migrate` | T-I13 一次性迁移 CLI：dry-run / 备份 / verify / 回滚 / 反向导出 / 状态诊断 | 真实旧数据夹具验收（外部阻塞） |
| 非 Rust（既有 TS） | 官方 UI/MCP 对照面（T-I19 插件适配、T-I20 UI 适配：以 `apps/web/`、`apps/desktop/`、`packages/client/`、`packages/extensions/ui-cordis/` 与 `packages/mcp/` 为准） | 插件薄适配层与 React UI 保持 TypeScript，走版本化 RPC；不在本 Rust workspace 内，不新增运行时 npm 依赖 | T-I19、T-I20、T-I21（参照面按官方 UI/MCP 排期） |

分层依赖方向（工作区内部路径依赖共 16 条边）：`dao-migrate → dao-core`；`dao-memory → dao-core / dao-config / dao-substrate`；`dao-ipc-protocol → dao-core`；`dao-plugin-sidecar → dao-ipc-protocol / dao-memory / dao-config / dao-core`；`dao-standalone → dao-ipc-protocol / dao-plugin-sidecar / dao-memory / dao-core`；`dao-ui-host → dao-core / dao-config / dao-memory`。核心 crate（`dao-core`、`dao-config`、`dao-substrate`）不反向依赖适配层或可执行层，且三者无工作区内部依赖。

## 常用命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"

cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo check --workspace --all-targets --all-features --locked
cargo test --workspace --all-features --locked
python3 scripts/check-deps.py
python3 scripts/test-check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny --all-features --log-level info check advisories bans licenses sources
cargo audit
```

N-API 插件、JS 测试、打包安装、Node 数据迁移与 E2E 的完整步骤见
`docs/rust-rewrite/build-and-release.md`。全量校验可运行 `bash scripts/verify.sh`
（需要 Rust 1.100.1、Node 24.22.3+、Python、bash 与已安装的 `cargo-deny`/`cargo-audit`）。

## 约束说明

- **许可证清单与拒绝族待用户最终确认**：`deny.toml` 白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，拒绝族为 `GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 等 copyleft（`cargo-deny 0.22.3` 已移除 `[licenses] deny`，由白名单默认拒绝 + 拒绝族清单 + 负向样例验证保证）。**所有许可证门禁以 `--all-features` 覆盖可选依赖**：`deny.toml` `[graph] all-features = true`，`scripts/check-license-policy.py` 用 `cargo metadata --locked --all-features` 枚举并输出 `packages_checked` / `external_packages`，并运行 `cargo deny --all-features` 输出 `gathered_crates`；`verify.sh`/CI 的 `cargo deny` 同样加 `--all-features`。`scripts/test-license-policy.sh` 用可控样例验证 copyleft（含 optional-feature GPL 依赖）失败、MIT 正对照通过。后续新增第三方依赖前须登记名称/版本/用途/许可证并取得用户最终确认。
- **SPDX 头存在性门禁**：`scripts/check-spdx-headers.py` 动态扫描 `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`（排除 `tests/fixtures/` 与 `target/`），要求每个文件首 5 行同时含 `SPDX-License-Identifier:` 与 `Copyright (c) 2026 DSH-DAO`；缺失列出文件并退出非零。该门禁独立于许可证策略门禁，新增源文件自动纳入，不再依赖固定文件清单补头。
- **Windows x64**：已纳入 CI（`windows-x64` job），并在 Windows x64 MSVC / Rust 1.100.1 / Node 24.22.3 本机完成全量测试与 N-API 构建验证；Linux x64 同步纳入 CI，其 `.so` 仅在本机交叉构建、未在 Linux 实机运行。
- **平台适配例外**：默认禁止任何 `unsafe`；确需平台原语时按 `docs/rust-rewrite/workspace-skeleton.md` 的申请流程逐项获批，上限为 ≤2 个块、集中 ≤1 个隔离模块、总量 ≤30 行，并附安全注释与测试。
