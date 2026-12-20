# T-V22 独立验证报告 — T-I22 账本状态机与清理交付

| 项 | 值 |
|---|---|
| 任务卡 | T-V22 — 独立验证 T-I22 账本状态机与清理交付 |
| 验证角色 | dsh-test-engineer（独立执行，不引用实现方自述） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `docs/deliveries/T-I22/`：24 文件 / 292397B；补丁 `T-I22-ledger-lifecycle.patch` 200217B / `305d8a47222939f4a16a058cf6834ff626de1abfe65e8b212f07495bc033cde9`（DR-02 微调版，取代 `8e147f26…`）；文档 `ledger-lifecycle.md` 54081B / `845d53d4adff81fc71c2ae4c1d4f46df39ff766c8e7d68ca20618bc97a7d310a`；`FILES.tsv` `e66a3042…`；`SHA256SUMS.txt` `2cc153ae…` |
| 契约基线 | `docs/deliveries/T-C01/contract-baseline.md` 131867B / `3d69092dbf96abb7347ff3d230fcceb657b2e9aa8137d800b45692d6209cdbd7`（§6.6 = 5 个新格式码，`ledger_new=5`）；T-C01 补丁 133396B / `355f2b4f…` |
| 裁定记录 | `docs/dao-rust-adjudication-t-g11-2026-12-20.md` 16918B / `715280278ba91fff8e3e80568d68744d223065d9c05c37793cced7bd846dd76e` 【外部历史】 |
| 上游基线 | T-I10 补丁 `09e56adf…`；T-I11 补丁 `281d4a48bc38d09a374798c2a6622ed19904776fc38c53e3ebea733808db42ba`（358505B） |
| 环境 | Debian 13 x86_64（内核 x86_64），`gcc 14.2.0`、`GNU Make 4.4.1`、`rustc/cargo 1.100.1 (20ddd0171 / 3acc79c0c)`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`、`python3 3.13`；按 T-B01 §8 装置（本沙箱需经 `http://127.0.0.1:18080` 代理装 apt，rustup 走直连） |
| 唯一主交付物 | 本文件 `governance/T-V22/T-V22-ledger-lifecycle-verify.md` |

---

## 1. 结论

**通过。**

8 条验收条件与 2 条补充口径全部由本人独立执行的命令输出满足：取件一致（24 文件 / 292397B / `sha256sum -c` 22/22 OK）、T-I10 → T-I11(`281d4a48…`) → T-I22 干净应用（`--check`/`apply` 全 exit 0）、`cargo check` exit 0、`cargo test --workspace --locked` 53 用例 / 52 passed / 0 failed / 1 ignored（唯一 ignored 为 T-I11 崩溃子进程辅助且被子测试以 `--ignored` 拉起）、关键行为由我自建探针独立复现、4 个新码字符串与文档/实现逐字一致且已在契约 §6.6 登记（`ledger_new=5`）、依赖/unsafe/deny/audit 与冻结文档零漂移、补丁未夹带 `ledger-format.md` / `workspace-skeleton.md` 改动。

非阻塞遗留 3 项（U-01 输入不可得、U-02/U-03 低优先措辞与测试设计），均不改变结论，详见 §5。

---

## 2. 逐条验收（命令、退出码、关键输出）

### 条件 1 取件一致性 — **通过**

```bash
$ find docs/deliveries/T-I22 -type f | wc -l
24
$ find docs/deliveries/T-I22 -type f -printf '%s\n' | awk '{s+=$1} END {print s}'
292397
$ cd docs/deliveries/T-I22 && sha256sum -c SHA256SUMS.txt
（22 行 OK；EXIT=0）
$ sha256sum T-I22-ledger-lifecycle.patch ledger-lifecycle.md FILES.tsv SHA256SUMS.txt
305d8a47222939f4a16a058cf6834ff626de1abfe65e8b212f07495bc033cde9  T-I22-ledger-lifecycle.patch
845d53d4adff81fc71c2ae4c1d4f46df39ff766c8e7d68ca20618bc97a7d310a  ledger-lifecycle.md
e66a3042ea7ef3f0a157c505f1f3386b853d174a3c7e456a809ce95811cd4225  FILES.tsv
2cc153ae1198d66c209b26a9ef616acbfe5cefa1ea13348802da3c13eca71405  SHA256SUMS.txt
```

`FILES.tsv` 逐行复算（22 数据行，排除 `FILES.tsv`/`SHA256SUMS.txt` 自身）：

```text
rows=22 bad=0
declared=22 actual=22 extra=[] missing=[]
```

字节/哈希与申报完全一致；文件数与总字节数与任务卡（24 / 292397B）一致。

### 条件 2 干净应用 — **通过（其中旧基线一版受环境限制，见 U-01）**

在自建空 git 仓库 <历史工作区>/verify/repo2 顺序应用：

```text
T-I10        git apply --check → exit 0；apply → exit 0；files=20
T-I11 281d4a48 git apply --check → exit 0；apply → exit 0；files=30
T-I22 305d8a47 git apply --check -v → 12 文件全部 "Checking patch …" 无报错，exit 0
T-I22 apply → exit 0；files=38
```

应用后仓库内 `docs/rust-rewrite/ledger-lifecycle.md` 哈希 = `845d53d4…`，与交付副本逐字节一致。

对「T-I22 对新版 T-I11 是否仍可干净应用」的独立判定：**可**。除实测外，另有等价性证据 —— T-I22 仅修改 4 个既有文件，其 `index` 基线 blob 与本仓库（T-I11 `281d4a48…`）实测对象哈希逐一相等：

```text
error.rs 35daaf24…（补丁 index 35daaf2）   mod.rs 30cc2ee3…（30cc2ee）
store.rs 9e04ea06…（9e04ea0）               lib.rs 592f8eaa…（592f8ea）
```

即两版 T-I11 仅文档差异、而 T-I22 不触碰任何文档（见条件 8），故对旧基线 `60e9af86…` 的应用结果与实测一致（U-01 说明该旧补丁本环境不可得）。

### 条件 3 构建与测试 — **通过**

```bash
$ cargo check --workspace --all-targets --locked
    Finished `dev` profile … in 14.55s        CHECK_EXIT=0
$ cargo test --workspace --locked              TEST_EXIT=0
```

逐套结果（`test result` 行）：

| 测试目标 | running | 结果 |
|---|---:|---|
| dao_core unittests | 1 | 1 passed / 0 ignored |
| tests/alias_cascade.rs | 5 | 5 passed |
| tests/erasure_lifecycle.rs | 10 | 10 passed |
| tests/ledger_concurrency.rs | 6 | 5 passed / 1 ignored |
| tests/ledger_fixtures.rs | 13 | 13 passed |
| tests/ledger_writer_lock.rs | 6 | 6 passed |
| tests/outbox_lifecycle.rs | 9 | 9 passed |
| dao-ipc-protocol / dao-plugin-sidecar / dao-standalone 单元 | 1+1+1 | 各 1 passed |
| Doc-tests（2 个 crate） | 0 | 0 passed |

合计 `test ... ... ok|ignored` 计 53 条，`passed=52 failed=0 ignored=1`，与申报「53 用例、52 passed / 0 failed / 1 ignored」一致。

ignored 唯一性与其被拉起：

```text
test crash_child_helper ... ignored, spawned child helper only; invoked with --ignored by crash_mid_transaction_rolls_back_on_recovery
tests/ledger_concurrency.rs:138-141  Command::new(current_exe).arg("--exact").arg("crash_child_helper").arg("--ignored")…
tests/ledger_concurrency.rs:142-146  assert!(output.status.success(), "crash child should exit 0: …")
```

即唯一 ignored 确为 T-I11 的崩溃子进程辅助，且被父测试以内建测试可执行文件的 `--ignored` 真正拉起并断言退出码；若未拉起则父测试 `crash_mid_transaction_rolls_back_on_recovery` 不可能通过（该用例实测 ok）。

### 条件 4 覆盖真实性抽查 — **通过（自建探针独立复现）**

先逐套实跑四个新增测试文件（`--nocapture --test-threads=1`），30 条全 `ok`；随后**不依赖实现方测试**另写探针（`tests/zz_verify_probe.rs`，验证后已移出，日志保留），直接以公开 API 复现：

```text
running 7 tests
test probe_alias_cascade_failure_rolls_back_transaction ... ok
test probe_lock_child_hold ... ignored          （子进程辅助）
test probe_lock_child_try_open ... ignored      （子进程辅助）
test probe_lock_recovers_after_holder_process_exit ... ok
test probe_outbox_idempotent_enqueue_and_illegal_transition_string ... ok
test probe_purge_irreversible_and_no_resurrection ... ok
test probe_second_process_writer_rejected_with_string_code ... ok
test result: ok. 5 passed; 0 failed; 2 ignored          PROBE_EXIT=0
```

逐项对应（每条均有实际执行）：

| 抽查点 | 复现方式 | 关键结果 |
|---|---|---|
| outbox 合法迁移 | 交付用例 `outbox_enqueue_idempotent_lease_extract_stage_complete_flow` 实跑 ok（完整合法链路）；探针独立复现同源重复 `enqueue` 返回同一 operation id | 合法链路无错误码，状态逐级推进 |
| outbox 非法迁移拒绝 | 探针：`pending` 上直接 `complete` | `error.code().as_str() == "LEDGER_OUTBOX_TRANSITION_INVALID"`（交付用例另覆盖 pending/committed/dead_lettered 多起点） |
| 过期租约回收 | `outbox_boundary_fixture_reclaims_expired_lease_and_fail_dead_letters` ok；`outbox_staging_reconcile_and_expired_lease_survive_restart` ok | 回收后再次 `lease` 成功、重启后仍成立 |
| 退避/死信 | `outbox_retry_backoff_then_dead_letter` ok | 重试达上限转入 dead_lettered |
| 幂等 | 探针：同 `(scope, sourceRef, extractorVersion)` 连续 `enqueue` 两次 | 两次返回同一 operation id；`outbox_settle_and_record_dedupe_idempotency` ok |
| purge 两阶段不可逆 | 探针：`mark → purge` 后再次 `purge` / `rollback_erasure_mark` / `mark_erasure` | 三者均 `LEDGER_PURGE_ALREADY_COMPLETED` |
| 重启不复活 | 探针：关闭并重开库后 | `get_root` 仅剩 `status=deleted` 的 tombstone 根、`head_revision_id` 命中 `is_purge_tombstone`；`read_memory` → `MemoryNotFound`；`get_revision(rev-1/rev-2)` 均 None；裸 SQL 计 `status<>'deleted'` 根数 = 0 |
| 规则先写后标记间隙恢复 | 交付用例 `erasure_recovers_when_crash_happened_between_rule_and_mark` ok（`apply_erasure` 规则落库、root 仍 active；重开后规则仍隐藏读，再 `mark_erasure`/`purge_erasure` 完成清理且重开不复活） | 规则不受损、mark 可补齐、purge 后 1 条正文删除 |
| alias 级联失败整事务回滚 | 探针自建 `BEFORE DELETE ON revisions` ABORT 触发器注错（交付用例用 `aliases` 表触发器，两者互补） | `MEMORY_PURGE_INCOMPLETE`；root 仍 `deleted` 且 head 未变、正文 revision 仍在、tombstone 未插入 |
| 单写者拒绝（第二进程） | 探针：父进程持锁，子进程（独立进程，`--exact --ignored`）尝试 `Ledger::open` | 子进程输出 `PROBE_CHILD_CODE=LEDGER_WRITER_LOCKED` + `PROBE_CHILD_OK`，退出 0 |
| 持锁进程退出后锁可恢复 | 探针：子进程持锁后 `mem::forget` + `exit(0)`；父进程先被拒（字符串断言）再重开 | 重开成功，既有 memory 可读、新 memory 可写 |

另有独立码字符串探针（一次运行，日志 `code-strings.log`）：

```text
ROLLBACK_UNAVAILABLE=LEDGER_ERASURE_ROLLBACK_UNAVAILABLE
PURGE_ALREADY=LEDGER_PURGE_ALREADY_COMPLETED
test result: ok. 1 passed; 0 failed
```

### 条件 5 错误码 — **通过**

文档 §7 与实际实现/测试逐字对照：

| 码 | 文档 §7 | 实现 `error.rs` | 测试断言 |
|---|---|---|---|
| `LEDGER_OUTBOX_TRANSITION_INVALID` | §7.2 #1 | `:63` | `outbox_lifecycle.rs:447-448`（枚举 + `as_str`） |
| `LEDGER_PURGE_ALREADY_COMPLETED` | §7.2 #2 | `:64` | `erasure_lifecycle.rs:289/339/502/506`（枚举）；字符串由本人探针断言 |
| `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE` | §7.2 #3 | `:65` | `erasure_lifecycle.rs:191/496`（枚举）；字符串由本人探针断言 |
| `LEDGER_WRITER_LOCKED` | §7.2 #4 | `:66` | `ledger_writer_lock.rs:30-31,54,90,141`（枚举 + `as_str`） |
| `MEMORY_PURGE_INCOMPLETE` | §7.1（基线 #29） | `:61` | `erasure_lifecycle.rs:614`（枚举 + `as_str`） |
| `MEMORY_SCOPE_DENIED` | §7.1（基线 #32） | `:62` | `erasure_lifecycle.rs:481`（枚举 + `as_str`） |

登记状态（按最新裁定口径核对）：契约基线 131867B / `3d69092d…`，§6.6 表 5 行且 `ledger_new=5`（自检输出行 `codes: MEMORY=40 ledger_new=5 governance=21 refusal=4 embedding=10`），DR-02 对齐说明（`:600`）指向 T-I22 文档 `845d53d4…`；裁定记录 16918B / `71528027…` §6.1 逐条登记这 4 个码并把 `MEMORY_PURGE_INCOMPLETE`(#29)/`MEMORY_SCOPE_DENIED`(#32) 归为按既有基线语义实现。**结论：4 个新码已登记，不属于「未登记新码」；实现字符串与文档一致。**

### 条件 6 边界与不回归 — **通过**

```text
$ python3 scripts/check-deps.py
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier2_external_total=31 PASS
tier3_external_total=16 PASS
tier3_crosscheck_vs_tier1=MATCH PASS
forbidden_dependencies=none PASS ; RESULT=PASS            DEPS_EXIT=0
$ bash scripts/check-unsafe.sh
forbid_unsafe_code=OK (4/4 crate roots) ; unsafe_token_occurrences=0 ; RESULT=PASS   UNSAFE_EXIT=0
$ cargo deny check
advisories ok, bans ok, licenses ok, sources ok              DENY_EXIT=0
$ cargo audit
Scanning Cargo.lock for vulnerabilities (35 crate dependencies)  AUDIT_EXIT=0
```

冻结项哈希/差异比对（T-I22 提交相对 T-I11 提交）：

```text
docs/rust-rewrite/ledger-format.md      7e2e997b…（与 T-I11 交付 7e2e997b… 一致，未改动）
docs/rust-rewrite/workspace-skeleton.md 8827f527…（与 T-I11 交付 8827f527… 一致，未改动）
crates/core/dao-core/src/ledger/schema.rs 754e9cee…（不在改动清单内；CREATE TABLE 仍为 ledger_meta + 六表）
Cargo.toml / Cargo.lock                 不在改动清单内（无新增依赖）
```

T-I11 原有 22 个用例仍全通过：`dao_core` 单元 1 + `ledger_concurrency` 5 passed/1 ignored + `ledger_fixtures` 13 + 三个 crate 单元各 1 = **22 passed / 1 ignored**。

### 条件 7 声明与事实一致 — **通过**

- 计数：文档称「新增 4 个测试文件 30 个测试（含 2 个子进程辅助）」「T-I11 基线 23 个用例（22 passed / 1 ignored）」「合计 53 用例（52 passed / 0 failed / 1 ignored）」—— 实测 5+10+6+9=30、22+1=23、52+1=53，全部可复现。
- 文件名/路径：抽取文档中 49 处反引号文件引用逐一落盘核对，**0 处无法解析**（含 `evidence/*.log`、`tests/*.rs`、`docs/deliveries/T-B01/env-baseline.md`、`deliveries/T-I11/T-I11-sqlite-ledger.patch`、`docs/dao-rust-adjudication-t-g11-2026-12-20.md`、T-B02 夹具 `outbox/outbox-natural.json`、`ledger/ledger-v12-boundary.json` 等）。 【外部历史】
- 基线哈希：文档第 7 行写明「复验基线为共享最新 sha256 `281d4a48bc38d09a374798c2a6622ed19904776fc38c53e3ebea733808db42ba`」，与实测 T-I11 补丁哈希**一致**（同处保留派单时 `1d941759…`，标注为派单时点，不构成冲突）。
- Windows：§6 标题即「Windows 路径与锁行为（说明；Windows 未实测）」，`:283` 明写「Windows x64 未构建、未运行、未实测……不构成 Windows 通过结论」，§6.3 列 6 类未验证项交 T-V30；结论行亦写「Windows 未实测」。**未发现把 Windows 写成已验证的表述。**

### 条件 8 补丁范围 — **通过**

```text
A crates/core/dao-core/src/ledger/erasure.rs      （新增 535 行）
M crates/core/dao-core/src/ledger/error.rs        （5 个修改型 hunk）
A crates/core/dao-core/src/ledger/lock.rs         （新增 129 行）
M crates/core/dao-core/src/ledger/mod.rs          （2 个 hunk）
A crates/core/dao-core/src/ledger/outbox.rs       （新增 566 行）
M crates/core/dao-core/src/ledger/store.rs        （28 个 hunk）
M crates/core/dao-core/src/lib.rs                 （1 个 hunk）
A crates/core/dao-core/tests/alias_cascade.rs
A crates/core/dao-core/tests/erasure_lifecycle.rs
A crates/core/dao-core/tests/ledger_writer_lock.rs
A crates/core/dao-core/tests/outbox_lifecycle.rs
A docs/rust-rewrite/ledger-lifecycle.md（唯一文档变更 = 新增本任务主交付物）
```

修改型 hunk 合计 **36 个**（error 5 + mod 2 + store 28 + lib 1），全部落在账本实现；**未修改 `ledger-format.md` / `workspace-skeleton.md`**，未改 `Cargo.toml`/`Cargo.lock`，未改 `schema.rs`。与旧版 `8e147f26…` 逐文件比对：`old files=12 new files=12，added=[] removed=[]，CHANGED: docs/rust-rewrite/ledger-lifecycle.md`——DR-02 微调确为纯文档。

### 补充口径（manager 追加两点）— **通过**

**(a) §7.2 与第 546 行裁定指引真实存在且指对。** `ledger-lifecycle.md:328` 标题「不在基线 40 个 `MEMORY_*` 内的新格式新增码（4 个；交付时待裁定，2026-12-20 已裁定登记）」；`:330` 裁定指引指向 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.1 与 `contract-baseline.md` §6.6，并明列 5 个新格式码（T-I11 `LEDGER_FORMAT_VERSION_UNSUPPORTED` + 本任务 4 个）；`:546`（§11.2 第 2 条）同口径复述。上游两处引用经我独立打开核对：裁定记录 §6.1 确登记这 4 个码并把 2 个基线码归为既有语义；契约 §6.6 确为 5 行、`ledger_new=5`。第 7 行基线哈希与 `281d4a48…` 一致（见条件 7）。 【外部历史】

**(b) 「未登记新码」不成立。** 4 个新码已作为新格式新增码登记于 §6.6，不属于未登记；文档「待裁定」属交付时点历史表述，已由 §7.2 指引 + §11.2 第 2 条 + 契约 §6.6 DR-02 对齐说明三重消除歧义（残留措辞见 U-02）。

---

## 3. 交付物

- 本报告：`governance/T-V22/T-V22-ledger-lifecycle-verify.md`（复制到共享 `governance/T-V22/`）。
- 验证现场（不属交付物）：`<历史工作区>/verify/repo2`（38 文件工作树）、`<历史工作区>/verify/logs/`（`cargo-test-final.log`、`probe.log`、`code-strings.log`、`test-*.log`）。

## 4. 验证证据索引

| 证据 | 位置 |
|---|---|
| 取件/哈希 | §2 条件 1 命令输出 |
| 应用日志 | `<历史工作区>/verify/logs`（另见本报告 §2 条件 2） |
| 构建测试 | `logs/cargo-test-final.log`（53 用例统计） |
| 独立探针 | `logs/probe.log`（5 passed / 0 failed / 2 ignored） |
| 码字符串探针 | `logs/code-strings.log` |
| 依赖/unsafe/deny/audit | 本报告 §2 条件 6 原始输出 |

## 5. 风险与未闭合项

| 编号 | 级别 | 内容 | 证据 | 影响/处置 |
|---|---|---|---|---|
| U-01 | 低（输入不可得） | 派单要求「T-I11 分别用 `60e9af86…` 与 `281d4a48…` 各试一次」，但环境内 `docs/deliveries/T-I11/` 仅有 `281d4a48…`（358505B），共享目录内检索无 `60e9af86…` 补丁文件 | `sha256sum deliveries/T-I11/T-I11-sqlite-ledger.patch` = `281d4a48…`；`grep -rl 60e9af86` 仅命中 T-I10/SUPERSEDED.md、T-I22 文档/补丁、T-G11/T-V11 报告，无补丁实体 | 旧基线一版无法实测。以「T-I22 修改文件的基线 blob 哈希（`35daaf2/30cc2ee/9e04ea0/592f8ea`）与 `281d4a48…` 工作树逐一相等 + T-I22 不含任何文档改动」证明两版应用结果等价；不判不通过。建议下次把旧基线补丁一并入共享目录 【外部历史】 |
| U-02 | 低（文档措辞） | `ledger-lifecycle.md:29`（摘要「4 个……标注“待裁定”」）与 `:537`（§11.1「新码列明待裁定 通过」）仍为历史措辞，未就近加「已裁定」指针；`:148/:226/:227/:262` 内联「（新码，待裁定 §7）」同理 | `grep -n "待裁定"` 输出 | §7.2 `:330` 的总括声明已覆盖「含 §2.7/§3.4/§5.1/§11.1 等处」，歧义已消除；按 manager 口径只记录不判不通过。建议 T-I22 后续把这些内联标注改为「已裁定，见 §6.6」 |
| U-03 | 低（测试计设计） | `ledger_writer_lock.rs:158 writer_lock_child_helper` 与 `erasure_lifecycle.rs:705 erasure_crash_child_helper` 未加 `#[ignore]`，无环境变量时直接 `return` 计为 passed；与 T-I11 `crash_child_helper` 的 ignored 处理不一致 | 两文件测试体首行均 `let Some(...) = env::var_os(...) else { return; }`；正常套件中显示 ok | 使「52 passed」含 2 个空跑辅助，计数语义略糊，但不虚增行为覆盖（两者在父测试中被真实拉起）。不影响验收结论；建议后续统一为 `#[ignore]` |

无阻塞级缺陷；未发现实现与文档/契约的事实冲突，未发现被放宽的断言。

## 6. 下一步

1. 本报告交 dsh-eng-manager；T-I22 可进入治理复核（T-G10），复核需按 `305d8a47…/845d53d4…` 与契约 `3d69092d…` 新哈希重扫。
2. U-01/U-02/U-03 交回原角色（T-I22 实现方 / 交付封装方）按低优先处理，不由验证方代改。
3. Windows 平台结论保持「未实测」，由 T-V30 承接 T-I22 §6.3 六类未验证项。

[Context: 约 52%｜状态摘要：T-V22 全部 8 条 + 2 条补充口径已由独立命令验证完毕，结论「通过」，遗留 U-01/U-02/U-03 三项低优先；如需继续下一任务建议新开上下文，本报告已落盘可脱离对话阅读。]
