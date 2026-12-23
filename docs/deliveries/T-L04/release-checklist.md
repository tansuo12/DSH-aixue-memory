# T-L04 发布事实刷新与检查单（历史快照，2026-12-20；仓库已于 2026-12-21 起公开；本轮不判定发布）

> **状态标注：历史快照 / 已被取代（GOV-04 治理标注，2026-12-23）**
> 本文是 2026-12-20 T-L04 冻结窗口的事实刷新与检查单历史快照，文中 8 成员 / 68 包、测试数、CI 仅 Linux、PR/签字与“当前私有”状态均为当时口径，不代表当前事实；历史结论原文保留不改写。仓库已于 2026-12-21 起公开（D-2026-12-21-01），凡“当前为私有仓库/公开时点待定”均仅作历史记录。当前权威来源：`docs/rust-rewrite/workspace-skeleton.md`（10 成员 / 87 包 = 10 工作区 + 77 外部 / 外部上限 80 / `deny.toml` 仅禁 `tokio`、`sqlx` / CI `linux-x64`+`windows-x64`）、`SECURITY.md`、`.github/workflows/ci.yml`、`docs/rust-rewrite/napi-integration.md`（2026-12-22 Windows x64 验证记录）、`docs/rust-rewrite/build-and-release.md` 及最新 CI run 原始输出。**当前测试数以 CI run 原始输出为唯一事实源**；本文各组测试数为 2026-12-20 历史值，未锚定 run 者标“未锚定历史值”。

> **2026-12-20 裁定刷新（T-G18R；重开冻结窗口）**
> - **用户三项裁定**：① G18-09：仓库只放源码与文档；`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 均不纳管（外部/历史证据）。② G18-07（历史裁定，已被 D-2026-12-21-01 取代）：当时仓库保持私有；仓库已于 2026-12-21 起公开。③ G18-13：重开冻结窗口、按新基线刷新事实，但**不做发布判定、不要求签字**。 【外部历史】
> - **事实基线（历史值）**：`main` 提交 `6be4456`；取证 GitHub Actions run `50618365638`（托管 CI **success**）；默认特性测试 `suites=74` / `passed=519` / `failed=0` / `ignored=1`（`docs/rust-rewrite/standalone.md`）；all-features 静态推导 `528 passed / 0 failed / 1 ignored`（74 suites；CI run 仅默认特性验证 519，528 未由该 run 单独实测，属未锚定历史值）。
> - **发布结论**：**本轮不判定发布**（不做发布判定、不要求签字，不写 PASS/FAIL 发布判定）；历史时点为私有仓库（仓库已于 2026-12-21 起公开，D-2026-12-21-01）。
> - **外部证据**：发布脚本、`evidence/`、补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 按 G18-09 外置留档，不写入仓库；详见 `docs/deliveries/T-G18R/T-G18R-fix-report.md`。 【外部历史】

| 项 | 值 |
|---|---|
| 任务 | T-L04 发布前检查单（责任角色：dsh-backend） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 唯一主交付物 | `docs/deliveries/T-L04/release-checklist.md`（附发布脚本、`FILES.tsv`、`SHA256SUMS.txt`、`evidence/`；按 G18-09 外置/历史证据，不纳管） 【外部历史】 |
| 当前发布判定 | **本轮不判定发布**（不做发布判定、不要求签字）；历史时点为私有仓库，仓库已于 2026-12-21 起公开（D-2026-12-21-01）。历史 `RELEASE_GATE` 输出见外部证据归档（不纳管） |
| 口径 | 用户派单正文优先；任务卡原文与派单冲突处按派单正文；术语以 `docs/rust-rewrite/dsh-official-baseline.md` 为准（9 包整体为**历史非官方 TS 包快照**，单包为**历史非官方 TS 包 `<pkg>`**，压缩包为**历史非官方 TS 包快照压缩包**；官方无 memory/vector 一等 TS 包，记忆/向量按现有 Rust 基线自证）；路径 `deliveries/<任务>/` 【外部历史】 |
| 主仓库 | `tansuo12/DSH-aixue-memory`（历史时点为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01）；原仓库名 `AIxue/DSH-DAO-memory` 已作废；`AIxue/AIDao` 是另一独立仓库，排除在旧名扫描外） |
| 历史取件快照（当时） | **T-L03 v4 / T-I18 扩展链快照**：T-L03 v4 `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562` / 119013B；T-L01 主 `d94866e3f79edfa84ad9cb78ff59f703d73f43fc677643f5774707fa691b4950` / 43609B（5 文件）；T-L01 manifest `da94aedffa0bb7932503b1d7564ce923464bd867c68fec52182cc4956f210ff5` / 1237B（4 manifest）；T-I12 `f67907e8…`；T-I14 `650d533f…`；T-I15 `aa9692e6…`；T-I23 `74e18c59…`；T-I24 `11ecf0a9…`；T-I25 `a7af5c40…`；T-I17 `fc7b31e5…`；T-I13 `aafc214c…`；T-I18 `106a489e…`；T-L02 patch `464c1d5f725920a4e35bac6a384278c3add07c080ede5e2e2eaa1b2b8fad0b29` / 历史快照（2026-12-22 前，9 成员基线）SECURITY.md `da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / 53618B（当时已按 8 成员含 `dao-migrate` 刷新，已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准；T-L02 v5 历史时点为 `0d22f0b1…` / 48851B / 7 个 crate 根） |
| 边界 | 只写 `docs/deliveries/T-L04/` 与外部证据归档副本；不改他人交付物、不改主仓库、未读/克隆目标仓库、未建分支、未 push/PR、未写密钥/`.env*`/个人数据/构建产物 |

> **冻结说明**：主仓库更名为 `tansuo12/DSH-aixue-memory`；链已延至 T-I18（T-I14/T-I15/T-I23/T-I24/T-I25/T-I17/T-I13/T-I18）；本检查单哈希表、脚本常量与全部证据均按当前件重跑。自此冻结，后续改动需重新开冻结窗口并全链重跑。**2026-12-20 T-G18R 重开冻结窗口并按新基线刷新事实（见顶部裁定刷新）；本轮不做发布判定、不要求签字。**
>
> **T-I23/T-I18 链序提示**：当前 live T-I23 `74e18c59…` 依赖 T-I15 `aa9692e6…`；全特性链当前为 T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24 → T-I25 → T-I17 → T-I13 → T-I18 → T-L02 → T-L01 主/manifest。旧 T-L03 v4 报告中的 66 包/41 gathered 对应旧 T-I23 `29a55f72…`（6 工作区）；当前全特性链实测 **8 成员 / 68 包（8 工作区 + 60 外部）/ 43 gathered**。

> **检查单本身不是证据。** 每条目的证据必须是独立命令的原始输出与退出码，落在 `deliveries/T-L04/evidence/` 或用户实测归档中；不得以本表勾选、实现者自述或“预计通过”替代证据。任何一条 `FAIL` / `PENDING` / `NOT_RUN` / `L2` 未关闭，均不得判定通过发布门。 【外部历史】

## 0. 当前结论与一键复跑

### 0.1 当前事实摘要（T-G18R 刷新）

- **基线**：`main` 提交 `6be4456`；8 成员 / 68 包（8 工作区 + 60 外部）。
- **取证 CI**：GitHub Actions run `50618365638`，托管 CI **success**（运行日志与导出日志外置归档，不写入仓库）。
- **测试事实（GOV-05 历史值）**：默认特性 `cargo test` **suites=74 / passed=519 / failed=0 / ignored=1**（对应 run `50618365638`，`main` `6be4456`）；all-features 静态推导 **528 passed / 0 failed / 1 ignored（74 suites）**（run `50618365638` 仅默认特性验证 519；528 由 `docs/rust-rewrite/standalone.md` 与静态计数推得，未由该 run 单独实测，属**未锚定历史值**）。当前测试数以 CI run 原始输出为唯一事实源（如 2026-12-22 run `51197689580`、head `7326544`（PR #5 分支，非 main 基线验证）：`linux-x64` 默认 86 suites / 612 passed / all-features 621 passed；`windows-x64` 默认 578 passed / all-features 587 passed）。
- **仓库可见性（历史口径）**：成文时为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01）。
- **本轮结论**：**本轮不判定发布**（不做发布判定、不要求签字）。

> **历史外部门禁记录（【外部历史】，仅历史归档、不纳管；不构成当前发布判定）**：历史外部脚本 `release-check.sh` 与 `evidence/results.tsv` 曾给出以下摘要；按 G18-09 裁定，脚本与 `evidence/` 外置，不再可从仓库一键复跑。
>
> | 历史门/项 | 历史外部记录 | T-G18R 说明 |
> |---|---|---|
> | 门① 来源与许可 | 历史 L1-01～L1-08 PASS（外部归档） | 许可证白名单/拒绝族仍待用户最终确认；本轮不要求签字 |
> | 门② CI 门禁 | 历史本地门禁 PASS；C2-09 托管 CI 当时 NOT_RUN | C2-09 已由 run `50618365638`（main `6be4456`）托管 CI **success/PASS** 取证（证据外置归档，不写入仓库）；本轮不做发布判定 |
> | 门③ 用户实测 | Windows NOT_RUN、真实夹具 L2-受限、DSH 宿主 NOT_RUN | 事实保留；本轮不要求签字、不判定发布 |
> | 文档一致性门 | 历史 D4-01 术语 274 行 / D4-02 路径 119 行 / D4-04 旧仓库名 2 命中 | 已由 T-G18R 按 G18-07/10/11/14/15 处理；历史脚本不纳管；详见 `docs/deliveries/T-G18R/T-G18R-fix-report.md` 【外部历史】 |
> | S5 签字 | 历史 S5-01～S5-04 PENDING（外部签字表） | 本轮不要求签字（历史 PENDING 留档外置） |

> 两条链范围的历史实测计数（不得写成单一数字；基线链 5 成员仅作历史参考；均为 2026-12-20 历史值，未锚定 run 的为未锚定历史值）：
> - **基线链（5 成员）**：历史 `cargo test` **167 passed / 0 failed / 1 ignored**（未锚定历史值），`cargo audit` 36 个依赖，`check-spdx-headers.py` 69/69，all-features `license_policy` **36 包（5 工作区 + 31 外部）/ 26 gathered**。
> - **全特性链（T-I14..T-I18，8 成员）**：当时默认 `cargo test` **519 passed / 0 failed / 1 ignored（74 suites）**（run `50618365638`，`main` `6be4456`）；all-features 静态推导 **528 passed / 0 failed / 1 ignored（74 suites）**（未锚定历史值）；`cargo audit` 68 个依赖，`check-spdx-headers.py` 187/187，all-features `license_policy` **68 包（8 工作区 + 60 外部）/ 43 gathered**。当前测试数以 CI run 原始输出为唯一事实源。
> - 全特性链成员包括 `dao-core`、`dao-config`、`dao-substrate`、`dao-memory`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone`、`dao-migrate`（T-I13）。

### 0.2 历史外部复跑命令（脚本不纳管，不在仓库内可执行）

> 按 G18-09 裁定，仓库只放源码与文档；`scripts/release-check.sh`、`evidence/`、补丁与签字表等外置。以下为历史外部命令记录，仅作参考，不再可从仓库一键复跑；替代做法见 §0.4。 【外部历史】

前置：Linux x86_64；`rustc/cargo 1.100.1`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`、`python3`、`gcc`/`make`、`git`。`--deliveries` 指向外部 `deliveries/` 根；`--docs` 指向与其同级的 `docs/`。 【外部历史】

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
bash deliveries/T-L04/scripts/release-check.sh \
  --deliveries /path/to/rust-rewrite/deliveries \
  --docs /path/to/rust-rewrite/docs \
  --evidence deliveries/T-L04/evidence \
  --scope release
echo "exit=$?"
# 历史外部预期输出（不构成当前发布判定）：历史脚本门禁结果与外置退出码见外部归档
```

历史脚本曾在外部 `--evidence` 写出：`env-versions.txt`、`baseline-sha256.log`、`clean-apply.log`（含 T-I14 最终链）、`clean-apply-no-ti14.log`（不含 T-I14 链）、`verify.log/.exit`（含 T-I14）、`verify-no-ti14.log/.exit`（不含 T-I14）、`workspace-members-final.log`、`workspace-members-no-ti14.log`、`negative-proof.log/.exit`、`license-policy.log/.exit`、`license-provenance-checks.log`、`license-header-scan.log`、`license-registry.log`、`ci-wiring.log`、`leak-check.log`、`naming-mapping-check.log`、`docs-consistency.log`、`chain-order-probes.log`、`results.tsv`、`release-check.log/.exit`。 【外部历史】

### 0.3 判定记号

| 记号 | 含义 | 发布门处置 |
|---|---|---|
| PASS | 命令退出码与输出均满足预期，证据已留存 | 可勾选 |
| FAIL | 断言失败、证据不符或缺失 | **阻断，未关闭不得判定通过发布门** |
| NOT_RUN | 该步骤在当前环境/任务中未执行 | **阻断，未关闭不得判定通过发布门** |
| L2 | L2-受限（仅合成夹具/环境受限） | **阻断或由用户按签字项明确处理（本轮不要求签字）** |
| PENDING | 等待用户签字/外部证据 | **阻断，未关闭不得判定通过发布门** |
| INFO | 诊断/建议项，不单独改变门判定 | 记录并跟踪 Owner |

### 0.4 外部化后的发布检查替代做法（G18-09 裁定）

按 2026-12-20 裁定（G18-09），仓库只放源码与文档；`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 均不纳管（外部/历史证据），不再可从仓库一键复跑。替代做法： 【外部历史】

1. **CI 内联只读检查**：`.github/workflows/ci.yml` 内联只读检查/现有仓库脚本（`check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py`、`check-license-policy.py`、`test-license-policy.sh`、`cargo deny`、`cargo audit`）；GitHub Actions run 日志与导出日志作为外置证据（取证 run `50618365638`）。
2. **外部发布脚本与外部证据归档**：由独立私有运维目录/仓库保存发布脚本、`evidence/`、`USER-SIGNOFF.tsv`、真实夹具 `fixtures/rust-rewrite-real/` 与 SHA256 清单；仓库内只保留对历史证据的引用并统一标记 `【外部历史】`。

## 1. 权威应用顺序与链序（T-VL01 复现口径）

### 1.1 两条硬规则

1. **任一步 `git apply --check` 非零，即整体 FAIL**：立即停止，不得跳过、换补丁、改顺序或用 `--fuzz` 掩盖；必须由对应责任角色 rebase 后全链重跑。
2. **不得按任务编号顺序盲叠**。每步执行前必须核对当前件 SHA-256；哈希不符即视为交付已更新，先更新本检查单再重跑。

```bash
# 每步固定执行（在空 git 工作树根目录）：
REL="T-I10/T-I10-workspace-skeleton.patch"
EXPECT="09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1"
ACTUAL="$(sha256sum "$DELIVERIES/$REL" | awk '{print $1}')"
[ "$ACTUAL" = "$EXPECT" ] || { echo "FAIL hash $REL"; exit 1; }
git apply --check "$DELIVERIES/$REL" || { echo "FAIL check $REL"; exit 1; }
git apply "$DELIVERIES/$REL" || { echo "FAIL apply $REL"; exit 1; }
```

### 1.2 权威应用顺序（T-L03 v4 / 全特性链）

**全特性链（T-I14..T-I18）**：按当前 live 件实跑 **全部 check=0 / apply=0**（`evidence/clean-apply.log`，`STRICT_CHAIN_EXIT=0`）；`verify.sh` 默认测试 **519 passed / 0 failed / 1 ignored**，工作区 **8 成员**；all-features `license_policy` **68 包（8 工作区 + 60 外部）/ 43 gathered**。T-I24/T-I25/T-I17/T-I13/T-I18 按既定顺序位于 T-I23 之后、T-L02 之前。 【外部历史】

| 步 | 补丁文件（`deliveries/` 下相对路径） | 当前哈希（SHA-256） | 当前状态 | 说明 【外部历史】 |
|---:|---|---|---|---|
| 1 | `T-I10/T-I10-workspace-skeleton.patch` | `09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1` | 已实测 check/apply=0 | 工作区骨架；20 文件 |
| 2 | `T-I11/T-I11-sqlite-ledger.patch` | `0e2e678464c159683764e8fe3411fc70eebeb50da728f64bfc13b2c96b580eb5` | 已实测 check/apply=0 | SQLite 账本 |
| 3 | `T-I22/T-I22-ledger-lifecycle.patch` | `9cc57cd52f7dd33a3d8bcd7a8a7d507278068ceb535617216ed01f248ffb026c` | 已实测 check/apply=0 | 账本生命周期 |
| 4 | `T-I12/T-I12-cold-index.patch` | `f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96` | 已实测 check/apply=0 | T-I12 修复版；T-I22 后、T-I16 前（319947B） |
| 5 | `T-I16/T-I16-config-extensions.patch` | `e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6` | 已实测 check/apply=0 | T-I16 修订后当前件 |
| 6 | `T-L03/T-L03-ci-gate.patch` | `8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562` | 已实测 check/apply=0 | **T-L03 v4**（119013B；F-06 optional feature 全特性图；`check-spdx-headers.py`） |
| 7 | `T-I14/T-I14-memory-core.patch` | `650d533f86e00a9bf196ee2878ae6ca425507465dd2dbfc96af176d5d0147e1f` | 已实测 check/apply=0 | T-I14 记忆核心（483433B；新增 `dao-memory`） |
| 8 | `T-I15/T-I15-substrate-p2-forgetting.patch` | `aa9692e67ec697e19a5b07c9fa3289a7d0c3ce65c9ac11dfc0316ef3f4563296` | 已实测 check/apply=0 | T-I15 底物/P2/遗忘（新增 `dao-substrate`） |
| 9 | `T-I23/T-I23-vectors-embedding.patch` | `74e18c59f68d61b72a9d4f535d7f82fd898022e41f6ea58ad1c009c654ead598` | 已实测 check/apply=0 | T-I23 向量/嵌入（400440B）；依赖 T-I15 |
| 10 | `T-I24/T-I24-tools-registry.patch` | `11ecf0a91b8d69da03c689114cf64205263f878dee404a44fd293caafa04583c` | 已实测 check/apply=0 | T-I24 12 个模型工具注册/处理器 |
| 11 | `T-I25/T-I25-mcp-tools.patch` | `a7af5c402e66c3487bbb727fd726787b9e414390d4586eea67d62957c47ea610` | 已实测 check/apply=0 | T-I25 MCP 六工具 |
| 12 | `T-I17/T-I17-sidecar-ipc.patch` | `fc7b31e5b5dcbe9f59c8a2ea6bb7c5590693c201c08da9df2759245bf2582b9c` | 已实测 check/apply=0 | T-I17 sidecar IPC |
| 13 | `T-I13/T-I13-migration.patch` | `aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408` | 已实测 check/apply=0 | T-I13 迁移工具；新增 `dao-migrate`（294467B） |
| 14 | `T-I18/T-I18-standalone.patch` | `106a489e4330db89fdee6eb25c1c020128d3df890aecdbb91a502f585d1ee1ed` | 已实测 check/apply=0 | T-I18 独立形态装配 |
| 15 | `T-L02/T-L02-security-md.patch` | `464c1d5f725920a4e35bac6a384278c3add07c080ede5e2e2eaa1b2b8fad0b29` | 已实测 check/apply=0 | T-L02 v5 历史时点：新增 `SECURITY.md`（历史 `0d22f0b1…` / 48851B；补丁 49230B）；历史快照（2026-12-22 前，9 成员基线）`SECURITY.md` = `da518a65…` / 53618B（8 成员含 `dao-migrate`），已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准 |
| 16 | `T-L01/T-L01-source-license-registry.patch` | `d94866e3f79edfa84ad9cb78ff59f703d73f43fc677643f5774707fa691b4950` | 已实测 check/apply=0 | 5 个新文件（NOTICE/两份 license/台账/registry 脚本）；43609B；NOTICE 明确 derived work |
| 17 | `T-L01/T-L01-manifest-headers.patch` | `da94aedffa0bb7932503b1d7564ce923464bd867c68fec52182cc4956f210ff5` | 已实测 check/apply=0 | 4 个 manifest 各 +2 行头（根/dao-core/dao-migrate/rust-toolchain）；1237B |

**基线链（5 成员）**：同表保留 1～6、15、16（略去 7～14、17；manifest 补充补丁含 `dao-migrate/Cargo.toml`，仅全特性链可应用）；实跑 `check/apply=0`（`evidence/clean-apply-no-ti14.log`），5 成员，`verify.sh` 默认 **167 passed / 1 ignored**（`evidence/verify-no-ti14.log`），all-features `license_policy` **36 包（5+31）/ 26 gathered**。 【外部历史】

```bash
# 全特性链复现（当前件）
WORK="$(mktemp -d /tmp/tl04-chain.XXXXXX)"
cd "$WORK" && git init -q
for rel in \
  T-I10/T-I10-workspace-skeleton.patch \
  T-I11/T-I11-sqlite-ledger.patch \
  T-I22/T-I22-ledger-lifecycle.patch \
  T-I12/T-I12-cold-index.patch \
  T-I16/T-I16-config-extensions.patch \
  T-L03/T-L03-ci-gate.patch \
  T-I14/T-I14-memory-core.patch \
  T-I15/T-I15-substrate-p2-forgetting.patch \
  T-I23/T-I23-vectors-embedding.patch \
  T-I24/T-I24-tools-registry.patch \
  T-I25/T-I25-mcp-tools.patch \
  T-I17/T-I17-sidecar-ipc.patch \
  T-I13/T-I13-migration.patch \
  T-I18/T-I18-standalone.patch \
  T-L02/T-L02-security-md.patch \
  T-L01/T-L01-source-license-registry.patch \
  T-L01/T-L01-manifest-headers.patch; do
  git apply --check "$DELIVERIES/$rel" || { echo "FAIL check $rel"; exit 1; }
  git apply "$DELIVERIES/$rel" || { echo "FAIL apply $rel"; exit 1; }
done
echo "CHAIN_APPLY=PASS"
```

### 1.3 T-B04 与新链位置（当前裁定）

- **T-B04 不进入最终发布链**。其许可证策略/脚本由 T-L03 v4 承接；T-L01 当前件仍按无 T-B04 的最终链生成。
- 实测 T-B04 两种插入顺序均失败（`evidence/chain-order-probes.log`）：先 T-B04 后 T-I16 在 `README.md:1` 失败；先 T-I16 后 T-B04 在 `README.md:16` 失败。 【外部历史】
- **扩展链位置**：T-L03 v4 之后依次 T-I14 → T-I15 → T-I23 → T-I24 → T-I25 → T-I17 → T-I13 → T-I18 → T-L02 → T-L01 主 → manifest。T-I23 当前件 `74e18c59…` 依赖 T-I15；不含 T-I15 时失败（`Cargo.lock:48` 等）；T-I13 新增 `dao-migrate` 成员，T-I18 依赖其公开库接口。任何改动此顺序都必须全链重跑。

### 1.4 当前实际验证结果（原始输出位置）

- 干净应用（全特性链）：`evidence/clean-apply.log`（`STRICT_CHAIN_EXIT=0`）。 【外部历史】
- 干净应用（基线链）：`evidence/clean-apply-no-ti14.log`（`BASE_NO_TI14_APPLY_EXIT=0`）。 【外部历史】
- `verify.sh`（全特性链）：`evidence/verify.log`（退出 0，`RESULT=ALL_PASS`）、`evidence/verify.exit`；**8 成员、519 passed / 1 ignored**；SPDX **187/187**；all-features **68/60/43**。 【外部历史】
- `verify.sh`（基线链）：`evidence/verify-no-ti14.log`、`evidence/verify-no-ti14.exit`；5 成员、167 passed / 1 ignored；SPDX 69/69；all-features 36/31/26。 【外部历史】
- 负向证明：`evidence/negative-proof.log`（退出 0，`RESULT=PASS`）、`evidence/negative-proof.exit`；含 optional-feature GPL exit 4 与 optional MIT exit 0。 【外部历史】
- 证据校验：`evidence/baseline-sha256.log`（所有 `SHA256SUMS.txt` 与当前补丁/SECURITY 哈希）。 【外部历史】

## 2. 门① 来源与许可（Gate L，未关闭不得判定通过发布门）

责任角色：来源/许可条目由 `dsh-backend`（T-L01/T-L02）维护，独立验证由 `dsh-test-engineer` 执行，治理复核由 `dsh-consistency-governor` 执行；用户保留最终批准权。

| ID | 检查内容 | 可复制命令（应用后工作树根目录，记 `REPO`） | 预期输出 / 退出码 | 证据路径 | 当前判定 |
|---|---|---|---|---|---|
| L1-01 | T-L01/T-L02 交付件与当前件完整 | `sha256sum -c "$DELIVERIES/T-L01/SHA256SUMS.txt"`（在 T-L01 目录）；T-L02 同法；`test -f T-L01-source-license-registry.patch && test -f T-L01-manifest-headers.patch` | 所有行 `OK`，exit 0 | `evidence/baseline-sha256.log`、`evidence/results.tsv` | **PASS** 【外部历史】 |
| L1-02 | `LICENSE` / `NOTICE` 落地 | `test -s LICENSE && test -s NOTICE`；`grep -F 'MIT License' LICENSE`；`grep -F 'Copyright (c) 2026 DSH-DAO' LICENSE`；`grep -Eqi 'DSH\|DeepSeek' NOTICE` | 各命令 exit 0；`NOTICE` 含 DSH/DeepSeek 来源 | `evidence/license-provenance-checks.log`、`verify.log` 内 `check-license-registry.py` | **PASS** 【外部历史】 |
| L1-03 | BSD-3 全文与版权行 | `test -s licenses/DSH-BSD-3-Clause.txt`；`grep -qiF 'Redistribution and use in source and binary forms' licenses/DSH-BSD-3-Clause.txt`；`grep -qiF 'Neither the name' ...`；`grep -qiF 'THIS SOFTWARE IS PROVIDED BY' ...`；`grep -qiF 'Copyright' ...` | 5 个文件/文本断言 exit 0；文件含 BSD-3 三条款与版权行 | `evidence/license-provenance-checks.log`；`evidence/license-registry.log` | **PASS** 【外部历史】 |
| L1-04 | MIT/BSD-3 两时点登记 + 两份许可全文 | `grep -F 'b67e81ac97647270b3002d78532baf3a5b68cbc3' docs/rust-rewrite/license-provenance.md`；`grep -F '2026-06-10' ...`；`grep -F 'c905c469' ...`；`grep -F '2026-08-13' ...`；`grep -qiF 'Permission is hereby granted, free of charge' licenses/DSH-MIT.txt` | 4 个时点/摘要断言 exit 0；MIT 全文与版权行存在；BSD-3 时点为 commit `b67e81ac…`（2026-06-10），MIT 切换 `c905c469…`（2026-08-13） | `evidence/license-provenance-checks.log`、`evidence/license-registry.log` | **PASS** 【外部历史】 |
| L1-05 | 派生声明与不主张官方背书 | `grep -Eqi 'derived\|based on\|派生\|衍生\|改编' NOTICE docs/rust-rewrite/license-provenance.md`；`grep -Eqi 'not.*endors\|不主张.*背书\|不代表.*官方\|not affiliated' NOTICE docs/rust-rewrite/license-provenance.md` | 两类断言 exit 0；`NOTICE` 明确 derived work，且不隶属/不主张官方背书 | `evidence/license-provenance-checks.log`、`evidence/verify.log` | **PASS** 【外部历史】 |
| L1-06 | 借鉴清单/版权头/依赖清单三处一致 | `python3 scripts/check-spdx-headers.py`；`python3 scripts/check-license-registry.py`；独立扫描 `.rs` 前 5 行含 SPDX+版权头、manifest 前 5 行含 `# SPDX`+版权头；`python3 scripts/check-license-policy.py` | T-L03 v4 头门禁全特性链 `scanned_files=187`、`spdx_header_files=OK (187/187)`（基线链 69/69）；registry `header_existence=reused scripts/check-spdx-headers.py exit=0`、`provenance_classification=own\|dsh_derived`、`dsh_derived_declarations=OK`、`RESULT=PASS`；独立扫描 `.rs` 180/180、manifest 10/10；全特性依赖 68 包 PASS | `evidence/license-registry.log`、`evidence/license-header-scan.log`、`evidence/license-policy.log`、`evidence/verify.log` | **PASS** 【外部历史】 |
| L1-07 | 无 GPL/AGPL/无许可证代码 | `python3 scripts/check-license-policy.py`；`bash scripts/test-license-policy.sh`；`cargo deny --all-features --log-level info check advisories bans licenses sources` | `RESULT=PASS` exit 0；7 个 copyleft 负向样例 + optional-feature GPL 负向均 `cargo deny` exit 4、脚本判定 exit 2；MIT 正对照与 optional MIT 正对照 exit 0；deny 四类全 `ok` | `evidence/license-policy.log`、`evidence/negative-proof.log`、`evidence/verify.log` | **PASS** 【外部历史】 |
| L1-08 | T-L02 `SECURITY.md`（明文/无静态加密/风险自担/自保建议） | `test -s SECURITY.md`；`sha256sum SECURITY.md`；`grep -Eqi '明文\|plaintext\|Plaintext' SECURITY.md`；`grep -Eqi '没有静态加密\|无静态加密\|not encrypted at rest' SECURITY.md`；`grep -Eqi '风险由使用者自行管理\|风险由使用者自行承担\|user.*responsib' SECURITY.md`；`grep -Eqi 'BitLocker\|LUKS\|FileVault\|umask\|0700\|0600' SECURITY.md` | 各断言 exit 0；历史快照（2026-12-22 前，9 成员基线）`SECURITY.md` SHA-256 `da518a65…` / 53618B（8 个成员 crate 根含 `dao-migrate`，已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准）；补丁 `464c1d5f…` 在当前链 `git apply --check` exit 0；历史 T-L02 v5 记录：`0d22f0b1…` / 48851B / 7 个 crate 根 / 159 处引用 bad=0（仅历史时点，引用行号以当前 `SECURITY.md` 为准） | `evidence/license-provenance-checks.log`、`evidence/clean-apply.log`、`evidence/verify.log` | **PASS** 【外部历史】 |

### 2.1 Gate L 补充说明与残余风险

1. **许可证清单与拒绝族仍待用户最终确认**：当前白名单精确 7 项 `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Zlib`、`Unicode-3.0`；拒绝族 `GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*`。T-L01 当前件仍输出 `license_allowlist_status=pending_user_final_confirmation`、`legal_approval=not_claimed`；本检查单不代替法律意见或用户批准。
2. **“无许可证”负向样例缺口**：`check-license-policy.py` 的包级代码路径会对缺 license 表达式的包报错，但 `test-license-policy.sh` 的负向样例只显式覆盖 7 个 copyleft 及 optional-feature GPL，没有单列“无 license 表达式”临时 crate 样例（T-L05 已记为低优先测试缺口）；不得据此宣称已独立实测“无许可证”负向样例。当前全特性链 68 包 / 基线链 36 包全量扫描均无缺失许可证。
3. **T-L01 上游依赖边界**：历史非官方 TS 包快照无 `pnpm-lock.yaml`，npm 传递依赖与 `vitest` 归属未逐项核验；其源提交 `f0218723…` 在公开仓库不可达，只按历史非官方 TS 包快照自述登记，未编造上游元数据（详见 `deliveries/T-L01/license-provenance.md` §5）。 【外部历史】
4. **SECURITY.md 覆盖与引用行号（历史快照，RES-01 关闭）**：当时（2026-12-22 前，9 成员基线）`SECURITY.md` 为 `da518a65255563e6e2bc04df3d344b29c144c5200c3201e57d974b97c6f42350` / 53618B，覆盖 8 个成员 crate 根（含 `dao-migrate`），已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准。引用行号以仓库当前 `SECURITY.md` 为准；历史 T-L02 v5 记录（`0d22f0b1…` / 48851B / 7 个 crate 根 / 159 处引用 `bad=0`）仅作历史时点保留，不再作为当前状态。
5. **最终冻结快照**：T-L03 v4（F-06）与 T-L01/T-L02 许可线终改已完成并冻结；本检查单哈希、脚本常量与证据均与文首“历史取件快照（当时）”一致，不再保留旧快照作为当前件。任何再改动需重新开冻结窗口并全链重跑。

## 3. 门② CI 门禁（Gate C，未关闭不得判定通过发布门）

责任角色：CI/门禁实现 `dsh-backend`（T-L03/T-L01），独立验证 `dsh-test-engineer`，治理复核 `dsh-consistency-governor`。

| ID | 检查内容 | 可复制命令 / 预期 | 证据路径 | 当前判定 |
|---|---|---|---|---|
| C2-01 | 工具链与审计工具版本 | `rustc --version` -> `rustc 1.100.1`；`cargo --version` -> `cargo 1.100.1`；`cargo deny --version` -> `cargo-deny 0.22.3`；`cargo audit --version` -> `cargo-audit 0.23.0`；`python3`、`gcc`、`make` 可用 | `evidence/env-versions.txt` | **PASS** 【外部历史】 |
| C2-02 | **基线链（5 成员）**干净应用（T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-L02→T-L01 主；manifest 补丁仅全链可应用） | 空目录逐补丁 `sha256sum` 核对 → `git apply --check` → `git apply`；任一步非零立即 FAIL | `evidence/clean-apply-no-ti14.log`（`BASE_NO_TI14_APPLY_EXIT=0`） | **PASS** 【外部历史】 |
| C2-03 | **全特性链（T-I14..T-I18，8 成员）** 干净应用（T-I10→T-I11→T-I22→T-I12→T-I16→T-L03 v4→T-I14→T-I15→T-I23→T-I24→T-I25→T-I17→T-I13→T-I18→T-L02→T-L01 主/补充） | 同上；任一步非零立即 FAIL | `evidence/clean-apply.log`（`STRICT_CHAIN_EXIT=0`） | **PASS** 【外部历史】 |
| C2-04 | `scripts/verify.sh` 实跑（**全特性链**） | `export DAO_SYNTHETIC_FIXTURES="$DELIVERIES/T-B02/rust-rewrite-synthetic/synthetic"`；`bash scripts/verify.sh` -> exit 0、`RESULT=ALL_PASS`；**8 成员 / suites=74 / 519 passed / 0 failed / 1 ignored**（all-features 静态推导 528 passed）；7 个 copyleft exit 4 + optional GPL exit 4/MIT exit 0；`check-spdx-headers.py` **187/187** | `evidence/verify.log`、`evidence/verify.exit`、`evidence/workspace-members-final.log` | **PASS** 【外部历史】 |
| C2-12 | `scripts/verify.sh` 实跑（**基线链**） | 同命令去掉 T-I14..T-I18 -> exit 0、`RESULT=ALL_PASS`；**5 成员 / 167 passed / 0 failed / 1 ignored**；含 `check-spdx-headers.py` **69/69** | `evidence/verify-no-ti14.log`、`evidence/verify-no-ti14.exit`、`evidence/workspace-members-no-ti14.log` | **PASS** 【外部历史】 |
| C2-05 | SPDX 白名单/拒绝族 + 动态头门禁 + **all-features 覆盖** | `python3 scripts/check-license-policy.py`（`graph_all_features=OK (true)`）-> exit 0；基线：`packages_checked=36 (workspace=5 external=31)`、`gathered_crates=26`；当前全特性：`packages_checked=68 (workspace=8 external=60)`、`external_packages=60`、`gathered_crates=43`；白名单精确 7 项、`licenses_exceptions_empty=OK`、`licenses_deny_key_absent=OK`、`all_package_licenses_allowed=OK`、`RESULT=PASS` | `evidence/license-policy.log`、`evidence/license-policy.exit`、`evidence/verify.log`、`evidence/verify-no-ti14.log` | **PASS** 【外部历史】 |
| C2-06 | **全特性负向证明**必须真实失败 + 正对照 | `bash scripts/test-license-policy.sh` -> exit 0；`cargo_deny_positive_exit=0`、`licenses ok`；7 个 `cargo_deny_reject_exit=4`；**optional-feature GPL：`cargo_deny_optional_reject_exit=4`**；**optional MIT 正对照：`cargo_deny_optional_positive_exit=0`**；脚本判定 `RESULT=REJECT`/`check_license_policy_reject_exit=2`；`RESULT=PASS` | `evidence/negative-proof.log`、`evidence/negative-proof.exit`、`evidence/verify.log` | **PASS** 【外部历史】 |
| C2-07 | `cargo-deny` 四类 + `cargo-audit`（全特性） | `cargo deny --all-features --log-level info check advisories bans licenses sources`；去除 ANSI 后核对 `advisories ok: / bans ok: / licenses ok: / sources ok:`；`cargo audit` 扫描 `Cargo.lock` **68 个依赖（全特性）/ 36 个（基线）**且 exit 0 | `evidence/verify.log`、`evidence/verify.plain.log`、`evidence/verify-no-ti14.log` | **PASS** 【外部历史】 |
| C2-08 | CI workflow 接线 | `grep` `.github/workflows/ci.yml` 必须含 `cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`、`python3 scripts/check-deps.py`、`bash scripts/check-unsafe.sh`、**`python3 scripts/check-spdx-headers.py`**、`python3 scripts/check-license-policy.py`、`bash scripts/test-license-policy.sh`、**`cargo deny --all-features --log-level info check advisories bans licenses sources`**、`cargo audit` | `evidence/ci-wiring.log` | **PASS** 【外部历史】 |
| C2-11 | 发布审计分工：CI 跑头门禁；发布脚本执行 provenance 分类 | `python3 scripts/check-license-registry.py`（存在则跑，缺失即 FAIL）-> exit 0、`header_existence=reused scripts/check-spdx-headers.py exit=0`、`provenance_classification=own\|dsh_derived`、`dsh_derived_declarations=OK`、`RESULT=PASS` | `evidence/license-registry.log`、`evidence/results.tsv` | **PASS** 【外部历史】 |
| C2-09 | 托管 GitHub Actions 实跑 | 取证 run `50618365638`（`main` `6be4456`）托管 CI **success**；记录 run、commit、全部 job 绿与原始日志（运行日志/导出日志外置归档，不写入仓库） | `evidence/user/hosted-ci/result.txt`（需 `HOSTED_CI_RESULT=PASS`；外部归档） | **PASS（托管 CI success；证据外置归档）** 【外部历史】 |
| C2-10 | 泄露/构建产物检查 | 对干净应用树与 T-L04 扫描：无 `.env*`、`target/`、`.o/.a/.so/.dll/.dylib/.exe/.pdb/.rlib/.rmeta`；无私有密钥/常见令牌模式；无个人数据 | `evidence/leak-check.log`（`forbidden_files=0 forbidden_dirs=0 secret_pattern_hits=0`） | **PASS** 【外部历史】 |

### 3.1 Gate C 关键解释

- **`verify.sh` 与测试按链范围标注**：基线链（5 成员）退出 0，**167 passed / 0 failed / 1 ignored**，SPDX 69/69，all-features 36（5+31）/26 gathered，audit 36；全特性链（8 成员）退出 0，**519 passed / 0 failed / 1 ignored（74 suites；取证 run `50618365638`，main `6be4456`）**，all-features 静态推导 **528 passed / 0 failed / 1 ignored（74 suites）**，SPDX 187/187，all-features 68（8+60）/43 gathered，audit 68。Windows x64 侧须另行实测。
- **C2-05/C2-06 全特性口径**：基线链 **36 包（31 外部、26 gathered）**；当前全特性链（T-I14..T-I18）**68 包（8 工作区 + 60 外部、43 gathered）**；T-I13 新增 `dao-migrate` 成员使工作区 7→8、包数 67→68、gathered 42→43；外部包仍为 60，全部通过许可白名单。可选 feature 路径与 optional GPL exit 4 / optional MIT exit 0 已实测。
- **C2-11 口径（已按用户裁定）**：**CI 运行 `check-spdx-headers.py` 强制 SPDX/版权头门禁**（T-L03 v4 已接入 `.github/workflows/ci.yml` 与 `verify.sh`）；**provenance 分类（`own`/`dsh_derived` 与派生声明核验）由发布脚本 `release-check.sh` 执行 `check-license-registry.py`**（存在则跑、缺失即 FAIL）；证据见 `evidence/license-registry.log`。 【外部历史】
- **C2-09 已 refresh**：取证 GitHub Actions run `50618365638`（`main` `6be4456`）托管 CI **success/PASS**；运行日志与导出日志按 G18-09 外置归档，不写入仓库。本轮不做发布判定、不要求签字。
- **泄露检查范围**：`evidence/leak-check.log` 扫描应用树与 T-L04；`target/` 由验证构建产生且位于临时目录，不进入交付。CI 目前未运行独立泄露脚本；发布前必须保留本地/手工泄露检查证据。 【外部历史】
- **T-L03 v4 非目标图边界**：`cargo deny --all-features` 目标图覆盖 Linux x64 + Windows x64 MSVC；其余外部包由 `check-license-policy.py` 基于 `cargo metadata` 全量判定（全特性 68 包 / 基线 36 包）并已通过；wasm32 链仍不在 deny 目标图（T-L03 已披露）。

## 4. 门③ 用户实测（Gate U，仅列步骤；当前全部未实测）

> **不得声称 Windows、真实旧数据迁移或 DSH 宿主集成已通过。** 当前 Linux 沙箱没有 Windows、真实旧数据与完整 DSH 宿主集成交付；以下只给可复执行步骤与证据归档要求。任何用户实测证据必须由用户本机产生并归档；本检查单不预填通过。

### 4.1 U3-01 Windows x64 本地构建与 `cargo test`（按 T-B05）

- 参考：`docs/deliveries/T-B05/windows-build-test-checklist.md`（**未在 Windows 执行过**；其 `P-04`/B-05 仍按 T-B04/T-I11 旧链书写，执行时必须改用本检查单 §1.2 当前链，含 T-I12/T-I14/T-I15/T-I23/T-I24/T-I25/T-I17/T-I13/T-I18/T-L03 v4/T-L02/T-L01，且 `cargo deny --all-features --log-level info check advisories bans licenses sources`）。
- 必做阶段：E-01～E-07（OS/工具链/MSVC/Git/行尾/Python/审计工具/长路径）→ P-01～P-05（按 §1.2 逐补丁哈希+`--check`+apply）→ B-01～B-07 → W-01～W-07（路径/大小写/长路径/锁/WAL/保留名等）。
- 关键命令示例（PowerShell，路径按本机替换）：

```powershell
rustc --version                         # 预期 rustc 1.100.1
cargo --version                         # 预期 cargo 1.100.1
cargo check --workspace --all-targets --locked   # 预期 exit 0
cargo test --workspace --locked                  # 预期 exit 0，failed=0
# 全特性链（T-I14..T-I18）：8 成员 / 519 passed / 1 ignored；基线链：5 成员 / 167 passed / 1 ignored
python scripts/check-deps.py --target x86_64-pc-windows-msvc
& 'C:\Program Files\Git\bin\bash.exe' scripts/check-unsafe.sh
python scripts/check-spdx-headers.py
python scripts/check-license-policy.py
& 'C:\Program Files\Git\bin\bash.exe' scripts/test-license-policy.sh
cargo deny --all-features --log-level info check advisories bans licenses sources
cargo audit
python scripts/check-license-registry.py
```

- 预期：B-01～B-07 均按 T-B05 判定为 pass（任何 fail/blocked/not run 不得写 pass）；W-01～W-07 按 T-B05 逐项回填，`results.tsv` 完整；`DAO_SYNTHETIC_FIXTURES` 指向 T-B02 合成夹具目录。未执行项写 `not run`/`blocked`，附原始错误。
- 证据归档：`deliveries/T-L04/evidence/user/windows/results.tsv`、全部 `.log/.exit`、`result.txt`（仅在全部要求通过后写 `WINDOWS_RESULT=PASS`）。 【外部历史】
- 责任角色：用户执行并签字；`dsh-test-engineer` 负责证据复核/归档（T-V30）。当前 **NOT_RUN**。

### 4.2 U3-02 真实旧数据夹具到位后的迁移/等价复跑（当前 L2-受限）

- 当前只有 T-B02 合成夹具：`deliveries/T-B02/rust-rewrite-synthetic/synthetic/`（95 个文件），真实旧数据夹具未提供；T-I13 迁移工具与 T-I14 记忆核心当前件虽已交付，但**真实旧数据夹具/旧存储布局仍缺失**。**当前所有涉及真实旧数据的迁移/等价结论均标 L2-受限，不得据此宣称真实迁移通过。** 【外部历史】
- 真实夹具到位后的步骤（按 T-B02 `fixtures-manifest.md` §7，真实与合成分离，不覆盖合成目录）：
  1. 将脱敏后的真实旧数据放入预留目录 `fixtures/rust-rewrite-real/`（保留类别子目录，不写入合成目录）；在真实 `index.json` 记录 `source=real`、来源/日期/脱敏说明。 【外部历史】
  2. 生成独立清单：`cd fixtures/rust-rewrite-real && find . -type f ! -name manifest.sha256 -print0 | sort -z | xargs -0 sha256sum > manifest.sha256`。 【外部历史】
  3. 按 T-I13/T-I14 当前件约定，以真实目录优先、合成目录仅对照，执行迁移/等价复跑（不得静默混用）；保留迁移前后快照、逐项等价对比、错误码/回滚结果。
  4. 证据归档：`deliveries/T-L04/evidence/user/real-fixtures/` + `result.txt`（仅在真实迁移/等价复跑通过后写 `REAL_FIXTURES_RESULT=PASS`）。 【外部历史】
- 责任角色：用户提供真实数据与验收；后端（T-I13/T-I14）执行迁移；测试工程师独立复核。当前 **L2（受限）**。

### 4.3 U3-03 DSH 宿主集成实测

- 当前链已含 T-I17 sidecar IPC 与 T-I18 独立形态装配，但真实 DSH 宿主集成/插件接线仍未实测（T-I19/T-I20 等宿主适配不在本发布链），因此当前为 **NOT_RUN**，不得声称 DSH 宿主集成可用。
- DSH 基线（T-B03 已核实）：官方最新 git `master` = `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`；宿主 `package.json` 要求 Node `^24.22.3 || >=26.13.1`、`pnpm@11.28.5`。执行前先记录宿主版本与 commit。
- 最低步骤（待宿主适配交付后）：
  1. 在隔离环境取官方最新并校验 `git rev-parse HEAD` 与 `node --version`、`pnpm --version`；记录宿主依赖安装日志。
  2. 按 T-I17/T-I19/T-I20 交付说明构建/安装插件或 sidecar，启用 DAO 插件；记录版本/commit 与安装命令退出码。
  3. 在真实宿主中验证 6 个 MCP 工具（`search/get/object/facets/remember/forget`）、12 个模型工具、scope 隔离、账本落盘/重启恢复；保存宿主日志、工具调用输入/输出摘要与错误场景。
  4. 证据归档：`deliveries/T-L04/evidence/user/dsh-host/` + `result.txt`（仅全部通过后写 `DSH_HOST_RESULT=PASS`）。 【外部历史】
- 责任角色：用户/宿主集成负责人执行；`dsh-test-engineer` 独立复核。当前 **NOT_RUN**。

## 5. 文档一致性门（Gate D，T-L05-02 并入）

责任角色：文档归属任务的实现角色修改；`dsh-consistency-governor` 只发现不修复；`dsh-eng-manager` 负责跨文档转派与 `docs/` 镜像同步；`dsh-test-engineer`/T-VL01 独立复核。**本任务不修改他人交付物**，只列清单与转派建议。

统一口径：**术语按 `docs/rust-rewrite/dsh-official-baseline.md`（2026-12-20 官方基线修正）**：9 包整体称「历史非官方 TS 包快照」（需要数量时「历史非官方 TS 包快照（9 个 TS 包）」），单包称「历史非官方 TS 包 `<pkg>`」，压缩包称「历史非官方 TS 包快照压缩包」；官方 DSH 无 memory/vector 一等 TS 包（npm `@deepseek-ai/dsh-memory`、`dsh-vector` 404；检索用 SQLite FTS5），记忆/向量按现有 Rust 基线自证，后续 T-I19/T-I20/T-I21 的参照面按官方 UI/MCP 排期。**交付路径 `deliveries/<任务>/`**。T-L05-R2 明确冻结件不因术语重卷，但发布门禁仍须闭合。 【外部历史】

### 5.1 可复制自检命令

> **历史口径说明**：以下 2a/2b 的 D4-01 旧术语扫描规则说明保留为历史外部脚本/历史取证原文；**历史口径已按 2026-12-20 官方基线修正调整**，其旧术语设定不再作为现行规范，现行术语与官方事实以 `docs/rust-rewrite/dsh-official-baseline.md` 为准。
>
> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
DELIVERIES=/path/to/rust-rewrite/deliveries
DOCS=/path/to/rust-rewrite/docs

# 1) 一键文档一致性扫描（硬性术语/路径 + advisory 可读性）
bash deliveries/T-L04/scripts/check-doc-consistency.sh \
  --deliveries "$DELIVERIES" --docs "$DOCS"
echo "exit=$?"

# 2) 等价的 grep 快速自检（只读；排除 evidence/T-L04/T-L05/任务卡 rev2）
# 2a. 规范术语硬性异名
grep -RInP --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  '交接包|9[[:space:]]*个[[:space:]]*DAO[[:space:]]*包|9[[:space:]]*个[[:space:]]*包|9[[:space:]]*包|DAO[[:space:]]*包' \
  "$DELIVERIES" "$DOCS"

# 2b. “9 个 TS …”非规范写法（规范写法为 9 个 TS 参照包（参照本体））
grep -RInP --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  '9[[:space:]]*个[[:space:]]*TS[[:space:]]*参照包(?!（参照本体）)|9[[:space:]]*个[[:space:]]*(DAO[[:space:]]*)?TS[[:space:]]*包|9[[:space:]]*个[[:space:]]*TypeScript' \
  "$DELIVERIES" "$DOCS"

# 2c. 交付路径口径：应只使用 deliveries/<任务>/，禁止内部绝对路径与错误根目录
grep -RInP --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  '<历史工作区>|deliverables/|(^|[^[:alnum:]_$])delivery/' \
  "$DELIVERIES" "$DOCS"

# 3) 命名与映射表核对（DSH-DAO；无 AIDao）— D4-05
grep -RInE --include='*.md' --exclude-dir=evidence --exclude-dir=T-L04 --exclude-dir=T-L05 \
  'AIDao|AIxue/AIDao|移植交接包' "$DELIVERIES" "$DOCS"
# 预期：0 命中；T-C01 §1 的 9 个 TS 参照包映射表 9 行见 evidence/naming-mapping-check.log

# 4) 旧仓库名残留 — D4-04（全仓应用树 + deliveries + docs；排除 T-L04 规则定义、evidence 与 AIxue/AIDao）
grep -RInE --exclude-dir=.git --exclude-dir=target --exclude-dir=evidence --exclude-dir=T-L04 \
  'AIxue/DSH-DAO-memory|DSH-DAO-memory' "$DELIVERIES" "$DOCS" "$WORK_TREE"
# 预期 0 命中；AIxue/AIDao 为另一独立仓库，不匹配上述模式；当前实测仅 T-L05 2 命中
# 完整扫描输出见 evidence/old-repo-name-check.log
```

> 【外部历史】以下 §5.2～§5.4 为历史外部 `check-doc-consistency.sh` 扫描快照（脚本/日志按 G18-09 不纳管）；T-G18R 未在仓库内重新运行外部脚本，仓库内术语/路径重扫结果见 `docs/deliveries/T-G18R/T-G18R-fix-report.md`。
>
> **历史口径已按 2026-12-20 官方基线修正调整**：D4-01 的规范术语旧口径与历史扫描数字仅作历史取证记录保留；现行术语/官方事实见 `docs/rust-rewrite/dsh-official-baseline.md`。

### 5.2 当前扫描结果与处置

| ID | 检查内容 | 预期 | 当前结果 / 证据 | 判定 |
|---|---|---|---|---|
| D4-01 | 术语硬性统一（历史口径；已按 2026-12-20 官方基线修正调整） | 硬性命中 0；exit 0 | 原始命中 **274 行**（ts phrase 4 + legacy alias 270；去重唯一行 271），38 个 Markdown 文件；见 `evidence/docs-consistency.log`，贡献见 §5.4 | **FAIL** 【外部历史】 |
| D4-02 | 路径统一 `deliveries/<任务>/` | 硬性命中 0；exit 1 为失败 | **119 行**（22 文件；见 `evidence/docs-consistency.log`，贡献见 §5.4）；Windows staging `C:\dao-rust\delivery` 1 处记例外 | **FAIL** 【外部历史】 |
| D4-03 | T-L05-R2-03 可读性（重复/缺空格） | 仅 advisory；不单独阻断 | 86 处（4 个 docs 文件）；见同日志 | **INFO** |
| D4-04 | **旧仓库名残留**：`AIxue/DSH-DAO-memory` / 裸 `DSH-DAO-memory` 全仓扫描 | 全仓命中 0；命中即 FAIL | **2 命中**：`docs/deliveries/T-L05/naming-consistency-report.md:245`、`deliveries/T-L05/T-L05-naming-consistency-report.patch:251`（均为旧名）；`AIxue/AIDao` 为另一独立仓库，明确排除不匹配；见 `evidence/old-repo-name-check.log` | **FAIL** 【外部历史】 |
| D4-05 | DSH-DAO 命名 / 无 AIDao / TS 映射表 | AIDao 0 命中；映射 9/9 行 | 命中 0；`ts_mapping_rows=9`；见 `evidence/naming-mapping-check.log` | **PASS** 【外部历史】 |

### 5.3 已知未收口文件清单与转派建议（只列清单，不改他人交付物）

**术语异名（D4-01，原始 274 行 / 唯一 271 行；文件按命中行数）：**

| 文件（相对 `rust-rewrite/`） | 命中行 | 归属/转派建议 |
|---|---:|---|
| `docs/deliveries/T-C01/contract-baseline.md` 与 `docs/deliveries/T-C01/contract-baseline.md`（镜像） | 38 + 38 | T-C01（dsh-backend）改交付文档；`docs/` 镜像由 dsh-eng-manager/文档维护角色同步 |
| `docs/deliveries/T-B03/dsh-baseline-recheck.md` 与 `docs/deliveries/T-B03/dsh-baseline-recheck.md`（镜像） | 36 + 36 | T-B03（后端/验证）改交付文档；经理同步镜像 |
| `docs/deliveries/T-I16/config-extensions.md` | 28 | T-I16（后端）后续文档同步；不要求冻结补丁重卷 |
| `docs/deliveries/T-B01/env-baseline.md` | 15 | T-B01（后端）历史文档清理或加历史横幅 |
| `deliveries/T-L01/license-provenance.md` | 14 legacy + 4 TS phrase = 18 原始（去重 15） | T-L01（后端）统一为规范术语；同步修正“交接包/9 包”等旧称 【外部历史】 |
| `docs/deliveries/T-I22/ledger-lifecycle.md` | 13 | T-I22（后端）后续修订顺带清理 |
| `docs/deliveries/T-B02/fixtures-manifest.md` | 9 | T-B02（后端）改交付文档；历史证据日志可保留 |
| `docs/deliveries/T-I11/ledger-format.md` | 7 | T-I11（后端）后续清理 |
| `docs/deliveries/T-C02/ui-contract-baseline.md` | 5 | T-C02（前端）清理术语/形态名 |
| `docs/deliveries/T-B04/workspace-skeleton.md`、`T-I11/workspace-skeleton.md`、`T-L03/workspace-skeleton.md` | 各 3 | 各归属角色后续同步；冻结件不重卷 |
| `deliveries/T-I12/cold-index.md` | 3 | T-I12（后端）清理 【外部历史】 |
| `deliveries/T-I23/vectors-embedding.md` | 4 | T-I23（后端）后续统一术语 【外部历史】 |
| `docs/deliveries/T-I25/mcp-tools.md` | 3 | T-I25（后端）后续统一术语 |
| `deliveries/T-I24/tools-registry.md` | 2 | T-I24（后端）后续统一术语 【外部历史】 |
| `deliveries/T-I17/sidecar-ipc.md`、`T-I18/standalone.md` | 各 1 | T-I17/T-I18（后端）后续统一术语 【外部历史】 |
| `docs/deliveries/T-V23/T-V23-vectors-verify.md` | 3 | T-V23 验证报告；由验证负责人/经理同步术语 |
| `deliveries/T-I15/substrate-p2-forgetting.md` | 2 | T-I15（后端）后续统一术语 【外部历史】 |
| `deliveries/T-I13/migration.md`、`T-I14/memory-core.md` | 各 1 | 新到交付文档；由 T-I13/T-I14（后端）后续统一术语 【外部历史】 |
| `docs/dao-rust-intent-clarification-2026-12-19.md` | 1 | dsh-eng-manager 清理 【外部历史】 |

**路径口径（D4-02，119 行 / 22 文件）：** 主要是文档内嵌历史共享盘/本地沙箱绝对路径（已占位 `<历史工作区>/...`）（不是 `deliveries/<任务>/` 相对口径）；集中文件： 【外部历史】

| 文件 | 命中行 | 建议 |
|---|---:|---|
| `docs/deliveries/T-B01/env-baseline.md` | 27 | 历史环境记录保留原始日志，文档正文改占位符/相对路径 |
| `docs/deliveries/T-B04/workspace-skeleton.md` | 11 | `DELIVERY=<历史工作区>/...` 改 `DELIVERIES=<deliveries 根>` 或相对路径 |
| `docs/deliveries/T-I11/workspace-skeleton.md` / `ledger-format.md` | 10 / 5 | 同上；命令示例用占位符 |
| `deliveries/T-L03/workspace-skeleton.md` / `report.md` | 9 / 4 | T-L03 后续文档同步；不要求重卷冻结补丁 【外部历史】 |
| `docs/deliveries/T-V16R/T-V16R-config-extensions-reverify.md` | 7 | 验证报告本地路径保留原始证据说明，正文改占位符 |
| `docs/deliveries/T-V13/T-V13-migration-verify.md` | 1 | T-V13 验证报告本地路径改占位符或注明仅本机证据 |
| `docs/deliveries/T-V23/T-V23-vectors-verify.md` | 3 | T-V23 验证报告本地路径改占位符或注明仅本机证据 |
| `docs/deliveries/T-B02/fixtures-manifest.md` / `T-I12/cold-index.md` | 5 / 5 | 示例输出路径改占位符 |
| `docs/deliveries/T-I22/ledger-lifecycle.md` | 4 | 命令示例改 `DELIVERIES` 占位符 |
| `docs/deliveries/T-C01/contract-baseline.md` 与 `docs/deliveries/T-C01/contract-baseline.md` | 3 + 3 | 同步清理脚本示例路径 |
| `deliveries/T-I14/memory-core.md` | 3 | T-I14（后端）命令示例改占位符 【外部历史】 |
| `deliveries/T-I15/substrate-p2-forgetting.md` | 3 | T-I15（后端）命令示例改占位符 【外部历史】 |
| `deliveries/T-I23/vectors-embedding.md` | 3 | T-I23（后端）命令示例改占位符 【外部历史】 |
| `docs/deliveries/T-I25/mcp-tools.md` | 6 | T-I25（后端）命令示例改占位符 |
| `deliveries/T-I24/tools-registry.md` | 3 | T-I24（后端）命令示例改占位符 【外部历史】 |
| `deliveries/T-I17/sidecar-ipc.md` | 1 | T-I17（后端）命令示例改占位符 【外部历史】 |
| `docs/deliveries/T-L02/T-L02-security-report.md` | 3 | 报告内本地路径改占位符或注明仅本机证据 |
| `docs/dao-rust-intent-clarification-2026-12-19.md` | 1 | 经理清理 【外部历史】 |

### 5.4 当前 live 文档计数 (274/119) 与新增文档贡献

- 本检查单在当前 live 共享盘独立复跑（**38 个 Markdown 文件**）：术语原始命中 **274 行**（ts phrase 4 + legacy alias 270；去重唯一行 271），路径命中 **119 行**，advisory 86 行。
- **本轮 T-I13..T-I18 新增文档贡献**（相对 267/109）：
  - `T-I24/tools-registry.md`：**+2 术语、+3 路径**；
  - `T-I25/mcp-tools.md`：**+3 术语、+6 路径**；
  - `T-I17/sidecar-ipc.md`：**+1 术语、+1 路径**；
  - `T-I18/standalone.md`：**+1 术语、+0 路径**；
  - 合计：**+7 术语、+10 路径**（267→274；109→119）。
- **历史新增文档贡献保留**：T-I13/T-I15/T-I23 合计 **+7 术语、+7 路径**；T-I14 +1/+3；T-V13 +1 路径；T-V23 +3/+3；T-L03 v4 文档净减 2 路径。
- **D4-04 旧仓库名残留（历史时点记录）**：T-L04 冻结时（历史时点）扫描 444 个文本文件命中 **2 处**，均在 `docs/deliveries/T-L05/`（报告 `.md` 与补丁 `.patch` 各 1）；`AIxue/AIDao` 为另一独立仓库、明确排除，不匹配旧名模式。**当前 tracked 仓库有效旧仓库名残留 0**（T-L05 报告 `:245` 现为术语映射行不含旧名；`T-L05-*.patch` 按 G18-09 外置不在仓库；旧名仅余 T-L04 规则/作废声明与 T-G18 快照）；历史 D4-04 FAIL 仅作历史时点存档，不构成当前判定。 【外部历史】
- 结论：D4-01/D4-02/D4-04 **FAIL**；D4-03 advisory 86；D4-05 **PASS**；文档未收口项已列清并转派对应 Owner。

**可读性 advisory（D4-03，86 处）：** `docs/dao-rust-task-graph-routing-2026-12-19.md` 41、`docs/dao-rust-intent-clarification-2026-12-19.md` 35、`docs/dao-rust-proposal-2026-12-19.md` 6、`docs/dao-rust-adjudication-t-c02-2026-12-20.md` 4；系机械替换后的重复/缺空格（如“以 9 个…所记录的 9 个…”），由 dsh-eng-manager/文档维护角色在发布前做可读性清理。 【外部历史】

**路径例外：** `docs/deliveries/T-B05/windows-build-test-checklist.md` 的 `C:\dao-rust\delivery` 是 Windows 本机 staging 拷贝根（1 处，脚本记 exception）；建议 T-B05 Owner 在该节注明 `$DELIVERY` 对应 `deliveries/` 根，不作为硬失败。 【外部历史】

**冻结件处理约定：** T-L05-R2 明确不因术语统一要求他人重卷已冻结补丁。因此上述清单作为历史发布前门禁跟踪记录：由 dsh-eng-manager 转派各归属角色，在后续文档同步时完成文档层清理（本轮不做发布判定）；不修改他人交付物，不在本任务中代改。

## 6. 历史签字项（S5；本轮不要求签字）

> 按 2026-12-20 用户裁定（G18-13），本轮不做发布判定、不要求签字；下表为历史签字项记录，签字表 `USER-SIGNOFF.tsv` 按 G18-09 不纳管（外置留档）。 【外部历史】

| ID | 历史必须签字的内容 | 用户需提供的证据（历史） | 当前状态 |
|---|---|---|---|
| S5-01 | **许可证清单与拒绝族**：7 项白名单 `MIT`/`Apache-2.0`/`BSD-2-Clause`/`BSD-3-Clause`/`ISC`/`Zlib`/`Unicode-3.0`；拒绝 copyleft（`GPL-*`/`LGPL-*`/`AGPL-*`/`SSPL-*`/`EUPL-*`/`MPL-*`/`EPL-*`）；确认 T-L01 来源/BSD-3 两时点/派生与不主张背书登记（不构成法律意见） | `USER-SIGNOFF.tsv` 中 `license_list` 行 `approved` + 日期/签名；可附审阅版本哈希（外部归档） | **本轮不要求签字（历史 PENDING）** 【外部历史】 |
| S5-02 | **Windows x64 实测通过**：按 T-B05 与 §4.1 在当前权威链执行；附 `results.tsv`、日志与退出码；任何 fail/blocked/not run 不得签署为通过 | `USER-SIGNOFF.tsv` 中 `windows_x64` 行 `approved` + Windows 证据目录/结果哈希（外部归档） | **本轮不要求签字（历史 PENDING）** 【外部历史】 |
| S5-03 | **仓库可见性/公开时点与方式**：仓库可见性切换、release/tag/commit、通知与记录人（历史时点留白待定；仓库已于 2026-12-21 起公开，D-2026-12-21-01） | `USER-SIGNOFF.tsv` 中 `release_time` 行 `approved` + 日期/签名（历史记录） | **历史项：仓库已公开（2026-12-21 起）；本轮不要求签字** 【外部历史】 |
| S5-04 | **L2-受限与风险披露接受**：真实旧数据夹具缺失、DSH 宿主集成未测、Windows 未测、文档门历史未闭合等风险由用户知悉（历史记录） | `USER-SIGNOFF.tsv` 中 `risk_disclosure` 行 `approved` + 说明（外部归档） | **本轮不要求签字（历史 PENDING）** 【外部历史】 |

签字表模板（历史外部文件 `USER-SIGNOFF.tsv` 按 G18-09 不纳管、外置留档；脚本读取该文件；无序言/未签字不得通过历史门禁）： 【外部历史】

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```tsv
item	status	date	signature	note
license_list	approved	YYYY-MM-DD	<user>	确认白名单与拒绝族、T-L01 来源登记（非法律意见）
windows_x64	approved	YYYY-MM-DD	<user>	附 evidence/user/windows/ 证据
release_time	approved	YYYY-MM-DD	<user>	仓库可见性/公开时点与方式（待定）
risk_disclosure	approved	YYYY-MM-DD	<user>	已阅读 L2-受限/未实测/残余风险
```

**本轮（T-G18R）不要求签字、不做发布判定；历史 `USER-SIGNOFF.tsv` 与 S5-01～S5-04 记录按 G18-09 外置留档（历史 PENDING），不纳入仓库。未来若用户决定变更仓库可见性或发布时点，由用户另行决定。** 【外部历史】

## 7. 仓库可见性变更预案与回滚（仅预案；历史快照；仓库已于 2026-12-21 起公开；本轮不执行）

> 历史时点为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01）。以下仅为历史预案参考，本轮不执行、不做发布判定、不要求签字。

### 7.1 仓库可见性变更预案（仅预案，本轮不执行）

1. **变更前快照（仅预案）**：由用户确认变更时点与方式；记录目标 commit、tag、分支/工作树、外部 `FILES.tsv`/`SHA256SUMS.txt` 与各补丁哈希；在功能分支/工作树完成，不直接改根仓库。
2. **外部复核（仅预案）**：在干净目录按外部归档脚本与 §1.2 历史链复核（外部证据）→ `verify.sh` / `test-license-policy.sh` / `check-license-registry.py` exit 0 → 泄露/构建产物检查通过 → 文档一致性检查通过；复核所有外部证据哈希与日期/责任人。
3. **可见性切换（仅预案）**：若用户未来明确决定变更仓库可见性，由用户执行；确认分支/tag 指向已验证提交；不得包含未验证分支/临时日志/密钥。
4. **变更后复核（仅预案）**：在干净环境重新获取仓库；按外部发布流程复核依赖/测试/许可证/冒烟检查；确认无私有路径/凭据/构建产物；记录复核时间与责任人。
5. **通知与归档（仅预案）**：向用户/团队通知变更结果；归档最终外部证据与签字表（如适用）；保留可见性变更记录。

**预期（仅预案）**：每一步命令 exit 0 且日志/证据归档；任何一步不通过即停止，不改可见性。

### 7.2 回滚步骤（预案；触发即执行，责任人：dsh-eng-manager + 用户）

- **触发条件**：发现许可证/派生声明缺失或冲突；泄露密钥/个人数据/未脱敏日志；CI 门禁或负向证明失效；Windows/真实数据/宿主实测失败或严重回归；仓库可见性变更内容与已验证 commit 不一致。
- **动作**：① 将仓库/发布产物恢复为私有并下线相关发布产物；② 撤回对外产物并保留审计记录；③ 若疑泄露，立即轮换相关凭据/令牌并检查访问日志；④ 恢复到上一个已验证版本（revert/tag）；⑤ 在干净目录复验许可证/CI/泄露/构建测试；⑥ 记录事件、原因、影响范围、修复任务与复验结果。
- **验收**：恢复私有状态、旧版本复验通过、用户确认后方可重新评估后续流程；未复验前不得再次变更可见性。

## 8. 未实测项、L2-受限与残余风险清单（不夸大）

| 类别 | 项目 | 当前状态/证据 |
|---|---|---|
| 历史外部记录（不纳管） | 文档术语 274 行（唯一 271；D4-01，历史口径已按 2026-12-20 官方基线修正调整）、路径 119 行（D4-02）历史快照 | `evidence/docs-consistency.log`；T-G18R 已处理，见 T-G18R 修复报告 【外部历史】 |
| 历史外部记录（不纳管） | D4-04 旧仓库名残留历史记录：`docs/deliveries/T-L05/naming-consistency-report.md:245`、`T-L05-naming-consistency-report.patch:251`（历史快照；补丁不在仓库） | `evidence/old-repo-name-check.log`；T-L05 R4.1 已按 T-G18R 标注历史快照；`AIxue/AIDao` 为另一独立仓库，已排除 【外部历史】 |
| 已 refresh | 托管 GitHub Actions 实跑（C2-09） | **PASS（托管 CI success）**；取证 run `50618365638`（main `6be4456`）；证据外置归档，不写入仓库 |
| 未执行 | Windows x64 本地构建/`cargo test`/W 系列（U3-01） | **NOT_RUN**；仅列 T-B05 步骤；全特性链期望 8 成员 / 519 passed / 1 ignored |
| 未执行 | DSH 宿主集成（U3-03） | **NOT_RUN**；当前链含 T-I17/T-I18，但真实宿主集成/插件接线未实测（T-I19/T-I20 等不在本链） |
| L2-受限 | 真实旧数据迁移/等价复跑（U3-02） | **L2-受限**；仅有 T-B02 合成夹具；T-I13 迁移工具与 T-I14 记忆核心当前件已交付，但真实夹具/旧存储布局缺失 |
| 历史签字项 | 许可证清单、Windows 实测、可见性/公开时点、风险披露（S5-01～S5-04） | **本轮不要求签字（历史 PENDING；外置留档）** |
| 链序 | 全特性链 T-L03 v4 → T-I14 → T-I15 → T-I23 → T-I24 → T-I25 → T-I17 → T-I13 → T-I18 → T-L02 → T-L01 主/manifest 全部 apply=0（8 成员 / 519 passed / 1 ignored）；T-I23 不含 T-I15 失败；T-I14 放 T-I16 前失败 | `evidence/clean-apply.log`、`evidence/verify.log`、`evidence/chain-order-probes.log` 【外部历史】 |
| 链序 | T-B04 与 T-I16 双向 README 冲突；不进入当前发布链 | `evidence/chain-order-probes.log` 【外部历史】 |
| 平台/覆盖 | **历史快照**：当时 CI 仅 Linux x64；当前 CI 已含 `linux-x64` 与 `windows-x64`（2026-12-23 main run `51211404603` 两 runner 与 Dependency budget 均 success，见 `workspace-skeleton.md` §7 与 `napi-integration.md` §5）；wasm32 不在 deny 目标图 | T-L03/报告已披露；历史结论保留，当前事实见 `workspace-skeleton.md` |
| 上游边界 | 历史非官方 TS 包快照源提交 `f0218723…` 公开仓库不可达；历史非官方 TS 包快照无 lockfile/传递依赖未逐项核验；TS 源码无逐文件版权头 | T-L01 台账 §5；仅登记历史非官方 TS 包快照自述与已扫描事实 |
| 测试缺口 | 负向样例未单列“无 license 表达式”临时 crate（代码路径存在） | T-L05 R2 低优先缺口；不声称已实测 |
| 文档时效 | 历史快照（2026-12-22 前，9 成员基线，RES-01 关闭）：`SECURITY.md` 为 `da518a65…` / 53618B，覆盖 8 个成员 crate 根（含 `dao-migrate`），已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准；引用行号以仓库当前 `SECURITY.md` 为准（历史 T-L02 v5：`0d22f0b1…` / 48851B / 7 个 crate 根 / 159 处引用，仅历史时点记录） | 已关闭；后续改动复用引用校验 |
| 工作流 | T-B05 Windows 清单按旧链/T-B04 书写，执行需改按 §1.2 当前全特性链（含至 T-I18 全部补丁）与 `--all-features` deny 命令 | T-B05 §2.1/§2.4/B-05 需适配；不修改 T-B05 原文 |
| 冻结快照 | 主仓库 `tansuo12/DSH-aixue-memory`（历史时点为私有；仓库已于 2026-12-21 起公开，D-2026-12-21-01）；T-L03 v4 `8ea044d5…`、T-L01 主 `d94866e3…` / 43609B、T-L01 manifest `da94aedf…` / 1237B、T-L02 patch `464c1d5f…` / 历史快照（2026-12-22 前，9 成员基线）SECURITY `da518a65…` / 53618B，已被取代（当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准；历史 T-L02 v5：`0d22f0b1…` / 48851B） | 2026-12-20 T-G18R 重开冻结窗口；当前事实基线 `main` `6be4456`、CI run `50618365638`（success）、suites=74 / passed=519 / failed=0 / ignored=1 |
| 工具/环境 | 本沙箱本地验证安装 gcc/make 后执行；T-L01/T-L03 作者环境使用过本地工具替代；CI runner 环境未实测 | 证据仅证明本机命令输出 |

## 9. 交付物与证据索引（T-L04；外部历史不纳管）

> 【外部历史】按 G18-09 裁定，仓库只放源码与文档；下表除 `release-checklist.md` 外的 `scripts/`、`evidence/`、`FILES.tsv`、`SHA256SUMS.txt` 等均为外部/历史证据（不在本仓库），仅在外部归档保存，不再可从仓库一键复跑。

| 文件 | 说明 |
|---|---|
| `release-checklist.md` | 本检查单（唯一主交付物） |
| `scripts/release-check.sh` | 历史一键发布门执行器（外部归档，不纳管）：历史门禁结果与外置退出码见外部归档；不构成当前发布判定 【外部历史】 |
| `scripts/check-doc-consistency.sh` | 文档术语/路径自检脚本（只读） 【外部历史】 |
| `evidence/release-check.log` / `.exit` | 本次一键实跑完整输出与退出码 1 【外部历史】 |
| `evidence/results.tsv` | 逐项 PASS/FAIL/NOT_RUN/L2/PENDING/INFO 机读表（20 PASS / 3 FAIL / 3 NOT_RUN / 1 L2 / 4 PENDING / 1 INFO） 【外部历史】 |
| `evidence/clean-apply.log` | **全特性链（T-I14..T-I18）**逐补丁哈希、check/apply、`STRICT_CHAIN_EXIT=0`（8 成员） 【外部历史】 |
| `evidence/clean-apply-no-ti14.log` | **基线链（5 成员）**逐补丁哈希、check/apply、`BASE_NO_TI14_APPLY_EXIT=0` 【外部历史】 |
| `evidence/baseline-sha256.log` | 各交付 `SHA256SUMS.txt` 与当前补丁/哈希校验 【外部历史】 |
| `evidence/verify.log` / `.exit` | **全特性链** `scripts/verify.sh` 原始输出（exit 0，`RESULT=ALL_PASS`，8 成员 / 519 passed / 1 ignored；SPDX 187/187；all-features 68/60/43） 【外部历史】 |
| `evidence/verify-no-ti14.log` / `.exit` | **基线链** `scripts/verify.sh` 原始输出（exit 0，`RESULT=ALL_PASS`，5 成员 / 167 passed / 1 ignored；SPDX 69/69；all-features 36/31/26） 【外部历史】 |
| `evidence/workspace-members-final.log`、`workspace-members-no-ti14.log` | `cargo metadata` 工作区成员数（8 / 5） 【外部历史】 |
| `evidence/negative-proof.log` / `.exit` | 7 copyleft exit 4、optional-feature GPL exit 4、MIT 正对照 exit 0、optional MIT 正对照 exit 0、`RESULT=PASS` 【外部历史】 |
| `evidence/license-policy.log` / `.exit` | all-features SPDX 白名单/68 包（全特性）/36 包（基线）/双目标检查 【外部历史】 |
| `evidence/license-registry.log`、`license-header-scan.log` | T-L01 发布脚本 provenance 分类（`RESULT=PASS`）；独立头扫描 180/180 `.rs`、10/10 manifest；T-L03 v4 动态门禁 187/187（全特性）/69/69（基线） 【外部历史】 |
| `evidence/license-provenance-checks.log` | LICENSE/NOTICE/BSD-3/两时点/派生声明/SECURITY（历史 T-L02 v5 SHA `0d22f0b1…` / 48851B；历史快照（2026-12-22 前，9 成员基线）`SECURITY.md` = `da518a65…` / 53618B，已被取代；当前以 `sha256sum SECURITY.md`、`wc -c SECURITY.md` 为准）核对 【外部历史】 |
| `evidence/old-repo-name-check.log` | D4-04 旧仓库名残留扫描（`AIxue/DSH-DAO-memory` / `DSH-DAO-memory`），历史时点（T-L04 冻结时）2 处命中记录（T-L05 报告 md / 补丁 patch，其中 T-L05 `:245` 现为术语映射行、patch 按 G18-09 外置不在仓库）；**当前 tracked 仓库有效旧仓库名残留 0**，旧名仅余 T-L04 规则/作废声明与 T-G18 快照；历史 D4-04 FAIL 仅作历史时点存档，不构成当前判定 【外部历史】 |
| `evidence/docs-consistency.log` | 文档一致性原始命中（274 术语 / 唯一 271；119 路径；86 advisory） 【外部历史】 |
| `evidence/chain-order-probes.log` | T-B04 双向冲突、T-I14/T-I23 位置、扩展链（至 T-I18）当前补丁哈希 【外部历史】 |
| `evidence/ci-wiring.log`、`leak-check.log`、`naming-mapping-check.log` | CI 步骤（含 `check-spdx-headers.py`）/泄露/命名与映射检查 【外部历史】 |
| `FILES.tsv`、`SHA256SUMS.txt` | T-L04 文件清单与 SHA-256（不包含二者自身） |

### 9.1 本轮结论（T-G18R）

- **本轮不判定发布**：不做发布判定、不要求签字；不写 PASS/FAIL 发布判定。历史时点为私有仓库；仓库已于 2026-12-21 起公开（D-2026-12-21-01）。
- **事实刷新（历史值）**：`main` 提交 `6be4456`；取证 GitHub Actions run `50618365638`（托管 CI **success**）；默认特性测试 `suites=74` / `passed=519` / `failed=0` / `ignored=1`；all-features 静态推导 `528 passed / 0 failed / 1 ignored（74 suites）`（未锚定历史值；run `50618365638` 仅默认特性验证 519）。当前测试数以 CI run 原始输出为唯一事实源。
- **外部证据**：发布脚本、`evidence/`、补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 按 G18-09 外置留档，不纳管；仓库内仅保留标记 `【外部历史】` 的引用。
- **仓库文档处理**：按 G18-07/10/11/14/15 完成可见性口径、路径引用、本地路径/旧 ID、登记 ID 口径与术语统一；详见 `docs/deliveries/T-G18R/T-G18R-fix-report.md`。 【外部历史】

[Context: 使用率约 90%；状态摘要（历史快照，2026-12-20）：T-L04 已按 2026-12-20 T-G18R 裁定（G18-09/07/13）刷新：成文时为私有仓库，仓库已于 2026-12-21 起公开（D-2026-12-21-01）；本轮不判定发布、不要求签字；事实基线 main 6be4456、CI run 50618365638（success）、默认 519 passed/0 failed/1 ignored（74 suites）、all-features 静态推导 528 passed；发布脚本/evidence/USER-SIGNOFF/真实夹具按 G18-09 外置不纳管；历史外部门禁记录仅留档；当前事实与测试数以 workspace-skeleton.md 与 CI run 原始输出为准。]
