# T-V13 — T-I13 一次性迁移工具独立验证报告

| 项 | 内容 |
|---|---|
| 任务 | T-V13 独立验证迁移与回滚 |
| 责任角色 | 测试（独立于实现者） |
| 被验对象 | `deliveries/T-I13/`（补丁 `a192b911…`、`migration.md` `13e9bdd4…`、`FILES.tsv`、`SHA256SUMS.txt`、`evidence/` 32 文件） 【外部历史】 |
| 验证环境 | Linux 6.18.5 x86_64；Rust 1.100.1 / edition 2024；Zig 0.16.0（clang 21.1.0）作 C 编译器/链接器；Python 3.13.5；cargo-deny 0.22.3；cargo-audit 0.23.0 |
| 数据级别 | **old-data fixtures: synthetic**；**L2-受限**；真实旧数据夹具与旧存储布局说明缺失，**整体完成门仍关闭** |
| 结论 | **PASS（合成夹具范围，L2-受限）**；无阻断失败项；存在 1 项中等级健壮性发现与若干观察项（见 §5） |
| 验证方式 | 独立取件、独立重建基线链、独立执行命令与自建夹具；不修改、不合并、不提交主仓库 |

## 1. 结论

T-I13 补丁在 T-I10 → T-I11 → T-I22 → T-I12 → T-I16 基线链上可干净正向/反向/再应用；全量测试、dry-run 只读、v9–v12 合成夹具往返、erasure/outbox 合并与冲突拒绝、辅助文件字节保留、回滚与反向导出、错误码及依赖/unsafe/deny/audit 门禁均通过独立复核。

需要特别说明的三点：

1. **L2-受限**：只有 T-B02 合成夹具，真实旧数据迁移/回滚尚未验收，按任务卡完成门关闭。
2. **语义隐藏而非物理脱敏**：迁移后经账本 API 查询被擦除记录返回 `MEMORY_NOT_FOUND`，反向导出后再迁移仍保持隐藏；但新账本 SQLite 及反向导出的旧布局 JSON 仍保留被隐藏记录的正文（与“只写规则、读侧隐藏”的现有账本语义一致）。若要求导出物落盘级不可见，则当前实现不满足。
3. **导出不重新校验目标完整性**：对已被篡改但结构仍合法的新账本，`verify` 与幂等 `migrate` 均拒绝，但 `export` 不核对 `manifest.tableHashes/counts`，仍会成功导出被篡改内容（见 F-01）。

## 2. 范围与任务

已独立复核用户要求的 8 项：

1. 取件哈希、`FILES.tsv`/`SHA256SUMS.txt` 复算、共享盘与工作区副本 `cmp`。
2. T-I13 补丁正向 `--check`/apply、反向 `-R --check`/`-R`、再 apply 与退出码；确认未改他人交付物。
3. 全量 `cargo test --workspace --locked`、12 个新增迁移测试点名、既有断言未被删改。
4. 默认 dry-run 不写盘，源文件 SHA-256 与 mtime 前后快照不变。
5. v9–v12 每个夹具独立 `migrate → verify → export → 再 migrate`；合并去重/冲突；冷索引三表；辅助文件字节保留与 manifest 登记。
6. 自建对抗场景：回滚与 erasure 不复活、erasure 后查询/导出、erasure 同 id 不同 payload 冲突、半迁移、篡改 staging/backup、版本不支持、重复 `--confirm`、`status` 五态。
7. 15 个 `MIGRATION_*` 与文档/实现一致性，及与 §6.1/§6.5/§6.6.1/§6.6.2 既有码重复检查。
8. 依赖/unsafe/cargo-deny/cargo-audit 门禁；确认 `cargo fmt`/`clippy` 未执行且文档已声明。

限制：未修改任何实现或交付物；未运行真实旧数据夹具；未运行 Windows；未安装 `rustfmt`/`clippy`；未做真实崩溃注入（半迁移以“缺清单的迁移产物树”模拟）。

## 3. 交付物

- 主报告：`docs/deliveries/T-V13/T-V13-migration-verify.md`（本文件）
- 原始证据：`deliveries/T-V13/evidence/` 【外部历史】
  - `00-env.txt`：工具链与已安装组件
  - `01-apply-chain.log`：基线链与 T-I13 正/反/再应用原始输出
  - `02-cargo-check.log`、`03-cargo-test.log`：编译与全量测试原始输出
  - `04-functional-summary.json`、`04-functional.log`：功能与对抗场景独立脚本及原始命令输出
  - `05-extra-summary.json`、`05-extra.log`：容量、版本语义、备份冲突、幂等补充场景
  - `06-deps.log`、`07-unsafe.log`、`08-deny-offline.log`、`08-deny-online-failure.log`、`09-audit.log`
  - `10-dryrun-command.txt`、`10-dryrun-snapshot.txt`：dry-run 前后源快照
  - `11-manifest-check.txt`：取件哈希、清单复算、cmp、共享盘最终哈希
  - `12-error-codes.txt`：错误码一致性/重复检查
  - `13-export-tampered-target.txt`：篡改 target 后 verify/export 行为证据（F-01）

## 4. 逐项验证证据

### 4.1 取件、清单复算与 cmp

命令与结果（详见 `evidence/11-manifest-check.txt`）： 【外部历史】

| 检查 | 结果 |
|---|---|
| `sha256sum T-I13-migration.patch` | `a192b9116eb1701003cf8894b9084ca164356555bb4595ba863626a7c7b472f6`，与声明一致 |
| `sha256sum migration.md` | `13e9bdd42c368d5f19b27d7e86cd5cc4d1a12cef0d777e9f863604aae4cb4a3b`，与声明一致 |
| `FILES.tsv` 复算 | 34 行；逐项 bytes + SHA-256 错误 0；`evidence/` 文件数 32 【外部历史】 |
| `FILES.tsv` 未列项 | 仅 `FILES.tsv`、`SHA256SUMS.txt` 自身，符合清单惯例 |
| `SHA256SUMS.txt` 复算 | 35 行；哈希错误 0；仅未列自身 |
| 共享盘 vs 工作区副本 | `<历史工作区>` 初始为空，无独立工作区原件；将共享盘 `deliveries/T-I13` 复制到 `<历史工作区>/verification-input/T-I13` 后，`diff -qr` exit 0，36 个文件逐字节 `cmp` 全一致 【外部历史】 |
| 验证后共享盘 T-I13 | 四个顶层件哈希与初始值完全一致（未被修改） |

> 环境说明：本任务沙箱未预置工作区原件，因此“共享盘与工作区 cmp”只能对工作副本做字节一致性校验；此限制已记入 §5。

### 4.2 干净应用与范围边界

独立空仓库按序应用基线链（`evidence/01-apply-chain.log`）： 【外部历史】

| 补丁 | 哈希前 12 位 | `--check` | apply |
|---|---|---|---|
| T-I10 | `09e56adfcbf2` | 0 | 0 |
| T-I11 | `0e2e678464c1` | 0 | 0 |
| T-I22 | `9cc57cd52f7d` | 0 | 0 |
| T-I12 | `f67907e89e5d` | 0 | 0 |
| T-I16 | `e03ba31fa7f3` | 0 | 0 |

T-I13 补丁：

| 操作 | 退出码 | 说明 |
|---|---:|---|
| `git apply --check T-I13-migration.patch` | 0 | 通过 |
| `git apply T-I13-migration.patch` | 0 | 文件数 93 → 104 |
| `git apply --check -R ...` | 0 | 通过 |
| `git apply -R ...` | 0 | 回到 93 文件，工作树干净 |
| 再 `git apply --check` / `git apply` | 0 / 0 | 再次得到 104 文件 |

范围检查：

- 既有文件仅修改 3 个：`Cargo.toml`（+1 workspace member）、`Cargo.lock`（+8 行 `dao-migrate` 包）、`crates/core/dao-core/src/lib.rs`（+`pub mod migration;`）。
- 新增 11 个文件：`crates/bins/dao-migrate/` 3 件、`crates/core/dao-core/src/migration/` 6 件、`crates/core/dao-core/tests/migration_tool.rs`、`docs/rust-rewrite/migration.md`。
- 未修改 `docs/deliveries/T-C01/contract-baseline.md` 或任何既有交付物/接口语义。
- `cargo check --workspace --all-targets --locked` exit 0；`cargo build -p dao-migrate --locked` exit 0。

### 4.3 全量测试与新增测试自数

| 检查 | 命令 | 退出码 | 结果 |
|---|---|---:|---|
| 基线（T-I13 前） | `cargo test --workspace --locked` | 0 | 167 passed / 0 failed / 1 ignored |
| 全量（T-I13 后） | `cargo test --workspace --locked` | 0 | **179 passed / 0 failed / 1 ignored**；27 个测试二进制 + 3 个 doc-test 共 30 条结果 |
| 新增迁移测试 | `cargo test -p dao-core --test migration_tool --locked -- --list` | 0 | 9 项 |
| CLI 测试 | `cargo test -p dao-migrate --locked -- --list` | 0 | 2 集成 + 1 单元 = 3 项 |

原有测试未被删改：`git diff --name-status HEAD~1 HEAD -- '*test*' '*tests*'` 仅显示两个新增测试文件（`A`），无既有测试文件变更或删除；167 + 12 = 179 吻合。

新增 12 项逐个点名：

`dao-core/tests/migration_tool.rs`（9）：

1. `natural_t02_fixture_migrate_verify_export_remigrate_rollback`
2. `boundary_t02_fixture_migrates_verify_and_exports`
3. `v9_v12_ledger_fixtures_and_version_gates`
4. `erasure_rules_migrate_first_and_hide_records`
5. `dry_run_never_writes_and_source_is_read_only`
6. `failure_paths_conflicts_partial_state_and_rollback`
7. `verify_detects_tampered_target_and_preserved_files`
8. `capacity_exceeded_rejects_without_creating_target`
9. `t02_direct_overrides_list_unrecognized_and_migrate`

`dao-migrate`（3）：

10. `tests/cli.rs::cli_end_to_end_dry_run_apply_verify_export_rollback`
11. `tests/cli.rs::cli_input_override_and_coded_errors`
12. `src/main.rs::tests::manifest_pins_toolchain`

### 4.4 dry-run 不写盘与源文件快照

自建 v12 natural 全类别夹具（12 个源文件），独立取前后快照（`evidence/10-dryrun-command.txt`、`10-dryrun-snapshot.txt`）： 【外部历史】

| 检查 | 结果 |
|---|---|
| `dao-migrate migrate --source old --target new --backup backup`（无 `--confirm`） | exit 0；`status=planned`、`dryRun=true`、`writesPerformed=false` |
| `new` / `backup` | 均不存在；无隐藏 staging 兄弟目录 |
| 源文件 SHA-256 快照 | 12 文件，前后文件哈希均为 `43105f65…`，diff exit 0 |
| 源文件 mtime 快照 | 12 文件，前后文件哈希均为 `0ed3b044…`，diff exit 0 |
| 已存在空 target | 条目仍为空、目录 mtime 不变、不创建 backup |
| export dry-run | exit 0；`status=planned`、`writesPerformed=false`、输出目录不存在 |
| rollback dry-run | exit 0；`status=rollback_planned`、`writesPerformed=false`、target 保留 |

### 4.5 v9–v12 夹具往返、合并去重、冷索引与辅助文件

对 v9–v12 × natural/boundary 共 8 个全类别夹具，逐个执行 `migrate --confirm → verify --source --sample 100 → export --confirm → migrate(exported) --confirm → verify`，全部命令退出码为 0：

| 夹具 | ledger counts (roots/rev/ingest/erasure/facet/alias) | cold counts (doc/rev/state) | 字节保留文件 | tableHashes / coldHashes 往返一致 | verify |
|---|---|---|---:|---|---|
| v9-natural | 5/5/5/4/3/0 | 2/2/1 | 8 | 一致 | ok=true |
| v9-boundary | 9/10/10/5/2/0 | 3/2/1 | 9 | 一致 | ok=true |
| v10-natural | 5/5/5/4/3/3 | 2/2/1 | 8 | 一致 | ok=true |
| v10-boundary | 9/10/10/5/2/4 | 3/2/1 | 9 | 一致 | ok=true |
| v11-natural | 6/6/5/4/3/3 | 2/2/1 | 8 | 一致 | ok=true |
| v11-boundary | 10/11/10/5/2/4 | 3/2/1 | 9 | 一致 | ok=true |
| v12-natural | 6/6/5/4/3/3 | 2/2/1 | 8 | 一致 | ok=true |
| v12-boundary | 10/11/11/5/2/4 | 3/2/1 | 9 | 一致 | ok=true |

逐项内容：

- **往返等价**：每个夹具导出后的 `ledger/ledger.json` 六张 `tables` 与源夹具语义全等；独立 erasure/outbox 信封 JSON 与源全等；导出冷库 `documents/reviews/state` 语义行全等；再迁移的 counts/`tableHashes`/`coldHashes` 与首次迁移完全一致。
- **冷索引三表**：目标 `cold.sqlite` 表集合严格为 `documents`、`reviews`、`state`；行数与 manifest 一致；`state` 为 singleton 水位。
- **辅助文件字节保留**：每位保留文件在 `legacy-preserved/` 与导出目录均与源文件逐字节相等；manifest `preserved` 集合与源辅助文件集合完全一致；逐条核对 `category/sourcePath/preservedPath/bytes/sha256/legacyVersion/recordCount` 全部一致（natural 8 文件、boundary 9 文件）。
- **合并去重**：在 ledger 与独立 erasure/outbox dump 中同时放置相同记录后迁移成功，计数保持 4 erasures / 5 ingests，manifest `duplicateRecordsDeduplicated=2`。
- **合并冲突**：同 target identity 不同 payload 的 erasure、同 operationId 不同 payload 的 outbox，均 exit 1、`MIGRATION_CONFLICT`，target/backup 均未创建。
- **容量**：17 个同 facet/语言 alias 触发 `MIGRATION_CAPACITY_EXCEEDED`，不创建 target/backup。
- **版本语义**：v9 缺失 visibility 字段时补 `default/true`，manifest 记 `facetVisibilityDefaultsApplied=6`（3 条记录 × 2 字段）；v9 非空 aliases 与 v10 `review` 状态均以 `MIGRATION_SOURCE_INVALID` 拒绝；未知字段同样拒绝。

### 4.6 对抗场景与 `status`

均使用自建夹具/脚本（`evidence/04-functional.log`、`05-extra.log`）： 【外部历史】

| 场景 | 退出码 / 错误码 | 观察结果 |
|---|---|---|
| 迁移后 `rollback --confirm` | 0 / `status=rolled_back` | target 移除、backup 保留、旧源哈希与 mtime 不变、`status=absent` |
| 回滚后再迁移 erasure | 0 | 被擦除 `mem-desk-color` 仍命中规则且 `read_memory` 返回 `MEMORY_NOT_FOUND`；未擦除 `mem-desk-weight` 可读 |
| erasure 后查询 | 0 | `check_erasure` 命中独立规则；`read_memory` 返回 `MEMORY_NOT_FOUND`；source erase 命中 |
| erasure 后导出/再迁移 | 0 / 0 | 导出成功；再迁移后仍隐藏；但导出 JSON 原始内容仍含被隐藏 root/revision 正文（见 F-03） |
| erasure 同 id 不同 payload | 1 / `MIGRATION_CONFLICT` | target/backup 未创建，源不变 |
| outbox 同 id 不同 payload | 1 / `MIGRATION_CONFLICT` | target/backup 未创建，源不变 |
| 半迁移（缺 manifest） | `status=partial`；migrate/verify 均 1 / `MIGRATION_PARTIAL_STATE` | target 快照不变、新 backup 未创建；`rollback --confirm` 清理成功 |
| 篡改 target preserved 文件 | verify 1 / `ok=false`；migrate 1 / `MIGRATION_CONFLICT` | manifest 未变；未推进状态 |
| 篡改 target ledger 行 | verify 1 / `ok=false`、`hashesMatch=false`；migrate 1 / `MIGRATION_CONFLICT` | 见 F-01：`export --confirm` 仍 exit 0 并导出篡改内容 |
| 篡改 backup 源文件 | rollback 1 / `MIGRATION_ROLLBACK_UNAVAILABLE` | target 快照不变 |
| 不支持的账本版本 | v8/v13：1 / `MIGRATION_VERSION_UNSUPPORTED` | target/backup 未创建，源不变 |
| 不支持的格式/辅助版本/冷布局 | 均 1 / `MIGRATION_VERSION_UNSUPPORTED` | 无目标产物 |
| 重复 `--confirm` | 0 | 仅执行一次迁移；counts 正常；未重复推进（见 F-04） |
| `status` absent/empty/partial/complete/invalid | 均 0 | 分别返回 `absent/empty/partial/complete/invalid`；target 为文件也返回 `invalid` |
| `status` 损坏 manifest | 1 / `MIGRATION_TARGET_INVALID` | 未返回 `state=invalid`（见 F-02） |
| 备份目录已存在 | 1 / `MIGRATION_BACKUP_CONFLICT` | 既有 backup 内容保留、target 未创建 |
| 幂等二次迁移 | 0 / `already_migrated` | `writesPerformed=false`；target/backup 快照与源不变 |

### 4.7 错误码

`evidence/12-error-codes.txt` 独立提取 `migration.md §8` 与 `crates/core/dao-core/src/migration/error.rs::as_str()`： 【外部历史】

- 文档 15 个、实现 15 个，集合与顺序完全一致。
- 15 个码互不重复。
- 与 `contract-baseline.md` §6.1 `MEMORY_*`、§6.5 `EMBEDDING_*`、§6.6.1 `LEDGER_*`、§6.6.2 `CONFIG_*/PERSONA_*/SKILL_*/EXTENSION_*` 的交集均为 0。
- 当前共享 `contract-baseline.md` 的 §6.6.3 已登记同 15 码；T-I13 补丁本身未修改该文件（仅记录，不改契约）。
- 实现中 15 个字符串均已落入源码；错误输出为 stderr JSON `{"error":{"code","detail"}}`，exit 1，已在上表各错误场景复核。

### 4.8 门禁复核

| 门禁 | 命令 | 退出码 | 结果 |
|---|---|---:|---|
| 编译检查 | `cargo check --workspace --all-targets --locked` | 0 | 通过 |
| 依赖预算 | `python3 scripts/check-deps.py` | 0 | tier1 直接 3/10、外部 16/60；lock 31/60；tier3 与 tier1 一致 16；`RESULT=PASS` |
| unsafe | `bash scripts/check-unsafe.sh` | 0 | 6/6 crate roots `forbid(unsafe_code)`；token 0；`RESULT=PASS` |
| cargo-deny | `cargo deny --offline check` | 0 | advisories/bans/licenses/sources 全 `ok` |
| cargo-deny（在线刷新） | `cargo deny check` | 1 | 仅环境问题：共享 advisory-db 的 `.git/index.lock` 存在且索引异常，无法 reset/fetch；离线检查通过（见 `08-deny-online-failure.log`） |
| cargo-audit | `cargo audit --no-fetch` | 0 | Loaded 1663 advisories；扫描 37 crate dependencies；无漏洞 |
| fmt/clippy | 未执行 | — | `rustup component list --installed` 仅 cargo/rustc/rust-std；`migration.md §9.7` 已声明组件未安装、未执行；交付 `evidence/` 无 fmt/clippy 记录 【外部历史】 |

依赖事实与实现方声明一致：未新增第三方 crate；`dao-migrate` 仅使用 workspace `dao-core` 与已有 `serde_json`。

## 5. 发现分级、风险与未覆盖项

### 发现

| 编号 | 分级 | 发现 | 证据 | 影响/建议 |
|---|---|---|---|---|
| F-01 | 中（健壮性） | `export` 不重新核对 manifest 的 counts/tableHashes/coldHashes；篡改 ledger 行后 `verify` 与幂等 `migrate` 均拒绝，但 `export --confirm` 仍 exit 0 并导出篡改数据 | `13-export-tampered-target.txt`：verify_exit=1、hashesMatch=false；export_exit=0，导出 root `status=retracted` | 文档未声明 export 必须全量校验；但存在“跳过 verify 直接导出”时传播篡改数据的风险。建议后续修订让 export 复用完整性校验，或明确契约边界 |
| F-02 | 低 | `status` 遇到语法损坏的 `migration-manifest.json` 时 exit 1 / `MIGRATION_TARGET_INVALID`，不输出 `state=invalid` | `04-functional.log` status 场景 | 五态对正常/半迁移/无关目录/文件均可判定；若要求损坏 manifest 也归类为 `invalid` 而非编码错误，需修订 |
| F-03 | 低（隐私说明） | 被 erasure 规则隐藏的记录，经 API 不可读且往返后仍隐藏，但新账本 SQLite 与反向导出 JSON 中仍保留明文正文 | 独立查询 + 导出文件检查 `exported_raw_contains=(true,true)` | 与“规则先写、读侧隐藏”的既有语义一致；若安全要求“导出物落盘不可见/物理清除”，当前不满足，需用户/经理确认口径 |
| F-04 | 观察 | 重复 `--confirm` 不拒绝，按一次确认执行（exit 0，单次迁移） | `04-functional.log` | 文档未声明拒绝；未重复推进状态，无数据风险。若要严格 CLI 参数校验可后续处理 |
| F-05 | 环境观察 | `<历史工作区>` 初始为空，只有共享盘原件；cmp 基于复制出的工作副本。测试夹具查找依赖 `DAO_SYNTHETIC_FIXTURES` 或既有 `tests/common/mod.rs` 共享盘回退路径 | `11-manifest-check.txt`、`00-env.txt` | 不影响本次字节校验/测试结果；独立 CI 环境需显式挂载夹具或设置环境变量 |

### 未覆盖项

- **真实旧数据夹具与旧存储布局说明缺失**：仅使用 T-B02 合成夹具，结论为 **old-data fixtures: synthetic / L2-受限**，不能宣告真实迁移验收完成，整体完成门保持关闭。
- **Windows 未实测**：路径分隔符、文件锁、rename 语义仅按 Linux 验证，Windows 归 T-V30。
- **未运行旧 TS 运行时回放导出包**：仅验证 Rust 侧反向导出结构/语义与再迁移；未在 DSH/Node 旧存储运行时实际打开导出目录。
- **未做真实崩溃/并发注入**：半迁移以缺清单产物树模拟；未在 staging 构建中途 SIGKILL 或真并发写者下压测。
- **fmt/clippy 未验证**：工具链组件未安装，未执行；文档已如实声明。

## 6. 下一步

1. 经理按本报告决定整体验收口径：合成夹具范围内可记 T-V13 独立验证通过；真实旧数据与 Windows 验收仍阻塞完成门。
2. 对 F-01（export 完整性复核）由经理决定是否退回实现方修订或记录为后续任务；对 F-02/F-03/F-04 口径由经理/用户裁定。
3. 用户提供真实旧数据夹具与旧存储布局说明后，按同套脚本补充真实迁移/回滚验收，再评估关闭完成门。

[Context: 约 75%；状态摘要：T-V13 独立验证完成，报告与 18 份证据已落盘（PASS / L2-受限，发现 F-01~F-05，完成门仍关闭）；建议压缩上下文后仅保留本报告路径、结论与未决项]

---

## 7. 复验段（T-I13 整改件 `64416dd8…`；追加，不覆盖 §1–§6 原报告）

| 项 | 内容 |
|---|---|
| 复验范围 | 限定复核：取件/差异范围、F-01、F-02、F-03 契约口径、测试自数、干净应用链与门禁 |
| 新件 | 补丁 `64416dd8ed167dd37822ed4cb2e57971db485169fa61bdc0ee491c4e4b074b91`（291174B）；`migration.md` `17a515f681ab7fe0576ae10c4133561d5df4cb5bfb14b237de89589d58b2076f` |
| 复验结论 | **PASS（限定复核通过；合成夹具范围，old-data fixtures: synthetic / L2-受限，整体完成门仍关闭）** |
| 原报告保留 | 追加前报告哈希 `d50a964824dae7e8ea41323ac29d8f412e5a733a91718c125ad246fbc8c08f65`；§1–§6 原文未改，仅追加本节与证据 `14`–`19` |

### 7.1 取件、清单与差异范围

- 新顶层哈希全部核对一致：补丁 `64416dd8…`、`migration.md` `17a515f6…`、`FILES.tsv` `c84e4139…`、`SHA256SUMS.txt` `d72bffa2…`。
- 新 `FILES.tsv` 41 行、SHA 错误 0；`SHA256SUMS.txt` 42 行、错误 0；目录 43 文件，其中 `evidence/` 39 文件（旧件为 36 文件 / 32 证据）。新件复制到工作区后 `diff -qr` 一致。 【外部历史】
- 与旧件 `a192b911…` 的交付差异：仅补丁、`migration.md`、`FILES.tsv`、`SHA256SUMS.txt` 及证据日志更新；证据新增 7 文件（`01-migrate.json`、`f01-export.*` 3 件、`f02-status.*` 2 件、`f04-idempotent.json`），无删除。
- 应用后源码树对比旧件：**仅 4 个文件不同**——`crates/core/dao-core/src/migration/engine.rs`、`crates/core/dao-core/tests/migration_tool.rs`、`crates/bins/dao-migrate/tests/cli.rs`、`docs/rust-rewrite/migration.md`；补丁文件清单保持 14 个文件不变。修改严格落在 `export` 完整性、`status` invalid、文档与测试，未改 `ledger/`、`migration/legacy.rs`、`migration/ledger_io.rs` 或错误码集合。

### 7.2 F-01 独立复现（export 完整性拒绝）

自建 v12 natural 全类别夹具并迁移，先确认未篡改时 `export --confirm` 仍 exit 0/`exported`，再分别做两类篡改（证据 `15-reverify-f01-f02.log`）：

| 篡改 | 调用 | 退出码 / 错误码 | 输出与残留 |
|---|---|---|---|
| 同计数、不同哈希：`roots.status` 改为 `retracted` | `export --confirm`（预置空输出目录） | 1 / `MIGRATION_VERIFY_FAILED`，detail `ledger table hashes differ from manifest` | 输出目录仍为空；无 staging 残留 |
| 同上 | `export`（dry-run，无 `--confirm`） | 1 / `MIGRATION_VERIFY_FAILED` | 输出目录未创建；计划阶段即拒绝 |
| 行数变化：删除一条 `aliases` 行（3→2） | `export --confirm`（预置空输出目录） | 1 / `MIGRATION_VERIFY_FAILED`，detail 含 `ledger counts mismatch` 与 `ledger table hashes differ from manifest` | 输出目录仍为空；无 staging 残留 |
| 同上 | `export`（dry-run） | 1 / `MIGRATION_VERIFY_FAILED` | 输出目录未创建 |

判定：**F-01 关闭**。`manifest_integrity` 现由 `verify` 与 `export` 共用，核对指纹/watermark、账本计数与表哈希、冷计数与哈希；任何不符在创建 staging 前拒绝。

### 7.3 F-02 独立复现（损坏 manifest 的 status / verify）

- `status --target <损坏 manifest>`：**exit 0**，`state="invalid"`，`detail="migration-manifest.json is unreadable or corrupt: parse manifest '.../migration-manifest.json': key must be a string at line 1 column 2"`；非对象根（`[]`）同样 exit 0 / `state="invalid"` / detail 保留。
- `verify --target <损坏 manifest>`：**exit 1 / `MIGRATION_TARGET_INVALID`**（动作命令保持拒绝语义）。
- 判定：**F-02 关闭**。

### 7.4 F-03 文档口径与 erasure 行为核对

- 新 `migration.md` §5 第 4 行、§9 第 2 条、§12 对照表明确：erasure 为两阶段——Phase 1（`apply_erasure`/`mark_erasure`）写规则并隐藏读、**保留 revision 正文与 alias**；Phase 2（`purge_erasure`）才物理删除原链并写入无正文 tombstone；迁移只迁移规则/记录，**不自动 purge**，产物/备份/导出物按敏感数据处理。
- 该口径与 T-I22 `ledger-lifecycle.md` §3.1（第 177–202 行：mark 保留正文可回滚、purge 物理删除、purge 终态）及 T-I11 读侧擦除门一致。
- 代码核对：旧/新 `crates/core/dao-core/src/ledger/` 整树字节一致（`erasure.rs` 相同）；迁移模块仅有的擦除调用仍是 `ledger_io.rs:330` 的 `apply_erasure`，未新增 `mark_erasure`/`purge_erasure`/`rollback_erasure` 调用；未偷偷改变 erasure 行为。
- 判定：**F-03 关闭（文档口径对齐，代码未改；明文落盘风险保留为操作侧敏感数据处理要求）**。

### 7.5 测试自数与新增用例

- 独立执行 `cargo test --workspace --locked`：**exit 0；181 passed / 0 failed / 1 ignored**；27 个 `Running` 测试二进制 + 3 个 Doc-tests，共 30 条结果。
- `dao-core --test migration_tool`：**11 项**（旧 9 → 新 11），新增两项真实存在：
  1. `export_refuses_tampered_ledger_and_leaves_output_empty`
  2. `status_reports_invalid_for_corrupt_manifest`
- `dao-migrate`：仍为 **3 项**（2 集成 + 1 单元）。F-01/F-02 的 CLI 断言块真实存在，但写在既有 `cli_end_to_end_dry_run_apply_verify_export_rollback` 内，**未新增独立 CLI `#[test]` 函数**；因此全量由 179 → 181（+2 函数）与 2 个新库测试一致。若“1 个 CLI 测试”指独立测试函数，则不成立；若指 CLI 测试场景，则已覆盖（观察项 O-01）。
- 旧/新测试文件 diff 无删除行，原有用例函数未删改；测试代码增量仅上述 2 个库测试函数与既有 CLI 用例中的断言块。

### 7.6 干净链与门禁

- 新仓库重放基线链 T-I10→T-I11→T-I22→T-I12→T-I16 全部 `--check`/apply exit 0；新 T-I13 `--check` 0、apply 0（93→104 文件）、`-R --check` 0、`-R` 0（→93）、再 `--check` 0、再 apply 0（→104）；既有文件仍仅改 `Cargo.toml`、`Cargo.lock`、`dao-core/src/lib.rs`。
- `cargo check --workspace --all-targets --locked` exit 0。
- 依赖 `python3 scripts/check-deps.py` exit 0：**3/16/31/16**，`RESULT=PASS`。
- unsafe `bash scripts/check-unsafe.sh` exit 0：6/6 `forbid(unsafe_code)`，token 0。
- `cargo deny --offline check` exit 0：advisories/bans/licenses/sources 全 `ok`。
- `cargo audit --no-fetch` exit 0：1663 advisories，37 crate dependencies。
- `cargo fmt`/`clippy` 仍未安装、未执行；文档声明保持。

### 7.7 复验结论与证据

**复验 PASS**；F-01、F-02 已修复并关闭，F-03 文档口径与契约一致且未改代码，测试/门禁/应用链通过。仅记录观察项 **O-01**：CLI 新增用例寄居既有测试函数，无独立 CLI `#[test]`。L2-受限与完成门关闭状态不变。

新增证据：`evidence/14-reverify-manifest-diff.txt`、`15-reverify-f01-f02.log`、`15-reverify-f01-f02-summary.json`、`16-reverify-apply-chain.log`、`17-reverify-cargo-test.log`、`17-reverify-test-summary.txt`、`18-reverify-gates.log`、`19-reverify-f03-contract.txt`。 【外部历史】

[Context: 约 82%；状态摘要：T-I13 整改件限定复核完成，F-01/F-02/F-03 通过，181/1 测试与门禁通过，报告已追加 §7；建议压缩后仅保留复验结论与 F-01/F-02/F-03 关闭状态]

---

## 8. 增量段（T-I13 链上 rebase `aafc214c…`）

| 项 | 内容 |
|---|---|
| 触发 | T-I13 链上 rebase（不改逻辑） |
| 新件 | 补丁 `aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408` / 294467B；`migration.md` `e7924c07b54b0ff53b0a564a2f449c72da2f8642fc8f45447e96bc33796d86a2`；清单 `FILES.tsv`/`SHA256SUMS.txt` 复算 48/49 行、错误 0 |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24 → T-I25（`a7af5c40…`）→ T-I17（`fc7b31e5…`）→ T-I13（`aafc214c…`） |
| 增量结论 | **PASS；rebase-only，原 T-V13 通过结论仍有效** |

### 8.1 新旧补丁内容差异

对比旧整改件 `64416dd8…`（284 行 patch diff，证据 `20-rebase-patch-diff.txt`）：

- **9 个 Rust 源文件**：旧/新均仅差开头 3 行（`// SPDX-License-Identifier: MIT`、`// Copyright (c) 2026 DSH-DAO`、空行）；剥离这 3 行后 9 个文件正文逐行/逐字节完全相同（`ALL_9_BODY_IDENTICAL=True`），覆盖 `engine.rs`、`error.rs`、`keys.rs`、`ledger_io.rs`、`legacy.rs`、`mod.rs`、`dao-migrate/src/main.rs`、`dao-migrate/tests/cli.rs`、`dao-core/tests/migration_tool.rs`。因此迁移引擎、错误码、CLI 语义、测试断言**零逻辑变化**。
- **`Cargo.lock`**：唯一变化为上下文行号/相邻包移动；新链中包顺序为 `dao-memory`(68) → `dao-migrate`(80) → `dao-plugin-sidecar`(88)，补丁仅新增 8 行 `dao-migrate` 包条目，未改任何依赖集合或版本。
- **`Cargo.toml` / `dao-core/src/lib.rs`**：补丁 hunk 内容不变，仅因后续卡片增加行导致行号偏移；各自仍只新增 1 行（workspace member / `pub mod migration;`）。
- **文档**：`migration.md` 属预期非逻辑更新（基线链、测试计数 507/515、SPDX/门禁、rebase 说明）；未涉及行为语义变更。
- 补丁文件清单保持 14 个文件完全一致。

### 8.2 新链干净应用

- 12 个链上基线补丁逐个 `git apply --check` / `git apply` 均 exit 0。
- T-I13 新件：`--check` 0、apply 0（206→217 文件）；`-R --check` 0、`-R` 0（→206）；再 `--check` 0、再 apply 0（→217）。
- 既有文件仍仅修改 `Cargo.lock`、`Cargo.toml`、`crates/core/dao-core/src/lib.rs`；详见 `21-rebase-apply-chain.log`。

### 8.3 测试与 SPDX 事实

| 检查 | 结果 |
|---|---|
| `cargo test --workspace --locked`（默认） | **exit 0；507 passed / 0 failed / 1 ignored**（63 个 Running + 6 个 Doc-tests，共 69 条结果） |
| `cargo test --workspace --locked --all-features` | **exit 0；515 passed / 0 failed / 1 ignored**（69 条结果） |
| `python3 scripts/check-spdx-headers.py` | exit 0；扫描 178 文件，**`spdx_header_files=OK (178/178)`**，`RESULT=PASS` |
| `bash scripts/check-unsafe.sh` | exit 0；8/8 crate roots `forbid(unsafe_code)`，token 0，`RESULT=PASS` |

### 8.4 文件头与 unsafe 保留

- 9 个文件前 3 行均合规：`// SPDX-License-Identifier: MIT` + `// Copyright (c) 2026 DSH-DAO` + 空行。
- `#![forbid(unsafe_code)]` 保留：`crates/bins/dao-migrate/src/main.rs:16`、`crates/core/dao-core/src/lib.rs:10`（unsafe 门禁 8/8 PASS）。

### 8.5 增量结论

**第 1 条成立：rebase-only，原 T-V13 通过结论仍有效。** 新链应用、默认/all-features 测试、SPDX 178/178、9 文件头与 `forbid(unsafe_code)` 均通过；无逻辑差异需列 FAIL 项。原 L2-受限与完成门关闭状态不变。

新增证据：`evidence/20-rebase-patch-diff.txt`、`21-rebase-apply-chain.log`、`22-rebase-test-default.log`、`22-rebase-test-all.log`、`22-rebase-test-summary.txt`、`23-rebase-spdx-unsafe-manifest.txt`。 【外部历史】

[Context: 约 88%；状态摘要：T-I13 rebase 增量确认 PASS（rebase-only，原结论有效）；仅 SPDX 头/Cargo.lock 上下文/文档变化，507/515 测试与 SPDX 178/178 通过，报告已追加 §8；建议压缩后只保留增量结论与报告路径]
