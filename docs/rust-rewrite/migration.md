# DSH-DAO Rust 一次性迁移工具与回滚/反向导出（T-I13）

> 计数口径：本文中的测试、包、头文件或依赖计数为对应阶段快照，非当前 main 计数；当前代码事实、版本、已验证环境与复现命令见仓库根 [PROGRESS.md](../PROGRESS.md)。

| 项 | 内容 |
|---|---|
| 任务卡 | T-I13 一次性迁移工具与回滚/反向导出（`docs/dao-rust-task-graph-routing-2026-12-19.md` §5.3；rev2 依赖更新为 T-I11、T-I22、T-I12） 【外部历史】 |
| 责任角色 | 后端（dsh-backend） |
| 基线链 | T-I10 骨架 → T-I11 账本 → T-I22 生命周期 → T-I12 冷索引（`f67907e8…`）→ T-I16 配置体系（修订件）→ T-L03 v4 CI/许可门禁（`8ea044d5…`）→ T-I14 记忆核心（`650d533f…`）→ T-I15 基底/P2/遗忘（`aa9692e6…`）→ T-I23 向量/embedding（`74e18c59…`）→ T-I24 工具注册（`11ecf0a9…`）→ T-I25 MCP 工具（`a7af5c40…`）→ T-I17 sidecar IPC（`fc7b31e5…`）；**本行为 T-I13 补丁应用基线（止于 T-I17，T-I13/T-I18 为其后链），当前 8 成员发布链见 `license-provenance.md` 基线起点** |
| 工具链 | Rust 1.100.1 / edition 2024，固定 `rust-toolchain.toml` |
| 数据级别 | **L2-受限**：仅 T-B02 合成夹具；真实旧数据夹具与旧存储布局说明缺失，完成门保持关闭（见 §9） |
| 结论 | 已实现一次性迁移 CLI/库：默认 dry-run、显式确认落盘、备份、独占目标写入（staging + 原子 rename）、erasure 优先、计数/哈希/抽样校验、幂等重跑、半迁移识别、回滚与反向导出；合成夹具往返测试通过。真实旧数据与 Windows 未验收。 |

## 1. 七项任务工件

| 工件 | 内容 |
|---|---|
| 目标 | 将旧格式存储（domain v9–v12 逻辑表账本、独立 erasure/outbox 表转储、冷索引三表 SQLite、工作记忆/摘要、向量/别名向量、usage-counter、P2 快照、agent-state、forgetting proposals）一次性迁移到新 SQLite 格式（账本 `formatVersion = 1` / `domainVersion = 12` + 冷索引三表），提供 dry-run、备份、独占锁、计数/哈希校验、erasure 优先、幂等、失败不推进、回滚与反向导出。 |
| 输入 | T-B02 合成夹具（`deliveries/T-B02/rust-rewrite-synthetic/synthetic`，只读参照）；历史非官方 TS 包快照 contracts/旧存储源码（只读）；T-I11/T-I22/T-I12/T-I16 及后续链上交付件；T-C01 契约基线。**真实旧数据夹具与旧存储布局说明缺失（外部硬阻塞）。** 【外部历史】 |
| 依赖 | T-I11、T-I22、T-I12（rev2 任务图）；工作区构建链含 T-I16、T-L03 v4、T-I14/T-I15/T-I23/T-I24/T-I25/T-I17。 |
| 允许操作 | 在本地工作区新增 `dao-core::migration` 库、`dao-migrate` CLI、测试与 `docs/rust-rewrite/migration.md`；按补丁交付；不修改旧数据原文件（只读）；不引入通用迁移框架；不改主仓库根、不建分支/PR、不合并。 |
| 验收条件 | ① 支持旧格式 v12 与 v9–v11 读取转化，erasure 规则先迁移且隐藏记录不可读，冲突/别名/outbox/容量语义保持；② dry-run 默认、失败不推进水位、备份/计数/哈希/幂等/反向导出/回滚测试通过，迁移错误码独立于 `MEMORY_*`；③ 合成夹具仅产出 **L2-受限** 证据并升级用户（真实夹具缺失）；④ 独立验证 T-V13 通过（由测试角色另行执行）。 |
| 唯一主交付物 | `deliveries/T-I13/T-I13-migration.patch`（含库/CLI/测试/文档与手工步骤）；交付目录另附本文件副本 `deliveries/T-I13/migration.md`（七项工件、映射表、限制、验证证据）。 【外部历史】 |
| 责任角色 | 后端（dsh-backend）；独立验证归 T-V13。 |

## 2. 范围与非目标

范围内：

- `crates/core/dao-core/src/migration/`：迁移计划/加载器、新账本/冷库只读快照与 staging 写入、备份/校验/回滚/反向导出引擎。
- `crates/bins/dao-migrate/`：`dao-migrate` 命令（`migrate` / `verify` / `rollback` / `export` / `status`）。
- 测试：`crates/core/dao-core/tests/migration_tool.rs`（9 项）与 `crates/bins/dao-migrate/tests/cli.rs`（2 项）+ CLI 单元 1 项。
- 本文件 `docs/rust-rewrite/migration.md`（交付副本同名）。

非目标：

- 不做旧格式原地读取；不改变 T-I11/T-I22/T-I12 已冻结的账本/冷索引六表/三表结构、DDL 与语义。
- 不把工作记忆/摘要/向量/别名向量/usage-counter/P2/agent-state/forgetting proposals 强行塞入新 SQLite 表（当前新 schema 无对应目标表）；按 §5 原样保留并逐条登记。
- 不做 T-I14/T-I15/T-I23 等业务消费、不做 UI/Remote/MCP、不做 T-I18 独立形态命令装配（其可调用本库能力）。
- 不承诺 Windows 实测（见 §9）。

## 3. 旧数据布局与版本门槛

### 3.1 旧数据目录布局

迁移输入是一个旧存储根目录（只读）。规范布局：

```text
<old-root>/
├── ledger/ledger.json                    # 必须：logical-tables-v1，domainVersion 9..=12
├── erasure/erasure.json                  # 可选：ledger-table-dump-v1（table=erasure_rules）
├── outbox/outbox.json                    # 可选：ledger-table-dump-v1（table=ingest）
├── cold/cold.sqlite                      # 可选：旧冷索引三表 SQLite（documents/reviews/state）
├── working-memory/documents/*.json       # 可选：工作记忆文档 v1
├── working-memory/summaries/*.json       # 可选：Summary v1
├── vector-index.json                     # 可选：向量索引 v1/v2
├── alias-vector.json                     # 可选：别名向量 v1
├── usage-counter.json                    # 可选：使用计数 v1
├── p2.json                               # 可选：P2 快照 v1
├── agent-state.json                      # 可选：dao-agent-state-v1
└── forgetting-proposals.json             # 可选：遗忘提议 v1
```

同时支持 `--input <category>=<path>` 覆盖非规范/歧义路径；也兼容旧目录名（`ledger.json`、`cold/*.sqlite` 等在唯一时自动识别）。`ledger` 必需，其余类别可选，但至少要有可识别的迁移输入。

### 3.2 版本门槛

| 输入 | 支持版本 | 不支持时行为 |
|---|---|---|
| 账本逻辑表 | `domainVersion` 9、10、11、12；`format` 缺失或 `logical-tables-v1`；`domain` 缺失或 `dao_memory_store` | `MIGRATION_VERSION_UNSUPPORTED`（格式/版本）或 `MIGRATION_SOURCE_INVALID`（域不匹配） |
| erasure/outbox 表转储 | `domainVersion` 9..=12；`format` 缺失或 `ledger-table-dump-v1`；`table` 需匹配 | `MIGRATION_VERSION_UNSUPPORTED` / `MIGRATION_SOURCE_INVALID` |
| 冷索引 SQLite | 必须含 `documents`、`reviews`、`state` 三表，列 `key/value` | 缺表/布局不符 → `MIGRATION_VERSION_UNSUPPORTED`；行 JSON/契约错误 → `MIGRATION_SOURCE_CORRUPT` / `MIGRATION_SOURCE_INVALID` |
| 工作记忆/摘要 | `version = 1` | 其它版本 → `MIGRATION_VERSION_UNSUPPORTED` |
| vector-index | `version = 1`（旧格式）或 `2` | 其它版本 → `MIGRATION_VERSION_UNSUPPORTED` |
| alias-vector / usage-counter / p2 / forgetting-proposals | `version = 1` | 其它版本 → `MIGRATION_VERSION_UNSUPPORTED` |
| agent-state | `version = "dao-agent-state-v1"` | 其它版本 → `MIGRATION_VERSION_UNSUPPORTED` |

版本语义差异执行：v9/v10 根出现 `review` 拒绝（v11 才引入）；v9 别名表非空拒绝（v10 才引入）；v9–v11 facet schema 缺少 `visibilityLayer`/`defaultVisible` 时补默认 `"default"`/`true` 并在 manifest 记录 `facetVisibilityDefaultsApplied=N`；v12 要求显式字段。可选字段（`objectType`、`space` 等）缺省即缺省，序列化保持等价。

## 4. 新格式落点与目标布局

```text
<target>/
├── ledger.sqlite                 # 新账本：formatVersion=1, domainVersion=12，六表（T-I11/T-I22）
├── cold.sqlite                   # 新冷索引三表（仅旧输入有 cold 时生成；T-I12 契约）
├── legacy-preserved/...          # 无新表对应的旧数据文件（字节级原样保留）
├── migration-manifest.json       # 清单：计数/哈希/映射/保留/来源着色/水位
└── .dao-ledger.writer.lock       # T-I11 账本目录单写者锁文件（应用打开时复用）
```

`migration-manifest.json`（`manifestVersion = 1`、`status = "complete"`）关键字段：

- `migrationWatermark` / `source.fingerprint`：消费文件按相对路径 + SHA-256 排序聚合的源指纹；仅成功提交时写入。
- `counts`：账本六表计数、冷三表计数、各辅助类别文件/记录/字节/版本。
- `tableHashes` / `coldHashes`：按身份键升序的 canonical JSON 记录数组 SHA-256。
- `preserved`：每个原样保留文件的 `category/sourcePath/preservedPath/bytes/sha256/legacyVersion/recordCount`。
- `ledgerKeys` / `separateEnvelopes`：独立 erasure/outbox 转储的原信封元数据与键归属，用于反向导出恢复原始拆分。
- `mappings`：逐类别映射规则、字段丢失（均 `none`）、默认值应用与去重计数。
- `unrecognizedEntries` / `warnings`：未消费源目录条目（含字节/哈希）与告警，绝不静默忽略。

## 5. 映射表（规则、字段丢失与不可映射项）

| # | 旧输入 | 目标 | 转换规则 | 字段丢失 | 不可映射/保留说明 |
|---:|---|---|---|---|---|
| 1 | `ledger.tables.roots`（v9–v12） | `ledger.sqlite: roots` | 字段直映；校验派生键；v11 起允许 `review`，v10 及以下拒绝 | 无 | 未知字段直接拒绝（`MIGRATION_SOURCE_INVALID`），不静默丢弃 |
| 2 | `ledger.tables.revisions`（v9–v12） | `ledger.sqlite: revisions` | 字段直映；`supersedesRevisionId`/head 引用完整性检查；治理检查沿用 T-I11 | 无 | v9–v11 缺失的可选 `objectType`/`space` 保持缺省；未知字段拒绝 |
| 3 | `ledger.tables.ingest`（v9–v12） | `ledger.sqlite: ingest` | 字段直映；outbox 状态原样保留（不做状态迁移）；治理检查 | 无 | v12 candidate `objectType` 保留；未知字段拒绝 |
| 4 | `ledger.tables.erasure_rules` + `erasure/*.json` | `ledger.sqlite: erasure_rules` | 按 `(targetType, targetId)` 合并；相同记录去重（计数入 manifest）；不同记录 `MIGRATION_CONFLICT`；**先于其它表写入** | 无 | 独立文件原信封与键归属记入 manifest 以便反向导出还原拆分；迁移只迁移规则与记录，**不自动执行 purge**（见 §9 F-03：隐藏记录正文在新库/备份/导出 JSON 中仍为明文，直到按 T-I22 契约执行 `purge_erasure`） |
| 5 | `ledger.tables.facet_schemas`（v9–v12） | `ledger.sqlite: facet_schemas` | 字段直映；v9–v11 缺可见性字段时补 `visibilityLayer="default"`、`defaultVisible=true` 并计数 | 无 | 默认值显式记录在 `mappings[].notes` |
| 6 | `ledger.tables.aliases`（v9–v12） | `ledger.sqlite: aliases` | v9 允许缺失/空表；v10+ 直映；治理（归一化/语言/来源/变更原因）沿用 T-I11 | 无 | 未知字段拒绝；同身份重复 `MIGRATION_CONFLICT` |
| 7 | `outbox/*.json` | `ledger.sqlite: ingest` | 按 `operationId` 合并；相同去重、不同冲突 | 无 | 独立文件原信封与键归属记入 manifest |
| 8 | `cold/cold.sqlite` 三表 | `cold.sqlite` 三表 | 逐行按冷契约校验后复制；状态水位/评审队列原样；canonical JSON 重序列化 | 无语义丢失 | 未知字段拒绝；SQLite 物理字节/页布局不保证逐字节相同（语义行与哈希校验一致） |
| 9 | `working-memory/documents/*.json`（v1） | `legacy-preserved/working-memory/documents/...` | 校验 version 与必要字段后原样保留 | 无（不转换） | 新 schema 无工作记忆表；不静默丢弃，逐文件登记字节/SHA-256/版本/记录数 |
| 10 | `working-memory/summaries/*.json`（v1） | `legacy-preserved/working-memory/summaries/...` | 校验 version 与必要字段后原样保留 | 无（不转换） | 同上 |
| 11 | `vector-index.json`（v1/v2） | `legacy-preserved/vector-index.json` | 校验 version/`entries` 后原样保留 | 无（不转换） | v1 旧条目原样保留，不在此任务升级 |
| 12 | `alias-vector.json`（v1） | `legacy-preserved/alias-vector.json` | 校验 version/`entries` 后原样保留 | 无（不转换） | 同上 |
| 13 | `usage-counter.json`（v1） | `legacy-preserved/usage-counter.json` | 校验 version/`scopes` 后原样保留 | 无（不转换） | 同上 |
| 14 | `p2.json`（v1） | `legacy-preserved/p2.json` | 校验 version/对象后原样保留 | 无（不转换） | 同上 |
| 15 | `agent-state.json`（`dao-agent-state-v1`） | `legacy-preserved/agent-state.json` | 校验 version/对象后原样保留 | 无（不转换） | 同上 |
| 16 | `forgetting-proposals.json`（v1） | `legacy-preserved/forgetting-proposals.json` | 校验 version/`proposals` 后原样保留 | 无（不转换） | 同上 |
| 17 | 源目录内未识别顶层条目 | 不迁移 | 不消费；记录到 `manifest.unrecognizedEntries`（文件附 bytes/sha256）并给出告警 | 不适用 | 明确暴露而非静默忽略；备份只覆盖已消费文件，原目录保持不变 |

所有已映射记录在解析前做“已知字段”检查：出现无目标字段即 `MIGRATION_SOURCE_INVALID`，避免类型模型忽略未知字段造成静默丢失。

## 6. CLI 与库接口

命令（`cargo build -p dao-migrate` 后运行 `target/debug/dao-migrate`）：

```text
dao-migrate migrate  --source <dir> --target <dir> [--backup <dir>] [--input <category>=<path>]... [--confirm]
dao-migrate verify   --target <dir> [--source <dir>] [--input <category>=<path>]... [--sample <n>]
dao-migrate rollback --target <dir> --backup <dir> [--confirm]
dao-migrate export   --target <dir> --out <dir> [--confirm]
dao-migrate status   --target <dir>
```

- `migrate` / `rollback` / `export` 默认 dry-run；只有显式 `--confirm` 才写盘。
- 成功输出 JSON 到 stdout（退出码 0）；`verify` 报告 `ok=false` 时退出码 1；所有编码错误以 JSON 写 stderr（`{"error":{"code":"MIGRATION_*","detail":"..."}}`）并退出 1。
- `--backup` 缺省为 `<target>.backup`；必须是不存在的新目录。
- `--input` 可用于 T-B02 原始目录等非规范布局（`fixture_root` 下直接指定 `ledger=...` 等）。

库接口（`dao_core::migration`）：`migrate(&MigrateOptions)`、`verify(Option<&Path>, target, sample)`、`verify_with_input_overrides(...)`、`rollback(target, backup, confirm)`、`export(target, out, confirm)`、`inspect_status(target)`、`MigrationErrorCode` / `MigrationError` / `INPUT_CATEGORIES`。

### 6.1 命令级示例与预期输出（节选，原始 JSON 见交付 `evidence/`） 【外部历史】

```bash
# 1) 默认 dry-run：不创建 target/backup
$ dao-migrate migrate --source ./old --target ./new --backup ./backup
{
  "command": "migrate",
  "status": "planned",
  "dryRun": true,
  "writesPerformed": false,
  "sourceFingerprint": "sha256:b0e760b7c1df09f8634125f5bc77d405f3e41e7565b854ff7a2897112857b19e",
  "counts": { "ledger": {"aliases":3,"erasure_rules":4,"facet_schemas":3,"ingest":5,"revisions":6,"roots":6},
              "cold": {"documents":2,"reviews":2,"state":1} }
}

# 2) 显式确认落盘：先备份旧数据，再 staging 构建并原子提交
$ dao-migrate migrate --source ./old --target ./new --backup ./backup --confirm
{
  "command": "migrate",
  "status": "migrated",
  "dryRun": false,
  "writesPerformed": true,
  "erasurePriority": "rules-first",
  "manifest": "/abs/new/migration-manifest.json",
  "backup": "/abs/backup",
  "counts": { ... 同上 ... }
}

# 3) 幂等二次运行（同源同目标）
$ dao-migrate migrate --source ./old --target ./new --backup ./backup --confirm
{ "command": "migrate", "status": "already_migrated", "idempotent": true, "writesPerformed": false }

# 4) 校验（计数 + 表/冷哈希 + 抽样 + 源指纹）
$ dao-migrate verify --target ./new --source ./old --sample 10
{ "command": "verify", "ok": true, "countsMatch": true, "hashesMatch": true, "sourceChecked": true,
  "samples": {"ledger.roots":6,"ledger.revisions":6,"cold.documents":2,"cold.reviews":2,"cold.state":1} }

# 5) 反向导出到等价旧布局
$ dao-migrate export --target ./new --out ./exported --confirm
{ "command": "export", "status": "exported", "ledgerFile": "ledger/ledger.json",
  "coldFile": "cold/cold.sqlite", "preservedFiles": 8, "writesPerformed": true }

# 6) 回滚（默认 dry-run；--confirm 清理目标，旧源与备份保留）
$ dao-migrate rollback --target ./new --backup ./backup --confirm
{ "command": "rollback", "status": "rolled_back", "writesPerformed": true,
  "legacySourceUnmodified": true, "backupRetained": true }

# 7) 状态识别（absent/empty/partial/complete/invalid）
$ dao-migrate status --target ./new
{ "command": "status", "state": "complete", "sourceFingerprint": "sha256:..." }

# 8) 不支持版本
$ dao-migrate migrate --source ./old-v8 --target ./new-v8 --confirm
# stderr，退出码 1
{ "error": { "code": "MIGRATION_VERSION_UNSUPPORTED", "detail": "ledger.domainVersion=8 is outside the supported legacy range 9..=12" } }

# 9) 目标被篡改后 export 拒绝（退出码 1，输出目录保持为空）
$ dao-migrate export --target ./new --out ./exported --confirm
# stderr，退出码 1
{ "error": { "code": "MIGRATION_VERIFY_FAILED", "detail": "export refused: target integrity check failed: ledger table hashes differ from manifest" } }

# 10) manifest 损坏时 status 报告状态而不失败（退出码 0）
$ dao-migrate status --target ./corrupt-manifest
{ "command": "status", "target": "./corrupt-manifest", "state": "invalid",
  "detail": "migration-manifest.json is unreadable or corrupt: parse manifest ..." }
```

## 7. 迁移流程、备份、幂等与回滚语义

1. **加载校验（无写入）**：发现输入 → 解析/版本门槛/已知字段检查 → 键一致性校验 → 治理与引用完整性 → 容量预检（默认 `StoreCapacity`）→ 计算计数、期望表哈希、冷哈希、源指纹、映射与保留清单。dry-run 到此结束。
2. **目标状态判定**：不存在/空目录可迁移；完整清单且源指纹一致则进入幂等校验（清单/计数/哈希/抽样全绿返回 `already_migrated`，被篡改则 `MIGRATION_CONFLICT`）；可识别迁移产物但无完整清单 → `MIGRATION_PARTIAL_STATE`；非空且不可识别 → `MIGRATION_TARGET_NOT_EMPTY`。
3. **备份**：目标父目录外先写 staging 备份（消费文件按相对路径复制 + SHA-256 校验 + `backup-manifest.json` 记录源指纹/文件哈希/目标迁移前是否为空目录），再 rename 提交；备份目录已存在即 `MIGRATION_BACKUP_CONFLICT`。
4. **staging 构建**：在目标同父目录隐藏 staging 中：
   - 账本：`Ledger::open` 获取目录单写者锁；**先逐条 `apply_erasure` 写入 erasure 规则**，再 `write_batch` 写入其余表；随后断言被 memory/scope 规则隐藏的根 `read_memory` 必为 `MEMORY_NOT_FOUND`、source 规则可被 `check_source_erasure` 命中；关闭后 checkpoint + `journal_mode=DELETE` 清理 WAL 伴随文件。
   - 冷库：`ColdSqliteStore` 写入校验后的 documents/reviews/state，同样清理伴随文件。
   - `legacy-preserved/`：逐文件写入并回读比对 SHA-256。
   - 生成 `migration-manifest.json`（唯一水位写入点）。
5. **原子提交**：目标不存在则 `rename(staging, target)`；目标为空目录则删除空目录后 rename。提交前任何失败：删除 staging 与本次新建备份，目标保持原样，水位不推进。
6. **回滚**：读取备份清单并逐个校验备份源文件哈希；只允许清理目标内已知迁移产物（`ledger.sqlite`/`cold.sqlite`/伴随文件/`legacy-preserved`/`migration-manifest.json`/`.dao-ledger.writer.lock`）；若目标清单指纹与备份不一致或存在未知条目则拒绝（`MIGRATION_ROLLBACK_UNAVAILABLE`）。目标不存在时幂等返回 `already_rolled_back`。旧源始终只读未改。
7. **反向导出**：读取新账本/冷库只读快照 + manifest 的 `ledgerKeys`/`separateEnvelopes`/`preserved`；**落盘（及 dry-run 计划）前先执行与 `verify` 同源的完整性核对（manifest 指纹/watermark、计数、表哈希、冷哈希；保留文件哈希另校验），任何不符即返回 `MIGRATION_VERIFY_FAILED` 并保持输出目录原样（不创建 staging、不留半份产物）**；核对通过后重建 `ledger/ledger.json`（六表、旧键算法 `<len>-<base64url>`）、独立 erasure/outbox 文件、`cold/cold.sqlite`、原样辅助文件；staging 构建后原子 rename。
8. **幂等重复确认（F-04，有意行为）**：对同一源、同一目标重复执行 `migrate --confirm` 会返回 `status="already_migrated"`、`writesPerformed=false`，不重写目标、不重复推进 `migrationWatermark`，也不新增/覆盖备份；这是有意的幂等保护（可安全重试脚本/编排），不是错误，**不需要也不应改成拒绝**。只有源指纹/目标完整性不一致才返回 `MIGRATION_CONFLICT`。
9. **状态诊断（F-02）**：`status` 的职责是报告状态而非自身失败；`migration-manifest.json` 无法读取/解析或根不是 JSON 对象时返回 `state="invalid"` 并在 `detail` 保留原始错误上下文（退出码 0）。`verify`/`migrate`/`export` 等动作命令仍会对损坏目标报错（`MIGRATION_TARGET_INVALID` 等）。

## 8. 迁移错误码（独立于业务码，新能力新增、非旧基线码）

以下 15 个稳定码由 T-I13 定义，**不属于** `MEMORY_*` / `MEMORY_COLD_*` / `EMBEDDING_*` / `CONFIG_*`，不复用或改写旧基线语义。本补丁不修改 T-C01 的 `contract-baseline.md`（他人交付物）；该 15 项已由经理/治理登记于 `docs/deliveries/T-C01/contract-baseline.md` §6.6.3（一次性迁移新增稳定码）：

| # | 错误码 | 触发条件 | 归属 |
|---:|---|---|---|
| 1 | `MIGRATION_INPUT_INVALID` | CLI 参数/源目录缺失/类别路径歧义/未知类别 | 新能力新增，来源 T-I13，非旧基线码 |
| 2 | `MIGRATION_SOURCE_CORRUPT` | 源 JSON/SQLite 读取或语法损坏、派生键与记录不符 | 新能力新增，来源 T-I13，非旧基线码 |
| 3 | `MIGRATION_VERSION_UNSUPPORTED` | 旧账本/转储/冷布局/辅助文件版本不在支持范围 | 新能力新增，来源 T-I13，非旧基线码 |
| 4 | `MIGRATION_SOURCE_INVALID` | 记录违反 v12 契约/治理/引用完整性，未知字段无映射，版本语义不符 | 新能力新增，来源 T-I13，非旧基线码 |
| 5 | `MIGRATION_CONFLICT` | 同身份不同内容、目标已迁移自不同源或目标被篡改 | 新能力新增，来源 T-I13，非旧基线码 |
| 6 | `MIGRATION_CAPACITY_EXCEEDED` | 旧记录数或别名同 facet/语言数超过新账本默认容量 | 新能力新增，来源 T-I13，非旧基线码 |
| 7 | `MIGRATION_TARGET_NOT_EMPTY` | 目标非空且不可识别，或目标账本被其它写者锁定 | 新能力新增，来源 T-I13，非旧基线码 |
| 8 | `MIGRATION_PARTIAL_STATE` | 目标存在迁移产物但清单缺失/未完成 | 新能力新增，来源 T-I13，非旧基线码 |
| 9 | `MIGRATION_BACKUP_CONFLICT` | 备份目录已存在（新迁移不覆盖备份） | 新能力新增，来源 T-I13，非旧基线码 |
| 10 | `MIGRATION_BACKUP_FAILED` | 备份复制/校验/提交失败 | 新能力新增，来源 T-I13，非旧基线码 |
| 11 | `MIGRATION_IO_ERROR` | 读写/创建/重命名文件系统失败 | 新能力新增，来源 T-I13，非旧基线码 |
| 12 | `MIGRATION_TARGET_INVALID` | 目标缺失或不是完整有效的新格式迁移仓 | 新能力新增，来源 T-I13，非旧基线码 |
| 13 | `MIGRATION_VERIFY_FAILED` | 迁移后表/冷哈希与计划不符、erasure 隐藏校验失败 | 新能力新增，来源 T-I13，非旧基线码 |
| 14 | `MIGRATION_ROLLBACK_UNAVAILABLE` | 备份缺失/损坏、目标来源不符或含未知条目 | 新能力新增，来源 T-I13，非旧基线码 |
| 15 | `MIGRATION_EXPORT_FAILED` | 反向导出前置条件不满足或写入失败 | 新能力新增，来源 T-I13，非旧基线码 |

> 契约基线登记（已落表）：上表 15 项已登记于 `docs/deliveries/T-C01/contract-baseline.md` §6.6.3，标注为“一次性迁移新增稳定码（来源 T-I13，新能力新增、非旧基线码）”；并注明 `dao-migrate` 退出码 1 时 stderr 输出 `{"error":{"code","detail"}}`。

## 9. 限制、风险与未决

1. **L2-受限（真实旧数据缺失）**：当前仅有 T-B02 合成夹具；真实旧数据夹具与旧存储布局说明缺失，无法验证真实生产数据迁移/回滚。按任务卡与 v8 口径，**整体完成门仍关闭**，需用户提供真实夹具后执行真实迁移验收并升级裁决。
2. **erasure 契约口径（T-V13 F-03，代码未改，需 SECURITY 对齐）**：
   - 对照 T-I11/T-I22 契约（`ledger-lifecycle.md` §3、`erasure.rs`），该账本的 erasure 是**两阶段「规则/墓碑隐藏 + 内容保留待 purge」**，不是写入即内容即删：
     - Phase 1 `apply_erasure`/`mark_erasure`：写入无正文擦除规则，`mark_erasure` 还把 root 标记 `status="deleted"` 并写 `erasureReceipt{state:"marked",...}`；**此阶段保留全部 revision 正文与 alias 行**（以便 purge 前 `rollback_erasure_mark`）。读取路径命中 memory/scope 规则时返回 `MEMORY_NOT_FOUND`（sourceFingerprint 规则由 `check_source_erasure` 命中），因此隐藏记录在读接口不可见，但正文仍存于 `revisions` 表。
     - Phase 2 `purge_erasure`：在单个事务中物理删除原 revision 链、写入无正文 tombstone revision（`__ledger_purged__/<memoryId>`，`subjectId/facetId="erased"`、`text=""`）、级联删除孤儿 alias、root receipt 置 `purged`；此后不可恢复、重复 purge/rollback 返回 `LEDGER_PURGE_ALREADY_COMPLETED`。
   - T-I13 迁移只迁移 `erasure_rules` 与数据行，**不会自动调用 `mark_erasure`/`purge_erasure`**；因此迁移后（purge 前）隐藏记录在**新账本 `ledger.sqlite`、备份目录、`legacy-preserved/` 以及 `export` 反向导出的旧格式 JSON/冷库中仍保留明文正文**（仅读接口隐藏）。若旧输入此前已完成 purge，则迁移物只有无正文 tombstone，无明文。
   - **处理要求**：迁移产物、备份与反向导出物含已擦除记录的明文，迁移场景必须按敏感数据处理（访问控制/安全删除/不落入非受信备份或日志）；如需物理删除正文，应在迁移后按 T-I22 契约对相应 root 执行 `mark_erasure`（必要时）+ `purge_erasure`，并确认 `get_revision` 原 id 不可查、`read_memory` 为 `MEMORY_NOT_FOUND`。本项已同步管理侧以对齐 `SECURITY.md`。
3. **Windows 未实测**：路径分隔符、文件锁、rename 与 SQLite 行为在 Windows 未实测；不得声称 Windows 可用，实际测试归 T-V30。代码仅使用标准库路径与 `std::fs` 操作；`relative_path` 统一以 `/` 记录。
4. **辅助数据保留而非转换**：工作记忆/摘要/向量/别名向量/usage-counter/P2/agent-state/forgetting proposals 在当前新 schema 无目标表，按字节原样保留在 `legacy-preserved/` 并在 manifest 逐条登记；后续任务（T-I14/T-I15/T-I23 等）若引入对应表需另行迁移/消费，当前不声称这些能力可用。
5. **冷索引物理字节不保证一致**：新冷库按契约重序列化写入 SQLite，语义行与哈希一致；反向导出的 `cold.sqlite` 与旧文件字节不同（页布局/头信息），内容语义等价。
6. **容量使用默认值**：迁移使用 T-I11/T-I22 默认 `StoreCapacity` 与 `OutboxLimits`，不提供 CLI 覆写；超限以 `MIGRATION_CAPACITY_EXCEEDED` 失败且不落盘。
7. **目标前提**：只接受不存在或空目录目标；非空旧目录/已有无关数据拒绝迁移（`MIGRATION_TARGET_NOT_EMPTY`）。备份只覆盖已消费输入文件；未识别顶层条目仅列清单，原目录不变。
8. **环境差异**：当前沙箱无系统 `gcc`；测试构建通过 Rust 1.100.1 + zig 0.16.0 的 `zig cc`（clang 21.1.0）与 `zig ar` 包装器完成（仅影响 C 编译/链接工具，不影响 Rust 工具链版本）。与历史任务 gcc 14.2.0 环境不同，此处如实记录。`cargo fmt`/`clippy` 组件未安装于 1.100.1 工具链，未执行格式/clippy 门禁。
9. **并发**：迁移目标为 staging + 原子 rename；目标提交后由 T-I11/T-I22 单写者锁保护。迁移运行期间目标不应被其它进程打开（目标尚未存在/为空）。

## 10. 手工迁移与回滚步骤

### 10.1 应用补丁与构建

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
git apply --check deliveries/T-I13/T-I13-migration.patch
git apply deliveries/T-I13/T-I13-migration.patch
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo run -p dao-migrate -- --help
```

> 补丁基于 T-I10 → T-I11 → T-I22 → T-I12（`f67907e8…`）→ T-I16（修订件）基线链生成；若基线链再改动 `Cargo.lock`，合入时需按新基线重放并重新锁定。

### 10.2 迁移操作

1. 准备旧数据目录（布局见 §3.1），保持只读；记录旧文件哈希。
2. 先 dry-run 检查计划与映射：

   ```bash
   dao-migrate migrate --source /path/old --target /path/new --backup /path/backup > plan.json
   ```

   预期 `status=planned`、`writesPerformed=false`，目标/备份目录均未创建。
3. 确认计划后落盘：

   ```bash
   dao-migrate migrate --source /path/old --target /path/new --backup /path/backup --confirm
   ```

4. 校验（建议带源指纹 + 抽样）：

   ```bash
   dao-migrate verify --target /path/new --source /path/old --sample 50
   ```

   预期 `ok=true`、`countsMatch=true`、`hashesMatch=true`。
5. 重复执行迁移应返回 `status=already_migrated`、`writesPerformed=false`。
6. 需要还原旧布局时反向导出：

   ```bash
   dao-migrate export --target /path/new --out /path/exported --confirm
   ```

7. 需要回滚新库时：

   ```bash
   dao-migrate status --target /path/new
   dao-migrate rollback --target /path/new --backup /path/backup --confirm
   ```

   半迁移状态（`status=partial`）先用备份执行 `rollback --confirm` 清理，再重新迁移。

## 11. 验证证据（本地实测，可复现）

### 11.1 基线链应用与链上 rebase

按任务指定顺序对 12 个链上补丁逐个 `git apply --check` + `git apply`（全部 exit 0）：

T-I10（`09e56adf…`）→ T-I11（`0e2e6784…`）→ T-I22（`9cc57cd5…`）→ T-I12（`f67907e8…`）→ T-I16（`e03ba31f…`）→ T-L03 v4（`8ea044d5…`）→ T-I14（`650d533f…`）→ T-I15（`aa9692e6…`）→ T-I23（`74e18c59…`）→ T-I24（`11ecf0a9…`）→ T-I25（`a7af5c40…`）→ T-I17（`fc7b31e5…`）。（本补丁应用基线，止于 T-I17；当前完整 8 成员发布链见 `license-provenance.md` 基线起点）

随后 T-I13 补丁 rebase 到该链：

- 预期且实际的冲突点仅 `Cargo.lock`（上下文相邻包因后续卡片新增 `dao-memory` 等成员而变化）；手工按字母序把 `dao-migrate` 包条目插入 `dao-memory` 与 `dao-plugin-sidecar` 之间，未改动任何依赖集合。
- `Cargo.toml`（workspace members）与 `crates/core/dao-core/src/lib.rs`（`pub mod migration;`）由 `git apply` 按偏移上下文干净合并（因子后续卡片新增成员/模块）。
- **未改迁移逻辑、错误码与测试语义**；另为本任务新增的 9 个 Rust 文件补齐统一 SPDX/版权头（`// SPDX-License-Identifier: MIT` + `// Copyright (c) 2026 DSH-DAO`），`dao-migrate/src/main.rs` 保留 crate 级 `#![forbid(unsafe_code)]`，`dao-core` 已有 crate 级 `#![forbid(unsafe_code)]`。
- 应用结果：`git apply --check`/apply exit 0；`-R --check`、实际 `-R`、再 apply、再 `-R --check` 全 exit 0（见 `evidence/clean-apply.log`）。 【外部历史】

### 11.2 全量测试与门禁

| 检查 | 命令 | 结果 |
|---|---|---|
| 全量测试（默认） | `cargo test --workspace --locked`（Rust 1.100.1） | `507 passed; 0 failed; 1 ignored`（ignored 为既有并发测试，不属于本卡） |
| 全量测试（all-features） | `cargo test --workspace --locked --all-features` | `515 passed; 0 failed; 1 ignored` |
| 新增测试 | `cargo test -p dao-core --test migration_tool --locked` | 11 passed（覆盖 v9–v12 全夹具、自然/边界 T-B02 往返、erasure 隐藏、dry-run 只读/mtime、失败/冲突/容量/半迁移/回滚、篡改检测、T-B02 直接 `--input`；含 F-01 `export_refuses_tampered_ledger_and_leaves_output_empty` 与 F-02 `status_reports_invalid_for_corrupt_manifest`） |
| CLI 测试 | `cargo test -p dao-migrate --locked` | 3 passed（2 集成 + 1 单元；含损坏 manifest `status=invalid` 与篡改目标 `export` 退出码 1/`MIGRATION_VERIFY_FAILED` 且输出为空） |
| 编译检查 | `cargo check --workspace --all-targets --locked`（默认与 `--all-features`） | 均 exit 0 |
| 依赖预算（默认） | `python3 scripts/check-deps.py` | tier1 直接 3/10、外部 16/60；tier2 lock 60/60；tier3 与 tier1 一致；`RESULT=PASS` |
| 依赖预算（all-features） | `python3 scripts/check-deps.py --all-features` | tier1 直接 5/14、外部 29/60；tier2 60/60；tier3 一致；`RESULT=PASS` |
| unsafe | `bash scripts/check-unsafe.sh` | 8/8 crate roots `forbid(unsafe_code)`，token 0；`RESULT=PASS` |
| SPDX 头 | `python3 scripts/check-spdx-headers.py` | 扫描 178 个 Rust/Python/shell 源文件，`spdx_header_files=OK (178/178)`，`RESULT=PASS` |
| 许可策略 | `python3 scripts/check-license-policy.py` | 68 个包许可全部在允许清单内，gathered 43 crates，Linux/Windows 目标 metadata 均 OK；`RESULT=PASS`（许可证清单仍待用户最终确认） |
| cargo-deny | `cargo deny --all-features --log-level info check advisories bans licenses sources` | advisories/bans/licenses/sources 全 ok（0 errors/0 warnings）；exit 0 |
| cargo-audit | `cargo audit --no-fetch` | Loaded 1663 advisories；扫描 68 crate dependencies；exit 0 |

> 依赖说明：未新增第三方 crate；`dao-migrate` 仅新增对 workspace `dao-core` 与已存在的 `serde_json`（已在 dao-core 直接依赖中）的直接使用，默认唯一直接外部依赖仍为 3 个。

### 11.3 命令级实测（T-B02 合成夹具 natural）

| 步骤 | 输出摘要 |
|---|---|
| `migrate` dry-run | `status=planned`、`writesPerformed=false`；`ls` 验证 `new`/`backup` 均不存在 |
| `migrate --confirm` | `status=migrated`、`roots=6,revisions=6,ingest=5,erasure_rules=4,facet_schemas=3,aliases=3`、cold `documents=2,reviews=2,state=1`；备份生成 |
| `verify --source --sample 10` | `ok=true`、`countsMatch=true`、`hashesMatch=true`，samples 覆盖六表 + 冷三表 |
| 幂等重跑 | `status=already_migrated`、`writesPerformed=false` |
| 反向导出 | `status=exported`、`preservedFiles=8`；导出 ledger 表与原 fixture 字段全等；独立 erasure/outbox 信封全等；辅助文件字节相同；冷索引语义行全等 |
| 再迁移导出物 | `tableHashes` / `coldHashes` / 计数与首次迁移完全一致 |
| 回滚 | `status=rolled_back`，目标移除，备份保留；旧源 文件哈希与 mtime 无变化（`diff` exit 0） |
| 失败路径 | 不支持版本 `MIGRATION_VERSION_UNSUPPORTED`、同 id 冲突 `MIGRATION_CONFLICT`、备份冲突 `MIGRATION_BACKUP_CONFLICT`、容量 `MIGRATION_CAPACITY_EXCEEDED`、半迁移 `MIGRATION_PARTIAL_STATE`、备份缺失/未知条目 `MIGRATION_ROLLBACK_UNAVAILABLE`；失败时不创建/不推进目标 |
| F-01 对抗（export 拒绝篡改） | 篡改 ledger 行（同计数不同哈希）或删除行（计数变化）后：`export --confirm` 退出码 1，stderr `MIGRATION_VERIFY_FAILED`（`export refused: target integrity check failed: ...`），预置空输出目录保持为空、无 staging 残留；dry-run export 同样拒绝 |
| F-02 状态诊断 | `migration-manifest.json` 损坏时 `status` 退出码 0，输出 `state="invalid"` 且 `detail` 保留 manifest 解析错误；`verify` 仍报 `MIGRATION_TARGET_INVALID` |

原始命令输出与日志随交付存于 `deliveries/T-I13/evidence/`（含默认/all-features 的 `cargo-test*.log`、`cargo-check*.log`、`deps*.log`，`unsafe.log`、`spdx.log`、`license-policy*.log`、`deny.log`、`audit.log`，`clean-apply.log`、`chain-baseline-apply.log`、`env-versions.txt`、`tree-sha256.txt`，以及迁移 CLI 原始输出与源哈希/mtime 对比）。 【外部历史】

### 11.4 T-V13 复审整改对照

| 编号 | 整改内容 | 验证 |
|---|---|---|
| F-01 | `export`（含 dry-run）先执行与 `verify` 同源的 `manifest_integrity` 核对（指纹/watermark、账本计数/表哈希、冷计数/哈希），不符拒绝 `MIGRATION_VERIFY_FAILED`，输出保持为空且无 staging 残留 | `export_refuses_tampered_ledger_and_leaves_output_empty`（库）+ CLI 篡改用例 |
| F-02 | `status` 对损坏 manifest 返回 `state="invalid"` 与 `detail`，退出码 0 | `status_reports_invalid_for_corrupt_manifest`（库）+ CLI 用例 |
| F-03 | 契约口径确认：erasure 为两阶段「规则/墓碑隐藏 + 内容保留待 purge」；tombstone/隐藏前明文保留于账本/备份/导出物，写入 §9 敏感数据处理要求；代码未改 | 对照 `ledger-lifecycle.md` §3、`erasure.rs` |
| F-04 | 重复 `--confirm` 为有意幂等 no-op（`already_migrated`、不重复推进水位、不覆盖备份），不改成拒绝，写入 §6/§7.8 | 既有 `natural_t02...` 与 CLI 幂等用例 |

## 12. 基线链演进说明

- 本补丁仅新增 `crates/bins/dao-migrate/`、`crates/core/dao-core/src/migration/`、`crates/core/dao-core/tests/migration_tool.rs`、`docs/rust-rewrite/migration.md`，并最小修改 `Cargo.toml`（新增 workspace member）、`Cargo.lock`（新增 `dao-migrate` 包条目）、`crates/core/dao-core/src/lib.rs`（`pub mod migration;`）；新增 9 个 Rust 文件全部带 SPDX/版权头。
- 链上 rebase 仅处理 `Cargo.lock` 上下文合并；其余文件按偏移上下文干净应用，未改动迁移逻辑、错误码、治理语义或既有卡片行为。
- 未修改 T-I11/T-I22/T-I12/T-I16/T-L03/T-I14/T-I15/T-I23/T-I24/T-I25/T-I17 的语义与 DDL；未改动 T-C01 契约基线文件。
- 补丁可正向 `git apply --check`/apply 于上述 12 级基线链，并可 `git apply -R --check` / 实际 `-R` / 再 apply 校验。
