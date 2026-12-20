# T-G11 治理复核重扫报告（最终唯一版本）

| 项 | 值 |
|---|---|
| 任务卡 | T-G11 — T-I11 账本治理复核（合规/一致性，只发现不修复） |
| 复核类型 | G11 归口修复后的最终唯一版本全量重扫（结论按新哈希重出） |
| 复核日期 | 2026-12-20（Asia/Shanghai） |
| 最终版本（已核对） | `docs/deliveries/T-I11/`：24 文件 / 458914B；补丁 `356510B / 60e9af865240102b6d8c21a2cf79f1f7199fc68a1fdfe1a834ebda40dd9df0e5`；`ledger-format.md` `42562B / 914ee72ff9ab72937ecc2fdc6ce5fffcdbbf174a28a4d2cea5f233d6ed7f2dbd`；`workspace-skeleton.md` `36609B / 661742ea3c99ff5bd8d851266043a9c4d91538f9e477d550fb0156b4ab4370ef`；`FILES.tsv` `2068B / 60343b2420a375a3538c823abd6d96fc5881f9971489297a5dcaf73bd7d27e80`；`SHA256SUMS.txt` `1980B / fe3eae6287f3351216746a567b7cf6525567950d20b504f9d1346a2945a3c026`；T-C01 `129848B / 995b393a8e7c10f35261ff58efb4cd09d7c1e1073e913787f9951ded47542360`（含 §6.6）；T-V11 `65261B / cff2b9cf72d00b1dcef85991d9faeec84e54cba0c6b77e3ddd3469e73c411c6c` |
| 唯一主交付物 | `governance/T-G11/T-G11-governance-rescan-final-2026-12-20.md`（本文件；上一轮报告保留为 `T-G11-governance-review.md`） |
| 结论 | **仍有发现（非阻塞，4 项）**：核心实现、补丁/文档哈希、清单 22/22、夹具/测试/错误码/deny/check-deps 等 G11 归口修复均已核实通过；剩余 1 项中等（依赖明细交叉引用与 5 个 build-only 许可证登记缺口，R-01）+ 3 项低（T-V11 头部旧节残留 R-02、ingest 可选字段精度 R-03、T-G11-13 已知技术债 R-04）。无阻塞级发现。 |

---

## 1. 结论摘要

- **G11 归口项核实结果：全部通过**（逐条见 §2）：04 六表逐记录 `to_json`、05 四个损坏夹具直读、06 18 码触发/顺序、07 夹具路径 4 候选、08 三档依赖口径与 Windows 同值、09 deny 双目标与 wasm32 未覆盖说明、10 U-04 登记在位、11 幽灵文件清除与 22/22 清单、12 字段精度/alias 六维容量、14 ignored 口径与 `DOMAIN_VERSION`。
- **最终版本自洽**：目录 24 文件/458914B；FILES.tsv 22 数据行 × 24 实际文件（多出的恰为 `FILES.tsv`、`SHA256SUMS.txt` 自身），逐项字节/SHA-256 全匹配；`SHA256SUMS.txt` 22/22 OK；`git apply` T-I10+I11 干净（30 文件）；两份文档 `cmp` 与共享交付逐字节一致；`check-deps.py` 本沙箱独立重跑 Linux 与 Windows 输出与 `evidence/deps.log`/`deny-targets.log` 一致；`sha256sums-clean.txt` 30/30 OK。 【外部历史】
- **仍有发现（均非阻塞）**：
  - **R-01（中，文档一致性）**：`ledger-format.md:406` 称“逐包 tier1/tier2/tier3 列表见 `workspace-skeleton.md` §5.3 与 `evidence/deps.log`”，但 `workspace-skeleton.md` §5.3（216-262 行）只有汇总数字、无逐包列表；且 `workspace-skeleton.md:212` 指“完整依赖明细见 `ledger-format.md` §7”，而 `ledger-format.md` §7 表只登记 3 direct + 23 normal 传递 = 26 个，**缺少 5 个 build-only 包（cc/find-msvc-tools/pkg-config/shlex/vcpkg）的版本/许可证明细**；这 5 项许可证仅在 `evidence/deps.log` tier2 出现。另 `deny.toml:5` 注释只提 wasm-only 链，实际目标过滤还排除了 6 个 `cfg(any())` 条件边（文档 §5.2/§6 已提及，注释不完整）。 【外部历史】
  - **R-02（低，验证报告版面）**：T-V11 报告头部 `:7,12` 及 §1–§6 仍写首轮 21 文件/326826B/`942c2781…`/`3814ca23…`、21 passed/0 ignored；§7 仍写 23 文件/373043B/`1d941759…`/`e264905f…`；仅末尾 §8（`:598-716`）为最终 24/458914/`60e9af86…`/`914ee72f…`/`661742ea…`。§7/§8 开头已显式声明旧节作废（`:468,598`），但头部无导航提示。
  - **R-03（低，字段摘要精度）**：`ledger-format.md:96` 已把 revisions 拆为必填/可选，但 `:97` ingest 摘要仍未标注 `candidate`/`candidates`/`dedupe`/`leaseUntil`/`nextAttemptAt`/`error` 的可选性（契约 `contracts.ts:307-333` 均为 `.optional()`）。
  - **R-04（低，已知遗留）**：上一轮 T-G11-13 未使用公共 API/冗余分支/SQL 重复仍存在（源码身份未变，T-V11 U-08 已作为非阻塞技术债登记）；不计为本轮修复失败。

---

## 2. 修复声明逐条核实

> 核实方式：最终树重建（`<历史工作区>/work/final`）、静态代码/测试逐行核对、脚本/清单独立重跑；未重跑 `cargo check/test/deny/audit`（本沙箱无 `gcc/cc`，且用户明确无需重跑上一轮全部代码检查），测试执行结果引用交付 `evidence/` 与 T-V11 最终节（均按最终哈希核对）。 【外部历史】

| 修复项 | 核实结论 | 证据 |
|---|---|---|
| 04 八夹具六表逐记录 `to_json` | **通过** | `tests/ledger_fixtures.rs:35-47` 强制六表 `is_object()`（不再 `if let Some` 跳过）；`:61-128` roots/revisions/ingest/erasure_rules/facet_schemas/aliases 六表逐记录同时断言结构体相等与 `stored.to_json() == *record`；8 个夹具经 Python 核对均含六表（v9 aliases 为空对象）；文档 `ledger-format.md:277` 已按“专项仅 v12 boundary”准确表述 |
| 05 四个损坏夹具直读 | **通过** | `tests/ledger_fixtures.rs:323-378`：`invalid-json.json`/`truncated.json` 直接读文件文本并断言 `serde_json::from_str` 失败（truncated 另断言不以 `}` 结尾）；`version-8/13.json` 直接 `load_fixture` 并断言 `domain=dao_memory_store`、`domainVersion=8/13`、`tables` 为对象，再用夹具 `domainVersion` 写 `ledger_meta` 断言 `LedgerFormatVersionUnsupported`；文档 `ledger-format.md:297-300` 明确披露“3 直读记录 + 4 直读/解析断言”及 Q3=B 等价构造原因 |
| 06 18 码全触发 + 全序断言 | **通过** | `tests/ledger_fixtures.rs:904-1130` 新增 `governance_all_18_codes_trigger_and_full_order`：触发 score/measure/derived/stance/episodeRef/window/alias/ingest/supersedes 并收集 violations，断言集合等于 18 码全集；`WRITE_SIDE_CODE_ORDER`（882-901）与 `stable_code_strings_match_contract_enum`（1154）断言 18 码完整顺序；既有用例断言 score 6、measure 3、alias 4 的顺序，新用例断言 ingest 2 顺序（单码分支各 1 项） |
| 07 夹具路径 4 项 | **通过** | `ledger-format.md:304-309` 四候选（env + `/synthetic` fallback、`CARGO_MANIFEST_DIR/../../../fixtures/...`、`<历史工作区>/fixtures/...`、共享 T-B02）与 `tests/common/mod.rs:44-74` 逐项一致（判定文件 `ledger/ledger-v12-natural.json` 亦一致） |
| 08 三档依赖口径 | **通过** | 本沙箱独立重跑 `python3 scripts/check-deps.py`：`TARGET=x86_64-unknown-linux-gnu`，tier1 direct=3 / external=16，tier2=31，tier3=16 且 `MATCH PASS`，`RESULT=PASS`，输出与 `evidence/deps.log` `diff` 无差异（exit 0）；`--target x86_64-pc-windows-msvc` 独立重跑同样 3/16、31、16 MATCH；`workspace-skeleton.md` 与 `ledger-format.md` 所有数字（3/16/31/16/26、Windows 16/31/16）一致；`evidence/deny-targets.log` 记录一致 【外部历史】 |
| 09 deny 增 Windows 目标并注明 wasm32 未覆盖 | **通过（注释小缺口见 R-01）** | `deny.toml:7-10` `targets=["x86_64-unknown-linux-gnu","x86_64-pc-windows-msvc"]`；`:3-6` 注明 wasm-only 未覆盖；`workspace-skeleton.md:282,462` 与 `ledger-format.md:433` 明确 wasm32-* 未纳入 deny、许可证已登记待用户确认、Windows 未做本地构建实测；`evidence/deny-targets.log` 记录双目标 cargo deny 四类 ok（25 crates / 25 notes 与 4 工作区 +16 目标 normal +5 build-only 自洽）与 Windows check-deps 输出 【外部历史】 |
| 10 U-04 新码登记 | **通过** | T-C01 `contract-baseline.md:594-600` 有 `### 6.6 新格式账本稳定错误码` 与 `LEDGER_FORMAT_VERSION_UNSUPPORTED` 行，`:819,1089-1090` 计数脚本口径登记；`ledger-format.md:179,226-230` 明确“已按 U-04 裁定登记于契约基线 §6.6”，不再标待裁定 |
| 11 幽灵文件/22-22 清单 | **通过** | 最终 delivery 24 文件 = FILES.tsv 22 行 + FILES/SHA 自身；逐项字节/SHA 匹配；`SHA256SUMS.txt` 22/22 OK；`ledger-format.md:510-520` 列出实际 19 个 evidence 文件并说明旧 `clean-verify` 条已移除；全树/交付文档检索无指向不存在证据文件的引用（仅 `:520` 保留“已移除”说明文字）；`doc-cmp.log` 两份文档与共享件一致（本沙箱独立 `cmp` exit 0） |
| 12 字段精度 & alias 六维容量 | **通过（ingest 残余低项见 R-03）** | `ledger-format.md:96` 拆分必填/可选并声明显式 `null` 不接受；`derivedFrom` 至少 1 项且每项 1..256；`:243` 注明 measure `MISSING_SCALE` 仅“存在且空白”触发（与 `governance.ts` 一致）；`:155` 改为 `(tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang))` 六维，与 `store.rs:1576,1910` 及 TS `aliasPrefix` 一致 |
| 14 ignored 口径与 DOMAIN_VERSION | **通过** | `tests/ledger_concurrency.rs:179-180` `#[ignore = "..."]`，父测试 `:138-145` 传 `--ignored`；`:635` 注释改为“rejected before root upsert”；`tests/ledger_fixtures.rs:11,278-279,397` 使用 `DOMAIN_VERSION` 常量；文档 `ledger-format.md:9,278-280` 与 `workspace-skeleton.md:10,16,164` 统一 23 用例 / 22 passed / 1 ignored |

### 2.1 版本/清单/哈希自洽核对

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
docs/deliveries/T-I11: files=24 bytes=458914
patch        356510B  60e9af865240102b6d8c21a2cf79f1f7199fc68a1fdfe1a834ebda40dd9df0e5
ledger-format 42562B  914ee72ff9ab72937ecc2fdc6ce5fffcdbbf174a28a4d2cea5f233d6ed7f2dbd
workspace-skeleton 36609B 661742ea3c99ff5bd8d851266043a9c4d91538f9e477d550fb0156b4ab4370ef
FILES.tsv     2068B   60343b2420a375a3538c823abd6d96fc5881f9971489297a5dcaf73bd7d27e80
SHA256SUMS.txt 1980B  fe3eae6287f3351216746a567b7cf6525567950d20b504f9d1346a2945a3c026
sha256sum -c SHA256SUMS.txt -> 22/22 OK, exit 0
sha256sum -c evidence/sha256sums-clean.txt (reconstructed tree) -> 30/30 OK
cmp docs/rust-rewrite/ledger-format.md delivery -> 0
cmp docs/rust-rewrite/workspace-skeleton.md delivery -> 0
git apply T-I10 + T-I11 on empty repo -> 30 files, exit 0
```

- T-C01 `contract-baseline.md`：129848B / `995b393a…`（含 §6.6，与最终声明一致）。
- T-V11：65261B / `cff2b9cf…`（含 §8 最终节）。
- T-I10：三处 `workspace-skeleton.md` 已删除（`find docs/deliveries/T-I10 -name workspace-skeleton.md` 仅命中历史补丁文件名 `T-I10-workspace-skeleton.patch`）；`SUPERSEDED.md` 1943B / `6a719621d1d808e0861bd8f2cb83953efcb6e975923a8946474787920d3034b2` 指向 T-I11 权威副本；T-I10 `FILES.tsv` 42 行全部存在、`SHA256SUMS.txt` 42 项校验通过。
- 同名文件冲突：权威 `workspace-skeleton.md` 仅存在于 `docs/deliveries/T-I11/`（36609B / `661742ea…`）；T-I10 仅保留历史补丁内旧文档并向 `SUPERSEDED.md` 指向权威，无同路径文件冲突。两目录中同名的 `evidence/*.log`、`FILES.tsv`、`SHA256SUMS.txt` 分属独立交付目录且 T-I10 已标 SUPERSEDED，不构成权威冲突。 【外部历史】

---

## 3. 剩余发现（均非阻塞）

### R-01【中，文档一致性】依赖明细交叉引用不实 + 5 个 build-only 包许可证明细未进入规范文档

- **位置**：
  - `docs/rust-rewrite/ledger-format.md:406`（交叉引用）；
  - `docs/rust-rewrite/workspace-skeleton.md:212`（反向交叉引用）、`:216-262`（§5.3）、`:206`（build-only 仅列名）、`:189-210`（§5.2 明细）；
  - `deny.toml:5`（注释范围）；
  - `deliveries/T-I11/evidence/deps.log`（唯一含 5 个 build-only 许可证明细处）。 【外部历史】
- **证据**：
  - `ledger-format.md:406`：“逐包 tier1/tier2/tier3 列表见 `workspace-skeleton.md` §5.3 与 `evidence/deps.log`”。 【外部历史】
  - 实测 `sed -n '216,263p' workspace-skeleton.md` 中 `tier1-direct|tier1-transitive|tier2-lock|tier3-built` 逐包行数量为 **0**；§5.3 只有汇总数字（`direct=3/external=16`、`tier2=31`、`tier3=16`），并写“完整输出见 `evidence/deps.log`”。 【外部历史】
  - `workspace-skeleton.md:212`：“完整依赖明细（tier1 目标编译 16、tier2 lockfile 全量外部 31、tier3 实际编译 16…）见 `ledger-format.md` §7 与 `evidence/deps.log`”。但 `ledger-format.md:395-432` §7 表只有 3 direct + 23 normal 传递（合计 26），**没有 5 个 build-only（`cc`、`find-msvc-tools`、`pkg-config`、`shlex`、`vcpkg`）的版本/许可证行**；全稿仅正文点名这 5 个包，未给出版本/许可证（`grep 'cc 1.15|find-msvc-tools 0.1|...' docs/rust-rewrite` 无命中）。`evidence/deps.log` tier2 有 31 条逐包行（含 5 个 build-only 的许可证）。 【外部历史】
  - `deny.toml:5` 注释：“排除 libsqlite3-sys 的 wasm-only 可选依赖链”；实际被目标过滤排除的还包括 6 个 `cfg(any())` 条件边（`serde`、`serde_derive`、`proc-macro2`、`quote`、`syn`、`unicode-ident`）；文档 `workspace-skeleton.md:282,462` 与 `ledger-format.md:403,433` 已说明，但 deny.toml 注释不完整。
- **影响**：T-G11-08/U-05 声明“三档口径已统一、31 个全量审计登记”，但两份规范文档互相把“逐包/完整明细”指向对方（或指向不含逐包列表的 §5.3），且 5 个 build-only 包的许可证仅存在于 evidence 日志；读者/审计按文档无法在规范内完成 31 个许可证登记核对，仍存在文档间引用漂移。
- **建议归属任务**：T-I11 文档负责人（由 `dsh-eng-manager` 派单）在 `ledger-format.md §7` 补齐 tier2 全量 31 的版本/许可证表（或明确“逐包唯一明细以 `evidence/deps.log` 为准”，修正 `:406` 对 §5.3 的引用），同步 `workspace-skeleton.md:212/§5.3`，并补全 `deny.toml:5` 关于 `cfg(any())` 条件边的说明；若需 T-V11 复核则在 T-V11 增补中确认。 【外部历史】

### R-02【低，验证报告版面】T-V11 最终报告头部/旧节仍保留旧哈希与旧结论，仅末尾 §8 取代

- **位置**：`governance/T-V11/T-V11-ledger-verify.md:7,12,20,73,115,259,373`（首轮 21 文件/326826B/942c2781/3814ca23、21 passed/0 ignored、U-03/U-04/U-05/U-06 旧状态）；`:474-479`（§7 中间态 23 文件/373043B/1d941759/e264905f）；`:468,598` 的作废说明；`:604-719` §8 最终事实。
- **证据**：`grep` 显示报告开头表仍写“21 文件 / 326826 字节；补丁 942c2781…；ledger-format 3814ca23…”；§7 写 23/373043/282002/1d941759/e264905f；§8 才写最终 24/458914/60e9af86/914ee72f/661742ea/22 passed+1 ignored。虽 `:468` 写“交付封装以本节为准”、`:598` 写“本节结论取代 §7”，但文件头无“最终版见 §8”的提示。
- **影响**：若下游/审计按头部或 §1 读取，会得到作废哈希与旧测试计数；作为“最终唯一验证报告”存在可误读的版面漂移（结论实质已通过，非验收阻塞）。
- **建议归属任务**：T-V11 报告维护（测试角色，经 manager）：在首部增加最终版指引/改正头部元数据，或单独输出最终版报告并保留旧版为历史附件；旧节可保留但需在头部明确“历史”。

### R-03【低，字段摘要精度】ingest 可选字段未在 §3.2 标明可选

- **位置**：`ledger-format.md:97` ↔ `docs/deliveries/T-C01` 契约来源 `contracts.ts:307-333`、`model.rs:1372-1418`、`schema.rs:94-109`。
- **证据**：`ingestRecordSchema` 中 `candidate`、`candidates`、`dedupe`、`leaseUntil`、`nextAttemptAt`、`error` 均为 `.optional()`，`resultRevisionId` 亦为 `.optional()`；文档 `:97` 仅描述类型/上限，未像 `:96` revisions 那样标注“可选/缺省/NULL”；`resultRevisionId` 写“可空字符串”尚可涵盖缺省，但其余 5 项易被读成必填。
- **影响**：与 T-G11-12 同类字段精度残余；实现/测试按文档可能误加必填假设（当前代码已按契约实现，无代码缺陷）。
- **建议归属任务**：T-I11 文档负责人（低优先）。

### R-04【低，已知遗留】T-G11-13 未使用/未测试 API 与冗余分支仍开放

- **位置**：`ledger-format.md:264-265`（列出 `compare_and_set_root`、`list_ingest`、`list_erasure_rules`、`list_facet_schemas`、`put_facet_schema`）；`store.rs:1486,1716,952,1792,1745`；`model.rs` 多个嵌套 `validate` 方法；`store.rs:129-137,155-158` 无差别 quarantine 分支、alias 身份 SQL 三处重复（`1371,1576,1910`）。
- **证据**：`grep -RIn '<name>' tests` 对上述 5 个 API 均为 0；嵌套 `validate` 显式调用 0；源码 6 文件哈希与上一轮一致（`error 57ef1891…`、`governance 9d8ebddc…`、`model 18e1004b…`、`mod 45916d6c…`、`schema 754e9cee…`、`store ae4e4a01…`），T-V11 `:719` U-08 已明确登记为“非阻塞低优先技术债”。
- **影响**：无回归，仅覆盖/维护性债务；不计入本轮修复失败，但全量重扫仍如实列为未闭合。
- **建议归属任务**：T-I11/T-I22 后续维护（低优先，视验收裁定排期）。

---

## 4. 零命中/一致性检查（范围限定）

| 检查 | 范围 | 结果 |
|---|---|---|
| 幽灵证据文件名引用 | 最终树 `docs/rust-rewrite/*.md` 引用文件名 vs `deliveries/T-I11/evidence/` 19 文件 | 19/19 存在；无 `clean-verify.log` 作为证据引用（仅 `ledger-format.md:520` 说明其已移除）；`clean-verify` 只出现在 T-V11 历史旧节（R-02） 【外部历史】 |
| 20 项证据清单 | `ledger-format.md:517` 与 `workspace-skeleton.md:476` 列表 vs 目录 | 19/19 实际存在、无多/缺 |
| 清单完整性 | `FILES.tsv` 22 行 vs 24 实际文件 | 差集恰为 `FILES.tsv`/`SHA256SUMS.txt` 自身；字节/SHA 零不匹配 |
| 文档哈希 | 补丁应用后 docs vs T-I11 共享件 | 两文档 `cmp` exit 0（`914ee72f…`/`661742ea…`） |
| 同名文件冲突 | T-I10 vs T-I11 `*workspace-skeleton*` / `workspace-skeleton.md` | T-I10 无权威文档副本（仅历史补丁与 `SUPERSEDED.md`）；T-I11 唯一权威；无冲突 |
| U-04 登记 | `ledger-format.md:179,226-230`、T-C01 `:594-600,819` | 登记在位，引用 §6.6 一致 |
| 文档数字一致性 | 两文档 grep 3/16/31/16/26、22 passed/1 ignored、deny 双目标、5 build-only 名称 | 所有计数与 TARGET 结果一致；仅 R-01 明细引用/许可证表缺 5 项、R-03 可选性、R-02 旧节 |
| 依赖脚本口径 | 本沙箱重跑 Linux/Windows | `3/16/31/16 MATCH PASS` 两目标一致，输出与 `evidence/deps.log` 一致；`scripts/check-deps.py` 哈希 `4c69fae5…` 【外部历史】 |

**未复跑项（透明声明）**：本沙箱无 `gcc/cc`，未独立重跑 `cargo check/test/deny/audit`；上述测试/审计结论基于交付 `evidence/`（`cargo-test.log` 22 passed/1 ignored、`cargo-deny.log` 四类 ok、`cargo-audit.log` 35 包 0 漏洞）与 T-V11 §8 独立记录，并与最终补丁/文档哈希交叉核对。本报告未修改任何交付物、契约基线、夹具、任务图或 T-V11 报告。 【外部历史】

---

## 5. 下一步

1. 非阻塞处理 R-01：由 T-I11 文档负责人补齐 tier2 31 包明细/许可证表并修正 §5.3 引用，`deny.toml` 注释补 `cfg(any())` 说明；R-02 由 T-V11 增补/改头部；R-03/R-04 记入后续维护。
2. 本轮最终版本的代码/测试/补丁/清单/核心文档已满足 T-G11 归口修复要求；在上述文档项处理前，建议状态表述为“**实现与验证层面通过；文档一致性残余 R-01/R-02/R-03 与已知技术债 R-04 待收口（均非阻塞）**”。
