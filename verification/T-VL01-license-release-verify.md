# T-VL01：来源/许可与发布链独立验证报告

> 更正注记（2026-12-20）：主仓库标识由错误标识更正为 `tansuo12/DSH-aixue-memory`；仅标识变更，不涉及任何结论、哈希、退出码或证据。

> 历史验证结论说明（2026-12-20 T-G18R）：本报告为历史独立验证快照，其判定、哈希与证据记录按当时快照保留；按 2026-12-20 用户裁定，当前仓库为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。

| 项 | 值 |
|---|---|
| 任务 | T-VL01 来源/许可与发布链的独立验证（责任角色：测试，独立于所有实现者与治理方） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `deliveries/T-L01/`、`docs/deliveries/T-L02/`、`docs/deliveries/T-L03/`、`docs/deliveries/T-L04/`、`docs/deliveries/T-C01/contract-baseline.md`、`docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` 【外部历史】 |
| 证据目录 | `verification/T-VL01-evidence/`（所有日志为本任务独立执行输出） 【外部历史】 |
| 约束遵守 | 只读审查交付物；未修改任何交付物；未读取/克隆目标仓库 `tansuo12/DSH-aixue-memory`、未建分支/PR；仅只读访问共享盘副本与公开上游 `deepseek-ai/deepseek-harness` 的 LICENSE 历史 |
| 环境说明 | 本任务沙箱 `<历史工作区>` 初始为空；按派单说明于 09:41 从共享盘 `rust-rewrite/` 复制到 `<历史工作区>/` 作为只读验证副本（440 文件；09:46:47 逐文件 `cmp` 一致，`cmp_fail=0`）。本沙箱不存在独立于共享盘的“预置工作区副本”。 |
| 并发快照说明 | 验证期间共享盘发生并发更新：T-I14 目录出现于 09:44:59、T-I13 出现于 09:46:59、T-C01 `contract-baseline.md` 被更新（`a95e17e2…` → `f56d2718…`）、**T-L01 于 09:48:37–52 被替换为 `3808da26…`/43827B、provenance `c5e73ea6…`、31 文件/152785B**。本报告验证对象严格为派单指定的 T-L01 快照（`eb5e76cc…`/44511B、33 文件/155391B、provenance `3d7bf4dd…`、T-L03 `019cea4b…`/110932B、T-L02 `e33e5387…`）；新 T-L01 未纳入本次判定，须确认最终快照后重跑。证据见 `verification/T-VL01-evidence/snapshot-drift.log`。 【外部历史】 |

## 0. 结论

**T-VL01 总体判定：FAIL（存在阻断项；不得进入 T-G30 放行）。**

> **快照范围声明**：以下判定针对派单给定的 T-VL01 快照（T-L01 `eb5e76cc…`/44511B/33 文件/155391B、T-L02 `e33e5387…`、T-L03 v3 `019cea4b…`/110932B、T-L04 当前件）。验证期间共享盘在 09:44–09:48 发生并发更新（新增 T-I14/T-I13、更新 T-C01、T-L01 替换为 `3808da26…`/43827B）；新 T-L01 及其他并发变更不在本次已验证范围内，须由 manager 确认最终验证快照后重跑 T-VL01（见 F-11）。

核心许可事实、门禁有效性、权威链可应用性均通过独立复核；但发布链交付物存在可复现的阻断性陈旧与文档漂移：

1. **阻断（High）**：`T-L04` 的检查单与 `release-check.sh` 仍把已作废的 T-L03 v2 哈希 `b98470f1…`（80977B）和旧 T-L01 主补丁 `43d98031…`（68502B）当作当前权威件；在当前共享件上复跑 `release-check.sh` 必在 T-L03 步因哈希不符硬失败，门①从文档记载的 PASS 变为 FAIL，汇总从 `PASS=18 FAIL=3` 变为 `PASS=8 FAIL=13`，不能复现其自身结论。
2. **阻断（Medium/High）**：`T-L02 SECURITY.md` 的源码行号引用已因链中合并（尤其 T-L03 v3 为 44 个源文件补头）而漂移；抽查 5+ 条存在 2–4 行偏移或范围截断。
3. **阻断（Medium）**：`T-L02 SECURITY.md` 仍称冷索引为“外部索引/属上层/未实现范围”，但当前链已合入 T-I12 `ColdSqliteStore`（独立 SQLite、明文、WAL、3 张表、无目录写者锁），安全披露不完整/过期。
4. **文档缺陷（Medium/Low）**：`T-L01 license-provenance.md` §3.2 仍称主补丁修改 46 个源文件与 3 个脚本，与实际主补丁只新增 5 个文件相矛盾（台账内部自相矛盾）。
5. **文档缺陷（Low）**：`T-L04` 的源文件计数（70/47/23）、文档漂移计数（257/96）与当前链输出（69/46/23、256/97）不一致；C2-08 必查清单未包含 T-L03 v3 已接入 CI 的 `check-spdx-headers.py`；C2-11 描述部分过期（SPDX 头门禁已接入 CI，`check-license-registry.py` 仍未接入）。

**逐项判定：**

| # | 校验项 | 判定 | 说明 |
|---:|---|---|---|
| 1 | 取件/哈希/共享盘 cmp/旧哈希 grep | **FAIL** | 清单与副本全 OK；但 `b98470f1…` 仍作为活动引用出现在 T-L04 检查单与脚本；旧 L01 哈希 `43d98031…` 亦仍在 T-L04 活动引用中 |
| 2 | 权威发布链正向/逆向应用 | **PASS** | 9 个当前补丁全部 `--check`/apply=0；逆序 `-R` 全部 0；剩余文件 0；T-I14 槽位按派单跳过 |
| 3 | 许可事实（NOTICE/BSD-3/MIT/SPDX/派生头） | **PASS（含 Low 文档漂移）** | BSD-3/MIT 与 DSH 官方原文逐字一致；两时点、无背书、SPDX MIT、23 个派生头均核对通过；T-L01 台账 §3.2 陈旧 |
| 4 | 门禁有效性（copyleft/MIT/SPDX 头负向） | **PASS** | 临时 crate GPL/AGPL/LGPL/SSPL 均被拒；MIT 正对照通过；SPDX 头删除两行后门禁 exit 1 |
| 5 | `SECURITY.md` 事实与行号 | **FAIL** | T-I11/T-I22 行为事实一致；行号抽查漂移；T-I12 冷索引披露缺失/过期 |
| 6 | T-L04 检查单与复跑 | **FAIL** | `RELEASE_GATE=FAIL` 的大方向成立，但门①证据在脚本上不能复现；计数与哈希陈旧 |
| 7 | 边界（泄露/无 copyleft/依赖/unsafe） | **PASS（含 Info 备注）** | 无禁止文件/目录/真实密钥；36 包无 copyleft；历史非官方 TS 包快照 9/9 MIT；lock 未变；deps/unsafe PASS |
| 附 | 快照一致性（验证期间共享盘并发变更） | **FAIL（流程）** | 共享盘 T-L01 在 09:48:37–52 被替换为 `3808da26…`/43827B；T-I13/T-I14 出现、T-C01 更新；新快照未复验，需确认最终快照后重跑 |

---

## 1. 取件：清单、哈希、共享盘副本、旧哈希

### 1.1 复算结果（命令与退出码）

- `sha256sum -c SHA256SUMS.txt`：T-L01=0、T-L02=0、T-L03=0、T-L04=0，全部行 `OK`。
- `FILES.tsv` 逐行复算（字节数 + sha256）：

| 交付 | FILES.tsv 校验文件数 | 校验字节 | 坏行 | 目录全部文件数（含 FILES.tsv/SHA256SUMS.txt） | 总字节 |
|---|---:|---:|---:|---:|---:|
| T-L01 | 31 | 149264 | 0 | 33 | 155391 |
| T-L02 | 10 | 92747 | 0 | 12 | 94615 |
| T-L03 | 48 | 274187 | 0 | 50 | 283258 |
| T-L04 | 24 | 335946 | 0 | 26 | 340536 |

与派单给出的 T-L01「33 文件 / 155391B」完全一致；T-L01 主补丁 `eb5e76cc…`/44511B、补充 `f26f743b…`/1998B、provenance `3d7bf4dd…`、T-L02 `SECURITY.md` `e33e5387…`、T-L03 v3 `019cea4b…`/110932B 均与实算一致。

- 工作区 vs 共享盘：`cmp` 扫描 T-L01～T-L04 全部文件及 `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md`，在 09:46:47 时 `cmp_fail=0`（见环境说明）。**09:48:37–52 共享盘 T-L01 被并发替换**：现共享盘 T-L01 主补丁 `3808da26…`/43827B（31 文件/152785B）、provenance `c5e73ea6…`、SHA256SUMS `d83c664d…`，已不再与本报告验证快照逐字节一致（`snapshot-drift.log`）。 【外部历史】
- 证据：`verification/T-VL01-evidence/delivery-manifest-checks.log`、`snapshot-drift.log`。 【外部历史】

### 1.2 旧哈希 grep（关键发现）

```text
grep -RIn -F b98470f1 deliveries docs governance
```

- **活动引用（FAIL）**：
  - `docs/deliveries/T-L04/release-checklist.md:95`：第 7 步链表把 `T-L03-ci-gate.patch` 的当前哈希写成 `b98470f1…`（80977B），并称“当前件”。
  - `deliveries/T-L04/scripts/release-check.sh:194`：硬编码期望哈希 `b98470f1…`，导致脚本在当前件上必然在 T-L03 步失败。 【外部历史】
  - T-L04 的 `evidence/clean-apply.log`、`evidence/baseline-sha256.log` 记录了旧哈希的实际运行结果（历史证据，不是当前件）。 【外部历史】
- **历史/失效说明引用（不视为活动引用）**：
  - `docs/deliveries/T-L03/report.md:7` 明确标注 `b98470f1…`/`35104ba8…` 为“旧版本（均已失效，不得引用）”；`:262` 要求 T-L04 引用新哈希 `019cea4b…`。
  - `35104ba8…` 仅出现在 T-L03 report（失效标注）、T-L05 命名报告、T-V16R 复核报告等历史文档中。
- **附加旧引用（派单未列，但同样陈旧）**：`43d98031…` / `68502B`（旧 T-L01 主补丁）仍作为活动引用出现在 `T-L04/release-checklist.md:97,165` 与 `release-check.sh:181,239,242,537`；当前为 `eb5e76cc…` / 44511B。

**判定：第 1 项 FAIL**（取件本身通过；旧哈希“不在任何当前引用里”不成立，根因在 T-L04 未随 T-L03 v3 / T-L01 当前件更新）。

---

## 2. 发布链：全新仓库正向/逆向

在全新 `mktemp -d` + `git init -q` 空仓库中，逐补丁校验 SHA-256 后执行 `git apply --check` → `git apply`；T-I14 为待交付槽位，按派单跳过并注明（当前 `deliveries/` 无 T-I14）。 【外部历史】

| 步 | 补丁 | 实算 SHA-256（前缀） | 字节 | check | apply |
|---:|---|---|---:|---:|---:|
| 1 | T-I10/T-I10-workspace-skeleton.patch | `09e56adf…` | 57513 | 0 | 0 |
| 2 | T-I11/T-I11-sqlite-ledger.patch | `0e2e6784…` | 358251 | 0 | 0 |
| 3 | T-I22/T-I22-ledger-lifecycle.patch | `9cc57cd5…` | 200960 | 0 | 0 |
| 4 | T-I12/T-I12-cold-index.patch | `f67907e8…` | 319947 | 0 | 0 |
| — | **T-I14（待交付槽位，跳过）** | — | — | — | — |
| 5 | T-I16/T-I16-config-extensions.patch | `e03ba31f…` | 345425 | 0 | 0 |
| 6 | T-L03/T-L03-ci-gate.patch（v3） | `019cea4b…` | 110932 | 0 | 0 |
| 7 | T-L02/T-L02-security-md.patch | `1c6ddf61…` | 32710 | 0 | 0 |
| 8 | T-L01/T-L01-source-license-registry.patch | `eb5e76cc…` | 44511 | 0 | 0 |
| 9 | T-L01/T-L01-manifest-headers.patch | `f26f743b…` | 1998 | 0 | 0 |

- 正向结果：`STRICT_CHAIN_EXIT=0`，应用后 102 文件。
- 逆序 `git apply --check -R` / `git apply -R`（9→1）：全部 check=0、apply=0；`REVERSE_CHAIN_EXIT=0`，剩余普通文件 0，仅空工作目录。
- 证据：`verification/T-VL01-evidence/chain-apply.log`。 【外部历史】

**判定：第 2 项 PASS（针对快照：T-L03 v3 + T-L01 `eb5e76cc…`）。**（注意：T-L04 的 `release-check.sh` 自身因硬编码旧哈希并不能跑通此链，见第 6 项。另：验证期间共享盘 09:44 出现 T-I14 目录、09:46 出现 T-I13 目录；本链按派单要求跳过 T-I14 槽位，新出现的 T-I13/T-I14 未纳入本报告，需在最终快照上重跑全链。）

---

## 3. 许可事实

### 3.1 上游原文核对（来源与命令）

本机无预置 DSH clone；使用公开上游只读拉取（未接触目标仓库）：

```bash
git clone --filter=blob:none --no-checkout --quiet \
  https://github.com/deepseek-ai/deepseek-harness.git /tmp/dsh-clone
cd /tmp/dsh-clone
git log --follow --format='%H %cI %aI %s' --date=iso -- LICENSE
git show b67e81ac97647270b3002d78532baf3a5b68cbc3:LICENSE | sha256sum
git show c905c4694e317eff1f529f0fed047c2ce202d11a:LICENSE | sha256sum
```

结果（见 `license-official-verification.log`）：

- LICENSE 历史仅两个提交：
  - `c905c4694e317eff1f529f0fed047c2ce202d11a`，committer `2026-08-13T13:07:24+08:00`（author `01:46:57`），`Adopt MIT for DSH packages`
  - `b67e81ac97647270b3002d78532baf3a5b68cbc3`，committer `2026-06-10T22:58:56+08:00`（author `22:57:44`），`Initialize repo with README, AGENTS.md, and CLAUDE.md symlink`
- 官方原文 SHA-256：
  - `b67e81ac…:LICENSE` = `016b90d00affcf71474b7b279100cdee80564014f57482f56d55ca0608219c99`
  - `c905c469…:LICENSE` = `ebb4f09972aee8608be255debaf78451a68e95c290f55c240dec2ecfa16ea6be`
- 交付文件 SHA-256 与逐字比对：
  - `licenses/DSH-BSD-3-Clause.txt` = `016b90d0…`，`cmp` 官方 `b67e81ac…:LICENSE` → exit **0（逐字一致）**
  - `licenses/DSH-MIT.txt` = `ebb4f099…`，`cmp` 官方 `c905c469…:LICENSE` → exit **0（逐字一致）**
  - 另以 raw.githubusercontent 拉取 `9e7a095…` 与 `c905c469…` 的 LICENSE，SHA-256 均为 `ebb4f099…`；`HEAD` = `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`，tag `dsh-v0.3.0-rc.4` = `22a53e17f6b4c38096bfa655da76c46f2f9887b3`，与台账一致。
- 交付 `LICENSE`：标准 MIT 正文，含 `Copyright (c) 2026 DSH-DAO` 与 `Contact: aixue.me/583208922@qq.com`。

### 3.2 NOTICE / MIT / BSD-3 两时点 / 不主张背书

- `NOTICE` 核对：
  - MIT 时点：官方基线 `9e7a095…`、tag `22a53e17…`、历史非官方 TS 包快照均 MIT、自有代码 MIT；`licenses/DSH-MIT.txt` 指向明确 — **通过**
  - BSD-3 时点：`b67e81ac…`、`2026-06-10`、`Copyright (c) 2026, DeepSeek`；MIT 切换 `c905c469…`、`2026-08-13`；`licenses/DSH-BSD-3-Clause.txt` 指向明确 — **通过**
  - 非官方背书：明确写有“不隶属”“不主张任何官方认可或官方背书”，并附英文 `not affiliated with, endorsed by, or sponsored by` — **通过**
  - 派生关系：NOTICE 写明“是 DeepSeek Harness（DSH）DAO 记忆插件与相关包的独立 Rust 重写，来源仓库为 …”，并保留上游来源与两个时点；**未出现字面“派生/derived”**。显式“DSH-derived”归属存在于 23 个派生源文件头与 `license-provenance.md`。语义上已交代来源重写关系，但若按 T-L01 任务卡“NOTICE 明确 DSH 派生代码来源”的字面口径，建议 T-L01 所有者补一处“派生/derived”措辞（Low，见 F-06）。
- 交付 `licenses/` 与官方原文逐字一致（上节 cmp=0）；版权行与三条款完整。

### 3.3 SPDX / 版权头 / 派生声明

- 应用后树中 62 个 `.rs` + 7 个脚本 = **69/69** 前 5 行含 `SPDX-License-Identifier: MIT` 与 `Copyright (c) 2026 DSH-DAO`；无非 MIT SPDX 源码（独立扫描与 `check-spdx-headers.py` exit 0 双重确认）。
- 23 个 DSH 派生/对齐源文件（`ledger/` 9 + `cold/` 14）均保留 4 行头：
  - `SPDX-License-Identifier: MIT`
  - `Copyright (c) 2026 DSH-DAO`
  - `DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.`
  - `See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.`
  - 即保留上游归属并明确指向 BSD-3 全文文件（未在文件头逐字写“BSD-3”，但链接了 `DSH-BSD-3-Clause.txt`）。
- 7/7 manifest（根 `Cargo.toml`、4 成员 `Cargo.toml`、T-I16 新增 `dao-config/Cargo.toml`、`rust-toolchain.toml`）前 5 行含 SPDX+版权头；5 个 `Cargo.toml` 均 `license = "MIT"`。
- `check-license-registry.py`：`source_files=69 own=46 dsh_derived=23`，`RESULT=PASS` exit 0。

### 3.4 台账文档漂移（Low/Medium）

`deliveries/T-L01/license-provenance.md` §3.2（第 93–98 行）仍写： 【外部历史】
- “`crates/**`、`scripts/**` 下 … 共 **46 个** 缺头既有/新增源文件 | 修改（仅首部注释）”
- “`scripts/check-license-policy.py`、`scripts/test-license-policy.sh`、`scripts/verify.sh` … 修改（仅首部注释）”

而实际 `T-L01-source-license-registry.patch` 仅 `diff --git` 5 个新增文件（`NOTICE`、`docs/rust-rewrite/license-provenance.md`、`licenses/DSH-BSD-3-Clause.txt`、`licenses/DSH-MIT.txt`、`scripts/check-license-registry.py`），不修改任何既有源文件/脚本；同文件 §1 第 6 条、§4.2、§6 及 `evidence/verification-summary.log` 也均写“只新增 5 个文件、无既有源文件头 hunk”。该表与事实及自身后文矛盾，应修正（不改变许可事实成立）。 【外部历史】

**判定：第 3 项 PASS（许可事实与文件核对全部通过；台账 §3.2 与 NOTICE 措辞为 Low/Medium 文档缺陷）。** 注：上述 §3.2 结论针对验证快照 `eb5e76cc…`；共享盘于 09:48 出现的新 T-L01（`3808da26…`，未纳入本报告）中该陈旧行似已删除，但需完整复验确认。

---

## 4. 门禁有效性（独立负向与正对照）

### 4.1 临时 crate 独立测试

在 `/tmp/tvl01-gate.*` 创建独立临时 crate（`[package] license = "<expr>"`，复制当前 `deny.toml`），分别运行：
- `cargo deny --color never check licenses`
- 将临时 crate 放入最小 workspace 后运行 `python3 scripts/check-license-policy.py`

| 临时 crate 声明 | cargo deny 退出码 | 输出关键行 | check-license-policy.py 退出码 | 判定 |
|---|---:|---|---:|---|
| `MIT` | **0** | `licenses ok` | **0** | 正对照通过 |
| `GPL-3.0-only` | **4** | `rejected: license is not explicitly allowed` / `licenses FAILED` | **1** | `FAIL: workspace crate … license 'GPL-3.0-only' rejected` / `RESULT=FAIL` |
| `AGPL-3.0-only` | **4** | 同上 | **1** | `RESULT=FAIL` |
| `LGPL-3.0-only` | **4** | 同上 | **1** | `RESULT=FAIL` |
| `SSPL-1.0` | **4** | 同上 | **1** | `RESULT=FAIL` |
| 无 license 表达式 | **4** | `error[unlicensed]: … is unlicensed` | **1** | `has no license expression` / `RESULT=FAIL` |

证据：`verification/T-VL01-evidence/gate-independent-temp-crates.log`、`missing-license-temp-crate.log`。 【外部历史】

### 4.2 `test-license-policy.sh` 实跑

`bash scripts/test-license-policy.sh`（应用树）退出码 **0**，`RESULT=PASS`：
- MIT 正对照：`cargo_deny_positive_exit=0`、`check_license_policy_positive_exit=0`
- 7 个 copyleft 样例（GPL-3.0-only / LGPL-3.0-only / AGPL-3.0-only / SSPL-1.0 / EUPL-1.2 / MPL-2.0 / EPL-2.0）全部 `cargo_deny_reject_exit=4`、`RESULT=REJECT`、`check_license_policy_reject_exit=2`
- 白名单 7/7 与 OR/AND 表达式规则通过；`Unlicense` 单独被拒（exit 2）；`MIT AND GPL-3.0-only` 被拒（exit 2）。

证据：`test-license-policy.log`（exit=0）。

### 4.3 SPDX 头门禁负向

在应用树副本 `/tmp/tvl01-spdx-neg` 删除 `crates/core/dao-core/src/lib.rs` 前两行（SPDX + Copyright）后：
- `python3 scripts/check-spdx-headers.py` → `spdx_header_files=FAIL (68/69)`，列出 `FAIL: crates/core/dao-core/src/lib.rs: missing SPDX-License-Identifier:, Copyright (c) 2026 DSH-DAO`，exit **1**。
- `python3 scripts/check-license-registry.py` → `RESULT=FAIL`，报告缺少 SPDX MIT / DSH-DAO 版权头，exit **1**。
- 正对照（未删头）：`69/69`，`RESULT=PASS`，exit **0**。

证据：`spdx-header-negative.log`。

**判定：第 4 项 PASS。**

---

## 5. `SECURITY.md` 事实核对与行号抽查

### 5.1 与 T-I11/T-I22 实际行为一致性（事实核对：通过）

在应用当前全链的树上逐项核对 `SECURITY.md`：

| 安全事实 | 实际代码证据 | 一致性 |
|---|---|---|
| 本地明文 SQLite；无静态加密 | `dao-core/Cargo.toml` 仅 `rusqlite`（bundled）、`serde_json`、`unicode-normalization`；`crates/` 无 `PRAGMA key`/`sqlcipher`/加密/密钥管理代码（grep 仅命中无关 `skills.rs` 的 `tls` 子串） | 一致 |
| WAL / 同步 / 超时 / 外键 / quick_check | `store.rs:550` `PRAGMA busy_timeout=…; synchronous=NORMAL; foreign_keys=ON`；`:556` `PRAGMA journal_mode=WAL`（仅文件库）；`:561` `quick_check(1)`；`:649` 写 `user_version=1` | 一致 |
| 打开即取单写者锁（先锁后 open） | `store.rs:454` `WriterLock::acquire` → `:455` `Connection::open` | 一致 |
| 同进程/跨进程第二写者立即 `LEDGER_WRITER_LOCKED`；锁文件保留；崩溃由 OS 释放 | `lock.rs:67-119` 进程内集合检查 + `try_lock` 遇 `WouldBlock` 报 `writer_locked`；`lock.rs:122-133` Drop 仅 `unlock` 不 unlink；`lock.rs:45` `canonicalize` | 一致 |
| 内存账本不取锁、不落盘 | `store.rs:473-483` `open_in_memory_with_options` 设置 `path: None, writer_lock: None` | 一致 |
| 没有只读打开模式；不强制 chmod | `open_with_options` 始终取锁并 `configure()`；`crates/` 无 `chmod`/`set_permissions` | 一致 |
| erasure rollback 仅限 `marked`；已 purge 返回 `LEDGER_PURGE_ALREADY_COMPLETED` | `erasure.rs:248-260`（rollback 无 receipt 或状态非 `marked` → `erasure_rollback_unavailable`；`purged` → `purge_already_completed`） | 一致 |
| purge 不可逆/不可重复、写入无正文 tombstone、失败整体回滚 `MEMORY_PURGE_INCOMPLETE` | `erasure.rs:310/343`（已 purge 报错）、`:448-468`（`__ledger_purged__/`、`value.text=""`、`subjectId/facetId=erased`、`sourceRefs=[erasure:purged]`、`contentHash=sha256:purged`）、`:74` 映射 `purge_incomplete`；错误码见 `error.rs:70,73,74` | 一致 |
| `#![forbid(unsafe_code)]` 与 0 unsafe token | 5 个 crate 根均含 forbid；独立 `grep` 无 unsafe token；`check-unsafe.sh` exit 0 | 一致 |

### 5.2 行号引用抽查（失败：已漂移）

`T-L02` 报告自述行号基于 `T-I10+T-I11+T-I22` 基线（`refs_checked=37 bad=0`），并已预警合并后会漂移。当前合并 T-I12/T-I16/T-L03 v3/T-L01 后，T-L03 v3 为 44 个既有源文件前插头（派生文件 4 行、自有文件 2 行），抽查结果：

| SECURITY.md 引用位置 | 引用内容 | SECURITY 声称行 | 当前实际行 | 偏差 |
|---|---|---:|---:|---:|
| §11 第 152 行、§14 第 195 行 | `dao-core/src/lib.rs` `#![forbid(unsafe_code)]` | 6 | **10** | +4 |
| §14 第 195 行 | `dao-ipc-protocol/src/lib.rs` forbid | 5 | **7** | +2 |
| §14 第 195 行 / §1 第 18 行 | `dao-plugin-sidecar/src/main.rs` forbid | 4 | **6** | +2 |
| §14 第 195 行 / §1 第 18 行 | `dao-standalone/src/main.rs` forbid | 4 | **6** | +2 |
| §5 第 75 行 | `store.rs` 第 544–554 行“配置 WAL” | 544–554 | WAL 实际在 **556** 行（`configure()` 548–568） | 范围外 |
| §6 第 83 行 | `lock.rs` 第 118–128 行“锁释放” | 118–128 | `Drop` 实际 **122–133**（`unlock` 在 129） | 范围截断 |
| §6 第 82 行 | `lock.rs` 第 63–115 行“加锁” | 63–115 | `acquire` 实际 **67–119** | 尾部截断 |
| §8 第 108 行 | `erasure.rs` 第 444–465 行 tombstone | 444–465 | `contentHash` 实际 **468** | 范围外 |

另：`schema.rs` 引用 9–24 行仍覆盖实际常量 14–17 行；`store.rs:439-460` 仍覆盖 `create_dir_all` 451 与加锁 454，但起点已偏移 4 行。结论：**事实陈述仍准确，但源码行号引用已经因链合并失效，需 T-L02 所有者统一刷新**（`security-facts-and-citations.log`）。

### 5.3 T-I12 冷索引遗漏/过期（Medium）

当前链已合入 T-I12，`crates/core/dao-core/src/cold/sqlite_store.rs` 实现 `ColdSqliteStore`：
- 独立 SQLite 文件（`Connection::open(&self.path)`），3 张表 `documents/reviews/state`（存 JSON 文本）；
- 文件库启用 `PRAGMA journal_mode = WAL`、`synchronous = NORMAL`、`busy_timeout = 5000`；
- **无静态加密**、**无目录级写者锁**（`cold` 目录 grep 无 writer/lock）。

而 `SECURITY.md` 仍：
- §4.1 落盘表（第 42–48 行）只列账本主库/WAL/锁/内存/备份，未列冷索引 SQLite 及其 `-wal`/`-shm`；
- 第 114 行称“冷索引、别名向量索引等外部索引（当前六表账本不包含它们，需调用方/上层自行清理）”——前半句（不在六表账本内）正确，但“外部”表述已不符当前仓内实现；
- 第 150 行称“外部冷索引、向量索引与别名向量索引的清理不在本账本内（属上层/未实现范围）”——T-I12 冷索引已实现落盘，需改为“当前已实现的仓内冷索引为独立明文 SQLite，账本 purge 不清理它”。

**判定：第 5 项 FAIL**（T-I11/T-I22 事实通过；行号引用漂移 + 冷索引安全披露缺失/过期，阻断）。

---

## 6. T-L04 发布检查单自身与脚本复跑

### 6.1 文档判定与证据支撑评估

| 门/项 | T-L04 记载 | 独立核对结论 | 证据 |
|---|---|---|---|
| 门① 来源与许可 | PASS（L1-01～08） | **实质支持，但脚本不可复现**：当前链独立实跑 registry 69/46/23 PASS、SPDX 69/69 PASS、license policy 36 包 PASS、负向证明 PASS、NOTICE/BSD-3/MIT 核对通过。T-L04 记录为 70/47/23（陈旧） | `license-official-verification.log`、`positive-gates.log` |
| 门② C2-11 | FAIL：CI 未执行 `check-license-registry.py` | **支持**：当前 `.github/workflows/ci.yml` 含 `check-spdx-headers.py`（line 40），`grep check-license-registry.py` exit 1。注意：T-L03 v3 后“不能自动拦住许可头”表述已不准确（头存在性门禁已接入 CI；未接入的是登记表/归属校验） | `positive-gates.log` |
| 门② C2-09 | NOT_RUN：托管 CI 未实跑 | **支持**：无 push/PR，无 `evidence/user/hosted-ci/result.txt` | `ls evidence/user` exit 2 【外部历史】 |
| 门② C2-08 | PASS（8 个必查字符串） | 8 项均命中，但清单未要求 `check-spdx-headers.py`（当前已存在且接入 CI）；属清单覆盖陈旧 | `ci.yml` |
| 门③ 用户实测 | FAIL：Windows/宿主 NOT_RUN、真实夹具 L2 | **支持**：`deliveries/T-L04/evidence/user` 不存在（ls exit 2），无 sentinel | `positive-gates.log` 【外部历史】 |
| 文档一致性 | FAIL：术语 257 / 路径 96 / advisory 86 | **实质支持 FAIL，数字已变**：独立复跑 `check-doc-consistency.sh` exit **1**，术语 **256**（ts phrase 4 + legacy alias 252）、路径 **97**（1 处 Windows staging 例外）、advisory 86。差异来自 T-L01 provenance 与 T-L03 report v3 更新（见 diff：旧 257/96 → 新 256/97） | `check-doc-consistency.log`、`check-doc-consistency.exit` |
| 用户签字 S5-01～04 | 全部 PENDING | **支持**：`deliveries/T-L04/USER-SIGNOFF.tsv` 不存在（ls exit 2） | `positive-gates.log` 【外部历史】 |

### 6.2 `release-check.sh` 原样复跑（当前共享件）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
bash deliveries/T-L04/scripts/release-check.sh \
  --deliveries <历史工作区>/deliveries --docs <历史工作区>/docs \
  --evidence verification/T-VL01-evidence/release-check --scope release
# exit=1
```

实际输出（`release-check-rerun.log` / `release-check/results.tsv`）：

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
[C2-02] FAIL  base chain check/apply failed; see evidence/clean-apply.log
[L1-06] FAIL  ... rs_missing=39 manifest_missing=6 registry_exit=1
[L1-07] FAIL  ... policy_exit=1, negative_exit=1
[L1-08] FAIL  SECURITY.md missing or key facts incomplete
[C2-03] FAIL  T-L01 main chain --check failed (conflicts with T-L03; ...)
[C2-04..C2-08] FAIL
SUMMARY PASS=8 FAIL=13 NOT_RUN=3 L2=1 PENDING=4 INFO=1
GATE_LICENSE=FAIL
GATE_CI=FAIL
GATE_DOCS=FAIL
GATE_USER=FAIL
GATE_SIGNOFF=FAIL
RELEASE_GATE=FAIL
```

根因在 `verification/T-VL01-evidence/release-check/clean-apply.log`： 【外部历史】
- 第 6 步 T-L03：`expected_sha256=b98470f1…`，`actual_sha256=019cea4b…` → `ERROR: patch sha256 mismatch`，`BASE_CHAIN_EXIT=1`；后续 verify/负向证明/策略全部跳过，导致门①也变成 FAIL。
- T-L01 主补丁步骤：`expected_sha256_prefix=43d98031`，实际 `eb5e76cc…`，虽有 NOTE 但前缀检查只是打印，不会阻断；整体 `STRICT_CHAIN_EXIT=1`。

**判定：第 6 项 FAIL。** `RELEASE_GATE=FAIL` 的最终大方向成立，但：
- 发布检查单/脚本引用了 2 个已作废哈希（T-L03 `b98470f1…`、L01 `43d98031…`）；
- 脚本在当前件上无法复现其文档记载的 `PASS=18 FAIL=3` 与 `GATE_LICENSE=PASS`；
- 文档计数（70/47/23、257/96）已与当前链不符；
- `release-check.sh` 与 `check-doc-consistency.sh` 均退出 1（`RELEASE_GATE=FAIL`、`DOC_CONSISTENCY=FAIL`），但前者是“因陈旧哈希而在链早期崩掉”的 FAIL，不能作为当前链的有效门禁证据。

---

## 7. 边界检查

独立扫描（`boundary-leak-copyleft.log`、`positive-gates.log`）：

- **禁止文件/目录**：T-L01～T-L04、`docs/` 与应用树中未发现 `.env`/`.env.*`、`target/`、`.o/.a/.so/.dll/.dylib/.exe/.pdb/.rlib/.rmeta`（两类扫描均 0 命中）。
- **密钥/令牌模式**：扫描 T-L01～T-L04 + docs + 应用树，仅 1 处命中：`crates/core/dao-config/tests/embedding_secret.rs:282` 的 `sk-live-very-secret-value-123`，为 T-I16 测试中用于断言“内联密钥被拒绝且不回显”的**合成测试字面量**（非真实凭据，未出现在 T-L01～T-L04 交付文件中）。
- **个人数据**：`583208922@qq.com` 出现在 `LICENSE` 联系方式、`NOTICE`、`license-provenance.md`、README（T-L03 patch）与 `T-L01` 证据中，属 T-L01 要求的公开 Contact 行（非凭据）；若团队“个人数据”口径要求最小化，需用户确认是否保留。未发现手机号/身份证等其他个人数据模式。
- **内部路径**：T-L03 文档与 T-L04 证据含历史共享盘/工作区绝对路径（已占位为 `<历史工作区>/...`）、`/home/<用户>/.cargo` 等本地路径；已属文档一致性 D4-02 漂移，非密钥泄露。
- **无 copyleft**：
  - `cargo metadata --locked`：36 包，`copyleft_or_missing=0`；许可证表达式为 MIT / Apache-2.0 / BSD / Zlib / Unicode-3.0 / `Unlicense OR MIT`（按 MIT 分支通过）；
  - 历史非官方 TS 包快照压缩包 `dao-rust-handoff-2026-12-19.zip`：9 个 `package.json` 全部 `license=MIT`，0 个 copyleft/UNLICENSED；
  - `cargo deny check licenses`（应用树）exit **0**，`licenses ok`；`check-license-policy.py` exit 0。
- **依赖/unsafe 不受影响**：
  - 基线树（T-I10→T-I11→T-I22→T-I12→T-I16）与全链树 `Cargo.lock` 逐字节一致：`493eb05b4f44eec93abe470668a49552fd55331f1694c01fd377af17c0696cd8`，`cmp` exit 0；
  - T-L01 主补丁不触 `Cargo.lock`/manifest（仅新增 5 文件）；T-L01 manifest 补丁仅给 6 个 manifest 加 2 行注释头；T-L02 仅新增 `SECURITY.md`；T-L03 仅改 `deny.toml` 策略配置，不触 `Cargo.lock`/`Cargo.toml`；
  - `check-deps.py` exit 0（tier1 direct=3、external=16、forbidden deps none、`RESULT=PASS`）；
  - `check-unsafe.sh` exit 0（5/5 crate root forbid，unsafe token=0）；独立 `grep` unsafe token 0。

**判定：第 7 项 PASS**（附合成测试字面量、公开联系方式、内部路径三类 Info 备注）。

---

## 8. 发现分级汇总

| ID | 级别 | 归属 | 发现 | 证据 | 处置建议 |
|---|---|---|---|---|---|
| F-01 | **High（阻断）** | T-L04 | `release-checklist.md` 第 95/97/165 行与 `release-check.sh:194,239` 等仍以旧 T-L03 `b98470f1…`（80977B）/旧 T-L01 `43d98031…`（68502B）为权威；当前件 T-L03 `019cea4b…`/110932B、T-L01 `eb5e76cc…`/44511B。复跑脚本在 T-L03 步哈希失败，门①变 FAIL，`PASS=8 FAIL=13`，不能复现文档 `PASS=18 FAIL=3` | `delivery-manifest-checks.log`、`release-check-rerun.log`、`release-check/clean-apply.log` | T-L04 所有者更新链表/脚本期望哈希、重跑并更新 evidence；不得引用旧件 |
| F-02 | **High（阻断）** | T-L04 | 旧哈希仍作为活动引用存在（`b98470f1` 在 T-L04 检查单与脚本；`35104ba8` 仅历史失效标注文档） | 同上 | 随 F-01 一并修复 |
| F-03 | **Medium/High（阻断）** | T-L02 | `SECURITY.md` 源码行号基于旧基线已漂移（抽查 5+ 条：forbid 行 6→10 / 5→7 / 4→6；WAL 544–554→556；lock Drop 118–128→122–133；erasure contentHash 444–465→468） | `security-facts-and-citations.log` | T-L02 所有者按当前全链刷新行号并更新 `refs-validation` 证据 |
| F-04 | **Medium（阻断）** | T-L02 | T-I12 冷索引已作为仓内 `ColdSqliteStore` 实现（明文 SQLite、WAL、3 表、无目录写者锁），但 `SECURITY.md` §4.1 未列、§8 称“外部索引”、§11 称“属上层/未实现范围”，安全披露过期 | `t-l04-t-l02-doc-drift.log`、`security-facts-and-citations.log` | T-L02 所有者补充冷索引落盘/WAL/无加密/无锁/不受 ledger purge 清理等事实 |
| F-05 | **Medium/Low** | T-L01 | `license-provenance.md` §3.2 仍称主补丁修改 46 个源文件与 3 个脚本，与实际 5 个新增文件矛盾 | `t-l04-t-l02-doc-drift.log` | T-L01 所有者删除陈旧行、与 §1/§4.2/§6 对齐 |
| F-06 | **Low** | T-L04 | 计数陈旧：L1-06 写 `source_files=70 own=47 dsh_derived=23`，实际 `69/46/23`；D4-01/D4-02 写 257/96，实际 256/97（advisory 86）；C2-08 未列 `check-spdx-headers.py`；C2-11 说明未反映 SPDX 头门禁已接入 CI | `positive-gates.log`、`check-doc-consistency.log` | 更新检查单计数/措辞并重跑 |
| F-07 | **Low** | T-L01 | `NOTICE` 未出现字面“派生/derived”，以“独立 Rust 重写 + 来源仓库 + 两时点”表述；显式 `DSH-derived` 在源文件头与台账。L1-05 门禁允许仅凭台账通过 | `license-official-verification.log` | 可在 NOTICE 补“派生/derived from”明确措辞；门禁可要求 NOTICE 自身含派生声明 |
| F-08 | **Low** | T-L03 | T-L03 report 第 241/261 行仍写“T-L01 main 与 T-L03 冲突”，为 rebase 前旧说明，当前链已不冲突 | `positive-gates.log`、`chain-apply.log` | 清理历史说明或标注“已由 T-L01 当前件解决” |
| F-09 | **Info** | T-L04/T-L03 | 本地路径（`/trae/shared`、`<历史工作区>`、`/home/<用户>`）残留在文档/证据，属 D4-02 范围 | `boundary-leak-copyleft.log` | 随文档清理收敛 |
| F-10 | **Info** | T-I16/L01 | T-I16 测试含合成密钥字面量 `sk-live-very-secret-value-123`（非真实凭据）；`LICENSE`/`NOTICE` 含公开联系方式 `583208922@qq.com`（T-L01 要求项） | `boundary-leak-copyleft.log` | 无需安全处置；个人数据口径由用户确认 |
| F-11 | **High（流程/范围）** | 团队共享盘 | 验证期间共享盘并发更新：09:44:59 出现 T-I14、09:46:59 出现 T-I13、T-C01 变更（`a95e17e2…`→`f56d2718…`）、09:48:37–52 T-L01 被替换为 `3808da26…`/43827B/provenance `c5e73ea6…`/31 文件/152785B。本报告仅验证派单快照（T-L01 `eb5e76cc…`/44511B/33 文件/155391B），新快照未复验；T-L04 仍引用旧 T-L03/T-L01 哈希 | `snapshot-drift.log`、`delivery-manifest-checks.log` | manager 确认最终验证快照（是否纳入新 T-L01、T-I13、T-I14 与更新后的 T-C01），锁定后重跑 T-VL01/T-VL04 检查单 |

---

## 9. 未覆盖项与限制

- **托管 GitHub Actions 实跑（C2-09）**：NOT_RUN，无 run URL / 日志；本任务不 push/PR。
- **Windows x64 本地实测（U3-01）**：NOT_RUN，无 Windows 证据。
- **真实旧数据夹具迁移/等价复跑（U3-02）**：L2-受限，仅 T-B02 合成夹具；T-I14 槽位未交付。
- **DSH 宿主集成（U3-03）**：NOT_RUN，T-I17/I19/I20 未在当前链中。
- **用户签字 S5-01～S5-04**：全部 PENDING，`USER-SIGNOFF.tsv` 不存在。 【外部历史】
- **完整 `cargo check` / `cargo test` / `scripts/verify.sh`**：本任务沙箱无 `gcc`/`cc`/`make`，未独立重跑 `rusqlite bundled` 编译与全量测试（T-L01/T-L03/T-L04 证据自述 167 passed / 0 failed / 1 ignored，但本报告不将其当作独立实测证据）；本任务已独立执行与许可证/发布链相关的全部脚本与负向证明。
- **T-L05 命名一致性**：不在本次派单范围；仅记录其历史报告仍引用旧 T-L03 哈希，未做全量命名复核。
- **工作区初始副本**：本沙箱 `<历史工作区>` 初始为空；先复制共享盘 `rust-rewrite/` 后验证，09:46:47 前 `cmp` 与共享盘一致；此后共享盘并发更新导致 T-L01/T-C01/T-I13/T-I14 分歧（F-11），新快照未验证。
- **T-C01 §6.5/§6.6.2 码表**：本任务主要为许可/发布链验证，未对 C01 码表做语义逐条复核；且共享盘 T-C01 `contract-baseline.md` 在验证期间已从 `a95e17e2…` 变为 `f56d2718…`，最终快照需重新确认。

---

## 10. 证据索引（均为本任务独立执行输出）

| 文件 | 内容 |
|---|---|
| `verification/T-VL01-evidence/delivery-manifest-checks.log` | 清单复算、共享盘 cmp、关键哈希、旧哈希 grep 【外部历史】 |
| `verification/T-VL01-evidence/chain-apply.log` | 全新仓库 9 步正向 check/apply（含 T-I14 槽位）与 9 步逆向 `-R` 【外部历史】 |
| `verification/T-VL01-evidence/license-official-verification.log` | 官方 DSH LICENSE 历史、逐字 cmp、NOTICE/SPDX/派生头核对 【外部历史】 |
| `verification/T-VL01-evidence/positive-gates.log` | registry / SPDX / policy / deps / unsafe / cargo deny licenses / CI wiring / 用户签字缺失 【外部历史】 |
| `verification/T-VL01-evidence/gate-independent-temp-crates.log` | 临时 crate MIT/GPL/AGPL/LGPL/SSPL 双向门禁测试 【外部历史】 |
| `verification/T-VL01-evidence/missing-license-temp-crate.log` | 无 license 表达式临时 crate 负向 【外部历史】 |
| `verification/T-VL01-evidence/test-license-policy.log` / `.exit` | `test-license-policy.sh` 实跑（exit 0，7×exit4 + MIT exit0） 【外部历史】 |
| `verification/T-VL01-evidence/spdx-header-negative.log` | 删除两行头后 SPDX 门禁与 registry 均 exit 1 【外部历史】 |
| `verification/T-VL01-evidence/security-facts-and-citations.log` | SECURITY.md 事实对照与行号抽查 【外部历史】 |
| `verification/T-VL01-evidence/check-doc-consistency.log` / `.exit` | 文档一致性复跑（exit 1；256/97/86） 【外部历史】 |
| `verification/T-VL01-evidence/release-check-rerun.log` / `.exit` | `release-check.sh` 原样复跑（exit 1；PASS=8 FAIL=13；GATE_LICENSE=FAIL） 【外部历史】 |
| `verification/T-VL01-evidence/release-check/` | 复跑产生的 clean-apply / results.tsv / 各检查日志 【外部历史】 |
| `verification/T-VL01-evidence/boundary-leak-copyleft.log` | 泄露/禁止文件/个人数据/copyleft/lock/deps/unsafe 边界扫描 【外部历史】 |
| `verification/T-VL01-evidence/t-l04-t-l02-doc-drift.log` | T-L01 §3.2、T-L04 计数、SECURITY 冷索引漂移原始片段 【外部历史】 |
| `verification/T-VL01-evidence/snapshot-drift.log` | 验证期间共享盘并发更新（T-L01/T-C01/T-I13/T-I14）时间与哈希记录 【外部历史】 |

---

## 11. 下一步（建议，本任务不修改交付物）

1. **T-L04 所有者**：将 `release-checklist.md` 与 `release-check.sh` 的期望哈希/字节数更新为当前 T-L03 v3（`019cea4b…`/110932B）与 T-L01（`eb5e76cc…`/44511B）；更新计数（69/46/23、256/97/86）与 CI/C2-11 描述；在当前共享件上重跑 `release-check.sh` 并更新 `evidence/*`；确保旧哈希仅出现在明确的失效说明中。 【外部历史】
2. **T-L02 所有者**：按当前全链刷新 `SECURITY.md` 全部源码行号引用；补充 T-I12 冷索引明文 SQLite/WAL/无静态加密/无目录写者锁/不受 ledger purge 清理的安全披露；重跑 refs 校验。
3. **T-L01 所有者**：修正 `license-provenance.md` §3.2 陈旧表格；可选在 `NOTICE` 增补“派生/derived from”字面表述。
4. **Manager 先锁定最终快照**（当前共享盘已含新 T-L01 `3808da26…`、T-I13/T-I14、更新后的 T-C01），确认 T-L04 与新 T-L01 的哈希/清单一致后，再重跑全链 **T-VL01**；新 T-L01 与新合入件不得沿用本报告结论。
5. 历史验证结论（2026-12-20 裁定后补注）：在其时点，在用户完成 Windows、真实夹具、DSH 宿主实测与 S5-01～S5-04 签字前，发布门记录为 `RELEASE_GATE=FAIL`（历史快照）；按 2026-12-20 用户裁定，当前为私有仓库、公开时点待定（留白），本轮不判定发布、不要求签字。
