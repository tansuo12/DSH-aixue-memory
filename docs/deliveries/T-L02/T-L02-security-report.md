# T-L02 — SECURITY.md 交付说明

| 项 | 值 |
|---|---|
| 任务卡 | T-L02（责任角色：后端） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 版本 | 8 成员最终版（v6）：按全特性冻结链（T-I10→I11→I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18，8 成员）补 `dao-migrate`、迁移库与迁移明文/备份/导出披露；同步修正 T-I17/T-I18/T-I24/T-I25 后的适配层/工具层事实与 `forbid` 行号；重算全部引用并重跑门禁 |
| 唯一主交付物 | 可干净应用补丁 `T-L02-security-md.patch`（新增仓库根 `SECURITY.md`） |
| 交付目录 | `<历史工作区>/deliveries/T-L02/` |
| 结论 | 已在仓库根新增 `SECURITY.md`，如实写明本地明文落盘、无静态加密、权限/备份/隔离/只读/日志脱敏建议、路径与并发限制、崩溃恢复、擦除不可逆、多租户逻辑隔离边界、已知未实现项与风险缓解清单，并附安全事实与源码/交付证据对应表。本版在 v5 基础上补齐 8 成员链覆盖：§14 增加 `dao-migrate` CLI 与 `dao-core::migration` 迁移库职责、全部 8 个成员 crate 根 `#![forbid(unsafe_code)]` 真实行号；§8 明确迁移读取旧库明文、写新库/备份目录/导出旧格式 JSON、`legacy-preserved/` 字节级原样保留均含明文与已擦除正文并给出敏感处理要求；文档开头行号基线改为 8 成员链；同步修正 T-I17/T-I18 后适配/执行层不再为空的描述与 T-I17/T-I24/T-I25/T-L03 v4 后的引用行号。补丁在 8 成员全特性冻结链 `T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-L02→T-L01 主→T-L01 manifest` 上干净应用；未改根仓库、既有交付物或他人文件 |

## 1. 范围与输入

- **任务输入**：T-L02 核心口径与事实来源：
  - `docs/deliveries/T-I11/`（账本 SQLite 落盘、WAL、`busy_timeout`）
  - `docs/deliveries/T-I22/`（单写者锁、purge/erasure 不可逆与回滚不可用场景）
  - `docs/deliveries/T-I10/`（骨架、依赖与 `unsafe` 门禁）
  - 团队规范：MIT 仅在版权层面免责；SECURITY.md 须如实写明本地明文落盘、无静态加密等事实；不得夸大安全性，不得暗示官方背书。
  - 治理复扫要求（v2 修订）：修正 T-L03 v3 导致的源码行号偏移；§14 补 `dao-config`（配置体系职责）；计数口径不写死，以 `docs/deliveries/T-I11/`、`T-I22/`、`T-I14/` 当前件与 `docs/rust-rewrite/ledger-lifecycle.md` 为准；不改已核对一致的事实陈述。
  - 治理复扫要求（v3 修订）：补冷索引（T-I12）安全披露——明文 SQLite 三表、WAL、无静态加密、无目录级写者锁、erasure 重查过滤、损坏列/表降级、冷块与热库同机落盘暴露面；删除「外部/未实现」范围表述；新增引用按当前链真实行号并经校验；其余四项保持 v2 状态。
  - 治理复扫要求（v4 修订）：补两阶段擦除披露（已擦除≠物理删除；purge 前 `revisions`/备份/`legacy-preserved/`/`export` JSON/冷库仍含明文；迁移不自动 purge；备份/导出物按敏感数据处理）；按冻结链 T-L01 manifest 重算全部 `Cargo.toml` 引用（10–13→12–15）；其余内容保持 v3 状态。
  - 最终复核（v5）：按 7 成员发布链补 `dao-memory`/`dao-substrate` 职责与 `forbid(unsafe_code)` 行、文档开头加行号基线、复核既有引用确未因 T-I15/T-I23 偏移；同步 `dao-memory` `embedding` 可选 feature 的 rustls 传输层 TLS 依赖说明（非静态加密）。
  - 8 成员升版（v6）：按当前全特性链 T-I10→I11→I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18（8 成员）补 `dao-migrate` 职责与 `forbid(unsafe_code)` 行（`crates/bins/dao-migrate/src/main.rs:16`）及 `dao-core/src/migration/` 迁移库；补迁移明文读取/新库/备份/导出/`legacy-preserved/` 敏感处理披露；修正 T-I17/T-I18 后适配/执行层及工具/MCP 事实；全量重算行号（含 T-L03 v4 后 `.github/workflows/ci.yml:11-55`）。
- **输入当前件校验**（SHA-256）：
  - `deliveries/T-I10/T-I10-workspace-skeleton.patch`：`09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1` 【外部历史】
  - `deliveries/T-I11/T-I11-sqlite-ledger.patch`：`0e2e678464c159683764e8fe3411fc70eebeb50da728f64bfc13b2c96b580eb5` 【外部历史】
  - `docs/deliveries/T-I11/workspace-skeleton.md`：`8accfdb2666aded3daa095a109cfd3e0208c5a2385c3f1844482beca5248b722`
  - `docs/deliveries/T-I11/ledger-format.md`：`f7761dfd4a28a10b92e405398566c9bcb52ecff7c433e911f0395d21fe8870cd`
  - `deliveries/T-I22/T-I22-ledger-lifecycle.patch`：`9cc57cd52f7dd33a3d8bcd7a8a7d507278068ceb535617216ed01f248ffb026c` 【外部历史】
  - `docs/deliveries/T-I22/ledger-lifecycle.md`：`7c7c5fef25c93de61ea152a055d36396720c3f3d117a7f5b43ebdbe5cd3502c4`
  - `deliveries/T-I12/T-I12-cold-index.patch`：`f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96` 【外部历史】
  - `deliveries/T-I16/T-I16-config-extensions.patch`：`e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6` 【外部历史】
  - `deliveries/T-L03/T-L03-ci-gate.patch`（v4）：`8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`（119013B） 【外部历史】
  - `deliveries/T-I14/T-I14-memory-core.patch`：`650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f` 【外部历史】
  - `deliveries/T-I15/T-I15-substrate-p2-forgetting.patch`：`aa9692e67ec697e19a5b07c9fa3289a7d0c3ce65c9ac11dfc0316ef3f4563296` 【外部历史】
  - `deliveries/T-I23/T-I23-vectors-embedding.patch`：`74e18c59f68d61b72a9d4f535d7f82fd898022e41f6ea58ad1c009c654ead598`（400440B） 【外部历史】
  - `deliveries/T-I24/T-I24-tools-registry.patch`：`11ecf0a91b8d69da03c689114cf64205263f878dee404a44fd293caafa04583c` 【外部历史】
  - `deliveries/T-I25/T-I25-mcp-tools.patch`：`a7af5c402e66c3487bbb727fd726787b9e414390d4586eea67d62957c47ea610` 【外部历史】
  - `deliveries/T-I17/T-I17-sidecar-ipc.patch`：`fc7b31e5b5dcbe9f59c8a2ea6bb7c5590693c201c08da9df2759245bf2582b9c` 【外部历史】
  - `deliveries/T-I18/T-I18-standalone.patch`：`106a489e4330db89fdee6eb25c1c020128d3df890aecdbb91a502f585d1ee1ed` 【外部历史】
  - `deliveries/T-L01/T-L01-source-license-registry.patch`：`d94866e3f79edfa84ad9cb78ff59f703d73f43fc677643f5774707fa691b4950`（43609B / 5 文件） 【外部历史】
  - `deliveries/T-L01/T-L01-manifest-headers.patch`：`da94aedffa0bb7932503b1d7564ce923464bd867c68fec52182cc4956f210ff5`（1237B / 4 manifest） 【外部历史】
  - `deliveries/T-I13/T-I13-migration.patch`：`aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408`（294467B；新增 `dao-migrate` 与 `dao-core::migration`） 【外部历史】
- **计数口径**：不写死跨链成员/测试数。成员与测试用例数随链范围变化（基线链 5 成员；全特性冻结链含 T-I14/T-I15/T-I23/T-I24/T-I25/T-I17/T-I13/T-I18 为 8 成员，测试总数相应变化）；一律以 `docs/deliveries/T-I11/`、`docs/deliveries/T-I22/`、`deliveries/T-I14/`、`deliveries/T-I15/`、`deliveries/T-I23/`、`deliveries/T-I13/` 当前件与 `docs/rust-rewrite/ledger-lifecycle.md` 为准。本报告只保留结构事实与按本条验证链标注的证据。 【外部历史】
- **任务卡原文缺失说明**：派单引用的 `<历史工作区>/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` 在任务沙箱中不存在；本交付依据派单正文与治理复扫意见执行，若原文另有额外条目，请 manager 补传后核对。
- **不在范围**：不改代码、依赖、CI 或既有文档；不提交/合并主仓库；不写密钥、`.env*`、个人数据或未脱敏日志；不认证自己的实现（独立验证由 dsh-test-engineer 执行）。

## 2. 交付物与放置路径

| 文件 | 放置路径 | 说明 |
|---|---|---|
| `SECURITY.md` | 仓库根目录 `SECURITY.md` | 唯一新增文件；由补丁应用产生 |
| `T-L02-security-md.patch` | 交付目录（并同步共享盘） | 仅新增 `SECURITY.md` 的统一补丁；无二进制、无 lock 文件改动 |
| `SECURITY.md` | 交付目录副本 | 与补丁内容逐字节一致，便于审阅 |
| `T-L02-security-report.md` | 交付目录 | 本文件 |
| `evidence/` | 交付目录 | 环境版本、干净应用、check/test、unsafe、SPDX 头、依赖预算、引用校验、行号审计、敏感信息扫描日志 【外部历史】 |
| `FILES.tsv` / `SHA256SUMS.txt` | 交付目录 | 文件清单、字节数与 SHA-256 |

**无额外手工步骤**：补丁只新增一个 Markdown 文件，不涉及数据迁移、配置修改、依赖安装或二进制/lock 文件。

### 应用与回滚命令

在功能分支或工作树中（不要在主仓库根直接操作）：

```bash
cd <你的工作树>
git apply --check /path/to/T-L02-security-md.patch
git apply /path/to/T-L02-security-md.patch
# 回滚
git apply -R /path/to/T-L02-security-md.patch
```

## 3. SECURITY.md 内容与验收对照

| 验收要求 | 落实位置（`SECURITY.md`） | 结果 |
|---|---|---|
| 文件清单/放置路径/应用命令 | 本报告 §2；`SECURITY.md` 位于仓库根 | 通过 |
| 本地明文落盘、无静态加密等事实 | §4（落盘位置、内容、PRAGMA、无加密/无密钥管理） | 通过 |
| 哪些数据落盘在哪个路径 | §4.1（调用方传入路径、`-wal`/`-shm`、`.dao-ledger.writer.lock`、内存库、备份）；明确当前代码未固定默认目录 | 通过 |
| 进程权限建议 | §5（专用非特权账户、`umask 077`、`0700`/`0600`、目录隔离、沙箱、避免网络盘、备份） | 通过 |
| 只读运行建议 | §5 第 5 条（说明无只读打开模式、打开即取写锁/WAL；给出离线副本与宿主限制写入的实际做法） | 通过 |
| 并发写限制 | §6（目录级单写者、立即 `LEDGER_WRITER_LOCKED`、不等待 `busy_timeout`、建议性锁边界、单连接 `BEGIN IMMEDIATE`） | 通过 |
| 崩溃后锁与 WAL 恢复行为 | §7（未提交回滚、已提交存活、OS 自动释放锁、锁文件残留、SQLite 管理 WAL/SHM、`synchronous=NORMAL` 断电风险） | 通过 |
| 多用户/多租户隔离边界 | §9（scope 逻辑隔离 ≠ 物理/加密隔离；各表实际承载范围；一账本一信任边界建议） | 通过 |
| purge/erasure 不可逆与回滚不可用场景 | §8（mark/rollback/purge 阶段，purge 后不可回滚/重复，错误码，保留元数据，备份/WAL/冷库/其他索引不受 purge 清理） | 通过 |
| 已知未实现项 | §11（无静态加密、账本库无多租户/远程认证、无自动修复、无只读、无审计日志、无多租户加固、Windows/网络盘未验证等；不作未来承诺；迁移/冷索引/sidecar/standalone/工具/MCP 已实现并见对应任务文档） | 通过 |
| 已知风险清单与用户可执行缓解步骤 | §12（12 项风险/影响/可执行缓解步骤） | 通过 |
| 每条安全事实与源码或交付证据对应关系 | §14（安全事实与证据索引表，含文件:行与文档章节）；本报告 §3.1 补充核对 | 通过 |
| 冷索引安全披露（T-I12） | §15（明文 SQLite 三表、WAL、无静态加密、无目录级写者锁、erasure 重查过滤、损坏列/表降级、同机落盘暴露面与用户缓解）；§4.1 冷库行；§8、§11 范围改为「已实现，见 T-I12」；§14 索引行 | 通过 |
| §14 覆盖 8 成员 crate（含 `dao-migrate`/迁移库） | 新增 `dao-migrate` CLI（`migrate/verify/rollback/export/status`）与 `dao-core::migration` 迁移库职责行；`forbid(unsafe_code)` 门禁行覆盖全部 8 个成员 crate 根（含 `crates/bins/dao-migrate/src/main.rs:16`）；§14 前言明确 8 成员覆盖范围 | 通过 |
| 文档开头行号基线 | 已改为「本文 `文件:行` 基于链 T-I10→I11→I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18（8 成员）；叠加新补丁后需重算」 | 通过 |
| 迁移明文读写与产物披露 | §8 明确迁移读取旧库/旧冷库明文（只读）、写新 `ledger.sqlite`/`cold.sqlite`、生成 `<target>.backup` 备份与 `migration-manifest.json`、`export` 旧格式 JSON、`legacy-preserved/` 字节级原样保留；上述产物均含明文及未 purge 的已擦除正文，按敏感数据处理且 `purge_erasure` 不自动清理备份/导出/保留区 | 通过 |
| 两阶段擦除披露（T-I13 F-03） | §8 关键区分「已擦除」≠「已物理删除」：Phase 1 仅写规则保留正文、Phase 2 `purge_erasure` 才物理删除并写 tombstone；purge 前 `revisions`/备份/`legacy-preserved/`/`export` JSON/冷库仍含明文；迁移不自动 purge，需按 T-I22 执行 `mark_erasure`（必要时）+`purge_erasure`；备份/导出物按敏感数据处理 | 通过 |
| `Cargo.toml` 行号重算 | T-L01 manifest 给 6 个 manifest 各加 2 行头；`crates/core/dao-core/Cargo.toml` 全部引用 `10–13→12–15`（§4.3 正文与 §14 索引共 2 处） | 通过 |
| §14 覆盖配置体系 crate `dao-config` | §14 新增 `dao-config` 行（职责：统一配置文档/严格 JSON/v0→v1 迁移、策略预设、embedding 解析与凭据脱敏、persona/工具/skill 配置、扩展点注册表）并补入 `forbid(unsafe_code)` 根清单 | 通过 |
| 行号与当前链一致 | 按 8 成员全特性冻结链 `T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-L02→T-L01 主→T-L01 manifest` 全量重算并校验；既有 ledger/cold 引用无偏移，适配/执行层与 migration 引用按实际文件校正（见 §3.1、`evidence/refs-validation.log`、`evidence/line-ref-audit.log`） | 通过 【外部历史】 |
| 不写入密钥或个人数据 | 全文无邮箱/账号/密钥/令牌；敏感模式扫描 0 命中（`evidence/secrets-scan.log`） | 通过 【外部历史】 |
| 不夸大安全性、不暗示官方背书 | 文件开头与 §13 明确“独立开源项目、不主张官方背书/认证”、MIT 仅版权层面免责、风险由使用者自担 | 通过 |
| 用户自保建议覆盖文件权限、磁盘加密、备份与隔离、只读运行、审计日志脱敏 | §5、§6、§8、§10、§12 | 通过 |

### 3.1 关键安全事实与证据核对（摘要，当前链行号）

| 安全事实 | 证据 |
|---|---|
| 单库七表、`formatVersion=1`/`domainVersion=12`，不读旧格式不自动迁移 | `crates/core/dao-core/src/ledger/schema.rs:13-28`、`:32-155`；`docs/rust-rewrite/ledger-format.md` §2.1、§3.1 |
| 文件型路径由调用方传入，父目录自动创建；内存库不落盘 | `crates/core/dao-core/src/ledger/store.rs:443-484` |
| WAL、`synchronous=NORMAL`、`busy_timeout=5000`、`foreign_keys=ON`、新库 `user_version=1`、`quick_check` | `crates/core/dao-core/src/ledger/store.rs:28-33`、`:548-569`、`:593-652`；`ledger-format.md` §4.1 |
| 无静态加密、无 `PRAGMA key`；默认构建直接依赖仅 3 个，`embedding` 可选 feature 的 rustls 仅传输层 TLS | `crates/core/dao-core/Cargo.toml:12-15`；`crates/core/dao-memory/Cargo.toml:13-29`；`crates/core/dao-core/src/ledger/store.rs:548-569`；全文检索无 `sqlcipher`/`encrypt`/`PRAGMA key` 实现 |
| 目录级单写者锁、立即拒绝、进程内登记、Drop/崩溃释放、锁文件保留 | `crates/core/dao-core/src/ledger/lock.rs:5-13`、`:37-56`、`:67-119`、`:122-132`；`crates/core/dao-core/src/ledger/store.rs:454`；`ledger-lifecycle.md` §5.1、§5.2；`crates/core/dao-core/tests/ledger_writer_lock.rs:121-168` |
| 写事务 `BEGIN IMMEDIATE`、单连接 `&mut self`、busy 重试、耗尽映射 `MEMORY_CONFLICT` | `crates/core/dao-core/src/ledger/store.rs:661-711`、`crates/core/dao-core/src/ledger/store.rs:168-190`；`crates/core/dao-core/src/ledger/error.rs:254-259`；`ledger-format.md` §4.2 |
| 崩溃回滚未提交事务、已提交数据存活 | `crates/core/dao-core/tests/ledger_concurrency.rs:130-203`；`ledger-format.md` §4.2 |
| erasure mark/rollback/purge 语义、不可逆与回滚不可用错误码 | `crates/core/dao-core/src/ledger/erasure.rs:223-350`、`crates/core/dao-core/src/ledger/erasure.rs:448-537`；`crates/core/dao-core/src/ledger/error.rs:42-51`、`crates/core/dao-core/src/ledger/error.rs:304-320`；`ledger-lifecycle.md` §3.1、§3.4 |
| 两阶段擦除：已擦除≠物理删除；迁移不自动 purge，备份/`legacy-preserved/`/`export`/冷库残留明文按敏感数据处理 | `crates/core/dao-core/src/ledger/store.rs:1567-1583`、`:851-879`；`crates/core/dao-core/src/ledger/erasure.rs:99-216`、`:304-350`；`deliveries/T-I13/migration.md` §5、§7、§9 第 2 条（F-03） 【外部历史】 |
| 迁移工具读取旧明文并写入新库/备份/导出；`legacy-preserved/` 原样保留；不自动 purge，产物需按敏感数据管理 | `crates/core/dao-core/src/migration/legacy.rs:4-6`、`:1176-1179`；`crates/core/dao-core/src/migration/engine.rs:26-32`、`:514-519`、`:1358-1382`；`docs/rust-rewrite/migration.md` §4、§7、§9 第 2、4 条 |
| 逻辑 scope 三元组与表级承载范围（非物理隔离） | `crates/core/dao-core/src/ledger/model.rs:277-299`；`crates/core/dao-core/src/ledger/schema.rs:39-155`；`crates/core/dao-core/src/ledger/erasure.rs:230-242`、`crates/core/dao-core/src/ledger/erasure.rs:323-338`；`ledger-lifecycle.md` §3.4 |
| 错误码/详情分离、详情可含路径/ID、无审计日志实现 | `crates/core/dao-core/src/ledger/error.rs:327-350`；`crates/core/dao-core/src/ledger/lock.rs:84-102`；仓库无日志框架实现 |
| 记忆核心、向量/embedding 与工具/MCP crate `dao-memory`（T-I14/T-I23/T-I24/T-I25） | `crates/core/dao-memory/src/lib.rs:4-19`、`:21-58`；`docs/rust-rewrite/memory-core.md` §1、§2；`docs/rust-rewrite/vectors-embedding.md` §2、§5；`tools-registry.md` §1、§2；`mcp-tools.md` §1、§2 |
| 基底与遗忘/AgentState crate `dao-substrate`（T-I15） | `crates/core/dao-substrate/src/lib.rs:4-22`；`docs/rust-rewrite/substrate-p2-forgetting.md` §1、§2、§3 |
| 配置体系 crate `dao-config`（严格 JSON、`configVersion`/迁移、策略预设、embedding/凭据脱敏、persona/skill、扩展点注册表） | `crates/core/dao-config/src/lib.rs:4-12`；`docs/rust-rewrite/config-extensions.md` §1、§2、§3、§5–§7 |
| 一次性迁移 CLI `dao-migrate`（T-I13：`migrate/verify/rollback/export/status`；默认 dry-run，`--confirm` 写盘） | `crates/bins/dao-migrate/src/main.rs:4-16`；`docs/rust-rewrite/migration.md` §2、§6、§10 |
| 迁移库 `dao-core::migration`（T-I13：旧明文只读加载、新账本/冷库 staging、备份、校验/回滚、反向导出与 `legacy-preserved/` 原样保留） | `crates/core/dao-core/src/migration/mod.rs:4-24`；`crates/core/dao-core/src/migration/engine.rs:26-32`、`:514-519`、`:1358-1382`；`crates/core/dao-core/src/migration/legacy.rs:4-6`、`:1176-1179` | `docs/rust-rewrite/migration.md` §2、§4、§7、§9 第 2、4 条 |
| 全部 8 个成员 crate 根 `#![forbid(unsafe_code)]`、unsafe token 0 | `crates/core/dao-core/src/lib.rs:10`、`crates/core/dao-config/src/lib.rs:12`、`crates/core/dao-memory/src/lib.rs:19`、`crates/core/dao-substrate/src/lib.rs:14`、`crates/adapters/dao-ipc-protocol/src/lib.rs:13`、`crates/adapters/dao-plugin-sidecar/src/lib.rs:9`、`crates/bins/dao-standalone/src/main.rs:5`、`crates/bins/dao-migrate/src/main.rs:16`；`scripts/check-unsafe.sh:25`、`:40-50`；`workspace-skeleton.md` §5、§8 |
| 冷索引（T-I12）：独立明文 SQLite 三表、WAL、无目录级写者锁、erasure 重查过滤、损坏列/表降级 | 见 `SECURITY.md` §15；`crates/core/dao-core/src/cold/sqlite_store.rs:27-31`、`:163-203`；`crates/core/dao-core/src/cold/service.rs:557-589`；`crates/core/dao-core/tests/cold_store_fixtures.rs:391-445`；`docs/rust-rewrite/cold-index.md` §1.1、§5、§8 第 6 条 |
| CI 仅 Linux x64；Windows 未实测；本地适配/执行层已实现（sidecar UDS/127.0.0.1+一次性令牌，无 TLS/公网；standalone CLI）；工具/MCP 已实现 | `.github/workflows/ci.yml:11-55`；`ledger-lifecycle.md` §6；`crates/adapters/dao-plugin-sidecar/src/main.rs:4-8`、`crates/adapters/dao-plugin-sidecar/src/transport.rs:26-58`、`crates/adapters/dao-plugin-sidecar/src/auth.rs:4-11`、`crates/bins/dao-standalone/src/main.rs:3-18`；`sidecar-ipc.md` §3.3 |

### 3.2 行号修订清单（旧 → 新，按文件）

| 文件 | 旧行号 → 新行号 |
|---|---|
| `crates/core/dao-core/src/ledger/store.rs` | `24–29→28–33`、`79–97→83–101`、`149–186→153–190`、`164–186→168–190`、`382→386`、`439–460→443–464`、`439–480→443–484`、`450→454`、`544–554→548–558`、`544–565→548–569`、`555–563→559–567`、`589–636→593–640`、`589–648→593–652`、`638–648→642–652`、`657–707→661–711` |
| `crates/core/dao-core/src/ledger/schema.rs` | `9–24→13–28`、`28–151→32–155`、`29–33→33–37`、`35–78→39–82`、`35–151→39–155`、`80–92→84–96`、`94–109→98–113`、`111–118→115–122`、`111–130→115–134`、`120–130→124–134`、`132–151→136–155` |
| `crates/core/dao-core/src/ledger/error.rs` | `38–47→42–51`、`250–255→254–259`、`300–316→304–320`、`323–346→327–350` |
| `crates/core/dao-core/src/ledger/lock.rs` | `1–9→5–13`、`33–52→37–56`、`63–73→67–77`、`63–115→67–119`、`80–98→84–102`、`81–98→85–102`、`118–128→122–132` |
| `crates/core/dao-core/src/ledger/erasure.rs` | `219–298→223–302`、`226–238→230–242`、`300–346→304–350`、`319–334→323–338`、`336–342→340–346`、`444–465→448–469`、`492–533→496–537` |
| `crates/core/dao-core/src/ledger/model.rs` | `273–295→277–299` |
| `crates/core/dao-core/tests/ledger_concurrency.rs` | `128–201→130–203` |
| `crates/core/dao-core/tests/ledger_writer_lock.rs` | `119–166→121–168` |
| `crates/core/dao-core/src/lib.rs` | `6→10` |
| `crates/core/dao-config/src/lib.rs`（新增引用） | `4–12`（`#![forbid]` 位于 `12`） |
| `crates/adapters/dao-ipc-protocol/src/lib.rs` | `1–5→3–7`、`5→7` |
| `crates/adapters/dao-plugin-sidecar/src/main.rs` | `1–7→3–9`、`4→6` |
| `crates/bins/dao-standalone/src/main.rs` | `1–7→3–9`、`4→6` |
| `scripts/check-unsafe.sh` | `23→25`、`38–48→40–50` |
| `.github/workflows/ci.yml` | `11–46→11–55`（正文 `11–12` 为 Windows 注释行，保持不变） |
| `crates/core/dao-core/Cargo.toml` | `10–13→12–15`（T-L01 manifest 补 2 行头；全部引用已更新） |
| `LICENSE` | `1–22` 未变 |

行号修正依据：T-L03 v3 为 44 个源/脚本文件加 SPDX/版权头（DSH 派生文件 4 行、其余 2 行）；T-I12 在 `dao-core/src/lib.rs` 增加冷检索模块说明与 `pub mod cold;`。T-I15/T-I23 只新增 `dao-substrate`/`dao-memory` 文件与 root manifest 成员，经 `evidence/line-ref-audit.log` 逐范围比对，既有 ledger/cold 引用内容完全一致、无偏移；T-L03 v4 仅更新 CI/许可证门禁（`.github/workflows/ci.yml:11-55` 内容更新但范围仍覆盖 `linux-x64` 至 `cargo-audit`）。新增引用为 `dao-memory`/`dao-substrate` 行（见 §3.1 与 `new-v5-refs-audit.log`）。本轮 8 成员链上：既有 ledger/cold 引用仍无偏移；`crates/core/dao-memory/src/lib.rs:21-52→21-58`、`crates/core/dao-memory/Cargo.toml:13-25→13-29`；适配/执行层因 T-I17/T-I18 落地改引 `crates/adapters/dao-plugin-sidecar/src/main.rs:4-8`、`crates/adapters/dao-plugin-sidecar/src/transport.rs:26-58`、`crates/adapters/dao-plugin-sidecar/src/auth.rs:4-11`、`crates/adapters/dao-ipc-protocol/src/lib.rs:4-13`、`crates/bins/dao-standalone/src/main.rs:3-18`；`forbid` 行修正为 `crates/adapters/dao-ipc-protocol/src/lib.rs:13`、`crates/adapters/dao-plugin-sidecar/src/lib.rs:9`、`crates/bins/dao-standalone/src/main.rs:5` 并新增 `crates/bins/dao-migrate/src/main.rs:16`；`.github/workflows/ci.yml:11-55` 仍有效（T-L03 v4 内容）。 【外部历史】

## 4. 验证与证据

所有命令为本次独立执行并落盘于 `evidence/`；不引用他人“已通过”自述。 【外部历史】

### 4.1 干净应用

- 冻结基线链：空 git 仓库依次 `git apply --check`/`git apply` 应用 T-I10、T-I11、T-I22、T-I12、T-I16、T-L03 v4（`8ea044d5…`，119013B）、T-I14（`650d533f…`）、T-I15（`aa9692e6…`）、T-I23（`74e18c59…`，400440B）、T-I24（`11ecf0a9…`）、T-I25（`a7af5c40…`）、T-I17（`fc7b31e5…`）、T-I13（`aafc214c…`，294467B）、T-I18（`106a489e…`），再应用本 T-L02 补丁，最后应用 T-L01 主补丁（`d94866e3…`，43609B / 5 文件）与 T-L01 manifest 补丁（`da94aedf…`，1237B / 4 manifest）。
- T-L02：`git apply --check T-L02-security-md.patch` 通过并成功应用；反向应用 `git apply --check -R` 通过（`evidence/clean-apply.log`）。 【外部历史】
- 本条验证链为 8 成员全特性冻结链 `T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-L02→T-L01 主→T-L01 manifest`。

### 4.2 构建与测试（仅记录本条链结果，不写死跨链计数）

- `cargo check --workspace --all-targets --locked`：exit 0。
- `cargo test --workspace --locked`：exit 0；全部 `test result: ok`、0 failed、1 ignored（总数随链范围变化，以 `docs/deliveries/T-I11/`、`T-I22/`、`T-I14/` 当前件与 `docs/rust-rewrite/ledger-lifecycle.md` 为准；本条链原始日志见 `evidence/cargo-check-test.log`）；未因本补丁改变任何代码或依赖。 【外部历史】
- `bash scripts/check-unsafe.sh`：`RESULT=PASS`、`unsafe_token_occurrences=0`；检查的 crate 数等于当前链成员数（本条冻结链 8 成员：`dao-core`、`dao-config`、`dao-memory`、`dao-substrate`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone`、`dao-migrate`，以实际链与日志为准）。
- `python3 scripts/check-deps.py`：`RESULT=PASS`（无 forbidden 依赖；具体 tier 计数以日志为准）。
- `python3 scripts/check-spdx-headers.py`：`RESULT=PASS`（本条链 SPDX 头门禁）。
- 环境：Rust `1.100.1` / Cargo `1.100.1` / Python `3.13.5` / `cc (Debian 14.2.0-19) 14.2.0`。
- 原始日志：`evidence/cargo-check-test.log`、`evidence/check-unsafe.log`、`evidence/check-deps.log`、`evidence/check-spdx.log`、`evidence/env-versions.txt`。 【外部历史】

### 4.3 文档证据校验

- 引用校验：对 `SECURITY.md` 中全部 `文件:行` 与 Markdown 链接附带的“第 N–M 行”引用做存在性与范围校验；v5 基线 159 处，本轮新增 19 处（`dao-migrate`/迁移库/迁移产物引用，适配执行层真实行号，及其 `forbid(unsafe_code)` 行修正），合计 `refs_checked=178 bad=0`（`evidence/refs-validation.log`）；旧→新映射与新增引用核对见 `evidence/line-ref-audit.log` 与 `evidence/new-v6-refs-audit.log`，冷索引引用见 `evidence/cold-refs-audit.log`。 【外部历史】
- 敏感信息扫描：对 `SECURITY.md` 扫描私钥头、常见令牌前缀、邮箱、`password/secret/token` 赋值模式，`no matches`（`evidence/secrets-scan.log`）。 【外部历史】
- 交付副本一致性：交付目录 `SECURITY.md` 与验证树 `SECURITY.md` `diff -q` 一致；补丁与工作树 diff 一致。

## 5. 风险与遗留

1. **任务卡原文缺失**：`<历史工作区>/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` 不在任务沙箱；本交付依据派单正文与治理复扫意见执行，需 manager 补传原文核对是否有额外验收项。
2. **独立验证未执行**：本报告仅是实现者自检；按团队规范，T-L02 需由 dsh-test-engineer 独立验证、dsh-consistency-governor 治理复核后才能标记完成；本实现不自我认证。
3. **事实随基线更新**：本版源码行号对应当前 8 成员冻结链 `T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-L02→T-L01 主→T-L01 manifest`；后续若叠放其他任务并改动源文件头部/被引内容，行号可能再次漂移，需在合入后按同一方法复核 §14 与正文引用；文档章节引用（§）较稳定。
4. **未重跑 `cargo deny` / `cargo audit`**：本补丁不改依赖、代码或 `deny.toml`；本次只在当前链重跑 `cargo check`、`cargo test`、`check-unsafe.sh`、`check-deps.py`、`check-spdx-headers.py` 并做文档校验。依赖审计沿用 T-I11/T-I22/T-L03 交付证据与后续独立验证；许可证清单仍待用户最终确认。
5. **安全状态边界**：本任务只交付如实说明；账本库仍无静态加密、无多租户/远程认证、无只读模式、无审计日志，Windows/网络盘未验证，purge 不清理备份/介质残留；sidecar 仅提供本地 UDS/127.0.0.1 与一次性令牌，无 TLS，工具/MCP 不改变本地明文边界。
6. **默认账本目录未固定**：当前代码由调用方传入路径，没有默认数据目录；若后续宿主/CLI 固定默认路径，应同步补充 `SECURITY.md` §4.1 的具体路径事实。

## 6. 下一步

- 由 manager 路由 dsh-test-engineer 做独立验证（建议核验：补丁在指定链上干净应用、`SECURITY.md` 行号与当前链一致、§14 覆盖 `dao-config`、计数口径无写死、风险清单可执行、无密钥/个人数据）。
- 独立验证通过后交 dsh-consistency-governor 复核文档漂移并执行人工决策/合并。
- 若补传任务卡原文有额外要求，按原文补充后重新验证。
