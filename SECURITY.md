# 安全策略与安全模型（SECURITY）

| 项 | 值 |
|---|---|
| 项目 | DSH-DAO（Rust 重写底座） |
| 适用范围 | 当前仓库快照：Rust workspace `0.1.0`，账本格式 `formatVersion = 1`、语义版本 `domainVersion = 12` |
| 许可 | MIT（见仓库根目录 `LICENSE`）；不提供任何担保，使用风险由使用者自行管理 |
| 基线日期 | 2026-12-20（Asia/Shanghai）；2026-12-22 平台与成员事实更新（见 §1、§11、§14） |
| 当前状态 | 开发中快照，尚未形成稳定发布版；已实现 SQLite 账本与生命周期、冷索引、配置体系、记忆核心/基底、向量/embedding、工具与 MCP、迁移工具、sidecar IPC、独立形态 CLI 与 N-API 适配层（`dao-napi`，第 10 个成员）；Linux x64 与 Windows x64 已纳入 CI（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success）；Windows x64 本机验证、真实旧数据迁移与 DSH 宿主接入记录见 `docs/rust-rewrite/napi-integration.md` §5（2026-12-22），不等同于独立第三方安全审计 |

本文件如实说明当前实现的安全属性、数据落盘方式、并发与恢复行为、隔离边界、已知风险和用户可执行的自保措施。**不得把本文件理解为“已通过安全认证”或“不会发生数据泄露”的承诺。** 本项目是独立开源项目，不主张与 DeepSeek、DSH 或任何官方团队存在背书、认证、隶属或支持关系。

> **行号基线**：本文 `文件:行` 基于链 T-I10→I11→I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-I20 及 2026-12-21 N-API 适配层（当前 10 成员，含 `dao-napi`）；叠加新补丁后需重算。

## 1. 支持范围与版本

- **当前仅支持本仓库当前快照与后续提交的最新状态**；项目处于开发期，不提供稳定版安全分支、长期支持（LTS）或旧版本回溯修复承诺。
- 账本打开时显式校验格式版本：`ledger_meta.formatVersion` 必须为 `1`、`domainVersion` 必须为 `12`，`PRAGMA user_version` 允许 `0` 或 `1`，否则拒绝打开并返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED`（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 593–640 行、[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 13–28 行）。本实现**不读取旧格式账本、不做自动迁移**。
- **平台验证范围**：CI 覆盖 Linux x86_64 与 Windows x64 两个 runner（见 [ci.yml](.github/workflows/ci.yml) `linux-x64` 第 11 行起、`windows-x64` 第 85 行起）；2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success；Windows x64 另有 [napi-integration.md](docs/rust-rewrite/napi-integration.md) §5（2026-12-22）本机构建/测试验证记录。未做独立第三方安全审计；macOS 链接/实机运行与 Linux 实机 N-API 启动等未闭环项见 `napi-integration.md` §5.5。不要将未验证平台上的行为视为等价保证。
- 当前链已包含本地适配/执行层：`dao-plugin-sidecar`（T-I17）提供 Unix 文件系统 socket（主用，运行时目录 `0700`、socket `0600`）与 127.0.0.1 回环 TCP 回退（一次性令牌握手，令牌文件 `0600`；无 TLS、无公网监听），`dao-standalone`（T-I18）为本地 CLI；stdout 为空、诊断仅写 stderr（见 [dao-plugin-sidecar/src/main.rs](crates/adapters/dao-plugin-sidecar/src/main.rs) 第 4–8 行、[transport.rs](crates/adapters/dao-plugin-sidecar/src/transport.rs) 第 26–58 行、[auth.rs](crates/adapters/dao-plugin-sidecar/src/auth.rs) 第 4–11 行；[dao-standalone/src/main.rs](crates/bins/dao-standalone/src/main.rs) 第 3–18 行；[sidecar-ipc.md](docs/rust-rewrite/sidecar-ipc.md) §3、§3.3；[standalone.md](docs/rust-rewrite/standalone.md) §2、§3）。

## 2. 报告安全问题

- 请通过项目代码托管平台的**私密安全报告渠道**（例如该平台的 Security Advisories / 私密漏洞报告功能）联系维护者；备用公开联系方式见 `LICENSE` 中的 `Contact` 行。不要在公开 issue、讨论区或拉取请求中披露未修复漏洞细节。
- 报告中请提供：受影响提交或版本、平台与工具链版本、复现步骤、实际影响、最小化的合成输入。**不要附带真实个人数据、生产账本文件、密钥、`.env`、访问令牌或未脱敏日志。**
- 本项目为开源项目，不承诺漏洞响应时限、修复时限或奖励；维护者会按可用资源评估处理。
- 同时遵守 [LICENSE](LICENSE) 中的 MIT 许可条款；该许可仅在版权层面免除担保与责任，不构成任何安全性保证。

## 3. 安全模型与信任边界

当前 Rust 实现是一个**本地同步库 + 本地 SQLite 账本**，不是加固后的多用户服务端：

- **假定可信**：运行进程的本机 OS 账户、文件系统与 SQLite 文件完整性、宿主对 `Scope`（`tenantId`/`workspaceId`/`ownerId`）的正确绑定、调用方对路径和权限的控制。
- **不在防护范围内**：同一 OS 用户下的恶意进程、拥有宿主机/管理员权限的主体、内存抓取、调试器、键盘记录、物理接触、被篡改的 SQLite 文件、被篡改的依赖或工具链、以及网络共享/同步盘上的外部并发工具。
- 记录内容按契约做结构、枚举、长度、引用完整性与治理规则校验，但**不做内容脱敏、静态加密或访问控制**；校验通过不等于内容不敏感。
- **账本库本身未实现多用户身份认证、授权、会话管理或远程访问控制；sidecar 仅提供本地 Unix socket / 127.0.0.1 回环传输与一次性令牌握手（无 TLS/传输加密；同机其他用户可连接 127.0.0.1，令牌文件 `0600` 是唯一访问门槛）**；任何能读取账本目录或本地令牌的主体都能读取其中的全部明文数据（见 [sidecar-ipc.md](docs/rust-rewrite/sidecar-ipc.md) §3.1–§3.3）。

## 4. 数据落盘位置、内容与加密

### 4.1 落盘位置

当前代码**没有定义默认数据目录**：文件型账本路径由调用方传给 `Ledger::open(path)` / `open_with_options(path, ...)`；父目录不存在时代码会 `create_dir_all` 创建（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 443–464 行）。实际位置取决于宿主/CLI 的配置。

冷索引（T-I12）使用独立的 `ColdConfig.path`（必填；当前代码未固定默认值），见 §15。

| 数据/文件 | 位置 | 说明 | 是否加密 |
|---|---|---|---|
| 账本主库 | 调用方传入的 `<path>` | SQLite 单文件库（`ledger_meta` + 六张业务表） | **否，明文落盘** |
| SQLite 预写日志/共享内存 | `<path>-wal`、`<path>-shm`（由 SQLite 创建与管理） | 文件型库启用 WAL；可能包含尚未 checkpoint 的最近写入与删除前内容 | **否，明文** |
| 写者锁文件 | `<canonical-ledger-dir>/.dao-ledger.writer.lock` | 目录级独占锁文件；代码只打开并加锁，不向其中写记忆正文；正常释放后文件仍保留 | 不含记忆正文 |
| 内存账本 | 进程内存（`Ledger::open_in_memory*`） | 不落盘、不取写者锁，进程退出即丢失 | 不适用 |
| 冷索引主库（T-I12） | 调用方 `ColdConfig.path`（必填；当前代码未固定默认路径） | 独立 SQLite 三表（`documents`/`reviews`/`state`），JSON 文本 | **否，明文落盘** |
| 冷库 WAL/SHM（T-I12） | `<cold-path>-wal`、`<cold-path>-shm`（由 SQLite 管理） | 文件型冷库启用 WAL | **否，明文** |
| 备份、快照、同步副本 | 由使用者自建 | 与主库/锁文件同源的明文副本 | 取决于使用者 |

### 4.2 落盘内容

文件型账本使用 SQLite 七张表：`ledger_meta`、`roots`、`revisions`、`ingest`、`erasure_rules`、`facet_schemas`、`aliases`（DDL 见 [schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 32–155 行）。其中：

- `revisions` 保存记忆正文 `value`、`sourceRefs`、`evidenceSnapshot`、`tags`、`knower`/`observer`、`sources`、`minorityViews`、`disagreement`、`changeReason` 等字段；标量列与 JSON 文本列均为明文（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 39–82 行）。
- `aliases` 保存别名文本、归一化文本、语言、来源与变更原因等明文（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 136–155 行）。
- `ingest` 保存候选内容、候选列表、去重信息、错误文本等明文（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 98–113 行）。
- `roots`/`erasure_rules`/`facet_schemas` 保存根状态、擦除规则、擦除回执（`erasureReceipt`）与 facet 定义（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 33–37、84–96、115–134 行）。
- 物理清除（purge）后仍保留 root 身份行与一条无正文 tombstone revision，以及擦除回执中的计数、时间戳、规则 ID 等元数据（见 §8）。

### 4.3 数据库配置与“无静态加密”事实

- 文件型库打开时设置：`PRAGMA busy_timeout = 5000`（默认，可配置）、`PRAGMA synchronous = NORMAL`、`PRAGMA foreign_keys = ON`、`PRAGMA journal_mode = WAL`；初始化新库时写入 `ledger_meta(1, 12)` 并设置 `PRAGMA user_version = 1`，打开既有库时校验 `user_version` 为 0 或 1；并执行 `PRAGMA quick_check(1)`（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 28–33、548–569、593–652 行）。
- **没有静态加密（Encryption at Rest）**：当前实现未启用 SQLCipher、未执行 `PRAGMA key`、未提供应用层字段加密、未集成密钥管理/硬件密钥/系统密钥环。默认构建直接依赖仅 `rusqlite`（`bundled`）、`serde_json`、`unicode-normalization`；`dao-memory` 的 `embedding` 可选 feature 启用时另引入 `rustls`/`rustls-native-certs`（仅用于传输层 TLS，不用于静态加密；默认关闭且不编译网络栈）。未配置静态加密或密钥管理组件（见 [dao-core/Cargo.toml](crates/core/dao-core/Cargo.toml) 第 12–15 行；[dao-memory/Cargo.toml](crates/core/dao-memory/Cargo.toml) 第 13–29 行；[vectors-embedding.md](docs/rust-rewrite/vectors-embedding.md) §2、§5）。
- **没有密钥或凭据管理能力**；不要向账本记录写入密码、访问令牌、私钥等秘密。若必须保存敏感内容，应依赖操作系统/卷级加密（如 LUKS、BitLocker、FileVault）并自行管理密钥。
- 备份、文件系统快照、同步盘、磁盘镜像、SSD 残留块都会保留明文副本；启用账本加密前，这些路径不会因账本内 purge 而自动清除。

## 5. 进程权限与运行环境建议

代码**不会强制设置目录/文件权限或属主**（未调用 `chmod`，遵循进程 `umask`）。请部署方自行落实最小权限：

1. **专用非特权账户**：使用专用低权限用户/服务账户运行，不使用 `root`/管理员；只授予该账户对账本目录的必要读写权限。
2. **文件权限**：启动前设置 `umask 077`；账本目录建议 `0700`，主库、`-wal`、`-shm`、锁文件建议 `0600`；确认没有其他用户或组可读。不要把账本放在世界可读目录（如 `/tmp`、Web 根目录、共享目录）。
3. **目录隔离**：一个账本目录只放该实例的账本和锁文件；不要与其他应用、其他用户或不可信进程共用目录。
4. **限制进程可见范围**：使用容器、systemd 沙箱、权限最小化的服务单元等方式，仅允许账本目录可写，其他路径尽可能只读，移除不需要的网络与系统能力。
5. **只读运行说明**：当前 `Ledger::open*` 会获取目录写锁并配置 WAL/写 SQLite（打开即需要写权限），**没有只读打开模式**；不要把账本目录以只读方式挂载后期望正常打开（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 443–464、548–558 行）。需要只读审计时，请先停止写者，对停止后的文件做离线副本并用独立工具只读检查；需要防止误写时，应限制宿主的业务写调用，而不是依赖只读挂载。
6. **避免网络文件系统/同步盘**：不要把账本目录放在 NFS、SMB/UNC、映射网络盘或云同步目录上；跨主机锁、WAL 共享冲突与延迟都未验证且风险较高（见 [ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §6）。
7. **备份与恢复**：在写者停止后做备份；如使用 SQLite 备份工具，请使用一致性备份方式，不要只复制主库而遗漏 `-wal`/`-shm`。备份必须与主库同等加密与限权，并定期验证可恢复性；执行 purge 后，应同步轮换或销毁仍含旧明文的备份/快照。
8. **外部工具**：不要用其他进程/脚本直接打开 SQLite 文件并发读写；写者锁只约束配合该锁协议的 `Ledger` 进程，Linux 下为建议性文件锁（见 §6、[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §6.2）。

## 6. 并发写入与单写者锁

- **目录级单写者**：文件型账本在打开 SQLite 前，于规范化后的账本目录创建并独占锁定 `.dao-ledger.writer.lock`；同进程或跨进程的第二个写者立即返回 `LEDGER_WRITER_LOCKED`，**不会排队等待 `busy_timeout`**。同目录下即使换成另一个数据库文件名也会被拒绝；同一目录的不同路径拼写经 `canonicalize` 归一后视为同一目录（见 [lock.rs](crates/core/dao-core/src/ledger/lock.rs) 第 5–13、37–56、67–119 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §5）。
- **锁释放**：正常 `drop` 从进程内登记移除并 `unlock`；进程崩溃/退出时由操作系统释放文件锁；锁文件本身保留以避免 unlink 竞争，残留的空锁文件不会阻塞下次打开（见 [lock.rs](crates/core/dao-core/src/ledger/lock.rs) 第 122–132 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §5.2）。**不要手工删除 `.dao-ledger.writer.lock` 来“解锁”**；若返回 `LEDGER_WRITER_LOCKED`，先找到并关闭持锁进程。
- **SQLite 层串行化**：`Ledger` 持有单个 `rusqlite::Connection`；写 API 需要 `&mut self`，在 Rust 类型层串行化；每个写事务使用 `BEGIN IMMEDIATE`，失败则 `ROLLBACK`。`SQLITE_BUSY`/`SQLITE_LOCKED` 先由 `busy_timeout`（默认 5000 ms）等待，再按默认 3 次、100 ms 退避重试，重试耗尽映射为 `MEMORY_CONFLICT`（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 28–33、661–711 行；[error.rs](crates/core/dao-core/src/ledger/error.rs) 第 254–259 行；[ledger-format.md](docs/rust-rewrite/ledger-format.md) §4.2）。
- **支持的并发模型是单写者**：同一账本目录只支持一个活动 `Ledger` 实例；未提供多进程并发写协调、读写锁或外部读者协议。内存账本不取目录锁、互不冲突（见 [lock.rs](crates/core/dao-core/src/ledger/lock.rs) 第 67–77 行、[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §5.2）。
- **锁的边界**：Linux 文件锁为建议性锁，不阻止不配合该协议的进程直接读写数据库文件；拥有目录写权限的本地攻击者可以绕过或删除未受保护的文件。这是本地信任模型的一部分。

## 7. 崩溃恢复、损坏处理与备份

### 7.1 事务崩溃恢复

- 未提交事务在进程退出后由 SQLite WAL 恢复回滚，不会留下半提交的 root/revision；已提交数据保持可用。仓库测试通过子进程在 `BEGIN IMMEDIATE` 中写入后直接退出、重开账本验证回滚与已提交数据存活（见 [ledger-format.md](docs/rust-rewrite/ledger-format.md) §4.2；[ledger_concurrency.rs](crates/core/dao-core/tests/ledger_concurrency.rs) 第 130–203 行）。
- 写者进程崩溃后，目录锁由操作系统释放；锁文件可残留，重新 `Ledger::open` 可成功并恢复数据（见 [ledger_writer_lock.rs](crates/core/dao-core/tests/ledger_writer_lock.rs) 第 121–168 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §5.2）。
- SQLite 负责管理 `-wal`/`-shm` 文件的恢复与 checkpoint；账本代码不手工写这些文件。**不要在写者进程仍持锁时手工删除 `-wal`/`-shm`**；如需备份或排障，先停止写者并整体复制/使用 SQLite 一致性备份。
- **断电/OS 崩溃的持久性风险**：当前使用 `synchronous = NORMAL` 与 WAL。按 SQLite 的持久性语义，应用进程崩溃通常可恢复，但操作系统崩溃或断电时，最近已提交事务可能被回滚（按 SQLite 设计数据库应保持一致，不应损坏）。本项目未把“断电不丢已提交事务”作为保证；对强持久性有要求时，请使用备份、UPS 与部署侧评估，并留意当前 `LedgerOptions` 不暴露 `synchronous` 配置（见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 83–101、548–558 行）。

### 7.2 损坏、版本不匹配与隔离

- 打开时执行 `PRAGMA quick_check(1)`；失败返回 `MEMORY_STORE_QUARANTINED`（[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 559–567 行）。
- 若存在 `ledger_meta` 但版本不匹配、`PRAGMA user_version` 非 0/1、或缺失必需表；或者数据库非空但没有 `ledger_meta`（例如指向了非账本 SQLite 文件），都会拒绝打开：版本/非账本库返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED`，缺表返回 `MEMORY_STORE_QUARANTINED`，**不会把非账本库当新库接管或自动覆盖**（[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 593–640 行；[ledger-format.md](docs/rust-rewrite/ledger-format.md) §2.1、§3.3）。
- 持久化记录的 JSON 无法解析、字段越界、嵌套枚举非法、head 悬空或 revision 链缺失/成环等，读取时返回 `MEMORY_STORE_QUARANTINED`，不静默跳过、不返回空记录、不自动修复（[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 153–190、386 行；[ledger-format.md](docs/rust-rewrite/ledger-format.md) §3.3）。
- **损坏或版本不匹配时**：停止写入并保留完整目录副本（含 `-wal`/`-shm`），从可信备份恢复；不要删除、改名或强制初始化原文件来“修复”，否则可能丢失可恢复数据。旧格式账本不在原地读取；一次性迁移由 T-I13 迁移工具承担（见 T-I13 `docs/rust-rewrite/migration.md` §7、§9，且不会自动 purge）；无自动修复工具。

## 8. 擦除（mark/rollback/purge）与不可逆语义

> **关键区分：「已擦除」≠「已物理删除」。** Phase 1（`apply_erasure` / `mark_erasure`）只写入无正文擦除规则（`mark_erasure` 另将 root 标记 `deleted`、写 `marked` 回执），**保留全部 revision 正文与 alias 行**；读取路径按规则隐藏（memory/scope 规则返回 `MEMORY_NOT_FOUND`，source 规则由 `check_source_erasure` 命中），但正文仍存于 `revisions` 表。只有 Phase 2 `purge_erasure` 才在单事务内物理删除原 revision 链、写入无正文 tombstone、级联删除孤儿 alias，且不可恢复（[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 1567–1583、851–879 行；[erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 99–216、304–350 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1）。

- **Phase 1 `apply_erasure` / `mark_erasure`**：`apply_erasure` 只持久化无正文规则（[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 1567–1583 行）；`mark_erasure` 将 root 标记为 `deleted` 并记录 `erasureReceipt`（`state="marked"`），但**保留全部 revision 正文与 aliases**，读取/历史/后续提交立即被擦除门隐藏或拒绝（[erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 99–216 行；[store.rs](crates/core/dao-core/src/ledger/store.rs) 第 851–879 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1）。
- **Phase 1.5 `rollback_erasure_mark`**：仅用于尚未 purge 的 `marked` 状态；恢复原状态/回执并删除对应 memory 规则。未标记、非 `marked` 回执或已 purge 时返回 `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` 或 `LEDGER_PURGE_ALREADY_COMPLETED`（[erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 223–302 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1、§3.4）。
- **Phase 2 `purge_erasure`**：对 `deleted` 的 root 在单事务内物理删除原 revision 链，并级联删除不再被任何存活 root 覆盖的 facet 级/主题级 alias；随后写入一条无正文 tombstone revision（`revisionId` 以 `__ledger_purged__/` 开头，`subjectId`/`facetId` 为 `"erased"`，正文为空文本，`sourceRefs=["erasure:purged"]`，`contentHash="sha256:purged"`），更新 root 的 `headRevisionId` 与 `receipt state="purged"`（[erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 304–350、448–469、496–537 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1）。
- **不可逆**：purge 后**不能回滚、不能重复 purge、不能重新 mark 同一记忆**；重复操作返回 `LEDGER_PURGE_ALREADY_COMPLETED`（[erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 340–346 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1、§3.4）。purge 失败（如级联删除失败）整事务回滚并返回 `MEMORY_PURGE_INCOMPLETE`，状态保持可重试的 `marked`。
- **purge 前仍含明文的副本与产物**：在执行 `purge_erasure` 之前，已擦除（仅隐藏）的记录正文仍可能以明文存在于：热账本 `revisions` 表（`read_memory` 仅隐藏读取，不删除正文，见 [store.rs](crates/core/dao-core/src/ledger/store.rs) 第 851–879 行）；账本备份与文件系统/云快照、同步副本（§4.1、§7）；迁移产物的 `legacy-preserved/`（字节级原样保留，见 T-I13 `docs/rust-rewrite/migration.md` §5、§9）；迁移 `export` 反向导出的旧格式 JSON（`ledger/ledger.json` 等）与其 `cold.sqlite`（T-I13 `migration.md` §7、§9）；以及冷索引 `documents`/评审/水位（§15.2）。
- **迁移工具的明文读写与产物**：`dao-migrate migrate` 以只读方式加载旧库/旧冷库/旧 JSON 转储（含明文正文与已擦除记录正文；旧冷库以 SQLite `READ_ONLY` 打开，见 [legacy.rs](crates/core/dao-core/src/migration/legacy.rs) 第 4–6、1176–1179 行），在 `--confirm` 后写新账本 `ledger.sqlite`/新冷库 `cold.sqlite`（staging 后原子提交），并生成 `migration-manifest.json` 与默认 `<target>.backup` 备份目录（消费文件复制 + `backup-manifest.json`；见 [engine.rs](crates/core/dao-core/src/migration/engine.rs) 第 26–32、41–42、514–519 行；T-I13 `migration.md` §4、§7、§9）。`dao-migrate export --confirm` 反向导出旧格式 JSON（`ledger/ledger.json`、`erasure/*.json`、`outbox/*.json` 等）、辅助文件与 `cold.sqlite`（[engine.rs](crates/core/dao-core/src/migration/engine.rs) 第 1358–1382 行；`migration.md` §7、§9）。
- **`legacy-preserved/` 原样保留**：旧工作记忆文档/摘要、`vector-index.json`、`alias-vector.json`、`usage-counter.json`、`p2.json`、`agent-state.json`、`forgetting-proposals.json` 等在新 schema 无目标表，迁移按字节原样保留到目标 `legacy-preserved/` 并在 manifest 记录字节数/SHA-256（[engine.rs](crates/core/dao-core/src/migration/engine.rs) 第 29、621 行；T-I13 `migration.md` §4、§5、§9 第 4 条）；它们仍是明文，不因后续 `purge_erasure` 自动清理。
- **迁移/导出/备份敏感处理要求**：迁移产生的 `ledger.sqlite`、`cold.sqlite`、`migration-manifest.json`、备份目录、`legacy-preserved/`、`export` 旧格式 JSON/冷库以及迁移工具 stdout/stderr 诊断均按敏感数据处理（访问控制、卷级加密、不落入非受信备份或日志、按保留策略安全删除/轮换）；`purge_erasure` 只清理活动新账本，不会清理旧源、备份、`legacy-preserved/` 或 `export` 产物，需分别清理/重建并按 §12 管理风险。
- **迁移工具不会自动 purge**：T-I13 迁移只迁移 `erasure_rules` 与数据行（先写规则、后写其它表，读接口隐藏），**不会自动调用 `mark_erasure`/`purge_erasure`**；若旧输入此前已完成 purge，则迁移物只有无正文 tombstone、无明文；否则迁移后（purge 前）隐藏记录正文在新账本、备份目录、`legacy-preserved/` 与 `export` 产物（旧格式 JSON/冷库）中仍为明文（依据 T-I13 `docs/rust-rewrite/migration.md` §9 第 2 条 F-03、§7、§5）。需要物理删除时，应在迁移后按 T-I22 契约对相应 root 执行 `mark_erasure`（必要时）+ `purge_erasure`，并确认原 revision id 不可查、`read_memory` 为 `MEMORY_NOT_FOUND`（见 §8 上文与 T-I13 `migration.md` §9）。
- **迁移/导出/备份敏感数据处理**：迁移产物、备份目录、`legacy-preserved/`、`export` 反向导出的旧格式 JSON 与冷库，以及任何包含已擦除/隐藏记录的日志或夹具，均应按敏感数据处理（访问控制、卷级加密、避免落入非受信备份或日志、按保留策略安全删除与轮换）；不要把“已擦除”等同于“这些副本已清除或已脱敏”。
- **保留的元数据**：purge 后 root 身份行仍保留（`status=deleted`，仍占 `maxRoots` 容量），一条无正文 tombstone 占 1 条 revision 容量，擦除规则（若存在）与回执仍保留；aliases 的容量槽位释放（[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.1、§3.3）。
- **purge 的边界**：它只作用于当前账本数据库中的正文与共享 alias 表。以下内容**不会被账本 purge 清除**：
  - 历史备份、文件系统/云快照、同步副本、导出的日志或测试夹具；
  - SQLite WAL/SHM、数据库空闲页（freelist）、磁盘/SSD 残留块与文件系统日志；
  - 冷索引（已实现，见 T-I12 与 §15）：独立冷库文件（SQLite 三表）不在热账本六表内，热账本 purge 不会清理冷库中的文档/评审/水位或 `-wal`/`-shm`；其他未纳入本账本的索引（如别名向量索引）由上层处理（见 [ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §4.1、§11.2）；
  - `facet_schemas` 共享定义表不会被 purge 删除（见 [ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §4.1）。
- 因此，**purge 不等于“不可恢复的物理介质擦除”**；如需对抗取证级恢复，必须结合全盘/卷加密、密钥销毁、备份轮换与存储介质退役流程。
- `retentionClass`/`expiresAt` 不阻止显式 purge；当前不实现自动 TTL 清理或保留期扫描（[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.3）。

## 9. 多用户与多租户隔离边界

- 账本在 API 层用逻辑 `Scope` 三元组 `tenantId` / `workspaceId` / `ownerId` 作为隔离标识（[model.rs](crates/core/dao-core/src/ledger/model.rs) 第 277–299 行）。`roots` 主键和 `aliases` 主键包含这三个字段（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 84–96、136–155 行）；当目标记忆存在于其他 scope 时，mark/rollback/purge 等操作返回 `MEMORY_SCOPE_DENIED`（如 [erasure.rs](crates/core/dao-core/src/ledger/erasure.rs) 第 230–242、323–338 行；[ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §3.4）。
- **这是逻辑隔离，不是安全隔离**：所有租户共用同一个 SQLite 文件与同一进程；`revisions` 以 `revisionId` 为主键、只带 `memoryId`（[schema.rs](crates/core/dao-core/src/ledger/schema.rs) 第 39–82 行），`ingest` 只含 `tenantId`（第 98–113 行），`erasure_rules` 主键为 `(targetType, targetId)`（第 115–122 行），`facet_schemas` 主键为 `(objectType, facetId, version)`（第 124–134 行）；这些表没有按租户做物理分区或加密隔离。
- 任何能读取账本文件或调用库接口的主体都能看到全部数据；账本本身不验证调用者身份，只做 scope 参数匹配。宿主必须负责认证调用者、把正确的 scope 绑定到每个请求，并防止跨租户调用。
- **推荐**：一个账本文件只属于一个 OS 信任边界/用户/租户；多用户或多租户场景使用独立账本文件、独立 OS 账户/容器与独立目录权限，不要在同一账本上承载互相不信任的租户。当前没有多租户加固、行级权限或密钥隔离能力。

## 10. 日志、错误信息与脱敏

- 当前 Rust 代码**没有实现审计日志、访问日志或自动脱敏管道**，也没有引入日志框架；只返回 `LedgerError`。
- 错误对象区分稳定错误码与诊断详情：`code()` 是稳定枚举（如 `MEMORY_CONFLICT`、`LEDGER_WRITER_LOCKED`），`detail()` 仅用于诊断，不得用于分支判断；`Display` 输出包含错误码与详情（[error.rs](crates/core/dao-core/src/ledger/error.rs) 第 327–350 行）。
- 诊断详情可能包含本地文件系统路径、`memoryId`、规则 ID 或底层 SQLite 错误文本（例如锁文件路径，见 [lock.rs](crates/core/dao-core/src/ledger/lock.rs) 第 85–102 行）。宿主记录日志时应：
  1. 优先记录稳定错误码与非敏感关联 ID，不原样记录 `detail()`；
  2. 对路径、用户名、`memoryId`、别名文本等做遮蔽或哈希；
  3. 永不记录记忆正文（`value`、`evidenceSnapshot`、`sourceRefs`、`candidates`、`aliases` 等）、擦除原因原文或凭据；
  4. 工单/漏洞报告只使用合成数据或脱敏样本。
- 若合规场景需要可审计操作日志，当前账本不提供；需由宿主在受控日志系统中另外实现，并自行承担脱敏与留存策略。

## 11. 已知未实现项与局限

以下均为当前快照的**未实现或未验证事项，不构成本文件的未来承诺、时间表或交付保证**：

- 无静态加密、无字段级加密、无密钥管理/轮换/硬件密钥集成；无 SQLCipher。
- 账本库本身无身份认证、授权、租户管理员或访问控制；无远程 TLS、公网监听或远程同步；本地 sidecar（T-I17）仅 Unix socket/127.0.0.1 回环 + 一次性令牌（无 TLS/无跨用户强认证，见 [sidecar-ipc.md](docs/rust-rewrite/sidecar-ipc.md) §3.3），standalone（T-I18）为本地 CLI；工具/MCP 已由 T-I24/T-I25 实现，不改变本地明文与无静态加密边界（见 [tools-registry.md](docs/rust-rewrite/tools-registry.md) §1、[mcp-tools.md](docs/rust-rewrite/mcp-tools.md) §1）。
- 无旧格式原地读取；旧格式一次性迁移由 T-I13 迁移工具承担（不自动 purge）；无自动修复工具；版本不匹配一律拒绝。
- 无只读打开模式；打开文件型账本会获取写锁并配置 WAL。
- 无自动 TTL/保留期清理；无自动安全擦除或备份清理。
- 无审计日志、无自动日志脱敏、无防篡改审计链。
- 无多租户物理隔离或加密隔离；单文件承载所有 scope 的明文。
- 无针对恶意本地进程、内存抓取、侧信道、调试器或物理攻击的防护；未做内存清零（zeroization）。
- Windows x64 已按 CI（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success）与 [napi-integration.md](docs/rust-rewrite/napi-integration.md) §5（2026-12-22）记录完成构建/测试验证，但仍未做独立第三方安全审计；macOS 链接/实机运行与 Linux 实机 N-API 启动未闭环（见 `napi-integration.md` §5.5）；网络文件系统/同步盘/杀软并发未验证；跨平台锁与路径风险见 [ledger-lifecycle.md](docs/rust-rewrite/ledger-lifecycle.md) §6。
- 冷索引已实现（见 T-I12 与 §15），但其物理清理不在热账本内：冷库文档/评审/水位需按 §15 的边界处理；其他向量索引/别名向量索引不在当前六表账本范围内。
- 未进行独立第三方安全审计或渗透测试；`cargo-audit` / `cargo-deny` 仅为交付时点的依赖公告与策略检查快照，不等于未来无漏洞；依赖许可证清单状态仍待用户最终确认（见 [workspace-skeleton.md](docs/rust-rewrite/workspace-skeleton.md) §5、§6、§11）。
- 所有 Rust crate 根部（当前 10 个成员：`dao-core`、`dao-config`、`dao-memory`、`dao-substrate`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-ui-host`、`dao-napi`、`dao-standalone`、`dao-migrate`）启用 `#![forbid(unsafe_code)]` 且 `unsafe` token 扫描为 0（[dao-core/src/lib.rs](crates/core/dao-core/src/lib.rs) 第 10 行、[dao-ui-host/src/lib.rs](crates/adapters/dao-ui-host/src/lib.rs) 第 9 行、[dao-config/src/lib.rs](crates/core/dao-config/src/lib.rs) 第 12 行、[dao-memory/src/lib.rs](crates/core/dao-memory/src/lib.rs) 第 19 行、[dao-substrate/src/lib.rs](crates/core/dao-substrate/src/lib.rs) 第 14 行、[dao-napi/src/lib.rs](crates/adapters/dao-napi/src/lib.rs) 第 8 行、[dao-migrate/src/main.rs](crates/bins/dao-migrate/src/main.rs) 第 16 行、[check-unsafe.sh](scripts/check-unsafe.sh) 第 25、40–50 行），但这不替代对第三方依赖、平台与部署环境的审计。

## 12. 已知风险清单与用户可执行缓解步骤

| # | 已知风险 | 可能影响 | 用户可执行缓解步骤 |
|---:|---|---|---|
| 1 | 账本、WAL/SHM、备份均为明文落盘 | 本机其他用户、磁盘失窃或备份泄露导致记忆内容暴露 | 启用全盘/卷加密；专用非特权账户；`umask 077`、目录 `0700`/文件 `0600`；不要把账本放共享/同步目录 |
| 2 | 无认证/授权，库不校验调用者身份 | 能调用库或读文件者可访问全部 scope 数据 | 单账本单信任边界；由宿主要求正确 scope 并做访问控制；用 OS 账户/容器隔离不同用户或租户 |
| 3 | 同机同用户恶意进程可绕过建议性文件锁或直接读文件 | 数据篡改、旁路读写或泄露 | 不要把不可信进程与账本放在同一 OS 用户/容器；限制目录权限与进程能力；敏感环境使用独立主机或强沙箱 |
| 4 | `purge` 只清理活动库，不清理备份/WAL/freelist/快照/SSD 残留 | 已擦除内容仍可从旧副本或介质恢复 | 结合全盘加密与密钥管理；purge 后轮换/销毁旧备份；按介质退役流程销毁磁盘；不要仅依赖 purge 满足“彻底删除” |
| 5 | `synchronous=NORMAL` + WAL 在 OS 崩溃/断电时可能回滚最近提交 | 最近写入丢失（数据库一般保持一致） | 定期一致性备份；关键场景配 UPS；重要写入后做业务确认/校验；评估部署侧持久性要求 |
| 6 | SQLite 文件损坏、截断、恶意构造或版本不匹配 | 打开失败或返回 `MEMORY_STORE_QUARANTINED`，无法继续读写 | 保留损坏现场（含 `-wal`/`-shm`）；从可信备份恢复；不要强制初始化或删除原文件；升级前先备份 |
| 7 | 网络盘/NFS/SMB、云同步、杀软扫描与锁/WAL 交互未验证 | 锁失效、WAL 冲突、打开失败或数据损坏 | 只在本地文件系统运行；禁用对账本目录的实时同步/扫描；不要把账本放网络共享 |
| 8 | Windows x64 已由 CI（2026-12-23 main run `51211404603`，两 runner 与 Dependency budget 均 success）与 2026-12-22 本机记录（`napi-integration.md` §5）覆盖构建/测试，但未独立安全审计（大小写、长路径、强制锁、WAL 共享） | Windows 上出现打开/锁/恢复异常或路径歧义 | 生产使用前仍需按自身环境实测并做安全评估；避免 >260 字符路径、混合大小写和 UNC 路径；未审计前不视为安全等价保证 |
| 9 | 错误详情可能含路径/`memoryId`，且无自动脱敏/审计日志 | 日志泄露本机路径、标识或业务信息 | 只记录稳定错误码；对路径/ID 做遮蔽；禁止记录正文与凭据；自定义审计日志时落实脱敏与访问控制 |
| 10 | 依赖、工具链与供应链风险；许可证清单待确认 | 依赖漏洞或许可证不合规 | 固定工具链和 `Cargo.lock`；运行仓库校验脚本（依赖预算、unsafe、`cargo deny`、`cargo audit`）；升级前复核公告与许可证清单；只从受信源构建 |
| 11 | 版本不兼容的旧账本或误指向非账本数据库 | 打开被拒绝（`LEDGER_FORMAT_VERSION_UNSUPPORTED`），误操作可能覆盖新路径 | 核对路径与库版本；不要用新版本直接指向旧库；迁移前备份并在隔离目录验证（迁移工具见 T-I13；无自动修复工具） |
| 12 | 单写者限制与并发冲突（`LEDGER_WRITER_LOCKED`、`MEMORY_CONFLICT`） | 第二实例被拒绝或写入冲突失败 | 确保每目录仅一个写者；遇锁先关闭持锁进程，不删除锁文件；冲突按错误码重试/上报，不并发直连数据库 |

## 13. 许可、责任与声明

- 本项目自有代码按 MIT License 发布，全文见 [LICENSE](LICENSE)。MIT 许可**仅在版权层面**免除担保与责任，不保证安全性、适用性、无漏洞或数据不丢失；使用、部署与数据管理风险由使用者自行承担。
- 第三方依赖与派生内容适用其各自许可证与声明；许可证清单与审计状态以仓库 `deny.toml`、校验脚本和交付文档为准（当前仍标注待用户最终确认）。项目不主张任何官方背书或认证。
- 本文件是当前实现的事实说明与使用建议，不是对未来功能的承诺；实现变更后应同步复核并更新本文件。

## 14. 安全事实与证据索引

以下对应关系以当前仓库快照为准；源码行号基于链 T-I10→I11→I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-I20 及 2026-12-21 N-API 适配层（当前 10 成员）；§14 覆盖当前链全部 10 个成员 crate 根（`dao-core`、`dao-config`、`dao-memory`、`dao-substrate`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-ui-host`、`dao-napi`、`dao-standalone`、`dao-migrate`）及其职责证据。

| 安全事实 | 源码证据（文件:行） | 交付/文档证据 |
|---|---|---|
| 账本为单库七表（`ledger_meta` + 六表），`formatVersion=1`、`domainVersion=12` | `crates/core/dao-core/src/ledger/schema.rs:13-28`、`:32-155` | `docs/rust-rewrite/ledger-format.md` §2.1、§3.1 |
| 文件型账本路径由调用方传入，父目录自动创建；内存库不落盘 | `crates/core/dao-core/src/ledger/store.rs:443-484` | 本文件 §4.1；T-I11 `ledger-format.md` §8.2 |
| WAL、`synchronous=NORMAL`、`busy_timeout=5000`、`foreign_keys=ON`；新库写 `user_version=1`，打开接受 0/1 | `crates/core/dao-core/src/ledger/store.rs:28-33`、`:548-569`、`:593-652` | `docs/rust-rewrite/ledger-format.md` §4.1 |
| `quick_check` 失败即隔离；版本不匹配/非账本库拒绝打开 | `crates/core/dao-core/src/ledger/store.rs:559-567`、`:593-640` | `docs/rust-rewrite/ledger-format.md` §2.1、§3.3、§5.2 |
| 无静态加密/密钥管理；默认构建直接依赖仅 `rusqlite`/`serde_json`/`unicode-normalization`，`embedding` 可选 feature 的 rustls 仅传输层 TLS | `crates/core/dao-core/Cargo.toml:12-15`；`crates/core/dao-memory/Cargo.toml:13-29`；`crates/core/dao-core/src/ledger/store.rs:548-569`（无 `PRAGMA key`/加密配置） | 本文件 §4.3；T-I10/T-I11 `workspace-skeleton.md` §5.2；`docs/rust-rewrite/vectors-embedding.md` §2、§5 |
| 写事务 `BEGIN IMMEDIATE`、单连接 `&mut self`、busy 重试耗尽映射 `MEMORY_CONFLICT` | `crates/core/dao-core/src/ledger/store.rs:661-711`、`crates/core/dao-core/src/ledger/store.rs:168-190`；`crates/core/dao-core/src/ledger/error.rs:254-259` | `docs/rust-rewrite/ledger-format.md` §4.2 |
| 未提交事务崩溃后回滚；已提交数据存活 | `crates/core/dao-core/tests/ledger_concurrency.rs:130-203` | `docs/rust-rewrite/ledger-format.md` §4.2；T-I11 `evidence/cargo-test.log` 【外部历史】 |
| 目录级写者锁 `.dao-ledger.writer.lock`，第二写者立即 `LEDGER_WRITER_LOCKED`，崩溃由 OS 释放、锁文件保留 | `crates/core/dao-core/src/ledger/lock.rs:5-13`、`crates/core/dao-core/src/ledger/lock.rs:37-56`、`crates/core/dao-core/src/ledger/lock.rs:67-119`、`crates/core/dao-core/src/ledger/lock.rs:122-132`；`crates/core/dao-core/src/ledger/store.rs:454` | `docs/rust-rewrite/ledger-lifecycle.md` §5.1、§5.2；`crates/core/dao-core/tests/ledger_writer_lock.rs:121-168` |
| 擦除 mark/rollback 阶段与错误码 | `crates/core/dao-core/src/ledger/erasure.rs:223-302`；`crates/core/dao-core/src/ledger/error.rs:304-320` | `docs/rust-rewrite/ledger-lifecycle.md` §3.1、§3.4 |
| purge 物理删除原 revision、级联删除孤儿 alias、写入无正文 tombstone；不可逆/不可重复 | `crates/core/dao-core/src/ledger/erasure.rs:304-350`、`crates/core/dao-core/src/ledger/erasure.rs:448-469`、`crates/core/dao-core/src/ledger/erasure.rs:496-537`；`crates/core/dao-core/src/ledger/error.rs:42-51` | `docs/rust-rewrite/ledger-lifecycle.md` §3.1、§3.3、§4.1 |
| 逻辑 scope 三元组与 `MEMORY_SCOPE_DENIED`；各表承载范围 | `crates/core/dao-core/src/ledger/model.rs:277-299`；`crates/core/dao-core/src/ledger/schema.rs:39-155`；`crates/core/dao-core/src/ledger/erasure.rs:230-242`、`crates/core/dao-core/src/ledger/erasure.rs:323-338` | `docs/rust-rewrite/ledger-lifecycle.md` §3.4；本文件 §9 |
| 错误码/诊断详情分离；详情可含路径与 ID；无审计日志实现 | `crates/core/dao-core/src/ledger/error.rs:327-350`；`crates/core/dao-core/src/ledger/lock.rs:84-102` | 本文件 §10 |
| 记忆核心、向量/embedding 与工具/MCP crate `dao-memory`（T-I14/T-I23/T-I24/T-I25：唤醒/召回、别名与去重、工作记忆与摘要、12 工具注册/处理器、MCP 六工具、向量索引/别名向量、embedding 抽象与语义唤醒） | `crates/core/dao-memory/src/lib.rs:4-19`、`:21-58` | `docs/rust-rewrite/memory-core.md` §1、§2；`docs/rust-rewrite/vectors-embedding.md` §2、§5；`docs/rust-rewrite/tools-registry.md` §1、§2；`docs/rust-rewrite/mcp-tools.md` §1、§2 |
| 基底与遗忘/AgentState crate `dao-substrate`（T-I15：纯函数 Frame/四维深度、写门、闭合判定、遗忘规划、AgentState open loops 原子持久化与 agent 模式驱动） | `crates/core/dao-substrate/src/lib.rs:4-22` | `docs/rust-rewrite/substrate-p2-forgetting.md` §1、§2、§3 |
| 一次性迁移 CLI `dao-migrate`（T-I13：`migrate/verify/rollback/export/status`；默认 dry-run，显式 `--confirm` 才写盘） | `crates/bins/dao-migrate/src/main.rs:4-16` | `docs/rust-rewrite/migration.md` §2、§6、§10 |
| 迁移库 `dao-core::migration`（T-I13：旧库只读加载、新账本/冷库 staging 写入、备份、校验/回滚、反向导出与 `legacy-preserved/` 原样保留） | `crates/core/dao-core/src/migration/mod.rs:4-24`；`crates/core/dao-core/src/migration/engine.rs:26-32`、`:514-519`；`crates/core/dao-core/src/migration/legacy.rs:4-6` | `docs/rust-rewrite/migration.md` §2、§4、§7、§9 第 2 条 |
| 配置体系 crate `dao-config`（统一配置文档与严格 JSON、v0→v1 迁移、策略预设、embedding 解析与凭据脱敏、persona/工具/skill 配置、扩展点契约与注册表） | `crates/core/dao-config/src/lib.rs:4-12` | `docs/rust-rewrite/config-extensions.md` §1、§2、§3、§5–§7 |
| 全部 10 个成员 crate 根 `#![forbid(unsafe_code)]` 与 unsafe token 门禁 | `crates/core/dao-core/src/lib.rs:10`；`crates/core/dao-config/src/lib.rs:12`；`crates/core/dao-memory/src/lib.rs:19`；`crates/core/dao-substrate/src/lib.rs:14`；`crates/adapters/dao-ipc-protocol/src/lib.rs:13`；`crates/adapters/dao-plugin-sidecar/src/lib.rs:9`；`crates/adapters/dao-ui-host/src/lib.rs:9`；`crates/adapters/dao-napi/src/lib.rs:8`；`crates/bins/dao-standalone/src/main.rs:5`；`crates/bins/dao-migrate/src/main.rs:16`；`scripts/check-unsafe.sh:25`、`:40-50` | T-I10/T-I11 `workspace-skeleton.md` §8；T-I22 `ledger-lifecycle.md` §8；`docs/rust-rewrite/config-extensions.md` §1；`memory-core.md` §1；`substrate-p2-forgetting.md` §1；`migration.md` §1；`sidecar-ipc.md` §8；`napi-integration.md` §1 |
| 依赖预算、SPDX/许可证与审计门禁；CI 含 `linux-x64`（第 11 行起）与 `windows-x64`（第 85 行起）；Windows x64 已由 CI（2026-12-23 main run `51211404603`，两 runner 与 Dependency budget 均 success）与 `napi-integration.md` §5 记录覆盖（未独立安全审计） | `.github/workflows/ci.yml`；`scripts/check-deps.py`；`scripts/verify.sh` | `docs/rust-rewrite/workspace-skeleton.md` §5、§6、§7、§8；`docs/rust-rewrite/ledger-lifecycle.md` §6；`docs/rust-rewrite/napi-integration.md` §5 |
| 本地适配/执行层：sidecar 本地 UDS（主用，0700/0600）与 127.0.0.1 回环 TCP 回退 + 一次性令牌（无 TLS/公网监听）；standalone 本地 CLI；工具/MCP 已实现（T-I24/T-I25） | `crates/adapters/dao-plugin-sidecar/src/main.rs:4-8`、`crates/adapters/dao-plugin-sidecar/src/transport.rs:26-58`、`crates/adapters/dao-plugin-sidecar/src/auth.rs:4-11`、`crates/adapters/dao-ipc-protocol/src/lib.rs:4-13`、`crates/bins/dao-standalone/src/main.rs:3-18` | `docs/rust-rewrite/sidecar-ipc.md` §3、§3.3、§4.6；`standalone.md` §2、§3；`tools-registry.md` §1；`mcp-tools.md` §1 |
| 冷索引（已实现，见 T-I12）：独立明文 SQLite 三表、WAL、无静态加密、无目录级写者锁、擦除重查过滤、损坏降级 | 见 §15；`crates/core/dao-core/src/cold/sqlite_store.rs:27-31`、`:163-203`；`crates/core/dao-core/src/cold/service.rs:557-589`；`crates/core/dao-core/tests/cold_store_fixtures.rs:391-445` | `docs/rust-rewrite/cold-index.md` §1.1、§5、§8 第 6 条 |
| 两阶段擦除：已擦除≠物理删除；迁移不自动 purge，备份/`legacy-preserved/`/`export`/冷库残留明文按敏感数据处理 | `crates/core/dao-core/src/ledger/store.rs:1567-1583`、`crates/core/dao-core/src/ledger/store.rs:851-879`、`crates/core/dao-core/src/ledger/erasure.rs:99-216`、`crates/core/dao-core/src/ledger/erasure.rs:304-350` | T-I13 `docs/rust-rewrite/migration.md` §5、§7、§9 第 2 条（F-03）；`docs/rust-rewrite/ledger-lifecycle.md` §3.1 |
| MIT 许可与不担保声明 | `LICENSE:1-22` | 本文件 §2、§13 |
## 15. 冷索引（T-I12）安全披露

冷检索索引已在当前链中实现，代码位于 `crates/core/dao-core/src/cold/`（14 个源文件），说明见 [cold-index.md](docs/rust-rewrite/cold-index.md)。以下为冷索引的安全面事实，与热账本并列，不替代 §4–§10 的热账本说明。

### 15.1 冷库落盘、格式与加密

- 冷库是独立于热账本的 SQLite 文件，固定三张表 `documents`、`reviews`、`state`，值列均为 JSON 文本；不是热账本六表的一部分（见 [sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 5–11、27–31 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §1.1 第 1 条）。
- 冷库路径由 `ColdConfig.path` 必填配置指定，当前代码没有固定默认路径；文件型打开时自动创建父目录（见 [config.rs](crates/core/dao-core/src/cold/config.rs) 第 128–137 行；[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 167–179 行）。文件型库设置 `journal_mode=WAL`、`mmap_size=256MiB`、`synchronous=NORMAL`、`busy_timeout=5000`（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 22–25、163–203 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §1.1 第 1 条），因此还会出现 `<cold-path>-wal`、`<cold-path>-shm`（由 SQLite 管理）。
- **明文 SQLite、无静态加密**：`documents` 的 `text` 最多 512 字符（UTF-16 口径；来自 subject/facet 标签、值、active 别名、变更原因或 Session 事件文本的清洗片段）及范围/记忆/来源引用等元数据（[documents.rs](crates/core/dao-core/src/cold/documents.rs) 第 8–19、141–180、219–226 行；[contracts.rs](crates/core/dao-core/src/cold/contracts.rs) 第 215–244 行）；`reviews` 保存评审队列记录（[contracts.rs](crates/core/dao-core/src/cold/contracts.rs) 第 410–421 行）；`state` 保存对账水位与计数（[contracts.rs](crates/core/dao-core/src/cold/contracts.rs) 第 507–516 行）。三表值列均为 JSON 明文，代码未启用 SQLCipher、未执行 `PRAGMA key`、无字段加密或密钥管理（依赖同热账本，无加密组件）。
- **与热库同机落盘的暴露面**：冷块（检索文本、评审记录、水位）与热库通常位于同一主机/同一磁盘/同一备份或同步策略下；任何能读取冷库主文件或 `-wal`/`-shm` 的主体都能获得冷索引中的明文片段与元数据。冷库代码只调用 `create_dir_all` 与 `Connection::open`，不强制设置目录/文件权限或属主（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 163–203 行），应与热账本一并纳入 §5 的专用非特权账户、`umask 077`、目录/文件权限、卷级加密、备份轮换与隔离措施；不要把冷库放在网络共享/同步盘或与其他应用共用的目录。
- **冷库没有目录级写者锁**：`ColdSqliteStore::open` 直接打开 SQLite 连接，不使用热账本的 `WriterLock` 或 `.dao-ledger.writer.lock`（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 163–203 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §8 第 6 条）。同一冷库文件可被同机其他 `ColdService`/进程并发打开；并发控制仅依赖 SQLite 自身锁与 `busy_timeout`（批量写用 `BEGIN IMMEDIATE`，[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 229–261 行），不会像热账本那样对第二个写者立即返回 `LEDGER_WRITER_LOCKED`。写者并发/外部工具直连冷库文件时不在应用层保护范围内。

### 15.2 erasure 对冷索引的生效与限制

- 对记忆文档（`ColdDocType::Memory`）的每次 `search` 命中都会重新查询账本 `check_erasure`；已标记擦除的记忆会被过滤，不会从冷索引返回（[service.rs](crates/core/dao-core/src/cold/service.rs) 第 557–589 行；[ledger_source.rs](crates/core/dao-core/src/cold/ledger_source.rs) 第 142–167、183–188 行；测试 [cold_ledger_integration.rs](crates/core/dao-core/tests/cold_ledger_integration.rs) 第 195–218 行）。`reconcile` 扫描也跳过 `deleted` root 与已擦除 revision。因此擦除后重新查询即时不可见。
- 这是查询/对账时的过滤，不是冷库物理删除：`ColdStorage` trait 没有删除方法（[storage.rs](crates/core/dao-core/src/cold/storage.rs) 第 16–44 行），热账本的 `purge_erasure` 只清理热账本（§8），不会清理冷库；已驻留/持久化的冷库文档文本、评审记录、水位以及 `-wal`/`-shm` 可能继续保留旧明文片段，直到冷库文件整体重建/删除或介质级清理。需要冷索引物理放弃旧数据时，应按部署流程删除/重建冷库并同步轮换备份。
- erasure 过滤仅针对 `ColdDocType::Memory`；`ColdDocType::Session`（Session 事件投影）不按 memory erasure 规则过滤（[service.rs](crates/core/dao-core/src/cold/service.rs) 第 577–589 行）。Session 证据的不可读/不一致降级见 §15.3。

### 15.3 损坏列/表与降级行为

- `documents` 或 `state` 记录损坏（非法 JSON、字段越界或违反契约）时，读取/打开返回 `MEMORY_COLD_INDEX_CORRUPT`，不静默缩小结果；解码在 `decode_document`/`decode_review`/`decode_state` 中显式报错（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 5–11、44–81 行；测试 [cold_store_fixtures.rs](crates/core/dao-core/tests/cold_store_fixtures.rs) 第 391–406 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §5）。`ColdService::try_open` 失败时置 `opened=false` 并把错误详情写入 `status.last_error`（诊断文本可能含路径/键，不应原样写入共享日志）；`openAt=startup` 的启动失败保留到下次搜索重试，`openAt=first-search` 首次搜索重试，`openAt=never` 的搜索/维护/评审操作返回 `MEMORY_COLD_DISABLED` 且不打开存储（[service.rs](crates/core/dao-core/src/cold/service.rs) 第 375–423、933–940 行；[config.rs](crates/core/dao-core/src/cold/config.rs) 第 17–27 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §1.1 第 7 条）。
- **评审表损坏仅影响队列**：打开/搜索不读取 `reviews`，因此 `reviews` 中的非法 JSON/越界记录不会阻止 `search`；队列读取/写入时才返回 `MEMORY_COLD_INDEX_CORRUPT`（测试 [cold_store_fixtures.rs](crates/core/dao-core/tests/cold_store_fixtures.rs) 第 431–445 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §5）。
- **`version-error` 忽略**：冷库不检查 `PRAGMA user_version`，夹具 `user_version=99` 仍成功打开/读取（冷索引是账本投影，无兼容承诺）；[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 163–203 行无版本校验，测试见 [cold_store_fixtures.rs](crates/core/dao-core/tests/cold_store_fixtures.rs) 第 172–203、424–429 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §5。
- **其他文件损坏/截断**：SQLite 打开/读取/写入错误映射为 `MEMORY_COLD_INDEX_STALE`（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 40–42 行；截断文件夹具测试 [cold_store_fixtures.rs](crates/core/dao-core/tests/cold_store_fixtures.rs) 第 408–413 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §5）；0 字节文件视为新库创建三表并触发账本对账重建（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 179–195 行；测试第 415–422 行）。
- **Session 证据不可用**：事件缺失为 `missing`；Session 不可读/观察失败或检索时重读哈希不一致为 `unavailable`（不抛入检索路径，只降级证据状态；[evidence.rs](crates/core/dao-core/src/cold/evidence.rs) 第 411–445 行；[contracts.rs](crates/core/dao-core/src/cold/contracts.rs) 第 619–635 行；[service.rs](crates/core/dao-core/src/cold/service.rs) 第 604–643 行；[cold-index.md](docs/rust-rewrite/cold-index.md) §1.1 第 5 条）。

### 15.4 冷索引用户缓解

- 冷库与热库使用同等级的 OS 账户、目录/文件权限与卷级加密：`ColdConfig.path` 放在专用 `0700` 目录，`umask 077`，冷库主文件及 `-wal`/`-shm` 建议 `0600`；不要放网络共享/同步盘。
- 不要假设热账本的 `purge` 或目录级写者锁覆盖冷库：需要避免同机多写者/外部工具直连冷库；erasure 后若要求冷库物理丢弃旧明文，需重建或删除冷库并同步轮换旧备份。
- 冷库没有只读打开模式：`ColdSqliteStore::open` 会配置 WAL、创建三表并可能写 `-wal`/`-shm`（[sqlite_store.rs](crates/core/dao-core/src/cold/sqlite_store.rs) 第 163–203 行）；需要离线审计时请先停止冷服务并复制文件后离线检查。
- 日志脱敏：`status.last_error` 与 `ColdError.detail` 可能含路径/键/底层 SQLite 错误文本，不应原样写入共享日志，也禁止记录 `documents.text`、评审记录或 Session 证据原文（见 §10）。
