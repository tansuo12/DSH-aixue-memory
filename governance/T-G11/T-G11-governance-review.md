# T-G11 治理复核报告：T-I11 账本交付与 T-V11 独立验证

| 项 | 值 |
|---|---|
| 任务卡 | T-G11 — T-I11 账本的治理复核（责任角色：合规/一致性，只发现不修复） |
| 复核对象（任务钉住快照） | `docs/deliveries/T-I11/`：补丁 `T-I11-sqlite-ledger.patch` sha256 `942c2781…`、`ledger-format.md` sha256 `3814ca23…`（35408B）、21 文件 326826B；独立验证 `governance/T-V11/T-V11-ledger-verify.md`（42169B / `82ce8158…`）；前置骨架 `docs/deliveries/T-I10/`；契约基线 `docs/deliveries/T-C01/contract-baseline.md`（当前版 `8489a997…`）；合成夹具 `docs/deliveries/T-B02/`；任务图 `docs/dao-rust-task-graph-routing-2026-12-19.md` 【外部历史】 |
| 复核日期 | 2026-12-20（Asia/Shanghai） |
| 唯一主交付物 | `governance/T-G11/T-G11-governance-review.md`（本文件） |
| 执行方式 | 只读复核；在 `<历史工作区>/work/tree` 由 T-I10 骨架 + T-I11 补丁重建 30 文件源码树（`git apply` exit 0；`sha256sums-clean.txt` 30/30 OK），对照历史非官方 TS 包快照源码、T-C01、T-V11、T-B02 夹具与任务图；未修改任何交付文件 |
| 结论 | **有阻塞级治理发现，不建议按“已验证通过”归档。** 发现 14 组（高 3、中 8、低 3）：核心实现与契约基线/DDL/错误码/长度上限高度一致，但存在（A）任务图验收条件与 T-I11/T-V11 实际证据范围缺口，（B）共享交付在复核期间被改写导致快照/补丁/验证报告脱节，（C）`workspace-skeleton.md` 与 `ledger-format.md` 文档漂移与覆盖声明夸大，（D）依赖计数口径与 `deny.toml` targets 跨平台审计遮蔽风险 |

---

## 0. 复核范围、方法与环境限制

- 逐项核对：`ledger-format.md`（以下行号除特别注明外均针对任务钉住的 `3814ca23` 版本，即补丁内 `docs/rust-rewrite/ledger-format.md`，488 行）↔ `schema.rs` / `store.rs` / `model.rs` / `error.rs` / `governance.rs` / 测试 ↔ 历史非官方 TS 包快照 `dao-memory-store/src/{contracts,governance,alias,memory-store}.ts`、`dao-memory-cold/src/sqlite-store.ts` ↔ T-C01 §4.1/§5.2/§6.1/§6.2/§6.6 ↔ 任务图 T-I11/T-V11 ↔ T-B02 夹具与 manifest。
- 独立执行的命令（本复核沙箱）：
  - `git apply --check/apply` T-I10 + T-I11 补丁；`sha256sum -c deliveries/T-I11/evidence/sha256sums-clean.txt`（30/30 OK，exit 0）； 【外部历史】
  - `sha256sum -c deliveries/T-I11/SHA256SUMS.txt`（当前文件 19/19 OK）； 【外部历史】
  - `cargo metadata --locked --offline --format-version 1`、`cargo tree --workspace --locked --offline --edges normal [--target x86_64-unknown-linux-gnu]`；
  - `python3 scripts/check-deps.py`（重跑输出与交付 `evidence/deps.log` 逐字节一致，`diff` 无输出，exit 0）； 【外部历史】
  - `bash scripts/check-unsafe.sh`（RESULT=PASS，exit 0）；
  - Python 解析脚本比对 T-C01 §6.1/§6.2 与 `ledger-format.md` §5.3/§5.4 的集合与顺序；
  - Python `sqlite3` 探针验证 `PRAGMA quick_check(1)` 对绕过 CHECK 写入的坏行检测，以及 `INSERT OR REPLACE` 在 `lang` 大小写变化时的 alias 身份替换行为。
- **限制（不隐瞒）**：本复核沙箱无 `gcc`/`cc`（`gcc: command not found`、`linker cc not found`），**未能独立重跑 `cargo check`/`cargo test`/`cargo deny`/`cargo audit`**；相关结论引用交付 `evidence/` 与 T-V11 的独立执行记录，并标注“未见本沙箱复跑”。本报告不把“零命中检索”推断为“整体无漂移”。 【外部历史】

---

## 1. 发现清单

> 编号规则：`T-G11-NN`。等级：高=影响验收结论/溯源/交付可信度；中=影响契约一致性或测试有效性；低=维护性/表述精度。

### T-G11-01【高】T-I11/T-V11 验收条件与实际实现/验证范围不对齐，T-V11 仍判“通过、0 个验收失败项”

- **位置**：
  - 任务图 `docs/dao-rust-task-graph-routing-2026-12-19.md:282-306`（T-I11/T-V11 验收条件 1/2）； 【外部历史】
  - `ledger-format.md:25-30`（§1.2 明确不做）、`ledger-format.md:258-260`（§5.5 尚未实现）；
  - `governance/T-V11/T-V11-ledger-verify.md:12,18-27,371`（结论“通过”、U-02 列未实现项）。
- **证据**：
  - 任务图 T-I11 验收条件 1 要求“outbox 租约/退避/死信/`reconcile`、erasure 先规则后标记再清理/崩溃恢复、别名治理/purge 级联、容量硬上限与结构化错误全部有测试并与 TS 契约一致”；验收条件 2 要求“大小写敏感键与单写者锁测试（第二写者拒绝）通过；Windows 相关路径/锁行为有代码与测试说明（Windows 实测由 T-V30）”。
  - `ledger-format.md:27-30` 写明“不实现迁移工具…不预判…”，`ledger-format.md:260` 明确：“尚未实现（属后续任务）：outbox lease/extract/stage/settle/complete/fail/reconcile 状态机、purge、回忆/冷库/业务工具等”；`store.rs` 无 `lease/extract/stage/settle/complete/fail/reconcile/purge` 方法；全文 `grep -n 'Windows' docs/rust-rewrite/ledger-format.md` 无命中，`ledger-format.md` 无 ledger 路径/锁行为说明。
  - 任务图 T-V11 验收条件 2 要求覆盖“outbox 重启/死信、别名级联、…单写者拒绝”；T-V11 报告 §3.4 仅验证 busy 等待/重试耗尽冲突，未覆盖 outbox 重启/死信、alias purge 级联；T-V11 U-02 将上述缺失列为“后续任务范围未实现”，但报告头部仍判“通过（8 项验证全部通过，0 个验收失败项）”。
  - 任务图 T-I11 唯一主交付物为 `patches/T-I11-sqlite-store.patch`，实际为 `deliveries/T-I11/T-I11-sqlite-ledger.patch`；T-V11 唯一主交付物为 `verification/T-V11-store-verify.md`，实际为 `governance/T-V11/T-V11-ledger-verify.md`（见 T-G11-11）。 【外部历史】
- **影响**：按当前任务图验收正文，T-I11/T-V11 存在未实现/未验证的验收项却被判定通过，后续 T-I12/T-I13/T-I14 会依赖未落地的 outbox/erasure purge 行为；若实际是“范围缩窄”，缺正式裁定记录，属于流程与事实双重漂移。
- **建议归属任务**：`dsh-eng-manager` 提交 T-C02/人工裁定：要么将 T-I11 验收条件正式缩窄并登记未实现项到后续任务，要么退回 T-I11 补齐 outbox/purge/Windows 说明并发起 T-V11 增补验证；不得由治理代改验收条件。

### T-G11-02【高】共享 T-I11 交付在复核过程中被改写，与任务钉住快照及补丁内文档不一致

- **位置**：共享 `docs/deliveries/T-I11/ledger-format.md`、`FILES.tsv`、`SHA256SUMS.txt` 与补丁 `T-I11-sqlite-ledger.patch` 内 `docs/rust-rewrite/ledger-format.md`。
- **证据**：
  - 复核开始时读取与 `sha256sum`：`ledger-format.md` 为 `3814ca23a2b92bf66f45f21b00df888cad1cb0c09efbc83ba3c8bbaca009cb0a`（35408B，21 文件合计 326826B，与任务卡、T-V11 一致）。
  - 复核过程中共享文件被改写：`stat` 显示 `ledger-format.md` `2026-12-20 02:24:00` 变为 36785B；`FILES.tsv`/`SHA256SUMS.txt` `02:24:38` 更新；现在 `sha256sum` 为 `e264905fe9c8365bd6d652a2e24b7278d58fc605e5e9843989d15b5e7324c1c8`，21 文件合计 **328203B**（+1377B）。
  - 补丁仍是 `942c2781…`（未变）；应用中重建后的 `docs/rust-rewrite/ledger-format.md` 仍为 `3814ca23…`（35408B）。两者 `diff -u` 显示共享副本新增 11 行：第 179 行补 U-04 §6.6 引用、第 223 行后新增“新格式新增稳定错误码”表、第 378 行后新增 U-05 依赖计数口径段落。
  - T-V11 仍记录“21 文件 / 326826B；ledger-format sha256 `3814ca23…`”，已与当前共享文件不符。
- **影响**：交付快照不可复现；补丁落盘文档与交付副本文档内容不一致，后续验证/审计无法判断以哪份为准；T-V11 的哈希证据失效。违反“补丁与交付文档一致、证据可追溯”的治理要求。
- **建议归属任务**：T-I11 交付负责人（由 `dsh-eng-manager` 派单）冻结/重发版本：要么将新文档重新纳入补丁并同步 `FILES.tsv`/`SHA256SUMS.txt`，要么恢复任务钉住版本；同时由 T-V11 出增补记录确认变更后的验证范围。治理复核不修复。

### T-G11-03【高】`workspace-skeleton.md` 大量 T-I10 旧事实未随 T-I11 同步，文档内部自相矛盾

- **位置**：补丁内 `docs/rust-rewrite/workspace-skeleton.md`（以下行号为补丁应用后的 T-I11 版本）：`12,18,20,25,34,88,132,157,172-224,240-256,483-484,539-545,569,575-577`。
- **证据**（同一文件前后矛盾）：
  - 头部结论 `12`：“第三方运行时直接依赖 0、传递依赖 0…未实现任何业务或迁移逻辑”；§1.3 `20`：“当前第三方运行时直接依赖 **0**…第三方传递依赖 **0**”；验收表 `34`：“通过（当前均为 0）”；但它们已被同文件 §5.2 `240-254`（直接 3、外部去重 26、纯传递 23）与 §5.3 `258-314`（`direct_runtime_dependencies=3`、`transitive_dependencies_unique_external=26`）直接推翻。
  - §3 `88` 与 §3.2 `132` 仍写 `Cargo.lock` “仅工作区成员，无第三方 crate / 只包含 4 个工作区成员…不含任何第三方 crate”，而 T-I11 `Cargo.lock` 实测 35 包（4 工作区 + 31 外部，含 5 build-only）。
  - §4.1 `157` `external_packages=0`；§4.3 `172-224` 仍贴 T-I10 的 4 个骨架测试输出并称“测试均为骨架期占位自检…不包含业务断言”，而 T-I11 实测 21 个测试（含 17 个账本测试）。
  - §9.3 `483-484` 仍写 `cargo test`“4 个测试全部 ok”、`check-deps.py`“direct=0, transitive=0”；§10 `539-545,569` 仍贴 T-I10 干净验证输出（4 tests / direct=0 / transitive=0 / 4 crate dependencies）。
  - §11.1 `575` 仍写“`deny.toml` 仅 MIT 白名单临时口径”，与 §1.4 `21` 及 §6 `326-333` 的 `MIT+Zlib` 矛盾；§11.3 `577` 写“本骨架无业务能力：未实现错误码/校验/配置/存储/协议等任何业务或迁移逻辑”，与同文件 §5.2 `244`“dao-core（T-I11 新格式账本）”矛盾。
  - 另：`workspace-skeleton.md:252` 称“`Cargo.lock` 还包含 `libsqlite3-sys` 的 wasm-only 可选链（`sqlite-wasm-rs` / `thiserror` / `syn` / `proc-macro2` / `unicode-ident`）…Linux x64 构建不编译该链”，但 `ledger-format.md:375-401` 已把这 23 个包计入“26 个外部依赖”明细表（详见 T-G11-08）。
- **影响**：同一份被 T-I11 修改的文档同时声称依赖 0 与 3/26、测试 4 与 21、无业务与已实现账本；任何读者/后续任务按头部或 §4/§10 取事实都会得到错误结论。T-V11 只核对了 §5.2/§6 的 Zlib 登记，未发现这些漂移。
- **建议归属任务**：T-I11 文档负责人（补丁修改了该文件，按“不得改他人交付物”应报 `dsh-eng-manager` 派回 T-I11 或新开文档同步任务）；同步范围至少包括标题/结论、§1/验收表、§3/§3.2、§4、§9.3、§10、§11，并保留 T-I10 历史说明而非复制旧输出。

### T-G11-04【中】`ledger-format.md` §6.1 对夹具回环覆盖的声明夸大（“六表逐记录 `to_json` 相等”实际仅 revision 做了）

- **位置**：`ledger-format.md:271` vs `crates/core/dao-core/tests/ledger_fixtures.rs:40-108,120-163`。
- **证据**：
  - 文档 `271` 写：“v9–v12 natural/boundary 8 个夹具回环（六表逐记录 `to_json` 相等、擦除、历史链、retired alias）”。
  - 测试实际：roots 仅 `assert_eq!(stored, expected)`（`46-53`）；revisions 才有一行 `assert_eq!(stored.to_json(), *record, ...)`（`61`）；ingest `63-72`、erasure `73-80`、facet `81-91`、aliases `92-108` 均只做结构体相等，且 ingest/aliases 是 `if let Some(...) = tables["..."].as_object()`，缺表时静默跳过；
  - 擦除/历史链/retired alias 断言只在 `if file == "ledger/ledger-v12-boundary.json"` 内执行（`121-163`），其余 7 个夹具不执行；
  - T-V11 报告 `197` 的表述反而更准确（只写“revision.to_json() 与夹具原 JSON 相等”），与 `ledger-format.md:271` 不一致。
- **影响**：验收/审计据文档会以为六张表都验证了 JSON 序列化保真与全夹具专项行为，实际覆盖更窄；`to_json` 字段缺省/可选字段形状问题在其他五表未被断言。
- **建议归属任务**：T-I11 测试/文档（补 tests 对六表均做 `to_json` 往返比较，或将文档降级为准确描述；T-V11 复核时对标）。

### T-G11-05【中】`corrupted/ledger/` 7 个夹具中 4 个未直读，且交付文档未披露“等价内联构造”

- **位置**：`ledger-format.md:276-299`；`tests/common/mod.rs:76-82`；`tests/ledger_fixtures.rs:168-210,319-408`；T-B02 `fixtures-manifest.md:275-281`（`dangling-head`/`invalid-json`/`out-of-range-erasure-alias-facet`/`out-of-range-records`/`truncated`/`version-13`/`version-8` 共 7 行；汇总行 `422-428`）。
- **证据**：
  - 测试直接 `load_fixture` 的损坏账本只有 3 个：`out-of-range-records.json`（`ledger_fixtures.rs:170`）、`out-of-range-erasure-alias-facet.json`（`187`）、`dangling-head.json`（`202,220`）。
  - 其余 4 个未调用 `load_fixture`：`invalid-json.json` 用修改 DB 列值 `'{bad json'` 等价构造（`319-340`）；`truncated.json` 用写入 20 条 revision 后截断 SQLite 文件 50% 等价构造（`387-407`）；`version-8.json`/`version-13.json` 用修改 `ledger_meta` 的 `(8/13,12)`/`(1,8/13)` 等价构造（`257-281`）。
  - `grep -RIn 'invalid-json\|truncated\|version-8\|version-13' crates/core/dao-core/tests` 无这些夹具路径引用；T-V11 U-03（`T-V11-ledger-verify.md:372`）承认此事实，但 `ledger-format.md` §6.1/§6.2 未写明 4/7 的替代，且 §6.2 `293` 笼统称“直接读取共享交付目录”。
- **影响**：等价构造能覆盖错误码分支，但无法证明 T-B02 夹具文件本身（其 `domain`/`version`/媒体结构）被测试解析并符合预期；验收若要求“损坏夹具全部数据驱动”，当前未闭合；文档未披露会让人误以为 7 个夹具全部直读。
- **建议归属任务**：T-I11 测试（补 4 个夹具直读/解析断言，至少验证夹具头部 domain/version 与预期路径），或至少在 `ledger-format.md` §6.1/§6.2 明确列出“3 直读 + 4 等价构造”及原因；T-V11 将其从“非阻塞观察”升级为验收核对项。

### T-G11-06【中】“治理 18 码顺序”声明与测试断言不符：4 个拒绝码无触发测试，稳定码列表只断长度/3 个位置

- **位置**：`ledger-format.md:271,228-254`；`tests/ledger_fixtures.rs:496-520,633-694,799-825`；`src/ledger/governance.rs:63-149`；`src/ledger/error.rs:62-147`。
- **证据**：
  - `ledger-format.md:271` 覆盖表写“治理 18 码顺序”；但测试仅断言：
    - score 6 项顺序（`ledger_fixtures.rs:655-665`：`ScoreIntoFact, MissingKnower, MissingScale, MissingReferenceFrame, ForbiddenUse, InvalidChangeReason`）；
    - measure 3 项顺序（`687-694`：`MissingSources, MissingDerivation, MissingComparability`）；
    - alias 4 项顺序（`512-520`：`MissingSource, MissingChangeReason, InvalidAliasText, InvalidLanguage`）；
    - `SUPERSEDES_MISMATCH` 单独 1 项（`546-547`）。
  - 以下 4 个已声明/已列为“已实现”的拒绝码在 `tests/` 中检索命中 0：`DerivedIntoFact`、`MissingRelationRef`、`InvalidValueType`、`InvalidTimeWindow`（`grep -RIn` 结果均为 0）；共 14/18 有触发断言。
  - `stable_code_strings_match_contract_enum`（`799-825`）对 `WRITE_SIDE_IMPLEMENTED` 只断言 `len()==18`、`[0]`、`[14]`、`[17]`，未逐项断言 18 个字符串与顺序；对错误码 7 项逐个断言了（`805-816`）。
  - T-V11 报告 `254` 的表述比 `ledger-format.md` 准确（“assert score 6 + measure 3 + alias 4 顺序”），但报告 `19`/结论仍称验收通过，未指出 `ledger-format.md` 的“18 码顺序”声明未被该测试完全支撑。
- **影响**：governance 的 derived/stance/relation/episodeRef/procedureRef/时间窗分支缺少测试证据；文档覆盖声明会误导后续 T-V14/T-V21 依赖“18 码已验证”。
- **建议归属任务**：T-I11 测试补 4 类触发器用例（并断言 `WRITE_SIDE_IMPLEMENTED` 全部 18 项字符串顺序），或修正 `ledger-format.md` 覆盖描述；T-V11 同步复核。

### T-G11-07【中】夹具路径解析文档列 3 个来源，代码实际 4 个候选

- **位置**：`ledger-format.md:291-297` vs `tests/common/mod.rs:43-74`（尤其 `54-65`）；`T-V11-ledger-verify.md:195`。
- **证据**：
  - 文档 §6.2 列顺序为：①`DAO_SYNTHETIC_FIXTURES`；②仓库内 `fixtures/rust-rewrite-synthetic/synthetic`；③共享 T-B02 绝对路径，共 3 项。 【外部历史】
  - `common/mod.rs:54-65` 实际构造 4 个候选：env（若目录下无 `ledger/` 则追加 `synthetic`）、`CARGO_MANIFEST_DIR/../../../fixtures/rust-rewrite-synthetic/synthetic`、`<历史工作区>/fixtures/rust-rewrite-synthetic/synthetic`、共享 T-B02 绝对路径；判定条件是 `candidate.join("ledger/ledger-v12-natural.json").is_file()`。
  - T-V11 报告 `195` 自己也写出 4 个来源（多了 `<历史工作区>/fixtures/...`），与交付 doc 不一致。
- **影响**：文档与代码夹具解析顺序不一致；在 `<历史工作区>/fixtures` 存在旧夹具时，测试可能读到非任务预期的夹具而文档读者无法预知优先级。
- **建议归属任务**：T-I11 文档同步 §6.2（补第 2 项 `<历史工作区>/fixtures/...` 及 env fallback 规则）；或将 `common/mod.rs` 收敛到文档的 3 项（需要改代码时由 T-I11 执行）。

### T-G11-08【中】依赖计数口径混乱：26 / 31 / 16 混用，26 含 10 个 Linux/Windows 不编译项，文档归属标注不准

- **位置**：`ledger-format.md:375-401`；`workspace-skeleton.md:252-254,314`；`deny.toml:7-10`；`scripts/check-deps.py:34-36`；交付 `evidence/deps.log`；T-V11 U-05（`T-V11-ledger-verify.md:374`）。 【外部历史】
- **证据**（本沙箱独立实测）：
  - `python3 scripts/check-deps.py` 重跑与 `evidence/deps.log` 逐字节一致：`direct_runtime_dependencies=3`、`transitive_dependencies_unique_external=26`（列出 23 个 `transitive` 包）。 【外部历史】
  - `cargo metadata --locked --offline` 解析：`Cargo.lock` 35 包 = 4 工作区 + 31 外部；外部 5 个 build-only 包为 `cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`（31=26+5）。
  - `cargo tree --workspace --locked --offline --edges normal --target x86_64-unknown-linux-gnu` 实际编译外部包 **16**（3 直接 + 13 传递）；`cargo tree`（默认 host）同为 16。
  - 26 与 16 的差额 10 个包来自 `check-deps.py` 的 `is_normal_dep` 只判断 `dep_kinds.kind is None`、不判断 `target`：4 个 wasm 目标包（`sqlite-wasm-rs`、`rsqlite-vfs`、`thiserror`、`thiserror-impl`，元数据边 `libsqlite3-sys -> sqlite-wasm-rs` 的 target 为 `cfg(all(target_family = "wasm", target_os = "unknown"))`）+ 6 个仅经 `cfg(any())`（恒假）边可达的包（`serde`、`serde_derive`、`proc-macro2`、`quote`、`syn`、`unicode-ident`；元数据边 `serde_json -> serde`、`serde_core -> serde_derive` 的 target 均为 `cfg(any())`）。
  - 文档口径：`ledger-format.md:375` 称“26 个（≤60；其中纯传递 23 个）”，表 `377-401` 把上述 10 个不编译包混在 23 个传递里，仅 `unicode-ident` 标注“wasm-only 可选链”；`workspace-skeleton.md:252` 称 26 个，又说“`Cargo.lock` 还包含 wasm-only 可选链（5 个名字）…Linux x64 不编译该链”，未说明这 5 个（以及 `rsqlite-vfs`/`thiserror-impl`/`serde_derive`/`quote` 等）已被计入 26；`workspace-skeleton.md:254` 说完整明细见 `ledger-format.md §7` 与 `deps.log`，但两处清单口径/标注不一致；T-V11 U-05 已记“措辞歧义”，本次复核确认不是纯措辞，而是计数函数未过滤 target + 文档未统一说明。
  - 另：共享交付当前改写后的 `ledger-format.md`（e264905f）新增“U-05 统一口径”段落，要求“`workspace-skeleton.md` §5.3/§7 应同步”，但 `workspace-skeleton.md` 的 §7 是 CI，不是依赖章节，且该文件未同步（见 T-G11-02/T-G11-03）。
- **影响**：预算结论本身（最保守 31≤60、直接 3≤10）不变，但“26”并非 Linux/Windows 实际编译依赖数，也不是许可证审计全量；跨文档计数分叉会使后续依赖审计/新增依赖评估误判边界。
- **建议归属任务**：T-I10 依赖脚本负责人（`dsh-eng-backend` 由 manager 派单）修正 `check-deps.py` 的 target 过滤或至少输出三分口径（metadata normal / lock 全量 / 实际 target）；T-I11 文档按统一口径重写 `ledger-format.md §7` 与 `workspace-skeleton.md §5.2/§5.3`（并修正“§7”误引用）。

### T-G11-09【中】`deny.toml` 的 `[graph] targets` 仅 Linux x64，会掩盖 Windows/wasm 目标依赖的许可证与安全审计

- **位置**：`deny.toml:3-10,15-16,23-35`；`workspace-skeleton.md:326-333,340-362`；`deliveries/T-I11/evidence/cargo-deny.log`；T-C01 `contract-baseline.md:20`（平台矩阵含 Windows x64 必含）。 【外部历史】
- **证据**：
  - `deny.toml:7-10`：`[graph] targets = ["x86_64-unknown-linux-gnu"]`；注释 `5`：“仅按 CI 目标 Linux x64 解析依赖图，排除 libsqlite3-sys 的 wasm-only 可选依赖链”。`deny.toml:3` 与 `ledger-format.md:402`、`workspace-skeleton.md:256,326` 明确“许可证清单待用户确认”，且 `allow = ["MIT", "Zlib"]`（`deny.toml:16`）确实已登记 `Zlib` 并标注待确认——**这一点已如实登记**。
  - 但 `[graph] targets` 限制下，`cargo deny` 只检查 Linux x64 依赖图；`workspace-skeleton.md:346,360` 的 cargo-deny 日志显示 `gathered 25 crates`、`licenses ok … 25 notes`，而 `Cargo.lock` 有 35 包、外部 31 包；被排除的 wasm 链中含 `unicode-ident 1.0.27` 许可证 `(MIT OR Apache-2.0) AND Unicode-3.0`（`ledger-format.md:400`）等不在 `allow=["MIT","Zlib"]` 简单白名单内的表达式，未接受本次 license/advisory/bans/sources 检查。
  - T-C01 `0.1` 冻结平台为 Windows x64（必含，用户本地实测）+ Linux x64；当前 `deny.toml` 不覆盖 Windows 目标既有/未来依赖，也没有在文档中说明“Windows 依赖审计另行执行/待用户确认”的补偿措施（仅 CI 说明 Windows 未纳 CI，`workspace-skeleton.md:390`）。
- **影响**：跨平台依赖（尤其 Windows/MSVC 或 wasm 可选链）的许可证/漏洞/禁用 crate 风险可能被 `[graph] targets` 遮蔽；若后续按 Windows 实际构建新增依赖，`cargo deny check` 可能因目标过滤而漏报。`Zlib` 的“待用户确认”标注满足流程要求，但不应把“仅 Linux 目标通过”当作全平台许可证审计通过。
- **建议归属任务**：T-I11/T-I10 依赖与许可证负责人（由 `dsh-eng-manager` 定责）补充 Windows 目标（至少 `x86_64-pc-windows-msvc`）或显式多目标 `cargo deny` 验证与差异清单，并在 `ledger-format.md §7`/`workspace-skeleton.md §6` 写明目标过滤范围与待用户确认项；如需忽略 wasm-only 链，应说明其不进入发布构建且许可证清单仍登记。

### T-G11-10【中】新码 `LEDGER_FORMAT_VERSION_UNSUPPORTED` 已在当前 T-C01 §6.6 裁定登记，但任务钉住文档/T-V11 仍表述为待确认，口径滞后

- **位置**：`docs/deliveries/T-C01/contract-baseline.md:594-602,819`（当前版 `8489a997…`）；`ledger-format.md:179`（3814ca23 版本）；`T-V11-ledger-verify.md:259,373`（U-04）；共享当前 `ledger-format.md:179,226-231`（e264905f 版本）。
- **证据**：
  - 当前 T-C01 §6.6 写有：“归属说明（U-04 裁定，2026-12-20）：新格式账本需要可辨别的版本拒绝码；硬塞进 `MEMORY_*` 会语义错位。该码为新格式新增、来源 T-I11、非旧基线码，不计入 §6.1 的 40 个 `MEMORY_*`…”；§9.1 计数行也登记 `ledger_new_codes = 1`。
  - 任务钉住 `ledger-format.md:179` 仅解释“新格式自有稳定码，不属于基线 40 个……因历史非官方 TS 包快照未定义格式版本错误码且 Q3=B 需要可辨别的稳定拒绝码”，未引用 T-C01 §6.6；T-V11 U-04（`373`）仍写“若契约维护者要求必须复用基线码，则需重新确认错误码映射”，并将 U-04 登记为待确认；但 T-C01 mtime `02:23:09`、T-V11 mtime `02:20:50`，即 T-V11 生成早于基线 U-04 裁定。
  - 共享当前交付的 `ledger-format.md` 已于 `02:24:00` 追加 §6.6 引用和新增码表，但补丁内文档未同步（见 T-G11-02）。
- **影响**：结论层面该码**已登记且已裁定**，不是遗漏；但任务钉住快照与 T-V11 仍呈“待裁定”状态，且当前共享文档与补丁分叉，后续读者可能重复开裁定或误以为未登记。
- **建议归属任务**：T-V11 增补/勘误记录（更新 U-04 为“已按 T-C01 §6.6 裁定登记”）；T-I11 随 T-G11-02 同步补丁内 `ledger-format.md` 对 §6.6 的引用；治理复核只记录不修改。

### T-G11-11【中】交付命名/证据清单与任务图、实际目录不一致（含不存在的 `clean-verify.log`）

- **位置**：任务图 `282-306`；`ledger-format.md:479-488`（尤其 `485`）；共享 `docs/deliveries/T-I11/` 实际文件清单（21 文件）。
- **证据**：
  - 任务图 T-I11 唯一主交付物写 `patches/T-I11-sqlite-store.patch`，实际交付是 `deliveries/T-I11/T-I11-sqlite-ledger.patch`；T-V11 唯一主交付物写 `verification/T-V11-store-verify.md`，实际是 `governance/T-V11/T-V11-ledger-verify.md`。 【外部历史】
  - `ledger-format.md:485` 列举交付证据含 `clean-verify.log`，但 `find docs/deliveries/T-I11 -type f` 的 21 个文件中无 `clean-verify.log`（evidence 17 个文件为 exit/log/json/txt 与 `sha256sums-clean.txt`，无 clean-verify）；`workspace-skeleton.md:569,589` 仍引用 T-I10 的 `clean-verify.log`（属于 T-I10 历史内容，但被 T-I11 补丁保留在文档中，与 T-I11 交付清单混读时造成混淆）。
- **影响**：按任务图/文档路径取交付物会找不到；证据清单与目录不一致削弱可审计性；`clean-verify.log` 缺失说明文档描述未按实际交付更新（或文件遗漏）。
- **建议归属任务**：T-I11 文档/交付清单负责人补正（或补交/改名并更新 `FILES.tsv`/`SHA256SUMS.txt`）；T-V11 报告路径/任务图由 `dsh-eng-manager` 统一口径。

### T-G11-12【低】`ledger-format.md` §3.2/§4.4 字段与容量表述精度漂移

- **位置**：`ledger-format.md:96,106,155`；对照 `contracts.ts:207-278,365-389`、`model.rs:995-1109,1522-1539`、`store.rs:1574-1588,1908-1926`。
- **证据**：
  - `ledger-format.md:96` 写“`knower`/`observer` 可空 IP 对象”（“IP”应为 JSON/对象笔误）；同段大量实际可选字段未标“可空/可选”：`producer`、`producerVersion`、`derivation`、`comparabilityKey`、`fusionPolicyVersion`、`scaleVersion`、`computedAt`、`allowedUses`、`forbiddenUses`、`retentionClass`、`expiresAt`、`erasureRuleId`、`confidence`、`evidenceSnapshot`、`sources`、`minorityViews`、`disagreement` 在 `contracts.ts` 是 `.optional()`、`model.rs` 为 `Option<_>`、`schema.rs` 允许 NULL，但文档摘要未逐项标注，容易被读成必填；`derivedFrom` 文档写“1..”未写元素上限 256（代码 `model.rs:638-645` 为 1..256），`tags` 写“可空数组 ≤8”与代码 `min_items=0` 一致但未区分 `Some([])`。
  - `ledger-format.md:237` 写 `MISSING_SCALE`“已实现（score/measure）”：代码 measure 分支仅在 `scale_version` 为 `Some(空白)` 时触发（`governance.rs:108-114`），**缺失** `scaleVersion` 不触发（与 `contracts.ts:232`、`governance.ts:107-109` 一致）；文档未说明该边界，易被理解为 measure 缺失 scale 也报此码。
  - `ledger-format.md:155` 写“alias 同 facet/同语言计数按 `lower(lang)` 聚合”，代码 SQL `store.rs:1576,1910` 实际按 `tenantId/workspaceId/ownerId/subjectKey/facetKey/lower(lang)` 计数（与 TS `aliasPrefix(scope, subjectKey, facetKey)` 一致），文档漏掉 `subjectKey` 维度；`ledger-format.md:106`“`MAX/MIN` 之外”表述不明（疑为容量上限/长度边界以外的残留措辞）。
- **影响**：字段必填性、治理触发条件与容量维度的表述与实现/契约基线有偏差，后续实现/测试可能按文档做出错误假设。
- **建议归属任务**：T-I11 文档（逐段对照 `contracts.ts` 补可空标注、修正笔误与容量维度；如需联动 T-C01 措辞则在 T-C01 维护任务中统一）。

### T-G11-13【低】未使用/未测试 API 与结构性冗余（含重复 SQL/常量/无差别分支）

- **位置**：
  - 未测试公共 API：`store.rs:1486` `compare_and_set_root`、`1716` `list_ingest`、`952` `list_erasure_rules`、`1792` `list_facet_schemas`、`1745` `put_facet_schema`（`grep -RIn '<name>' crates/core/dao-core/tests` 全部 0 命中；但 `ledger-format.md:258-259` §5.5 将其列为已实现 API）。
  - 未被调用的嵌套 `validate` 方法：`model.rs:547` `FacetValue::validate`、`584` `Knower::validate`、`621` `Confidence::validate`、`671` `Derivation::validate`、`746` `MeasureSource::validate`、`791` `Disagreement::validate`、`822` `EvidenceSnapshot::validate`、`1348` `Dedupe::validate`（`grep -RIn '...::validate' src tests` 无命中；其父记录的 `from_json` 路径已做校验，这些为新增公共 API 表面积）。
  - 冗余分支：`store.rs:125-138` `map_read_error` 中 `DatabaseCorrupt | NotADatabase` 分支与末尾 fallback 均返回 `LedgerError::quarantined`（无行为差异）；`store.rs:144-159` `map_write_error` 中 `DatabaseCorrupt | NotADatabase` 与 `_` 同样均返回 quarantined。
  - 重复身份谓词/SQL：`schema.rs:147-151`、`store.rs:1371,1576,1910` 三处重复拼接 alias 身份条件；`store.rs:1454,1571,1589,1692,1759,1855...` 多处重复容量错误文案；`schema.rs:16-24` `LEDGER_TABLES` 与 `SCHEMA_SQL:29-148` 表名两处维护；`store.rs:101-111` 列清单、`215-354` 行解析索引、`983/1002/1119/1189/1232/1256/1286/1322/1346` INSERT SQL 三处维护列顺序，存在后续改 schema 时漏改的高风险。
- **影响**：公共 API 无测试回归保护；重复 SQL/列顺序维护成本高、易派生出 T-G11-12 这类口径分叉；无差别分支降低可读性。
- **建议归属任务**：T-I11 后续维护（由 `dsh-eng-manager` 视是否阻塞验收决定补测/清理）；若仅治理记录，建议登记为 T-I11 技术债条目，不要求本轮修复。

### T-G11-14【低】测试计数/注释口径问题（`crash_child_helper` 空跑计为通过；重复键注释与代码顺序不符）

- **位置**：`tests/ledger_concurrency.rs:174-197`（尤其 `176-183`）；`tests/ledger_fixtures.rs:552-561`；`store.rs:1461-1466,1479-1480`；`ledger_fixtures.rs:314`；T-V11 U-06（`T-V11-ledger-verify.md:375`）。
- **证据**：
  - `crash_child_helper` 是 `#[test]`，正常套件无 `DAO_LEDGER_CRASH_DB` 时直接 `return`（`178-183`），被计入 `21 passed` 的 1 项；真实写入只在父测试 spawn 的子进程中执行（T-V11 U-06 已披露，且独立实验确认子进程会写入；测试本身不是空测，但计数口径需知悉）。
  - `ledger_fixtures.rs:552` 注释“Duplicate revision id fails after the root update inside the tx and rolls back”，但 `store.rs:1461-1466` 在 `upsert_root`（`1479`）之前就检查并返回 `MEMORY_CONFLICT`；该用例没有走到“root 更新后失败回滚”路径（回滚由 batch dangling 用例与 V 报告独立触发器探针间接覆盖）；T-V11 U-06 已记录。
  - `ledger_fixtures.rs:314` 硬编码 `12` 而不是引用 `DOMAIN_VERSION` 常量（与 T-G11-13 常量一致性有关，属小项）。
- **影响**：测试数量口径与失败路径注释会让后续审计误判覆盖路径；不影响 T-I11 代码正确性（V 报告已补证）。
- **建议归属任务**：T-I11 测试清理（注释改为“duplicate 检查先于 root 写入”，将 child helper 改为非 `#[test]` 或显式标明仅子进程运行，测试引用常量）；T-V11 口径同步。

---

## 2. 已核对一致项（未发现漂移的部分）

> 以下仅列本次实际检查范围，不代表全仓无漂移。

1. **DDL 与文档/契约字段一致性**：`schema.rs:29-151` 实有 7 表（`ledger_meta` + 六业务表），主键/唯一索引/延迟外键/2 个触发器与 `ledger-format.md:86-91` 一致；列数与契约字段数一致（roots 9 / revisions 41 / ingest 14 / erasure_rules 5 / facet_schemas 8 / aliases 14）；枚举、非负、长度 CHECK 与 `contracts.ts` 对照逐项一致；`manifest` 无多/缺表。独立 SQLite 探针实测 `PRAGMA quick_check(1)` 对绕过 `PRAGMA ignore_check_constraints=ON` 写入的坏 JSON 返回 `CHECK constraint failed`，与 `persisted_corruption_fails_loud_with_quarantined` 的打开拒绝路径一致。
2. **版本/PRAGMA/事务模型**：`initialize()`（`store.rs:535-617`）与 `ledger-format.md:55-60` 的四步规则一致；`configure()`（`512-533`）的 busy_timeout/synchronous/foreign_keys/WAL/quick_check 与 §4.1 一致；`with_write_tx`（`625-675`）的 `BEGIN IMMEDIATE`/失败 ROLLBACK/重试与 §4.2 一致；`commit_revision`（`1389-1483`）的“校验→擦除→代次→supersedes→容量→重复→upsert root→insert revision”顺序与 §4.2:134-142 一致。
3. **错误码对照**：Python 解析比对 `ledger-format.md §5.3` 与 T-C01 §6.1：**40/40 集合与顺序一致**（6 行标已实现、34 行标未实现）；`§5.4` 与 T-C01 §6.2：**21/21 集合与顺序一致**（18 行已实现、3 行读侧未实现）；`error.rs` `IMPLEMENTED` 7 码、`WRITE_SIDE_IMPLEMENTED` 18 码与 `as_str()` 逐项一致，`governance.rs` 检查顺序与 `governance.ts:82-197` 一致。
4. **长度上限**：`contracts.ts:290-302`（candidate aliases `max(4)`、每项 1..64）、`365-389`（alias text/normalized 1..256）与 `model.rs:1272-1282,1530-1533`、`schema.rs:138-143`、测试 `ledger_fixtures.rs:410-480` 一致；测试确实验证 64 合法/65 拒绝、4 个内/5 个拒绝、alias 256/257。
5. **夹具直读主路径**：8 个 v9–v12 natural/boundary 账本 + 3 个损坏账本 + `erasure/erasure-boundary.json` 为直接 `load_fixture`（其余 4 个见 T-G11-05）。
6. **交付与环境校验**：补丁在 T-I10 骨架上 `git apply --check/apply` 成功；`sha256sums-clean.txt` 30/30 OK；`check-deps.py` 重跑与交付 `deps.log` 一致；`check-unsafe.sh` `RESULT=PASS`、`forbid(unsafe_code)` 4/4、`unsafe` token 0；`#[ignore]`/`should_panic`/`ignore=true` 在 `crates/` 0 命中；`TODO/FIXME/unimplemented!/todo!` 0 命中；`schema.rs:10,13` 之外无重复版本常量定义。
7. **Zlib 登记**：`deny.toml:3,16` 已登记 `Zlib` 并在注释标注“许可证清单待用户确认”；`workspace-skeleton.md:252,256,326` 与 `ledger-format.md:402` 均有待确认标注（跨平台审计遮蔽见 T-G11-09）。

---

## 3. 零命中检索记录（仅限所列检索词与范围）

| 检索词/命令 | 范围 | 结果 | 说明 |
|---|---|---|---|
| `grep -RIn '#\[ignore\]\|should_panic\|ignore\s*=\s*true' crates` | 重建树全部 Rust 测试/源码 | 0 命中 | 不推断“无跳测”；`crash_child_helper` 空跑路径见 T-G11-14 |
| `grep -RIn 'TODO\|FIXME\|unimplemented!\|todo!' crates docs/rust-rewrite/ledger-format.md` | 源码 + 账本文档 | 0 命中 | 不代表无半途而废（outbox/purge 缺口见 T-G11-01） |
| `grep -RInw 'unsafe' crates --include='*.rs' \| grep -v 'forbid(unsafe_code)'` | 4 个 crate 源码 | 0 命中 | 与 `check-unsafe.sh` PASS 一致 |
| `grep -RIn 'const .*VERSION' crates/core/dao-core/src` | 账本模块 | 仅 `schema.rs:10,13` 两常量定义 | 无重复常量定义；测试硬编码 12 见 T-G11-14 |
| `grep -RIn 'tokio\|sqlx\|napi' Cargo.lock`（经 check-deps） | 锁文件/依赖图 | 无禁止依赖命中 | `forbidden_dependencies=none` |
| `grep -RIn 'invalid-json\|truncated\|version-8\|version-13' crates/core/dao-core/tests` | 交付测试 | 0 命中（夹具文件名） | 这 4 个损坏夹具未直读，见 T-G11-05 |
| `grep -RIn 'compare_and_set_root\|list_ingest\|list_erasure_rules\|list_facet_schemas\|put_facet_schema' crates/core/dao-core/tests` | 交付测试 | 各 0 命中 | 属于未测试 API，见 T-G11-13 |
| `grep -RIn 'DerivedIntoFact\|InvalidValueType\|InvalidTimeWindow\|MissingRelationRef' crates/core/dao-core/tests` | 交付测试 | 各 0 命中 | 18 治理码中 4 个无触发断言，见 T-G11-06 |
| `grep -n 'Windows' docs/rust-rewrite/ledger-format.md` | 任务钉住账本文档 | 0 命中 | 任务图要求 Windows 路径/锁说明，见 T-G11-01 |

---

## 4. 风险与未决

1. **快照持续漂移风险**：共享 `docs/deliveries/T-I11/` 在本复核期间已被外部改写（T-G11-02）；若后续再有写入，本报告与 T-V11 的哈希基线会继续失效，建议 `dsh-eng-manager` 立即冻结该目录或由交付负责人发布带版本号的新快照，并停止就地修改。
2. **验收口径未决**：T-I11 任务图要求 outbox 状态机/erasure purge/Windows 说明，交付明确不做；需人工/manager 裁定是缩范围还是补做（T-G11-01）。在裁定前，T-V11 的“通过”不应作为下游任务的完整依赖依据。
3. **许可证跨平台风险**：`Zlib` 已登记待确认，但 `[graph] targets` 仅 Linux；Windows x64 为必含平台，需补 Windows 目标许可证/漏洞检查或取得用户对目标过滤的明确接受（T-G11-09）。
4. **未复跑测试**：本沙箱无 C 链接器，未能独立跑 `cargo test`；交付 21 passed 与 `cargo deny/audit` 结果仅来自 `evidence/` 与 T-V11 自述，建议在具备 gcc/cc 的验证环境按 T-V11 §5 再跑一次并留存新日志（尤其若 T-G11-02 的新文档被采纳）。 【外部历史】
5. **文档清理工作量**：`workspace-skeleton.md` 的 T-I10 旧事实分散在 10+ 处（T-G11-03），且 `ledger-format.md` 的覆盖声明/路径/字段表述有多处小漂移（T-G11-04/05/06/07/12）；建议作为一个文档一致性修复任务统一处理，并在修复后全量重扫。

---

## 5. 建议归属任务汇总

| 发现 | 建议归属 |
|---|---|
| T-G11-01 | `dsh-eng-manager` 发起范围裁定（T-C02/人工），必要时重开 T-I11/T-V11 |
| T-G11-02 | `dsh-eng-manager` 指派 T-I11 交付负责人冻结/重发快照；T-V11 出增补 |
| T-G11-03 | T-I11 文档负责人（经 manager 派回；勿由治理直接改） |
| T-G11-04/05/06 | T-I11 测试/文档负责人 + T-V11 复核 |
| T-G11-07/12 | T-I11 文档负责人 |
| T-G11-08 | T-I10 依赖脚本负责人（`dsh-eng-backend`）+ T-I11 文档同步 |
| T-G11-09 | T-I11/T-I10 依赖与许可证负责人；需用户确认项升级 manager |
| T-G11-10 | T-V11 勘误 + T-I11 随 T-G11-02 同步 |
| T-G11-11 | T-I11 交付清单/文档 + T-V11/任务图路径由 manager 统一 |
| T-G11-13/14 | T-I11 后续维护/测试清理（低优先，视验收裁定） |

---

## 6. 复核证据边界声明

- 本报告所有行号：源码/测试行号针对 `<历史工作区>/work/tree`（T-I10 骨架 + `T-I11-sqlite-ledger.patch` 942c2781 应用后的重建树）；`ledger-format.md` 行号针对任务钉住的 `3814ca23` 版本（补丁内文档）。共享当前 `ledger-format.md` 已变为 `e264905f`（499 行），其相对差异见 T-G11-02，引用时请以“钉住快照/补丁内文档”为准。
- 本报告由合规/一致性角色只读产出，未修改任何交付物、契约基线、夹具、任务图或 T-V11 报告；后续修复须由对应责任角色执行，修复后按治理闭环全量重扫。
