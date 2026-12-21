# T-L03 CI 门禁交付报告（Rust + SPDX 白名单 + GPL 负向证明）

> 历史证据说明：本文为历史交付快照；构建机主目录路径中的账户名已脱敏为 `<用户>`，仅保留路径语义。

## 当前版本（T-L04 引用基准）

- **版本状态：T-L03 v4（新增 F-06 可选 feature 全特性覆盖修复 + SPDX 头门禁）**（2026-12-20）；许可证白名单精确 7 项、拒绝族不变。
- **当前补丁**：`T-L03-ci-gate.patch`，文件大小 **119013 bytes**，SHA-256 **`8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`**。
- **旧版本（均已失效，不得引用）**：v3 `110932 bytes` / `019cea4b9d64244888a87dac0d065c49ca9ad68315cecbbe1b06c5088ef8ea62`；v2 `80977 bytes` / `b98470f1...`；v1 `80485 bytes` / `35104ba8...`。
- **基线链**：`T-I10 → T-I11 → T-I22 → T-I12（f67907e8…）→ T-I16 修订件（e03ba31f…）→ T-L03 v4`；完整全特性验证链再叠 `T-I14 修订件（650d533f…）→ T-I23（29a55f72…）`，全部 check/apply/reverse check exit 0。
- **F-06 覆盖计数**：
  - 基线链 `packages_checked=36 (workspace=5 external=31)`、`gathered_crates=26`。
  - T-I23 全特性链 `packages_checked=66 (workspace=6 external=60)`、`external_packages=60`、`gathered_crates=41`；60 个外部包全部通过 7 项白名单。
  - 可选 feature 负向：根 crate `MIT` + optional dependency `GPL-3.0-only`，`cargo deny --all-features --color never check licenses` exit **4**（`rejected: license is not explicitly allowed`，命中 `optional-dep`）；optional MIT 正对照 exit **0**。
- **SPDX 头门禁**：`scripts/check-spdx-headers.py` 动态扫描 `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`（排除 `tests/fixtures/` 与 `target/`），基线链 `scanned_files=68`（68/68）；正对照 exit 0，临时副本删两行头 exit 1 并列出命中文件，恢复后 exit 0。
- **T-I14/T-L01 兼容**：T-I14 修订件 `650d533f` 可与 T-I23 一起干净叠放（`evidence/t-i23-chain-apply.log` 全 0）；T-L01 当前主补丁（44038B / `0de9b95d…`）在 T-L03 v4 上 `git apply --check` exit 0（`evidence/t-l01-apply-check.log`）。 【外部历史】
- **交付文件数**：60 个（不含 `FILES.tsv` / `SHA256SUMS.txt`；含两者共 62 个；以 FILES.tsv 为准）。

## 1. 结论

T-L03 已完成，交付物为 `docs/deliveries/T-L03/`。

- 补丁 `T-L03-ci-gate.patch` 在基线链当前件（T-I10 → T-I11 → T-I22 → **T-I12** → **T-I16 修订件**）上正向 `git apply --check` / `git apply` 与反向 `git apply --check -R` 均退出 0；完整全特性链再叠 `T-I14 修订件 → T-I23` 全部 check/apply 0。
- CI 门禁覆盖并实测通过：`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`、`scripts/check-deps.py`、`scripts/check-unsafe.sh`、`scripts/check-spdx-headers.py`、`scripts/check-license-policy.py`、`scripts/test-license-policy.sh`、`cargo deny --all-features --log-level info check advisories bans licenses sources`、`cargo audit`；基线链与 T-I23 全特性链 `bash scripts/verify.sh` 均 `RESULT=ALL_PASS`。
- **F-06 修复（本轮核心）**：`deny.toml` `[graph] all-features = true`；`verify.sh`/CI 的 `cargo deny` 显式 `--all-features --log-level info`；`check-license-policy.py` 改用 `cargo metadata --locked --all-features` 并输出 `packages_checked` / `external_packages` / `gathered_crates`。T-I23 全特性链覆盖 **66 包（6 工作区 + 60 外部）**、`gathered_crates=41`；optional-feature GPL 负向实测 **exit 4**，optional MIT 正对照 **exit 0**。
- **SPDX 头存在性门禁**：独立于许可证策略门禁；基线链 `scanned_files=68`、`OK (68/68)`、exit 0；临时副本删 `crates/core/dao-core/src/lib.rs` 两行头后 exit **1**、`FAIL (67/68)` 并列出命中文件；恢复后 exit **0**。为在无 T-L01 的当前链上通过，一次性为 44 个既有源文件补齐 SPDX/版权头（仅头部行，不改逻辑）。
- **许可证负向证明**：临时 crate 声明 `GPL-3.0-only` 等 7 个 copyleft 均 exit **4**；`check-license-policy.py --check-expression` 均 exit **2 / RESULT=REJECT**；MIT 正对照 exit **0**。
- **许可证清单与拒绝族待用户最终确认**：白名单精确为 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`；拒绝族为 `GPL-*`、`LGPL-*`、`AGPL-*`、`SSPL-*`、`EUPL-*`、`MPL-*`、`EPL-*` 等 copyleft。尚未获用户最终批准，本交付不构成法律意见。
- 全程仅在本地工作区操作；未读取/克隆目标仓库、未建分支/工作树、未 push/PR；未写入密钥、`.env*`、个人数据或未脱敏日志；补丁不含 `target/` 等构建产物。

## 2. 范围与任务

- 目标：落地 T-L03 CI 门禁（SPDX 白名单、copyleft 拒绝族、负向样例、SPDX 头动态门禁），并修复 F-06：可选 feature 依赖进入许可证/deny 图。
- 基线链：T-I10 → T-I11 → T-I22 → T-I12 当前件 → T-I16 修订后当前件；全特性验证链再叠 `T-I14 修订件（650d533f）→ T-I23（29a55f72）`。基线校验见 `evidence/baseline-sha256.log`（七份 `SHA256SUMS.txt` 全部 OK）。 【外部历史】
- 本次修订（v4 / F-06）：`deny.toml` `[graph] all-features = true`；`verify.sh`/CI 的 `cargo deny` 加 `--all-features --log-level info`；`check-license-policy.py` 改为 `cargo metadata --locked --all-features` 并输出 `packages_checked`/`gathered_crates`；`test-license-policy.sh` 增加 optional-feature GPL 负向与 optional MIT 正对照；策略白名单/拒绝族不变。
- 不新增第三方 crate、不改业务代码、不改依赖上限与 `unsafe` 约束；仅改 CI/校验脚本/许可证配置/文档及补齐源文件 SPDX 头。
- 补丁变更文件（52 个）：CI、README、`deny.toml`、4 份 docs、6 个 scripts（含新增 `check-license-policy.py`、`test-license-policy.sh`、`check-spdx-headers.py`）、44 个既有源文件补 SPDX/版权头（仅头部行）。
  - `.github/workflows/ci.yml`、`scripts/verify.sh`：接入 SPDX 头门禁步骤；`cargo deny` 加 `--all-features --log-level info`；CI 先安装 audit tools 再跑 license policy。
  - `scripts/check-spdx-headers.py`（新增，100755）：独立 SPDX 头动态门禁。
  - `scripts/check-license-policy.py`、`scripts/test-license-policy.sh`：沿用 T-B04 策略，升级为 all-features 全特性覆盖并新增 optional-feature 负向/正对照。
  - 其余为 `deny.toml`、README/docs 与 44 个既有源文件的 SPDX/版权头补齐（`crates/**`、`scripts/**`）。

## 3. 交付物清单

- `T-L03-ci-gate.patch`：可干净应用补丁（52 文件，含 3 个新增脚本）。
- `report.md`：本报告。
- `workspace-skeleton.md`：补丁内 `docs/rust-rewrite/workspace-skeleton.md` 逐字节副本（`evidence/doc-cmp.log` exit 0）。 【外部历史】
- `evidence/`：原始命令输出与退出码（见 §5、§6、§8）。 【外部历史】
- `FILES.tsv`、`SHA256SUMS.txt`：交付文件字节数与 SHA-256 清单。

## 4. 应用命令与手工步骤

在基线链已应用的仓库根目录执行（空仓库则按 T-I10 → T-I11 → T-I22 → T-I12 → T-I16 → T-L03 顺序）：

```bash
git apply --check /path/to/T-L03-ci-gate.patch
git apply /path/to/T-L03-ci-gate.patch
```

手工步骤：

1. 准备基线链补丁并依次应用：T-I10、T-I11、T-I22、T-I12、T-I16，再应用本补丁；基线补丁直接从各自 `deliveries/` 取当前件。 【外部历史】
2. 工具链：Rust `1.100.1`（`rust-toolchain.toml` 固定）、`python3`、C 编译链（`gcc`/`make`，`rusqlite` bundled 需要）、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`。
3. 本地复验：`bash scripts/verify.sh`（或按 §5 分步执行）。
4. CI 由 `.github/workflows/ci.yml` 的 `linux-x64` job 执行；**本次未在 GitHub Actions 托管 runner 实际运行，未 push/PR**，需用户放入仓库后实测验收。

## 5. 复现命令与真实结果

环境（`evidence/env-versions.txt`）：rustc/cargo `1.100.1`、cargo-deny `0.22.3`、cargo-audit `0.23.0`、Python `3.13.5`、Linux x86_64。 【外部历史】
本沙箱缺少 `gcc/cc`，本地构建通过 `<历史工作区>/.toolchain-bin/{cc,ar,ranlib}`（包装 Zig 0.16.0 `zig cc`）提供 C 编译/链接能力；该包装**不进入补丁**，仅本地环境替代；CI `ubuntu-latest` 自带 `gcc`/`make`。

在干净目录 `<历史工作区>/clean-tl03` 重新应用基线链 + 本补丁后实测：

| 检查 | 命令 | 退出码 | 关键输出 | 证据 |
|---|---|---|---|---|
| 干净应用（正向） | `git apply --check` / `git apply`（T-I10→T-I11→T-I22→T-I12→T-I16 修订件→T-L03） | 0 | 全部 check/apply=0，应用后 96 个源文件 | `evidence/clean-apply.log` 【外部历史】 |
| 反向检查 | `git apply --check -R T-L03-ci-gate.patch` | 0 | `reverse_check_exit=0` | `evidence/clean-apply.log` 【外部历史】 |
| 编译检查 | `cargo check --workspace --all-targets --locked` | 0 | `Finished dev profile` | `evidence/cargo-check.log` / `.exit` 【外部历史】 |
| 测试 | `cargo test --workspace --locked` | 0 | 全部 `test result: ok`、0 failed（1 ignored 为基线既有） | `evidence/cargo-test.log` / `.exit` 【外部历史】 |
| 依赖预算 | `python3 scripts/check-deps.py` | 0 | tier1 direct=3、external=16；tier2 lock 外部=31；tier3=16 且与 tier1 MATCH；`RESULT=PASS` | `evidence/deps.log` / `.exit` 【外部历史】 |
| unsafe 门禁 | `bash scripts/check-unsafe.sh` | 0 | `crates_checked=5`、`forbid_unsafe_code=OK (5/5)`、`unsafe_token_occurrences=0`、`RESULT=PASS` | `evidence/unsafe.log` / `.exit` 【外部历史】 |
| SPDX 头门禁（正向） | `python3 scripts/check-spdx-headers.py` | 0 | `scanned_files=68`、`spdx_header_files=OK (68/68)`、`RESULT=PASS` | `evidence/spdx-headers-positive.log` / `.exit` 【外部历史】 |
| SPDX 头门禁（负向） | 临时副本删除 `crates/core/dao-core/src/lib.rs` 两行头后运行 | 1 | `spdx_header_files=FAIL (67/68)`、`FAIL: crates/core/dao-core/src/lib.rs: missing SPDX-License-Identifier:, Copyright (c) 2026 DSH-DAO` | `evidence/spdx-headers-negative.log` / `.exit` 【外部历史】 |
| SPDX 头门禁（恢复） | 恢复两行头后重跑 | 0 | `spdx_header_files=OK (68/68)`、`RESULT=PASS` | `evidence/spdx-headers-restored.log` / `.exit` 【外部历史】 |
| T-I14 叠放检查 | `git apply --check T-I14-memory-core.patch`（修订件 650d533f） | 0 | 基线链上 check exit 0；全特性链实际叠放 T-I14 + T-I23 全 0 | `evidence/clean-apply.log`、`evidence/t-i23-chain-apply.log` 【外部历史】 |
| T-L01 兼容检查 | `git apply --check T-L01-source-license-registry.patch`（当前件 44038B / 0de9b95d） | 0 | check exit 0 | `evidence/t-l01-apply-check.log` / `.exit` 【外部历史】 |
| 许可证策略（基线链） | `python3 scripts/check-license-policy.py` | 0 | `graph_all_features=OK (true)`；`packages_checked=36 (workspace=5 external=31)`；`gathered_crates=26`；白名单精确 7 项；`RESULT=PASS` | `evidence/license-policy.log` / `.exit` 【外部历史】 |
| 许可证策略（T-I23 全特性链） | `python3 scripts/check-license-policy.py` | 0 | `packages_checked=66 (workspace=6 external=60)`；`external_packages=60`；`gathered_crates=41`；`all_package_licenses_allowed=OK (66 packages)`；`RESULT=PASS` | `evidence/t-i23-license-policy.log` / `.exit` 【外部历史】 |
| 负向证明（基线链） | `bash scripts/test-license-policy.sh` | 0 | MIT 正对照 exit 0；optional MIT 正对照 exit 0；optional GPL-3.0-only `cargo deny --all-features` exit **4**；7 个 copyleft 样例 exit 4；脚本判定 exit 2；`RESULT=PASS` | `evidence/license-samples.log` / `.exit` 【外部历史】 |
| 负向证明（T-I23 全特性链） | `bash scripts/test-license-policy.sh` | 0 | 同上；`optional-feature-negative.log` 记录原始拒绝输出与 `cargo_deny_optional_reject_exit=4` | `evidence/t-i23-license-samples.log` / `.exit`、`optional-feature-negative.log` / `.exit` 【外部历史】 |
| cargo-deny 四类（基线链） | `cargo deny --all-features check advisories bans licenses sources` | 0 | `advisories ok, bans ok, licenses ok, sources ok` | `evidence/cargo-deny.log` / `.exit` 【外部历史】 |
| cargo-deny 详情（基线链） | `cargo deny --all-features --log-level info check advisories bans licenses sources` | 0 | `gathered 26 crates`；四类 0 errors / 0 warnings | `evidence/cargo-deny-info.log` / `.exit` 【外部历史】 |
| cargo-deny 详情（T-I23 全特性链） | `cargo deny --all-features --log-level info check advisories bans licenses sources` | 0 | `gathered 41 crates`；四类 0 errors / 0 warnings（licenses 43 notes） | `evidence/t-i23-cargo-deny-info.log` / `.exit` 【外部历史】 |
| cargo-audit（基线链） | `cargo audit` | 0 | 扫描 `Cargo.lock` 36 个依赖，0 漏洞 | `evidence/cargo-audit.log` / `.exit` 【外部历史】 |
| cargo-audit JSON（基线链） | `cargo audit --json` | 0 | `"dependency-count":36`、`"vulnerabilities":{"found":false,"count":0}` | `evidence/cargo-audit.json` / `.exit` 【外部历史】 |
| cargo-audit（T-I23 全特性链） | `cargo audit` | 0 | 扫描 `Cargo.lock` 66 个依赖，0 漏洞 | `evidence/t-i23-cargo-audit.log` / `.exit` 【外部历史】 |
| 全特性链应用 | T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I23 | 0 | 全部 check/apply=0，反向 T-I23 check=0，应用后 136 个源文件 | `evidence/t-i23-chain-apply.log` 【外部历史】 |
| 全特性链一键校验 | `bash scripts/verify.sh`（T-I23 链） | 0 | `RESULT=ALL_PASS` | `evidence/t-i23-verify.log` / `.exit` 【外部历史】 |
| 一键校验（基线链） | `bash scripts/verify.sh` | 0 | `RESULT=ALL_PASS` | `evidence/verify.log` / `.exit` 【外部历史】 |
| 文档一致 | `cmp` 补丁内文档 vs 交付副本 | 0 | 逐字节一致 | `evidence/doc-cmp.log` / `.exit` 【外部历史】 |
| 基线校验 | 七份 `sha256sum -c SHA256SUMS.txt`（含 T-I12、T-I16、T-I14、T-I23 当前件） | 0 | 全部 `OK` | `evidence/baseline-sha256.log` 【外部历史】 |
| 8 条命令退出码 | 见下方汇总 | 全 0 | 正向 check/apply、反向 check、verify、license policy、negative proof、cargo-deny、cargo-audit | `evidence/exit-codes.txt` 【外部历史】 |

8 条命令退出码汇总（`evidence/exit-codes.txt`）： 【外部历史】

| # | 命令 | 退出码 |
|---|---|---|
| 1 | 正向 `git apply --check T-L03-ci-gate.patch` | 0 |
| 2 | 正向 `git apply T-L03-ci-gate.patch` | 0 |
| 3 | 反向 `git apply --check -R T-L03-ci-gate.patch` | 0 |
| 4 | `bash scripts/verify.sh` | 0（`RESULT=ALL_PASS`） |
| 5 | `python3 scripts/check-license-policy.py` | 0 |
| 6 | `bash scripts/test-license-policy.sh` | 0（optional GPL 与 7 个 copyleft `cargo deny` exit 4 / 脚本 exit 2；MIT 与 optional MIT 正对照 exit 0） |
| 7 | `cargo deny --all-features check advisories bans licenses sources` | 0（另以 `--log-level info` 输出 `gathered_crates=26`） |
| 8 | `cargo audit` | 0（36 包，0 漏洞） |

附加退出码（`evidence/exit-codes.txt`）：SPDX 头正向 **0**、负向 **1**、恢复 **0**；基线链 T-I14 check **0**；`cargo check` **0**、`cargo test` **0**（167 passed / 0 failed / 1 ignored）、`check-deps.py` **0**、`check-unsafe.sh` **0**、`cargo deny --log-level info check` **0**、`[licenses] deny` 负对照 **1**、doc-cmp **0**、leak-check **0**、baseline-sha256 **0**；T-I23 全特性链 `check-license-policy.py` **0**、`cargo deny --all-features` info **0**、`test-license-policy.sh` **0**、`cargo audit` **0**、`verify.sh` **0**、optional-feature GPL 负向 `cargo deny` **4**。 【外部历史】

CI `.github/workflows/ci.yml`（仅 `linux-x64`）步骤顺序：
`cargo check --workspace --all-targets --locked` → `cargo test --workspace --locked` → `python3 scripts/check-deps.py` → `bash scripts/check-unsafe.sh` → `python3 scripts/check-spdx-headers.py` → 安装 `cargo-deny@0.22.3` / `cargo-audit@0.23.0` → `python3 scripts/check-license-policy.py`（all-features 全特性）→ `bash scripts/test-license-policy.sh`（copyleft + optional-feature 负向）→ `cargo deny --all-features --log-level info check advisories bans licenses sources` → `cargo audit`。

`scripts/verify.sh` 与 CI 步骤一致（同样包含 SPDX 头门禁与 `cargo deny --all-features --log-level info`），并增加工具版本输出。

### 5.1 SPDX 头存在性门禁实测

正向（基线链，退出码 0）：

```text
$ python3 scripts/check-spdx-headers.py
spdx_header_gate=START
scan_scope=crates/**/*.rs,scripts/**/*.py,scripts/**/*.sh
excluded=tests/fixtures/,target/
header_lines=first 5
scanned_files=68
spdx_header_files=OK (68/68)
RESULT=PASS
```

负向（临时副本 `<历史工作区>/spdx-neg-copy` 删除 `crates/core/dao-core/src/lib.rs` 首两行 SPDX/版权头，退出码 1）：

```text
$ python3 scripts/check-spdx-headers.py
spdx_header_gate=START
scan_scope=crates/**/*.rs,scripts/**/*.py,scripts/**/*.sh
excluded=tests/fixtures/,target/
header_lines=first 5
scanned_files=68
spdx_header_files=FAIL (67/68)
FAIL: crates/core/dao-core/src/lib.rs: missing SPDX-License-Identifier:, Copyright (c) 2026 DSH-DAO
RESULT=FAIL
exit=1
```

恢复后（退出码 0）：`spdx_header_files=OK (68/68)`、`RESULT=PASS`。门禁独立于 `scripts/check-license-policy.py`；扫描动态覆盖 `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`，排除 `tests/fixtures/` 与 `target/`。

T-I14/T-I23：T-I14 修订件 `650d533f` 在 T-L03 v4 上 `git apply --check` exit **0**；完整链 T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I23 全部 check/apply 0（反向 T-I23 check 0，应用后 136 文件，`evidence/t-i23-chain-apply.log`）。 【外部历史】

### 5.2 F-06 可选 feature 覆盖与 optional 负向证明

- 修复前状态（T-V23 F-06）：`check-license-policy.py` 默认图 37 包（6 工作区 + 31 外部），`cargo deny` gathered 27 crates；T-I23 的 `embedding` 可选 feature 带入 29 个 TLS 包（全量 60 外部包）未进入门禁图。
- 修复后实测（`evidence/coverage-counts.txt`）： 【外部历史】

| 链 | `packages_checked` | `external_packages` | `gathered_crates` | 退出码 |
|---|---|---|---|---|
| 基线链（T-I16，5 工作区） | 36（5+31） | 31 | 26 | 0 |
| T-I14 修订 + T-I23 全特性链（6 工作区） | **66（6+60）** | **60** | **41** | 0 |

`gathered 41 crates` 来自 `cargo deny --all-features --log-level info check advisories bans licenses sources`（`evidence/t-i23-cargo-deny-info.log`）；`packages_checked=66 (workspace=6 external=60)` 来自 `check-license-policy.py`（`evidence/t-i23-license-policy.log`）。60 个外部包全部通过 7 项白名单。 【外部历史】

optional-feature 负向样例（`evidence/optional-feature-negative.log`）： 【外部历史】

```text
optional_sample_manifest=[package] name = "optional-sample" ... license = "MIT" ... [features] optional = ["dep:optional-dep"] [dependencies] optional-dep = { path = "dep", optional = true }
optional_dep_manifest=[package] name = "optional-dep" ... license = "GPL-3.0-only" ...
optional_sample_command=cargo deny --all-features --color never check licenses
error[rejected]: failed to satisfy license requirements
  ┌─ /tmp/tmp.XXXX/optional-reject-gpl/dep/Cargo.toml:5:12
  │
5 │ license = "GPL-3.0-only"
  │            ━━━━━━━━━━━━
  │            rejected: license is not explicitly allowed
  ...
  ├ optional-dep v0.1.0
    └── optional-sample v0.1.0

licenses FAILED
cargo_deny_optional_reject_exit=4
```

optional MIT 正对照（MIT 根 crate + MIT optional dep）`licenses ok`、`cargo_deny_optional_positive_exit=0`。两个结果在基线链与 T-I23 全特性链均成立。

## 6. 负向证明（核心验收）

样例构造：在 `mktemp -d` 临时目录创建独立 crate（`edition = "2024"`、`publish = false`），`license` 字段按样例设置，复制本补丁 `deny.toml`；在样例目录实跑 `cargo deny --all-features --color never check licenses`。（optional-feature 形态见 §5.2。）

### 6.1 拒绝样例（必须失败）

以 `GPL-3.0-only` 为例（完整原始输出见 `evidence/license-samples.log`）： 【外部历史】

```text
-- sample: GPL-3.0-only --
sample_command=cargo deny --all-features --color never check licenses
error[rejected]: failed to satisfy license requirements
  ┌─ /tmp/tmp.XXXX/reject-GPL-3.0-only/Cargo.toml:5:12
  │
5 │ license = "GPL-3.0-only"
  │            ━━━━━━━━━━━━
  │            │
  │            rejected: license is not explicitly allowed
  │
  ├ GPL-3.0-only - GNU General Public License v3.0 only:
  ├   - OSI approved
  ├   - FSF Free/Libre
  ├   - Copyleft
  ├ sample-license v0.1.0

licenses FAILED
cargo_deny_reject_exit=4
expression=GPL-3.0-only
allowed=false
chosen_licenses=none
denied_copyleft_present=GPL-3.0-only
RESULT=REJECT
check_license_policy_reject_exit=2
```

全部负向样例结果：

| 临时 crate `license` | `cargo deny check licenses` 退出码 | 脚本 `--check-expression` 退出码 | 结果 |
|---|---|---|---|
| `GPL-3.0-only` | 4 | 2 | 拒绝（`rejected: license is not explicitly allowed`） |
| `LGPL-3.0-only` | 4 | 2 | 拒绝 |
| `AGPL-3.0-only` | 4 | 2 | 拒绝 |
| `SSPL-1.0` | 4 | 2 | 拒绝 |
| `EUPL-1.2` | 4 | 2 | 拒绝 |
| `MPL-2.0` | 4 | 2 | 拒绝 |
| `EPL-2.0` | 4 | 2 | 拒绝 |

### 6.2 正对照（必须通过）

```text
== positive control: MIT ==
licenses ok
cargo_deny_positive_exit=0
expression=MIT
allowed=true
chosen_licenses=MIT
denied_copyleft_present=none
RESULT=PASS
check_license_policy_positive_exit=0
```

另验证 SPDX 表达式规则：7 项白名单表达式全通过；`Unlicense OR MIT` 通过（经 `MIT` 分支）、单独 `Unlicense` 拒绝（exit 2）；`(MIT OR Apache-2.0) AND Unicode-3.0` 通过；`MIT AND GPL-3.0-only` 拒绝（exit 2）。

### 6.3 `cargo-deny 0.22.3` 已移除 `[licenses] deny`

在样例 `deny.toml` 的 `[licenses]` 下写入 `deny = ["GPL-3.0-only"]` 后实跑（`evidence/cargo-deny-deny-key.log`）： 【外部历史】

```text
$ cargo deny --all-features --color never check licenses
error[deprecated]: this key has been removed, see https://github.com/EmbarkStudios/cargo-deny/pull/611 for migration information
   ┌─ /tmp/tl03-deny-key/deny.toml:41:1
   │
41 │ deny = ["GPL-3.0-only"]
   │ ━━━━

2026-12-20 00:58:14 [ERROR] failed to validate configuration file /tmp/tl03-deny-key/deny.toml
exit=1
```

因此拒绝语义不依赖 `[licenses] deny`，而是由 **白名单默认拒绝（不在 `allow` 即拒）+ 拒绝族清单（脚本校验）+ 负向样例实跑验证** 三层保证；`scripts/check-license-policy.py` 同时断言配置中不存在 `licenses.deny` 字段。

## 7. 与 T-B04 的复用关系与差异

**复用（不重复造）**：

- `deny.toml` 沿用 T-B04 的策略值与结构：7 项精确白名单、`confidence-threshold = 0.8`、`unused-allowed-license = "allow"`、`exceptions = []`、`licenses.private.ignore = false`、`[bans]`（禁 `tokio`/`sqlx`/`napi`/`napi-derive`）、`[sources]`（仅 crates.io）、`[graph] targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]`。
- `scripts/check-license-policy.py` 沿用 T-B04 的 SPDX 表达式解析/白名单判定、包清单遍历、双目标 `cargo metadata --filter-platform` 校验与 `--check-expression` 接口。
- `scripts/test-license-policy.sh` 沿用 T-B04 的“临时 crate + `deny.toml` 实跑 `cargo deny` + 正/负对照”验证框架。

**差异**：

1. 基线不同：T-L03 基线链含 T-I16，workspace 为 **5 个成员 crate**（新增 `dao-config`）、lockfile 共 **36 包**（5 工作区 + 31 外部）；T-B04 当时为 4 工作区 / 35 包。脚本动态读取 `cargo metadata`，现输出 `workspace_packages=5`、`external_packages=31`、`all_package_licenses_allowed=OK (36 packages)`。
2. T-L03 基线链不含 T-B04，因此本补丁将 T-B04 的许可证配置/脚本落到 T-I16 链上，并把 `license_policy_version` 改为 `T-L03 (reuses T-B04 policy)`（策略值不变）。
3. `check-license-policy.py` 增加 `licenses_deny_key_absent` 校验，防止误写已移除的 `[licenses] deny`；`pending_user_confirmation` 文案统一为“许可证清单与拒绝族待用户最终确认”。
4. `test-license-policy.sh` 负向样例由 T-B04 的 3 个（GPL/AGPL/SSPL）扩展为 7 个拒绝族代表（新增 LGPL/EUPL/MPL/EPL）；输出改为完整原始 `cargo deny` 输出、样例 manifest 与命令；正对照捕获真实退出码并增加脚本表达式 MIT 正对照；新增 `MIT AND GPL-3.0-only` 拒绝用例。
5. CI 与 `verify.sh` 在原有门禁基础上接入许可证策略与负向证明，并把 `cargo deny check` 明确写为四类 `advisories bans licenses sources`；README 与四份文档同步更新白名单、拒绝族、36 包口径与“许可证清单与拒绝族待用户最终确认”标注。
6. 版本演进：v2 基于 T-I16 修订后件只做 `config-extensions.md` 上下文偏移；v3（当前）进一步加入 `scripts/check-spdx-headers.py` 独立 SPDX 头存在性门禁，并在当前链（含 T-I12）上一次性补齐 44 个源文件的 SPDX/版权头，以通过门禁且切断“逐任务补头”循环。许可证策略/白名单/拒绝族/负向样例逻辑未变。
7. F-06 覆盖修复：`deny.toml` `[graph] all-features = true`；`cargo deny` 命令统一加 `--all-features --log-level info`；`check-license-policy.py` 改用 `cargo metadata --locked --all-features` 并输出 `packages_checked`/`gathered_crates`（基线链 36/26；T-I23 全特性链 66/60/41）；`test-license-policy.sh` 增加 optional-feature GPL 负向（exit 4）与 optional MIT 正对照（exit 0）。白名单仍精确 7 项、拒绝族不变。
8. T-I14/T-L01 兼容：T-I14 修订件 650d533f 可与 T-I23 依次干净叠放（`evidence/t-i23-chain-apply.log` 全 0）；T-L01 当前主补丁 44038B/0de9b95d 在 T-L03 v4 上 `git apply --check` exit 0（`evidence/t-l01-apply-check.log`）。 【外部历史】

## 8. 泄露与构建产物检查

`evidence/leak-check.log`（exit 0）： 【外部历史】

- 补丁 `diff --git` 路径中无 `target/`、无 `.env*`；
- 干净源树（排除 `.git` 与构建 `target/`）无 `target`、`*.o`、`*.a`、`*.so`、`.env*`；
- 补丁新增行无私有密钥、AKIA、`ghp_`、`sk-`、password/secret/api_key/access_token 赋值模式；
- 补丁新增行无邮箱/个人数据字符串（基线 `LICENSE`/`README` 原有版权与联系方式行未被本补丁修改或新增）；
- 证据日志均为公开的构建/校验输出，不含密钥或个人数据；仅含本地路径 `<历史工作区>/...` 与 `/home/<用户>/.cargo`（工具链缓存路径）。

## 9. 风险与未决

1. **许可证清单与拒绝族待用户最终确认**：当前白名单 `MIT`/`Apache-2.0`/`BSD-2-Clause`/`BSD-3-Clause`/`ISC`/`Zlib`/`Unicode-3.0` 与拒绝族 `GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*` 尚未获用户最终批准；新增依赖前须登记并取得确认。
2. **`cargo deny` 目标图边界**：目标图为 Linux x64 + Windows x64 MSVC，`cargo deny` 实际 gathered 26 crates（5 工作区 + 21 外部）；其余 10 个非目标 normal / build-only 外部包不在 deny 目标图，但已由 `check-license-policy.py` 基于 `cargo metadata --locked` 逐包判定（36 包全 PASS）并由 `cargo audit` 全量扫描；wasm32 链仍未覆盖，Windows x64 未做本地构建/运行实测。
3. **CI runner 未实测**：工作流仅在本地按同等命令复现通过；未在 GitHub Actions 托管 runner 运行，需用户放入仓库后实测确认。
4. **本地工具链差异**：本沙箱无 `gcc`，`cargo check/test` 通过 Zig `zig cc` 包装完成（包装不入补丁）；CI `ubuntu-latest` 依赖系统 `gcc`/`make`，若 runner 环境变化需按报错安装 C 编译链。
5. **历史文档快照**：T-I11/T-I22 文档中的历史阶段输出（如 `crates_checked=4`、35 包快照）作为历史记录保留，T-L03 已在当前章节与 README 统一为 5 工作区 / 36 包及当前许可证策略。
6. **T-I14/T-L01 兼容**：T-I14 修订件 650d533f 可与 T-I23 在 T-L03 v4 后干净叠放（全部 check/apply 0，`evidence/t-i23-chain-apply.log`）；T-L01 当前主补丁 44038B/0de9b95d 也能在 T-L03 v4 上干净检查（exit 0，`evidence/t-l01-apply-check.log`）。旧版 T-I14 85833e 的 README 冲突已不适用于当前件。 【外部历史】
7. **F-06 覆盖边界**：`--all-features` 使可选 feature（embedding/TLS）进入 `cargo metadata` 与 `cargo deny` 图；T-I23 全特性链外部包 60/60 触顶，后续任务不得再新增外部 crate（含 optional）除非先移除等量依赖或由用户裁定提高上限。`cargo deny` 目标图仍按 Linux/Windows 过滤（gathered 41 crates），非目标/非构建包由 `check-license-policy.py` 全特性 metadata 与 `cargo audit` 覆盖。wasm-only 目标链仍不在 deny 目标图。
8. **T-L04 引用版本**：T-L04 发布检查应引用本报告顶部「当前版本」列出的新哈希 **`8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562`**（119013 bytes）；不得引用旧版 `019cea4b...`、`b98470f1...` 或 `35104ba8...`。
9. **未经用户实测不得声称可用**：本交付仅证明本地命令输出；最终可用性以用户将补丁放入仓库后的实测为准。

## 10. 下一步

1. 用户审阅并确认许可证白名单与拒绝族（当前标注“待用户最终确认”）。
2. 用户将基线链补丁与 `T-L03-ci-gate.patch` 放入仓库，运行 `bash scripts/verify.sh` 与 CI 实测。
3. 若用户确认的许可证清单/拒绝族有变更，单独建任务更新 `deny.toml`、脚本与文档，并重跑负向证明。
