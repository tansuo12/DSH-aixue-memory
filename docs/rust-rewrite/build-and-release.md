# 构建、测试与发布步骤（2026-12-21）

本文是仓库当前权威的可复现构建/测试/发布说明：覆盖 Rust workspace、`dao-napi`
原生插件、`js/dsh-dao-memory-napi` DSH 插件、打包安装、Node 数据迁移、浏览器 E2E、
CI 门禁与合规边界。历史任务卡的验证记录见 `docs/deliveries/`、`verification/` 与
`deliverables/`；N-API 架构与行为对齐见 `docs/rust-rewrite/napi-integration.md`。

## 1. 前置环境

| 组件 | 版本/要求 | 说明 |
|---|---|---|
| Rust | `1.100.1` | 由 `rust-toolchain.toml` 固定；`cargo check/test` 使用 `--locked` |
| Node.js | `24.22.3+`（`^24.22.3 \|\| >=26.13.1`） | `js/dsh-dao-memory-napi/package.json` `engines.node` |
| C 编译器 | Windows: MSVC Build Tools；Linux: gcc/clang | 构建 `ring`/N-API 原生代码需要 |
| Python | 3.11+ | 运行 `scripts/check-deps.py`、`check-spdx-headers.py`、`check-license-policy.py` |
| bash | Git Bash（Windows）或系统 bash | 运行 `scripts/check-unsafe.sh`、`test-license-policy.sh`、`verify.sh` |
| cargo-deny / cargo-audit | `0.22.3` / `0.23.0` | 仅发布门禁/`scripts/verify.sh` 需要 |
| DSH 源码（可选） | 含 5 个官方 DAO 包 `@0.3.0-rc.2` | 仅本地集成测试/打包需要：`<DSH_REPO>/packages/experimental`，或直接设 `DSH_DAO_NODE_PACKAGES` |
| Playwright + Chromium（可选） | 随 DSH 工作区安装 | 仅浏览器点击级 E2E 需要 |

> 系统 `PATH` 中的 `node` 可能不是 24.x。请先确认 `node --version`；Windows 上也可显式使用
> 已安装的 Node 24 可执行文件或其目录。下文命令默认 `node` 与 `python`/`python3` 已指向满足要求的版本。

## 2. Rust 检查与测试

```bash
export PATH="$HOME/.cargo/bin:$PATH"   # Windows 可用 $HOME/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin

cargo check --workspace --all-targets --locked
cargo test  --workspace --locked

# 可选 feature（embedding/TLS）也纳入检查与测试
cargo check --workspace --all-targets --all-features --locked
cargo test  --workspace --all-features --locked
```

预期：默认 `86 suites / 578 passed / 0 failed / 1 ignored`；
`--all-features` `587 passed / 0 failed / 1 ignored`；`cargo check` 0 warning。

### 2.1 独立 MCP 可执行体（可选）

MCP stdio 服务有两条等价入口：`dao-mcp` 独立二进制，或 `dao-standalone mcp`
（内部同样使用 `AssemblyProfile::Mcp`）。DSH 主路径是 N-API 插件，以下仅用于独立/兼容形态。

```bash
cargo build -p dao-memory --bin dao-mcp --locked
# 或
cargo build -p dao-standalone --locked

# 配置为严格 JSON（含 plugins.dao-memory-mcp），账本/冷库路径可用参数或环境变量覆盖
target/debug/dao-mcp.exe --config /path/to/config.json \
  --ledger /path/to/ledger.sqlite --cold /path/to/cold.sqlite \
  --vector-index /path/to/vectors.json --alias-vector-index /path/to/alias-vectors.json
```

MCP 定向测试与真实 SDK（`@modelcontextprotocol/client@2.2.0`）冒烟步骤见
`docs/rust-rewrite/mcp-tools.md` §7；默认暴露 12 工具，支持现代 `2026-07-28`
（`server/discover` + `_meta` 信封）与 legacy `2025-06-18` 协商。

## 3. N-API 原生插件

`js/dsh-dao-memory-napi/scripts/build-native.mjs` 调用
`cargo build -p dao-napi`，把产物复制到 `js/dsh-dao-memory-napi/native/<platform>-<arch>/dao_napi.node`；
宿主平台构建还会同步根回退文件 `native/dao_napi.node`。

```bash
# 宿主平台 release 构建（默认含 embedding HTTP/TLS 客户端）
cd js/dsh-dao-memory-napi
node scripts/build-native.mjs

# 更快的最小/调试构建
node scripts/build-native.mjs --debug
node scripts/build-native.mjs --no-embedding

# 交叉构建（需预先安装对应 rust target 与链接器/工具链）
node scripts/build-native.mjs --target x86_64-unknown-linux-gnu
node scripts/build-native.mjs --target aarch64-unknown-linux-gnu
node scripts/build-native.mjs --target x86_64-pc-windows-msvc
node scripts/build-native.mjs --target aarch64-pc-windows-msvc
node scripts/build-native.mjs --target x86_64-apple-darwin
node scripts/build-native.mjs --target aarch64-apple-darwin
```

- `--target` 只接受上述 6 个 Rust triple；缺失取值或未知 triple 返回退出码 2。
- `CARGO=/path/to/cargo` 可覆盖 cargo 可执行文件。
- 交叉构建的产物位于 `target/<triple>/<profile>/`；脚本按 triple 复制到对应
  `native/<platform-arch>/dao_napi.node`，不覆盖宿主根回退文件。
- 交叉构建 Linux 需要相应 C 交叉工具链（例如 zig cc）；macOS dylib 链接需要 macOS + Xcode SDK。
  本仓库不提交预编译 `.node`（`js/dsh-dao-memory-napi/native/` 已 gitignore），按目标平台构建。

## 4. JS 测试

```bash
cd js/dsh-dao-memory-napi
node scripts/build-native.mjs   # 测试必须已有 native addon

# 核心测试：15 个用例，不依赖 DSH 源码/官方 Node DAO 包
node --test test/store.test.mjs test/engine.test.mjs test/migration.test.mjs test/scripts.test.mjs
# 或 npm test

# 官方包集成测试（5 个用例）：先链接 DSH 源码中的 5 个官方 DAO 包
DSH_DAO_NODE_PACKAGES=/path/to/dsh/packages/experimental node scripts/link-node-packages.mjs
node --test test/integration-node-packages.test.mjs   # 或 npm run test:integration
```

- 核心测试覆盖：存储契约/同步返回/`FacetValue` 键序与幂等关闭（`store.test.mjs`）、
  Rust `NativeMemoryEngine` 与本地 HTTP embedding（`engine.test.mjs`）、Node→Rust
  迁移正常/非空目标/畸形记录/不支持版本（`migration.test.mjs`）、脚本参数与环境校验
  （`scripts.test.mjs`）。
- 集成测试覆盖官方 `dao-memory` 挂载、自动召回注入、`remember → worker → candidate →
  confirm → active → search`、显式“记住”直写与冷索引、`admin.erase`、本地 HTTP embedding。
- 旧文档中的 `node --test test/*.test.mjs` 会同时匹配集成测试；未链接官方包时会失败，
  因此 CI 与 `scripts/verify.sh` 明确只运行核心测试文件。

## 5. 打包与安装

```bash
cd js/dsh-dao-memory-napi
# 来源：DSH_DAO_NODE_PACKAGES，或 DSH_REPO（自动使用 <DSH_REPO>/packages/experimental）
export DSH_REPO=/path/to/dsh
export DSH_DAO_DIST=/path/to/output        # 可选，默认 <repo>/dist
node scripts/pack-bundle.mjs
```

脚本生成两个自包含 tarball（默认 `<repo>/dist/`）：

- `dsh-dao-memory-napi-0.1.0.tgz`：memory 形态（`cordis.patch.yml`）。
- `dsh-dao-memory-napi-agent-0.1.0.tgz`：全形态（`cordis.patch.yml` 由
  `cordis.agent.patch.yml` 复制，含 `preset-dao` + `dao-substrate-agent`）。

每个 tarball 内嵌 `node_modules/@deepseek-ai/` 下 5 个官方 DAO 包并声明
`bundledDependencies`（安装时无需从 npm 拉取），并收录 `native/*/dao_napi.node`
全部已构建平台目录。`DSH_DAO_NODE_PACKAGES` 与 `DSH_REPO` 都未设置时脚本打印用法并退出 2。
`NPM_BIN` 可覆盖 npm 可执行文件；Windows 默认优先使用与 `process.execPath` 同目录的
`node_modules/npm/bin/npm-cli.js`。打包版本号从官方 `package.json` 读取。

安装到 DSH profile（需先构建/打包；`<DSH_HOME>` 默认 `~/.dsh`）：

```bash
dsh plugin --profile web add <repo>/dist/dsh-dao-memory-napi-0.1.0.tgz
# 全形态二选一：
dsh plugin --profile web add <repo>/dist/dsh-dao-memory-napi-agent-0.1.0.tgz
```

安装后重启 DSH 进程；卸载 `dsh plugin --profile web remove dsh-dao-memory-napi`
不会删除 `$DSH_HOME/storages/dao-napi/` 账本数据。健康检查：
`GET http://127.0.0.1:<port>/dsh-dao-memory-napi/health` 返回
`status=ok / driver=rust-napi / ledgerOpen=true / registeredTools`。

## 6. Node 数据迁移

```bash
cd js/dsh-dao-memory-napi
# 默认 dry-run（不写目标）
DSH_HOME=/path/to/.dsh node scripts/migrate-node-store.mjs

# 写入（目标必须不存在或为空；staging + rename）
DSH_HOME=/path/to/.dsh node scripts/migrate-node-store.mjs --confirm

# 指定源/目标/JSON 输出
node scripts/migrate-node-store.mjs --source <dir-or-file> --target <ledger.sqlite> --json
```

- 源默认 `$DSH_HOME/storages/dao_memory_store`（per-record v9–12 或旧 single-file v9–12）；
  目标默认 `$DSH_HOME/storages/dao-napi/ledger.sqlite`。
- 畸形/不支持版本的 per-record 文件计入 `skipped`；不支持的 legacy single-file 版本直接失败；
  非空目标即使带 `--confirm` 也拒绝且不改写。
- 迁移前建议备份源目录；迁移不会修改源 `dao_memory_store`。

## 7. 浏览器点击级 E2E（可选）

```bash
cd js/dsh-dao-memory-napi
# 解析 Playwright：DSH_PLAYWRIGHT 模块路径，或 DSH_REPO 工作区
DSH_REPO=/path/to/dsh DSH_DAO_E2E_OUT=<repo>/target/e2e \
  node test/e2e-ui.mjs "<http://127.0.0.1:port/?token=...>" "候选正文" "搜索词"
```

需要先在隔离 profile 的 `storages/dao-napi/ledger.sqlite` 种入一个 candidate root 并启动
DSH web；截图与 `e2e-report.json` 写入 `DSH_DAO_E2E_OUT`（默认 `./target`）。

## 8. 合规与发布门禁

```bash
python scripts/check-deps.py
python scripts/test-check-deps.py
bash scripts/check-unsafe.sh
python scripts/check-spdx-headers.py
python scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny --all-features --log-level info check advisories bans licenses sources
cargo audit
```

- `scripts/test-check-deps.py` 回归验证 Windows UTF-8 解码路径：`cargo metadata` 输出含
  UTF-8 字节 `0x8d` 时，Windows 默认 cp1252 解码在读线程抛 `UnicodeDecodeError`，旧
  `check_output` 路径返回 `None` 并在 `json.loads(None)` 处报 `TypeError`（POSIX 上直接抛
  `UnicodeDecodeError`）；修复后的 `run()` 先取 bytes 再显式按 UTF-8 解码，失败时报标签、
  命令与解码错误，并通过 `parse_json()` 校验 JSON 对象类型。
- 许可证白名单仍为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、
  `Unicode-3.0`；拒绝 copyleft；`pending_user_confirmation=true` 保持不变，**不构成法律批准**，
  白名单/拒绝族仍需用户最终确认（见 `docs/rust-rewrite/license-provenance.md`）。
- `verify.sh`/CI 的许可证门禁均带 `--all-features`；N-API 依赖（`napi`/`napi-derive`/
  `napi-build` 及其传递依赖）已登记于 `license-provenance.md`，外部包预算 80（当前 lock 77）。
- 若代理无法直连 GitHub advisory-db，可使用本地镜像配置临时运行 advisories/audit，并在记录中
  如实标注来源与日期，不得声称使用官方在线数据库。
- 全量本地校验脚本：`bash scripts/verify.sh`（Rust 默认与 all-features 检查/测试、N-API 构建与
  核心 JS 测试、依赖预算、unsafe、SPDX、许可证策略、cargo-deny、cargo-audit）。需要 Node 24、
  Python、cargo-deny、cargo-audit 与 bash。Windows 上请使用 Git Bash，并确保 `node`/`python` 指向
    符合版本要求的可执行文件；也可用 `NODE=/path/to/node`、`PYTHON=/path/to/python` 显式指定
    （脚本会校验 Node 主版本 ≥ 24）。

## 9. CI 矩阵

`.github/workflows/ci.yml` 在 `push` / `pull_request` 上运行：

- `linux-x64`：Rust 默认与 `--all-features` 的 `check`/`test`；依赖预算与 check-deps 回归测试、
  unsafe、SPDX、许可证策略与负向样例；`cargo-deny`（advisories/bans/licenses/sources）与
  `cargo-audit`；
  Node 24 + `build-native.mjs --debug` + 核心 JS 测试（明确列出 4 个核心测试文件，不运行需要
  私有 DSH 源码的集成测试）。
- `windows-x64`：Rust 默认与 `--all-features` 的 `check`/`test`；Node 24 +
  `build-native.mjs --debug` + 核心 JS 测试；依赖预算与 check-deps 回归测试、unsafe、SPDX。

CI 不包含：需要 DSH 源码/官方实验包的集成测试、Playwright E2E、公网 LLM/embedding Provider、
真实 DSH 进程重启、macOS 实机链接与运行。Linux 交叉产物与 macOS `cargo check` 仅为本机
交叉验证，不等同于实机运行验证。

## 10. 环境变量速查

| 变量 | 使用方 | 说明 |
|---|---|---|
| `CARGO` | `build-native.mjs` | 覆盖 cargo 可执行文件 |
| `DSH_DAO_NODE_PACKAGES` | `link-node-packages.mjs`、`pack-bundle.mjs` | 5 个官方 DAO 包所在目录（优先于 `DSH_REPO`） |
| `DSH_REPO` | `pack-bundle.mjs`、`link-node-packages.mjs`、`e2e-ui.mjs` | DSH 源码根；自动推导 `packages/experimental` 或解析 Playwright |
| `DSH_DAO_DIST` | `pack-bundle.mjs` | tarball 输出目录（默认 `<repo>/dist`） |
| `NPM_BIN` | `pack-bundle.mjs` | 覆盖 npm 可执行文件 |
| `DSH_DAO_NAPI_PATH` | `lib/index.js`、`migrate-node-store.mjs` | 覆盖 `.node` addon 路径 |
| `DSH_HOME` | 插件、迁移脚本 | DSH 数据根（默认 `~/.dsh`） |
| `DSH_PLAYWRIGHT` | `test/e2e-ui.mjs` | 覆盖 Playwright 模块路径 |
| `DSH_DAO_E2E_OUT` | `test/e2e-ui.mjs` | E2E 截图/report 输出目录（默认 `./target`） |

## 11. 生产边界

- **同步 N-API 调用阻塞事件循环**：`NativeMemoryStore`/`NativeMemoryEngine` 的原生调用在
  Node 主线程同步执行，大账本扫描或同步 HTTP embedding 请求期间会阻塞事件循环；这是当前
  设计取舍，DSH 主路径的常规小数据操作已在 E2E 中验证，但不适合超大库或高并发场景。
- **单写者**：同一 `ledger.sqlite` 目录同时只允许一个进程打开；不要与旧 MCP 插件
  （`storages/dao-rust/`）或独立 `dao-standalone` 共享同一数据库文件。
- **MCP 形态边界**：`dao-mcp`/`dao-standalone mcp` 为固定单 scope 的独立/兼容形态，默认投影
  共享注册表 12 工具（`p2Enabled=false` 或 `p2ExpansionTools=false` 时为 7 工具），同时支持
  现代 `2026-07-28`（`server/discover`、请求 `_meta` 信封、`resultType`）与 legacy
  `2025-06-18`/`2025-03-26`/`2024-11-05` 协商。DSH 主路径仍是 N-API 原生插件。
- **安全边界**：本地明文落盘、无静态加密、无多租户物理隔离；插件仅新增匿名只读健康路由。
- **产物策略**：`dist/`、`js/dsh-dao-memory-napi/native/`、`node_modules/`、`target/`、
  本地工具与日志均不提交；预编译 `.node` 与 tarball 按平台/发布流程构建。