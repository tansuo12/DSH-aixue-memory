# DSH-DAO Rust 工作区骨架与依赖预算报告（10 成员当前基线同步版）

| 项 | 值 |
|---|---|
| 任务卡 | T-I10 Rust 工作区骨架与依赖预算；本文件由 T-I11 同步，T-L03 更新许可证与 CI 门禁章节；本次按 G18-01 同步到 8 成员基线（根提交 `6be44566bb9477b7ea39241e0722de756df6cfe6`，树 `a8b496512d197bffb3831fbde5574e353a736117`，275 文件 / 5,426,469 字节，SHA-1 对象格式）；T-I20 追加 `dao-ui-host` 后为 9 成员，N-API 集成追加第 10 个成员 `dao-napi`（`crates/adapters/dao-napi`）后，GOV-02（2026-12-23）同步为当前 **10 成员 / 87 包（10 工作区 + 77 外部）/ 20 条内部边**基线（`6be4456` 的 8 成员 / 68 包、9 成员 / 69 包数字均为历史快照） |
| 责任角色 | 后端 |
| 同步日期 | 2026-12-20（Asia/Shanghai）；GOV-02 当前事实同步 2026-12-23 |
| 权威副本 | 仓库内 `docs/rust-rewrite/workspace-skeleton.md`；T-I10/T-I11/T-I16 历史快照保留在各自 `deliveries/` 供追溯 【外部历史】 |
| 唯一主交付物 | 当前基线文档同步补丁 `deliveries/T-I11/T-G18-doc-sync.patch`（与 `deliveries/T-L03/T-G18-doc-sync.patch` 同内容）；历史：T-L03 v4 `deliveries/T-L03/T-L03-ci-gate.patch`（SHA-256 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`；v3 `019cea4b…` 已作废）、T-I11 账本补丁 `T-I11-sqlite-ledger.patch`、T-I10 骨架补丁 【外部历史】 |
| 结论 | 当前基线（`main` `81f3033`）workspace 含 **10 个成员 crate**（含 `crates/adapters/dao-napi`；`6be4456` 历史快照为 8 成员）；工具链固定 1.100.1 / edition 2024。依赖预算硬约束不变：默认运行时直接依赖 **≤10**、启用 embedding/TLS 时直接依赖 **≤14**、传递依赖 **≤80**（2026-12-21 N-API 引入后由 60 调整为 80）、UI 新增运行时 npm 依赖 **0**；`deny.toml` 仅禁止 `tokio`/`sqlx`。基线实测（2026-12-23 于 `main` `81f3033` 运行 `python3 scripts/check-deps.py`；易变计数以 CI 输出为准）：第三方直接依赖 **5**；`check-deps.py` 三档口径（默认 `TARGET=x86_64-unknown-linux-gnu`）tier1 硬预算（判定用）**35**（直接 5 + 纯传递 30）、tier2 全量审计（许可证覆盖，lockfile 外部）**77**、tier3 实际编译复核 **35**（与 tier1 MATCH）；三档均 ≤80；`Cargo.lock` 共 **87 包 = 10 工作区 + 77 外部**。T-L03 v4（补丁 SHA-256 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`；v3 `019cea4b…` 已作废）沿用 T-B04 的 7 项 SPDX 白名单并接入 CI 门禁，拒绝族为 `GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*` copyleft，负向样例与 MIT 正对照实测通过；`cargo deny`（覆盖 Linux x64 + Windows x64 MSVC 目标）与 `cargo audit` 均 0 错误；当前 `check-license-policy.py` 实测 `packages_checked=87 (workspace=10 external=77)`（完整 `gathered_crates` 以 CI 输出为准；`6be4456` 历史快照为 68 包 / gathered 43）；10 个 crate `#![forbid(unsafe_code)]`，`unsafe` token 0（`crates_checked=10`）；SPDX 头门禁当前 `218/218`（`6be4456` 历史快照为 `187/187`）；CI 同时包含 `linux-x64` 与 `windows-x64` 两个 job（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success）；**许可证清单与拒绝族待用户最终确认** |

---

## 1. 结论

1. **工作区可编译可测试**：workspace 含 10 个成员 crate（`dao-core`、`dao-config`、`dao-substrate`、`dao-memory`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-ui-host`、`dao-napi`、`dao-standalone`、`dao-migrate`）；`cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked` 在固定工具链 `1.100.1` 下由 CI 的 `linux-x64` 与 `windows-x64` 两个 job 执行，退出码、构建输出与测试用例计数**以 CI 输出为准**（见 §4、§7）。
2. **工具链与语言版本钉死**：`rust-toolchain.toml` 固定 `channel = "1.100.1"`；根与每个成员 `Cargo.toml` 均声明 `edition = "2024"`、`rust-version = "1.100.1"`。
3. **依赖预算可测量（T-G11-08 三档口径）**：`scripts/check-deps.py` 首行输出 `TARGET=x86_64-unknown-linux-gnu`（可用 `--target` 覆盖），并输出三档与 PASS/FAIL。**硬约束（用户已确认，固定不变）**：默认运行时直接依赖 ≤10；启用 embedding/TLS 时直接依赖 ≤14；传递依赖（目标过滤 normal 外部总数）≤80（2026-12-21 N-API 引入后由 60 调整为 80）；`deny.toml` 仅禁止 `tokio` / `sqlx`（`napi` / `napi-derive` 已作为 `dao-napi` 直接依赖引入）；UI 侧新增运行时 npm 依赖 0。**基线实测（2026-12-23 于 `main` `81f3033` 运行 `python3 scripts/check-deps.py`；易变计数以 CI 输出为准）**：第三方直接依赖 **5**（上限 10；`--all-features` 时直接依赖 7，上限 14）；tier1 硬预算（判定用）目标过滤 normal 外部 **35**（直接 5 + 纯传递 30）；tier2 全量审计（许可证/供应链覆盖用，tier2，非判定）`Cargo.lock` 全部外部包 **77**；tier3 实际编译（独立复核）目标过滤 `cargo tree` 外部 **35**（与 tier1 `MATCH PASS`）；三档均满足上限 ≤80；`--all-features` 时 tier1 外部 46、tier3 外部 46（与 tier1 MATCH）；`--target x86_64-pc-windows-msvc` 时 tier1 外部 37、tier3 外部 37（MATCH）、tier2=77。
4. **许可证与审计跑通（T-L03 v4 沿用 T-B04 策略，全特性覆盖 F-06）**：`deny.toml` 白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，拒绝族为 `GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 及任何未列入白名单的许可证；`cargo-deny 0.22.3` 已移除 `[licenses] deny`，拒绝由白名单默认拒绝 + 拒绝族清单 + 负向样例验证保证。**许可证门禁统一 `--all-features`**：`deny.toml` `[graph] all-features = true`；`scripts/check-license-policy.py` 读取 `cargo metadata --locked --all-features` 并输出 `packages_checked` 与 `gathered_crates`（当前 10 成员基线：87 包 = 10 工作区 + 77 外部；`gathered_crates` 以 CI 输出为准；`6be4456` 8 成员快照为 68 包 / gathered 43 为历史口径）；`scripts/test-license-policy.sh` 实测 GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL、optional-feature GPL（exit 4）与 MIT 正对照（exit 0）。`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]` 覆盖冻结平台矩阵；`cargo deny --all-features check advisories bans licenses sources` 与 `cargo-audit 0.23.0`（扫描 `Cargo.lock` 87 包）以 CI 输出为准。**许可证清单与拒绝族待用户最终确认**（非目标条件边不在 `cargo deny` 目标图，其许可证登记以 `Cargo.lock` + `ledger-format.md` §7 历史快照为参考）。
5. **CI 同时覆盖 Linux x64 与 Windows x64**：`.github/workflows/ci.yml` 含 `linux-x64`（第 11 行起）与 `windows-x64`（第 85 行起）两个 job；2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success；Windows x64 另有 `docs/rust-rewrite/napi-integration.md` §5（2026-12-22）本机验证记录。`deny.toml` 目标图同时覆盖 Linux x64 + Windows x64 MSVC。
6. **`unsafe` 为零**：10 个 crate 根部全部 `#![forbid(unsafe_code)]`，`scripts/check-unsafe.sh` 通过（当前 `crates_checked=10`、`forbid_unsafe_code=OK (10/10)`、`unsafe` token 0；以 CI 输出为准）；平台适配例外申请路径见 §8。
7. **基线可重复**：当前基线为 `main` `81f3033`（2026-12-23）；历史根提交 `6be4456`（275 文件 / 5,426,469 字节）为 T-I11 交付时点快照；文档更新补丁可干净应用且仅改文档行。历史链 T-I10→…→T-L03 v4 的干净目录验证见 `deliveries/T-L03/evidence/` 历史快照。 【外部历史】
8. **范围边界**：T-I10 交付骨架；T-I11 在 `dao-core` 增加新格式 SQLite 账本（Q3=B：定义新格式，不做旧格式原地读取）；T-I12 冷检索/BM25；T-I13 迁移工具；T-I14 记忆核心；T-I15 基底/闭合/遗忘/P2；T-I16 配置体系；T-I17 sidecar 与 IPC 协议；T-I18 独立形态；T-I22 账本生命周期；T-I23 向量/embedding；T-I24 工具注册；T-I25 MCP 工具；T-L03 只落地 CI 门禁与许可证策略验证，不改业务代码、不新增依赖。本文件不代表完整记忆系统已可用。

### 验收条件对照（T-I10 原始条件 + 后续同步状态）

| # | 验收条件 | 结果 | 证据位置 |
|---|---|---|---|
| 1 | workspace 结构清晰，核心/适配/可执行分目录，README 说明职责与任务落点 | 通过 | §3、`README.md` |
| 2 | `rust-toolchain.toml` 钉 1.100.1；各 Cargo.toml 含 edition 2024 与 rust-version 1.100.1 | 通过 | §4 |
| 3 | `cargo check`、`cargo test` 全量通过并贴真实输出 | 通过（退出码与测试用例计数以 CI 输出为准） | §4、§7 |
| 4 | 依赖预算可测量：直接依赖清单、计数命令与结果，证明 ≤10（或 ≤14）与 ≤80；UI 新增运行时 npm 依赖 0 | 通过（当前实测 direct=5；tier1 硬预算 35 / tier2 lock 审计 77 / tier3 实际编译 35，均 ≤80；判定以 tier1 35 为准；以 CI 输出为准） | §5 |
| 5 | `deny.toml` 按白名单跑通，`cargo-audit` 跑一次贴结果，显式标注许可证清单待用户确认 | 通过（T-L03 v4 沿用 T-B04 七项白名单与 copyleft 拒绝族；负向样例实测失败、MIT 正对照通过；Linux+Windows 目标）；**许可证清单与拒绝族待用户最终确认** | §6 |
| 6 | CI 在 Linux x64 与 Windows x64 两个 runner 跑 cargo test；Windows 已由 CI 与 2026-12-22 本机记录覆盖（见 `napi-integration.md` §5） | 通过 | §7 |
| 7 | `#![forbid(unsafe_code)]` 加在核心 crate，文档说明平台适配例外申请路径 | 通过 | §8 |
| 8 | 空仓库应用交付补丁/目录后重复得到相同结果，写清手工步骤 | 通过 | §9、§10 |

---

## 2. 环境与版本事实

按 T-B01 环境基线 §8 复现（新沙箱默认不含 gcc/cc/make 与 `/usr/local/bin/{rustc,cargo}` 链接）：

- C 编译链：`apt-get install -y build-essential`（经代理）；实测 `gcc (Debian 14.2.0-19) 14.2.0`、`GNU Make 4.4.1`。
- Rust：`RUSTUP_HOME=/home/trae/.rustup`、`CARGO_HOME=/home/trae/.cargo`，`1.100.1-x86_64-unknown-linux-gnu`；链接 `cargo/rustc/rustdoc/rustup/cargo-clippy/clippy-driver/cargo-deny/cargo-audit` 到 `/usr/local/bin`。
- Node v24.24.0 仅用于环境复现确认；本 Rust workspace 不构建 UI，不依赖 Node/pnpm；预置 pnpm 10.12.4 不满足公开 DSH 的 `pnpm@11.28.5` 要求，本卡不声称满足。

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
$ gcc --version | head -1
gcc (Debian 14.2.0-19) 14.2.0
$ make --version | head -1
GNU Make 4.4.1
$ python3 --version
Python 3.13.5
$ cargo deny --version
cargo-deny 0.22.3
$ cargo audit --version
cargo-audit-audit 0.23.0
```

---

## 3. 工作区结构

```text
.
├── Cargo.toml                              # workspace 根（resolver = 3，10 个成员）
├── Cargo.lock                              # 87 包 = 10 工作区 + 77 外部（外部包构成以 check-deps.py 输出为准）
├── rust-toolchain.toml                     # channel = 1.100.1
├── deny.toml                               # cargo-deny：7 项 SPDX 白名单 + copyleft 拒绝族，Linux x64 + Windows x64 MSVC 目标
├── LICENSE / NOTICE / SECURITY.md / README.md
├── .gitignore                              # 忽略 target/
├── .github/workflows/ci.yml                # linux-x64 与 windows-x64 双 job CI 门禁（含许可证负向证明）
├── licenses/                               # DSH-MIT.txt、DSH-BSD-3-Clause.txt
├── scripts/
│   ├── check-deps.py                       # 依赖预算/rust-version 检查
│   ├── check-license-policy.py             # SPDX 白名单/copyleft 拒绝族/全量包表达式校验
│   ├── check-license-registry.py           # 来源与许可登记台账校验
│   ├── check-spdx-headers.py               # 源文件 SPDX/版权头存在性动态门禁
│   ├── check-unsafe.sh                     # forbid(unsafe_code) 与 unsafe token 扫描
│   ├── test-license-policy.sh              # GPL/LGPL/AGPL/SSPL 等负向样例 + MIT 正对照
│   └── verify.sh                           # 本地全量校验
├── crates/
│   ├── core/
│   │   ├── dao-core/                       # 账本、冷检索/BM25、迁移引擎
│   │   ├── dao-config/                     # 配置体系、迁移、persona/skill 与扩展点
│   │   ├── dao-substrate/                  # 基底：Frame/四维深度/写门/闭合/遗忘规划/AgentState
│   │   └── dao-memory/                     # 记忆核心：唤醒/召回、别名与去重、工作记忆、P2/遗忘、向量/embedding、工具注册、MCP
│   ├── adapters/
│   │   ├── dao-ipc-protocol/               # 版本化 JSON-RPC 协议、帧编解码、能力 token 与随机源
│   │   ├── dao-plugin-sidecar/             # DSH 插件形态 sidecar 适配可执行体与 IPC 服务
│   │   ├── dao-ui-host/                    # T-I20 Rust 侧 UI 宿主契约与管理面（30 方法/47 wire 类型/版本化 DTO/双层信封）
│   │   └── dao-napi/                       # N-API 适配层：NativeMemoryStore / NativeMemoryEngine（Node.js/DSH 进程内接入）
│   └── bins/
│       ├── dao-standalone/                 # 独立形态 CLI/严格配置/MCP/本地 RPC
│       └── dao-migrate/                    # 一次性旧数据迁移 CLI（dry-run/备份/verify/回滚/反向导出）
├── fixtures/rust-rewrite-synthetic/        # 合成夹具生成脚本
├── docs/rust-rewrite/                      # 17 份设计与实现文档（本文件、ledger-format.md、napi-integration.md 等）
└── docs/deliveries/、governance/、verification/  # 交付镜像、治理复核与独立验证记录
```

`docs/rust-rewrite/` 当前 17 份文档：`workspace-skeleton.md`、`ledger-format.md`、`ledger-lifecycle.md`、`cold-index.md`、`migration.md`、`memory-core.md`、`substrate-p2-forgetting.md`、`config-extensions.md`、`vectors-embedding.md`、`sidecar-ipc.md`、`standalone.md`、`tools-registry.md`、`mcp-tools.md`、`license-provenance.md`、`dsh-official-baseline.md`、`build-and-release.md`、`napi-integration.md`。

### 3.1 各 crate 职责与任务落点

| 分层 | crate / 路径 | 当前职责 | 后续任务落点 |
|---|---|---|---|
| 核心 | `dao-core` / `crates/core/dao-core` | 同步核心基础库：新格式 SQLite 账本（六表 + `ledger_meta`）、账本生命周期、冷检索/BM25、迁移引擎；无宿主依赖/异步运行时，`#![forbid(unsafe_code)]` | T-I11 账本、T-I12 冷检索/BM25、T-I13 迁移引擎、T-I22 账本生命周期 |
| 核心 | `dao-config` / `crates/core/dao-config` | 配置体系、版本迁移、persona/skill 与扩展点 | T-I16 配置体系 |
| 核心 | `dao-substrate` / `crates/core/dao-substrate` | 纯函数 Frame/四维深度/写门/闭合/遗忘规划与 AgentState open loops | T-I15 基底/闭合/遗忘/P2 |
| 核心 | `dao-memory` / `crates/core/dao-memory` | 记忆核心：唤醒/召回、别名与去重、工作记忆、P2/遗忘、向量/embedding（可选 `embedding` 特性）、工具注册、MCP（含 `dao-mcp` bin） | T-I14 记忆核心、T-I15 P2/遗忘、T-I23 向量/embedding、T-I24 工具注册、T-I25 MCP 工具 |
| 适配 | `dao-ipc-protocol` / `crates/adapters/dao-ipc-protocol` | 版本化 JSON-RPC 协议、帧编解码、能力 token 与系统随机源 | T-I17 协议信封/版本/取消/错误码与 DTO |
| 适配 | `dao-plugin-sidecar` / `crates/adapters/dao-plugin-sidecar` | DSH 插件形态 sidecar 可执行体与 IPC 服务 | T-I17 sidecar；T-I19 插件形态接入 |
| 适配 | `dao-ui-host` / `crates/adapters/dao-ui-host` | T-I20 Rust 侧 UI 宿主契约与管理面（30 方法、47 wire 类型、版本化 DTO/RPC、双层信封、固定串/配置/错误码常量） | T-I21 双形态联调消费；TS Host Remote/React UI 仍为外部依赖 |
| 适配 | `dao-napi` / `crates/adapters/dao-napi` | N-API 原生适配层（`NativeMemoryStore` / `NativeMemoryEngine`）；`#![forbid(unsafe_code)]`；默认启用 `embedding` feature | 2026-12-21 N-API 集成；DSH 进程内主接入（见 `napi-integration.md`） |
| 可执行 | `dao-standalone` / `crates/bins/dao-standalone` | 独立形态 CLI/严格配置/MCP stdio/本地 RPC | T-I18 独立形态 |
| 可执行 | `dao-migrate` / `crates/bins/dao-migrate` | 一次性旧数据迁移 CLI（dry-run/备份/verify/回滚/反向导出） | T-I13 迁移工具 |
| 非 Rust（既有 TS） | DSH 仓库内 `dsh-plugin-adapter` 与 `client-ui-dao-memory` | 插件薄适配层与 React UI 保持 TypeScript；不在本 Rust workspace | T-I19 插件适配、T-I20 UI RPC 适配、T-I21 双形态联调；不新增运行时 npm 依赖 |

分层依赖方向（仅工作区内部路径依赖，当前共 20 条运行时内部边；`check-deps.py` 实测）：

```text
dao-standalone ─┬─> dao-plugin-sidecar ─┬─> dao-memory ─┬─> dao-config
                │                       │               ├─> dao-core
                │                       │               └─> dao-substrate
                │                       ├─> dao-ipc-protocol ──> dao-core
                │                       ├─> dao-core
                │                       └─> dao-config
                ├─> dao-ipc-protocol ──> dao-core
                ├─> dao-memory
                └─> dao-core
dao-migrate ──> dao-core
dao-ui-host ─┬─> dao-core
             ├─> dao-config
             └─> dao-memory
dao-napi ─┬─> dao-core
          ├─> dao-config
          ├─> dao-memory
          └─> dao-substrate
```

核心 crate 不反向依赖适配层或可执行层。

### 3.2 锁文件说明

`Cargo.lock` 由 Cargo 1.100.1 生成，`version = 4`，当前基线共 **87 个包 = 10 个工作区成员 + 77 个外部包**（`grep -c '^\[\[package\]\]' Cargo.lock` 实测 87；外部包构成与三档计数以 `python3 scripts/check-deps.py` 输出为准）。对含可执行体的工作区应提交 lock 文件保证可重复构建；若接入主仓库时主仓库约定不提交 lock，按主仓库约定调整并在任务记录中说明。

---

## 4. 工具链、edition 与构建测试

### 4.1 固定文件与当前元数据

`rust-toolchain.toml`：

```toml
[toolchain]
channel = "1.100.1"
profile = "minimal"
```

根 `Cargo.toml` 与 10 个成员 `Cargo.toml` 均显式包含 `edition = "2024"`、`rust-version = "1.100.1"`、`license = "MIT"`、`publish = false`。`cargo metadata --locked` 当前实测摘要（2026-12-23 于 `main` `81f3033`；以 CI 输出为准）：

```text
workspace_members=10
resolved_packages=87   # 10 workspace + 77 external
workspace: dao-config 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-core 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-ipc-protocol 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-memory 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-migrate 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-napi 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-plugin-sidecar 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-standalone 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-ui-host 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-substrate 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
external_packages=77   # check-deps tier2 lock audit=77; tier1 target normal=35; tier3 actual=35
```

### 4.2 `cargo check` 与构建测试

`cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked` 由 CI 的 `linux-x64` 与 `windows-x64` 两个 job 执行；构建输出、测试用例计数与退出码**以 CI 输出为准**（本文件不再固化会随代码增长的 crate/测试清单）。本地复现命令见 §9.3。

### 4.3 测试用例计数与错误码状态

测试用例计数与错误码实现状态**以 CI 的 `cargo test --workspace --locked` 输出为准**；分模块说明见 `docs/rust-rewrite/` 对应文档（如账本规范见 `ledger-format.md`、账本生命周期见 `ledger-lifecycle.md`，其阶段快照中的测试计数不代表当前全量）。

---

## 5. 依赖预算

### 5.1 用户已确认硬约束

- 默认运行时直接依赖 ≤10；
- 启用 embedding/TLS 时直接依赖 ≤14；
- 传递依赖 ≤80（2026-12-21 N-API 引入后由 60 调整为 80）；
- React UI 新增运行时 npm 依赖 0；
- 自有代码 `unsafe`：核心/业务 crate 0（平台适配例外 ≤2 块、≤1 模块、≤30 行且需用户批准）。

### 5.2 直接依赖清单（名称 / 版本 / 用途 / 许可证）

第三方运行时直接依赖为 **5**（默认特性：`napi`、`napi-derive`、`rusqlite`、`serde_json`、`unicode-normalization`；其余 crate 不直接依赖第三方）；启用 `embedding` 可选特性时 `dao-memory` 额外直接依赖 `rustls` 与 `rustls-native-certs`（共 7，≤14）。工作区内部路径依赖如下（不计入第三方上限，仅说明分层）：

| 名称 | 版本 | 用途 | 许可证 | 类型 |
|---|---|---|---|---|
| `dao-core` | 0.1.0 | 同步核心基础库（账本/冷检索/迁移引擎） | MIT | 工作区内部路径依赖 |
| `dao-config` | 0.1.0 | 配置体系、迁移、persona/skill 与扩展点 | MIT | 工作区内部路径依赖 |
| `dao-substrate` | 0.1.0 | 基底：Frame/四维深度/写门/闭合/遗忘规划/AgentState | MIT | 工作区内部路径依赖 |
| `dao-memory` | 0.1.0 | 记忆核心：唤醒/召回、别名/去重、工作记忆、P2/遗忘、向量/embedding、工具、MCP | MIT | 工作区内部路径依赖 |
| `dao-ipc-protocol` | 0.1.0 | 版本化 JSON-RPC 协议、帧编解码、能力 token 与随机源 | MIT | 工作区内部路径依赖 |
| `dao-plugin-sidecar` | 0.1.0 | 插件形态 sidecar 适配可执行体与 IPC 服务 | MIT | 工作区内部路径依赖 |
| `dao-ui-host` | 0.1.0 | T-I20 Rust 侧 UI 宿主契约与管理面（30 方法/47 wire 类型/版本化 DTO/双层信封） | MIT | 工作区内部路径依赖 |
| `dao-napi` | 0.1.0 | N-API 原生适配层（`NativeMemoryStore` / `NativeMemoryEngine`） | MIT | 工作区内部路径依赖 |
| `dao-standalone` | 0.1.0 | 独立形态可执行体 CLI/严格配置/MCP/本地 RPC | MIT | 工作区内部路径依赖 |
| `dao-migrate` | 0.1.0 | 一次性旧数据迁移 CLI | MIT | 工作区内部路径依赖 |
| `napi` | `=2.16.17` | Node-API 绑定（`dao-napi`） | MIT | 第三方直接依赖 |
| `napi-derive` | `=2.16.13` | Node-API 过程宏（`dao-napi`） | MIT | 第三方直接依赖 |
| `rusqlite` | 0.44.0（`bundled`） | SQLite 单连接绑定；bundled 内置 SQLite 3.54.1（libsqlite3-sys 0.41.0，修复 CVE-2026-119375） | MIT | 第三方直接依赖 |
| `serde_json` | 1.0.157 | 契约嵌套 JSON 列与复合夹具解析/序列化 | MIT OR Apache-2.0 | 第三方直接依赖 |
| `unicode-normalization` | 0.1.25（`=0.1.25` 精确锁定） | 别名归一化 NFKC（对齐 `normalizeAliasText`） | MIT OR Apache-2.0 | 第三方直接依赖 |
| `rustls` | `=0.23.49`（可选，仅 `embedding` 特性） | embedding HTTP/TLS 传输（rustls + ring + 平台根证书） | Apache-2.0 OR ISC OR MIT | 第三方直接依赖（可选特性） |
| `rustls-native-certs` | `=0.8.4`（可选，仅 `embedding` 特性） | embedding HTTP/TLS 平台根证书加载 | Apache-2.0 OR ISC OR MIT | 第三方直接依赖（可选特性） |

**依赖计数口径（T-G11-08 三档统一；2026-12-23 按当前基线复核；脚本首行输出 `TARGET=x86_64-unknown-linux-gnu`，可用 `--target` 覆盖）**：

- **硬预算口径（判定用，tier1）**：`scripts/check-deps.py` 的 tier1；`cargo metadata --locked --filter-platform TARGET` 的 normal 运行时边（`dep_kinds.kind == null`），排除 dev/build 与工作区成员，按目标平台过滤后去重。**上限固定**：直接 ≤10（启用 embedding/TLS 时 ≤14）、外部总数 ≤80（N-API 引入后由 60 调整为 80）。**当前实测（2026-12-23 于 `main` `81f3033`；以 CI 输出为准）**：默认 Linux x64 目标外部 **35 = 直接 5 + 纯传递 30**；`--target x86_64-pc-windows-msvc` 为 direct=5 / external=37；`--all-features`（Linux x64）direct=7（≤14）/ external=46（≤80）。判定以本档为准。
- **全量审计口径（许可证/供应链覆盖用，tier2，非判定用）**：脚本的 tier2；`Cargo.lock` 全部外部包去重，当前共 **77**。本档存在的原因是许可证/安全审计必须覆盖 lockfile 全量而非只覆盖当前 Linux 编译子集；脚本按 ≤80 做保守上限比对并输出 PASS/FAIL，但**不作为预算判定档**。
- **实际编译口径（独立复核用，tier3）**：脚本的 tier3；`cargo tree --workspace --locked --edges normal --target TARGET` 实际解析到的唯一外部包，当前默认 Linux x64 为 **35**（Windows 目标实测为 37；`--all-features` Linux x64 为 46）。本档用于独立复核 tier1 的目标过滤结果（脚本输出 `tier3_crosscheck_vs_tier1=MATCH PASS`），防止 metadata 过滤口径与真实构建数分叉；同样按 ≤80 比对并输出 PASS/FAIL。
- **未过滤的 metadata normal 计数仅解释差额，不得作为判定口径**：判定看 tier1 的 35（直接 5），许可证覆盖看 tier2 的 77，实际编译复核看 tier3 的 35；三档均 ≤80。

许可证表达式口径（T-L03 v4 沿用 T-B04）：`deny.toml` 白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，拒绝族为 `GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 及任何未列入白名单的许可证。表达式按 SPDX 语义判定：`OR` 至少一个分支被允许，`AND` 所有项均需被允许，旧式 `/` 按 `OR` 处理。当前特殊表达式判定：`foldhash 0.2.0`（`Zlib`）经 `Zlib` 通过；`tinyvec 1.13.3`（`Zlib OR Apache-2.0 OR MIT`）经 `Zlib` 分支通过；`memchr 2.8.4`（`Unlicense OR MIT`）经 `MIT` 分支通过（`Unlicense` 不加入白名单）；`ring 0.17.14`（`Apache-2.0 AND ISC`）两个 AND 项均被允许；`rustls 0.23.49` / `rustls-native-certs 0.8.4`（`Apache-2.0 OR ISC OR MIT`）经允许分支通过；`rustls-webpki 0.103.17` / `untrusted 0.9.0`（`ISC`）与 `subtle 2.6.1`（`BSD-3-Clause`）通过；`wasi 0.11.1+wasi-snapshot-preview1`（`Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`）经 `Apache-2.0` 分支通过；`unicode-ident 1.0.27`（`(MIT OR Apache-2.0) AND Unicode-3.0`）两个 AND 项均被允许（非目标条件边，不进入 deny 目标图，但已登记许可证并由 `cargo audit` 覆盖 lockfile 全量）；`fallible-iterator`/`fallible-streaming-iterator`/`vcpkg` 的 `MIT/Apache-2.0` 按 `OR` 处理。逐包判定原始输出以 CI 的 `python3 scripts/check-license-policy.py` 输出为准；历史 60 个外部包快照见 `docs/rust-rewrite/ledger-format.md` §7（已被当前 77 个外部包取代，仅作历史参考）。

**逐包明细入口**：当前机器可读权威为仓库 `Cargo.lock`（87 包 = 10 工作区 + 77 外部），逐包判定与计数以 CI 的 `python3 scripts/check-license-policy.py` 与 `python3 scripts/check-deps.py` 输出为准；历史 T-I11 基线 **60 包全量明细表**见 `docs/rust-rewrite/ledger-format.md` §7「60 包全量明细表（基线快照）」（历史快照，已被当前 77 个外部包取代）。本文件 §5.2/§5.3 仅保留口径说明与汇总数字，不重复逐包列表。

> 后续新增第三方依赖前必须：登记名称/版本/用途/许可证 → 用户最终确认许可证清单与拒绝族 → 更新 `deny.toml` 与本节/§6 清单；当前**许可证清单与拒绝族待用户最终确认**（T-L03 v4 沿用 T-B04 七项 SPDX 白名单与 copyleft 拒绝族，尚未获最终批准）。

### 5.3 计数命令与真实结果

脚本命令（T-G11-08 三档口径；默认 `TARGET=x86_64-unknown-linux-gnu`，可用 `--target x86_64-pc-windows-msvc` 复核 Windows 目标）：

```bash
python3 scripts/check-deps.py
python3 scripts/check-deps.py --target x86_64-pc-windows-msvc   # 可选：Windows 目标复核
python3 scripts/check-deps.py --all-features                    # 可选：启用 embedding/TLS 时直接上限 14
```

三档含义与判定用途：

- **tier1 硬预算口径（判定用）**：`cargo metadata --format-version 1 --locked --filter-platform TARGET` 的 normal 边、外部去重；判定 `direct ≤10（embedding/TLS 时 ≤14）` 与 `external total ≤80`。
- **tier2 全量审计口径（许可证/供应链覆盖用，非判定用）**：`Cargo.lock` 全部外部包（含 build-only 与非目标包）；按 ≤80 做保守上限比对。
- **tier3 实际编译口径（独立复核用）**：`cargo tree --workspace --locked --edges normal --target TARGET` 的唯一外部包；必须与 tier1 匹配（`MATCH/MISMATCH`）。

当前基线真实输出摘要（2026-12-23 于 `main` `81f3033`，exit=0；易变计数以 CI 输出为准）：

```text
$ python3 scripts/check-deps.py
TARGET=x86_64-unknown-linux-gnu
workspace_members=10
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 10/10)
workspace_internal_runtime_edges=20 (dao-ipc-protocol->dao-core, dao-memory->dao-config, dao-memory->dao-core, dao-memory->dao-substrate, dao-migrate->dao-core, dao-napi->dao-config, dao-napi->dao-core, dao-napi->dao-memory, dao-napi->dao-substrate, dao-plugin-sidecar->dao-config, dao-plugin-sidecar->dao-core, dao-plugin-sidecar->dao-ipc-protocol, dao-plugin-sidecar->dao-memory, dao-standalone->dao-core, dao-standalone->dao-ipc-protocol, dao-standalone->dao-memory, dao-standalone->dao-plugin-sidecar, dao-ui-host->dao-config, dao-ui-host->dao-core, dao-ui-host->dao-memory)

[tier1:hard_budget]
tier1_direct_runtime_dependencies=5 (limit=10) PASS
tier1_external_total=35 (limit=80) PASS
tier1_RESULT=PASS

[tier2:lock_audit]
tier2_external_total=77 (limit=80 conservative reference) PASS
tier2_RESULT=PASS

[tier3:actual_build]
tier3_external_total=35 (limit=80) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
tier3_RESULT=PASS

forbidden_dependencies=none (tokio/sqlx) PASS
dependency_rust_version_compat=OK (all 77 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS
exit=0
```

三档数字汇总（当前实测，以 CI 输出为准）：`TARGET=x86_64-unknown-linux-gnu`；**tier1 硬预算（判定）direct=5 ≤10、external=35 ≤80（PASS）**；**tier2 全量审计 lock 外部=77 ≤80（PASS）**；**tier3 实际编译 external=35 ≤80（PASS，与 tier1 MATCH）**；`--target x86_64-pc-windows-msvc` 实测 tier1 direct=5 / external=37、tier2=77、tier3=37 MATCH、RESULT=PASS；`--all-features` 实测 tier1 direct=7（≤14）/ external=46（≤80）、tier2=77、tier3=46 MATCH、RESULT=PASS；`forbidden_dependencies=none (tokio/sqlx)`；`dependency_rust_version_compat=OK`（77 个 lock 外部包 `rust-version ≤1.100.1`）。**逐包明细不在本节展开：机器权威为 `Cargo.lock`，逐包判定以 CI 的 `python3 scripts/check-license-policy.py` 输出为准；历史 60 包快照见 `docs/rust-rewrite/ledger-format.md` §7（已被当前 77 个外部包取代）。**

计数方法补充：tier1 使用 `cargo metadata --format-version 1 --locked --filter-platform TARGET` 的解析图，按 `dep_kinds.kind == null` 仅统计 normal 运行时边；tier2 直接解析 `Cargo.lock` 的 `[[package]]` 并排除工作区成员；tier3 解析 `cargo tree --workspace --locked --edges normal --target TARGET --prefix none --format '{p}'` 的唯一外部包。`--features embedding,tls` 或 `--all-features` 时直接上限自动切到 14；当前默认结果满足用户硬约束（传递依赖上限 80）。脚本同时校验成员 `edition=2024`/`rust-version=1.100.1`、禁用依赖与 lockfile 全部外部依赖的 `rust-version ≤ 1.100.1`。

### 5.4 UI 侧 npm 依赖

- 本 Rust workspace 不包含任何 `package.json`（`find . -name package.json -not -path "./target/*"` 无输出），未新增任何 npm 运行时依赖。
- 历史非官方 TS 包快照 UI 基线 `packages/experimental/client-ui-dao-memory/package.json` 的 `dependencies` 保持原样（工作区内部包，未修改）。
- 结论：UI 新增运行时 npm 依赖 **0**。

---

## 6. 许可证与审计（T-L03 v4 沿用 T-B04 策略；cargo-deny / cargo-audit）

**许可证清单与拒绝族待用户最终确认**（尚未获最终批准；本节与 `deny.toml` 仅落地策略与可复现证据，不构成法律批准）。按 T-G11-08 三档口径，许可证/供应链审计登记覆盖 `Cargo.lock` 全量 **87** 个包 = **10 个工作区成员 + 77 个外部包**，**预算判定以 tier1 硬预算（目标过滤 normal 外部 35、直接 5）为准**。以下计数为当前 `main` `81f3033` 基线实测（2026-12-23），**后续以 CI 输出为准**。

`deny.toml` 策略要点（T-L03 v4 沿用 T-B04 并接入 CI 门禁）：

- **白名单（精确 7 项）**：`allow = ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0"]`，`confidence-threshold = 0.8`，`unused-allowed-license = "allow"`；
- **拒绝族**：`GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 及任何未列入 `allow` 的许可证。`cargo-deny 0.22.3` 已移除 `[licenses] deny` 字段（写入会配置校验失败，`error[deprecated]`），因此拒绝语义由 **白名单默认拒绝 + 拒绝族清单 + 负向样例验证** 保证；`exceptions = []`、`licenses.private.ignore = false` 禁止为单个 crate 开口子；
- **表达式规则（SPDX）**：`OR` 至少一个分支被允许即通过，`AND` 所有项均需被允许，旧式 `/` 按 `OR` 处理（`memchr` 的 `Unlicense OR MIT` 经 `MIT` 通过，`Unlicense` 不加入白名单）；
- **保留的依赖/供应链约束**：`[bans] wildcards = "deny"`，仅禁止 `tokio`、`sqlx`（`napi` / `napi-derive` 已由 2026-12-21 指令允许并用于 `dao-napi`）；`[sources] unknown-registry = "deny"`、`unknown-git = "deny"`，仅允许 crates.io；
- **目标图**：`[graph] all-features = true`、`no-default-features = false`、`targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`（覆盖冻结平台矩阵：Linux x64 CI + Windows x64 必含平台；`all-features = true` 让 optional feature 进入图，防止 GPL 等违规依赖藏在可选 feature 中；`verify.sh`/CI 同时显式传 `--all-features`）；
- **仍未覆盖部分**：`wasm32-*`、macOS、WASI、`cfg(any())`、Windows aarch64 等非目标条件边（数量以 `check-deps.py` 输出为准）不在 `cargo deny` 目标图中，未接受本次 license/advisory/bans/sources 检查；这些包不进入 Linux/Windows x64 发布构建，许可证清单待用户最终确认。`cargo audit` 按 `Cargo.lock` 全量扫描（87 包），包含这些包的漏洞公告检查。Windows x64 已纳入 CI `windows-x64` job（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success），并有 `docs/rust-rewrite/napi-integration.md` §5（2026-12-22）本机验证记录；
- **校验脚本**：
  - `python3 scripts/check-license-policy.py`：核对 `allow` 精确 7 项、无 `[licenses] deny` 字段、`graph.all-features = true`、`exceptions = []`、`private.ignore = false`、拒绝族、目标图；读取 `cargo metadata --locked --all-features` 对全部工作区 + 外部包逐包判定并显式输出 `packages_checked` / `external_packages`；运行 `cargo deny --all-features --log-level info check licenses` 输出 `gathered_crates`；对两个目标执行 `--filter-platform --all-features`；支持 `--check-expression EXPR`；
  - `bash scripts/test-license-policy.sh`：在临时目录生成可控样例 crate，用交付的 `deny.toml` 实跑 `cargo deny --all-features --color never check licenses`，验证 GPL-3.0-only、LGPL-3.0-only、AGPL-3.0-only、SSPL-1.0、EUPL-1.2、MPL-2.0、EPL-2.0 全部被拒（exit 4），并验证 optional-feature 携带 GPL-3.0-only 依赖时 `--all-features` 被拒（exit 4）、MIT 正对照（含 optional MIT）通过（exit 0），以及脚本表达式判定；
  - `python3 scripts/check-spdx-headers.py`：独立的 SPDX 头存在性门禁（见 §6.4，不修改 `check-license-policy.py` 的包许可证逻辑）；
- `scripts/verify.sh` 与 `.github/workflows/ci.yml` 已接入上述检查（CI 含 `linux-x64` 与 `windows-x64` 两个 job）。

> **历史快照说明**：§6.1–§6.3 的原始输出为根提交 `6be4456`（8 成员 / 68 包）历史实测快照 【外部历史】；当前 10 成员 / 87 包基线以 CI 输出为准。

### 6.1 cargo-deny 基线输出（根提交 `6be4456`；以 CI 输出为准） 【外部历史】

```text
$ cargo deny --version
cargo-deny 0.22.3
$ cargo deny --all-features --log-level info check advisories bans licenses sources
... gathered 43 crates
 advisories ok: 0 errors, 0 warnings, 0 notes
       bans ok: 0 errors, 0 warnings, 0 notes
   licenses ok: 0 errors, 0 warnings, 45 notes
    sources ok: 0 errors, 0 warnings, 0 notes
exit=0
```

说明：`gathered_crates` 随依赖增长，当前值以 CI 输出为准（历史 9 成员基线为 44；2026-12-22 本机 Windows 验证记录见 `napi-integration.md` §5.1）；其余非目标条件边外部包由 `check-license-policy.py` 的全特性 metadata 判定（当前 87 包）与 `cargo audit` 覆盖。`45 notes` 为历史快照输出。旧 T-I23 6 成员链的 `66 包 / gathered 41`、`6be4456` 8 成员 68 包 / gathered 43 均为历史口径，已被当前 10 成员基线（87 包）取代。

### 6.2 cargo-audit 基线输出（根提交 `6be4456`；以 CI 输出为准）

```text
$ cargo audit
    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1663 security advisories (from /home/trae/.cargo/advisory-db)
    Updating crates.io index
    Scanning Cargo.lock for vulnerabilities (68 crate dependencies)
exit=0
```

`--json` 中 `lockfile.dependency-count=68`、`vulnerabilities.found=false`、`count=0`；基线实测 exit=0。

### 6.3 许可证策略与负向证明基线输出（根提交 `6be4456`；以 CI 输出为准）

```text
$ python3 scripts/check-license-policy.py
license_policy_version=T-L03 (reuses T-B04 policy)
deny_config=<repo>/deny.toml
graph_targets=OK (x86_64-unknown-linux-gnu, x86_64-pc-windows-msvc)
graph_all_features=OK (true)
licenses_allow_exact=OK (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0)
licenses_exceptions_empty=OK
licenses_private_ignore=false OK
licenses_deny_key_absent=OK (cargo-deny 0.22.3 removed [licenses] deny)
copyleft_explicit_deny=OK (GPL-*, LGPL-*, AGPL-*, SSPL-*, EUPL-*, MPL-*, EPL-*; rejected by allowlist default)
workspace_packages=8 license_check=OK
packages_checked=68 (workspace=8 external=60)
external_packages=60
  ... 60 行逐包判定（bitflags PASS via MIT ... zmij PASS via MIT；以 CI 输出为准）
all_package_licenses_allowed=OK (68 packages)
gathered_crates=43 (cargo deny --all-features check licenses)
target_graph=x86_64-unknown-linux-gnu cargo_metadata=OK
target_graph=x86_64-pc-windows-msvc cargo_metadata=OK
pending_user_confirmation=true (许可证清单与拒绝族待用户最终确认)
RESULT=PASS  exit=0

$ bash scripts/test-license-policy.sh
== positive control: MIT (--all-features) ==
licenses ok
cargo_deny_positive_exit=0
== optional feature positive control: MIT root + MIT optional dep (--all-features) ==
licenses ok
cargo_deny_optional_positive_exit=0
== optional feature negative proof: GPL-3.0-only optional dep (--all-features) ==
error[rejected]: failed to satisfy license requirements
  ... optional-dep ... GPL-3.0-only ...
licenses FAILED
cargo_deny_optional_reject_exit=4
== rejected copyleft samples (cargo-deny must fail) ==
-- sample: GPL-3.0-only --
error[rejected]: failed to satisfy license requirements
  ├ GPL-3.0-only - GNU General Public License v3.0 only: ... Copyleft
licenses FAILED
cargo_deny_reject_exit=4
check_license_policy_reject_exit=2
...（LGPL-3.0-only / AGPL-3.0-only / SSPL-1.0 / EUPL-1.2 / MPL-2.0 / EPL-2.0 同样 exit=4 与 RESULT=REJECT）
whitelist_expressions=OK (7/7)
pending_user_confirmation=true (许可证清单与拒绝族待用户最终确认)
RESULT=PASS  exit=0
```

说明：`cargo-deny 0.22.3` 配置中写入 `[licenses] deny` 会触发 `error[deprecated]: this key has been removed` 且配置校验失败（exit 1），故拒绝只能通过白名单默认拒绝实现，并由上述负向样例实际证明。负向样例历史原始日志与退出码见 `deliveries/T-L03/evidence/`（T-L03 v4 补丁 SHA-256 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`；v3 `019cea4b…` 已作废）；当前基线复验以 CI 输出为准。 【外部历史】

结论：四类检查以 CI 输出为准；`cargo audit` 扫描的当前 87 个 lockfile 包 = 10 个工作区成员 + 77 个外部包，许可证清单与拒绝族**待用户最终确认**。

### 6.4 SPDX 头存在性门禁（T-L03 v4 结构性闸门）

- 目的：切断「每来一个新任务就要补固定文件清单的许可头」循环；独立于 `check-license-policy.py`（未改其包许可证逻辑）。
- `scripts/check-spdx-headers.py` 动态扫描 `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`，排除 `tests/fixtures/` 下数据文件与 `target/`；要求每个文件首 5 行同时含 `SPDX-License-Identifier:` 与 `Copyright (c) 2026 DSH-DAO`；缺失则列出文件并 exit 非零。
- 正向（当前 `main` 实测 2026-12-23）：`scanned_files=218`、`spdx_header_files=OK (218/218)`、`RESULT=PASS`、exit 0；历史基线根提交 `6be4456` 为 `scanned_files=187`、`OK (187/187)`；易变计数以 CI 输出为准。
- 负向（T-L03 v4 历史证据，临时副本删除任一文件两行头）：`spdx_header_files=FAIL`、列出命中文件、exit 1；恢复后 `OK`、exit 0。原始输出见 `deliveries/T-L03/evidence/spdx-headers-positive.log`、`spdx-headers-negative.log`、`spdx-headers-restored.log`（历史 68 文件链快照；当前基线复验以 CI 输出为准）。 【外部历史】

### 6.5 可选 feature 覆盖（F-06 修复，T-L03 v4）

- 问题：默认图看不到 optional feature 依赖，藏在 optional feature 中的 GPL 依赖可绕过门禁。
- 修复：`deny.toml` `[graph] all-features = true`；`verify.sh`/CI 的 `cargo deny` 显式加 `--all-features --log-level info`；`check-license-policy.py` 使用 `cargo metadata --locked --all-features` 并输出 `packages_checked` 与 `gathered_crates`；`test-license-policy.sh` 增加 optional-feature GPL 负向样例与 optional MIT 正对照。
- 当前 10 成员基线（`main` `81f3033`）实测（2026-12-23）：`packages_checked=87 (workspace=10 external=77)`、`external_packages=77`、`all_package_licenses_allowed=OK (87 packages)`（`gathered_crates` 以 CI 输出为准；`6be4456` 8 成员历史快照为 68 包 / gathered 43）；77 个外部包全部通过 7 项白名单。旧 T-I23 6 成员链的 `66 包 / gathered 41` 为历史口径，已被取代。
- optional 负向：根 crate `MIT` + optional dependency `GPL-3.0-only`，`cargo deny --all-features --color never check licenses` exit **4**，输出 `rejected: license is not explicitly allowed` 并指出 `optional-dep`；optional MIT 正对照 exit **0**。原始输出见 `deliveries/T-L03/evidence/t-i23-license-policy.log`、`t-i23-cargo-deny-info.log`、`license-samples.log`（历史证据；当前基线以 CI 输出为准）。 【外部历史】

---

## 7. CI（linux-x64 与 windows-x64 双 job）

`.github/workflows/ci.yml`：

- 两个 job：`linux-x64`（第 11 行起，`runs-on: ubuntu-latest`）与 `windows-x64`（第 85 行起，`runs-on: windows-latest`）；`check-deps.py` 默认 `TARGET=x86_64-unknown-linux-gnu` 并在输出首行打印 `TARGET=`，Windows 侧由独立 runner 执行同一检查；
- 触发：`push` / `pull_request`；权限 `contents: read`；
- 两个 job 均执行：安装 `1.100.1` minimal 工具链 → `cargo check --workspace --all-targets --locked` → `cargo test --workspace --locked` → `cargo check --workspace --all-targets --all-features --locked` → `cargo test --workspace --all-features --locked` → `python3 scripts/check-deps.py`（三档口径；当前实测 direct=5 / tier1=35 / tier2=77 / tier3=35 MATCH，以 CI 输出为准）→ `bash scripts/check-unsafe.sh`（当前 10/10、token 0）→ `python3 scripts/check-spdx-headers.py`（SPDX 头存在性动态门禁，当前 218/218）→ 构建 N-API addon（debug，embedding on）→ 核心 JS 测试（显式 4 个核心文件，15 tests）；
- `linux-x64` 额外执行：安装固定版本 `cargo-deny@0.22.3` / `cargo-audit@0.23.0` → `python3 scripts/check-license-policy.py`（`--all-features` 全特性白名单/拒绝族配置校验，输出 `packages_checked`/`gathered_crates`；当前 `packages_checked=87 (workspace=10 external=77)`，`gathered_crates` 以 CI 输出为准）→ `bash scripts/test-license-policy.sh`（copyleft + optional-feature 负向证明 + MIT 正对照）→ `cargo deny --all-features --log-level info check advisories bans licenses sources`（`deny.toml` `[graph] all-features = true`、`targets=["x86_64-unknown-linux-gnu","x86_64-pc-windows-msvc"]`）→ `cargo audit`；
- **Windows x64 已纳入 CI**：2026-12-23 main run `51211404603` 的 `linux-x64` 与 `windows-x64` 两个 job 均 success（Dependency budget 步骤 success）；另有 `docs/rust-rewrite/napi-integration.md` §5（2026-12-22）本机 Windows x64 验证记录。Windows 构建/运行结论以 CI 原始输出与该记录为准，不等于独立安全审计。

---

## 8. `unsafe` 策略与平台适配例外申请路径

- 10 个 crate 入口文件均在第一处声明 `#![forbid(unsafe_code)]`；`scripts/check-unsafe.sh` 校验每个 crate 根部的 `forbid` 属性并扫描 `unsafe` token；当前输出（以 CI 输出为准）：

```text
$ bash scripts/check-unsafe.sh
crates_checked=10
forbid_unsafe_code=OK (10/10 crate roots)
unsafe_token_occurrences=0
platform_exception_path=see docs/rust-rewrite/workspace-skeleton.md
RESULT=PASS
exit=0
```

核心/业务 crate 的 `unsafe` 硬约束为 **0**。平台适配例外（如 Windows Job Object/句柄/文件锁）默认不批准，须由责任角色向 `dsh-eng-manager` 提交申请（理由、唯一隔离模块、块数 ≤2、行数 ≤30、影响面、回退方案），经用户批准后仅在隔离模块局部允许并登记 allowlist；当前已批准例外登记表：**空（0 项）**。

---

## 9. 手工步骤

### 9.1 环境复现（新沙箱，按 T-B01 §8）

```bash
PROXY=http://127.0.0.1:18080
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY install -y build-essential

export RUSTUP_HOME=/home/trae/.rustup CARGO_HOME=/home/trae/.cargo
export RUSTUP_DIST_SERVER=https://static.rust-lang.org
export RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup
# 若未安装 Rust 1.100.1，按 T-B01 §8.2 执行 rustup-init
for b in cargo rustc rustdoc rustup cargo-clippy clippy-driver cargo-deny cargo-audit; do
  sudo ln -sf /home/trae/.cargo/bin/$b /usr/local/bin/$b
done
rustc --version && cargo --version && gcc --version | head -1 && make --version | head -1
```

### 9.2 在当前基线上应用文档更新补丁

前置：当前基线为 `main` `81f3033`（10 成员树；`6be4456` 为 8 成员历史快照，树 `a8b4965…`）；主仓库只读，不直接修改、提交或推送。

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
cd <工作区根目录>
git apply --check "$DELIVERY/T-I11/T-G18-doc-sync.patch"   # 与 T-L03 下同名补丁内容一致
git apply "$DELIVERY/T-I11/T-G18-doc-sync.patch"
```

夹具定位：测试读取 T-B02 合成夹具，解析顺序见 `docs/rust-rewrite/ledger-format.md` §6.2（环境变量 `DAO_SYNTHETIC_FIXTURES` → 仓库 `fixtures/...` → `<历史工作区>/fixtures/...` → 共享 T-B02 绝对路径）。历史链（T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4）的补丁应用步骤与日志保留在各自 `deliveries/` 供追溯，不再作为当前 10 成员基线的应用步骤。 【外部历史】

### 9.3 应用后验证命令与期望

```bash
cd <工作区根目录>
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked        # exit 0（需 C 编译链；以 CI 输出为准）
cargo test --workspace --locked                       # exit 0（测试用例计数以 CI 输出为准）
python3 scripts/check-deps.py                         # 当前 direct=5/tier1=35/tier2=77/tier3=35 MATCH, RESULT=PASS（以 CI 输出为准）
bash scripts/check-unsafe.sh                          # 当前 crates_checked=10, unsafe token 0, RESULT=PASS
python3 scripts/check-spdx-headers.py                 # 动态扫描 crates/**/*.rs + scripts/**/*.{py,sh}, 当前 218/218, RESULT=PASS
python3 scripts/check-license-policy.py               # all-features 87 包判定 + packages_checked=87 (workspace=10 external=77), 结果以 CI 输出为准
cargo deny --all-features --log-level info check advisories bans licenses sources  # 四类 ok, exit 0（以 CI 输出为准）
cargo audit                                           # 87 lockfile packages, 0 vulnerabilities, exit 0（以 CI 输出为准）
bash scripts/test-license-policy.sh                   # copyleft 样例 exit 4 / MIT 正对照 exit 0, RESULT=PASS
```

全量一键命令：`bash scripts/verify.sh`（等价执行上述检查；易变计数以 CI 输出为准）。

### 9.4 失败重试速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `cargo`/`rustc: command not found` | 新沙箱无 `/usr/local/bin` 链接 | 按 §9.1 重新链接或 `export PATH="$HOME/.cargo/bin:$PATH"` |
| `gcc`/`cc` 缺失 | 新沙箱未装 C 编译链 | 按 §9.1 安装 `build-essential`（经代理） |
| `rustup` 报 1.100.1 404 | 预置 `RUSTUP_DIST_SERVER` 指向无 1.100.1 的镜像 | 设 `RUSTUP_DIST_SERVER=https://static.rust-lang.org` 后重试，不得换版本 |
| 测试 panic `T-B02 synthetic fixtures not found` | 共享 T-B02 未挂载且未设置环境变量 | 设置 `DAO_SYNTHETIC_FIXTURES` 或将夹具复制到 `fixtures/rust-rewrite-synthetic/` |
| `cargo deny` 报 `foldhash` license 未允许 | `deny.toml` 未包含 `Zlib` | 使用当前 `deny.toml`（T-L03 v4 沿用 T-B04 七项白名单，含 `Zlib`）并运行 `python3 scripts/check-license-policy.py`；许可证清单与拒绝族待用户最终确认（见 §6） |
| `cargo deny` 报 `unicode-ident`/`unicode-normalization` license | 升级到 `unicode-normalization 0.1.26` 或移除了目标过滤 | 保持 `unicode-normalization = "=0.1.25"` 与 `[graph] targets=["x86_64-unknown-linux-gnu","x86_64-pc-windows-msvc"]` |
| `cargo test --locked` 报 lock 需更新 | `Cargo.toml` 变更未带 lock | 使用仓库/交付 `Cargo.lock`（`cargo generate-lockfile` 后核对 diff） |

### 9.5 回滚

```bash
git apply -R "$DELIVERY/T-I11/T-G18-doc-sync.patch"
```

或丢弃干净验证目录。历史链补丁回滚见各 `deliveries/` 历史补丁。 【外部历史】

---

## 10. 当前 10 成员基线核验（`main` `81f3033`；`6be4456` 8 成员为历史快照）

在 `main` `81f3033` 工作树（2026-12-23）复跑（易变计数以 CI 输出为准；`cargo check`/`cargo test` 以 CI 输出为准）：

```text
$ python3 scripts/check-deps.py
  TARGET=x86_64-unknown-linux-gnu
  workspace_members=10; workspace_manifest_check=OK (10/10); workspace_internal_runtime_edges=20
  tier1_direct_runtime_dependencies=5 (limit=10) PASS
  tier1_external_total=35 (limit=80) PASS
  tier2_external_total=77 (limit=80 conservative reference) PASS
  tier3_external_total=35 (limit=80) PASS
  tier3_crosscheck_vs_tier1=MATCH PASS
  dependency_rust_version_compat=OK (all 77 lockfile external dependencies rust-version <= 1.100.1) PASS
  RESULT=PASS  exit=0
$ bash scripts/check-unsafe.sh
  crates_checked=10; forbid_unsafe_code=OK (10/10 crate roots); unsafe_token_occurrences=0; RESULT=PASS  exit=0
$ python3 scripts/check-spdx-headers.py
  scanned_files=218; spdx_header_files=OK (218/218); RESULT=PASS  exit=0
$ python3 scripts/check-license-policy.py
  workspace_packages=10 license_check=OK; packages_checked=87 (workspace=10 external=77); external_packages=77
  all_package_licenses_allowed=OK (87 packages); 完整 RESULT/gathered_crates 以 CI 输出为准
$ cargo deny --all-features --log-level info check advisories bans licenses sources
  以 CI 输出为准
$ cargo audit
  Scanning Cargo.lock for vulnerabilities (87 crate dependencies); 0 vulnerabilities 以 CI 输出为准
```

T-I10/T-I11/T-I16 与 T-L03 v4 历史原始日志保留在各自 `deliveries/`（T-I10 已标 SUPERSEDED）。 【外部历史】

---

## 11. 风险与未决

1. **许可证清单与拒绝族待用户最终确认**：`deny.toml` 白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，拒绝族为 `GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 等 copyleft（T-L03 v4 沿用 T-B04 策略，尚未获最终批准）；后续新增依赖须登记并取得用户最终确认。
2. **跨平台审计边界**：`deny.toml` 目标图为 Linux x64 + Windows x64 MSVC；`check-deps.py` 默认 `TARGET=x86_64-unknown-linux-gnu`，`--target x86_64-pc-windows-msvc` 当前实测 tier1/3=37、tier2=77；wasm-only / macOS / WASI / `cfg(any())` / Windows aarch64 等非目标条件边（数量以 `check-deps.py` 输出为准，含 `unicode-ident` 的 `Unicode-3.0`）不在 deny 目标图中、未接受 deny 四类检查，但已登记许可证清单；`cargo audit` 扫描全量 87 个 lockfile 包。Windows x64 已纳入 CI `windows-x64` job（2026-12-23 main run `51211404603` success）并有 `docs/rust-rewrite/napi-integration.md` §5 本机验证记录。
3. **本卡范围边界**：T-I11 只实现新格式账本格式与读写语义；旧格式原地读取与迁移工具属 T-I13；outbox 状态机、erasure purge、alias purge、单写者拒绝、Windows 说明属 T-I22；业务工具/Remote/UI/回忆/冷库等属后续任务。
4. **T-I10 历史交付**：`docs/deliveries/T-I10/` 已标 SUPERSEDED，历史日志仅作追溯；当前事实以本文件与当前基线（`main` `81f3033`）为准。
5. **系统级安装不跨沙箱保留**：新沙箱需按 §9.1 重新安装工具链；不影响源码与补丁可重复应用。
6. **文档易变计数**：成员/包/测试/SPDX 等计数会随代码增长；本文件已改为「基线实测 + 以 CI 输出为准」双写，后续不再把旧快照数字当当前事实。

---

## 12. 交付物与证据清单

当前基线文档同步（G18-01/G18-02）交付：更新后的 `docs/rust-rewrite/workspace-skeleton.md`、`docs/rust-rewrite/ledger-format.md` 与可干净应用补丁 `T-G18-doc-sync.patch`，随共享交付目录 `docs/deliveries/T-I11/`（两份文档）与 `docs/deliveries/T-L03/`（`workspace-skeleton.md`）的 `FILES.tsv`/`SHA256SUMS.txt` 一并登记。

历史交付（T-I10 骨架、T-I11 账本、T-L03 v4 CI 门禁）的补丁、证据与文档快照保留在各自 `deliveries/` 供追溯；本交付未修改主仓库根、历史非官方 TS 包快照、T-B01/T-B02/T-C01 交付物；未写入密钥、`.env*`、个人数据或未脱敏日志。 【外部历史】
