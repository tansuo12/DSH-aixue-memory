# T-V11 独立验证报告：T-I11 SQLite 新格式账本

| 项 | 值 |
|---|---|
| 任务卡 | T-V11 — T-I11 SQLite 新格式账本 的独立验证 |
| 责任角色 | 测试（独立于实现者） |
| 被验证交付物（**当前最终版**） | `/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I11/`（**24 文件 / 462753 字节**；补丁 `T-I11-sqlite-ledger.patch` **358505B / `281d4a48…`**；`ledger-format.md` **43939B / `7e2e997b…`**；`workspace-skeleton.md` **37081B / `8827f527…`**；`FILES.tsv` 2068B / `12847c85…`；`SHA256SUMS.txt` 1980B / `84a4ac44…`） |
| 状态指引（R-02） | **§1–§7 为历史快照**（首轮 / 中间态 / 旧最终版记录，均已被取代，不作现状依据）；**当前最终版以 §8 及 §9（本节，最终收口复核）为准**。已作废旧哈希：补丁 `942c2781…`、`1d941759…`、`68a04ce6…`、`60e9af86…` 及对应文档旧哈希 `3814ca23…`、`e264905f…`、`dea04434…`、`914ee72f…` 等。 |
| 前置输入 | `deliveries/T-I10/`（骨架补丁）、`deliveries/T-B02/`（合成夹具）、`deliveries/T-B01/env-baseline.md` §8 |
| 唯一主交付物 | `verification/T-V11-ledger-verify.md`（本文件） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 执行环境 | 新任务沙箱，Linux x86_64，Debian GNU/Linux 13 (trixie)；开工时 `rustc`/`cargo`/`gcc`/`make` 不在 PATH；按 T-B01 §8 安装 `build-essential` 并启用预置 Rust 工具链后：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`、`gcc (Debian 14.2.0-19) 14.2.0`、`GNU Make 4.4.1`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0` |
| 结论（当前最终版） | **干净 / 通过**（最终收口稿 24 文件 / 462753B；`sha256sum -c` 22/22 OK；测试 22 passed / 0 failed / 1 ignored；R-01/R-03 闭合、R-02 已修头部；0 阻塞；历史 §1–§7 仅供追溯，以 §8 及 §9 为准） |

---

## 1. 结论

**通过。** 本次全部结论均来自验证方在本沙箱独立执行的命令、退出码与独立探针，未引用实现方自述。

1. **取件**：目录 21 文件 / 326826 字节与申报完全一致；`sha256sum -c SHA256SUMS.txt` 19/19 OK（exit 0）；`FILES.tsv` 19 条数据行字节数与 SHA-256 逐项一致；补丁与交付文档哈希分别为 `942c2781c6d93348bc8b68c0fbf77182ebae6d18a7805cc074ee8a8315435201`、`3814ca23a2b92bf66f45f21b00df888cad1cb0c09efbc83ba3c8bbaca009cb0a`，与任务卡申报前缀一致；应用补丁后仓库内 `ledger-format.md` 哈希同为 `3814ca23…`；`evidence/sha256sums-clean.txt` 在其干净工作区 30/30 OK。
2. **干净构建**：空 git 仓库依次 `git apply --check` / `git apply` T-I10 与 T-I11 补丁，4 次退出均为 0（30 个文件）；`cargo check --workspace --all-targets --locked` 退出 0；`cargo test --workspace --locked` 退出 0，**21 passed / 0 failed / 0 ignored**（1+6+11+1+1+1，doc-tests 0）；交付源码无 `#[ignore]`、无 `#[should_panic]`、无 `cfg_attr(..., ignore)`。
3. **格式事实**：实际建库物理表严格为六表 + `ledger_meta`（`aliases`、`erasure_rules`、`facet_schemas`、`ingest`、`ledger_meta`、`revisions`、`roots`），另有唯一索引 `aliases_identity` 与 2 个触发器；`ledger_meta` 为 `(formatVersion=1, domainVersion=12)`，`PRAGMA user_version=1`；独立构造 `formatVersion=2`、`domainVersion=11`、`user_version=2` 均返回稳定码 `LEDGER_FORMAT_VERSION_UNSUPPORTED`，缺表返回 `MEMORY_STORE_QUARANTINED`，非账本库返回 `LEDGER_FORMAT_VERSION_UNSUPPORTED`，0 字节文件可初始化为新账本，`user_version=0` + 合法 `ledger_meta` 可打开；文件型 PRAGMA 实测 `journal_mode=wal`、`synchronous=1`、`busy_timeout=5000`、`foreign_keys=1`、`user_version=1`，与 `ledger-format.md` §2.1/§4.1 一致。
4. **事务与并发**：7 个写 API 均为 `&mut self`，全部经 `with_write_tx`（`BEGIN IMMEDIATE` / `COMMIT` / 失败 `ROLLBACK`）；`commit_revision` 的 root upsert 与 revision insert 在同一事务闭包内。独立探针在 root 已 upsert 后向 `revisions` 注入 `RAISE(ABORT)` 触发器，`commit_revision` 返回错误且 root 保持 generation=1/head=`rev-a-1`、失败 revision 不存在；batch 重复 root 失败后无半写残留。`SQLITE_BUSY` 等待/重试/耗尽返回 `MEMORY_CONFLICT` 的 3 类并发测试通过；崩溃恢复用真实子进程未提交事务实现，独立验证子进程确实执行了 root 与 revision 两次 INSERT 后 `exit(0)`，未提交行在重开后回滚且既有已提交数据完好。
5. **测试真实性**：测试真实读取 T-B02 合成夹具（8 个 v9–v12 natural/boundary 账本、3 个损坏账本、`erasure-boundary`），并通过 4 组夹具变异实验独立证实：改 `domain` 即失败、把合法 revision 文本改成新合法值仍通过（期望值来自夹具而非硬编码）、注入 4097 字符文本按契约报 `MEMORY_INPUT_INVALID`、修复 dangling head 后损坏夹具断言失败。抽取 5 个损坏夹具核对（另附 version-8/13）：`MEMORY_INPUT_INVALID`、`MEMORY_STORE_QUARANTINED` 均在参照本体 `contracts.ts:409,412` 与 T-C01 §6.1（对应 `ledger-format.md` §5.3 第 24/36 号）真实存在；版本不兼容使用新稳定码 `LEDGER_FORMAT_VERSION_UNSUPPORTED`（不在基线 40 内，已单列 U-04）。`aliases` 64 合法 / 65 拒绝 / 最多 4 个（第 5 个拒绝）、alias `text`/`normalized` 256 合法 / 257 拒绝均被测试断言，独立探针亦在 `put_alias` 写入路径复核通过。
6. **错误码范围**：`LedgerErrorCode` 7 个（6 个基线 `MEMORY_*` + 1 个新格式自有码）；`ViolationCode` 18 个写侧码。`ledger-format.md` §5.3 与 T-C01 §6.1 **40/40 码集与顺序完全一致**（6 已实现、34 逐条标为未实现属后续任务）；§5.4 与 T-C01 §6.2 **21/21 拒绝码集与顺序完全一致**（18 已实现、3 读侧守卫逐条标为未实现）；未假装全套实现。
7. **依赖与审计**：独立统计第三方直接运行时依赖 **3**（`rusqlite 0.44.0`、`serde_json 1.0.157`、`unicode-normalization 0.1.25`，≤10）；`check-deps.py` normal 边口径唯一外部传递 **26**（≤60）；`Cargo.lock` 全量 35 包 = 4 工作区 + 31 外部（含 5 个 build-only 包，仍 ≤60）；Linux x64 实际编译 normal 外部包 **16**；无 `tokio`/`sqlx`/`napi`。`foldhash 0.2.0` 的 `Zlib` 已登记于 `deny.toml`（`allow=["MIT","Zlib"]`）与 `workspace-skeleton.md` §5.2/§6，且多处明确标注「许可证清单待用户确认」。独立复跑 `cargo deny check` 退出 0（advisories/bans/licenses/sources 全 ok）；`cargo audit` 退出 0（1663 条 advisory，扫描 35 个 lockfile 包，0 漏洞）。
8. **边界**：`#![forbid(unsafe_code)]` 4/4 crate 根，`unsafe` 记号 0（`check-unsafe.sh` RESULT=PASS）；补丁 15 个 `diff --git` = 10 个新增文件 + 5 个骨架内修改文件（修改型 hunk 已逐项列出），无删除/重命名/二进制/模式变更，未改主仓库根与参照本体；无迁移工具、业务工具、Remote、UI 实现；无密钥、`.env*`、个人数据或未脱敏日志。

---

## 2. 环境准备与版本记录（按 T-B01 §8 独立执行）

新沙箱初始状态：`rustc`/`cargo`/`gcc`/`make` 均不在 PATH（`command not found`）；`/home/trae/.cargo/bin` 与 `/home/trae/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu` 存在。

1. **C 编译链**：备份 `/etc/apt/sources.list.d/debian.sources`，将 `http://mirrors.volces.com/debian` 替换为 `http://deb.debian.org/debian`，以 `sudo -E DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 update/install -y build-essential` 安装成功（exit 0），实测 `gcc (Debian 14.2.0-19) 14.2.0`、`GNU Make 4.4.1`。
2. **Rust 1.100.1**：将 `/home/trae/.cargo/bin` 置于 PATH 并设 `RUSTUP_HOME=/home/trae/.rustup`、`CARGO_HOME=/home/trae/.cargo`，实测：

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
$ rustup toolchain list
1.100.1-x86_64-unknown-linux-gnu (active, default)
$ cargo deny --version
cargo-deny 0.22.3
$ cargo audit --version
cargo-audit-audit 0.23.0
```

与 `deliveries/T-I11/evidence/env-versions.txt` 实测版本一致；未更换其他 Rust 版本，未引入其他依赖。

---

## 3. 逐项验证结果

### 3.1 取件（文件数 / 字节 / SHA-256 / FILES.tsv）

```bash
D=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I11
cd "$D"
find . -type f | wc -l                         # 21
find . -type f -printf '%s\n' | awk '{s+=$1} END{print s}'   # 326826
sha256sum -c SHA256SUMS.txt                    # 19/19 OK, exit 0
sha256sum T-I11-sqlite-ledger.patch ledger-format.md
```

实测：

- 文件数 **21**、总字节 **326826**，与任务卡申报一致；无多余/缺失文件。
- `SHA256SUMS.txt` 19 条（补丁 1 + `ledger-format.md` 1 + `evidence/` 17），`sha256sum -c` 全部 `OK`，exit 0。
- `FILES.tsv` 表头 + 19 条数据行，字节数与 SHA-256 逐项与 `stat`/`sha256sum` 一致；`FILES.tsv` 与 `SHA256SUMS.txt` 自身不在清单内（与 T-V10 口径一致）。
- 补丁 `942c2781c6d93348bc8b68c0fbf77182ebae6d18a7805cc074ee8a8315435201`；`ledger-format.md` `3814ca23a2b92bf66f45f21b00df888cad1cb0c09efbc83ba3c8bbaca009cb0a`，均与任务卡申报一致；补丁应用后仓库内 `docs/rust-rewrite/ledger-format.md` 哈希同为 `3814ca23…`。
- 交付证据中的 7 个 `.exit` 文件内容均为 0（check/test/deps/unsafe/deny/audit/audit_json）。
- 在干净仓库执行 `sha256sum -c "$D/evidence/sha256sums-clean.txt"`：30/30 `OK`（exit 0），证明补丁落盘文件与交付证据一致。

**结果：通过。**

### 3.2 干净构建与测试（补丁应用 / check / test / ignore 检查）

```bash
DELIVERY=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries
rm -rf /workspace/t-v11-verify/repo && mkdir -p /workspace/t-v11-verify/repo
cd /workspace/t-v11-verify/repo && git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"; echo $?   # 0
git apply       "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"; echo $?   # 0
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"; echo $?       # 0
git apply       "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"; echo $?         # 0
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked; echo "check_exit=$?"         # 0
cargo test  --workspace --locked;              echo "test_exit=$?"          # 0
grep -rn '#\[ignore\]\|#\[should_panic\]\|ignore\s*=\s*true' crates/         # 无命中
```

实测：

- 空仓库应用 T-I10 / T-I11：`--check` 与 `apply` 均 exit 0；应用后共 **30** 个文件（骨架 20 + T-I11 新增 10），无冲突、无拒绝 hunk。
- `cargo check --workspace --all-targets --locked`：exit **0**，`Finished dev profile`。
- `cargo test --workspace --locked`（`DAO_SYNTHETIC_FIXTURES` 指向 T-B02 `synthetic`）：exit **0**，逐项：

```text
dao-core unittests src/lib.rs               1 passed; 0 failed; 0 ignored
dao-core tests/ledger_concurrency.rs        6 passed; 0 failed; 0 ignored
dao-core tests/ledger_fixtures.rs          11 passed; 0 failed; 0 ignored
dao-ipc-protocol unittests src/lib.rs       1 passed; 0 failed; 0 ignored
dao-plugin-sidecar unittests src/main.rs    1 passed; 0 failed; 0 ignored
dao-standalone unittests src/main.rs        1 passed; 0 failed; 0 ignored
doc-tests dao-core / dao-ipc-protocol       0 passed; 0 failed
合计                                       21 passed; 0 failed; 0 ignored
```

- 交付源码 `#[test]` 共 21 个，与通过数一致；无 `#[ignore]`、无 `#[should_panic]`、无 `ignore=true`、无 `cfg_attr(..., ignore)`。
- 透明说明：`crash_child_helper` 是崩溃恢复测试的子进程辅助，正常套件中无环境变量时直接返回并计为 1 个通过用例；其真实写入行为发生在 `crash_mid_transaction_rolls_back_on_recovery` spawn 的子进程中（独立复核见 3.4 与 U-06）。

**结果：通过（check=0，test=0，21 passed / 0 failed / 0 ignored）。**

### 3.3 格式事实（表结构 / 版本校验 / PRAGMA）

在干净仓库副本中临时加入独立探针 `tests/verify_probe.rs`（依赖交付 API 与 `rusqlite`，运行后已删除，不影响交付物与 lockfile），执行 `cargo test -p dao-core --test verify_probe --locked`：**5 passed / 0 failed**（`probe_schema_and_pragmas`、`probe_version_mismatches`、`probe_atomic_rollback_after_root_upsert`、`probe_alias_and_candidate_limits`、`probe_capacity_and_busy_are_reachable`）。

**(1) 实际 SQLite schema（独立新建文件库后查询 `sqlite_master`）**

```text
tables (exact, 7):
  aliases, erasure_rules, facet_schemas, ingest, ledger_meta, revisions, roots
indexes:
  aliases_identity
triggers:
  revisions_require_root, roots_block_delete_with_revisions
ledger_meta row:
  formatVersion=1, domainVersion=12
PRAGMA user_version = 1
```

与 `ledger-format.md` §1.1/§2.1/§3.1/§3.3 及 `schema.rs` 一致：六业务表 + `ledger_meta`，`aliases` 唯一索引按 `lower(lang)`，`revisions` 要求 root 已存在，`roots` 有 revision 时禁止删除，`headRevisionId`/`supersedesRevisionId` 为延迟外键。

**(2) 版本校验真实生效（非静默接受）**

| 构造方式（独立探针，基于真实账本改库） | 打开结果 | 稳定码 |
|---|---|---|
| `UPDATE ledger_meta SET formatVersion=2` | 拒绝 | `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| `UPDATE ledger_meta SET domainVersion=11` | 拒绝 | `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| `PRAGMA user_version=2` | 拒绝 | `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| `DROP TABLE aliases`（缺必需表） | 拒绝 | `MEMORY_STORE_QUARANTINED` |
| 新建非账本库（仅 `CREATE TABLE x`，无 `ledger_meta`） | 拒绝 | `LEDGER_FORMAT_VERSION_UNSUPPORTED` |
| 0 字节文件 | 建库成功 | —（`formatVersion=1, domainVersion=12, user_version=1`） |
| 合法 `ledger_meta` + `PRAGMA user_version=0` | 打开成功 | 文档约定 0 视为未设置，允许 |

交付测试 `version_mismatches_are_rejected_explicitly` 亦覆盖 `(formatVersion,domainVersion)` 的 `(8,12),(13,12),(1,8),(1,13)` 与 `user_version=99`，均断言 `LedgerErrorCode::LedgerFormatVersionUnsupported`；`non_ledger_database_is_not_silently_adopted` 覆盖非账本库与 0 字节建库。

**(3) PRAGMA 实测与文档一致性**

| PRAGMA | 文档值（§4.1） | 独立实测（文件型账本，`pragma_state()`） |
|---|---|---|
| `journal_mode` | `WAL`（仅文件型） | `wal` |
| `synchronous` | `NORMAL`（=1） | `1` |
| `busy_timeout` | `5000` ms | `5000` |
| `foreign_keys` | `ON` | `1` |
| `user_version` | `1` | `1` |

**结果：通过。**

### 3.4 事务与并发（原子性 / busy 重试 / 崩溃恢复）

**代码核对（`crates/core/dao-core/src/ledger/store.rs`）**

- 写 API `commit_revision`、`compare_and_set_root`、`apply_erasure`、`put_alias`、`put_ingest`、`put_facet_schema`、`write_batch` 均签名为 `&mut self`；`Ledger` 仅持有一个 `rusqlite::Connection`；所有写操作统一经 `with_write_tx`（`BEGIN IMMEDIATE`，成功 `COMMIT`，失败/提交失败 `ROLLBACK`）。
- `with_write_tx` 对 `DatabaseBusy`/`DatabaseLocked` 先由 `busy_timeout` 等待，随后按 `max_busy_retries`（默认 3）/`retry_backoff_ms`（默认 100ms）重试，耗尽映射 `MEMORY_CONFLICT`；交付 `ledger_concurrency.rs` 验证等待、短超时重试恢复、耗尽冲突与锁释放后恢复，6 项全通过。
- `commit_revision` 在同一个 `with_write_tx` 闭包中完成擦除门、乐观代次、supersedes 校验、容量、重复 revision 检查、`upsert_root`、`insert_revision`；任一步失败整体回滚。

**独立中途失败回滚探针（`probe_atomic_rollback_after_root_upsert`）**

1. 先提交 `mem-a` / `rev-a-1`（generation=1）。
2. 在真实账本库安装触发器：`BEFORE INSERT ON revisions WHEN NEW.revisionId='rev-fail' → RAISE(ABORT)`，使失败发生在 `upsert_root` 之后、`insert_revision` 时。
3. 调用 `commit_revision(..., "rev-fail", supersedes="rev-a-1", expected_generation=2)`：返回 `MEMORY_INPUT_INVALID`。
4. 重新读取：`root.generation == 1`、`root.headRevisionId == "rev-a-1"`、`get_revision("rev-fail") == None`、`read_memory("mem-a")` 仍返回 `rev-a-1`。
5. 另以 `write_batch` 提交重复 root 批次：第二次插入冲突返回 `MEMORY_CONFLICT`，失败后 `get_root("mem-dup") == None`（首批 root 亦回滚，无半写）。
6. 交付测试 `duplicate_keys_foreign_keys_and_atomic_commit` 中的 dangling-head/孤儿 revision 批次亦断言失败后无残留行。

**崩溃恢复真实性（独立复核）**

- 代码：`crash_mid_transaction_rolls_back_on_recovery` 用 `Command::new(current_exe)` spawn 自身 `--exact crash_child_helper`，注入 `DAO_LEDGER_CRASH_DB` 与 `DAO_LEDGER_CRASH_MODE=1`；子进程打开同一库，`PRAGMA foreign_keys=ON; BEGIN IMMEDIATE`，INSERT root + INSERT revision 后直接 `std::process::exit(0)`（不 COMMIT）；父进程重开账本断言 `mem-crash`/`rev-crash-1` 不存在且既有 `mem-existing` 完好。单独运行该测试：exit 0，1 passed。
- 独立子进程实验：
  - 对已按 `SCHEMA_SQL` 初始化的账本运行子进程：exit 0；重开后 `roots=0, revisions=0`（未提交事务未落盘）。
  - 对无业务表的 SQLite 库运行子进程：exit **101**，报 `insert uncommitted root ... no such table: roots`，证明子进程确实执行到了 root INSERT。
  - 对已初始化账本安装阻止 `revisions` 插入的触发器后运行子进程：exit **101**，报 `insert uncommitted revision: ConstraintViolation ... blocked`，证明子进程随后确实执行了 revision INSERT。
  - 结论：崩溃恢复测试不是空跑；子进程真实写入两条未提交记录后非正常结束（跳过析构），父测试验证回滚与既有数据保留。

**结果：通过。**

### 3.5 测试真实性与损坏夹具核对

**(1) 夹具定位与读取**

`tests/common/mod.rs` 的 `fixture_root()` 按顺序解析：`DAO_SYNTHETIC_FIXTURES`（可指 `rust-rewrite-synthetic` 或 `synthetic`）→ 仓库内 `fixtures/rust-rewrite-synthetic/synthetic` → `/workspace/fixtures/...` → 共享 T-B02 绝对路径；找不到即 panic。`ledger_fixtures.rs` 直接读取 T-B02 `synthetic/` 下：

- 8 个账本：`ledger/ledger-v{9,10,11,12}-{natural,boundary}.json`（逐记录写库、六表回读比较、`revision.to_json()` 与夹具原 JSON 相等、擦除/历史/retired alias 专项断言）；
- 3 个损坏夹具：`corrupted/ledger/{out-of-range-records,out-of-range-erasure-alias-facet,dangling-head}.json`；
- 1 个擦除夹具：`erasure/erasure-boundary.json`（scope 规则）。

**(2) 独立夹具变异实验（证明不是硬编码期望值）**

将 T-B02 需要的夹具复制到 `/workspace/t-v11-verify/fixcopy` 并设 `DAO_SYNTHETIC_FIXTURES` 指向副本：

| 实验 | 变异 | 预期 | 实测 |
|---|---|---|---|
| 基线 | 无 | 通过 | `fixtures_v9_to_v12...` passed |
| A | `ledger-v9-natural.json` 的 `domain` 改为 `"mutated"` | 失败 | FAILED：断言 `left: "mutated", right: "dao_memory_store"` |
| B | `ledger-v12-natural.json` 某 revision 的 `value.text` 改为另一合法文本 `"mutated fixture text"` | 通过（期望值来自夹具） | passed（若硬编码旧文本必然失败） |
| C | 同字段改为 4097 个 `x`（超过契约 4096） | 失败 | FAILED：`MEMORY_INPUT_INVALID: value.text must have length <= 4096` |
| D | `dangling-head.json` 中 `mem-dangling.headRevisionId` 从 `rev-missing` 改为已存在的 `rev-desk-color-1` | 失败 | FAILED：`dangling head must fail commit`（`expect_err` 未触发） |

**(3) 抽取 5 个损坏夹具核对断言错误码（并附 version-8/13）**

核对夹具实际字段与 T-B02 `fixtures-manifest.md` 第 275–281 行一致，并核对测试断言码在参照本体源码/契约基线中是否存在：

| # | 夹具 | 夹具实际缺陷（实测核对） | 测试断言（`ledger_fixtures.rs`） | 码在参照本体/基线中是否存在 | 测试是否直接读取该夹具文件 |
|---:|---|---|---|---|---|
| 1 | `corrupted/ledger/out-of-range-records.json` | root `generation=0`、`schemaVersion=0`、`status=archived`；revision `observedAt=-1`、`confidence=1.5`、`value.text` 4097、`tags` 9；ingest `status=bogus`、`attempt=-1`、`candidate.body` 4097、`aliases` 5、`lang` 36、`candidates` 9、`error` 513、`dedupe.at=-1` | `parse_fixture_tables` / `RootRecord` / `RevisionRecord` / `IngestRecord` 均 `MEMORY_INPUT_INVALID` | 存在：`contracts.ts:409`（`memoryErrorCode`）、T-C01 §6.1（`ledger-format.md` §5.3 #24）；契约 zod 上限见 `contracts.ts:177-335` | 是 |
| 2 | `corrupted/ledger/out-of-range-erasure-alias-facet.json` | erasure `targetType=session`、`reason` 257、`createdAt=-1`；alias `text=""`、`lang="not a language tag!"`、`kind=nickname`、`status=unknown`、`sourceRef=""`、`changeReason=""`、`createdAt=-1`、`normalized` 与文本不一致；facet `sensitivity=secret`、`visibilityLayer=public`、`defaultVisible="yes"`、`version=0`、`unit` 65 | `ErasureRule` / `FacetSchemaRecord` / `AliasRecord` 均 `MEMORY_INPUT_INVALID` | 存在：同上（`contracts.ts:409`、T-C01 §6.1、`ledger-format.md` §5.3 #24） | 是 |
| 3 | `corrupted/ledger/dangling-head.json` | `mem-dangling.headRevisionId=rev-missing` 不存在；其余记录合法 | ①`write_batch` 整批提交 → `MEMORY_INPUT_INVALID`（延迟 FK 提交失败）；②移除 dangling root 后合法子集写库，再 raw 注入 dangling root，`read_memory("mem-dangling")` → `MEMORY_STORE_QUARANTINED`，同库 `mem-desk-color` 仍可读 | 存在：`MEMORY_INPUT_INVALID` `contracts.ts:409` / T-C01 #24；`MEMORY_STORE_QUARANTINED` `contracts.ts:412` / T-C01 #36，且 `memory-store.ts:345` `readNow` 缺失 head 时返回 `MEMORY_STORE_QUARANTINED`（与 T-B02 manifest 第 275 行一致） | 是 |
| 4 | `corrupted/ledger/invalid-json.json` | 文件为非法 JSON（`tables:` 缺值），Python 解析报 `Expecting value` | 未直接加载；等价内联：把账本 `revisions.value` 改为 `{bad json` 后 `Ledger::open` → `MEMORY_STORE_QUARANTINED`（`quick_check` 检出 CHECK 失败） | 存在：`contracts.ts:412` / T-C01 #36（T-B02 manifest 第 276 行注明该场景非 `MemoryErrorCode`，按打开硬拒绝验收） | 否（等价内联构造） |
| 5 | `corrupted/ledger/truncated.json` | 有效 v12 JSON 在字符串中途截断（第 205 行），Python 解析报 `Unterminated string` | 未直接加载；等价内联：写入 20 个 revision 后将 SQLite 文件截断 50%，`Ledger::open` → `MEMORY_STORE_QUARANTINED` | 存在：`contracts.ts:412` / T-C01 #36 | 否（等价内联构造） |
| 附 6 | `corrupted/ledger/version-8.json` | `domainVersion=8`，`aliases` 表缺失，在兼容列表 `[11,10,9]` 之外 | 未直接加载；等价内联：`ledger_meta` 设 `(formatVersion=1, domainVersion=8)`（及 `(8,12)`/`(13,12)`/`(1,13)`）→ `LEDGER_FORMAT_VERSION_UNSUPPORTED` | **不在基线 40 个 `MEMORY_*`**；T-B02 manifest 第 281 行注明 `MemoryErrorCode` 无对应码，按硬拒绝验收；实现以新格式自有稳定码提供（`error.rs:38`、`ledger-format.md` §5.2） | 否（等价内联构造；见 U-04） |
| 附 7 | `corrupted/ledger/version-13.json` | `domainVersion=13`，未来版本 | 同上 | 同附 6（见 U-04） | 否 |

`MEMORY_NOT_FOUND`（擦除/deleted 读取）、`MEMORY_CONFLICT`（重复键/代次/LOCK）、`MEMORY_CAPACITY_EXCEEDED`、`MEMORY_QUEUE_FULL` 的测试断言同样能在 `contracts.ts:408-420` 与 T-C01 §6.1 找到对应码（`ledger-format.md` §5.3 #26/#11/#3/#30）及触发语义（`memory-store.ts:341-358,685-731`、`memory-store.ts:701,704,771,986,1047,1257`）。

**(4) 长度上限断言（aliases 64/65、alias 256/257）**

- 测试 `length_limits_and_alias_governance`（`ledger_fixtures.rs:410-521`）：
  - `IngestCandidate::from_json` 的 `aliases: ["a".repeat(64)]` 通过且 `validate()` 通过；65 字符 `from_json` 返回 `MEMORY_INPUT_INVALID`；5 个 aliases 返回 `MEMORY_INPUT_INVALID`；`body` 4097 返回 `MEMORY_INPUT_INVALID`。
  - alias 记录 `text`/`normalized` 256 通过 `validate()`；改为 257 后 `validate()` 返回 `MEMORY_INPUT_INVALID`。
  - 另断言 NFKC 全角归一化、BCP-47 语言标签、空白 source/changeReason 治理及 violations 顺序。
- 独立探针 `probe_alias_and_candidate_limits`：再次验证 64 通过 / 65 失败 / 5 个失败；256 通过 `validate()` 且 `put_alias` 写入成功；257（`text` 或 `normalized` 任一）在 `from_json` 与 `put_alias` 均返回 `MEMORY_INPUT_INVALID`。
- 契约对照：`contracts.ts:290-304`（candidate aliases `max(4)` 且元素 `min(1).max(64)`、body `max(4096)`）；`contracts.ts:365-389`（alias `text`/`normalized` `min(1).max(256)`）。

**结果：通过（损坏夹具 data-driven 主路径成立；4 个损坏夹具用等价内联构造 + 版本码新码问题见 U-03/U-04）。**

### 3.6 错误码范围与契约基线对照

- `error.rs` 的 `LedgerErrorCode` 共 **7** 个可稳定输出字符串：

```text
MEMORY_INPUT_INVALID
MEMORY_NOT_FOUND
MEMORY_CONFLICT
MEMORY_STORE_QUARANTINED
MEMORY_CAPACITY_EXCEEDED
MEMORY_QUEUE_FULL
LEDGER_FORMAT_VERSION_UNSUPPORTED
```

`ViolationCode` 声明 **18** 个写侧拒绝码（`WRITE_SIDE_IMPLEMENTED`），`as_str()` 与 T-C01 §6.2 第 1–18 号一致；`check_revision_write` 的校验顺序与 `governance.ts:161-197` 一致（交付测试断言了 score 全部 6 项与 measure 3 项及 alias 4 项的顺序）。

- 独立脚本按 T-C01 表头解析对照：
  - T-C01 §6.1 `MEMORY_*` 全集 40 个；`ledger-format.md` §5.3 40 行，**集合一致、顺序一致**，40 行逐条列出（6 行标注「已实现」、34 行标注「未实现属后续任务」），无遗漏、无多写、无「全套已实现」表述。
  - T-C01 §6.2 `ViolationCode` 21 个；`ledger-format.md` §5.4 21 行，**集合一致、顺序一致**；18 行已实现、3 行（第 19–21 号读侧守卫）明确标为未实现属后续任务。
- 额外稳定码 `LEDGER_FORMAT_VERSION_UNSUPPORTED` 不在基线 40 内；`ledger-format.md` §5.2 说明「新格式自有稳定码，不属于基线 40 个 `MEMORY_*`，因参照本体未定义格式版本错误码且 Q3=B 需要可辨别的稳定拒绝码」；T-B02 manifest 对 version-8/13 亦注明无对应 `MemoryErrorCode`、按硬拒绝验收。登记为 U-04 供用户/契约维护者确认。
- 测试 `stable_code_strings_match_contract_enum` 断言 7 个实现码字符串与 18 个写侧拒绝码列表，与源码一致。

**结果：通过（40/40 与 21/21 逐条覆盖；新增格式码已记录为 U-04）。**

### 3.7 依赖预算、许可证登记与审计

**(1) 独立依赖统计**

- 独立解析 `cargo metadata --locked --format-version 1` 与 `Cargo.lock`：

```text
workspace members: 4
packages total: 35 = 4 workspace + 31 external
direct third-party (normal) across workspace: 3
  rusqlite 0.44.0 (bundled) / serde_json 1.0.157 / unicode-normalization 0.1.25
metadata resolve normal-edge reachable external (check-deps 口径): 26
cargo tree --workspace --locked --edges normal --target x86_64-unknown-linux-gnu:
  compiled external = 16 (13 pure transitive + 3 direct)
lockfile external 31 = 26 normal-edge reachable + 5 build-only:
  cc 1.15.0, find-msvc-tools 0.1.18, pkg-config 0.3.34, shlex 2.0.1, vcpkg 0.2.15
```

- 预算判定：直接 **3 ≤ 10**；无论按 normal 边 **26**、Linux 实际编译 **16**、还是 lockfile 全量外部 **31**，传递均 **≤ 60**。无 `tokio`、`sqlx`、`napi`、`napi-derive`（`deny.toml` 禁用清单与 `Cargo.lock` 复查无引入）。
- 复跑 `python3 scripts/check-deps.py`：exit 0，`direct_runtime_dependencies=3 (limit=10)`、`transitive_dependencies_unique_external=26 (limit=60)`、`forbidden_dependencies=none`、`dependency_rust_version_compat=OK`、`RESULT=PASS`。
- 复跑 `bash scripts/check-unsafe.sh`：exit 0，`forbid_unsafe_code=OK (4/4)`、`unsafe_token_occurrences=0`、`RESULT=PASS`。

**(2) 新增 Zlib（foldhash）登记与待确认标注**

- `deny.toml`：第 3 行注释「许可证清单待用户确认：当前 MIT 白名单 + T-I11 新增 Zlib（rusqlite->hashlink->hashbrown->foldhash）」；`[licenses] allow = ["MIT", "Zlib"]`；新增 `[graph] targets = ["x86_64-unknown-linux-gnu"]` 排除 wasm-only 链；禁用 `tokio/sqlx/napi/napi-derive` 保留。
- `workspace-skeleton.md` §5.2（第 252/256 行）与 §6（第 326 行）登记 `foldhash 0.2.0` 为 `Zlib`、`tinyvec 1.13.3` 为 `Zlib OR Apache-2.0 OR MIT`、`memchr 2.8.4` 为 `Unlicense OR MIT`，并多次明确「**许可证清单待用户确认**」（第 21、256、326、379、575 行）。
- `ledger-format.md` §7 表格列出直接 3 + 传递 23 包名称/版本/许可证/rust-version，并写明「**新增依赖许可证清单仍待用户确认**；`deny.toml` 与 `workspace-skeleton.md` §5.2 已登记」。
- 文档计数口径存在轻微说明不精确（5 个 build-only 包未入清单、wasm-only 链包含在 26 口径内的措辞歧义），不影响预算结论，记入 U-05。

**(3) 独立复跑审计**

```text
$ cargo deny check
advisories ok, bans ok, licenses ok, sources ok     # exit=0

$ cargo audit
Loaded 1663 security advisories (from /home/trae/.cargo/advisory-db)
Scanning Cargo.lock for vulnerabilities (35 crate dependencies)
# exit=0，0 vulnerabilities
```

交付 `evidence/cargo-audit.json` 记录 `vulnerabilities: {found:false, count:0}`，与本次复跑一致。

**结果：通过（直接 3/10、传递 26 或 31/60、Zlib 已登记且待确认标注明确、deny/audit 全通过）。**

### 3.8 边界与安全（unsafe / 范围 / 敏感信息 / 补丁 hunk）

**(1) unsafe**

```bash
grep -RIn 'forbid(unsafe_code)' crates    # 4/4 crate 根
grep -RInw 'unsafe' crates --include='*.rs' | grep -v 'forbid(unsafe_code)'   # 无命中
bash scripts/check-unsafe.sh              # RESULT=PASS, exit=0
```

- 4 个 crate 根均 `#![forbid(unsafe_code)]`；除 `forbid(unsafe_code)` 属性本身外 `unsafe` 记号 0；无 `unsafe {}`/`unsafe fn`/`unsafe impl`/`unsafe trait`。

**(2) 未实现范围与边界**

- 交付仅涉及 `crates/core/dao-core/src/ledger/{error,governance,mod,model,schema,store}.rs`、`crates/core/dao-core/tests/{common/mod,ledger_concurrency,ledger_fixtures}.rs`、`docs/rust-rewrite/ledger-format.md` 及 5 个骨架文件的小幅修改。
- 未实现且未声称实现：旧格式原地读取/迁移工具（T-I13）、outbox lease/extract/stage/settle/complete/fail/reconcile 状态机、purge、回忆/检索/BM25/冷库/p2/embedding/协议/CLI/sidecar/UI、业务工具、Remote；`ledger-format.md` §1.2 与 §5.2/§5.5 明确列出。
- 无新增 `package.json`、无 TS/JS/UI 文件；adapter 与 bin crate 源码、根 `README.md`、`Cargo.toml`、CI、`scripts/` 均未被 T-I11 补丁修改。

**(3) 敏感信息**

- 扫描仓库源码/配置/文档：无 `.env*` 文件、无 `API_KEY`/`SECRET`/`PASSWORD`/私钥块/常见令牌格式；命中项仅为测试环境变量名 `DAO_LEDGER_CRASH_DB`/`DAO_LEDGER_CRASH_MODE` 与文档中的说明文字「未写入密钥、`.env*`、个人数据」。`LICENSE`/`README.md` 中的用户指定联系方式来自 T-I10，未被 T-I11 修改。

**(4) 补丁范围与修改型 hunk 全列表**

补丁共 15 个 `diff --git`：**10 个新增文件** + **5 个修改文件**；无删除、无重命名、无模式变更、无二进制补丁、无 `old mode/new mode`。

新增文件（10）：

```text
crates/core/dao-core/src/ledger/error.rs
crates/core/dao-core/src/ledger/governance.rs
crates/core/dao-core/src/ledger/mod.rs
crates/core/dao-core/src/ledger/model.rs
crates/core/dao-core/src/ledger/schema.rs
crates/core/dao-core/src/ledger/store.rs
crates/core/dao-core/tests/common/mod.rs
crates/core/dao-core/tests/ledger_concurrency.rs
crates/core/dao-core/tests/ledger_fixtures.rs
docs/rust-rewrite/ledger-format.md
```

修改文件及全部 hunk（仅骨架内文件）：

| 文件 | hunk 数 | 修改内容摘要 |
|---|---:|---|
| `Cargo.lock` | 2 | `@@ -2,9 +2,30 @@` 为 `dao-core` 增加 3 个依赖边；`@@ -28,3 +49,244 @@` 追加 31 个外部包 lock 条目 |
| `crates/core/dao-core/Cargo.toml` | 1 | 更新 `description` 为 T-I11；新增 `rusqlite`（bundled）、`serde_json`、`unicode-normalization = "=0.1.25"` |
| `crates/core/dao-core/src/lib.rs` | 1 | 更新模块文档注释；新增 `pub mod ledger;` |
| `deny.toml` | 1 | 注释更新；`[graph]` 增加 `targets = ["x86_64-unknown-linux-gnu"]`；`[licenses] allow = ["MIT", "Zlib"]` |
| `docs/rust-rewrite/workspace-skeleton.md` | 5 | §1 审计状态、目录树注释、§5.2 直接/传递依赖清单与计数、§5.3 `cargo tree` 输出、§6 deny/audit 日志与许可证待确认说明，由 T-I10 更新为 T-I11 实测值 |

- 补丁不涉及主仓库根（DSH-DAO）或参照本体；本沙箱未接入主仓库，故以空 git 仓库验证补丁可干净应用（见 3.2），并在补丁路径清单上确认全部位于骨架相对路径内、无 `../` 或外部绝对路径（测试中指向共享 T-B02 的路径仅作为夹具回退读取，不写入交付文件）。

**结果：通过。**

---

## 4. 未闭合项（均为非 T-I11 验收阻塞项，已如实记录）

| 编号 | 未闭合项 | 状态/影响 | 复核命令（在干净应用后的仓库内执行） |
|---|---|---|---|
| U-01 | 许可证清单待用户确认（新增 `foldhash` Zlib 及 rusqlite/bundled SQLite、serde_json、unicode-normalization 与传递包） | `deny.toml` 已临时允许 `MIT`+`Zlib` 并通过审计，但文档明确仍需用户确认；未冒充已确认 | `grep -n '许可证清单待用户确认' deny.toml docs/rust-rewrite/workspace-skeleton.md docs/rust-rewrite/ledger-format.md` |
| U-02 | 后续任务范围未实现：旧格式原地读取/迁移（T-I13）、outbox 状态机/purge/回忆/冷库/p2/embedding/协议/CLI/sidecar/UI/业务工具/Remote；34 个基线 `MEMORY_*` 码与 3 个读侧拒绝码未实现 | 属本卡明确不做的范围，文档 §1.2/§5.3/§5.4/§5.5 逐条列出；需后续任务补齐，不代表完整记忆系统已可用 | `grep -c '未实现属后续任务' docs/rust-rewrite/ledger-format.md`（应为 38 行：§5.3 34 行 + §5.4 3 行 + §5.4 末尾说明 1 行）；`sed -n '25,31p;169,260p' docs/rust-rewrite/ledger-format.md` |
| U-03 | T-B02 `corrupted/ledger/` 共 7 个损坏夹具中，测试直接读取 3 个（`out-of-range-records`、`out-of-range-erasure-alias-facet`、`dangling-head`）；`invalid-json`、`truncated`、`version-8`、`version-13` 由测试内构造等价损坏场景断言，未直接 `load_fixture` 这 4 个文件 | 主账本 v9–v12 8 个夹具与 3 个损坏夹具确为数据驱动（已做变异实验）；若验收要求「全部损坏夹具文件必须数据驱动读取」，此 4 项尚未闭合；当前断言码与场景语义一致 | `grep -rn 'load_fixture' crates/core/dao-core/tests`；`ls /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic/synthetic/corrupted/ledger` |
| U-04 | 版本不兼容错误码 `LEDGER_FORMAT_VERSION_UNSUPPORTED` 为新增稳定码，不在契约基线 40 个 `MEMORY_*` 内 | `ledger-format.md` §5.2 已说明理由（参照本体未定义格式版本错误码、Q3=B 需可辨别稳定拒绝码）；T-B02 manifest 对 version-8/13 亦注明无对应 `MemoryErrorCode`、按硬拒绝验收。若契约维护者要求必须复用基线码，则需重新确认错误码映射 | `grep -n 'LEDGER_FORMAT_VERSION_UNSUPPORTED' docs/rust-rewrite/ledger-format.md crates/core/dao-core/src/ledger/error.rs`；`grep -n 'version-incompatible' /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/fixtures-manifest.md` |
| U-05 | 依赖清单文档口径小漂移：`Cargo.lock` 35 包 = 4 工作区 + 31 外部（含 `cc`/`find-msvc-tools`/`pkg-config`/`shlex`/`vcpkg` 5 个 build-only 包）；§5.2/§7 按 `check-deps.py` normal 边列 26 个，未逐项列出 5 个 build 包，且「Cargo.lock 还包含 wasm-only 链」易被读成 26 之外（实际 wasm 链已在 26 内） | 不影响预算（最保守 31 ≤ 60、直接 3 ≤ 10）；建议治理复核时统一清单口径与措辞，属于文档一致性小项 | `python3 scripts/check-deps.py`；`grep -n 'Cargo.lock 还包含\|外部依赖去重总数' docs/rust-rewrite/workspace-skeleton.md`；用 `cargo metadata --locked` 统计外部包=31 |
| U-06 | 两处测试表达/覆盖说明需知悉：① `duplicate_keys_foreign_keys_and_atomic_commit` 注释称「重复 revisionId 在 root 更新后失败并回滚」，实际实现先查重复再 `upsert_root`，该用例本身未在 root 更新后触发失败（回滚已由该测试的 dangling/孤儿批次用例及本次独立触发器探针验证）；② `crash_child_helper` 在正常套件无 env 时直接返回，作为 1 个通过用例计入 21，其真实写入在父测试 spawn 的子进程中执行（本次独立验证子进程确会因缺表/触发器阻断而退出 101） | 实现行为正确、回滚与崩溃恢复均有独立证据；仅测试注释/用例计数口径不够直观，非阻塞 | `grep -n 'Duplicate revision id' crates/core/dao-core/tests/ledger_fixtures.rs`；`sed -n '127,199p' crates/core/dao-core/tests/ledger_concurrency.rs` |

**沙箱范围说明**：本沙箱未挂载主仓库 DSH-DAO，因此「不改主仓库根」以补丁路径清单 + 空 git 仓库干净应用证明；未实测主仓库内的分支/工作树合并（按团队规范合并由用户执行）。

---

## 5. 复现命令汇总（验证方实际执行）

```bash
# 0) 环境（T-B01 §8）
PROXY=http://127.0.0.1:18080
sudo sed -i 's|http://mirrors.volces.com/debian|http://deb.debian.org/debian|g' /etc/apt/sources.list.d/debian.sources
sudo -E DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY install -y build-essential
export PATH="$HOME/.cargo/bin:$PATH" RUSTUP_HOME=/home/trae/.rustup CARGO_HOME=/home/trae/.cargo
rustc --version && cargo --version && gcc --version | head -1 && make --version | head -1
cargo deny --version && cargo audit --version

# 1) 取件
DELIVERY=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries
cd "$DELIVERY/T-I11"
find . -type f | wc -l
find . -type f -printf '%s\n' | awk '{s+=$1} END{print s}'
sha256sum -c SHA256SUMS.txt
sha256sum T-I11-sqlite-ledger.patch ledger-format.md

# 2) 干净应用、构建与测试
rm -rf /workspace/t-v11-verify/repo && mkdir -p /workspace/t-v11-verify/repo && cd /workspace/t-v11-verify/repo
git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch" && git apply "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch" && git apply "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
sha256sum -c "$DELIVERY/T-I11/evidence/sha256sums-clean.txt"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked; echo "check_exit=$?"
cargo test  --workspace --locked;              echo "test_exit=$?"
grep -rn '#\[ignore\]\|#\[should_panic\]\|ignore\s*=\s*true' crates/
cargo tree --workspace --locked --edges normal --target x86_64-unknown-linux-gnu

# 3) 依赖、unsafe、审计
python3 scripts/check-deps.py; echo "deps_exit=$?"
bash scripts/check-unsafe.sh;  echo "unsafe_exit=$?"
grep -RInw 'unsafe' crates --include='*.rs' | grep -v 'forbid(unsafe_code)'
cargo deny --log-level warn check; echo "deny_exit=$?"
cargo audit; echo "audit_exit=$?"
cargo audit --json

# 4) 独立探针（临时加 tests/verify_probe.rs，运行后删除；验证 schema/PRAGMA/版本/回滚/上限/busy）
cargo test -p dao-core --test verify_probe --locked

# 5) 夹具变异（复制夹具到 /workspace/t-v11-verify/fixcopy 并改 env 指向）
DAO_SYNTHETIC_FIXTURES=/workspace/t-v11-verify/fixcopy \
  cargo test -p dao-core --test ledger_fixtures --locked -- --exact fixtures_v9_to_v12_natural_and_boundary_load_and_roundtrip
DAO_SYNTHETIC_FIXTURES=/workspace/t-v11-verify/fixcopy \
  cargo test -p dao-core --test ledger_fixtures --locked -- --exact corrupted_fixture_records_are_rejected_with_stable_codes

# 6) 崩溃子进程独立复核
TESTBIN=$(cargo test -p dao-core --test ledger_concurrency --locked --no-run --message-format=json \
  | python3 -c 'import sys,json
for l in sys.stdin:
  try: m=json.loads(l)
  except: continue
  if m.get("target",{}).get("name")=="ledger_concurrency" and m.get("executable"): print(m["executable"]); break')
DAO_LEDGER_CRASH_DB=/path/to/ledger.sqlite DAO_LEDGER_CRASH_MODE=1 \
  "$TESTBIN" --exact crash_child_helper --nocapture

# 7) 补丁范围 / 敏感信息检查
grep '^diff --git' "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
grep -n 'GIT binary patch\|old mode\|new mode\|deleted file mode\|rename ' "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"
grep -RniE '(\.env|api[_-]?key|secret|password|BEGIN (RSA|OPENSSH|PRIVATE)|token=)' crates docs deny.toml Cargo.toml
```

---

## 6. 验证证据位置

验证方原始输出保存在本沙箱（非交付物，供复核）：

- `/workspace/t-v11-verify/cargo-check.log`（`cargo check --workspace --all-targets --locked`，exit 0）
- `/workspace/t-v11-verify/cargo-test.log`、`/workspace/t-v11-verify/final-test.log`（21 passed / 0 failed）
- `/workspace/t-v11-verify/cargo-deny.log`（四类 ok，exit 0）
- `/workspace/t-v11-verify/cargo-audit.log`（1663 advisories，35 lock 包，0 漏洞）
- `/workspace/t-v11-verify/cargo-tree.log`、`metadata.json`（依赖树与元数据）
- `/workspace/t-v11-verify/probe.log`（独立探针 5 passed；`verify_probe.rs` 运行后已从验证副本移除）
- `/workspace/t-v11-verify/repo/`（T-I10 + T-I11 干净应用副本，30 文件）
- `/workspace/t-v11-verify/fixcopy/`（夹具变异实验副本）
- `/workspace/t-v11-verify/crash-check*/`（崩溃子进程独立复核用的 SQLite 文件）

验证副本路径：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/governance/T-V11/T-V11-ledger-verify.md`。

---

## 7. 定向复核（T-I11 重卷补丁：仅文档封装变更，2026-12-20）

> 说明：§1–§6 对应首轮交付（21 文件 / 326826 字节，补丁 `942c2781…`）。本节记录 U-04/U-05 重卷后的新交付事实与独立复核结论；**实现代码身份未变、仅文档封装变更**，首轮实现层结论继续有效，交付封装以本节为准。

### 7.1 新交付取件（独立核对）

| 项 | 新事实/实测 |
|---|---|
| `deliveries/T-I11/` | **23 文件 / 373043 字节**（新增顶层 `workspace-skeleton.md` 与 `evidence/doc-cmp.log`） |
| `T-I11-sqlite-ledger.patch` | 282002 B / sha256 `1d9417593ecc30fe82af082cd279c982292ece33875089ef85862fb9aac7521c` |
| `ledger-format.md` | 36785 B / sha256 `e264905fe9c8365bd6d652a2e24b7278d58fc605e5e9843989d15b5e7324c1c8` |
| `workspace-skeleton.md` | 36414 B / sha256 `5de438b3746b13cb5ce5627f2eb46cb60a8e5dcb2014ca058568ef4bc5bad586` |
| `FILES.tsv` | 1972 B / sha256 `4e469ca1a2895b73ff042a40d24dec48961fc34500e6c75bb31f72ab3425c79b` |
| `SHA256SUMS.txt` | 1888 B / sha256 `b38f501856b2c3ea14f9d7fe589eaf87e1c095cc6d2c10a0bf78bcdb76a9bee8` |
| `sha256sum -c SHA256SUMS.txt` | **21/21 OK**（exit 0；清单含补丁 + `ledger-format.md` + `workspace-skeleton.md` + 18 个 evidence 文件） |

均与任务卡给出的新事实一致。

### 7.2 干净应用与文档逐字节比对（独立 `cmp`，未引用交付日志）

```bash
DELIVERY=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries
rm -rf /workspace/t-v11-verify/repo-v2 && mkdir -p /workspace/t-v11-verify/repo-v2
cd /workspace/t-v11-verify/repo-v2 && git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch" && git apply "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"   # 0 / 0
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch" && git apply "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"           # 0 / 0
cmp -s docs/rust-rewrite/ledger-format.md "$DELIVERY/T-I11/ledger-format.md"; echo $?          # 0
cmp -s docs/rust-rewrite/workspace-skeleton.md "$DELIVERY/T-I11/workspace-skeleton.md"; echo $? # 0
```

实测：

- T-I10 与新 T-I11 补丁 `--check` / `apply` 均 exit **0**；应用后 30 个文件。
- `cmp` 两份文档均 exit **0**（逐字节一致，无输出差异）；两侧 sha256 同为 `e264905f…` / `5de438b3…`。
- 新交付 `evidence/sha256sums-clean.txt` 对本次干净仓库复跑 30/30 `OK`（exit 0）。

### 7.3 实现身份逐项比对：src/ 与 tests/ 全部 10 个文件无差异

将新补丁应用后的 `src/`、`tests/` 文件哈希与首轮验证副本（`/workspace/t-v11-verify/repo`，由旧补丁 `942c2781…` 应用所得）逐项比对：

| 文件 | 首轮哈希 | 重卷后哈希 | 差异 |
|---|---|---|---|
| `crates/core/dao-core/src/ledger/error.rs` | `57ef18917e9a17f2587eb4a83062d752e0a605fe2be5836273a886dc0f9dc366` | 同左 | 无 |
| `crates/core/dao-core/src/ledger/governance.rs` | `9d8ebddc280ef79bbb5ee0af7b9e2a010e8f5fb3665340ade973ad9fab03f584` | 同左 | 无 |
| `crates/core/dao-core/src/ledger/mod.rs` | `45916d6c715044833d89af95ad60c9041ad4a5473cc31ff5e27ac133953fcdfd` | 同左 | 无 |
| `crates/core/dao-core/src/ledger/model.rs` | `18e1004bd726f1f6246431bcd367f97f1510f62b99a4159cbd1f36c6f593418a` | 同左 | 无 |
| `crates/core/dao-core/src/ledger/schema.rs` | `754e9cee59110a7dea7bf8b44f4d688bfd4fc0c03e7cce5b6ff15389fba97c6e` | 同左 | 无 |
| `crates/core/dao-core/src/ledger/store.rs` | `ae4e4a0119a3eb4b295e12e0f28011f3297ec461264c645aa3f0fae9d90be8c0` | 同左 | 无 |
| `crates/core/dao-core/src/lib.rs` | `876f4f8c56c7195e88efd8db2d73d5d3e32b776df3a054b11070d3db5f8ac34c` | 同左 | 无 |
| `crates/core/dao-core/tests/common/mod.rs` | `127ea7031107c8f22fc750772afaf4045d374b65be192d79f12d84a1c517c854` | 同左 | 无 |
| `crates/core/dao-core/tests/ledger_concurrency.rs` | `647f43bd20890088f6087157b0e69e942506534e0b0eeac5cbd3773d892f11ae` | 同左 | 无 |
| `crates/core/dao-core/tests/ledger_fixtures.rs` | `a71a29a0a940ac172fdbeac642b0acb01eac8a9a8fde65e9821cb0f5bc848af6` | 同左 | 无 |

全树哈希比较（旧/新两份 30 文件工作区，排除 `.git`/`target`）：

```text
old files 30 / new files 30 / same 28 / differing 2
DIFF docs/rust-rewrite/ledger-format.md   3814ca23… -> e264905f…
DIFF docs/rust-rewrite/workspace-skeleton.md bb398ca9… -> 5de438b3…
```

- **实现代码（6 个 `ledger` 源文件 + `lib.rs` + 3 个测试文件）10/10 哈希完全一致**；`Cargo.lock`、`crates/core/dao-core/Cargo.toml`、`deny.toml` 等其余非文档文件亦逐字节未变。
- 仅两份文档发生变化；差异内容核对显示正是 U-04/U-05 收口：
  - `ledger-format.md`：§5.2 新格式码条目增加「已按 U-04 裁定登记于契约基线 §6.6」；§5.3 增加「新格式新增稳定错误码（1 个）」表（不计入基线 40）；§7 增加 U-05 三口径（normal 边 26 / lockfile 外部 31 / Linux x64 编译 16）说明。独立核对 T-C01 `contract-baseline.md` 确有 `### 6.6 新格式账本稳定错误码（1 个，新格式新增，来源 T-I11，非旧基线码）` 并包含 `LEDGER_FORMAT_VERSION_UNSUPPORTED`（第 594–600 行）。
  - `workspace-skeleton.md`：§1 结论/验收表、§3.2 锁文件说明、§5.2 依赖清单与口径、§5.3 计数口径、§6 审计说明同步 U-05 的 16/26/31 三口径与 build-only 5 包登记；其余为原有 T-I11 文档内容。
- 由此确认：**实现身份未变、仅文档封装变更**；首轮关于事务/并发/格式校验/夹具/依赖/边界的实现层验证结论继续成立（新文档的 16/26/31 口径亦与本验证方首轮独立统计一致）。

### 7.4 重跑构建、测试与审计

在新应用仓库 `/workspace/t-v11-verify/repo-v2` 独立复跑（环境同首轮）：

```text
cargo check --workspace --all-targets --locked   -> exit=0
cargo test  --workspace --locked                 -> exit=0
  1 + 6 + 11 + 1 + 1 + 1 = 21 passed; 0 failed; 0 ignored
grep -rn '#\[ignore\]\|#\[should_panic\]\|ignore=true' crates/ -> 无命中
cargo deny --log-level warn check                -> exit=0 (advisories ok, bans ok, licenses ok, sources ok)
cargo audit                                      -> exit=0 (1663 advisories, 35 lockfile deps, 0 vulnerabilities)
```

输出日志见 `/workspace/t-v11-verify/v2-cargo-{check,test,deny,audit}.log`。

### 7.5 补丁范围与 hunk 复核

- 新补丁 `diff --git` 仍为 **15 个条目 = 10 个新增文件 + 5 个修改文件**，路径集合与首轮完全一致；无新增/删除文件、无 `GIT binary patch`、无 mode 变更、无 rename。
- 10 个新增文件不变（6 个 `src/ledger/*.rs`、3 个测试文件、`docs/rust-rewrite/ledger-format.md`，后者由 488 行增至 499 行）。
- 5 个修改文件及全部 hunk 头（新补丁）：

| 文件 | hunk 数 | hunk 头 | 与首轮关系 |
|---|---:|---|---|
| `Cargo.lock` | 2 | `@@ -2,9 +2,30 @@`、`@@ -28,3 +49,244 @@` | 与首轮一致（哈希未变） |
| `crates/core/dao-core/Cargo.toml` | 1 | `@@ -4,7 +4,10 @@` | 与首轮一致（哈希未变） |
| `crates/core/dao-core/src/lib.rs` | 1 | `@@ -1,9 +1,11 @@` | 与首轮一致（哈希未变） |
| `deny.toml` | 1 | `@@ -1,17 +1,19 @@` | 与首轮一致（哈希未变） |
| `docs/rust-rewrite/workspace-skeleton.md` | 8 | `@@ -9,7 +9,7 @@`、`@@ -17,8 +17,8 @@`、`@@ -31,7 +31,7 @@`、`@@ -87,7 +87,7 @@`、`@@ -129,7 +129,7 @@`、`@@ -237,29 +237,45 @@`、`@@ -267,26 +283,42 @@`、`@@ -298,60 +330,60 @@` | 由首轮 5 个文档 hunk 扩展为 8 个（新增/扩展行仅 U-04/U-05 文档说明） |

- 结论：补丁仍未夹带实现或其他路径改动，仅文档封装变更。

### 7.6 定向复核结论与未闭合项更新

**结论：通过。** 新交付 23 文件 / 373043 字节与申报一致，`SHA256SUMS.txt` 21/21 OK；新补丁可在 T-I10 骨架之上干净应用；两份文档与共享交付逐字节一致；`src/` 与 `tests/` 全部 10 个文件哈希与首轮完全一致，全树仅两份文档变化；`cargo check`/`cargo test`（21 passed / 0 failed）、`cargo deny`、`cargo audit` 全部通过。**实现身份未变、仅文档封装变更（U-04/U-05 文档收口）**，首轮通过结论继续有效。

未闭合项状态更新：

| 编号 | 状态 | 说明 |
|---|---|---|
| U-01 | 仍未闭合（非阻塞） | 许可证清单待用户确认（foldhash Zlib 等）；新文档仍明确标注 |
| U-02 | 仍未闭合（非阻塞） | 后续任务范围（迁移/outbox/回忆/冷库/业务工具/Remote/UI 等）未实现且已逐条列出 |
| U-03 | 仍未闭合（非阻塞） | 7 个损坏夹具中 3 个直接读取、4 个等价内联构造（实现未变） |
| U-04 | **已闭合（文档层）** | 新 `ledger-format.md` §5.2/§5.3 登记新格式码，且 T-C01 `contract-baseline.md` §6.6 已正式收录 `LEDGER_FORMAT_VERSION_UNSUPPORTED`（来源 T-I11） |
| U-05 | **已闭合（文档层）** | 新 `ledger-format.md` §7 与 `workspace-skeleton.md` §1/§3.2/§5.2/§5.3/§6 统一 16/26/31 三口径并登记 5 个 build-only 包；与独立统计一致 |
| U-06 | 仍未闭合（非阻塞） | 两处测试注释/辅助用例计数口径说明；实现未变 |

定向复核复现命令：

```bash
D=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-I11
cd /workspace/t-v11-verify/repo-v2
cmp -s docs/rust-rewrite/ledger-format.md "$D/ledger-format.md"; echo "cmp_ledger=$?"
cmp -s docs/rust-rewrite/workspace-skeleton.md "$D/workspace-skeleton.md"; echo "cmp_skeleton=$?"
diff -rq --exclude=.git --exclude=target /workspace/t-v11-verify/repo /workspace/t-v11-verify/repo-v2
export DAO_SYNTHETIC_FIXTURES=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries/T-B02/rust-rewrite-synthetic/synthetic
cargo check --workspace --all-targets --locked && cargo test --workspace --locked
cargo deny --log-level warn check && cargo audit
```

本轮证据（本沙箱）：`/workspace/t-v11-verify/repo-v2/`、`v2-cargo-check.log`、`v2-cargo-test.log`、`v2-cargo-deny.log`、`v2-cargo-audit.log`。

---

## 8. 最终版复核（按统一哈希重跑，2026-12-20）

> 说明：§7 之后共享交付曾出现 T-I10 侧中间态（`1ed98fa8…`）与 T-I11 作者版（`68a04ce6…`）冲突；用户已确认两组旧哈希及对应文档全部作废，下面是按**最终唯一版本**独立重跑的结果。本节结论取代 §7 中关于交付封装的状态。

### 8.1 最终取件与自洽

| 项 | 最终申报 | 独立实测 |
|---|---|---|
| `deliveries/T-I11/` | 24 文件 / 458914 字节 | **24 文件 / 458914 字节** |
| `T-I11-sqlite-ledger.patch` | 356510B / `60e9af86…` | 356510B / `60e9af865240102b6d8c21a2cf79f1f7199fc68a1fdfe1a834ebda40dd9df0e5` |
| `ledger-format.md` | 42562B / `914ee72f…` | 42562B / `914ee72ff9ab72937ecc2fdc6ce5fffcdbbf174a28a4d2cea5f233d6ed7f2dbd` |
| `workspace-skeleton.md` | 36609B / `661742ea…` | 36609B / `661742ea3c99ff5bd8d851266043a9c4d91538f9e477d550fb0156b4ab4370ef` |
| `FILES.tsv` | 2068B / `60343b24…` | 2068B / `60343b2420a375a3538c823abd6d96fc5881f9971489297a5dcaf73bd7d27e80` |
| `SHA256SUMS.txt` | 1980B / `fe3eae62…` | 1980B / `fe3eae6287f3351216746a567b7cf6525567950d20b504f9d1346a2945a3c026` |
| 补丁内 `scripts/check-deps.py` | 13336B / `4c69fae5…` | 13336B / `4c69fae51257dd2eb79958ed95148164e64acc6b8e1ad975c7c266c29119e34b` |

- `sha256sum -c SHA256SUMS.txt`：**22/22 OK**（exit 0；19 evidence 文件 + 3 顶层交付文件）。
- `FILES.tsv` 22 条数据行逐项字节/哈希与目录一致；目录 24 文件 = 上述 22 + `FILES.tsv` + `SHA256SUMS.txt`；无缺失、无未列额外文件。
- 与中间态 `1ed98fa8…/68a04ce6…` 不同，本节只认可最终版 `60e9af86…`。

### 8.2 干净应用与两次 `cmp`

```bash
DELIVERY=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries
rm -rf /workspace/t-v11-verify/repo-v4 && mkdir -p /workspace/t-v11-verify/repo-v4
cd /workspace/t-v11-verify/repo-v4 && git init -q
git apply --check "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch" && git apply "$DELIVERY/T-I10/T-I10-workspace-skeleton.patch"   # 0 / 0
git apply --check "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch" && git apply "$DELIVERY/T-I11/T-I11-sqlite-ledger.patch"           # 0 / 0
cmp -s docs/rust-rewrite/ledger-format.md "$DELIVERY/T-I11/ledger-format.md"; echo $?          # 0
cmp -s docs/rust-rewrite/workspace-skeleton.md "$DELIVERY/T-I11/workspace-skeleton.md"; echo $? # 0
sha256sum -c "$DELIVERY/T-I11/evidence/sha256sums-clean.txt"                                   # 30/30 OK, exit 0
```

- T-I10 + 最终 T-I11 补丁 `--check` / `apply` 均 exit 0，应用后 30 文件。
- 两份文档独立 `cmp` 均 exit **0**（逐字节一致），哈希 `914ee72f…` / `661742ea…` 与共享交付件一致。
- `evidence/sha256sums-clean.txt` 在本次干净仓库复核 30/30 OK。

### 8.3 构建、测试与 `1 ignored` 真实性

```text
cargo check --workspace --all-targets --locked   -> exit=0
cargo test  --workspace --locked                 -> exit=0
  1 (dao-core lib) + 5 passed + 1 ignored (ledger_concurrency) + 13 (ledger_fixtures)
  + 1 (dao-ipc-protocol) + 1 (dao-plugin-sidecar) + 1 (dao-standalone)
  = 22 passed / 0 failed / 1 ignored
```

- 全仓 `grep -rn '#\[ignore' crates/` 仅 **1 处**：`crates/core/dao-core/tests/ledger_concurrency.rs:180` 的 `crash_child_helper`；`#[should_panic]` 0 处。交付 23 个用例（22 passed + 1 ignored）与文档 §6.1 一致。
- 父测试 `crash_mid_transaction_rolls_back_on_recovery` 实际构造：`Command::new(current_exe)` 传 `--exact crash_child_helper --ignored --nocapture` 并注入 `DAO_LEDGER_CRASH_DB` / `DAO_LEDGER_CRASH_MODE=1`；父测试断言子进程 `status.success()`，随后验证 `mem-crash`/`rev-crash-1` 不存在且 `mem-existing` 完好。测试日志显示父测试 `ok`。
- 独立验证 ignored 子进程确实执行（不是 no-op）：取测试可执行体，对无业务表的 SQLite 库设置 env 后运行 `--exact crash_child_helper --ignored --nocapture`，子进程 exit **101** 并因 `INSERT INTO roots` 缺表 panic；对有效账本运行则 exit 0 且未提交行不落盘。证明 `--ignored` 分支真实运行且执行了未提交事务写入。
- 交付 `evidence/cargo-test.log` 与本次重跑一致（22/0/1 ignored）。

### 8.4 T-G11 九项修复逐项核对

| 项 | 结论 | 独立证据 |
|---|---|---|
| T-G11-04 | 通过 | `fixtures_v9_to_v12...` 对 8 个账本夹具、6 张表（roots/revisions/ingest/erasure_rules/facet_schemas/aliases）逐表逐记录同时断言结构体相等与 `stored.to_json() == *record`；并用 `tables[table].is_object()` 强制 6 表均存在（不再 `if let Some` 静默跳过）。文档 §6.1 已改为准确描述（专项擦除/历史/retired 明确仅在 v12 boundary 断言）。 |
| T-G11-05 | 通过 | 新增 `corrupted_json_and_version_fixtures_are_read_directly`：`invalid-json.json`、`truncated.json` 直接读文件文本并断言 `serde_json::from_str` 失败（truncated 另断言未以 `}` 结束）；`version-8.json`/`version-13.json` 直接 `load_fixture` 并断言 `domain`、`domainVersion`（8/13）、`tables` 对象，再以夹具 `domainVersion` 写 ledger_meta 并断言 `LedgerFormatVersionUnsupported`。另保留等价新格式损坏构造断言 `MEMORY_STORE_QUARANTINED`；文档 §6.1 明确披露“3 直读记录 + 4 直读/解析断言”及原因。 |
| T-G11-06 | 通过 | 新增 `governance_all_18_codes_trigger_and_full_order`：逐类触发 score/measure/derived/stance/episodeRef/window/alias/ingest/supersedes 并收集 violations；断言覆盖全部 18 个写侧码（独立脚本复核：exact-order 断言覆盖 18/18，`missing=[]`），且 `stable_code_strings_match_contract_enum` 断言 `WRITE_SIDE_IMPLEMENTED` 与 18 项 `WRITE_SIDE_CODE_ORDER` 完全相等（完整顺序）。 |
| T-G11-07 | 通过 | 文档 §6.2 已列出 4 个实际候选（env + env/synthetic fallback、`CARGO_MANIFEST_DIR/.../fixtures/...`、`/workspace/fixtures/...`、共享 T-B02 绝对路径），与 `tests/common/mod.rs` 实现一致（该文件哈希与上轮相同）。 |
| T-G11-08 | 通过 | 独立运行 `check-deps.py`：首行 `TARGET=x86_64-unknown-linux-gnu`；tier1 direct=3 / external=16 PASS，tier2 lock=31 PASS，tier3 actual=16 且 `tier3_crosscheck_vs_tier1=MATCH PASS`，`RESULT=PASS`；`--target x86_64-pc-windows-msvc` 同样 16/31/16 且 MATCH、首行 TARGET 为 Windows；补丁内脚本哈希 `4c69fae5…` 与申报一致。文档已统一三档口径并说明未过滤 26 不参与判定。 |
| T-G11-09 | 通过 | `deny.toml` 实际 `[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`；独立运行 `cargo deny check` exit 0（advisories/bans/licenses/sources 全 ok，licenses 25 notes；cargo-deny 0.22.3 无 CLI `--target` 覆盖，目标图由 deny.toml 双目标配置驱动）。文档明确写出 wasm32-* 未纳入 deny 目标图、其许可证已登记但待用户确认，以及 Windows 仅完成依赖图/许可证检查、未做本地构建运行实测。 |
| T-G11-10 | 通过 | 文档 §5.2/§5.3 明确新码已按 U-04 裁定登记于 T-C01 §6.6（独立核对 T-C01 确有 §6.6 与 `LEDGER_FORMAT_VERSION_UNSUPPORTED`）；不再表述为待裁定。 |
| T-G11-11 | 通过 | `FILES.tsv` 22 条数据行逐项存在且字节/哈希全部匹配，目录无未列文件；`SHA256SUMS.txt` 22/22 OK；文档 §9 证据列表改为实际 19 个 evidence 文件，幽灵 `clean-verify.log` 已移除（仅保留一句说明已移除，T-I10 历史日志指向 T-I10/evidence 并标注 SUPERSEDED）。 |
| T-G11-12 | 通过 | 文档 §3.2 已拆分为必填/可选字段并注明显式 `null` 不接受；`derivedFrom` 明确至少 1 项且每项 1..256；§5.4 `MISSING_SCALE` 注明 measure 仅在字段存在且空白时触发；§4.4 明确 alias 容量按 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang))` 六维聚合；与未改动的 `model.rs`/`store.rs` 源码一致。 |
| T-G11-14 | 通过 | `crash_child_helper` 标记 `#[ignore = "..."]`，父测试显式传 `--ignored`（并已独立验证子进程真实执行）；重复 revision 注释改为“`Duplicate revision id is rejected before root upsert; root stays at generation 1.`”；测试改用 `DOMAIN_VERSION` 常量替代硬编码 12；文档测试计数更新为 23 用例（22 passed / 1 ignored）。 |

### 8.5 范围、实现身份与修改型 hunk

- **实现代码哈希与上轮一致（8/8）**：

```text
SAME crates/core/dao-core/src/ledger/error.rs      57ef1891…
SAME crates/core/dao-core/src/ledger/governance.rs 9d8ebddc…
SAME crates/core/dao-core/src/ledger/mod.rs        45916d6c…
SAME crates/core/dao-core/src/ledger/model.rs      18e1004b…
SAME crates/core/dao-core/src/ledger/schema.rs     754e9cee…
SAME crates/core/dao-core/src/ledger/store.rs      ae4e4a01…
SAME crates/core/dao-core/src/lib.rs               876f4f8c…
SAME crates/core/dao-core/tests/common/mod.rs      127ea703…
```

- 与上轮验证树（`repo-v2`，30 文件）全树 diff：仅 6 个文件变化——`tests/ledger_concurrency.rs`、`tests/ledger_fixtures.rs`、`deny.toml`、`docs/rust-rewrite/ledger-format.md`、`docs/rust-rewrite/workspace-skeleton.md`、`scripts/check-deps.py`；其余 24 文件逐字节一致。实现代码、common/mod.rs、Cargo.lock、dao-core Cargo.toml、lib.rs 均未变。
- 最终补丁 16 个 `diff --git` = **10 个新增文件 + 6 个修改文件**；无删除/重命名/二进制/模式变更。

新增文件（10）：`crates/core/dao-core/src/ledger/{error,governance,mod,model,schema,store}.rs`、`crates/core/dao-core/tests/{common/mod,ledger_concurrency,ledger_fixtures}.rs`、`docs/rust-rewrite/ledger-format.md`。

修改文件及全部 hunk：

| 文件 | hunk 数 | hunk 头 | 说明 |
|---|---:|---|---|
| `Cargo.lock` | 2 | `@@ -2,9 +2,30 @@`、`@@ -28,3 +49,244 @@` | 与上轮一致 |
| `crates/core/dao-core/Cargo.toml` | 1 | `@@ -4,7 +4,10 @@` | 与上轮一致 |
| `crates/core/dao-core/src/lib.rs` | 1 | `@@ -1,9 +1,11 @@` | 与上轮一致 |
| `deny.toml` | 1 | `@@ -1,17 +1,20 @@` | 增加 Windows MSVC 目标与 wasm 未覆盖注释 |
| `docs/rust-rewrite/workspace-skeleton.md` | 9 | `@@ -1,75 +1,59 @@`、`@@ -85,10 +69,10 @@`、`@@ -98,25 +82,28 @@`、`@@ -127,15 +114,15 @@`、`@@ -145,83 +132,47 @@`、`@@ -237,102 +188,110 @@`、`@@ -344,14 +303,14 @@`、`@@ -359,19 +318,16 @@`、`@@ -383,184 +339,141 @@` | 文档同步与 T-I10 旧事实清理 |
| `scripts/check-deps.py` | 4 | `@@ -1,10 +1,21 @@`、`@@ -13,12 +24,16 @@`、`@@ -36,13 +51,72 @@`、`@@ -60,102 +134,200 @@` | T-G11-08 三档口径与 `--target` 支持（脚本哈希与申报一致） |

- 结论：无夹带额外路径或实现改动；`scripts/check-deps.py` 变更为 T-G11-08 预期修复。

### 8.6 审计与最终结论

```text
$ cargo deny check
advisories ok, bans ok, licenses ok, sources ok      # exit=0（Linux x64 + Windows x64 MSVC 目标图）
$ cargo audit
Loaded 1663 security advisories
Scanning Cargo.lock for vulnerabilities (35 crate dependencies)   # exit=0, 0 vulnerabilities
```

**最终结论：通过。** 最终唯一版本取件/自洽、干净应用、两次 `cmp`、`cargo check/test`（22 passed / 0 failed / 1 ignored，且 ignored 仅 `crash_child_helper` 且父测试 `--ignored` 真实执行）、T-G11 九项修复、check-deps 三档（Linux/Windows 均 16/31/16 MATCH）、deny/audit、实现身份与补丁范围均通过；0 个验收失败项。

**未闭合项（均非阻塞）**

| 编号 | 状态 | 说明 |
|---|---|---|
| U-01 | 仍未闭合（非阻塞） | 新增依赖许可证清单待用户确认（`MIT`+`Zlib` 临时白名单；文档多处标注） |
| U-02 | 仍未闭合（非阻塞） | 后续任务范围：旧格式迁移 T-I13；outbox 状态机/erasure purge/alias purge/单写者拒绝/Windows 说明转 T-I22；业务工具、Remote、UI、回忆/冷库等未实现且文档已列明 |
| U-07 | 仍未闭合（非阻塞，已披露） | `wasm32-*` 未纳入 `cargo deny` 目标图（许可证已登记，`cargo audit` 覆盖 lockfile 全量 35 包）；Windows x64 仅完成依赖图/许可证目标检查，未做本地构建/运行实测（由用户本地实测） |
| U-08 | 仍未闭合（非阻塞，低优先技术债） | T-G11-13 未使用公共 API/冗余分支/SQL 重复为后续维护项，不属本轮九项验收阻塞 |
| U-03/U-04/U-05/U-06 | **已闭合** | 4 损坏夹具直读、新码 §6.6 登记、依赖三档口径、测试计数/注释口径均已在最终树修复并独立复核 |

最终版证据（本沙箱）：`/workspace/t-v11-verify/repo-v4/`（T-I10 + 最终 T-I11 干净应用）、`v4-cargo-check.log`、`v4-cargo-test.log`、`v4-cargo-deny.log`、`v4-deny-linux.log`、`v4-deny-windows.log`、`v4-cargo-audit.log`、`v4-deps-linux.log`、`v4-deps-windows.log`、`v4-child/`。

---

## 9. 最终收口稿定向复核（R-01/R-02/R-03 收尾，2026-12-20）

> 说明：§8 的 `60e9af86…` 版本已被本次收口稿（`281d4a48…`）取代；本稿仅改文档与 `deny.toml` 注释，未改实现/测试/脚本。已按 R-02 同步更新本报告头部导航：**§1–§7 为历史快照，当前最终版以 §8 及本节（§9）为准**。

### 9.1 取件与自洽（当前最终版）

| 项 | 申报/实测 |
|---|---|
| `deliveries/T-I11/` | **24 文件 / 462753 字节**（与申报一致） |
| `T-I11-sqlite-ledger.patch` | 358505B / `281d4a48bc38d09a374798c2a6622ed19904776fc38c53e3ebea733808db42ba` |
| `ledger-format.md` | 43939B / `7e2e997b0bef5258e167eb707e9334fc526f52e96323c2a41a345e1073f35a2c` |
| `workspace-skeleton.md` | 37081B / `8827f5277c25f7a3a4293ff5da58e21be0bf6e917f1a77db9f19aedda7c0fe52` |
| `FILES.tsv` | 2068B / `12847c859d3928795510de13855f39e999c16f864bbe59cb5e0186c2c1efaff8` |
| `SHA256SUMS.txt` | 1980B / `84a4ac4416bcb6e05e67d03c12a1f7ece17964193ed61581c6b97cfa1cdbcb58` |

- `sha256sum -c SHA256SUMS.txt`：**22/22 OK**（exit 0）。
- `FILES.tsv` 22 条数据行逐项存在、字节与哈希全部匹配；目录 24 文件，无缺失/额外文件。

### 9.2 R-01 复核（依赖明细单一权威 + deny 注释）

**(1) `ledger-format.md` §7「31 包全量明细表」逐行核对**

独立解析 §7 表格并与 `Cargo.lock`、`evidence/deps.log`（tier2-lock 段）及 `cargo metadata`/`cargo tree` 逐项比对：

- **行数**：31 行，唯一包名 31（无重复、无漏项、无多余）。
- **包名/版本**：与 `Cargo.lock` 31 个外部包**集合一致、版本逐项一致**（`missing=[] / extra=[] / version mismatches=[]`）。
- **类别**（与 metadata/tree 实测一致）：

| 类别 | 行数 | 核对 |
|---|---:|---|
| `normal（直接）` | 3 | `rusqlite`、`serde_json`、`unicode-normalization` |
| `normal（Linux x64 目标编译传递）` | 13 | 与 `cargo tree --target x86_64-unknown-linux-gnu` 16 个外部包（3 直接 + 13 传递）完全相等；Windows 目标同为这 16 个 |
| `normal（非 Linux 目标条件边，cfg(any())）` | 6 | `serde`、`serde_derive`、`proc-macro2`、`quote`、`syn`、`unicode-ident`；metadata 中由 2 条 `cfg(any())` 目标边（`serde_json→serde`、`serde_core→serde_derive`）门控，剔除后恰少这 6 包 |
| `normal（非 Linux 目标条件边，wasm）` | 4 | `rsqlite-vfs`、`sqlite-wasm-rs`、`thiserror`、`thiserror-impl`；对应 `libsqlite3-sys→sqlite-wasm-rs` 的 wasm 目标边 |
| `build-only` | 5 | `cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg` |
| **合计** | **31** | 3+13+(6+4)+5 |

- **许可证**：31/31 与 `evidence/deps.log` 的 `tier2-lock` 许可证字段逐项一致（`license mismatches=[]`）；独立重跑 `check-deps.py` 输出与交付 `evidence/deps.log` **逐字节一致**（diff exit 0）。

**(2) 单向指引**

- `workspace-skeleton.md` §5.2 明确「逐包明细唯一入口：完整 31 包全量明细表见 `ledger-format.md` §7」；§5.3 明确「逐包 31 包明细不在本节展开：唯一权威明细表见 `ledger-format.md` §7」，本文件仅保留口径/汇总，不再复制逐包表。
- `ledger-format.md` §7 自己承载 31 包表，不再指向 `workspace-skeleton.md` 索要逐包明细（仅说明 workspace 保留口径说明与汇总数字）。明细指引为**单向**（workspace-skeleton → ledger-format §7）。

**(3) `deny.toml` 注释 6 个 `cfg(any())` 包名**

- 注释列出的 6 个包名 `serde、serde_derive、proc-macro2、quote、syn、unicode-ident` 与 `cargo metadata` 实测最终被 `cfg(any())` 目标边排除的 6 个包**完全一致**（4 个 wasm 包另列为 wasm-only 可选链）；未发现错名/漏名。
- 说明：metadata 中直接带 `cfg(any())` 的边为 2 条，6 是经其可达的包数；注释称「6 个 cfg(any()) 条件边（包名…）」属措辞精度小瑕，包名事实正确，不构成阻塞。

### 9.3 R-03 复核（ingest 可选性）

`ledger-format.md:97` 与参照本体 `contracts.ts:307-335`（`ingestRecordSchema`）逐项对照：

| 字段 | contracts.ts | 文档 :97 | 判定 |
|---|---|---|---|
| `candidate` | `.optional()` | 可选 | 一致 |
| `candidates` | `.array().max(8).optional()` | 可空数组 ≤8 | 一致 |
| `dedupe` | `.optional()`（`canonicalMemoryId` 非空、`at` 非负 int） | 可选，同约束 | 一致 |
| `leaseUntil` | `.nonnegative().optional()` | 可空 ≥0 | 一致 |
| `nextAttemptAt` | `.nonnegative().optional()` | 可空 ≥0 | 一致 |
| `resultRevisionId` | `z.string().optional()` | 可选字符串，允许空串 | 一致 |
| `error` | `.max(512).optional()` | 可选字符串 ≤512 | 一致 |

必填字段 `operationId/tenantId/sourceRef/extractorVersion/changeReason/status/attempt` 与 contracts 一致；候选 `subjectId/facetId/body` 必填、`objectType/space/subjectLabel/facetLabel/lang/aliases` 可选（`aliases` max 4、每项 1..64）亦与 `ingestCandidateSchema`（contracts.ts:290-304）一致；显式 `null` 不被接受与 `model.rs` `Option` 解析行为一致。**无标错必填/可选。**

### 9.4 其余不回归复核

- **干净应用**：T-I10 + 新 T-I11 `git apply --check/apply` 均 exit 0；30 文件；应用后两份文档与共享件 `cmp` 均 exit **0**（哈希 `7e2e997b…` / `8827f527…`）；`evidence/sha256sums-clean.txt` 30/30 OK。
- **范围**：与 §8 树（`repo-v4`）diff 仅 3 个文件变化——`deny.toml`、`docs/rust-rewrite/ledger-format.md`、`docs/rust-rewrite/workspace-skeleton.md`；其余 27/30 文件逐字节一致。实现源码（error/governance/mod/model/schema/store、lib.rs）、`tests/common/mod.rs`、`tests/ledger_fixtures.rs`、`tests/ledger_concurrency.rs`、`scripts/check-deps.py` 等均未变。补丁仍 16 项 = 10 新增 + 6 修改，修改型 hunk 头与 §8.5 表一致（仅 `deny.toml` 注释行、两份文档内容变化），无删除/重命名/二进制/夹带。
- **构建/测试**：`cargo check --workspace --all-targets --locked` exit 0；`cargo test --workspace --locked` exit 0，**22 passed / 0 failed / 1 ignored**；全仓 `#[ignore]` 仍仅 `crates/core/dao-core/tests/ledger_concurrency.rs:180` 的 `crash_child_helper`，父测试代码未变（`--ignored` 拉起并校验退出码，§8.3 已验证真实执行）。
- **check-deps**：Linux 默认：首行 `TARGET=x86_64-unknown-linux-gnu`，tier1 direct=3 / external=16 PASS，tier2 31 PASS，tier3 16 且 MATCH PASS；`--target x86_64-pc-windows-msvc` 首行对应，tier1 3/16、tier2 31、tier3 16 MATCH，均 exit 0。
- **deny/audit**：`cargo deny check` exit 0（advisories/bans/licenses/sources 全 ok）；`cargo audit` exit 0（1663 advisories，35 lock 包，0 漏洞）。

### 9.5 收口结论与未闭合项

**结论：干净 / 通过。** 最终收口稿取件/自洽、R-01（31 包明细唯一权威表 + 单向指引 + deny 注释 6 包名）、R-03（ingest 可选性）、R-02（报告头部最终版指引）均已闭合；干净应用/两次 cmp/check/test（22 passed / 0 failed / 1 ignored，ignored 仅 crash_child_helper 且父测试 `--ignored` 拉起）/check-deps 三档/deny/audit/范围均无回归；0 个阻塞项。

未闭合项（均非阻塞，沿用 §8.6）：

| 编号 | 状态 | 说明 |
|---|---|---|
| U-01 | 仍未闭合（非阻塞） | 许可证清单待用户确认（`MIT`+`Zlib` 临时白名单；文档已标注） |
| U-02 | 仍未闭合（非阻塞） | 后续任务范围（T-I13 迁移；T-I22 outbox/purge 等；业务工具/Remote/UI/回忆/冷库） |
| U-07 | 仍未闭合（非阻塞，已披露） | `wasm32-*` 未纳入 `deny` 目标图（许可证已登记、audit 覆盖 lock 全量）；Windows x64 仅依赖图/许可证目标检查，未本地构建运行实测 |
| U-08 | 仍未闭合（非阻塞，低优先技术债） | T-G11-13 未测试公共 API/冗余分支/SQL 重复为后续维护项 |
| R-01/R-02/R-03 | **已闭合** | R-01 31 包唯一权威表与单向指引、deny 注释 6 包名；R-02 报告头部最终版导航；R-03 ingest 可选性逐项对齐 contracts.ts |

本轮证据（本沙箱）：`/workspace/t-v11-verify/repo-v5/`、`v5-cargo-check.log`、`v5-cargo-test.log`、`v5-cargo-deny.log`、`v5-cargo-audit.log`、`v5-deps-linux.log`、`v5-deps-windows.log`。
