# T-V18：T-I18 独立形态装配独立验证报告

| 项 | 值 |
|---|---|
| 任务 | T-V18：T-I18 独立形态装配的独立验证（责任角色：测试 `dsh-test-engineer`，独立于实现者；只报告不修） |
| 执行日期 | 2026-12-20（Asia/Shanghai，UTC+08:00） |
| 被验对象 | `deliveries/T-I18/`：`T-I18-standalone.patch` 208540 B / `106a489e4330db89fdee6eb25c1c020128d3df890aecdbb91a502f585d1ee1ed`；`standalone.md` 31671 B / `617f796a5ff1f41213b24879bcca56cda62f4fbf3a126652b2fdec6690d2093b`；`FILES.tsv` 19 数据行；`SHA256SUMS.txt` 19 行；`evidence/` 17 个文件；交付目录实有 21 文件（另含清单两份自身） 【外部历史】 |
| 验证链 | T-I10(`09e56adf`) → T-I11(`0e2e6784`) → T-I22(`9cc57cd5`) → T-I12(`f67907e8`) → T-I16(`e03ba31f`) → T-L03 v4(`8ea044d5`) → T-I14(`650d533f`) → T-I15(`aa9692e6`) → T-I23(`74e18c59`) → T-I24(`11ecf0a9`) → T-I25(`a7af5c40`) → T-I17(`fc7b31e5`) → T-I13(`aafc214c`) → T-I18(`106a489e`)；共 14 个补丁，从空目录重建 |
| 环境 | Linux x86_64 6.18.5；rustc/cargo 1.100.1；Python 3.13.5；git 2.47.3；sqlite3 3.46.1；cargo-deny 0.22.3；cargo-audit 0.23.0；`CARGO_NET_OFFLINE=true`；沙箱无系统 gcc，使用 `python3 -m ziglang` 临时包装 `cc/ar`（仅环境适配，不写入仓库） |
| 唯一主交付物 | `verification/T-V18-standalone-verify.md` + `verification/T-V18-evidence/` 【外部历史】 |
| 只读纪律 | 未修改共享盘任何交付物、未修改实现代码、未合并/建 PR；链重建、探针、黑盒脚本全部在 `<历史工作区>/tv18/` 独立副本执行；探针源码归档于证据 `probes/` |

> **2026-12-20 T-G18R 校正**：原 518/527 为旧计数；按取证 GitHub Actions run `50618365638`（`main` `6be4456`）与 `docs/rust-rewrite/standalone.md` 统一为默认 **519 passed; 0 failed; 1 ignored（74 suites）** / all-features **528 passed; 0 failed; 1 ignored（74 suites）**（all-features 528 为静态推导口径，CI run `50618365638` 仅默认特性验证 519）。未伪造新日志，历史日志证据保留。

---

## 0. 结论

**总体判定：PASS（无阻断项；6 项低风险发现/观察，详见 §4）。**

任务要求的八项独立核验全部完成且有可复跑证据：取件/清单/共享盘一致、14 步链正向/反向/再应用/整链重放树哈希一致且补丁无 T-I13 路径 hunk；真实端到端（真实配置、真实空目录、真实 SQLite 账本/冷库、真实 MCP stdio 6 工具、重启持久化）通过；迁移命令全部委托工作区库、无 fork/exec 子进程、dry-run 默认、损坏/半迁移/回滚再迁移均按契约；失败矩阵逐项显式失败且日志/错误不含正文、凭据与绝对私有路径，无内存/临时目录回退；单实例/写者锁/并发启动/sidecar 互斥/kill -9 重启通过；MCP 与 serve stdout 纯净；测试计数 519/528（74 suites，1 ignored）与基线 493 / 前置 T-I13 507 独立复现；门禁 deps/unsafe/SPDX(186/186)/license/deny/audit 全通过；零新外部 crate、零新稳定错误码、`Cargo.lock` 仅新增内部边；`dao-mcp` 无配置改为显式错误且 6 工具行为无回归。

**逐项判定：**

| # | 校验项 | 判定 | 关键退出码/证据 |
|---:|---|---|---|
| 1 | 取件哈希/清单/共享盘 cmp；链正/反向/再应用/整链重放与树差异；补丁无 T-I13 路径 | **PASS** | 全部 0；`01-integrity.log`、`02-chain-verification.log` |
| 2 | 真实端到端（无 mock）配置→自检→写入→MCP stdio 6 工具→冷索引落盘→重启 | **PASS** | 各命令 0；`04-e2e.log`、`04-mcp-run1.jsonl`、SQLite `integrity_check=ok` |
| 3 | 迁移命令（dry-run/confirm/verify/rollback/export/status、半迁移/损坏/回滚再迁移、无子进程） | **PASS** | 预期 0/1；`05-migration.log`、`05-no-subprocess.log` |
| 4 | 失败矩阵（配置/存储/权限/冲突/embedding/wakeSemantic/p2 组合）显式失败、无泄露、无回退 | **PASS（带 F-01～F-04 低风险备注）** | 各失败 1、纯净检查全 True；`06-failure-matrix.log`、`06-p2-combinations.log` |
| 5 | 单实例/锁（并发启动、sidecar 与 standalone 互斥、kill -9 重启） | **PASS** | 1 胜 4 败、互斥 rc=1、重启 rc=0；`07-single-instance.log` |
| 6 | `mcp` 与 `serve` stdout 仅协议帧、诊断走 stderr | **PASS** | 0；`08-stdout-purity.log` |
| 7 | 测试自数 519/528、分组、新增真实、既有未删改、5 处断言；门禁；零新外部 crate/错误码；Cargo.lock | **PASS** | 0；`03-test-counts.log`、`03-*.log`、`10-codes-deps.log` |
| 8 | 行为变更：`dao-mcp` 无配置显式错误；T-I25 六工具未回归 | **PASS** | rc=1 显式错误且零文件；六工具全通过；`09-mcp-behavior.log` |

---

## 1. 范围与方法

- 独立在 `<历史工作区>/tv18/` 从空目录按正式链逐补丁重建；所有测试、探针、黑盒脚本均独立编写/执行，不引用实现方自检日志作为通过依据。
- 所有“证据”文件均为本任务独立命令输出，位于 `verification/T-V18-evidence/`；`exit-codes.txt` 汇总各脚本退出码。 【外部历史】
- 只读检查共享盘交付物；`T-I18` 补丁与说明只复制到工作区读取。未修改任何交付物或 `chain` 之外的实现文件。
- 真实端到端中，T-I25 六工具只提供候选入队（`dao_memory_remember`）而不提供候选转活跃记忆的工具；因此“写入若干记忆”分为两步并如实披露：
  1. 用独立探针可执行体 `probes/seed_ledger.rs`（通过工作区真实 `dao_core::ledger::Ledger::open` 打开真实 SQLite 文件并 `write_batch`，非 mock）写入 3 条活跃记忆；
  2. 再通过真实 `dao-standalone mcp` 进程的 `tools/call dao_memory_remember` 写入 2 条候选（落盘到 `ingest` 表）。
  最终由真实二进制搜索命中冷索引并跨进程重启保留；账本与冷库的真实 SQLite 文件通过魔数、`PRAGMA integrity_check`、表清单与行计数独立确认。

---

## 2. 交付物

- 报告：`verification/T-V18-standalone-verify.md`（本文件）
- 证据目录：`verification/T-V18-evidence/`（`SHA256SUMS.txt` 自校验；共 65 个文件） 【外部历史】
  - 环境与汇总：`00-env.txt`、`exit-codes.txt`
  - 取件/链：`01-integrity.log`、`01-sha256sums.log`、`02-chain-verification.log`、`02-chain-apply.log`、`02-chain-reverse-replay.log`、`02-final-tree.sha256`
  - 编译/测试/门禁：`03-cargo-check.log`、`03-cargo-test-default.log`、`03-cargo-test-allfeatures.log`、`03-test-counts.log`、`03-test-base17-default.log`、`03-test-stage13-default.log`、`03-deps.log`、`03-deps-allfeatures.log`、`03-unsafe.log`、`03-spdx.log`、`03-license-policy.log`、`03-license-policy-negative.log`、`03-cargo-deny.log`、`03-cargo-audit.log`、`03-cargo-build-default.log`、`03-cargo-build-allfeatures.log`、`10-codes-deps.log`
  - 真实端到端：`04-validate.json`、`04-selfcheck-initial.json`、`04-selfcheck-after-seed.json`、`04-seed.log`、`04-mcp-run1.jsonl`、`04-mcp-run2-restart.jsonl`、`04-dao-mcp-run3.jsonl`、`04-selfcheck-after-run.json`、`04-e2e.log`
  - 迁移：`05-migration.log`、`05-migrate-*.json`、`05-no-subprocess.log`、`05-exec-hook-positive.log`
  - 失败矩阵/开关：`06-failure-matrix.log`、`06-p2-combinations.log`
  - 锁/纯 stdout/行为：`07-single-instance.log`、`08-stdout-purity.log`、`09-mcp-behavior.log`
  - 脚本/探针源码：`probes/e2e_mcp.py`、`probes/migration_test.py`、`probes/failure_matrix.py`、`probes/single_instance.py`、`probes/mcp_behavior.py`、`probes/exec_hook.c`、`probes/seed_ledger.rs`

---

## 3. 验证证据（逐项）

### 3.1 取件、清单、共享盘与 14 步链 — PASS（exit 0）

- `sha256sum -c SHA256SUMS.txt` 19/19 OK，exit 0；`FILES.tsv` 19 行逐行复算：`bad=[] missing=[] extra=[]`；补丁/说明主哈希与任务卡一致。
- 与共享盘 `deliveries/T-I18` 执行 `diff -rq`：exit 0（无漂移）。 【外部历史】
- 链重建（`02-chain-verification.log`）：
  - STEP1..STEP14 全部 `CHECK=0 APPLY=0`；文件数 20→30→38→61→93→96→124→153→165→174→185→206→217→226；最终树哈希与 `02-final-tree.sha256` 差异 exit 0。
  - 独立空目录整链重放 14 步全部 0；重放树与正向树差异 exit 0。
  - 反向：T-I18 `apply -R --check/apply` 均 0；再退 T-I13 后与 T-I17 基线 `diff -rq` exit 0；重放 T-I13+T-I18 后与最终树差异 exit 0。
  - 另外全链 14 个补丁按逆序全部 `-R` 回退：全部 CHECK/APPLY=0，残余文件 0。
- T-I13 路径约束：补丁 16 个改动文件中**无任何** `dao-migrate`、`dao-core/src/migration`、`migration.md` 路径 hunk（`forbidden_hunk_paths=0`）；全文中 `dao-core/src/migration=0`、`migration.md=0`，`dao-migrate` 仅 4 处出现在 `docs/rust-rewrite/standalone.md` 正文（见 F-06 文档漂移，非文件改动）。
- 改动面 16 文件：Cargo.lock、sidecar service、standalone 6 文件、dao-memory 6 文件、standalone.md；新增/修改均在 T-I18 范围。

### 3.2 真实端到端（无 mock） — PASS

证据：`04-*.jsonl`、`04-e2e.log`、`04-selfcheck-*.json`、`04-seed.log`。

- 空目录 `e2e/root`，仅 `config.json`（`configVersion=1`，dao-memory/cold/mcp 三段）：
  - `config validate` exit 0，stdout 为安全摘要（无路径/凭据/正文），stderr 空；
  - `self-check` exit 0：`ledger=initialize, cold=initialize, vectorIndex=initialize, aliasVectorIndex=initialize, p2State=unset`。
- 用探针真实写入 3 条活跃记忆到 `ledger.sqlite`（探针 exit 0，`path_kind=sqlite`）；`self-check` exit 0：`ledger=existing, cold=initialize`。
- `dao-standalone mcp` 启动会话（9 个请求）：
  - 进程 exit 0，stdout 9 行**全部**是合法 JSON-RPC 帧，stderr 0 字节；
  - `tools/list` 返回 6 工具：`dao_memory_search/get/object/facets/remember/forget`；
  - `tools/call remember` 两次（不同 `sourceRef`）→ 两个不同 operation id，返回 `candidate queued: … (candidate only; not active memory)`；
  - `tools/call search("white")` → 命中真实冷索引 `cold memory mem-desk-other@rev-mem-desk-other …`；`search("black")`、`get`、`object("lamp")`、`facets("thing")` 均返回预期内容。
- 真实文件落盘（独立 SQLite 客户端检查，非进程内存）：
  - `ledger.sqlite`：魔数 `SQLite format 3\0`，`PRAGMA integrity_check=ok`，表 `aliases/erasure_rules/facet_schemas/ingest/ledger_meta/revisions/roots`；`roots=3, revisions=3, ingest=2`；`ingest` 行实际包含两条 MCP remember 正文；
  - `cold.sqlite`：魔数同上，`integrity_check=ok`，表 `documents/reviews/state`，`documents=3`。
- 同一配置再次 `self-check` exit 0：`ledger=existing, cold=existing`（vector/alias 仍 initialize，因默认 embedding 关闭未写向量文件）。
- 重启（新进程）：
  - `dao-standalone mcp` 新进程 search `"white"` 与 `"glass"` 仍命中冷索引 `mem-desk-other` / `mem-window-material`，exit 0、stderr 空；
  - `dao-mcp` 二进制同路径重启同样返回 6 工具并命中持久冷索引，exit 0、stderr 空。
- 证明非内存/临时回退：生产代码扫描无 `open_in_memory`/`:memory:`/`temp_dir`/`/tmp` 字面；装配路径仅调用 `Ledger::open(path)` 与 `ColdSqliteStore::new(path)`（`10-codes-deps.log` 附静态检查）。所有写入均出现在配置指定的真实路径文件中。

### 3.3 迁移命令与无子进程 — PASS

证据：`05-migration.log`、`05-migrate-*.json`、`05-no-subprocess.log`。

真实合成旧数据夹具（`ledger/ledger.json` domainVersion 12 + `vector-index.json` v2），全部通过 `dao-standalone` 子命令执行：

| 操作 | 退出码 | 观测 |
|---|---:|---|
| `migrate`（默认 dry-run） | 0 | `status=planned, dryRun=true, writesPerformed=false`；target/backup 均未创建 |
| `migrate --confirm` | 0 | `status=migrated, writesPerformed=true`；target/ledger.sqlite 真实 SQLite（魔数、integrity ok、roots=1）、manifest/backup 存在 |
| `status --target` | 0 | `state=complete` |
| `verify --target --source --sample 10` | 0 | `ok=true, countsMatch=true, hashesMatch=true` |
| `export --target --out`（dry-run） | 0 | `status=planned`，输出目录未创建 |
| `export --confirm` | 0 | `status=exported`，`exported/ledger/ledger.json` 存在 |
| `rollback`（dry-run） | 0 | `status=rollback_planned`，target 仍存在 |
| `rollback --confirm` | 0 | `status=rolled_back`，target 被移除 |
| 回滚后再 `migrate --confirm` | 0 | `status=migrated`，新目标重建成功 |
| 导出目录再迁移 | 0 | `status=migrated`（往返） |
| 半迁移：删除 manifest 后 `status` / `verify` | 0 / 1 | `state=partial`；verify 退出 1、stdout 空、stderr `MIGRATION_PARTIAL_STATE` |
| 损坏 manifest：`status` / `verify` | 0 / 1 | `state=invalid`；verify 退出 1、stdout 空、stderr `MIGRATION_TARGET_INVALID` |
| 不支持版本（domainVersion 8） | 1 | stdout 空、stderr `MIGRATION_VERSION_UNSUPPORTED`、target 未创建 |
| `verify --target`（无 source） | 0 | `ok=true, sourceChecked=false` |
| `status` 不存在目标 | 0 | `state=absent` |
| `dao-migrate` 原二进制对同夹具 | 0 | `status=migrated`（委托行为一致） |

**无 fork/exec 子进程证据**：
- 静态：`crates/bins/dao-standalone/src/migration.rs` 无 `std::process`/`Command`/`spawn`/`fork`/`exec`；`Cargo.toml` 仅新增工作区内部依赖与既有 `serde_json`。
- 动态：用 `probes/exec_hook.c` 编译 `LD_PRELOAD` 拦截库，拦截 `fork/vfork/execve/execv/execvp/posix_spawn/posix_spawnp`。正对照 `/bin/sh -c /bin/true` 记录到 `vfork,execve`；对 `dao-standalone migrate/verify/status/export/rollback` 五次运行均记录 **空集合**（`intercepted_process_creation=[]`），全部 rc=0。静态扫描未发现 T-I18 生产代码有子进程创建（`std::process::ExitCode/exit` 仅退出用）。

### 3.4 失败矩阵 — PASS（带低风险备注）

证据：`06-failure-matrix.log`、`06-p2-combinations.log`。所有场景均在成对标记 `SECRET`/`BODY`/私有根路径下执行并断言输出无正文、无凭据值、无绝对私有路径、stdout 为空、失败后无存储回退文件。

| 场景 | 触发/命令 | 退出码 | 结果（码 / kind / 备注） |
|---|---|---:|---|
| 配置缺失 | validate/self-check/mcp/serve 指向不存在 config | 1 | `CONFIG_PARSE_ERROR / config`；mcp 固定 `dsh: MCP startup failed:` 前缀；无路径/秘密；无配置/存储文件创建（serve 仅先建 lock 文件，F-05） |
| 配置非法 | 未知字段 | 1 | `CONFIG_FIELD_UNKNOWN / config`，定位 `plugins.dao-memory.bogusField`，不回显值 |
| 配置非法 | 注释/尾逗号 JSON | 1 | `CONFIG_PARSE_ERROR / config` |
| 配置非法 | `configVersion=2` | 1 | `CONFIG_VERSION_UNSUPPORTED / config` |
| 配置非法 | 内联 `apiKey` 字面量 | 1 | `CONFIG_SECRET_REFERENCE_INVALID / config`，秘密值未出现 |
| 配置非法 | 非法 provider 枚举 | 1 | `CONFIG_FIELD_ENUM / config`，不回显值 |
| 账本损坏 | 非 SQLite 字节+标记 | 1 | self-check/mcp/serve 均 `MEMORY_STORE_QUARANTINED / ledger_corrupt`；账本字节/大小/mtime 不变，无新文件 |
| 冷库损坏 | 合法账本+损坏冷库 | 1 | self-check/mcp/serve 均 `MEMORY_COLD_INDEX_STALE / cold_corrupt`；冷/账本不变，无新文件 |
| 权限不足 | 只读目录新建账本 | 1 | mcp/serve `MEMORY_INPUT_INVALID / permission_denied`；只读已存在账本同样；self-check 返回 initialize（F-03） |
| 权限不足 | 只读目录新建冷库 | 1 | `MEMORY_COLD_INDEX_STALE`，但 kind 为 `cold_corrupt`（F-04，文档预期 `permission_denied`） |
| 热/冷路径冲突 | CLI 指定 ledger==cold；配置 cold==ledger | 1 | self-check/mcp/serve 均 `MEMORY_INPUT_INVALID / path_conflict`，无文件创建 |
| embedding 开启但 feature 未编译 | 默认构建+有效凭据环境变量 | 1 | mcp/serve `EMBEDDING_REQUEST_FAILED / dependency_unavailable`；无凭据/路径泄露；self-check 成功（F-03） |
| embedding 开启（all-features）凭据缺失 | 不设环境变量 | 1 | `EMBEDDING_CREDENTIAL_MISSING / config`，不回显凭据值；提供凭据后启动成功（未发外部请求） |
| `wakeSemantic=true` 但 embedding 不可用 | embedding.enabled=false | 1 | mcp/serve `EMBEDDING_DISABLED / dependency_unavailable` |
| `wakeSemantic=true` + embedding 开启但 feature-off | 默认构建+有效凭据 | 1 | mcp/serve `EMBEDDING_REQUEST_FAILED / dependency_unavailable` |
| p2Enabled=false（默认） | expansion true/false | 0 | RPC status `p2Enabled=false`，注册 12 / 暴露 7；不创建 P2 运行时 |
| p2Enabled=true 合法 | expansion true/false、有无 p2StatePath | 0 | RPC 暴露 12（expansion=true）/7（false）；MCP 启动成功；无状态文件也可启动 |
| p2Enabled=true 且状态损坏 | p2.json 非法 JSON | 1 | self-check/mcp `MEMORY_STORE_QUARANTINED / store_corrupt`；无泄露 |
| p2Enabled=true 且 toolsEnabled=false（Standalone） | `serve` | 1 | `MEMORY_INPUT_INVALID / dependency_unavailable: p2Enabled requires toolsEnabled` |
| p2Enabled=true 且 toolsEnabled=false（MCP） | `mcp` | 0 | **F-02**：MCP 形态强制 toolsEnabled=true 而启动成功，与文档 §5 表述不一致 |
| p2Enabled=false 且 p2State 损坏 | self-check vs mcp | 1 / 0 | **F-01**：self-check 拒绝损坏 P2 状态，而 mcp 成功且 P2 文件未触碰 |
| p2Enabled=true 且 scope 缺失 | config 加载/serve | 1 | `CONFIG_FIELD_REQUIRED / config`（`plugins.dao-memory.scope`） |

### 3.5 单实例/锁 — PASS

证据：`07-single-instance.log`。

- **并发启动同一账本**：同时拉起 5 个 `serve`（不同 socket/lock、同 ledger）→ 1 存活、4 立即退出 rc=1，全部 stderr 为 `LEDGER_WRITER_LOCKED / writer_locked`、stdout 空；胜者 RPC 初始化并命中冷索引，`shutdown` 后 rc=0、stdout/stderr 空。
- **同单实例锁**：第二实例同 `--lock-file` → rc=1、stdout 空、stderr `MEMORY_CONFLICT / already_running`；第一实例保持运行并可正常 RPC。
- **同账本不同锁文件**：第二实例 rc=1、`LEDGER_WRITER_LOCKED / writer_locked`。
- **sidecar 与 standalone 同时占用同账本（两顺序）**：
  - standalone 先启动 → sidecar 启动 rc=1，stderr `configured ledger could not be opened: LEDGER_WRITER_LOCKED`；
  - sidecar 先启动 → standalone rc=1，stderr JSON `LEDGER_WRITER_LOCKED / writer_locked`，sidecar 继续存活；RPC shutdown 后 rc=0、socket 清理。
- **kill -9 后重启**：
  - `serve` 被 SIGKILL 后残留 socket/lock 文件；同路径重启成功（清理陈旧 socket、重新获锁），RPC search 仍命中冷记忆；正常 shutdown rc=0、socket 清理；`ledger.sqlite`/`cold.sqlite` `integrity_check=ok`。
  - `dao-standalone mcp` 被 SIGKILL 后重启成功，冷索引命中 `mem-window-material`，stdin EOF 退出 rc=0、stderr 空。

### 3.6 stdout 纯净 — PASS

证据：`08-stdout-purity.log`。

- `dao-standalone mcp` 与 `dao-mcp` 混合合法/畸形帧输入：两者 rc=0，stdout 仅 4 行合法 JSON（initialize result、parse error 帧、method-not-found 帧、tool result 帧），每行都可解析且仅含 JSON-RPC 顶层键；畸形帧诊断仅写 stderr（`mcp: malformed JSON-RPC frame\n`）。
- 干净成功会话：stdout 1 行协议帧，stderr 0 字节。
- `serve` 正常关闭时 stdout/stderr 均空（§3.5）；启动失败时 stdout 空、stderr 为 JSON 错误；协议帧只走 socket。
- `dao-standalone --help` / 用法错误按 CLI 契约写 stdout（0）/ stderr（2），不属于协议帧通道。

### 3.7 测试自数、断言抽读、门禁与依赖/错误码 — PASS

证据：`03-cargo-test-default.log`、`03-cargo-test-allfeatures.log`、`03-test-counts.log`、`03-test-base17-default.log`、`03-test-stage13-default.log`、`03-*.log`、`10-codes-deps.log`。

**测试计数（独立运行，`--locked`）：**

- 默认：**519 passed; 0 failed; 1 ignored（74 suites）**，exit 0
- all-features：**528 passed; 0 failed; 1 ignored（74 suites）**，exit 0
- 基线 T-I17：**493 passed / 1 ignored（66 suites）**；前置 T-I13 后：**507 passed / 1 ignored（69 suites）**；T-I13 净增 14，T-I18 净增 11（默认）/12（all-features），与声明一致。

**分组计数（默认 / all-features）：**

| crate | 默认 | all-features |
|---|---:|---:|
| dao-config | 60 | 60 |
| dao-core | 115（+1 ignored） | 115（+1 ignored） |
| dao-ipc-protocol | 26 | 26 |
| dao-memory | 247 | 256 |
| dao-migrate | 3 | 3 |
| dao-plugin-sidecar | 36 | 36 |
| dao-standalone | 5 | 5 |
| dao-substrate | 26 | 26 |
| **合计** | **519** | **528** |

**新增测试真实存在**：补丁新增 `#[test]` 共 12 个属性（`assembly.rs` 7 含 1 个 `#[cfg(feature="embedding")]`，`mcp_e2e.rs` 1，`cli.rs` 4；默认 11 / all 12）；实跑日志分别显示 `assembly` 6/7、`mcp_e2e` 1/1、`dao-standalone cli` 4/4；T-I13 新增 14（`migration_tool` 11、`dao-migrate cli` 2、`dao-migrate` 单测 1）实跑通过。

**既有测试未删改**：对比 T-I17 基线与最终树，既有测试文件仅 `crates/core/dao-memory/tests/mcp_protocol.rs` 变更；差异仅为二进制用例改为显式传递 `--config/--ledger/--cold/--vector-index/--alias-vector-index`（新增 `write_binary_config`/`binary_args` 辅助函数），原 12 个函数全部保留、无删除 `#[test]`、核心断言保留；其余既有测试文件零修改。`mcp_protocol` 10、`mcp_tools` 13 等既有测试全部通过。

**抽 5 处断言复核（源码断言 → 独立黑盒/探针结果一致）：**

1. `crates/core/dao-memory/tests/assembly.rs:229`：`result.contains("cold memory mem-desk-other@rev-mem-desk-other")` — 独立 `04-e2e.log` 同字符串命中。
2. `crates/core/dao-memory/tests/assembly.rs:301`（及 581、603）：损坏账本 `MEMORY_STORE_QUARANTINED`、损坏冷库 `MEMORY_COLD_INDEX_STALE`、第二写者 `LEDGER_WRITER_LOCKED` — 独立 `06-failure-matrix.log` 与 `07-single-instance.log` 逐项复现。
3. `crates/core/dao-memory/tests/assembly.rs:315` / `:340`：`EMBEDDING_DISABLED` / `EMBEDDING_REQUEST_FAILED` — 独立 `06-failure-matrix.log` 默认/feature-off 两种构建均复现。
4. `crates/bins/dao-standalone/tests/cli.rs:647` / `:663`：dry-run `writesPerformed=false` 且 target/backup 不存在；confirm 后 `status=migrated` — 独立 `05-migration.log` 复现。
5. `crates/bins/dao-standalone/tests/cli.rs:863` / `:880`：单实例 `MEMORY_CONFLICT`、同账本 `LEDGER_WRITER_LOCKED` — 独立 `07-single-instance.log` 复现。
6. （补充）`crates/core/dao-memory/tests/mcp_e2e.rs:193` 冷命中与 `dao_memory_remember` 候选语义 — 独立 `09-mcp-behavior.log` 与 `04-e2e.log` 复现。

**门禁（全部 exit 0）：**

- `scripts/check-deps.py`：默认 direct 3/16、tier2 60/60、tier3 16 MATCH，`RESULT=PASS`；`--all-features`：direct 5/29、tier2 60/60、tier3 29 MATCH，`RESULT=PASS`。
- `scripts/check-unsafe.sh`：`crates_checked=8`，`forbid_unsafe_code=OK (8/8)`，`unsafe_token_occurrences=0`。
- `scripts/check-spdx-headers.py`：`scanned_files=186`，`OK (186/186)`。
- `scripts/check-license-policy.py`：`packages_checked=68`，`all_package_licenses_allowed=OK`，`gathered_crates=43`；`test-license-policy.sh` 正向/负向（copyleft 拒绝、MIT 正对照、可选 feature 负向）全部通过；许可证清单/拒绝族仍待用户最终确认（T-L03 既有待决项）。
- `cargo deny --all-features --log-level info check advisories bans licenses sources`：0 errors / 0 warnings（advisories/bans/sources 0；licenses 45 notes），exit 0。
- `cargo audit --no-fetch`：加载 1663 条 advisory，扫描 68 crate dependencies，exit 0。

**零新外部 crate / `Cargo.lock`**：`base17` 67 包 → final 68 包，唯一新增包为内部 `dao-migrate`；`added_external=[]`，无删除包；`Cargo.lock` 仅新增 `dao-migrate` 内部包条目与 `dao-standalone` 的 `dao-memory`/`dao-plugin-sidecar`/`serde_json` 内部依赖边（`serde_json` 为既有外部包，已存在锁中）。`Cargo.toml` 仅增加 `members` 中的 `crates/bins/dao-migrate`。

**零新稳定错误码**：补丁新增字面错误码均属契约基线既有 `CONFIG_*`/`MEMORY_*`/`LEDGER_*`/`EMBEDDING_*`/`MIGRATION_*` 清单；`USAGE` 为 T-I13 既有 CLI 用法伪码（同 `dao-migrate`）；`new_stable_error_codes_count=0`，未新增 §6.6 稳定码/错误码枚举项。

### 3.8 行为变更与 T-I25 六工具 — PASS

证据：`09-mcp-behavior.log`。

- `dao-mcp` 无配置（空 `HOME` / 空 `DSH_HOME`，不设环境路径）：rc=1、stdout 空、stderr `dsh: MCP startup failed: CONFIG_PARSE_ERROR (config): CONFIG_PARSE_ERROR at $: configuration file could not be read`；`HOME` 与 `DSH_HOME` 下零文件创建，确认不再回退内存账本。
- 环境变量配置（`DSH_DAO_MCP_CONFIG/LEDGER/COLD/VECTOR_INDEX/ALIAS_VECTOR_INDEX`）可用：rc=0、2 行协议帧、6 工具、stderr 空。
- 独立全会话验证 6 工具：`search` 冷命中；`get` 返回指定记忆；`object` 返回 `lamp.color`；`facets` 返回 `color`；`remember` 仅候选且 id 落盘；候选不可被搜索为活跃记忆；`scope` 注入被 `unknown argument(s): scope` 拒绝；跨会话 `forget` 返回 `MEMORY_NOT_FOUND`；同会话 `remember`+`forget` 返回 `candidate withdrawn: … (no active memory was deleted)`；活跃 roots 保持 3。T-I25 既有测试（`mcp_protocol` 10、`mcp_tools` 13 等）与 `mcp_e2e` 全部通过。

---

## 4. 发现分级（只报告不修）

| 编号 | 级别 | 发现 | 证据/依据 | 影响与建议（交经理决策） |
|---|---|---|---|---|
| F-01 | 低 | `self-check` 在 `p2Enabled=false`（默认）且 `p2StatePath` 指向损坏 JSON 时仍返回 rc=1 `MEMORY_STORE_QUARANTINED (store_corrupt)`，而 `mcp` 同配置成功且不改动 P2 文件 | `06-failure-matrix.log`；`assembly.rs::preflight_paths` 无条件调用 `preflight_p2_state`，未按 `p2_enabled` 门控 | 禁用子系统却阻断开机自检，自检与装配行为不一致；建议 preflight 仅在 `p2Enabled=true` 时校验 P2 状态（或文档明确自检始终校验全部配置路径） |
| F-02 | 低 | `p2Enabled=true` + `toolsEnabled=false`：Standalone `serve` 正确失败 `MEMORY_INPUT_INVALID (dependency_unavailable)`，但 MCP 形态（`dao-standalone mcp`/`dao-mcp`）启动成功（rc=0） | `06-failure-matrix.log`；`build_memory_config` 对 `AssemblyProfile::Mcp` 强制 `config.tools_enabled=true`；文档 §5 未标注 MCP 例外 | MCP 契约本身固定暴露工具，但文档与配置摘要（`config validate` 显示 toolsEnabled=false）存在不一致；建议文档补 MCP 例外说明或在装配层显式拒绝冲突配置 |
| F-03 | 低 | `self-check` 不做装配/写入权限检查：只读目录内不存在的账本路径仍报 `initialize/ok`；`embedding.enabled=true` 但 feature 未编译时 self-check 仍 ok | `06-failure-matrix.log` 对应 observation 行 | `self-check` 按 §3.1 定义为“不写盘预检”，可能属设计边界，但不能作为完整可启动性预检；若作为启动前自检，建议补父目录可写性与依赖可用性检查或明确其边界 |
| F-04 | 低 | 冷库路径位于只读目录时返回 `MEMORY_COLD_INDEX_STALE`，但其 `kind` 为 `cold_corrupt` 而非文档 §4 表格所写 `permission_denied` | `06-failure-matrix.log`；SQLite 打开失败 detail 未命中 `detail_permission` 的文本匹配，归入 IndexStale/cold_corrupt | 仍为显式失败、无泄露、无回退；仅诊断分类与文档不符，建议映射时识别权限/不可打开原因 |
| F-05 | 低 | `serve` 在读取/校验配置**之前**获取单实例锁：配置缺失/非法时也会在 `--lock-file` 父目录创建 0600 lock 文件与目录 | `06-failure-matrix.log` missing-config 行；`rpc.rs::serve_local_rpc` 顺序 | 失败路径有微小文件残留（无存储回退）；建议将配置加载前移或失败时清理空运行时目录 |
| F-06 | 低 | 文档事实漂移：`standalone.md` §7 称 `dao-standalone` 增加 `dao-migrate` 工作区内边且 `dao-migrate` 增加 `lib` 目标，实际 `dao-migrate` 仅 bin、无 `lib.rs`，`Cargo.toml/Cargo.lock` 中无 `dao-migrate` 边（直接依赖 `dao-core`）；全补丁 `dao-migrate` 字面量 4 处均在文档正文 | `01-integrity.log`、`crates/bins/dao-migrate/`、`crates/bins/dao-standalone/Cargo.toml` | 不影响运行与补丁应用；建议修正文档并移除“含 T-I13 路径字面量”的歧义（文件路径 hunk 为 0） |

**非缺陷观察（备查）：**

- T-I13 迁移错误透传 `detail` 可能包含绝对路径（如损坏 manifest 时 `MIGRATION_TARGET_INVALID` 的 `detail` 含 manifest 路径），成功报告也含 `manifest`/`backup` 绝对路径；这是 T-I13 既有 JSON 契约，T-I18 仅委托，不属于装配层安全文案。若“错误不得含绝对路径”要覆盖迁移子命令，需另立 T-I13 相关任务。
- `dao-standalone mcp` / `dao-mcp` 遇畸形帧时向 stderr 写一行诊断（`mcp: malformed JSON-RPC frame`），stdout 仍只含协议帧，符合“诊断走 stderr”。
- `dao-plugin-sidecar` 在未传 `--ledger` 时仍保留 T-I17 既有内存账本模式；T-I18 独立形态与 `dao-mcp` 已移除该回退。本次“sidecar 与 standalone 同时占用”按显式 `--ledger` 实测同一账本互斥。
- 独立 E2E 中活跃记忆由真实 `dao-core` 探针写入（原因见 §1），非模拟；MCP 自身只提供候选写入接口。

---

## 5. 风险与未覆盖项

1. **Windows 实机未测**：Unix socket/lock/权限/symlink/ACL 语义与 TCP 回环令牌在 Windows 实机上的行为未验证；本次权限/锁证据均为 Linux。
2. **真实 DSH 宿主未接**：Cordis 生命周期、bundle 挂载、Remote 桥、Host 配置切换/重启未测（属 T-I19/T-I20/T-I21）。
3. **真实外部 embedding 端点未测**：独立验证只覆盖默认 feature-off 显式失败、all-features 缺凭据显式失败及本地成功启动（不发请求）；未向真实 OpenAI/Azure/Ollama/Cohere 端点发起请求，也未独立复跑本地回环 HTTP embedding 传输（实现方自测含本地回环真实 HTTP，非本次独立证据）。
4. **真实旧数据夹具缺失**：迁移验证仅用合成最小 domainVersion 12 + vector-index v2 夹具；真实旧数据与旧布局仍为 T-I13 既有 L2-受限项。
5. **子进程观测边界**：动态无子进程证据基于 glibc 动态符号 `LD_PRELOAD` 拦截 + 静态扫描；若存在静态链接/直接 syscall 的进程创建则可绕过拦截（本仓库 Rust 标准库路径经拦截正对照验证可捕获）。
6. **许可证清单与拒绝族**：T-L03 既有待用户最终确认项，本次门禁按当前白名单通过。
7. **测试覆盖边界**：`self-check` 与 `mcp/serve` 在 P2 禁用损坏状态、MCP 形态 `toolsEnabled=false`、冷库权限分类上的差异见 §4；不影响核心显式失败/无回退结论，但建议经理决定是否修订。

---

## 6. 下一步

1. 交 `dsh-eng-manager` 汇总；是否接受 PASS（带低风险发现）及是否要求 T-I18 修正 F-01～F-06 由经理/用户决策（本次仅报告未修）。
2. 进入 T-G18 治理复核时重点核对：`standalone.md` 的 `dao-migrate` 依赖/`lib` 目标表述（F-06）、`self-check` 与 P2 禁用语义（F-01/F-03）、`permission_denied` 分类（F-04）。
3. 后续在 Windows 实机、真实 DSH 宿主与真实旧数据夹具可用后补测 §5 未覆盖项；真实外部 embedding 端点需在用户提供安全端点/凭据后单独验收。

[Context: 约 72%；全部独立核验与证据已收集，报告已写入；后续只需读取报告与 `T-V18-evidence/` 摘要，无需重放长日志。]
