# T-V16R 限定复验报告 — T-I16 配置体系（T-L05 修订重发）

> 历史证据说明：本文为历史验证快照；构建机主目录路径中的账户名已脱敏为 `<用户>`，仅保留路径语义。

| 项 | 值 |
|---|---|
| 任务 | T-V16R — T-I16 按 T-L05 修订重发后的限定复验 |
| 验证角色 | dsh-test-engineer（独立执行；仅引用本人命令输出，不采信实现方自述） |
| 验证日期 | 2026-12-20（Asia/Shanghai） |
| 被验对象 | `docs/deliveries/T-I16/`（新件）：17 文件 / 433533B；补丁 `T-I16-config-extensions.patch` 345425B / `e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6`（35 文件 +8451/-6）；文档 `config-extensions.md` 46861B / `a43248c916c283629004934c4727b582b462ad58fbe8d501a2976c840d881d3f` |
| 对照文件 | `docs/deliveries/T-C01/contract-baseline.md`（138778B / `a95e17e25c82693b6c0f4b5e8171b2072a4c9d5ecd0000c69f2cf92614e66bf3`）；`deliveries/T-L03/T-L03-ci-gate.patch`（80485B / `35104ba8715dae6c008b5150cfcbc69f8270ba0daa9a7322819ed82637dfcc54`） 【外部历史】 |
| 环境 | Debian 13 x86_64；`rustc/cargo 1.100.1`、`gcc 14.2.0`、`make 4.4.1`、`python3 3.13.5`（沿用上轮按 T-B01 §8 配置的沙箱） |
| 本报告位置 | `<历史工作区>/verification/T-V16R-config-extensions-reverify.md`（上轮报告旁；另见共享盘 `docs/deliveries/T-V16R/` 副本） |

## 1. 结论

**PASS（限定复验通过；附 3 项偏差/说明，不阻塞 T-I16 新件结论）。**

新 T-I16 交付自洽、四段补丁链干净应用、测试自数 112 passed / 0 failed / 1 ignored（`dao-config` 60 passed / 0 failed / 0 ignored）、三处错误码表 24/24 与 23/23 对齐且 §6.1 的 40 个 `MEMORY_*` 未被动过、`EMBEDDING_CREDENTIAL_MISSING` 行为改判实测生效、缺失 `configVersion` 仍走 v0 迁移且未来版本拒绝、23 个新 `.rs` 与新增 `crates/core/dao-config/Cargo.toml` 的 SPDX/版权头齐全。T-L03 跨件叠加在 `docs/rust-rewrite/config-extensions.md` 一处冲突（其余 9 文件可干净检查），属 T-L03 需按新 T-I16 文档 rebase，不是 T-I16 新件缺陷。

偏差/说明：
- **D-V16R-01**：根 `Cargo.toml`（T-I10 既有文件，本卡仅新增 1 行 workspace 成员）无 SPDX/版权头；T-I16 新增的 23 个 `.rs` 与 `crates/core/dao-config/Cargo.toml` 均齐全（24/25 变更目标合规）。
- **U-V16R-02**：本沙箱无「工作区 `docs/deliveries/T-I16/`」第二份副本可逐文件比对；仅共享盘交付自洽，另以「全新链应用后仓库内 `docs/rust-rewrite/config-extensions.md` 哈希 = 交付副本哈希」交叉确认补丁与文档一致。
- **C-V16R-03**：`git apply --check deliveries/T-L03/T-L03-ci-gate.patch` 在新 T-I16 之上 exit 1，冲突文件仅 `docs/rust-rewrite/config-extensions.md`（hunk `@@ -403,7 +403,7 @@`）。 【外部历史】

---

## 2. 逐项复验（命令、退出码、原始输出摘要）

### 2.1 取件自洽（共享盘）— 通过；工作区副本比对不可用（U-V16R-02）

```bash
$ cd docs/deliveries/T-I16
$ find . -type f | wc -l
17
$ find . -type f -printf '%s\n' | awk '{s+=$1} END {print s}'
433533
$ sha256sum -c SHA256SUMS.txt
（15 行 OK；EXIT=0）
$ sha256sum T-I16-config-extensions.patch config-extensions.md FILES.tsv SHA256SUMS.txt
e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6  T-I16-config-extensions.patch
a43248c916c283629004934c4727b582b462ad58fbe8d501a2976c840d881d3f  config-extensions.md
c6fc79eff291b7270791b5c68061e04ab7e3d8eb2ca500ff09aedd379c108c50  FILES.tsv
1b384a67fe2b2a9b50d3addc580434e38deedb8a7ff42fdbb61e655bf86e0ee7  SHA256SUMS.txt
$ git apply --stat T-I16-config-extensions.patch | tail -1
 35 files changed, 8451 insertions(+), 6 deletions(-)
```

`FILES.tsv` 逐行复算：

```text
rows=15 files_in_dir=17 total_bytes=433533
declared=15 extra=['FILES.tsv', 'SHA256SUMS.txt'] missing=[]
bad=0
```

工作区比对：`find <历史工作区> -maxdepth 3 -type d -name deliveries` 命中 0；`<历史工作区>` 与 `/home/<用户>` 下仅存在上轮旧件（36143B）及本轮应用仓库，未找到新件工作区副本。交叉核对：全新链应用（见 2.2）后仓库内 `docs/rust-rewrite/config-extensions.md` 的 sha256 同为 `a43248c9…`，与共享盘交付副本逐字节一致。

### 2.2 干净应用 — 通过

全新空仓库 `<历史工作区>/verify/repo-v16r` 顺序执行：

```text
T-I10/T-I10-workspace-skeleton.patch    check_exit=0  apply_exit=0  files=20
T-I11/T-I11-sqlite-ledger.patch         check_exit=0  apply_exit=0  files=30
T-I22/T-I22-ledger-lifecycle.patch      check_exit=0  apply_exit=0  files=38
T-I16/T-I16-config-extensions.patch     check_exit=0  apply_exit=0  files=70
T-I16 reverse: git apply -R --check     reverse_check_exit=0
```

无冲突。

### 2.3 测试真实计数 — 通过

```bash
$ cd <历史工作区>/verify/repo-v16r
$ cargo test --workspace --locked
WS_EXIT=0
（本人用正则汇总日志中所有 `test result:` 行）
workspace passed=112 failed=0 ignored=1

$ cargo test -p dao-config --locked
DAO_EXIT=0
dao-config passed=60 failed=0 ignored=0
```

唯一 ignored 仍为基线账本子进程 helper（日志：`test crash_child_helper ... ignored ...`），T-I16 未新增 ignored；`dao-config` 60 项 = 10+10+12+2+7+3+10+6（含新增 `tests/error_codes.rs` 2 项）。

### 2.4 码表三处一致与 `MEMORY_*` — 通过

独立脚本提取并求集合：

```text
source_count (error.rs as_str)       = 24 unique=24
doc4_count (§4 完整表)               = 24 unique=24
doc41_count (§4.1 待登记表)          = 23 unique=23
contract662_count (§6.6.2 表)        = 23 unique=23
source == doc4                       = True（双向差集均为空）
doc4 - {EMBEDDING_CONFIG_INVALID} == doc41 = True
doc41 == contract662                 = True（双向差集均为空）
EMBEDDING_CONFIG_INVALID in doc41?   = False
EMBEDDING_CONFIG_INVALID in contract662 rows? = False
EMBEDDING_CREDENTIAL_MISSING in source/doc4/doc41/contract662 = True/True/True/True
duplicates doc4 / contract662        = 无 / 无
```

- 23 个新码集合（`doc §4.1` 与 `T-C01 §6.6.2`）逐项一致，含 `EMBEDDING_CREDENTIAL_MISSING`；`EMBEDDING_CONFIG_INVALID` 仅在 24 码完整表，未在 23 码待登记表/§6.6.2 数据行重复登记（§6.6.2 仅在口径说明中提及其不重复登记）。
- `§6.1 MEMORY_*`：数据行 `40` 行、唯一 `40`；T-I16 补丁文件清单不含 `contract-baseline.md`；T-I16 新增行中出现的 `MEMORY_*` token 仅 `MEMORY_FIELDS`/`MEMORY_OVERRIDE_PRESERVE_KEYS` 等常量/字段名，与 §6.1 的 40 个码交集为 `[]`（未动旧码）。
- 文档 §4 完整表 24 行含完整字符串；§4.1 23 行待登记表行数实测 23。

### 2.5 行为改判与上轮 D-01 裁定条件 — 通过

独立探针 `<历史工作区>/verify/probe-r`（path 依赖新 `repo-v16r/crates/core/dao-config`）：

```bash
$ cd <历史工作区>/verify/probe-r && cargo run --offline
PROBE_R_EXIT=0
[PROBE PASS] credential_branch: openai=EMBEDDING_CREDENTIAL_MISSING@plugins.dao-memory.embedding.apiKey; cohere=EMBEDDING_CREDENTIAL_MISSING@plugins.dao-memory.embedding.apiKey; azure-openai=EMBEDDING_CREDENTIAL_MISSING@plugins.dao-memory.embedding.apiKey; ollama_ok=true; qwen_dimensions_invalid=EMBEDDING_CONFIG_INVALID@plugins.dao-memory.embedding.dimensions; azure_missing_deployment=EMBEDDING_CONFIG_INVALID@plugins.dao-memory.embedding.azureDeployment
[PROBE PASS] config_version: missing_wrapper=Ok(migrated 0->1); missing_flat=Ok(migrated 0->1, topK=3); future_v2=CONFIG_VERSION_UNSUPPORTED@configVersion; invalid_string=CONFIG_VERSION_INVALID@configVersion; idempotent=true
PROBE_SUMMARY total=2 failed=0
```

- 「enabled=true、provider 非 ollama、无 `apiKey` 引用也无 `apiKeyEnv`」经 `load_config_value` → `document.resolved_embedding(...)` 实测错误码为 `EMBEDDING_CREDENTIAL_MISSING`，路径 `plugins.dao-memory.embedding.apiKey`（openai / cohere / azure-openai 均覆盖；azure 需先提供 provider 必填的 model/baseUrl，缺失时仍按配置错误优先拒绝，属正常校验顺序）。
- ollama 仍无需凭据；其余 embedding 语义错误仍报 `EMBEDDING_CONFIG_INVALID`（实测 Qwen 离散维度、Azure 缺 deployment 路径）。
- 缺失 `configVersion` 仍按 v0 兼容迁移（包装/扁平均 `migrated 0->1`），未来版本 `2` 仍拒绝 `CONFIG_VERSION_UNSUPPORTED@configVersion`，非法字符串版本拒绝 `CONFIG_VERSION_INVALID@configVersion`，迁移幂等。

### 2.6 SPDX / 版权头与 lic-registry 替代结论 — 新件通过，根 `Cargo.toml` 偏差（D-V16R-01）

逐文件扫描 T-I16 补丁 35 文件中的 `.rs` 与 `Cargo.toml`（25 个目标）：

```text
patch_files=35  rs_count=23  cargo_toml_count=2  targets=25
23/23 .rs 首两行均为：
  // SPDX-License-Identifier: MIT
  // Copyright (c) 2026 DSH-DAO
crates/core/dao-config/Cargo.toml 首两行：
  # SPDX-License-Identifier: MIT
  # Copyright (c) 2026 DSH-DAO
Cargo.toml（根，T-I10 既有文件）首行：
  # 工具链约束：所有成员 crate 的 Cargo.toml 均显式声明 edition = "2024" 与 rust-version = "1.100.1"。
  （无 SPDX/版权头；本卡仅新增 workspace 成员行）
```

- 23 个新 `.rs` = 15 `src/*.rs` + 8 `tests/*.rs`，逐一通过；新增 `crates/core/dao-config/Cargo.toml` 通过。
- `scripts/check-license-registry.py` 因 T-L01 未入链，在本链仓库中不存在（`find`/`grep` 无该脚本，`scripts/` 仅含 `check-deps.py`、`check-unsafe.sh`、`verify.sh`）；等价替代结论：以独立头部扫描确认 T-I16 **新增文件**许可头 24/24 合规（23 `.rs` + 新 crate `Cargo.toml`），但无法执行 T-L01 的登记表级校验；根 `Cargo.toml` 无头见 D-V16R-01。

### 2.7 T-L03 跨件机械应用检查 — 冲突（仅文档一处）

```bash
$ cd <历史工作区>/verify/repo-v16r
$ git apply --check /.../deliveries/T-L03/T-L03-ci-gate.patch
TL03_CHECK_EXIT=1
error: patch failed: docs/rust-rewrite/config-extensions.md:403
error: docs/rust-rewrite/config-extensions.md: patch does not apply

$ git apply --check --exclude='docs/rust-rewrite/config-extensions.md' /.../T-L03-ci-gate.patch
TL03_EXCL_DOC_EXIT=0
```

- 冲突文件：`docs/rust-rewrite/config-extensions.md`（唯一）。
- 原因：T-L03 补丁该 hunk 基于旧 T-I16 文档（index `e36c47b`，hunk `@@ -403,7 +403,7 @@`），新 T-I16 在 §11.1 同一上下文区间新增了 `许可头：…` 一条并调整章节行号（当前 blob `5812827`，目标段落在第 456 行附近），导致其 3 行上下文不匹配；其余 9 个文件（`.github/workflows/ci.yml`、`README.md`、`deny.toml`、`ledger-format.md`、`ledger-lifecycle.md`、`workspace-skeleton.md`、`scripts/check-license-policy.py`、`scripts/test-license-policy.sh`、`scripts/verify.sh`）均通过 `--check`。需由 T-L03 责任角色按新 T-I16 文档 rebase 后再叠加；本项只判应用性，不评 T-L03 内容。

---

## 3. 偏差清单

| 编号 | 内容 | 性质 | 复现/证据 |
|---|---|---|---|
| D-V16R-01 | 根 `Cargo.toml` 无 SPDX/版权头（T-I10 既有文件，T-I16 仅加 workspace 成员行）；23 个新 `.rs` 与新增 `crates/core/dao-config/Cargo.toml` 均齐全 | 偏差（范围/字面口径） | 2.6 扫描输出；T-I16 补丁 `Cargo.toml` hunk 仅 `@@ -3,6 +3,7 @@` |
| U-V16R-02 | 本沙箱无工作区 `docs/deliveries/T-I16/` 副本，无法做「工作区 vs 共享盘」逐文件比对 | 输入受限（环境） | `find <历史工作区> -maxdepth 3 -type d -name deliveries` 命中 0；共享盘 `FILES.tsv`/`SHA256SUMS` 15/15 OK；补丁应用后文档哈希与共享一致 |
| C-V16R-03 | T-L03 补丁在新 T-I16 上 `git apply --check` exit 1，冲突仅 `docs/rust-rewrite/config-extensions.md`（T-L03 需 rebase） | 跨件兼容性提示（非 T-I16 缺陷） | 2.7 命令与报错 |

## 4. 未决 / 下一步

1. D-V16R-01：若门禁要求所有被修改的既有 `Cargo.toml` 也补 SPDX/版权头，需由 T-I16/T-L05 责任方决定是否补（本验证不改交付物）；若只要求新增 `.rs`/新 crate `Cargo.toml`，则已满足。
2. C-V16R-03：需通知 T-L03 责任角色基于新 T-I16 `config-extensions.md` 重新生成或 rebase `T-L03-ci-gate.patch`，再复跑跨件叠加检查。
3. U-V16R-02：如需完成工作区一致性闭环，请提供工作区 `docs/deliveries/T-I16/` 路径或在共享盘同步后复验。

[Context: 使用率约 82%；状态摘要：T-V16R 限定复验已完成，7 项均有独立命令输出，结论 PASS（附 3 项偏差/说明），报告已写入工作区 verification 旁并复制到共享盘 docs/deliveries/T-V16R/；压缩建议：本轮证据日志在 <历史工作区>/verify/，下轮只需保留本报告与关键输出，可丢弃探针源码和中间日志。]
