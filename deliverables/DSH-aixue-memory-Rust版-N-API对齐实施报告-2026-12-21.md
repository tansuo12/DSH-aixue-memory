# DSH-aixue-memory Rust 版 — N-API 对齐实施报告（最终版）

| 项 | 值 |
|---|---|
| 实施日期 | 2026-12-21 |
| 基线 | `main` @ `0c98132` + 本次工作树修改（拆为 3 个提交推送 `origin/main`；构建/发布细节见 `docs/rust-rewrite/build-and-release.md`） |
| 对照差距清单 | `deliverables/DSH-aixue-memory-Rust版完成情况与Node版对比-2026-12-21.md` |
| 目标技术栈 | **N-API**（`napi 2.16.17` / `napi-derive 2.16.13` / `napi-build 2.2.1`）+ DSH Node.js/Cordis 官方 DAO 包 |
| 验证环境 | Windows x64 MSVC，Rust 1.100.1，Node 24.22.3，DSH 源码 `D:/deepseek`；zig cc 0.14 交叉工具链（Linux x64 / macOS arm64 编译检查） |
| 总体状态 | 对照差距清单中 **代码/接口/主路径差距均已补齐**；剩余项为外部环境验证与需用户确认的运维/法务边界（见 §4） |

> **测试数口径（GOV-05，2026-12-23 治理标注）**：本文内 `86 suites / 574 passed`、`--all-features 583 passed` 为 2026-12-21 本机 Windows x64 实测历史值（基线 `main` @ `0c98132` + 工作树，无对应 CI run 原始输出），属**未锚定历史值**；JS 核心 15/15 与 CI run `51197689580`（head `7326544`，2026-12-22，PR #5 分支，非 main 基线验证）的 `Core JS tests` 步骤一致，官方包集成 5/5 为本机验证（CI 排除需私有 DSH 官方包的集成测试，属未锚定历史值）。**当前测试数以 CI run 原始输出为唯一事实源**（如 2026-12-22 run `51197689580`、head `7326544`（PR #5 分支，非 main 基线验证）：`linux-x64` 默认 86 suites / 612 passed、all-features 621 passed；`windows-x64` 默认 578 passed、all-features 587 passed）。历史数字保留不撤。

---

## 0. 结论摘要

1. **N-API 已落地并成为 DSH 主接入方式。** 新增 `crates/adapters/dao-napi`（cdylib）与 `js/dsh-dao-memory-napi` DSH 插件包：`NativeMemoryStore` 完整实现官方 `DaoMemoryStore` 接口；`NativeMemoryEngine` 直接暴露 Rust `dao-memory` 运行时；官方 `@deepseek-ai/dsh-dao-*` 与 UI 包**零改动**运行在 Rust SQLite 账本之上。
2. **功能行为与 Node 版一致（DSH 主路径）。** 自动召回、工作记忆、12 工具（默认暴露 7 核心，P2 开启后 12）、outbox worker、显式“记住”直写、候选确认、冷索引、擦除、embedding 客户端与全形态 agent preset 全部由官方 Node 包编排，Rust 负责持久化/事务/治理/outbox/擦除/别名/扫描；已补浏览器点击级 E2E（候选 → 确认 → 活跃记忆可检索）。
3. **Windows 构建、全量测试与发布门禁全部转绿。** `cargo check --all-targets` 0 warning；默认 **86 suites / 574 passed / 0 failed / 1 ignored**；`--all-features` **583 passed / 0 failed / 1 ignored**（以上为 2026-12-21 本机 Windows 实测历史值，未锚定历史值；当前测试数以 CI run 原始输出为唯一事实源）；deps/unsafe/SPDX/license policy/test-license/cargo-deny（licenses+bans+sources）/cargo-audit 全部 PASS；advisories/audit 使用本机 gitcode 镜像的 RustSec advisory-db（非官方在线库，见 §3.1 说明）；许可证白名单仍待用户最终确认。
4. **跨平台构建能力补齐。** `scripts/build-native.mjs` 支持宿主构建与 `--target` 交叉构建（6 个 Rust triple；未知/缺失 triple 退出 2）；曾用 zig cc 交叉构建验证 Linux x64 ELF `.node`（本机生成、未提交，`native/` 已 gitignore）；Linux x64 default/all-features `cargo check`、macOS arm64 default/all-features `cargo check` 均通过；loader 按 `platform-arch` 选择二进制。macOS dylib 实际链接需 macOS/Xcode SDK（本机仅完成编译检查）。
5. **真实数据迁移与真实 profile 切换已落地。** 真实 Node 数据已迁入 `~/.dsh/storages/dao-napi/ledger.sqlite`（253 roots：176 active / 62 candidate / 15 deleted tombstone；178 ingest；132 aliases；辅助文件与冷索引已复制）；真实 `web` profile 已在磁盘上移除旧 `dsh-dao-memory-rust` 并安装 `dsh-dao-memory-napi`（备份留在 `~/.dsh/profiles/web.backup-2026-12-21/`）。正在运行的 DSH 进程需重启后加载新 profile。
6. **E2E 发现并修复了一个关键契约缺陷**：JS facade 曾把 `listReview`/`listCandidates` 错误实现为 async，官方 admin 同步读取 `.ok` 导致 UI 管理面报 `MEMORY_PANEL_UNAVAILABLE`；已改为同步并加回归测试。

---

## 1. 交付物

| 交付物 | 路径 | 说明 |
|---|---|---|
| N-API crate | `crates/adapters/dao-napi/` | `NativeMemoryStore`（31 个 store 方法 + `importBatch`/`close`/`isOpen`）、`NativeMemoryEngine`、`daoNapiVersion`/`daoNapiHasEmbedding`；`#![forbid(unsafe_code)]` 保持；默认启用 `embedding` feature |
| DSH 插件包源码 | `js/dsh-dao-memory-napi/` | `lib/index.js`（store Provider + 健康路由 + 平台二进制选择 + `normalizeWire`/FacetValue 键序归一化 + 记忆化 loader）、`cordis.patch.yml`（memory 形态）、`cordis.agent.patch.yml`（agent 全形态）、核心测试 4 文件（15 用例）+ 集成测试（5 用例）、`test/e2e-ui.mjs`（Playwright 点击级 E2E）、`scripts/{build-native,link-node-packages,pack-bundle,migrate-node-store}.mjs`、`README.md` |
| 本机构建产物（不入库） | `js/dsh-dao-memory-napi/native/` | `win32-x64/dao_napi.node`（Windows x64，本机实测）、`linux-x64/dao_napi.node`（Linux x64 ELF，zig 交叉构建，6,460,312 bytes）；`native/` 已在 `.gitignore`，由 `build-native.mjs` 重新生成 |
| 本机构建产物（不入库） | `dist/dsh-dao-memory-napi-0.1.0.tgz` | memory 形态；内嵌 5 个官方 DAO 包（`bundledDependencies`）+ 本机已构建的平台原生插件目录；`dist/` 已在 `.gitignore` |
| 本机构建产物（不入库） | `dist/dsh-dao-memory-napi-agent-0.1.0.tgz` | 全形态（`preset-dao` + `dao-substrate-agent`） |
| 迁移脚本 | `js/dsh-dao-memory-napi/scripts/migrate-node-store.mjs` | Node per-record/single-file（v9–12）→ Rust SQLite；默认 dry-run、`--confirm` 落盘、自动 tombstone、复制 cold sqlite/P2/遗忘/别名向量/工作记忆；支持 `--source`/`--target`/`--json`；默认目标 `storages/dao-napi/ledger.sqlite` |
| 架构/构建文档 | `docs/rust-rewrite/napi-integration.md`、`docs/rust-rewrite/build-and-release.md` | 架构、N-API 接口、迁移、行为对齐、最终验证与边界；可复现构建/测试/打包/E2E/CI 步骤与环境变量 |
| MCP 文档 | `docs/rust-rewrite/mcp-tools.md` | 参数投影改为全量透传；补充 DSH MCP 客户端兼容性实测与 2026-07-28 边界 |
| E2E 证据 | `deliverables/evidence-2026-12-21/` | `e2e-report.json`、`e2e-candidate.png`、`e2e-confirmed.png` |
| T-I21 报告标注 | `docs/deliveries/T-I21/T-I21-integration-report.md` | 保留历史原文并加历史/取代说明；未合并该分支旧代码（会回退 `outputSchema` 修复）、未改动远端分支 |

---

## 2. 差距逐项处理结果

状态口径：**已完成** = 已实现并有本机/交叉构建验证；**已完成（主路径）** = DSH 主路径闭环，旧独立入口按设计保留；**环境限定** = 代码/本机构建产物完成，真实运行需对应外部环境。

| 编号 | 原报告差距项 | 处理结果 | 状态 | 证据 / 边界 |
|---|---|---|---|---|
| P0-1 | 写入闭环断开：`remember` 只入队 pending ingest，无 worker 提升/确认 | 官方 `dao-memory` worker 运行在 Rust store 上：`remember → lease/extract/stage/complete → candidate → confirm → active → search`；旧 MCP 插件由新插件取代 | **已完成** | `test/integration-node-packages.test.mjs` 写入闭环测试；浏览器 E2E 点击确认成功 |
| P0-2 | Windows 完整构建/测试失败 | Unix 专属分支/测试/导入加 `cfg` 门控；路径断言宿主无关；Windows TCP 测试去瞬态；清理全部警告 | **已完成** | Windows check 0 warning；默认 574 passed；all-features 583 passed（2026-12-21 本机历史值，未锚定历史值） |
| P0-3 | DSH 内无主动召回 / 无 TS Cordis 壳 | N-API store Provider + 官方 `dsh-dao-memory` 包实现等价适配层（官方包零改动）；`agent/pre-step` 自动召回、工作记忆、worker、工具、admin 全运行 | **已完成** | 集成测试断言注入 `mem-1@rev-1`；真实 DSH 健康路由 7 个 `dao_memory_*` 工具；agent 变体启动通过 |
| P1-1 | UI/管理面无传输层 | 官方 `client-ui-dao-memory`（Remote 30 方法/React 五标签/设置页/locale）直接挂载；store 端齐全方法 | **已完成（含点击级 E2E）** | Playwright Chromium：管理弹窗候选 Tab → 点击确认 → “已保存”、候选 1→0 → 记忆 Tab 搜索命中；证据 `deliverables/evidence-2026-12-21/` |
| P1-2 | 单写者锁与多进程管理冲突 | 主路径改单 DSH 进程内：store/worker/admin/UI 共享同一 Rust 账本句柄；数据目录改为 `storages/dao-napi/` 与旧 MCP `dao-rust/` 隔离 | **已完成** | 健康路由 `ledgerOpen:true`；旧 MCP/独立 sidecar 互斥边界保留在文档 |
| P1-3 | T-I21 分支回退 `outputSchema` 且未合并 | 仅给 `T-I21-integration-report.md` 加历史/取代说明；不合并会回退 `0c98132` 的旧代码/测试 | **已完成（文档标注）** | 旧远端分支 `origin/trae/agent-i21-dual-form` 未合并、未改动，仍待用户删除/rebase |
| P1-4 | 发布 exe 未编译 embedding、真实 Provider 未测 | `build-native.mjs` 默认启用 `embedding`（`--no-embedding` 可关）；重新构建 `dao-napi` 与旧插件 `dao-standalone.exe`（含 rustls）；Node 官方 embedding 客户端 + Rust `NativeMemoryEngine` 均对本地 OpenAI-compatible HTTP 端点实测（认证头/模型/批输入/向量落盘） | **已完成（本地端点实测）** | `test/engine.test.mjs`、`test/integration-node-packages.test.mjs`；公网真实账号/HTTPS Provider 未用密钥联调 |
| P1-5 | 真实旧数据迁移未验；明文/擦除残留风险 | 迁移工具补齐 `dao-memory-cold.sqlite` 复制；真实数据已 `--confirm` 迁入 `~/.dsh/storages/dao-napi/`；源 `dao_memory_store` 未改动；旧 `dao-rust` 保留原样 | **已完成（现网迁移）** | 253 roots（176 active/62 candidate/15 deleted tombstone）/253 revisions/178 ingest/15 erasure/132 aliases；辅助文件已复制；cold sqlite integrity ok；明文/无静态加密仍为既有边界（P2-6） |
| P1-6 | 验证/发布证据缺口 | 安装 `cargo-deny 0.22.3`、`cargo-audit 0.23.0` 到 `target/tools/bin`（不入库）；全部门禁复跑并归档日志于 `target/` | **已完成** | deps/unsafe/SPDX/license/test-license/deny licenses-bans-sources/advisories/cargo-audit 全 PASS；许可证白名单仍需用户法务确认 |
| P1-7 | 配置路径/跨平台生成不一致 | 修复 `config_format.rs`、`mcp_config.rs` 路径断言为宿主无关；4 个 Windows 失败消除 | **已完成** | Windows 全量测试绿；跨平台检查通过 |
| P1-8 | MCP 能力面受限（6 工具/无 Session/固定 scope/协议旧） | DSH 主路径由 N-API 原生插件提供 7（P2 开启 12）工具与 Session 语义；旧 MCP 保留为独立 legacy 形态；用 DSH `@modelcontextprotocol/client 2.2.0` 实测 `versionNegotiation:auto` 回退 `2025-06-18` 可正常 initialize/tools-list/tools-call | **已完成（主路径）/旧 MCP legacy** | 2026-07-28 现代协议（`server/discover`/信封/`resultType`）未实现；旧 MCP 不再作为 DSH 主路径 |
| P2-1 | 语义细节差异 | 主路径由官方 JS 包执行排序/召回/工具/worker/UI；JS facade 归一化 `FacetValue` 键序保证 UI contentHash 一致；修正 `listReview/listCandidates` 同步契约 | **已完成（主路径）** | 键序断言 + 同步返回回归测试；Rust 独有错误码折叠/outbox 更严格等边界保留说明 |
| P2-2 | MCP 参数投影丢参 | **已修复**：`project_tool_arguments` 校验通过后原样转发所有声明参数（`facetPrefix`/`space`/`lang`/labels/ObjectType 等）；更新 `mcp_tools.rs` 回归测试与文档 | **已完成（Rust MCP）** | 旧 Node MCP `callsOf` 未改（外部仓库）；DSH 主路径用 N-API 原生工具不受影响 |
| P2-3 | 测试告警/死代码 | 清理 Windows 下未使用导入/重复告警；`cargo check --all-targets` 默认与 all-features 均 0 warning | **已完成** | 见 §3.1 |
| P2-4 | 插件文档漂移 | 新增/更新新插件 README、`napi-integration.md`；修正旧插件 README“5 个旧 TS 包”为“9 个历史非官方 TS 包快照”并注明 embedding 重建 | **已完成** | `D:/deepseek/plugins/dsh-dao-memory-rust/README.md` |
| P2-5 | 插件平台限制 | 源码跨平台；`build-native.mjs` 支持 6 个 `--target` triple，`pack-bundle.mjs` 收集本机已构建的 `native/*` 平台目录，loader 按 platform-arch 选择；Linux default/all-features check + Linux release `.so` 交叉构建成功；macOS arm64 default/all-features check 通过 | **已完成（交叉构建）** | 仓库不提交预编译 `.node`；Linux `.so` 未在 Linux 实机启动；macOS dylib 链接需 Xcode SDK，未在 macOS 链接/运行 |
| P2-6 | 安全边界（明文、无静态加密、单机信任） | 设计边界未变；新插件无额外网络监听（仅匿名只读健康路由，无路径/正文/凭据）；数据目录隔离 | **接受（需用户确认）** | `SECURITY.md` 仍适用；N-API 运行在 DSH 进程内，信任边界等同 DSH 宿主 |
| 5.4-A | 自动召回缺失 | 官方 `dao-memory` 在 `agent/pre-step` 注入召回/工作记忆 | **已完成** | 集成测试断言注入消息含 `mem-1@rev-1` |
| 5.4-B | 写路径断链/显式“记住”直写缺失 | 官方 `auto-write` + worker 运行于 Rust store | **已完成** | 显式 `remember desk.finish is oak` → `conv-*` active；erasure 测试通过 |
| 5.4-C | 工具面缩小（DSH 仅 6） | N-API 原生注册 7 核心工具（P2 开启 12）；`NativeMemoryEngine` 同样暴露 7（P2 关闭） | **已完成** | 健康路由 `registeredTools` 7 个；引擎测试 `toolsList` 7 个 |
| 5.4-D | 管理/UI 不可用 | 官方 `client-ui-dao-memory` + `daoMemoryAdmin` 全量挂载，并完成点击级 E2E | **已完成** | 见 P1-1 证据 |
| 5.4-E | 配置不兼容（YAML vs 严格 JSON） | DSH 主路径使用官方 Cordis/Schemastery 配置与默认值；Rust 严格 JSON 保留给独立形态/`NativeMemoryEngine` | **已完成（主路径）** | 插件配置字段与官方 `dao-bundle` 一致；数据路径 `storages/dao-napi/` |
| 5.4-F | 存储/并发语义不同 | 账本统一为 Rust SQLite（WAL + 目录锁）；Node JSON 数据由迁移脚本导入，真实数据迁移完成 | **已完成** | 见 P1-5；单写者语义符合本地设计 |
| 5.4-G | embedding/语义唤醒不可用 | 发布 addon 默认编译 embedding；官方 Node 客户端与 Rust N-API 引擎均对本地 HTTP 端点实测 | **已完成（本地端点）** | 公网真实账号未联调 |
| 5.4-H | P2/遗忘/别名回填/LLM 抽取仅库级 | 官方 `dao-memory` 全量逻辑运行于 Rust store：P2 运行时/管理面、遗忘提议、别名回填、抽取 worker、冷整理均已接线 | **已完成（代码路径）** | 依赖宿主 LLM 路由/`sessionQuery` 的真实模型端到端未联网验证；P2 默认关闭与 Node 一致 |
| 5.4-I | 两端 MCP 丢参/协议版本差 | Rust MCP 丢参已修复；协议兼容性用 DSH MCP 客户端实测；DSH 主路径不经过 MCP | **已完成（主路径）/旧 MCP legacy** | 2026-07-28 现代协议仍不实现 |

---

## 3. 验证记录（全部为本机实测；2026-12-21）

### 3.1 Rust 与发布门禁

```text
cargo check --workspace --all-targets --locked                 exit=0, 0 warning
cargo test  --workspace --locked                               exit=0, 86 suites / 574 passed / 0 failed / 1 ignored  # 2026-12-21 本机历史值，未锚定历史值
cargo check --workspace --all-targets --all-features --locked  exit=0, 0 warning
cargo test  --workspace --all-features --locked                exit=0, 86 suites / 583 passed / 0 failed / 1 ignored  # 2026-12-21 本机历史值，未锚定历史值
python scripts/check-deps.py                                   RESULT=PASS（10 成员；direct 5/10；tier1/3 35/80；tier2 77/80；禁 tokio/sqlx）
bash scripts/check-unsafe.sh                                   RESULT=PASS（10/10 forbid(unsafe_code)，0 token）
python scripts/check-spdx-headers.py                           RESULT=PASS（218/218；当前 main 实测）
python scripts/check-license-policy.py                         RESULT=PASS（87 包全部允许；gathered_crates=66；Linux/Windows target graph OK）
bash scripts/test-license-policy.sh                            exit=0（MIT 正对照通过；GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL 负样例全部拒绝）
cargo deny --all-features --log-level info check licenses bans sources   exit=0，0 errors/0 warnings
cargo deny --config <本地镜像配置> --all-features check advisories        exit=0，advisories ok
cargo audit --db target/advisory-db --no-fetch --stale         exit=0（1662 advisories / 87 crates / 0 vulnerabilities）
```

跨平台验证（zig cc/ar + Rust std 1.100.1 交叉环境；项目 `deny.toml` 未改为镜像）：

```text
cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu --locked                 exit=0
cargo check --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --locked exit=0
cargo build -p dao-napi --release --features embedding --target x86_64-unknown-linux-gnu        exit=0
  -> target/x86_64-unknown-linux-gnu/release/libdao_napi.so（ELF，6,460,312 bytes）
cargo check --workspace --all-targets --target aarch64-apple-darwin --locked                    exit=0
cargo check --workspace --all-targets --all-features --target aarch64-apple-darwin --locked     exit=0
```

说明：本机 PATH 默认无 `cargo-deny`/`cargo-audit`，二者已安装到 `target/tools/bin/`（构建产物，不入库）；
advisories/audit 使用 gitcode 镜像的 RustSec advisory-db（2026-12-19，1662 条），因为代理对 GitHub
release/git 直连受限；`deny.toml` 仍保持官方默认来源。

### 3.2 JS / Node 24.22.3

核心测试（`cd js/dsh-dao-memory-napi && node --test test/store.test.mjs test/engine.test.mjs
test/migration.test.mjs test/scripts.test.mjs`，`npm test`）：**15/15 通过**（2026-12-21 本机；与 CI run `51197689580`（head `7326544`，2026-12-22，PR #5 分支，非 main 基线验证）的 `Core JS tests` 步骤一致）——存储契约（含
`listReview/listCandidates` 同步返回、FacetValue 键序、幂等 `close()`）、`NativeMemoryEngine`
（含本地 HTTP embedding）、Node→Rust 迁移（正常/非空目标拒绝/畸形 per-record 跳过/不支持
single-file 版本拒绝）、脚本参数与环境校验。

官方包集成测试（先设 `DSH_DAO_NODE_PACKAGES` 或 `DSH_REPO` 并 `link-node-packages.mjs`；
`node --test test/integration-node-packages.test.mjs` / `npm run test:integration`）：**5/5 通过**（2026-12-21 本机；CI 排除需私有 DSH 官方包的集成测试，无对应 CI run，属未锚定历史值）
——官方 `dao-memory` 挂载/召回注入、`remember → worker → candidate → confirm → active → search`
闭环、显式记住直写+冷索引、`admin.erase`、本地 HTTP embedding。旧文档中的
`node --test test/*.test.mjs` 会把需要私有 DSH 官方包的集成测试一并匹配，已废弃。

### 3.3 浏览器点击级 E2E（Playwright Chromium）

`node test/e2e-ui.mjs <dsh-web-token-url> [candidateText] [searchText]` 在最终 tarball 安装的隔离
profile 实测（证据 `deliverables/evidence-2026-12-21/`）：

1. 关闭“预览版说明”/“开始使用”引导；
2. 侧边栏“记忆管理” → 候选 Tab 显示 `final-lamp.material` 与 `the final demo lamp is brass`；
3. 点击行内“确认” → 候选 1→0、提示“已保存”；
4. 记忆 Tab 搜索 `brass` → 显示已激活记忆。

### 3.4 DSH、真实数据与真实 profile

- 隔离 profile 安装最终 tarball：`dsh plugin --profile final2 add ...` exit 0；`--dump-config` 含
  `dao-memory-store-rust`（`storages/dao-napi/ledger.sqlite`）、官方 DAO 行与 `dao-memory-ui`；
  web 启动健康路由返回 `status=ok / driver=rust-napi / ledgerOpen=true / 7 工具`。
- 真实 `web` profile（磁盘）已切换：移除 `dsh-dao-memory-rust`、安装 `dsh-dao-memory-napi`；
  备份 `~/.dsh/profiles/web.backup-2026-12-21/{package.json,cordis.patch.yml,pnpm-lock.yaml}`；
  `--dump-config` 校验通过且不再包含旧插件。运行中的旧 DSH 进程（PID 58448 等）未强制终止，
  需用户重启后加载新 profile。
- 真实 Node 数据迁移：`DSH_HOME=C:/Users/huyuf/.dsh node scripts/migrate-node-store.mjs --confirm`
  exit 0，target `C:/Users/huyuf/.dsh/storages/dao-napi/ledger.sqlite`；记录见 P1-5；辅助文件
  （`dao-forgetting-proposals.json`、`dao-memory-p2.json`、`dao-alias-vectors.json`、
  `dao-memory-cold.sqlite`、`dao-working-memory/`）已复制；按真实 scope 读取 176 active / 62 candidate；
  `dao-memory-cold.sqlite` `PRAGMA integrity_check` = ok；源 `dao_memory_store` 未改动。

---

## 4. 仍需确认 / 外部环境遗留问题

1. **运行中的 DSH 需重启**：真实 `web` profile 已在磁盘切换并迁移数据，但当前运行中的 DSH 进程
   （旧插件 + 旧 MCP 子进程）仍持有旧 `storages/dao-rust/ledger.sqlite` 锁。重启 DSH 后将加载新插件与
   `storages/dao-napi/ledger.sqlite`；旧 `storages/dao-rust/` 与 `storages/dao_memory_store/` 保留未删，
   确认无误后可自行清理。
2. **许可证白名单与 N-API 依赖预算需最终确认**：按 2026-12-21 指令已将传递依赖上限 60→80
   （当前 lock 77、tier1/3 35）并允许 `napi/napi-derive`；`deny.toml` 白名单仍为 7 项宽松许可证，
   不构成法律批准，需用户/法务最终确认。
3. **macOS / Linux 实机运行**：Linux x64 `.node` 已本机交叉构建验证（未提交，`native/` 已 gitignore），
   但未在 Linux 实机启动；macOS arm64 已通过 default/all-features `cargo check`，dylib 链接需
   macOS + Xcode SDK（在 macOS 上执行 `node scripts/build-native.mjs` 即可生成
   `native/darwin-arm64/dao_napi.node`）。
4. **公网真实 Provider 联调**：embedding 已用本地 OpenAI-compatible HTTP 端点实测（Node 与 Rust
   两侧）；未使用真实 OpenAI/Azure/Ollama/Cohere 账号与公网 HTTPS 联调；真实 LLM 抽取/整理、
   P2 后台维护的模型端到端也未联网验证（代码路径由官方包执行且已挂载）。
5. **旧 T-I21 远端分支**：`origin/trae/agent-i21-dual-form` 仍含会回退 `outputSchema` 修复的旧提交，
   未合并、未改动；请用户另行删除或 rebase。
6. **旧 MCP 路线处置**：`dao-standalone mcp`、sidecar、旧 `dsh-dao-memory-rust` 仍保留 legacy 行为
   （6 工具、单 scope、规范协议最高 2025-06-18；2026-07-28 现代协议未实现）。建议确认新插件稳定后
   退役旧插件与旧安装包 `D:/deepseek/dist/dao-plugin-install-package-0.3.0-rc.2`；如保留纯 MCP 独立形态，
   需要另行扩展 ingest 处理/确认入口（单写者锁下不能靠独立 CLI）。
7. **安全边界接受度**：本地明文落盘、无静态加密、无多租户物理隔离、同机同用户可绕过建议性文件锁；
   新插件仅新增匿名只读健康路由（无路径/正文/凭据）。需要用户确认部署环境接受这些边界。

---

## 5. 复现命令

```bash
# Rust 全量（Windows 示例）
export PATH="$HOME/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin:$PATH"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo check --workspace --all-targets --all-features --locked
cargo test --workspace --all-features --locked
python scripts/check-deps.py
bash scripts/check-unsafe.sh
python scripts/check-spdx-headers.py
# 发布门禁（需 cargo-deny/cargo-audit；本机位于 target/tools/bin）
export PATH="$PWD/target/tools/bin:$PATH"
python scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny --all-features --log-level info check licenses bans sources
# 本机代理受限时用 mirror advisory db：
# cargo deny --config target/deny-audit-local.toml --all-features check advisories
# cargo audit --db target/advisory-db --no-fetch --stale

# JS / N-API（Node 24.22.3+；核心测试不需要 DSH 源码）
cd js/dsh-dao-memory-napi
node scripts/build-native.mjs            # 默认含 embedding；--no-embedding 关闭；支持 --target
node --test test/store.test.mjs test/engine.test.mjs test/migration.test.mjs test/scripts.test.mjs  # 15/15（CI run 51197689580，head 7326544，2026-12-22，PR #5 分支，非 main 基线验证，同步骤覆盖）
# 可选：官方包集成测试（需设 DSH_DAO_NODE_PACKAGES 或 DSH_REPO）
# node scripts/link-node-packages.mjs
# node --test test/integration-node-packages.test.mjs   # 5/5（本机历史值，无对应 CI run，未锚定历史值）
# 可选：打包（需设 DSH_DAO_NODE_PACKAGES 或 DSH_REPO；默认 <repo>/dist）
# node scripts/pack-bundle.mjs

# 迁移（默认 dry-run；DSH_HOME 默认 ~/.dsh）
node scripts/migrate-node-store.mjs
node scripts/migrate-node-store.mjs --confirm

# DSH 隔离安装冒烟
cd D:/deepseek
DSH_HOME=<tmp> node --import tsx/esm apps/cli/src/bin.ts --profile test --from-default-profile web --dump-config
DSH_HOME=<tmp> DSH_AGENTS_HOME=<tmp>/agents node --import tsx/esm apps/cli/src/bin.ts plugin --profile test add <repo>/dist/dsh-dao-memory-napi-0.1.0.tgz
DSH_HOME=<tmp> DSH_AGENTS_HOME=<tmp>/agents node --import tsx/esm apps/cli/src/bin.ts --profile test --no-open --port 0
curl http://127.0.0.1:<port>/dsh-dao-memory-napi/health

# 浏览器点击级 E2E（先用 NativeStoreAdapter importBatch 在隔离 profile 的
# storages/dao-napi/ledger.sqlite 种一个 candidate root，再启动 DSH web）
cd js/dsh-dao-memory-napi
DSH_REPO=D:/deepseek DSH_DAO_E2E_OUT=<repo>/target/e2e \
  node test/e2e-ui.mjs "<http://127.0.0.1:port/?token=...>" "候选正文" "搜索词"
```

完整环境变量、交叉构建、CI 矩阵与产物策略见 `docs/rust-rewrite/build-and-release.md`。
本次改动拆分为 3 个提交推送 `origin/main`：① N-API + JS 插件（含依赖政策）；② Windows/MCP
修复；③ 文档/CI/合规证据（本报告与 `build-and-release.md` 等）。
