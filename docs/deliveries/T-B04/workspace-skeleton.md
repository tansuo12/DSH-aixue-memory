# DSH-DAO Rust 工作区骨架与依赖预算报告（T-I10 + T-I11 同步版）

> 历史证据说明：本文为历史交付快照；构建机主目录路径中的账户名已脱敏为 `<用户>`，仅保留路径语义。

| 项 | 值 |
|---|---|
| 任务卡 | T-I10 Rust 工作区骨架与依赖预算；本文件由 T-I11 同步至当前权威状态（并完成 T-G11-03 清理），T-B04 同步许可证审计配置 |
| 责任角色 | 后端 |
| 同步日期 | 2026-12-20（Asia/Shanghai） |
| 权威副本 | `docs/deliveries/T-B04/workspace-skeleton.md`（与补丁内 `docs/rust-rewrite/workspace-skeleton.md` 逐字节一致）；`docs/deliveries/T-I11/` 保留 T-I11 交付时快照；T-I10 目录已标注 SUPERSEDED，历史原始输出保留在 `docs/deliveries/T-I10/` 供追溯 |
| 唯一主交付物 | T-B04：`deliveries/T-B04/T-B04-license-audit.patch`（本文件随 T-B04 补丁更新）；历史：T-I10 骨架补丁、T-I11 账本补丁 `T-I11-sqlite-ledger.patch` 【外部历史】 |
| 结论 | workspace 含 4 个成员 crate；工具链固定 1.100.1 / edition 2024；T-I11 后第三方直接依赖 **3**；`check-deps.py` 三档口径（默认 `TARGET=x86_64-unknown-linux-gnu`）：**硬预算（判定用，目标过滤 normal 外部）16**（直接 3 + 纯传递 13）、**全量审计（许可证覆盖，lockfile 外部）31**（16 目标 + 10 非目标 normal + 5 build-only）、**实际编译复核 16**（tier3 与 tier1 MATCH；Windows 目标 `--target x86_64-pc-windows-msvc` 同为 16/31/16）；未过滤的 26 仅用于解释差额、不作判定；三档均 ≤60；T-B04 按 MIT 兼容宽松白名单（7 项）落地 `deny.toml`，显式拒绝 GPL/AGPL/SSPL 等 copyleft（配置 + 脚本 + 可控样例可核对），`cargo deny check`（覆盖 Linux x64 + Windows x64 MSVC 目标）与 `cargo audit` 均 0 错误；**许可证清单状态：待用户最终确认**；4 个 crate `#![forbid(unsafe_code)]`，`unsafe` token 0；CI 仅 Linux x64，Windows 仅完成依赖图/许可证目标检查、运行时未实测 |

---

## 1. 结论

1. **工作区可编译可测试**：workspace 含 4 个成员 crate；`cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked` 在固定工具链 `1.100.1` 下退出码均为 0；测试用例计数与错误码实现状态见 §4.3 交叉引用。
2. **工具链与语言版本钉死**：`rust-toolchain.toml` 固定 `channel = "1.100.1"`；根与每个成员 `Cargo.toml` 均声明 `edition = "2024"`、`rust-version = "1.100.1"`。
3. **依赖预算可测量（T-G11-08 三档口径）**：`scripts/check-deps.py` 首行输出 `TARGET=x86_64-unknown-linux-gnu`（可用 `--target` 覆盖），并输出三档与 PASS/FAIL；第三方直接依赖 **3**（上限 10；启用 embedding/TLS 时上限 14 由脚本支持）；**硬预算口径（判定用，tier1）**目标过滤 normal 外部去重 **16**（直接 3 + 纯传递 13）；**全量审计口径（许可证/供应链覆盖用，tier2，非判定）**`Cargo.lock` 全部外部包 **31**（16 目标 normal + 10 非目标 normal + 5 build-only：`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`）；**实际编译口径（独立复核用，tier3）**目标过滤 `cargo tree` 外部 **16**（与 tier1 `MATCH PASS`）；未按 target 过滤的 metadata normal 计数 **26**（16 目标 + 10 非目标）只用于解释差额，**不得作为判定口径**；三档均 ≤60。禁止 `tokio` / `sqlx` / `napi` / `napi-derive`；UI 侧新增运行时 npm 依赖 **0**。
4. **许可证与审计跑通（T-B04）**：`deny.toml` 按 MIT 兼容宽松白名单精确允许 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，显式拒绝 GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL 等 copyleft（不在 allow 中由 allowlist 默认拒绝；`exceptions` 为空）；`scripts/check-license-policy.py` 复核配置/目标图/35 个包表达式，`scripts/test-license-policy.sh` 用 GPL/AGPL/SSPL 可控样例验证会被拒；`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]` 覆盖冻结平台矩阵；`cargo-deny 0.22.3` 通过 advisories/bans/licenses/sources 四类检查；`cargo-audit 0.23.0` 扫描 `Cargo.lock` 35 个包（4 工作区 + 31 外部）0 漏洞。**许可证清单状态：待用户最终确认（尚未获最终批准）**（wasm-only 可选链与 6 个 `cfg(any())` 条件边不在 `cargo deny` 目标图中，未覆盖说明见 §6.1；其许可证仍登记于 §6.2 与 `ledger-format.md` §7）。
5. **CI 仅 Linux x64**：`.github/workflows/ci.yml` 只有 `linux-x64` 一个 job；Windows x64 不纳入 CI，运行时行为由用户本地实测；`deny.toml` 已把 Windows x64 纳入许可证/依赖图检查，但不等于 Windows 构建/运行已验证。
6. **`unsafe` 为零**：4 个 crate 根部全部 `#![forbid(unsafe_code)]`，`scripts/check-unsafe.sh` 通过（`unsafe` token 0）；平台适配例外申请路径见 §8。
7. **干净目录可重复**：在空 git 仓库依次 `git apply --check`/`git apply` T-I10、T-I11、T-I22 与 T-B04 补丁后完整复跑，结果一致；补丁内文档与共享交付件逐字节一致（`cmp` exit 0）。
8. **范围边界**：T-I10 交付骨架；T-I11 在 `dao-core` 增加新格式 SQLite 账本（Q3=B：定义新格式，不做旧格式原地读取；迁移工具 T-I13；outbox 状态机、erasure purge、alias purge、单写者拒绝与 Windows 说明已转 T-I22）；T-B04 只落地许可证审计配置/脚本/文档，不新增第三方 crate、不改业务代码。本文件不代表完整记忆系统已可用。

### 验收条件对照（T-I10 原始条件 + T-I11 同步状态）

| # | 验收条件 | 结果 | 证据位置 |
|---|---|---|---|
| 1 | workspace 结构清晰，核心/适配/可执行分目录，README 说明职责与任务落点 | 通过 | §3、`README.md` |
| 2 | `rust-toolchain.toml` 钉 1.100.1；各 Cargo.toml 含 edition 2024 与 rust-version 1.100.1 | 通过 | §4 |
| 3 | `cargo check`、`cargo test` 全量通过并贴真实输出 | 通过（测试用例计数与错误码实现状态以 `ledger-lifecycle.md` 为准） | §4、§10 |
| 4 | 依赖预算可测量：直接依赖清单、计数命令与结果，证明 ≤10（或 ≤14）与 ≤60；UI 新增运行时 npm 依赖 0 | 通过（T-I11 后 direct=3；tier1 硬预算 16 / tier2 lock 审计 31 / tier3 实际编译 16，均 ≤60；判定以 tier1 16 为准） | §5 |
| 5 | `deny.toml` 按白名单跑通，`cargo-audit` 跑一次贴结果，显式标注许可证清单待用户确认 | 通过（T-B04 七项 MIT 兼容白名单；显式拒绝 copyleft；Linux+Windows 目标；可控样例验证拒绝）；**许可证清单状态：待用户最终确认** | §6 |
| 6 | CI 只在 Linux x64 跑 cargo test；Windows 不纳入 CI 仅标注待用户本地实测 | 通过 | §7 |
| 7 | `#![forbid(unsafe_code)]` 加在核心 crate，文档说明平台适配例外申请路径 | 通过 | §8 |
| 8 | 空仓库应用交付补丁/目录后重复得到相同结果，写清手工步骤 | 通过 | §9、§10 |

---

## 2. 环境与版本事实

按 T-B01 环境基线 §8 复现（新沙箱默认不含 gcc/cc/make 与 `/usr/local/bin/{rustc,cargo}` 链接）：

- C 编译链：`apt-get install -y build-essential`（经代理）；实测 `gcc (Debian 14.2.0-19) 14.2.0`、`GNU Make 4.4.1`。
- Rust：`RUSTUP_HOME=/home/<用户>/.rustup`、`CARGO_HOME=/home/<用户>/.cargo`，`1.100.1-x86_64-unknown-linux-gnu`；链接 `cargo/rustc/rustdoc/rustup/cargo-clippy/clippy-driver/cargo-deny/cargo-audit` 到 `/usr/local/bin`。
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
├── Cargo.toml                              # workspace 根（resolver = 3）
├── Cargo.lock                              # T-I11 后 35 包 = 4 工作区 + 31 外部（16 目标 normal + 10 非目标 normal + 5 build-only）
├── rust-toolchain.toml                     # channel = 1.100.1
├── deny.toml                               # cargo-deny：MIT 兼容宽松白名单 7 项，显式拒绝 copyleft，Linux x64 + Windows x64 MSVC 目标
├── LICENSE                                 # MIT
├── README.md                               # 结构、职责、后续任务落点与命令
├── .gitignore                              # 忽略 target/
├── .github/workflows/ci.yml                # 仅 Linux x64 CI
├── scripts/
│   ├── check-deps.py                       # 依赖预算/rust-version 检查
│   ├── check-license-policy.py             # 许可证白名单/拒绝 copyleft/目标图/依赖清单校验
│   ├── check-unsafe.sh                     # forbid(unsafe_code) 与 unsafe token 扫描
│   ├── test-license-policy.sh              # GPL/AGPL/SSPL 可控样例拒绝验证
│   └── verify.sh                           # 本地全量校验
├── crates/
│   ├── core/
│   │   └── dao-core/                       # 同步核心基础库；T-I11 新增 ledger 模块与测试
│   │       ├── src/ledger/                 # error/governance/model/schema/store/mod
│   │       └── tests/                      # common/ledger_fixtures/ledger_concurrency
│   ├── adapters/
│   │   ├── dao-ipc-protocol/               # 版本化 JSON-RPC 协议与 DTO（骨架/占位）
│   │   └── dao-plugin-sidecar/             # DSH 插件形态 sidecar 适配可执行体（骨架/占位）
│   └── bins/
│       └── dao-standalone/                 # 独立形态可执行体（骨架/占位）
└── docs/rust-rewrite/
    ├── workspace-skeleton.md               # 本文件（权威副本在 docs/deliveries/T-I11/）
    └── ledger-format.md                    # T-I11 新格式账本规范（含 U-04/U-05、T-G11-08 三档口径与 T-G11 修复）
```

### 3.1 各 crate 职责与任务落点

| 分层 | crate / 路径 | 当前职责 | 后续任务落点 |
|---|---|---|---|
| 核心 | `dao-core` / `crates/core/dao-core` | 同步核心基础库；T-I11 新格式 SQLite 账本（六表 + `ledger_meta`）；无宿主依赖/异步运行时，`#![forbid(unsafe_code)]` | T-I12 冷检索/BM25、T-I14 记忆核心、T-I15 基底/闭合/遗忘/P2/embedding 抽象、T-I16 配置体系；T-I22 承接 outbox 等后续能力 |
| 适配 | `dao-ipc-protocol` / `crates/adapters/dao-ipc-protocol` | 版本化 JSON-RPC 协议与共享 DTO 的纯类型层骨架 | T-I17 协议信封/版本/取消/错误码与 DTO |
| 适配 | `dao-plugin-sidecar` / `crates/adapters/dao-plugin-sidecar` | DSH 插件形态 sidecar 适配可执行体骨架（当前空入口） | T-I17 sidecar 可执行体；T-I19 插件形态接入 |
| 可执行 | `dao-standalone` / `crates/bins/dao-standalone` | 独立形态可执行体骨架（当前空入口） | T-I18 独立形态 CLI/严格配置/MCP/本地 RPC |
| 非 Rust（既有 TS） | DSH 仓库内 `dsh-plugin-adapter` 与 `client-ui-dao-memory` | 插件薄适配层与 React UI 保持 TypeScript；不在本 Rust workspace | T-I19 插件适配、T-I20 UI RPC 适配、T-I21 双形态联调；不新增运行时 npm 依赖 |

分层依赖方向（仅工作区内部路径依赖）：

```text
dao-standalone ─┬─> dao-ipc-protocol ──> dao-core
dao-plugin-sidecar ─┘
```

核心 crate 不反向依赖适配层或可执行层。

### 3.2 锁文件说明

`Cargo.lock` 由 Cargo 1.100.1 生成，`version = 4`。T-I10 骨架期只含 4 个工作区成员；T-I11 引入账本依赖后共 **35 个包 = 4 个工作区成员 + 31 个外部包**（Linux x64 目标 normal 16 个、非目标 normal 10 个、build-only 5 个：`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`）。对含可执行体的工作区应提交 lock 文件保证可重复构建；若接入主仓库时主仓库约定不提交 lock，按主仓库约定调整并在任务记录中说明。

---

## 4. 工具链、edition 与构建测试

### 4.1 固定文件与当前元数据

`rust-toolchain.toml`：

```toml
[toolchain]
channel = "1.100.1"
profile = "minimal"
```

根 `Cargo.toml` 与 4 个成员 `Cargo.toml` 均显式包含 `edition = "2024"`、`rust-version = "1.100.1"`、`license = "MIT"`、`publish = false`。`cargo metadata --locked` 当前实测摘要：

```text
workspace_members=4
resolved_packages=35   # 4 workspace + 31 external (16 target normal + 10 non-target normal + 5 build-only)
workspace: dao-core 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-ipc-protocol 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-plugin-sidecar 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
workspace: dao-standalone 0.1.0 edition=2024 rust_version=1.100.1 license=MIT
external_packages=31   # check-deps tier2 lock audit=31; tier1 target normal=16; unfiltered metadata normal=26 (explanation only)
```

### 4.2 `cargo check` 真实输出

```text
$ cargo check --workspace --all-targets --locked
    Checking dao-core v0.1.0 (<历史工作区>/dsh-dao-rust-clean/crates/core/dao-core)
    Checking dao-ipc-protocol v0.1.0 (<历史工作区>/dsh-dao-rust-clean/crates/adapters/dao-ipc-protocol)
    Checking dao-plugin-sidecar v0.1.0 (<历史工作区>/dsh-dao-rust-clean/crates/adapters/dao-plugin-sidecar)
    Checking dao-standalone v0.1.0 (<历史工作区>/dsh-dao-rust-clean/crates/bins/dao-standalone)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.20s
exit=0
```

### 4.3 测试用例计数与错误码状态

测试用例计数与错误码实现状态以 `ledger-lifecycle.md` 为准。

测试覆盖说明：8 个 v9–v12 natural/boundary 账本夹具六表逐记录结构体与 `to_json` 回环；7 个损坏账本夹具中 3 个直读 + 4 个直读/解析断言（invalid-json/truncated JSON 语法拒绝；version-8/13 的 `domainVersion` 驱动版本拒绝）并配合等价新格式损坏构造；aliases 64/65、alias 256/257；重复键、外键/引用完整性、原子性；并发 busy 等待/重试/耗尽；子进程未提交事务崩溃恢复；治理 18 码逐码触发与全量顺序断言；容量码；scope 擦除。详见 `docs/rust-rewrite/ledger-format.md` §6。

---

## 5. 依赖预算

### 5.1 用户已确认硬约束

- 默认运行时直接依赖 ≤10；
- 启用 embedding/TLS 时直接依赖 ≤14；
- 传递依赖 ≤60；
- React UI 新增运行时 npm 依赖 0；
- 自有代码 `unsafe`：核心/业务 crate 0（平台适配例外 ≤2 块、≤1 模块、≤30 行且需用户批准）。

### 5.2 直接依赖清单（名称 / 版本 / 用途 / 许可证）

T-I10 骨架期第三方运行时直接依赖为 0；T-I11 为 `dao-core` 新格式 SQLite 账本新增 3 个直接依赖（其余 crate 不直接依赖第三方）。工作区内部路径依赖如下（不计入第三方上限，仅说明分层）：

| 名称 | 版本 | 用途 | 许可证 | 类型 |
|---|---|---|---|---|
| `dao-core` | 0.1.0 | 同步核心基础库（T-I11 新格式账本） | MIT | 工作区内部路径依赖 |
| `dao-ipc-protocol` | 0.1.0 | 版本化 JSON-RPC 协议与 DTO（骨架/占位） | MIT | 工作区内部路径依赖 |
| `dao-plugin-sidecar` | 0.1.0 | 插件形态 sidecar 适配可执行体（骨架/占位） | MIT | 工作区内部路径依赖 |
| `dao-standalone` | 0.1.0 | 独立形态可执行体（骨架/占位） | MIT | 工作区内部路径依赖 |
| `rusqlite` | 0.44.0（`bundled`） | SQLite 单连接绑定；bundled 内置 SQLite 3.54.1（libsqlite3-sys 0.41.0，修复 CVE-2026-119375） | MIT | 第三方直接依赖 |
| `serde_json` | 1.0.157 | 契约嵌套 JSON 列与复合夹具解析/序列化 | MIT OR Apache-2.0 | 第三方直接依赖 |
| `unicode-normalization` | 0.1.25（`=0.1.25` 精确锁定） | 别名归一化 NFKC（对齐 `normalizeAliasText`） | MIT OR Apache-2.0 | 第三方直接依赖 |

**依赖计数口径（T-G11-08 三档统一，2026-12-20；脚本首行输出 `TARGET=x86_64-unknown-linux-gnu`，可用 `--target` 覆盖）**：

- **硬预算口径（判定用，tier1）**：`scripts/check-deps.py` 的 tier1；`cargo metadata --locked --filter-platform TARGET` 的 normal 运行时边（`dep_kinds.kind == null`），排除 dev/build 与工作区成员，按目标平台过滤后去重。默认 Linux x64 目标当前 **外部 16 = 直接 3 + 纯传递 13**；**直接 3 ≤10、外部 16 ≤60，判定以本档为准**。`--target x86_64-pc-windows-msvc` 实测同样为 direct=3 / external=16。脚本同时给出直接与外部总数各自的上限比对与 PASS/FAIL。
- **全量审计口径（许可证/供应链覆盖用，tier2，非判定用）**：脚本的 tier2；`Cargo.lock` 全部外部包去重，共 **31**。其中 16 个为 Linux x64 目标 normal 编译包、10 个为非 Linux 目标的 normal 可达包（`proc-macro2`、`quote`、`rsqlite-vfs`、`serde`、`serde_derive`、`sqlite-wasm-rs`、`syn`、`thiserror`、`thiserror-impl`、`unicode-ident`）、5 个为 build-only（`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`）。本档存在的原因是许可证/安全审计必须覆盖 lockfile 全量而非只覆盖当前 Linux 编译子集；脚本仍按 ≤60 做保守上限比对并输出 PASS/FAIL，但**不作为预算判定档**。
- **实际编译口径（独立复核用，tier3）**：脚本的 tier3；`cargo tree --workspace --locked --edges normal --target TARGET` 实际解析到的唯一外部包，默认 Linux x64 为 **16**（Windows 目标实测亦为 16）。本档用于独立复核 tier1 的目标过滤结果（脚本输出 `tier3_crosscheck_vs_tier1=MATCH PASS`），防止 metadata 过滤口径与真实构建数分叉；同样按 ≤60 比对并输出 PASS/FAIL。
- **未过滤的 26 仅解释差额，不得作为判定口径**：26 是不带 target 过滤的 metadata normal 外部计数（16 目标编译 + 10 非目标），只为解释 lockfile 31 与目标编译 16 的差额而存在；判定看 tier1 的 16（直接 3），许可证覆盖看 tier2 的 31，实际编译复核看 tier3 的 16；三档均 ≤60，结论不变。

许可证表达式口径（T-B04 按用户口径统一）：`deny.toml` 白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`，显式拒绝 GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL 等 copyleft。表达式按 SPDX 语义判定：`OR` 至少一个分支被允许，`AND` 所有项均需被允许，旧式 `/`（如 `fallible-iterator`/`fallible-streaming-iterator`/`vcpkg` 的 `MIT/Apache-2.0`）按 `OR` 处理。当前特殊表达式判定：`foldhash 0.2.0`（`Zlib`）经 `Zlib` 通过；`tinyvec 1.13.3`（`Zlib OR Apache-2.0 OR MIT`）经 `Zlib` 分支通过；`memchr 2.8.4`（`Unlicense OR MIT`）经 `MIT` 分支通过，**`Unlicense` 本身不加入白名单**；`unicode-ident 1.0.27`（`(MIT OR Apache-2.0) AND Unicode-3.0`）两个 AND 项均被允许（非 Linux/Windows 目标 normal 链，不进入目标图，但已登记许可证并由 `cargo audit` 覆盖 lockfile 全量）。逐包清单与判定见 §6.2；wasm 目标未覆盖说明见 §6.1。

**逐包明细唯一入口**：完整 **31 包全量明细表**（包名/版本/用途类别 normal 或 build-only/许可证，含 5 个 build-only 包）见 `docs/rust-rewrite/ledger-format.md` §7「31 包全量明细表」；脚本原始逐包输出（tier1/tier2/tier3）见 `evidence/deps.log`。本文件 §5.2/§5.3 仅保留口径说明与汇总数字，不重复逐包列表。 【外部历史】

> 后续新增第三方依赖前必须：登记名称/版本/用途/许可证 → 用户最终确认许可证清单 → 更新 `deny.toml` 与本节/§6 清单；当前**许可证清单状态：待用户最终确认**（T-B04 已按用户口径落地七项 MIT 兼容宽松白名单与 copyleft 显式拒绝，尚未获最终批准）。

### 5.3 计数命令与真实结果

脚本命令（T-G11-08 三档口径；默认 `TARGET=x86_64-unknown-linux-gnu`，可用 `--target x86_64-pc-windows-msvc` 复核 Windows 目标）：

```bash
python3 scripts/check-deps.py
python3 scripts/check-deps.py --target x86_64-pc-windows-msvc   # 可选：Windows 目标复核
```

三档含义与判定用途：

- **tier1 硬预算口径（判定用）**：`cargo metadata --format-version 1 --locked --filter-platform TARGET` 的 normal 边、外部去重；判定 `direct ≤10（embedding/TLS 时 ≤14）` 与 `external total ≤60`。
- **tier2 全量审计口径（许可证/供应链覆盖用，非判定用）**：`Cargo.lock` 全部外部包（含 build-only 与非目标包）；按 ≤60 做保守上限比对。
- **tier3 实际编译口径（独立复核用）**：`cargo tree --workspace --locked --edges normal --target TARGET` 的唯一外部包；必须与 tier1 匹配（`MATCH/MISMATCH`）。

真实输出摘要（exit=0，完整输出见 `evidence/deps.log`）： 【外部历史】

```text
$ python3 scripts/check-deps.py
TARGET=x86_64-unknown-linux-gnu
workspace_members=4
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 4/4)
workspace_internal_runtime_edges=5 (dao-ipc-protocol->dao-core, dao-plugin-sidecar->dao-core, dao-plugin-sidecar->dao-ipc-protocol, dao-standalone->dao-core, dao-standalone->dao-ipc-protocol)

[tier1:hard_budget]
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier1_RESULT=PASS

[tier2:lock_audit]
tier2_external_total=31 (limit=60 conservative reference) PASS
tier2_RESULT=PASS

[tier3:actual_build]
tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
tier3_RESULT=PASS

forbidden_dependencies=none (tokio/sqlx/napi/napi-derive) PASS
dependency_rust_version_compat=OK (all 31 lockfile external dependencies rust-version <= 1.100.1) PASS
RESULT=PASS
exit=0
```

三档数字汇总：`TARGET=x86_64-unknown-linux-gnu`；**tier1 硬预算（判定）direct=3 ≤10、external=16 ≤60（PASS）**；**tier2 全量审计 lock 外部=31 ≤60（PASS）**；**tier3 实际编译 external=16 ≤60（PASS，与 tier1 MATCH）**；`--target x86_64-pc-windows-msvc` 实测同样 tier1 direct=3 / external=16、tier2=31、tier3=16 MATCH、RESULT=PASS；`forbidden_dependencies=none`；`dependency_rust_version_compat=OK`（31 个 lock 外部包 `rust-version ≤1.100.1`）。未过滤的 metadata normal 计数 26（16 目标 + 10 非目标）只解释差额、不作判定；T-I10 骨架期 `direct=0 / transitive=0` 的旧输出仅保留在 `deliveries/T-I10/evidence/` 历史快照中，不再作为当前口径。**逐包 31 包明细不在本节展开：唯一权威明细表见 `docs/rust-rewrite/ledger-format.md` §7「31 包全量明细表」（含 5 个 build-only：`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg` 的版本与许可证）；脚本原始输出见 `evidence/deps.log`。** 【外部历史】

计数方法补充：tier1 使用 `cargo metadata --format-version 1 --locked --filter-platform TARGET` 的解析图，按 `dep_kinds.kind == null` 仅统计 normal 运行时边；tier2 直接解析 `Cargo.lock` 的 `[[package]]` 并排除工作区成员；tier3 解析 `cargo tree --workspace --locked --edges normal --target TARGET --prefix none --format '{p}'` 的唯一外部包。`--features embedding,tls` 或 `--all-features` 时直接上限自动切到 14；当前默认结果满足用户硬约束。脚本同时校验成员 `edition=2024`/`rust-version=1.100.1`、禁用依赖与 lockfile 全部外部依赖的 `rust-version ≤ 1.100.1`。

### 5.4 UI 侧 npm 依赖

- 本 Rust workspace 不包含任何 `package.json`（`find . -name package.json -not -path "./target/*"` 无输出），未新增任何 npm 运行时依赖。
- 历史非官方 TS 包快照 UI 基线 `packages/experimental/client-ui-dao-memory/package.json` 的 `dependencies` 保持原样（工作区内部包，未修改）。
- 结论：UI 新增运行时 npm 依赖 **0**。

---

## 6. 许可证与审计（cargo-deny / cargo-audit；T-B04）

**许可证状态：待用户最终确认（尚未获最终批准）**。本节、`deny.toml` 与审计脚本仅按用户口径落地许可证策略与可复现证据，不构成法律意见或“已获批准”声明；未经用户最终确认前，新增第三方依赖须先登记并取得确认。

### 6.1 策略配置与可核对入口（`deny.toml` + 脚本）

- **白名单（MIT 兼容宽松许可证，精确集合 7 项）**：`MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`；
- **显式拒绝 copyleft**：`GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 及任何未列入白名单的许可证。`cargo-deny 0.22.3` 的 `[licenses]` 已移除 `deny` 键（写入会触发配置校验失败），故拒绝语义由 allowlist 实现：不在 `allow` 中即 `rejected: license is not explicitly allowed`；`exceptions = []`、`licenses.private.ignore = false` 禁止为单个 crate 开口子；
- **表达式规则（SPDX 语义）**：`OR` 至少一个分支被允许即通过；`AND` 要求所有项均被允许；旧式 `/`（如 `MIT/Apache-2.0`）按 `OR` 处理。因此 `memchr 2.8.4` 的 `Unlicense OR MIT` 经 `MIT` 分支通过（`Unlicense` 不加入白名单），`tinyvec 1.13.3` 的 `Zlib OR Apache-2.0 OR MIT` 经 `Zlib` 分支通过，`unicode-ident 1.0.27` 的 `(MIT OR Apache-2.0) AND Unicode-3.0` 要求两侧均被允许；
- **目标图**：`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`，覆盖冻结平台矩阵（Linux x64 CI + Windows x64 必含平台）；`all-features = false`、`no-default-features = false`；
- **未覆盖目标说明**：`wasm32-*` 目标链（含 `sqlite-wasm-rs`、`rsqlite-vfs`、`thiserror` 等 wasm-only 可选链）与 6 个 `cfg(any())` 条件边（`serde`、`serde_derive`、`proc-macro2`、`quote`、`syn`、`unicode-ident`）不在 `cargo deny` 目标图中，未接受本次 license/advisory/bans/sources 检查；这些包不进入 Linux/Windows 发布构建，许可证已登记于 §6.2 与 `ledger-format.md` §7，`cargo audit` 按 `Cargo.lock` 全量 35 包覆盖其漏洞公告检查。Windows x64 仅完成依赖图与许可证目标检查，未做本地构建/运行实测（由用户本地实测）；
- **保留的依赖/供应链约束**：`[bans] wildcards = "deny"`，禁止 `tokio`、`sqlx`、`napi`、`napi-derive`；`[sources] unknown-registry = "deny"`、`unknown-git = "deny"`，仅允许 crates.io；
- **校验脚本**：
  - `python3 scripts/check-license-policy.py`：核对 `allow` 精确 7 项、`exceptions = []`、`private.ignore = false`、拒绝 copyleft 族、目标图覆盖；读取 `cargo metadata --locked` 对 4 个 workspace crate 与 31 个外部包逐包判定，并对两个目标执行 `--filter-platform`；支持 `--check-expression EXPR` 单独判定表达式；
  - `bash scripts/test-license-policy.sh`：在临时目录生成可控样例 crate（`GPL-3.0-only`、`AGPL-3.0-only`、`SSPL-1.0` 与 `MIT` 正对照），用交付的 `deny.toml` 实跑 `cargo deny check licenses` 验证拒绝/通过，并验证脚本表达式判定；
- `scripts/verify.sh` 与 `.github/workflows/ci.yml` 已接入上述两个检查（CI 仅 Linux x64）。

### 6.2 现有第三方许可证清单（31 包 lockfile 外部，待用户最终确认）

下表覆盖 `Cargo.lock` 全部 31 个外部包（tier2 全量审计口径：3 个直接 + 13 个 Linux x64 目标编译传递 + 10 个非目标 normal + 5 个 build-only；与 `ledger-format.md` §7 逐包明细一致；判定由 `scripts/check-license-policy.py` 逐包输出）：

| 包名 | 版本 | 许可证表达式 | 白名单判定 |
|---|---|---|---|
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | PASS via MIT |
| `cc` | 1.15.0 | MIT OR Apache-2.0 | PASS via MIT |
| `fallible-iterator` | 0.3.0 | MIT/Apache-2.0 | PASS via MIT（旧式 `/` 按 OR） |
| `fallible-streaming-iterator` | 0.1.9 | MIT/Apache-2.0 | PASS via MIT（旧式 `/` 按 OR） |
| `find-msvc-tools` | 0.1.18 | MIT OR Apache-2.0 | PASS via MIT |
| `foldhash` | 0.2.0 | Zlib | PASS via Zlib |
| `hashbrown` | 0.17.2 | MIT OR Apache-2.0 | PASS via MIT |
| `hashlink` | 0.12.3 | MIT OR Apache-2.0 | PASS via MIT |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | PASS via MIT |
| `libsqlite3-sys` | 0.41.0 | MIT | PASS via MIT |
| `memchr` | 2.8.4 | Unlicense OR MIT | PASS via MIT（Unlicense 不加入白名单） |
| `pkg-config` | 0.3.34 | MIT OR Apache-2.0 | PASS via MIT |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | PASS via MIT |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | PASS via MIT |
| `rsqlite-vfs` | 0.2.0 | MIT | PASS via MIT |
| `rusqlite` | 0.44.0 | MIT | PASS via MIT |
| `serde` | 1.0.230 | MIT OR Apache-2.0 | PASS via MIT |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 | PASS via MIT |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 | PASS via MIT |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | PASS via MIT |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | PASS via MIT |
| `smallvec` | 1.16.7 | MIT OR Apache-2.0 | PASS via MIT |
| `sqlite-wasm-rs` | 0.7.1 | MIT | PASS via MIT |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | PASS via MIT |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | PASS via MIT |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | PASS via MIT |
| `tinyvec` | 1.13.3 | Zlib OR Apache-2.0 OR MIT | PASS via Zlib |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | PASS via MIT AND Unicode-3.0 |
| `unicode-normalization` | 0.1.25 | MIT OR Apache-2.0 | PASS via MIT |
| `vcpkg` | 0.2.15 | MIT/Apache-2.0 | PASS via MIT（旧式 `/` 按 OR） |
| `zmij` | 1.0.23 | MIT | PASS via MIT |

判定要点：

- `memchr 2.8.4`：`Unlicense OR MIT` → `PASS via MIT`；`Unlicense` 不加入白名单；单独 `Unlicense` 表达式会被拒绝；
- `tinyvec 1.13.3`：`Zlib OR Apache-2.0 OR MIT` → `PASS via Zlib`；
- `unicode-ident 1.0.27`：`(MIT OR Apache-2.0) AND Unicode-3.0` → `PASS via MIT AND Unicode-3.0`（非目标 normal 链，不在 Linux/Windows 目标图）；
- `fallible-iterator` / `fallible-streaming-iterator` / `vcpkg`：旧式 `MIT/Apache-2.0` 按 `OR` 处理 → `PASS via MIT`；
- 31 个外部包与 4 个 workspace crate（均为 `MIT`）共 35 个包全部通过白名单；当前依赖图中无 copyleft 许可证。

### 6.3 cargo-deny 真实输出（T-B04）

```text
$ cargo deny --version
cargo-deny 0.22.3
$ cargo deny check
advisories ok, bans ok, licenses ok, sources ok
exit=0
$ cargo deny --log-level info check
... using config from <历史工作区>/dsh-dao-rust/deny.toml
... gathered 25 crates
 advisories ok: 0 errors, 0 warnings, 0 notes
       bans ok: 0 errors, 0 warnings, 0 notes
   licenses ok: 0 errors, 0 warnings, 29 notes
    sources ok: 0 errors, 0 warnings, 0 notes
exit=0
```

说明：`gathered 25 crates` 为目标图内 4 个工作区 + 21 个外部包；其余 10 个外部包（非目标 normal/build-only）不在 deny 目标图，但已由 §6.2 登记并由 `cargo audit` 全量覆盖。`29 notes` 含 4 条 `license-not-encountered` 提示（`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Unicode-3.0` 当前目标图未命中，属于白名单预留项）及 25 条 per-crate 提示；0 errors / 0 warnings。完整日志见 `deliveries/T-B04/evidence/cargo-deny.log` 与 `cargo-deny-info.log`。 【外部历史】

### 6.4 cargo-audit 真实输出（T-B04）

```text
$ cargo audit
    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1663 security advisories (from /home/<用户>/.cargo/advisory-db)
    Updating crates.io index
    Scanning Cargo.lock for vulnerabilities (35 crate dependencies)
exit=0
$ cargo audit --json
{"database":{"advisory-count":1663,"last-commit":"c5d0516f42507460e57f18636b3dccc07e4344cb","last-updated":"2026-12-19T15:52:15+01:00"},"lockfile":{"dependency-count":35},"settings":{"target_arch":[],"target_os":[],"severity":null,"ignore":[],"informational_warnings":["unmaintained","unsound","notice"]},"vulnerabilities":{"found":false,"count":0,"list":[]},"warnings":{}}
exit=0
```

### 6.5 许可证策略脚本与可控拒绝样例真实输出（T-B04）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
$ python3 scripts/check-license-policy.py
license_policy_version=T-B04
deny_config=<历史工作区>/dsh-dao-rust/deny.toml
graph_targets=OK (x86_64-unknown-linux-gnu, x86_64-pc-windows-msvc)
licenses_allow_exact=OK (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0)
licenses_exceptions_empty=OK
licenses_private_ignore=false OK
copyleft_explicit_deny=OK (GPL-*, LGPL-*, AGPL-*, SSPL-*, EUPL-*, MPL-*, EPL-*; rejected by allowlist default)
workspace_packages=4 license_check=OK
external_packages=31
  ... 31 行逐包判定（bitflags PASS via MIT ... zmij PASS via MIT；完整输出见 deliveries/T-B04/evidence/license-policy.log）
all_package_licenses_allowed=OK (35 packages)
target_graph=x86_64-unknown-linux-gnu cargo_metadata=OK
target_graph=x86_64-pc-windows-msvc cargo_metadata=OK
pending_user_confirmation=true
RESULT=PASS
exit=0
$ bash scripts/test-license-policy.sh
== positive control: MIT ==
licenses ok
cargo_deny_positive_exit=0
== rejected copyleft samples ==
-- sample: GPL-3.0-only --
error[rejected]: failed to satisfy license requirements
5 │ license = "GPL-3.0-only"
  │            rejected: license is not explicitly allowed
licenses FAILED
cargo_deny_reject_exit=4
expression=GPL-3.0-only
allowed=false
chosen_licenses=none
denied_copyleft_present=GPL-3.0-only
RESULT=REJECT
check_license_policy_reject_exit=2
-- sample: AGPL-3.0-only --
error[rejected]: failed to satisfy license requirements
5 │ license = "AGPL-3.0-only"
  │            rejected: license is not explicitly allowed
licenses FAILED
cargo_deny_reject_exit=4
expression=AGPL-3.0-only
allowed=false
chosen_licenses=none
denied_copyleft_present=AGPL-3.0-only
RESULT=REJECT
check_license_policy_reject_exit=2
-- sample: SSPL-1.0 --
error[rejected]: failed to satisfy license requirements
5 │ license = "SSPL-1.0"
  │            rejected: license is not explicitly allowed
licenses FAILED
cargo_deny_reject_exit=4
expression=SSPL-1.0
allowed=false
chosen_licenses=none
denied_copyleft_present=SSPL-1.0
RESULT=REJECT
check_license_policy_reject_exit=2
== whitelist positive expressions ==
whitelist_expressions=OK (7/7)
== SPDX OR/AND expression rules ==
expression=Unlicense OR MIT
allowed=true
chosen_licenses=MIT
denied_copyleft_present=none
RESULT=PASS
unlicense_alone_exit=2
expression=(MIT OR Apache-2.0) AND Unicode-3.0
allowed=true
chosen_licenses=MIT,Unicode-3.0
denied_copyleft_present=none
RESULT=PASS
pending_user_confirmation=true
RESULT=PASS
exit=0
```

结论：cargo-deny 四类检查全部 ok、cargo-audit 无漏洞；`cargo audit` 扫描的 35 个 lockfile 包 = 4 个工作区成员 + 31 个外部包（对应 tier2 全量审计口径：16 目标 normal + 10 非目标 normal + 5 build-only），许可证覆盖按 31 登记；GPL/AGPL/SSPL 可控样例均被 `cargo deny check licenses`（exit 4）与脚本（exit 2）拒绝，`Unlicense OR MIT` 按 OR 规则经 MIT 分支通过；**许可证清单状态：待用户最终确认（尚未获最终批准）**。T-I10/T-I11 历史原始日志保留在 `deliveries/T-I10/evidence/`、`deliveries/T-I11/evidence/`（T-I10 已 SUPERSEDED）；T-B04 原始日志见 `deliveries/T-B04/evidence/`。 【外部历史】

---

## 7. CI（仅 Linux x64）

`.github/workflows/ci.yml`：

- 仅一个 job `linux-x64`，`runs-on: ubuntu-latest`；`check-deps.py` 默认 `TARGET=x86_64-unknown-linux-gnu` 并在输出首行打印 `TARGET=`，CI 的依赖预算判定仅覆盖该目标三元组，不代表跨平台结论；
- 触发：`push` / `pull_request`；权限 `contents: read`；
- 步骤：安装 `1.100.1` minimal 工具链 → `cargo check --workspace --all-targets --locked` → `cargo test --workspace --locked` → `python3 scripts/check-deps.py`（三档口径：tier1 硬预算 16/直接 3；tier2 lock 审计 31；tier3 实际编译复核 16）→ `bash scripts/check-unsafe.sh` → `python3 scripts/check-license-policy.py` → 安装固定版本 `cargo-deny@0.22.3` / `cargo-audit@0.23.0` → `bash scripts/test-license-policy.sh` → `cargo deny check`（`deny.toml` 当前 `[graph] targets=["x86_64-unknown-linux-gnu","x86_64-pc-windows-msvc"]`）→ `cargo audit`（lockfile 全量 35 包）；
- **Windows x64 不纳入 CI**：workflow 无 Windows runner/matrix；`deny.toml` 已纳入 Windows x64 许可证目标检查，且可用 `python3 scripts/check-deps.py --target x86_64-pc-windows-msvc` 复核 Windows 目标依赖口径（实测 tier1/3=16），但 Windows 构建与运行时行为由用户本地实测后反馈。

---

## 8. `unsafe` 策略与平台适配例外申请路径

- 4 个 crate 入口文件均在第一处声明 `#![forbid(unsafe_code)]`；`scripts/check-unsafe.sh` 校验每个 crate 根部的 `forbid` 属性并扫描 `unsafe` token；当前输出：

```text
$ bash scripts/check-unsafe.sh
crates_checked=4
forbid_unsafe_code=OK (4/4 crate roots)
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

export RUSTUP_HOME=/home/<用户>/.rustup CARGO_HOME=/home/<用户>/.cargo
export RUSTUP_DIST_SERVER=https://static.rust-lang.org
export RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup
# 若未安装 Rust 1.100.1，按 T-B01 §8.2 执行 rustup-init
for b in cargo rustc rustdoc rustup cargo-clippy clippy-driver cargo-deny cargo-audit; do
  sudo ln -sf /home/<用户>/.cargo/bin/$b /usr/local/bin/$b
done
rustc --version && cargo --version && gcc --version | head -1 && make --version | head -1
```

### 9.2 从补丁应用到空仓库

前置：空仓库/功能分支；不修改主仓库根与历史非官方 TS 包快照；当前补丁链为 T-I10 + 当前 T-I11 + 当前 T-I22 + T-B04（均以交付目录当前件为准，不 pin 旧哈希）；T-I10 交付目录已标记 SUPERSEDED。

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
mkdir -p <历史工作区>/dsh-dao-rust-clean && cd <历史工作区>/dsh-dao-rust-clean
git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply --check "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply --check "$DELIVERY/T-B04/T-B04-license-audit.patch"
git apply "$DELIVERY/T-B04/T-B04-license-audit.patch"
```

夹具定位：测试读取 T-B02 合成夹具，解析顺序见 `docs/rust-rewrite/ledger-format.md` §6.2（环境变量 `DAO_SYNTHETIC_FIXTURES` → 仓库 `fixtures/...` → `<历史工作区>/fixtures/...` → 共享 T-B02 绝对路径）。

### 9.3 应用后验证命令与期望

```bash
cd <历史工作区>/dsh-dao-rust-clean
export PATH="$HOME/.cargo/bin:$PATH"
cargo check --workspace --all-targets --locked        # exit 0
cargo test --workspace --locked                       # exit 0（测试用例计数以 ledger-lifecycle.md 为准）
python3 scripts/check-deps.py                         # tier1 direct=3/external=16, tier2 lock=31, tier3 actual=16 MATCH, RESULT=PASS
python3 scripts/check-license-policy.py               # allow 精确 7 项、copyleft 拒绝、35 包 PASS、双目标 metadata OK, RESULT=PASS
bash scripts/test-license-policy.sh                   # MIT 正对照通过；GPL/AGPL/SSPL 样例被 cargo-deny exit 4 与脚本 exit 2 拒绝, RESULT=PASS
bash scripts/check-unsafe.sh                          # unsafe token 0, RESULT=PASS
cargo deny check                                      # advisories/bans/licenses/sources ok, exit 0
cargo audit                                           # 35 lockfile packages, 0 vulnerabilities, exit 0
```

全量一键命令：`bash scripts/verify.sh`（等价执行上述检查；测试用例计数以 `ledger-lifecycle.md` 为准）。

### 9.4 失败重试速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `cargo`/`rustc: command not found` | 新沙箱无 `/usr/local/bin` 链接 | 按 §9.1 重新链接或 `export PATH="$HOME/.cargo/bin:$PATH"` |
| `gcc`/`cc` 缺失 | 新沙箱未装 C 编译链 | 按 §9.1 安装 `build-essential`（经代理） |
| `rustup` 报 1.100.1 404 | 预置 `RUSTUP_DIST_SERVER` 指向无 1.100.1 的镜像 | 设 `RUSTUP_DIST_SERVER=https://static.rust-lang.org` 后重试，不得换版本 |
| 测试 panic `T-B02 synthetic fixtures not found` | 共享 T-B02 未挂载且未设置环境变量 | 设置 `DAO_SYNTHETIC_FIXTURES` 或将夹具复制到 `fixtures/rust-rewrite-synthetic/` |
| `cargo deny` 报许可证未允许（如 `foldhash` / `unicode-ident`） | `deny.toml` 不是 T-B04 七项白名单或移除了目标过滤 | 使用交付内 `deny.toml`（`allow=["MIT","Apache-2.0","BSD-2-Clause","BSD-3-Clause","ISC","Zlib","Unicode-3.0"]`、`exceptions=[]`、双目标）并运行 `python3 scripts/check-license-policy.py`；许可证清单仍**待用户最终确认** |
| `cargo deny` 报 `GPL-*`/`AGPL-*`/`SSPL-*` | 引入了 copyleft 依赖（策略拒绝） | 不得放宽白名单；移除/替换该依赖并重新审计，必要时升级用户与 `dsh-eng-manager` |
| `cargo test --locked` 报 lock 需更新 | `Cargo.toml` 变更未带 lock | 使用交付 `Cargo.lock`（`cargo generate-lockfile` 后核对 diff） |

### 9.5 回滚

```bash
git apply -R "$DELIVERY/T-B04/T-B04-license-audit.patch"
git apply -R "$DELIVERY/T-I22/T-I22-ledger-lifecycle.patch"
git apply -R "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
git apply -R "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
```

或丢弃干净验证目录。

---

## 10. 干净目录验证结果（T-B04 当前）

在空 git 仓库 `<历史工作区>/dsh-dao-rust-clean` 依次应用 T-I10、当前 T-I11、当前 T-I22 与 T-B04 补丁后复跑（夹具经 `DAO_SYNTHETIC_FIXTURES` 指向 T-B02 交付目录）：

```text
$ git apply --check/apply T-I10/T-I10-workspace-skeleton.patch   # check=0, apply=0
$ git apply --check/apply T-I11/T-I11-sqlite-ledger.patch        # check=0, apply=0
$ git apply --check/apply T-I22/T-I22-ledger-lifecycle.patch     # check=0, apply=0
$ git apply --check/apply T-B04/T-B04-license-audit.patch        # check=0, apply=0
$ bash scripts/verify.sh                                         # RESULT=ALL_PASS, exit=0
$ cargo check --workspace --all-targets --locked                 # exit=0
$ cargo test --workspace --locked                                # exit=0（52 passed / 0 failed / 1 ignored；计数以 ledger-lifecycle.md 为准）
$ python3 scripts/check-deps.py
  TARGET=x86_64-unknown-linux-gnu
  tier1_direct_runtime_dependencies=3 (limit=10) PASS
  tier1_external_total=16 (limit=60) PASS
  tier2_external_total=31 (limit=60 conservative reference) PASS
  tier3_external_total=16 (limit=60) PASS
  tier3_crosscheck_vs_tier1=MATCH PASS
  dependency_rust_version_compat=OK (all 31 lockfile external dependencies rust-version <= 1.100.1) PASS
  RESULT=PASS  exit=0
$ python3 scripts/check-license-policy.py
  licenses_allow_exact=OK (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0)
  licenses_exceptions_empty=OK
  copyleft_explicit_deny=OK (GPL-*, LGPL-*, AGPL-*, SSPL-*, EUPL-*, MPL-*, EPL-*; rejected by allowlist default)
  workspace_packages=4 license_check=OK; external_packages=31; all_package_licenses_allowed=OK (35 packages)
  target_graph=x86_64-unknown-linux-gnu cargo_metadata=OK
  target_graph=x86_64-pc-windows-msvc cargo_metadata=OK
  pending_user_confirmation=true; RESULT=PASS  exit=0
$ bash scripts/test-license-policy.sh
  positive MIT: licenses ok (exit=0)
  GPL-3.0-only / AGPL-3.0-only / SSPL-1.0: cargo deny rejected (exit=4), script REJECT (exit=2)
  whitelist_expressions=OK (7/7); Unlicense OR MIT PASS via MIT; Unlicense alone exit=2
  RESULT=PASS  exit=0
$ bash scripts/check-unsafe.sh
  crates_checked=4; forbid_unsafe_code=OK (4/4); unsafe_token_occurrences=0; RESULT=PASS  exit=0
$ cargo deny check
  advisories ok, bans ok, licenses ok, sources ok  exit=0
$ cargo audit
  Scanning Cargo.lock for vulnerabilities (35 crate dependencies); 0 vulnerabilities  exit=0
$ cmp docs/rust-rewrite/workspace-skeleton.md <docs/deliveries/T-B04/workspace-skeleton.md> # exit=0
```

原始日志与退出码见 `deliveries/T-B04/evidence/`（`clean-apply.log`、`clean-verify.log`、`cargo-deny.log`、`cargo-deny-info.log`、`cargo-audit.log`、`cargo-audit.json`、`license-policy.log`、`license-samples.log`、`doc-cmp.log`、`sha256sums-clean.txt` 等）；T-I10/T-I11/T-I22 历史原始日志保留在各自 `deliveries/`（SUPERSEDED/阶段快照）。 【外部历史】

---

## 11. 风险与未决

1. **许可证清单状态：待用户最终确认**：`deny.toml` 已按用户口径落地 MIT 兼容宽松白名单 7 项并显式拒绝 GPL/AGPL/SSPL 等 copyleft；`cargo deny`/`cargo audit`/脚本/样例均已通过，但**尚未获用户最终批准**，不得宣称已获批准；新增依赖前须登记并取得用户最终确认。
2. **跨平台审计边界**：`deny.toml` 目标图为 Linux x64 + Windows x64 MSVC；`check-deps.py` 默认 `TARGET=x86_64-unknown-linux-gnu`，`--target x86_64-pc-windows-msvc` 实测同样 tier1/3=16、tier2=31；`scripts/check-license-policy.py` 对两个目标均执行 `cargo metadata --filter-platform` 校验；wasm-only / 非目标 normal 链（含 `unicode-ident` 的 `Unicode-3.0`、`serde`/`serde_derive` 等 6 个 `cfg(any())` 条件边）不在 deny 目标图中、未接受 deny 四类检查，但已登记许可证清单；`cargo audit` 扫描全量 35 个 lockfile 包。Windows x64 未做本地构建/运行实测、未纳入 CI。
3. **本卡范围边界**：T-B04 只落地许可证审计配置/脚本/文档（`deny.toml`、`scripts/check-license-policy.py`、`scripts/test-license-policy.sh`、`verify.sh`/CI 接入与文档），不新增第三方 crate、不改业务代码、不改变依赖上限（直接 3 ≤10、外部 16/31 ≤60）与 `unsafe` 0 约束；T-I11/T-I22 业务范围见 `ledger-format.md` 与 `ledger-lifecycle.md`。
4. **历史交付与单一权威**：`docs/deliveries/T-I10/` 已标 SUPERSEDED；`docs/deliveries/T-I11/`、`docs/deliveries/T-I22/` 保留阶段交付快照；当前骨架/依赖/构建/审计事实以本文件（`docs/deliveries/T-B04/workspace-skeleton.md`）为准，测试计数以 `ledger-lifecycle.md` 为准。
5. **系统级安装不跨沙箱保留**：新沙箱需按 §9.1 重新安装工具链；不影响源码与补丁可重复应用。
6. **`cargo-deny` 配置能力边界**：0.22.3 不支持 `[licenses] deny` 字段，copyleft 显式拒绝通过白名单精确集合 + 拒绝族清单 + 可控样例三重核对实现；`unused-allowed-license = "allow"` 下仍有 4 条 `license-not-encountered` 提示（notes，非警告/错误）。

---

## 12. 交付物与证据清单（T-B04 当前权威）

交付副本目录 `docs/deliveries/T-B04/` 实际包含：

- `T-B04-license-audit.patch`（基于 T-I10 + 当前 T-I11 + 当前 T-I22 的增量补丁：`deny.toml`、审计脚本、CI/verify 接入、文档更新与手工步骤）
- `workspace-skeleton.md`（本文件，与补丁内 `docs/rust-rewrite/workspace-skeleton.md` 逐字节一致）
- `evidence/`：T-B04 的 `cargo-deny.log`、`cargo-deny-info.log`、`cargo-deny.exit`、`cargo-audit.log`、`cargo-audit.json`、`cargo-audit.exit`、`license-policy.log`、`license-policy.exit`、`license-samples.log`、`license-samples.exit`、`clean-apply.log`、`clean-verify.log`、`doc-cmp.log`、`env-versions.txt`、`sha256sums-clean.txt` 等 【外部历史】
- `FILES.tsv`、`SHA256SUMS.txt`（交付目录文件字节数与 SHA-256 清单）

历史交付快照保留在 `docs/deliveries/T-I10/`（SUPERSEDED）、`docs/deliveries/T-I11/`、`docs/deliveries/T-I22/`。本交付未修改主仓库根、历史非官方 TS 包快照、T-B01/T-B02/T-B03/T-B05/T-C01/T-C02 交付物；未写入密钥、`.env*`、个人数据或未脱敏日志。
