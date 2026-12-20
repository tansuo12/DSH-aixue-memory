# T-VL01R：许可与发布链冻结快照独立复验报告

> 更正注记：仓库标识于 2026-12-20 更正为 `tansuo12/DSH-aixue-memory`，仅标识变更，不涉及结论、哈希、退出码或证据。

> 历史验证结论说明（2026-12-20 T-G18R）：本报告为历史独立验证快照，其判定、哈希与证据记录按当时快照保留；按 2026-12-20 用户裁定，当前仓库为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。

| 项 | 值 |
|---|---|
| 任务 | T-VL01 复验（T-VL01R）：对冻结快照做许可与发布链的最终独立判定 |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 责任角色 | 独立验证（测试）；未参与实现、未修改任何交付物 |
| 验证对象 | 共享盘 `rust-rewrite/deliveries/` 的冻结件（T-L03、T-L01 主+manifest、T-L02 补丁+SECURITY.md、T-L04 `release-checklist.md`/`release-check.sh`、链上依赖 T-I12/T-I14）；其余链上补丁取冻结快照对应文件 |
| 取件时点 | 2026-12-20T10:09:09+08:00 复制到 `<历史工作区>/tvl01r/snapshot`（560 文件，逐文件 SHA-256 清单） |
| 冻结件记录哈希 | T-L04 `release-checklist.md`=`9693cdfd4fc6b4f83c80e990baa5093444597d3fd2338db2df955f3c8854c306` / 48918B；`release-check.sh`=`f526dafcd59d91827e7732e64d6324e7177a3edc725ca0a12dbd03bd57de30b5` / 41187B；`check-doc-consistency.sh`=`906da16766971521bc99a3aa546e4f16cc911ee97f17c16eae259e08c4895b9c` / 5984B；T-I12=`f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96` / 319947B；T-I14=`650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f` / 483433B |
| 证据目录 | `verification/T-VL01R-evidence/`（均为本任务独立执行输出；另复制于 `<历史工作区>/verification/T-VL01R-evidence/`） 【外部历史】 |
| 约束遵守 | 只读核验；未修改任何交付物；未接触目标仓库 `tansuo12/DSH-aixue-memory`；仅只读克隆公开上游 `deepseek-ai/deepseek-harness` 的 LICENSE 历史；未写密钥/个人数据/构建产物到交付物 |
| 快照状态 | **冻结件无漂移**：派单 9 项冻结件 + T-L04 `check-doc-consistency.sh` 共 10 件，取件与结束（10:20:16）逐字节一致（`cmp` 全 0）；本地快照逐文件 `sha256sum -c` exit 0。取件后共享盘仅出现非冻结新增/更新（T-I15、T-I23、T-V13 文档/证据），见 F-04 与 §1.3 |

## 0. 结论（两部分分开陈述）

### 0.1 许可与发布工件本身：**PASS**

冻结快照上的许可事实、发布链、门禁脚本、`SECURITY.md` §15 冷索引披露与 T-L04 工件均可独立复核通过，未发现 High/Medium 阻断缺陷；仅有 3 项 Low 文档瑕疵（F-01～F-03，不改变许可事实与发布链结论）：

1. 冻结件哈希全部匹配，`FILES.tsv` / `SHA256SUMS.txt` 复算 0 坏行；T-L01 主补丁确为 5 个新文件。
2. 权威链 10 步（T-I10→I11→I22→T-I12→T-I16→T-L03 v3→T-I14→T-L02→T-L01 主→manifest）正向 `--check`/apply 全 0、逆向 `-R` 全 0、剩余文件 0；T-I14 位于 T-L03 v3 之后可干净应用。
3. 两份上游许可文本与官方原文逐字节一致；NOTICE 两时点/不背书齐全；23 个派生头保留上游归属并指向 BSD-3；registry、SPDX 头门禁、license policy、负向证明与独立临时 crate 测试全部符合预期。
4. `SECURITY.md` §15 的冷索引披露（三表、WAL/NORMAL、无静态加密、无目录写者锁、erasure 为查询过滤、Session 不经 memory erasure 过滤、热库 purge 不清冷库、损坏降级）与 T-I12 代码事实全部一致（26/26 项事实检查通过）。引用存在性与行范围复算：本报告覆盖 142 处（包含 T-L02 的 138 处及 4 处未计入项），文件存在/范围/端点非空 **bad=0**；内容锚点校验发现 1 处 Low 漂移（F-01）。
5. T-L04 的文档计数 258/101 在**冻结快照**上精确复现（与检查单 §5.2 一致，256/97 的差异来源亦复算一致）；除本机无 `gcc` 导致 3 项编译相关检查无法原样通过外，`release-check.sh` 其余全部条目与文档记载一致。

### 0.2 发布门：**FAIL（历史验证结论；2026-12-20 裁定后：公开时点待定，本轮不判定发布）**——独立于 0.1 的结论

按 T-L04 检查单与本次原样复跑，`RELEASE_GATE=FAIL`，`release-check.sh` exit **1**：

- **用户侧未关闭项（T-L04 记载且本次复核确认）**：C2-09 托管 GitHub Actions **NOT_RUN**；U3-01 Windows x64 **NOT_RUN**；U3-02 真实旧数据夹具 **L2-受限**；U3-03 DSH 宿主集成 **NOT_RUN**；S5-01～S5-04 全部 **PENDING**。
- **文档一致性门（T-L04 自身判定）**：D4-01 术语 **FAIL**（258 行/唯一 255 行）、D4-02 路径 **FAIL**（101 行，1 处 Windows staging 例外）、D4-03 advisory 86 行；该门未收口，不属于“许可工件缺陷”，但仍是发布门 FAIL 的组成部分，不能只归因于用户侧事项。
- **本沙箱环境限制（非工件缺陷）**：无 `gcc`/`make`，`release-check.sh` 复跑中 C2-04、C2-12、C2-07 因 `cargo check` 找不到链接器 `cc`（exit 101）而 FAIL；`verify.sh` 的 `RESULT=ALL_PASS` 与 167/215 测试通过数**未在本机独立复现**（见 §5、§7）。

> 即：**许可与发布工件本身 PASS**，但**发布门仍 FAIL**；两者不可合并为单一“通过”。在用户完成托管 CI、Windows、DSH 宿主、真实夹具与签字，并闭合文档一致性门之前，当时判定为阻断进入发布；按 2026-12-20 裁定，当前为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。

---

## 1. 取件、冻结哈希与清单复算

### 1.1 冻结件逐一匹配

| 交付件 | 派单/记录哈希 | 实算 SHA-256 | 字节 | 结果 |
|---|---|---|---|:---:|
| `T-L03/T-L03-ci-gate.patch` | `019cea4b…` | `019cea4b9d64244888a87dac0d065c49ca9ad68315cecbbe1b06c5088ef8ea62` | 110932 | 匹配 |
| `T-L01/T-L01-source-license-registry.patch` | `3808da26…` / 43827B / 5 文件 | `3808da26c15d3901c7684f404baccc8fcb16831a111e95136086cefda0524d60` | 43827 | 匹配；`diff --git`=5，全为 `new file mode` |
| `T-L01/T-L01-manifest-headers.patch` | `f26f743b…` / 1998B | `f26f743b5043405b3daa0727472d45705206405f2d4720ab8c1d0497c4b7382b` | 1998 | 匹配 |
| `T-L02/T-L02-security-md.patch` | `9041de67…` | `9041de67caf80dc6411330aa13a75883526e3ac8db338b1a7815d65763aceccb` | 43497 | 匹配 |
| `T-L02/SECURITY.md` | `a2801ef9…` | `a2801ef948e65dfbf27012c4614d22abe2faee3cae89cfa648a8a7b9aa63b447` | 43128 | 匹配 |
| `T-L04/release-checklist.md` | 取件记录 | `9693cdfd4fc6b4f83c80e990baa5093444597d3fd2338db2df955f3c8854c306` | 48918 | 记录并匹配 |
| `T-L04/scripts/release-check.sh` | 取件记录 | `f526dafcd59d91827e7732e64d6324e7177a3edc725ca0a12dbd03bd57de30b5` | 41187 | 记录并匹配 【外部历史】 |
| `T-I12/T-I12-cold-index.patch` | `f67907e8…` | `f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96` | 319947 | 匹配 |
| `T-I14/T-I14-memory-core.patch` | `650d533f…` | `650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f` | 483433 | 匹配 |
| `T-L04/scripts/check-doc-consistency.sh` | 取件记录 | `906da16766971521bc99a3aa546e4f16cc911ee97f17c16eae259e08c4895b9c` | 5984 | 记录并匹配 【外部历史】 |

T-L01 主补丁 5 个新增文件：`NOTICE`、`docs/rust-rewrite/license-provenance.md`、`licenses/DSH-BSD-3-Clause.txt`、`licenses/DSH-MIT.txt`、`scripts/check-license-registry.py`。

### 1.2 `SHA256SUMS.txt` 与 `FILES.tsv` 复算

- `sha256sum -c SHA256SUMS.txt`（各交付目录内）：T-I10(42)、T-I11(22)、T-I22(22)、T-I12(14)、T-I14(14)、T-I16(15)、T-L01(29)、T-L02(13)、T-L03(48)、T-L04(29) 全部 **exit 0、0 FAILED**。
- `FILES.tsv` 逐行（字节数 + SHA-256）复算：

| 交付 | 行数 | 通过 | 坏行 | 校验字节 |
|---|---:|---:|---:|---:|
| T-I10 | 42 | 42 | 0 | 131479 |
| T-I11 | 22 | 22 | 0 | 531625 |
| T-I22 | 22 | 22 | 0 | 289296 |
| T-I12 | 14 | 14 | 0 | 375636 |
| T-I14 | 13 | 13 | 0 | 76839（该目录 FILES 列为 path/bytes/sha） |
| T-I16 | 15 | 15 | 0 | 430708 |
| T-L01 | 29 | 29 | 0 | 147045 |
| T-L02 | 13 | 13 | 0 | 142090 |
| T-L03 | 48 | 48 | 0 | 274187 |
| T-L04 | 29 | 29 | 0 | 402672 |

- 旧哈希 grep（排除 evidence、补丁文本）：`b98470f1…`/`43d98031…` 不再出现在 T-L04 检查单/脚本中；仅存在于 T-L05 历史报告与 T-L03 report 的“旧版本已失效”标注中（见 F-03/F-05）。T-L04 文档/脚本中当前 11 个补丁哈希引用齐全。
- 证据：`00-frozen-integrity.log`、`01-manifests-frozen.log`、`02-chain-apply.log`。

### 1.3 取件后共享盘非冻结变更（不改变冻结件判定）

验证期间共享盘 `deliveries/` 新增/更新了**不在本次冻结哈希清单内**的内容： 【外部历史】

- 新增 `deliveries/T-I15/`（10:18:56 左右）、`deliveries/T-I23/`（10:15:33 左右）； 【外部历史】
- `docs/deliveries/T-V13/T-V13-migration-verify.md` 被更新并新增 `evidence/14…19-reverify-*`； 【外部历史】
- 派单 9 项冻结件 + `check-doc-consistency.sh`（共 10 件）在 10:20:16 仍与取件时逐字节一致（`cmp=0`），T-L04 自身未被改动。
- 因此**不构成“冻结快照漂移”**；但 live 当前文档一致性计数变为 **264 术语 / 108 路径**（冻结快照为 258/101）；差异完全来自新增 T-I15（+2 术语/+3 路径）与 T-I23（+4/+4），T-V13 更新未改变计数。若发布范围要纳入这些新交付，须由 manager 重新冻结并重跑。证据：`06a-shared-post-pickup-delta.log`、`06b-live-doc-consistency.log`、`06c-live-doc-delta.log`。

---

## 2. 发布链：全新仓库正向与逆向

在全新 `git init -q` 空树按 T-L04 §1.2 顺序逐补丁核对哈希后执行 `git apply --check` → `git apply`（均 exit 0）：

| 步 | 补丁 | 实算 SHA-256（全） | 字节 | check | apply | 应用后文件数 |
|---:|---|---|---:|---:|---:|---:|
| 1 | T-I10-workspace-skeleton.patch | `09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1` | 57513 | 0 | 0 | 20 |
| 2 | T-I11-sqlite-ledger.patch | `0e2e678464c159683764e8fe3411fc70eebeb50da728f64bfc13b2c96b580eb5` | 358251 | 0 | 0 | 30 |
| 3 | T-I22-ledger-lifecycle.patch | `9cc57cd52f7dd33a3d8bcd7a8a7d507278068ceb535617216ed01f248ffb026c` | 200960 | 0 | 0 | 38 |
| 4 | T-I12-cold-index.patch | `f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96` | 319947 | 0 | 0 | 61 |
| 5 | T-I16-config-extensions.patch | `e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6` | 345425 | 0 | 0 | 93 |
| 6 | T-L03-ci-gate.patch (v3) | `019cea4b9d64244888a87dac0d065c49ca9ad68315cecbbe1b06c5088ef8ea62` | 110932 | 0 | 0 | 96 |
| 7 | T-I14-memory-core.patch | `650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f` | 483433 | 0 | 0 | 124 |
| 8 | T-L02-security-md.patch | `9041de67caf80dc6411330aa13a75883526e3ac8db338b1a7815d65763aceccb` | 43497 | 0 | 0 | 125 |
| 9 | T-L01-source-license-registry.patch | `3808da26c15d3901c7684f404baccc8fcb16831a111e95136086cefda0524d60` | 43827 | 0 | 0 | 130 |
| 10 | T-L01-manifest-headers.patch | `f26f743b5043405b3daa0727472d45705206405f2d4720ab8c1d0497c4b7382b` | 1998 | 0 | 0 | 130 |

- 正向：`FORWARD_ALL_EXIT=0`，最终 130 文件。
- 逆向（10→1）：每步 `git apply --check -R` 与 `git apply -R` 均 exit 0，`REVERSE_ALL_EXIT=0`，`REMAINING_FILES=0`，`git status --porcelain` 为空。
- **T-I14 位置确认**：位于 T-L03 v3 之后（第 7 步）可干净应用；应用后文件数 96→124。T-L04 记录的“T-I14 在 T-I16 之前失败”的探针结论未在本次重跑（不在派单强制项），但当前顺序已实测独立通过。
- 证据：`02-chain-apply.log`。

---

## 3. 许可事实

### 3.1 上游原文逐字节核对（公开上游只读克隆）

```text
git clone --filter=blob:none --no-checkout https://github.com/deepseek-ai/deepseek-harness.git /tmp/dsh-clone
git log --follow --format='%H|%cI|%aI|%s' --date=iso -- LICENSE
```

- LICENSE 历史仅两提交：
  - `b67e81ac97647270b3002d78532baf3a5b68cbc3`（2026-06-10T22:58:56+08:00，BSD-3 时点）
  - `c905c4694e317eff1f529f0fed047c2ce202d11a`（2026-08-13T13:07:24+08:00，“Adopt MIT for DSH packages”）
- 官方 blob SHA-256：BSD-3 = `016b90d00affcf71474b7b279100cdee80564014f57482f56d55ca0608219c99`；MIT = `ebb4f09972aee8608be255debaf78451a68e95c290f55c240dec2ecfa16ea6be`（= `9e7a095…` HEAD 基线 LICENSE；HEAD=`9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`，tag `dsh-v0.3.0-rc.4`=`22a53e17f6b4c38096bfa655da76c46f2f9887b3`）。
- `cmp` 交付文件 vs 官方 blob：`licenses/DSH-BSD-3-Clause.txt` **exit 0**；`licenses/DSH-MIT.txt` **exit 0**；MIT 与 HEAD 基线 **exit 0**（逐字节一致）。

### 3.2 NOTICE：两时点 / 不主张背书

全部命中：MIT 基线（`9e7a095…`/`0.3.0-rc.4`/`22a53e17…`）、BSD-3 时点（`b67e81ac…`/`2026-06-10`/`Copyright (c) 2026, DeepSeek`）、MIT 切换（`c905c469…`/`2026-08-13`）、两份许可文件指向、`不隶属`/`不主张任何官方认可或官方背书`/英文 `not affiliated with, endorsed by, or sponsored by`。

- **Low 提示（F-02）**：NOTICE 未出现字面“派生/derived”，以“独立 Rust 重写 + 来源仓库 + 两时点”表述；`docs/rust-rewrite/license-provenance.md` 与 23 个源文件头有显式 `DSH-derived`。L1-05 门禁允许由台账满足，不阻断。

### 3.3 SPDX / 版权头 / 23 个派生文件

- 应用树（含 T-I14）：`crates/**/*.rs` 88 + `scripts/**/*.py` 4 + `scripts/**/*.sh` 3 = **95**；前 5 行均含 SPDX + Copyright，`check-spdx-headers.py` **exit 0**（95/95）。
- 不含 T-I14：**69**（62 `.rs` + 7 脚本），`check-spdx-headers.py` **exit 0**（69/69）。
- manifest：根 `Cargo.toml`、6 个成员 `Cargo.toml`（含 `dao-config`、`dao-memory`）、`rust-toolchain.toml` = **8/8** 含 `# SPDX-License-Identifier: MIT` + `# Copyright (c) 2026 DSH-DAO`；6/6 个包 `Cargo.toml` 均 `license = "MIT"`（workspace root 无 package 字段）。
- 23 个派生文件（`dao-core/src/cold/` 14 + `dao-core/src/ledger/` 9），4 行头逐文件完全一致（`derived_header_bad=0`）：
  1. `// SPDX-License-Identifier: MIT`
  2. `// Copyright (c) 2026 DSH-DAO`
  3. `// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.`
  4. `// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.`
- `check-license-registry.py`（含 `--emit-tsv`）**exit 0**、`RESULT=PASS`、`dsh_derived_declarations=OK`；分类：95 文件 = own 72 + dsh_derived 23（不含 T-I14 的 69 = own 46 + dsh_derived 23）。
- SPDX 头负向（临时副本删除 `dao-core/src/lib.rs` 前两行）：`check-spdx-headers.py` exit **1**（94/95，列出缺失文件），`check-license-registry.py` exit **1**（`RESULT=FAIL`）。

### 3.4 门禁退出码与负向/正对照

| 检查 | 结果 / 退出码 |
|---|---|
| `check-spdx-headers.py`（含 T-I14 / 不含） | `OK (95/95)` exit **0**；`OK (69/69)` exit **0** |
| `check-license-registry.py`（含/不含） | `RESULT=PASS` exit **0** / exit **0** |
| `check-license-policy.py`（含 T-I14） | `RESULT=PASS` exit **0**；workspace 6 + external 31 = **37** 包；allow_exact 7 项、exceptions empty、deny key absent、copyleft explicit deny 均 OK；双 target `cargo metadata` OK |
| `check-license-policy.py`（不含 T-I14） | `RESULT=PASS` exit **0**；5 + 31 = **36** 包 |
| `test-license-policy.sh` | exit **0**、`RESULT=PASS`；MIT 正对照 `cargo_deny_positive_exit=0`/`licenses ok`；7 个 copyleft 各 `cargo_deny_reject_exit=4`、`RESULT=REJECT`、`check_license_policy_reject_exit=2`；白名单 7/7；`Unlicense` 单用 exit 2；`MIT AND GPL-3.0-only` exit 2 |
| 独立临时 crate `MIT`（正对照） | cargo deny **0**（`licenses ok`）；policy workspace scan **0**；`--check-expression` **0** |
| 独立临时 crate `GPL-3.0-only` | cargo deny **4**（`rejected: license is not explicitly allowed`/`licenses FAILED`）；policy scan **1**（`RESULT=FAIL`）；expression **2** |
| 独立临时 crate `AGPL-3.0-only` | cargo deny **4**；policy scan **1**；expression **2** |
| 独立临时 crate `LGPL-3.0-only` | cargo deny **4**；policy scan **1**；expression **2** |
| 独立临时 crate `SSPL-1.0` | cargo deny **4**；policy scan **1**；expression **2** |
| 独立临时 crate「无 license 表达式」 | cargo deny **4**（`error[unlicensed] … is unlicensed`）；policy scan **1**（`has no license expression`/`RESULT=FAIL`）；expression `NOASSERTION` **2** |
| SPDX 头负向 | SPDX **1**；registry **1** |

证据：`03a-license-gates.log`、`03b-temp-crate-gates.log`、`03c-license-upstream-notice-headers.log`、`test-license-policy.log`、`license-policy-applied*.log`、`registry-*.log`、`registry-with-tsv.log`。

---

## 4. `SECURITY.md`：§15 冷索引事实与全量引用复算

### 4.1 §15 冷索引披露 vs T-I12 代码事实（26/26 检查通过，exit 0）

| 用户要求核对的事实 | 实际代码证据 | 结论 |
|---|---|---|
| 三表 `documents`/`reviews`/`state`，值列为 JSON 文本 | `cold/sqlite_store.rs:27-31` SCHEMA 三条 `CREATE TABLE ... value TEXT NOT NULL`；`serde_json::to_string/from_str` 编解码 | 一致 |
| WAL / synchronous=NORMAL / busy_timeout=5000 / mmap | `cold/sqlite_store.rs:163-203`：非 `:memory:` 执行 `PRAGMA journal_mode = WAL; PRAGMA mmap_size = 256MiB`；全部执行 `PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000`（常量 `COLD_BUSY_TIMEOUT_MS=5_000`、`COLD_MMAP_BYTES=256*1024*1024`） | 一致 |
| 无静态加密 | `cold/` 全目录 grep 无 `PRAGMA key`/`sqlcipher`/`encrypt*`；依赖无加密组件 | 一致 |
| 无目录级写者锁 | `cold/` 全目录无 `WriterLock`/`writer_lock`/`.dao-ledger.writer.lock`/`try_lock`/`flock`；`ColdSqliteStore::open` 直接 `Connection::open`（`:180`），仅 `create_dir_all`（`:173`） | 一致 |
| erasure 为查询过滤，非物理删除 | `service.rs:567-589` `matches()` 对 `ColdDocType::Memory` 调 `self.ledger.check_erasure(scope, memory_id)`；`ColdStorage` trait（`storage.rs:16-44`）无任何删除方法；`cold/` 无 `DELETE FROM`/`drop table`/`remove_file` | 一致 |
| Session 不经 memory erasure 过滤 | `matches()` 中 `check_erasure` 仅在 `document.doc_type == ColdDocType::Memory` 分支；Session 分支不调用；默认 `doc_types` 含 Memory+Session | 一致 |
| 热库 purge 不清冷库 | `ledger/erasure.rs` 及 `ledger/*.rs` 无任何 cold 引用；冷库为独立 `ColdConfig.path` 文件 | 一致 |
| 损坏降级（含队列/版本/截断/Session 证据） | `decode_*` 失败→`ColdError::index_corrupt`（`MEMORY_COLD_INDEX_CORRUPT`）；`sqlite_error`→`index_stale`（`MEMORY_COLD_INDEX_STALE`）；`try_open` 失败置 `opened=false` + `last_error`（`service.rs:375-423`）；openAt Startup/FirstSearch/Never 行为符合；`load_cold_index` 只读 documents/state、不读 reviews；无 `user_version` 检查；`evidence.rs:411-445` 区分 missing/unavailable | 一致 |
| 账本/冷库明文与权限建议、无只读模式 | §15 与 §4/§5 表述一致；冷库无 `chmod`/只读模式；`open` 会建表并写 WAL | 一致 |
| 冷索引相关引用行号 | 全部冷引用 43 处（含 §14 行 203 的 `sqlite_store.rs:27-31`、`:163-203` 等）行范围有效、内容锚点核对通过 | 一致 |

### 4.2 引用复算（全查，不抽样）

- 独立解析器（`verification/T-VL01R-evidence/validate_security_refs.py`）提取所有 Markdown 链接后“第 N–M 行”组与 §14 显式 `path:line`/`:line` 简写，解析隐式引用（如“测试第 415–422 行”→`cold_store_fixtures.rs`）： 【外部历史】
  - 共 **142 处**引用（`refs_checked=142 bad=0`，exit **0**）：文件存在、行范围在文件内、首尾行非空全部通过。
  - 与 T-L02 记载的 138 处差异：138 = 旧 96 + 冷 42；本报告多展开 3 处 `dao-config/src/lib.rs` 引用（SECURITY 第 156/199/200 行）与 1 处隐式测试引用（第 228 行 `cold_store_fixtures.rs:415-422`），故为 142，均为真实有效引用。
- 内容锚点复核 T-L02 `line-ref-audit.log` 的 55 个 `exact=True` 映射：**55 个匹配，1 个漂移**（F-01）：
  - `crates/core/dao-core/Cargo.toml:10-13`（SECURITY.md 第 67、191 行）应覆盖直接依赖 `rusqlite`/`serde_json`/`unicode-normalization`；在最终全链（含 T-L01 manifest +2 行头）中，第 10–13 行为 `publish = false`/空行/`[dependencies]`/`rusqlite`，三依赖实际位于 **12–15 行**。
  - 根因：T-L02 验证链不含 T-L01 manifest，其行号审计记录 `Cargo.toml:10-13 exact=True | [dependencies]` 在未加头树成立（`/tmp/tvl01r-prel01` 复核第 10–13 行为 `[dependencies]`+3 依赖）；T-L01 manifest 为 6 个 manifest 各加 2 行头后偏移 +2。T-L02 报告 §5 已自标“后续叠放 T-L01 可能漂移”。
  - 该范围仍包含 `[dependencies]` 与 `rusqlite`，文件/范围有效，“直接依赖仅 3 个”事实仍成立；仅行范围截断。定级 **Low**，不影响 §15 冷索引披露（§15 引用全部通过），不阻断许可与发布工件。

证据：`04a-security-refs.log`、`04b-security-facts.log`、`04c-ref-content-audit.log`。

---

## 5. T-L04 可复现性

### 5.1 `check-doc-consistency.sh` 原样复跑

命令：`bash deliveries/T-L04/scripts/check-doc-consistency.sh --deliveries <snapshot>/deliveries --docs <snapshot>/docs` → **exit 1**（`DOC_CONSISTENCY=FAIL`，与文档记载一致）。 【外部历史】

```text
scanned_markdown_files=31
doc_term_hard_fail=258
doc_term_unique_lines=255
  ts_phrase_variant=4
  legacy_alias=254
doc_path_hard_fail=101
doc_path_exceptions=1
doc_readability_advisory=86
DOC_CONSISTENCY=FAIL
```

- 与 T-L04 检查单 §5.2/§5.4 **完全一致**（258 术语/唯一 255、101 路径、1 例外、86 advisory）。
- 治理方 256/97 的差异来源复算一致：扣除新到文档 `T-I13/migration.md`(+1 术语)、`T-I14/memory-core.md`(+1 术语、+3 路径)、`T-V13/T-V13-migration-verify.md`(+1 路径) 即 **256/97**；逐文件归属见 `05d-doc-count-attribution.log`。
- **当前 live 共享盘**（取件后新增 T-I15/T-I23、T-V13 更新）复算为 **264 术语 / 108 路径 / 86 advisory**（T-I15 +2/+3，T-I23 +4/+4）；这是非冻结新增造成，已记 F-04。冻结快照口径仍为 258/101。

### 5.2 `release-check.sh` 原样复跑

命令：`bash deliveries/T-L04/scripts/release-check.sh --deliveries <snapshot>/deliveries --docs <snapshot>/docs --evidence <evidence>/release-check-rerun --scope release` → **exit 1**。 【外部历史】

| 项 | T-L04 文档记载 | 本次复跑 | 核对说明 |
|---|---|---|---|
| L1-01～L1-08（门① 来源与许可） | PASS | **全部 PASS** | `GATE_LICENSE=PASS`；registry/SPDX/policy/负向证明/哈希均独立复核 |
| C2-01 工具链 | PASS | PASS | rustc/cargo 1.100.1、deny 0.22.3、audit 0.23.0；`gcc`/`make` NOT_FOUND（记录于 env） |
| C2-02 不含 T-I14 干净应用 | PASS | **PASS**（`BASE_NO_TI14_APPLY_EXIT=0`） | 8 步 check/apply=0 |
| C2-03 含 T-I14 最终链干净应用 | PASS | **PASS**（`STRICT_CHAIN_EXIT=0`） | 10 步 check/apply=0 |
| C2-04 含 T-I14 `verify.sh` | PASS：exit0、ALL_PASS、6 成员、215 passed/0 failed/1 ignored | **FAIL（环境）**：`verify_exit=101`，`cargo check` 报 `linker cc not found` | 无 gcc；非工件缺陷；215 未独立复现 |
| C2-12 不含 T-I14 `verify.sh` | PASS：exit0、ALL_PASS、5 成员、167 passed/0 failed/1 ignored | **FAIL（环境）**：`verify_exit=101` | 同上；167 未独立复现 |
| C2-05 白名单/双目标/策略 | PASS，37/36 包 | **PASS** | 独立策略输出 37/36 包、allow_exact 7、exceptions empty、target metadata OK |
| C2-06 负向证明 | PASS，7×exit4、MIT exit0 | **PASS** | `test-license-policy.sh` 独立 exit0 |
| C2-07 deny 四类 + audit | PASS，37/36 deps | **FAIL（环境）**：verify log 因 cargo check 中断缺失 | 独立运行 `cargo deny --offline` 两树均 **exit0**（四类 ok）、`cargo audit` **exit0**（扫描 37/36 deps） |
| C2-08 CI 接线 | PASS | PASS | 9 个必查步骤全命中 |
| C2-11 provenance/registry | PASS | **PASS** | `check-license-registry.py` RESULT=PASS |
| C2-09 托管 CI | NOT_RUN | NOT_RUN | 无 push/PR、无 sentinel |
| C2-10 泄露/产物 | PASS | PASS | `forbidden_files=0 forbidden_dirs=0 secret_pattern_hits=0` |
| D4-01 术语 | FAIL 258 | **FAIL 258** | 同 §5.1 |
| D4-02 路径 | FAIL 101 | **FAIL 101** | 同 §5.1 |
| D4-03 advisory | INFO 86 | INFO 86 | 同 §5.1 |
| D4-04 命名/映射 | PASS | PASS | AIDao 0；映射 9/9 |
| U3-01 Windows | NOT_RUN | NOT_RUN | 无 sentinel |
| U3-02 真实夹具 | L2 | L2 | 无 sentinel |
| U3-03 DSH 宿主 | NOT_RUN | NOT_RUN | 无 sentinel |
| S5-01～04 签字 | PENDING×4 | PENDING×4 | 无 `USER-SIGNOFF.tsv` 【外部历史】 |

```text
文档记载：SUMMARY PASS=20 FAIL=2 NOT_RUN=3 L2=1 PENDING=4 INFO=1
本次复跑：SUMMARY PASS=17 FAIL=5 NOT_RUN=3 L2=1 PENDING=4 INFO=1
差异恰为 3 项环境相关：C2-04、C2-12（verify 无法编译）与 C2-07（依赖 verify 日志）
GATE_LICENSE=PASS  GATE_CI=FAIL  GATE_DOCS=FAIL  GATE_USER=FAIL  GATE_SIGNOFF=FAIL  RELEASE_GATE=FAIL（exit=1）
```

- `results.tsv` 与文档记录逐行 diff：仅上述 3 行不同，其余 29 项状态与详情一致。
- 基线校验 `BASELINE_SHA_EXIT=0`；所有补丁 expected/actual 一致，无旧哈希，无 `T-L03/T-L01` 冲突。
- 计数复核：
  - **SPDX 69/95**：独立确认（不含 T-I14 69/69，含 T-I14 95/95）。
  - **37/36 包**：独立确认（含 T-I14 workspace 6 + external 31 = 37；不含 5 + 31 = 36）。
  - **成员 6/5**：`cargo metadata --no-deps` 独立确认。
  - **167/215 passed**：**未独立复跑 cargo test**（无 gcc）；仅静态统计 `#[test]` 属性为 216（含 1 个 ignored，对应 215 passed）与 168（含 1 ignored，对应 167 passed），与文档数字结构一致，但本报告不把实现者日志当作独立实测证据。
- 证据：`05a-check-doc-consistency.log/.exit`、`05b-release-check-rerun.log/.exit`、`release-check-rerun/`、`05c-independent-gates.log`、`05d-doc-count-attribution.log`。

---

## 6. 两部分判定汇总

| 判定对象 | 结论 | 依据 |
|---|---|---|
| 许可事实与发布链工件本身（冻结快照） | **PASS**（含 Low 文档瑕疵 F-01～F-03；无 High/Medium 阻断） | 哈希/清单一致；链正逆全 0；上游文本逐字节一致；NOTICE/派生头/SPDX/registry/负向正对照全通过；§15 事实 26/26；T-L04 文档计数与哈希在当前冻结件可复现 |
| 发布门（T-L04 `RELEASE_GATE`） | **FAIL（历史发布门判定；2026-12-20 裁定后：公开时点待定，本轮不判定发布）** | 用户侧：C2-09 NOT_RUN、U3-01 NOT_RUN、U3-02 L2、U3-03 NOT_RUN、S5-01～04 PENDING；同时 T-L04 文档一致性门 D4-01/D4-02 仍 FAIL（258/101）；本机另因无 gcc 无法复跑 C2-04/C2-12/C2-07 |

---

## 7. 发现分级、未覆盖项与环境限制

### 7.1 发现清单

| ID | 级别 | 归属 | 发现 | 证据 | 处置建议 |
|---|---|---|---|---|---|
| F-01 | **Low** | T-L02 | `SECURITY.md` 第 67、191 行引用 `crates/core/dao-core/Cargo.toml:10-13`；T-L01 manifest 为 6 个 manifest 各加 2 行头后，依赖块实际在 **12–15 行**（10–13 仅 `publish=false`/空行/`[dependencies]`/`rusqlite`，截断 `serde_json`、`unicode-normalization`）。T-L02 自身 `line-ref-audit` 的 `Cargo.toml:10-13 exact=True` 在最终链已不成立；T-L02 报告 §5 曾预警叠放 T-L01 可能漂移。事实陈述本身仍真 | `04c-ref-content-audit.log` | T-L02 所有者将两处改为 12–15（或去掉行范围），或在最终链上重跑引用校验；不阻断许可/链判定 |
| F-02 | **Low** | T-L01 | `NOTICE` 无字面“派生/derived”，以“独立 Rust 重写 + 来源仓库 + 两时点”表述；`license-provenance.md` 与 23 个文件头有显式 `DSH-derived`；L1-05 门禁据台账通过（与 T-VL01 F-07 同项，未变） | `03c-license-upstream-notice-headers.log` | 可选在 NOTICE 第 2 节补一处“派生/derived from”明确措辞 |
| F-03 | **Low/历史** | T-L03 | `T-L03/report.md` 第 10/78/142/241/260/261 行仍写旧 T-I14（480406B/`85833e00…`，`README.md:1` 冲突）及旧 T-L01（46 源文件补头冲突）；当前链 T-I14 `650d533f…` 在 T-L03 后可应用、T-L01 主补丁仅 5 新文件。T-L04 检查单 §1.2 已加注澄清，不影响当前哈希与链 | `01-manifests-frozen.log`、`02-chain-apply.log` | 标注“历史记录/已由当前件解决”或后续清理报告正文 |
| F-04 | **Info/流程** | 共享盘 | 取件后共享盘新增非冻结 `T-I15`、`T-I23`，并更新 `T-V13` 文档/证据；10 个冻结件不变；live 文档计数由冻结快照 258/101 变为 264/108（T-I15 +2/+3，T-I23 +4/+4；T-V13 +0） | `00-frozen-integrity.log`、`06a`/`06b`/`06c` | 若发布范围包含这些新交付，manager 需重新冻结/更新 T-L04 计数并重跑；不得将本报告结论外推到新交付 |
| F-05 | **Info** | T-L05 | `T-L05/naming-consistency-report.md` 仍引用旧 T-L04/T-L01/T-L02 哈希与 256/97 旧计数（历史报告，被文档门排除，非活动门禁引用） | `01-manifests-frozen.log` | 作为历史报告加注或刷新；不影响冻结发布链 |

### 7.2 未覆盖项与环境限制（如实）

- **无 `gcc`/`make`**：沙箱无系统 C 编译器/链接器；`apt-get` 源网络不可达无法安装；尝试 `zig cc` 0.16 因 `-march=x86-64` 不被其识别失败。因此**未独立重跑 `cargo check` / `cargo test` / `scripts/verify.sh`**；167/215 通过数仅来自 T-L04 交付日志，本报告**不采信为实现者日志证据**，只作结构对照。
- **C2-04 / C2-12 / C2-07**：在 `release-check.sh` 原样复跑中因上述环境 FAIL；不视为工件缺陷。已独立执行不依赖编译的门禁：`check-deps.py` exit 0、`check-unsafe.sh` exit 0、`cargo deny --offline check advisories bans licenses sources` exit 0（两树）、`cargo audit` exit 0（扫描 37/36 deps）。
- **C2-09 托管 CI**：NOT_RUN（无 push/PR、无 run URL）。
- **U3-01 Windows**：NOT_RUN；**U3-02 真实夹具**：L2；**U3-03 DSH 宿主**：NOT_RUN。
- **S5-01～04**：全部 PENDING，无 `USER-SIGNOFF.tsv`。 【外部历史】
- **非冻结交付**：T-I13/T-V13/T-I15/T-I23 等不在冻结哈希清单；其更新/新增未纳入本判定（F-04）。
- **T-L04 `release-checklist`/`release-check.sh` 自身签名/日期**：仅校验内容与哈希、复跑行为；未做法律意见或独立第三方安全审计。
- **T-L03/T-L01 运行态**：未在 Windows/托管 runner 实测；Linux 本地环境限制同上。

---

## 8. 证据索引（`verification/T-VL01R-evidence/`） 【外部历史】

| 文件 | 内容 |
|---|---|
| `00-frozen-integrity.log` | 冻结件取件/结束哈希、本地快照完整性、live 对比、非冻结 delta |
| `01-manifests-frozen.log` | 冻结件哈希/字节、各交付 `SHA256SUMS`/`FILES.tsv` 复算、T-L01 5 文件、旧/当前哈希 grep |
| `02-chain-apply.log` | 全新仓库 10 步正向 check/apply 与逆序 `-R`、剩余 0 |
| `03a-license-gates.log` | SPDX 95/95 与 69/69、registry、policy 37/36 包原始输出与退出码 |
| `03b-temp-crate-gates.log` | 独立临时 crate MIT/GPL/AGPL/LGPL/SSPL/无 license 的 cargo deny 与 policy 扫描退出码 |
| `03c-license-upstream-notice-headers.log` | 官方 LICENSE 历史/blob 哈希/cmp、NOTICE 断言、23 派生头、SPDX 负向 |
| `04a-security-refs.log` | 142 处引用的全量存在/范围/端点校验明细（bad=0） |
| `04b-security-facts.log` | §15 冷索引 26 项事实检查与代码片段 |
| `04c-ref-content-audit.log` | T-L02 内容锚点 55/56、Cargo.toml 漂移根因与 142 vs 138 分解 |
| `05a-check-doc-consistency.log` / `.exit` | `check-doc-consistency.sh` 原样复跑（exit 1；258/101/86） |
| `05b-release-check-rerun.log` / `.exit` | `release-check.sh` 原样复跑（exit 1；PASS=17 FAIL=5；GATE_* / RELEASE_GATE） |
| `release-check-rerun/` | 复跑生成的 clean-apply、verify、negative-proof、policy、docs-consistency、results.tsv 等 |
| `05c-independent-gates.log` + `cargo-deny-*.log` / `cargo-audit-*.log` | 独立 cargo metadata/deps/unsafe/deny/audit 证据 |
| `05d-doc-count-attribution.log` | 258/101 逐文件归属与 256/97 差异来源 |
| `06a-shared-post-pickup-delta.log` | 取件后共享盘非冻结新增/变更与冻结件不变证据 |
| `06b-live-doc-consistency.log` / `06c-live-doc-delta.log` | live 当前文档计数 264/108 及 T-I15/T-I23 差异来源 |
| `validate_security_refs.py` | 独立引用复算脚本（可重现 142/142） |
| `test-license-policy.log`、`license-policy-*.log`、`registry-*.log`、`registry-with-tsv.log` | 补充原始日志 |

---

[Context: 使用率约 78%；状态摘要：T-VL01R 复验完成；冻结件哈希全部匹配无漂移（非冻结 T-I15/T-I23/T-V13 取件后变更已记 F-04）；链正逆全 0；许可事实/门禁/§15 事实全通过；T-L04 文档计数 258/101 与快照一致（live 264/108）；发现 Low：SECURITY.md Cargo.toml 行范围漂移 10-13→12-15（F-01）、NOTICE 无字面 derived（F-02）、T-L03 报告旧冲突注记（F-03）；本机无 gcc 未独立跑 cargo test（C2-04/C2-12/C2-07 环境性 FAIL，167/215 未独立复现）；许可与发布工件本身 PASS，发布门仍 FAIL（用户侧 C2-09/Windows/宿主/真实夹具/签字 + Gate D 258/101）。压缩建议：保留 00/02/03c/04a/04b/04c/05b/results.tsv 与报告即可。]
