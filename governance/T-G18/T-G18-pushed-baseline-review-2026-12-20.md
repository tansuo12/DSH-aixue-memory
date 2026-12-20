# T-G18 已推送 Rust 基线治理复核报告（2026-12-20）

| 项 | 值 |
|---|---|
| 任务 | T-G18：对已推送到远端的 Rust 基线做治理复核（只发现、不修复） |
| 责任角色 | dsh-consistency-governor（合规 / 一致性与熵治理） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 被审基线 | `tansuo12/DSH-aixue-memory`，`main` 根提交 `6be44566bb9477b7ea39241e0722de756df6cfe6`，树 `a8b496512d197bffb3831fbde5574e353a736117`，275 文件 / 5,426,469 字节，私有 |
| 复核性质 | 文档事实与熵治理，**不做实现验证、不修复**；未修改任何被审文件、未改远端、未推分支 |
| 唯一主交付物 | 本报告（工作区 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md`；共享盘同名副本） |

> **远端读取限制（必须披露）**：本沙箱 `gh auth status` 显示未登录任何 GitHub 主机，`git ls-remote origin` 因仓库私有且无凭据失败（`could not read Username for 'https://github.com'`），无法通过 GitHub API 独立读取远端树。本报告以工作区只读检出为准：`git rev-parse HEAD` = `6be44566…`、`HEAD^{tree}` = `a8b4965…`、`git ls-files` = 275 文件、合计 5,426,469 字节，与派单给出的远端基线元数据逐项一致。**“远端已推送”按派单/CI run `50618365638` 背景采信，本报告未独立核验远端对象或该 CI run 原始日志。**

---

## 1. 结论

1. **代码树的结构性事实可独立复现**：8 个 workspace 成员、`Cargo.lock` 68 包（8 工作区 + 60 外部）、`check-license-policy.py` `packages_checked=68` / `gathered_crates=43`、`check-spdx-headers.py` 187/187、`check-unsafe.sh` 8/8 且 `unsafe` token 0、依赖三档 `direct=3 / tier1=16 / tier2=60 / tier3=16 MATCH`。
2. **契约 §6.6 分组计数本身一致**：`docs/deliveries/T-C01/contract-baseline.md` §6.6.1 = 5、§6.6.2 = 23、§6.6.3 = 15；与源码 `LEDGER_*` 5、`dao-config` 新码 23、`MIGRATION_*` 15 一致。
3. **但当前文档事实存在系统性漂移**：`docs/rust-rewrite/workspace-skeleton.md` 仍停留在 5 成员 / 36 包 / `gathered 26` / 66-41 的 T-L03 链；`ledger-format.md` §7“唯一权威明细”只有 31 个外部包；测试数 518 与 519 冲突；多处文档仍引用已作废的 T-L03 v3 或截断链序；README 缺 `dao-migrate` 与 10 个 `docs/rust-rewrite` 文档；发布检查单的 `RELEASE_GATE` 依据与 Pushed 基线/托管 CI 未同步。
4. **发布门关键脚本与证据不在树中**：`scripts/release-check.sh`、`scripts/check-doc-consistency.sh`、`evidence/`、`deliveries/` 补丁、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 均缺失；全树共 **340 个不同本地路径引用 / 990 处**按仓库根解析不存在（`deliveries/` 466 处、`evidence/` 317 处、`docs/` 119 处等）。因此 `T-L04` 的“一键复跑 / 链序 apply=0 / verify 日志”无法从该仓库复现。
5. **禁入物当前干净但 `.gitignore` 覆盖不足**：受控文件中未发现 `target/`、`node_modules/`、`.env*`、`*.patch`、`evidence/`、构建产物或密钥模式；但仓库 `.gitignore` 仅忽略 `target/`，`node_modules/` 仅因沙箱全局 exclude 才被忽略，`.env*`、`*.patch`、`evidence/`、`*.o`/`*.dll` 等均 `NOT_IGNORED`。
6. **仓库标识**：旧仓库名仅 4 处出现在 `release-checklist.md` 的“已作废旧名/扫描规则”语境；旧登记 ID、旧提交哈希均 0 命中；**新登记 ID `registration39e154…` 全树 0 命中**，无法从树本身证明“已统一为新登记”。
7. **零命中不等于无漂移**：旧名/旧 ID/旧哈希/禁入物/密钥/（真实）Markdown 链接均零命中或仅规则语境，但仍有 15 项事实/引用/口径漂移；结论为**不可直接作为发布依据**，需由各归属角色修复并全量重扫（治理不修复）。

### 1.1 发现统计

| 严重度 | 条目 | 是否阻塞交付/发布门 |
|---|---|---:|
| 高 | G18-01、G18-02、G18-03、G18-09、G18-13（5 项） | 是（阻塞发布门/对外发布口径） |
| 中 | G18-04、G18-05、G18-06、G18-07、G18-08、G18-10、G18-11、G18-12、G18-15（9 项） | 否（发布前修正；其中术语/路径门本身仍阻断 Gate D） |
| 低 | G18-14（1 项） | 否（待确认） |
| 核对通过 | P-01～P-08（见 §4） | — |

---

## 2. 逐条发现（G18-01…G18-15）

### G18-01（高，阻塞发布）`workspace-skeleton.md` 停留在 5 成员 / 36 包旧链，与 8 成员树全面不符

- **位置**：`docs/rust-rewrite/workspace-skeleton.md:10,16,19,21,72,88-99,123,142-149,229-230,267,289,297,306,364,371-372,389,396,458-462,509,514-521,533`
- **证据**：
  ```text
  $ cargo metadata --format-version 1 --locked --offline  # python 解析
  workspace_members 8
  ['dao-core','dao-config','dao-substrate','dao-memory','dao-ipc-protocol','dao-plugin-sidecar','dao-standalone','dao-migrate']
  $ python3 scripts/check-deps.py
  workspace_members=8
  workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 8/8)
  workspace_internal_runtime_edges=13
  tier1_direct_runtime_dependencies=3 (limit=10) PASS
  tier1_external_total=16 (limit=60) PASS
  tier2_external_total=60 (limit=60 conservative reference) PASS
  tier3_external_total=16 (limit=60) PASS
  tier3_crosscheck_vs_tier1=MATCH PASS
  RESULT=PASS
  $ bash scripts/check-unsafe.sh
  crates_checked=8
  forbid_unsafe_code=OK (8/8 crate roots)
  unsafe_token_occurrences=0
  RESULT=PASS
  $ python3 scripts/check-spdx-headers.py
  scanned_files=187
  spdx_header_files=OK (187/187)
  RESULT=PASS
  $ python3 scripts/check-license-policy.py | tail -5
  all_package_licenses_allowed=OK (68 packages)
  gathered_crates=43 (cargo deny --all-features check licenses)
  RESULT=PASS
  ```
  文档仍写：`workspace 含 5 个成员 crate`（`:10`、`:16`）、`5 个 crate` 根部 `forbid`（`:21`、`:396`）、`Cargo.lock # 36 包 = 5 工作区 + 31 外部`（`:72`、`:123`）、`workspace_members=5`（`:142`）、`36 包、gathered 26`（`:19`）、`gathered_crates=26`（`:289,297,331`）、`scanned_files=68`/`68/68`（`:371-372,458,514`）、`all-features 36 包`（`:459`）、`cargo audit 36`（`:306,364,521`）；`§3` 目录树（`:88-99`）只列 5 个 crate、只列 2 个 `docs/rust-rewrite` 文档（实际 14 个），缺 `dao-memory`、`dao-substrate`、`dao-migrate` 及 T-I12/T-I17/T-I18 能力。
- **影响**：唯一“工作区骨架/依赖预算/审计/手工步骤”汇总文档给出错误规模、成员与门禁数字；`SECURITY.md:165,201,214,215` 等多处又反向引用该文档 §5/§6/§8，形成跨文档错误事实链；其 `§4.3`/`§9.3` 把测试计数指向 `ledger-lifecycle.md`（该文件仍是 52 passed 的 T-I22 快照）。
- **建议修复角色**：`dsh-backend`（T-I10/T-I11/T-L03 文档归属，按 8 成员当前树重写或明确标注历史快照）＋ `dsh-eng-manager` 同步 `docs/` 镜像与引用方。
- **是否阻塞交付**：**是**（阻塞发布门/对外事实验收）。

### G18-02（高，阻塞发布）`ledger-format.md` §7“31 包全量明细表（唯一权威明细）”只覆盖 31/60 外部包，且 `workspace_members=4`

- **位置**：`docs/rust-rewrite/ledger-format.md:9,23,365,392,398-405,407-443,444,499`
- **证据**：
  ```text
  $ python3 # 统计 Cargo.lock
  total lock packages 68
  workspace (no source) 8
  external 60
  $ python3 # 统计 ledger-format.md:412-443 表行
  §7 table rows: 31
  ```
  文档 `:407` 标题为“#### 31 包全量明细表（tier2 lockfile 外部包，唯一权威明细）”，`:409` 写“下表共 31 行”，`:444` 写“cargo audit 按 Cargo.lock 全量扫描（T-I16 后 36 包）”，`:365` 输出示例 `workspace_members=4`；实际 lock 有 60 个外部包，缺 29 个（含 TLS 链 `rustls*`/`ring`/`webpki`、`libc`/`getrandom`/`cfg-if`/`once_cell`、`windows-*` 系列、`zeroize`/`subtle` 等）。`workspace-skeleton.md:205,253` 又把读者指引到该 §7 作为“唯一权威明细”。
- **影响**：依赖许可证审计的“唯一权威明细”与 `Cargo.lock` 不一致，缺少近一半外部包；若用户按该表复核许可证清单会漏审；与 `check-license-policy.py` 的 68 包实测口径直接冲突。
- **建议修复角色**：`dsh-backend`（T-I11 文档归属，补齐 60 外部包明细或明确改为快照并指向新权威）；`dsh-eng-manager` 决定唯一权威并同步 `workspace-skeleton.md`。
- **是否阻塞交付**：**是**（阻塞发布/许可证审计口径）。

### G18-03（高，阻塞发布）测试计数口径冲突：518 vs 519，静态计数支持 519；无法在本沙箱跑测试确认

- **位置**：`docs/deliveries/T-L04/release-checklist.md:47,96,158,195,207,229,434,438,460,482`；`verification/T-V18-standalone-verify.md:186`；`docs/rust-rewrite/standalone.md:229-232`；`docs/rust-rewrite/workspace-skeleton.md:166,465`；`docs/rust-rewrite/ledger-lifecycle.md:10,365-368`
- **证据**：
  ```text
  $ grep -RInE '518 passed|519 passed|528 passed|529 passed' docs verification governance README.md SECURITY.md
  docs/rust-rewrite/standalone.md:229: ... 519 passed; 0 failed; 1 ignored（74 suites）
  docs/rust-rewrite/standalone.md:232: ... 528 passed; 0 failed; 1 ignored（74 suites）
  verification/T-V18-standalone-verify.md:186: 默认：518 passed; 0 failed; 1 ignored（74 suites）
  docs/deliveries/T-L04/release-checklist.md:47,96,158,195,207,229,434,438,460,482: 518 passed / 1 ignored
  $ python3 # 静态统计 crates/**/*.rs #[test] 与 #[ignore]
  TOTAL #[test] 529
  # 按 crate：dao-memory 256, dao-core 116, dao-config 60, dao-plugin-sidecar 36,
  # dao-ipc-protocol 26, dao-substrate 26, dao-standalone 6, dao-migrate 3
  # ignored：1（dao-core tests/ledger_concurrency.rs:182）
  # feature-gated：embedding_http.rs `#![cfg(feature = "embedding")]` 8 个 + assembly.rs:366 `#[cfg(feature = "embedding")]` 1 个 = 9 个
  # 推得默认 529-9=520 用例（519 passed + 1 ignored）；all-features 529 用例（528 passed + 1 ignored）
  $ CARGO_TARGET_DIR=/tmp/tg18-target cargo test --workspace --locked --offline -- --list
  error: could not compile `serde_json` (build script) due to 1 previous error
  exit=101
  # 原因：沙箱无 gcc/cc/make；见 §5 局限
  ```
  同时 `workspace-skeleton.md:166,455` 把测试计数“以 `ledger-lifecycle.md` 为准”，而 `docs/rust-rewrite/ledger-lifecycle.md:10,366` 仍是 `52 passed / 1 ignored`（T-I22 阶段快照）。
- **影响**：发布检查单 C2-04/C2-12、`V18` 与 `standalone.md` 的同一基线测试数互相矛盾（差 1）；`workspace-skeleton` 的“权威指针”指向旧快照，用户/验证方无法确定应采信 518 还是 519。静态计数不等于运行结果，但 519 与静态结构一致、518 少 1。
- **建议修复角色**：`dsh-test-engineer` 在具备 gcc 的环境独立执行 `cargo test --workspace --locked`（及 `--all-features`）产出原始日志并裁定；`dsh-backend`（T-I18/T-V18/T-L04 文档）与 `dsh-eng-manager` 同步各文档；`workspace-skeleton` 更新指针。
- **是否阻塞交付**：**是**（阻塞发布门 C2-04 数字口径与验收证据）。

### G18-04（中，发布前修正）§6.6 计数本身正确，但“是否已登记”的表述与镜像缺失/陈旧

- **位置**：`docs/deliveries/T-C01/contract-baseline.md:479,535,577,594-608,612,642,876-883`；`docs/rust-rewrite/migration.md:227,247`；`docs/rust-rewrite/ledger-lifecycle.md:29,148,226-227,262,330,336-339,537,546`；`docs/rust-rewrite/config-extensions.md:252,527`；`docs/rust-rewrite/vectors-embedding.md:87-93`
- **证据**：
  ```text
  $ python3 # 统计 contract-baseline.md §6.6 表数据行
  6.6.1 5   6.6.2 23   6.6.3 15
  $ grep -RInE '"(LEDGER|MIGRATION)_[A-Z0-9_]+"' crates/core/dao-core/src/ledger/error.rs crates/core/dao-core/src/migration/error.rs
  # LEDGER_* 5 行（69,72-75）；MIGRATION_* 15 行（57-71）
  $ grep -RInE '"(CONFIG|PERSONA|SKILL|EXTENSION)_[A-Z0-9_]+"|"EMBEDDING_CREDENTIAL_MISSING"' crates/core/dao-config/src/error.rs | wc -l
  23
  $ grep -nE '待裁定|建议由经理|后续基线登记|§6\.6\.3' docs/rust-rewrite/migration.md docs/rust-rewrite/ledger-lifecycle.md
  migration.md:227: ... 建议由经理/治理在后续基线登记到 §6.6（例如新小节 §6.6.3）：
  migration.md:247: > 提示契约基线登记（待治理落表）：将上表 15 项登记为 ...
  ledger-lifecycle.md:336-339: 状态列为「**待裁定**（...建议登记入 §6.6...）」
  ledger-lifecycle.md:29,148,226,227,262: 仍出现「待裁定 §7」
  ```
  另：`docs/rust-rewrite/` 目录没有 `contract-baseline.md`（§6.6 唯一权威在 `docs/deliveries/T-C01/contract-baseline.md`），但 `docs/rust-rewrite/config-extensions.md:252` 等写“与 T-C01 §6.6.2 一致”、`migration.md:227` 写“不修改 T-C01 的 `contract-baseline.md`”，未指明 `docs/deliveries/` 前缀；`docs/rust-rewrite/ledger-lifecycle.md:330,546` 引用的 `docs/dao-rust-adjudication-t-g11-2026-12-20.md` 不存在。
- **影响**：§6.6 的 5/23/15（共 43 个新码）计数正确，但 T-I13 迁移 15 码与 T-I22 4 码的文档状态仍写成“待登记/待裁定”（虽有 `:330/:546` 历史说明），容易被读成未登记；`docs/rust-rewrite` 缺少契约基线镜像导致读者找不到 §6.6 原文。
- **建议修复角色**：`dsh-backend`（T-I13/T-I22/T-C01 文档负责人更新状态列/登记说明）；`dsh-eng-manager` 决定是否把 `contract-baseline.md` 镜像进 `docs/rust-rewrite/` 并统一引用路径。
- **是否阻塞交付**：否（计数无漂移；表述/镜像项发布前清理）。

### G18-05（中，发布前修正）链序/旧哈希残留：多处文档仍用已作废 T-L03 v3 或截断链

- **位置**：`docs/rust-rewrite/memory-core.md:7,254-256`；`docs/rust-rewrite/substrate-p2-forgetting.md:7`；`docs/rust-rewrite/migration.md:7,325`；`docs/rust-rewrite/tools-registry.md:7`；`docs/rust-rewrite/sidecar-ipc.md:6`；`docs/rust-rewrite/workspace-skeleton.md:378`；`docs/rust-rewrite/vectors-embedding.md:7,274`；对照正确链：`docs/rust-rewrite/license-provenance.md:9,212,266`、`docs/rust-rewrite/standalone.md:6`
- **证据**：
  ```text
  $ grep -nE '019cea4b|29a55f72|T-L03 v3' docs/rust-rewrite/*.md
  memory-core.md:7: ... → T-L03 v3（...，019cea4b…）...
  memory-core.md:254: ... 许可证白名单按 T-L03 v3 门禁 ...
  substrate-p2-forgetting.md:7: ... → T-L03 v3（`019cea4b…`，含 SPDX 头门禁）...
  workspace-skeleton.md:378: - T-I23 全特性链（...→T-L03→T-I14 650d533f→T-I23 29a55f72）实测：`packages_checked=66 (workspace=6 external=60)` ... `gathered_crates=41`
  $ grep -nE 'T-I10.*T-I17' docs/rust-rewrite/migration.md
  7: ... T-I17 sidecar IPC（`fc7b31e5…`） |   # 未含 T-I13/T-I18
  325: ... → T-I17（`fc7b31e5…`）。          # 未含 T-I13/T-I18
  ```
  `vectors-embedding.md:7,274` 明确“T-L03 v4 ... v3 已作废”，与 memory-core/substrate 的 v3 基线矛盾；`workspace-skeleton.md:378` 把旧 6 成员 `T-I23 29a55f72…` 作为 §6.5 当前实测；`tools-registry.md:7` 止于 T-I23；`sidecar-ipc.md:6` 止于 T-I25。`standalone.md:6` 与 `license-provenance.md:9` 则含完整 `T-I10→…→T-I13→T-I18`。
- **影响**：复核方按 `memory-core`/`substrate`/`migration` 的“基线链”复现会停在旧 v3/缺 T-I13/T-I18 的链上；旧哈希 `019cea4b`、`29a55f72` 在无时点标注下被当作当前链，属于作废口径残留（任务检查项 1 的“链序”）。
- **建议修复角色**：`dsh-backend`（T-I14/T-I15/T-I13/T-I24/T-I17 各文档 owner 补“历史快照”横幅或更新到当前 8 成员链）；`dsh-eng-manager` 统一 `docs/` 链序表述。
- **是否阻塞交付**：否（发布前修正；其中 `workspace-skeleton` 的旧链事实并入 G18-01 一并处理）。

### G18-06（中，发布前修正）README 缺 `dao-migrate` 与 10 个 `docs/rust-rewrite` 文档，职责/依赖方向陈旧

- **位置**：`README.md:3,10,14-44,50-60,64-85`
- **证据**：
  ```text
  $ grep -n 'dao-migrate' README.md
  （无输出）
  $ ls docs/rust-rewrite | wc -l
  14
  $ grep -nE '^    ├──|^    └──|docs/rust-rewrite/' README.md | tail -8
  41:    ├── workspace-skeleton.md
  42:    ├── config-extensions.md
  43:    ├── memory-core.md
  44:    └── substrate-p2-forgetting.md
  ```
  README 目录树（`:20-44`）只有 `dao-standalone` 一个 bin，职责表（`:50-58`）无 `dao-migrate` 行，文档列表只列 4/14 个 `docs/rust-rewrite` 文件；首段（`:3`）只写到 T-I15，未提 T-I17/T-I18/T-I13/T-I23/T-I24/T-I25；依赖方向（`:60`）只列 `dao-standalone/dao-plugin-sidecar → dao-ipc-protocol → dao-core`，而 `check-deps.py` 实际输出 13 条内部边（含 `dao-memory→dao-config/dao-core/dao-substrate`、`dao-migrate→dao-core`、`dao-plugin-sidecar→dao-memory` 等）。
- **影响**：仓库首页对成员/分层/文档的说明与树不符，新读者/集成方会漏掉迁移 CLI 与新增 crate；与 `Cargo.toml` 8 成员、`check-deps.py` 13 内部边不一致。
- **建议修复角色**：`dsh-backend`（README 维护）＋ `dsh-eng-manager` 同步文档索引。
- **是否阻塞交付**：否（发布前修正）。

### G18-07（中，发布前修正）仓库可见性口径与当前私有状态不符

- **位置**：`docs/deliveries/T-L04/release-checklist.md:10`；`docs/rust-rewrite/license-provenance.md:10`；`docs/deliveries/T-L05/naming-consistency-report.md:724`
- **证据**：
  ```text
  release-checklist.md:10: | 主仓库 | `tansuo12/DSH-aixue-memory`（公开；原仓库名 `AIxue/DSH-DAO-memory` 已作废；...） |
  license-provenance.md:10: | 仓库状态 | `tansuo12/DSH-aixue-memory` 公开、接入中；根仓库只读、不合并；按补丁 + 手工步骤交付 |
  naming-consistency-report.md:724: > 事实基线：主仓库现为 `tansuo12/DSH-aixue-memory`（GitHub，公开）...
  ```
  派单背景明确当前仓库为**私有**，且 T-L04 自身 `§7` 是“私有→公开步骤（尚未执行）”、`§1` 当前判定 `FAIL —— 不得公开`。
- **影响**：对外/对内都写“公开”，与仓库实际可见性和“先私有、后公开”三道门冲突；若被引用为当前状态，会误导发布前门禁判断（属对外事实/发布状态漂移，建议升级 manager）。
- **建议修复角色**：`dsh-eng-manager` 统一裁定可见性口径；`dsh-backend`（T-L04/T-L01/T-L05 文档 owner）改为“私有（发布前），待用户切换”。
- **是否阻塞交付**：否（发布前口径修正；涉及对外状态，建议按升级条件报 `dsh-eng-manager`）。

### G18-08（中，公开前必须补齐）受控文件无禁入物，但 `.gitignore` 仅覆盖 `target/`

- **位置**：`.gitignore:1-2`；`docs/deliveries/T-L04/release-checklist.md:203`
- **证据**：
  ```text
  $ cat .gitignore
  /target/
  **/target/
  $ git ls-files | grep -Ei '(^|/)(target|node_modules|evidence|dist|build|\.cargo)(/|$)|(^|/)\.env|\.patch$|\.(pem|key|p12|pfx|keystore|jks|o|a|so|dll|dylib|exe|pdb|rlib|rmeta|class|jar|zip|tar|gz)$'
  （无输出）
  $ grep -RIlE 'BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY|ghp_[A-Za-z0-9]{20,}|github_pat_|AKIA[0-9A-Z]{16}|sk-[A-Za-z0-9]{20,}|xox[baprs]-' --exclude-dir=.git .
  （无输出）
  $ git check-ignore -v node_modules/x .env x.patch evidence/x foo.o foo.dll target/x
  /app/etc/.gitignore_global:16:node_modules/	node_modules/x
  .gitignore:2:**/target/	target/x
  # 其余 .env / .env.local / x.patch / evidence/x / foo.o / foo.dll 无输出（NOT_IGNORED）
  ```
- **影响**：当前树干净（0 禁入文件、0 密钥模式命中），但 `.gitignore` 只覆盖 `target/`；`node_modules/` 在本沙箱仅靠全局 exclude（`/app/etc/.gitignore_global`）才被忽略，用户/CI 新环境没有该全局配置。后续开发一旦产生 `.env*`、`*.patch`、`evidence/`、`*.o/.so/.dll` 等，`git add -A` 可能直接纳入；与 T-L04 C2-10 的禁入物要求不匹配。
- **建议修复角色**：`dsh-backend`（仓库维护/T-I10 归属）补齐 `.gitignore`（`node_modules/`、`.env*`、`*.patch`、`evidence/`、常见构建产物/二进制/编辑器文件）；`dsh-eng-manager` 复核。
- **是否阻塞交付**：否（当前树无禁入物；公开前必须补齐）。

### G18-09（高，阻塞发布）发布门关键脚本、补丁与证据不在树中，`release-check`/链序/verify 证据不可复现

- **位置**：`docs/deliveries/T-L04/release-checklist.md:7,24,29,52-64,96,118,154-161,167-176,190-203,448-471`；`verification/T-VL01-license-release-verify.md`、`verification/T-VL01R-*.md` 等多处
- **证据**：
  ```text
  $ for p in scripts/release-check.sh scripts/check-doc-consistency.sh deliverables/T-L04/scripts/release-check.sh deliverables/T-L04/USER-SIGNOFF.tsv fixtures/rust-rewrite-real; do [ -e "$p" ] && echo "EXISTS $p" || echo "MISSING $p"; done
  MISSING scripts/release-check.sh
  MISSING scripts/check-doc-consistency.sh
  MISSING deliverables/T-L04/scripts/release-check.sh
  MISSING deliverables/T-L04/USER-SIGNOFF.tsv
  MISSING fixtures/rust-rewrite-real
  $ git ls-files '*.patch' | wc -l
  0
  $ git ls-files | grep -c '/evidence/' || true
  0
  $ python3 # 本地路径引用解析（按仓库根）
  distinct missing local path refs: 340 total occurrences: 990
  by first segment (occurrences): {'deliveries': 466, 'docs': 119, 'evidence': 317, 'fixtures': 13, 'scripts': 5, 'verification': 67, 'governance': 3}
  ```
  T-L04 声明的 `scripts/release-check.sh`（11 处引用）、`scripts/check-doc-consistency.sh`（7 处引用）、`evidence/`（317 处缺失引用，含 `verify.log` 等）、`deliveries/`（466 处，含 17 步补丁与 `SHA256SUMS`）、`USER-SIGNOFF.tsv`、`fixtures/rust-rewrite-real/` 均不存在；树是单根提交 `6be4456`，没有补丁链文件，无法执行 `git apply --check/apply` 链序验证。
- **影响**：发布检查单的“一键复跑命令”“全特性链 17 步 apply=0”“verify.sh 原始输出”“签字表”在已推送仓库中全部不可执行/不可复核；`RELEASE_GATE` 无法由当前树独立产生，只能采信历史共享盘证据，违反“检查单本身不是证据”的门禁规则；这是基线仓库作为发布候选的结构性缺口。
- **建议修复角色**：`dsh-eng-manager` 裁定发布物是否应包含 `deliveries/`/`evidence/`/发布脚本（若仅留文档，则重写 T-L04 交付边界与证据索引）；`dsh-backend`（T-L04 文档）与 `dsh-test-engineer`（证据复核）配合。
- **是否阻塞交付**：**是**（阻塞发布门可复现性/验收）。

### G18-10（中，发布前修正）`docs/`、`verification/`、`governance/` 指向不存在文件/目录的引用

- **位置与代表性证据**：
  - `docs/rust-rewrite/ledger-lifecycle.md:330,546` → `docs/dao-rust-adjudication-t-g11-2026-12-20.md`（缺失；全树 17 处引用）
  - `docs/rust-rewrite/migration.md:5` → `docs/dao-rust-task-graph-routing-2026-12-19.md`（缺失；全树 19 处）
  - `docs/rust-rewrite/config-extensions.md:7`、`ledger-format.md:7` 等 → `deliveries/T-C01/contract-baseline.md`（缺失，实际在 `docs/deliveries/T-C01/`；24 处）
  - `docs/deliveries/T-C01/contract-baseline.md:893,1376`、`docs/deliveries/T-L05/naming-consistency-report.md:194` 等 → `docs/rust-rewrite/contract-baseline.md`（缺失；4 处）
  - `docs/deliveries/T-L05/naming-consistency-report.md:516,627,630,662,757` 等 → `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md`（缺失；9 处）
  - `docs/deliveries/T-B03/dsh-baseline-recheck.md:16,105,142,253` 等 → `docs/subsystems/dao-memory.md`（缺失；12 处，属上游参照但未声明外部）
  - `SECURITY.md:108,118,122,218` → `deliveries/T-I13/migration.md`（缺失；迁移文档实际在 `docs/rust-rewrite/migration.md`）
  - `verification/T-V15-substrate-p2-verify.md:9,43,206-217` → `verification/T-V15-evidence/*`（缺失）；`T-V17`/`T-V18`/`T-V24`/`T-V25`/`T-VL01*` 的 `*-evidence/` 目录均缺失（67 处 verification 路径缺失）
  - `governance/T-G20/T-G20-governance-review.md:38,102,204` → `governance/T-G20/handoff/`、`tools/verify_refs.py` 等（缺失）
  ```text
  $ python3 # 相对 Markdown 链接 [x](path) 检查
  total relative links 126 broken 1
  BROKEN ('docs/deliveries/T-C01/contract-baseline.md', 1145, 'EMBEDDING_[A-Z0-9_]+')
  # 该 1 处是自检脚本正则字符串，非真实超链接；真实相对链接 125/126 可用
  ```
- **影响**：非 T-L04 的文档/验证/治理记录也普遍引用未随树落盘的基准文档、任务图、证据目录；仅看 Markdown 超链接会误判“无死链”，但按仓库根解析的普通路径引用有 340 个不同目标/990 处不存在。读者无法追溯引用的证据/裁定原文。
- **建议修复角色**：各文档归属角色（`dsh-backend`/`dsh-frontend`/`dsh-test-engineer`）修路径或加注“历史共享盘快照、不在本仓库”；`dsh-eng-manager` 统一决定是否纳管基准文档与 evidence 目录。
- **是否阻塞交付**：否（发布前修正；不影响已核对的当前代码结构事实）。

### G18-11（中，发布前清理）文档内含本地沙箱路径与旧共享目录 ID（`/trae/shared/`、`/workspace/`、`agv2_35be…`）

- **位置**：`docs/rust-rewrite/ledger-format.md:313-314,477-478,489`；`memory-core.md:266-268`；`substrate-p2-forgetting.md:178-180`；`tools-registry.md:180-182`；`workspace-skeleton.md:438`；`docs/deliveries/T-L05/naming-consistency-report.md:34+`；`governance/T-V11/T-V11-ledger-verify.md` 等
- **证据**：
  ```text
  $ grep -RInE '/trae/shared/|/workspace/|agv2_35be5a52' --include='*.md' docs verification governance README.md SECURITY.md | wc -l
  299
  $ grep -RIlE '/trae/shared/|/workspace/|agv2_35be5a52' --include='*.md' docs verification governance README.md SECURITY.md | wc -l
  43
  ```
  例：`ledger-format.md:477` `DELIVERY=/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/rust-rewrite/deliveries`；`workspace-skeleton.md:438` 同类旧共享盘绝对路径。
- **影响**：文档依赖特定沙箱用户/旧 Agent 共享目录，换环境即失效；也违反团队“路径 `deliveries/<任务>/`”与“不写私有路径/未脱敏本地环境”的文档口径（T-L04 D4-02 已记 119 行路径问题，本次按另一扫描口径在 43 个 md 文件中仍测得 299 行）。
- **建议修复角色**：各文档 owner（`dsh-backend`/`dsh-test-engineer`/`dsh-eng-manager`）替换为占位符/相对路径；历史日志类可保留但需标注“本机证据”。
- **是否阻塞交付**：否（发布前清理；Gate D 路径项仍阻断）。

### G18-12（中，发布前修正）`SECURITY.md` 文件:行引用全部有效，但当前状态句与迁移文档路径陈旧

- **位置**：`SECURITY.md:9,13,18-20,108,118,122,166,193,218`；抽样明细见附录 B
- **证据**：
  ```text
  $ python3 # 解析 SECURITY.md 中反引号 path:line 与链接+“第 N–M 行”
  unique citations=91 ok=91 bad=0
  # 40 条抽样内容核对：权限/锁/erasure/迁移/侧车/冷库行区间与描述一致（附录 B）
  ```
  但 `SECURITY.md:9` 仍写“已实现 SQLite 账本与账本生命周期，适配层/可执行层入口仍为骨架”，与同文件 `:20`（`dao-plugin-sidecar` T-I17、`dao-standalone` T-I18 已实现）及树内代码矛盾；`:108,118,122,218` 引用 `deliveries/T-I13/migration.md`（树内无此路径，应为 `docs/rust-rewrite/migration.md`）。
- **影响**：行号引用质量本身通过（91/91 范围有效，40/40 抽样内容匹配，未发现 `文件:行` 失效），但“当前状态”摘要会误报适配层/执行层仍为骨架；迁移证据路径错误与 G18-10 同源。
- **建议修复角色**：`dsh-backend`（T-L02/SECURITY 文档 owner）更新 `:9` 状态句与 T-I13 引用路径；重新抽样确认行号不漂移。
- **是否阻塞交付**：否（发布前修正）。

### G18-13（高，阻塞发布门口径）`release-checklist` 的 `RELEASE_GATE` 依据与 Pushed 基线/CI 未同步，已列未闭项与证据陈旧

- **位置**：`docs/deliveries/T-L04/release-checklist.md:8,10-16,24-48,96,158,176,183,195-210,248,317,379,432,443,445,453-456,460,467,476-482`
- **证据**：
  - **CI**：背景记录 CI run `50618365638` success；检查单 `:40,202,210,433,476` 仍写 `C2-09 托管 GitHub Actions 未实跑`、`GATE_CI=FAIL`。本沙箱 `gh` 未登录、仓库私有，无法独立查询该 run；需以用户/manager 归档的 hosted CI 原始日志为准。
  - **D4-04**：检查单 `:317,379,432,467` 写“2 命中：T-L05 naming-consistency-report.md:245 与 T-L05 patch:251”；当前 `docs/deliveries/T-L05/naming-consistency-report.md:245` 不含旧名（见 G18-14），`T-L05-naming-consistency-report.patch` 不在树中；全树旧名只剩检查单自身 4 处规则/说明（`:10,305,317,467`）。D4-04 判定依据已过期。
  - **D4-01 计数**：检查单 `:42,314,371,379,431` 记“274 行（唯一 271）/ 119 路径 / 86 advisory、38 个 Markdown 文件”；当前树共 58 个 Markdown（`git ls-files '*.md' | wc -l`），按本报告口径重扫旧术语（`交接包|9 个 DAO 包|9 个包|9 包|DAO 包|移植交接包`）为 **320 行 / 35 文件**，沙箱本地路径 299 行 / 43 文件（口径与 T-L04 脚本不同，仅说明检查单数字未重跑/未同步）。Gate D 仍不具备“PASS”条件。
  - **SECURITY 覆盖与哈希**：检查单 `:11,176,445` 记 `SECURITY.md` sha256 `0d22f0b1…` / 48851B、`:183,443` 记“7 个 crate 根/行号基线未覆盖 dao-migrate”；当前实际 `sha256sum SECURITY.md` = `7270b414c3d29fad6f385227af17dad3b9160fa836e073a700de01eb9303fd9e`、`wc -c` = `53443`，且 `SECURITY.md:13,166,193` 已按 8 成员含 `dao-migrate`。该未闭项已过时。
  - **测试数**：检查单 10 处 `518 passed` 与 `standalone.md:229` 519、静态计数 519 冲突（见 G18-03）。
  - **结论**：`RELEASE_GATE=FAIL` 的**方向仍成立**（U3-01 Windows NOT_RUN、U3-02 真实夹具 L2、U3-03 DSH 宿主 NOT_RUN、S5-01～S5-04 PENDING、Gate D 术语/路径未闭合均仍未关闭），但其“仅 C2-09 FAIL”“D4-04 2 命中”“SECURITY 7 成员”等具体未闭项与证据哈希已与当前基线不同步，且关键脚本/证据缺失（G18-09），因此**不能作为当前已推送基线的有效门禁证据**。
- **影响**：用户/manager 若按检查单决策，会重复处理已关闭项（C2-09/D4-04/SECURITY 覆盖）并误判当前哈希/测试数；发布门不可复跑。
- **建议修复角色**：`dsh-backend`（T-L04 owner，需重开冻结窗口刷新快照/哈希/计数/证据索引）；`dsh-test-engineer` 独立复核 CI 与测试证据；`dsh-eng-manager` 确认托管 CI 结果并更新 `RELEASE_GATE` 口径（若需对外/发布决策，按升级条件报 manager）。
- **是否阻塞交付**：**是**（阻塞发布门/发布决策依据）。

### G18-14（低，待确认）仓库标识：旧名仅规则语境、旧 ID/旧哈希零命中，新登记 ID 全树未出现

- **位置/范围**：全树 `git grep`（排除 `.git`）及 `docs/`、`verification/`、`governance/`
- **证据**：
  ```text
  $ git grep -n -E 'AIxue/DSH-DAO-memory|DSH-DAO-memory'
  docs/deliveries/T-L04/release-checklist.md:10  （“原仓库名 ... 已作废”）
  docs/deliveries/T-L04/release-checklist.md:305 （扫描正则）
  docs/deliveries/T-L04/release-checklist.md:317 （D4-04 规则/旧说明）
  docs/deliveries/T-L04/release-checklist.md:467 （证据索引说明）
  $ git grep -n 'registrationdd4ac0a70a7b4c92b47c952c76e2c01c2a21f3e2'   # 无输出
  $ git grep -n 'd834952172aedb90'                                      # 无输出
  $ git grep -n 'registration39e154cab930f59df933c3a49482a4ee0ae82cf1'  # 无输出
  ```
  `AIxue/AIDao` 命中 2 文件 32 行（T-L05/T-L04 等）均为“另一独立仓库、排除旧名扫描”的对照语境；`移植交接包` 10 行集中在规则/历史说明；`tansuo12/DSH-aixue-memory` 已在 README/NOTICE/检查单等出现（旧名无有效残留，但仅有规则定义 4 处）。
- **影响**：旧登记 ID、旧哈希未发现残留（零命中≠无漂移，已用路径/事实检查补足）；**新登记 ID `registration39e154…` 未在任何文件出现**，无法从树本身确认“已统一为新登记”。此外 `T-L05` 自述 `:730`“`:245` 旧名 1 处已替换”与当前 `:245` 内容有偏差（现状已无旧名，但报告描述过期）。
- **建议修复角色**：`dsh-eng-manager` / 仓库 owner 确认新登记 ID 是否需要落盘到仓库（如 README/NOTICE/治理记录）；若只在团队登记侧维护，请在治理记录写明。`dsh-backend` 更新 T-L05 过期自述（如仍保留报告）。
- **是否阻塞交付**：否（待确认）。

### G18-15（中，发布门）约定术语未统一，旧异名残留仍普遍

- **位置/统计**：
  - 规范术语 `9 个 TS 参照包（参照本体）` 在 `docs/rust-rewrite/` **0 文件 / 0 行**；全树仅 T-L05/T-L04 4 行（规则说明）。
  - 旧异名合计（`交接包|9 个 DAO 包|9 个包|9 包|DAO 包|移植交接包`）：**docs/rust-rewrite 13 文件 / 74 行**；全树 `docs/ + verification/ + governance/` **35 文件 / 320 行**。
  - 重点文件：`docs/rust-rewrite/config-extensions.md` 24 行、`docs/rust-rewrite/ledger-lifecycle.md` 13 行、`docs/rust-rewrite/license-provenance.md` 12 行、`docs/rust-rewrite/ledger-format.md` 7 行；`docs/deliveries/T-L05/naming-consistency-report.md` 58 行、`T-C01/contract-baseline.md` 29 行、`T-B03/dsh-baseline-recheck.md` 27 行、`T-I16/config-extensions.md` 24 行。
  ```text
  $ grep -RIn --include='*.md' -E '交接包|9 ?个 ?(DAO ?)?包|DAO ?包|移植交接包' docs verification governance README.md SECURITY.md | wc -l
  320
  $ grep -RIn --include='*.md' '9 个 TS 参照包（参照本体）' docs/rust-rewrite | wc -l
  0
  $ grep -RIn --include='*.md' '交接包' docs/rust-rewrite | wc -l
  74
  ```
- **影响**：`T-L04` 文档一致性门 D4-01 的旧术语未清理，且当前 `docs/rust-rewrite` 没有任何一处使用约定规范短语；术语不统一会导致任务图/合同/实现互相指代不清，发布门 Gate D 继续 FAIL。
- **建议修复角色**：`dsh-eng-manager` 按 T-L04 §5.3 清单转派各文档 owner（`dsh-backend`/`dsh-frontend` 等）统一；治理只列证据不代改。
- **是否阻塞交付**：否（功能/代码不阻塞；发布门 Gate D 仍阻断）。

---

## 3. 禁入物与标识扫描明细（零命中≠无漂移声明）

| 检查 | 命令/方法 | 结果 |
|---|---|---|
| 旧仓库名 `AIxue/DSH-DAO-memory` / 裸 `DSH-DAO-memory` | `git grep -n -E ...` | 4 行，仅在 `release-checklist.md` 的已作废声明/扫描正则；无其他有效残留（注：规则语境仍含旧名） |
| 旧登记 ID `registrationdd4ac0a70a7b4c92b47c952c76e2c01c2a21f3e2` | `git grep` | 0 命中 |
| 旧提交哈希 `d834952172aedb90…` | `git grep`；并查 `d83495`/`d834952` | 0 命中 |
| 新登记 ID `registration39e154cab930f59df933c3a49482a4ee0ae82cf1` | `git grep` | **0 命中**（见 G18-14） |
| 旧名以外 `AIxue/AIDao` | `git grep -n 'AIxue/AIDao'` | 2 文件 32 行，均为“另一独立仓库、排除”对照；未误替换 |
| `target/`、`node_modules/`、`.env*`、`*.patch`、`evidence/`、二进制/构建产物 | `git ls-files` 正则扫描 | 0 个受控文件；`.gitignore` 覆盖不足见 G18-08 |
| 私钥/常见令牌模式 | `grep -RIlE` 模式扫描（仅计数不输出值） | 0 文件命中 |
| 文件规模 | `git ls-files | wc -l`；`xargs wc -c` | 275 文件；5,426,469 字节（与派单一致） |

> **方法说明**：零命中只说明对应检索式在当前树无命中，不能证明文档事实无漂移；本报告已用结构计数、路径解析、跨文档对照发现 15 项独立问题。

---

## 4. 核对通过项（P-01…P-08，作为独立命令证据）

| 编号 | 核对内容 | 独立证据 | 结论 |
|---|---|---|---|
| P-01 | 8 个 workspace 成员与树一致 | `Cargo.toml:6-15` 8 个 member；`find crates -name Cargo.toml` 8 个；`cargo metadata` `workspace_members=8`；名称与锁文件一致 | 一致 |
| P-02 | 包数与依赖预算 | `Cargo.lock` 68 包 = 8 工作区 + 60 外部；`check-deps.py`：direct=3 / tier1=16 / tier2=60 / tier3=16 MATCH，`dependency_rust_version_compat=OK (60)`，`RESULT=PASS` | 一致 |
| P-03 | §6.6 分组计数 | `contract-baseline.md` §6.6.1=5、§6.6.2=23、§6.6.3=15；源码 `ledger/error.rs` 5、`dao-config/src/error.rs` 23、`migration/error.rs` 15 | 一致（合计 43 个新码） |
| P-04 | 许可证/SPDX/unsafe 门禁 | `check-license-policy.py`：`all_package_licenses_allowed=OK (68 packages)`、`gathered_crates=43`、双目标 metadata OK、`RESULT=PASS`；`check-spdx-headers.py` 187/187；`check-unsafe.sh` 8/8、token 0 | 一致（许可证清单仍待用户确认，脚本保留 `pending_user_confirmation=true`） |
| P-05 | CI 与 `release-checklist` C2-08 步骤 | `.github/workflows/ci.yml:27-55` 含全部 9 条：`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`、`check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py`、`check-license-policy.py`、`test-license-policy.sh`、`cargo deny --all-features ...`、`cargo audit`；仅 Linux x64，无 Windows matrix | 命令集一致；托管 run 执行结果见 G18-13 限制 |
| P-06 | 禁入物当前树 | `git ls-files` 正则 0 命中；密钥模式 0 命中 | 当前干净（忽略规则缺口见 G18-08） |
| P-07 | 旧标识零命中 | 旧登记 ID/旧哈希 0；旧仓库名仅 T-L04 规则语境 4 处；`AIxue/AIDao` 仅排除对照 | 旧标识无有效残留（新登记 ID 见 G18-14） |
| P-08 | SECURITY.md 引用抽样 | 91 条唯一 `文件:行` 全部文件存在、行范围有效；40 条内容抽样与描述一致（附录 B）；`文件:行` bad=0 | 引用有效（状态句/迁移路径陈旧见 G18-12） |

---

## 5. 局限与方法边界

1. **远端未独立读取**：`gh` 未登录、仓库私有，`git ls-remote` 认证失败；采用本地工作区 `HEAD=6be4456…`、树 `a8b4965…`、275 文件/5,426,469B 与派单元数据一致性作为远端基线代表；未修改远端、未推分支。
2. **未运行行为测试**：沙箱无 `gcc`/`cc`/`make`，`cargo test --workspace --locked --offline -- --list` exit=101（build script 编译失败），因此**不宣称测试通过**；519/528 仅为 `#[test]`/`#[cfg(feature)]`/`#[ignore]` 静态计数，实际行为归 `dsh-test-engineer` 独立验证。未运行 `verify.sh`、`test-license-policy.sh`、`cargo deny`/`cargo audit` 全量（`check-license-policy.py` 内部调用了 `cargo deny --all-features check licenses` 并成功）。
3. **工具局限**：`git check-ignore` 受沙箱全局 `/app/etc/.gitignore_global` 影响，本报告已单独读取仓库 `.gitignore`（2 行）并以 `check-ignore -v` 区分来源。
4. **计数口径差异**：D4-01/路径/缺失引用计数为本报告扫描口径，与 `T-L04` 的 `check-doc-consistency.sh` 口径可能不同（该脚本不在树中，无法复跑）；报告已标出口径，不将不同口径数字直接等同。
5. **本轮只发现不修复**：未改任何被审文件、未改他人交付物、未写密钥、未运行任何会改树的命令；工作区在写本报告前 `git status --short` 为空。

---

## 6. 建议处置顺序（供 dsh-eng-manager 路由，不代为派单）

1. **先修发布门口径（高）**：G18-13（重开 T-L04 冻结窗口、刷新 CI/D4/哈希/未闭项）＋ G18-09（决定 evidence/deliveries/脚本是否纳管）＋ G18-03（独立复跑测试裁定 518/519）。
2. **再修当前事实文档（高/中）**：G18-01（workspace-skeleton 8 成员重写/历史标注）、G18-02（ledger-format §7 60 外部包明细或降级为快照）、G18-05（链序/旧哈希）、G18-06（README 缺 dao-migrate/文档索引）。
3. **再做身份/术语/路径/忽略清理（中/低）**：G18-04、G18-07、G18-08、G18-10、G18-11、G18-12、G18-14、G18-15。
4. 修复完成后需全量重扫（治理复核不替代测试验证；安全/对外契约项按团队规范报 `dsh-eng-manager`）。

---

## 附录 A：关键命令与原始输出摘要

```text
$ git rev-parse HEAD origin/main main
6be44566bb9477b7ea39241e0722de756df6cfe6 （三者一致）
$ git rev-parse HEAD^{tree}
a8b496512d197bffb3831fbde5574e353a736117
$ git ls-files | wc -l && git ls-files | xargs wc -c | tail -1
275
5426469 total
$ cargo metadata --format-version 1 --locked --offline  → workspace_members=8
$ Cargo.lock 解析 → 68 packages = 8 workspace + 60 external
$ python3 scripts/check-deps.py → RESULT=PASS（direct=3/tier1=16/tier2=60/tier3=16 MATCH）
$ bash scripts/check-unsafe.sh → crates_checked=8, forbid=8/8, token=0, RESULT=PASS
$ python3 scripts/check-spdx-headers.py → scanned_files=187, OK (187/187), RESULT=PASS
$ python3 scripts/check-license-policy.py → packages_checked=68 (workspace=8 external=60), gathered_crates=43, RESULT=PASS
$ python3 §6.6 行计数 → 6.6.1=5 / 6.6.2=23 / 6.6.3=15
$ 静态测试属性 → #[test]=529；#[ignore]=1；feature-gated=9；默认推导 519 passed+1 ignored，all-features 528 passed+1 ignored
$ cargo test --workspace --locked --offline -- --list → exit 101（无 gcc，build script 失败）
$ 本地路径引用扫描 → 340 distinct / 990 occurrences missing（deliveries 466 / evidence 317 / docs 119 / verification 67 / fixtures 13 / scripts 5 / governance 3）
$ 旧词扫描 → 旧术语 320 行 / 35 文件；docs/rust-rewrite 74 行 / 13 文件；规范短语在 docs/rust-rewrite 0 行
$ 沙箱路径扫描 → 299 行 / 43 个 Markdown
$ SECURITY.md 引用校验 → 91 unique citations, ok=91, bad=0；40 条内容抽样通过
```

## 附录 B：`SECURITY.md` 40 条 `文件:行` 抽样核对（全部 OK）

> 核对方法：解析 `SECURITY.md` 中反引号 `path:line[-line]` 与 Markdown 链接后的“第 N–M 行”；先校验文件存在、行号范围在文件总行数内，再读取区间起始内容与上下文比对。以下为按去重后每隔一条取的 40 条（含跨文件类型：Rust/Cargo.toml/yml/sh/md）。

| # | SEC 行 | 引用 | 判定 |
|---:|---:|---|---|
| 1 | 18 | `crates/core/dao-core/src/ledger/store.rs:593-640` | OK |
| 2 | 19 | `.github/workflows/ci.yml:11-12` | OK |
| 3 | 20 | `crates/adapters/dao-plugin-sidecar/src/transport.rs:26-58` | OK |
| 4 | 20 | `crates/bins/dao-standalone/src/main.rs:3-18` | OK |
| 5 | 58 | `crates/core/dao-core/src/ledger/schema.rs:32-155` | OK |
| 6 | 61 | `crates/core/dao-core/src/ledger/schema.rs:136-155` | OK |
| 7 | 69 | `crates/core/dao-core/Cargo.toml:12-15` | OK |
| 8 | 89 | `crates/core/dao-core/src/ledger/lock.rs:122-132` | OK |
| 9 | 91 | `crates/core/dao-core/src/ledger/lock.rs:67-77` | OK |
| 10 | 99 | `crates/core/dao-core/tests/ledger_writer_lock.rs:121-168` | OK |
| 11 | 114 | `crates/core/dao-core/src/ledger/store.rs:1567-1583` | OK |
| 12 | 114 | `crates/core/dao-core/src/ledger/store.rs:851-879` | OK |
| 13 | 117 | `crates/core/dao-core/src/ledger/erasure.rs:340-346` | OK |
| 14 | 135 | `crates/core/dao-core/src/ledger/model.rs:277-299` | OK |
| 15 | 144 | `crates/core/dao-core/src/ledger/lock.rs:85-102` | OK |
| 16 | 166 | `crates/core/dao-config/src/lib.rs:12` | OK |
| 17 | 166 | `crates/core/dao-substrate/src/lib.rs:14` | OK |
| 18 | 198 | `crates/core/dao-core/src/ledger/store.rs:443-484` | OK |
| 19 | 199 | `crates/core/dao-core/src/ledger/store.rs:548-569` | OK |
| 20 | 202 | `crates/core/dao-core/src/ledger/store.rs:661-711` | OK |
| 21 | 204 | `crates/core/dao-core/src/ledger/lock.rs:5-13` | OK |
| 22 | 204 | `crates/core/dao-core/src/ledger/lock.rs:67-119` | OK |
| 23 | 205 | `crates/core/dao-core/src/ledger/error.rs:304-320` | OK |
| 24 | 206 | `crates/core/dao-core/src/ledger/erasure.rs:448-469` | OK |
| 25 | 206 | `crates/core/dao-core/src/ledger/error.rs:42-51` | OK |
| 26 | 207 | `crates/core/dao-core/src/ledger/erasure.rs:230-242` | OK |
| 27 | 208 | `crates/core/dao-core/src/ledger/lock.rs:84-102` | OK |
| 28 | 209 | `crates/core/dao-memory/src/lib.rs:21-58` | OK |
| 29 | 211 | `crates/bins/dao-migrate/src/main.rs:4-16` | OK |
| 30 | 212 | `crates/core/dao-core/src/migration/engine.rs:26-32` | OK |
| 31 | 212 | `crates/core/dao-core/src/migration/legacy.rs:4-6` | OK |
| 32 | 214 | `crates/adapters/dao-ipc-protocol/src/lib.rs:13` | OK |
| 33 | 214 | `crates/bins/dao-standalone/src/main.rs:5` | OK |
| 34 | 214 | `scripts/check-unsafe.sh:40-50` | OK |
| 35 | 216 | `crates/adapters/dao-ipc-protocol/src/lib.rs:4-13` | OK |
| 36 | 217 | `crates/core/dao-core/src/cold/sqlite_store.rs:163-203` | OK |
| 37 | 217 | `crates/core/dao-core/tests/cold_store_fixtures.rs:391-445` | OK |
| 38 | 227 | `crates/core/dao-core/src/cold/sqlite_store.rs:167-179` | OK |
| 39 | 228 | `crates/core/dao-core/src/cold/contracts.rs:410-421` | OK |
| 40 | 230 | `crates/core/dao-core/src/cold/sqlite_store.rs:229-261` | OK |

未抽样但已做范围校验的其余 51 条唯一引用同样 `bad=0`；完整校验输出为 `unique citations=91 ok=91 bad=0`。注意：`SECURITY.md:108,118,122,218` 的 `deliveries/T-I13/migration.md` 文字引用不在 `path:line` 语法集合内，已按 G18-10/G18-12 单列。

## 附录 C：缺失本地路径引用 Top 目标（按仓库根解析）

| 目标（示例） | 出现次数 | 代表位置 |
|---|---:|---|
| `evidence/deps.log` | 33 | `docs/rust-rewrite/ledger-format.md:405`、`workspace-skeleton.md:205,224` |
| `deliveries/T-I11/` | 32 | `config-extensions.md:8`、`ledger-format.md:523` |
| `deliveries/T-C01/contract-baseline.md` | 24 | `config-extensions.md:7`、`ledger-format.md:7` |
| `deliveries/T-I22/ledger-lifecycle.md` | 21 | `docs/rust-rewrite/ledger-lifecycle.md:8` |
| `deliveries/T-I10/` | 20 | `config-extensions.md:8`、`ledger-format.md:7` |
| `evidence/clean-apply.log` | 20 | `migration.md:332`、`substrate-p2-forgetting.md:147` |
| `docs/dao-rust-task-graph-routing-2026-12-19.md` | 19 | `migration.md:5`、`T-L05:8,40` |
| `docs/dao-rust-adjudication-t-g11-2026-12-20.md` | 17 | `docs/rust-rewrite/ledger-lifecycle.md:330,546` |
| `evidence/results.tsv` / `evidence/verify.log` / `evidence/baseline-sha256.log` | 12 / 12 / 6 | `T-L04/release-checklist.md` 多处 |
| `docs/contract-baseline.md` | 14 | `T-L05:127,184,229,278,309` |
| `docs/subsystems/dao-memory.md` | 12 | `T-B03/dsh-baseline-recheck.md:16,105,142` |
| `docs/rust-rewrite/contract-baseline.md` | 4 | `T-C01/contract-baseline.md:893,1376`、`T-L05:194` |
| `docs/DSH-DAO-Rust-task-graph-rev2-2026-12-20.md` | 9 | `T-L05:516,627,630,662,757` |
| `docs/rust-rewrite/ui-contract-baseline.md` | 7 | `T-C02:528,563,583,585`、`T-G20:70` |

合计：340 个不同缺失路径 / 990 处引用（按仓库根解析；未计入 `packages/experimental/...` 等外部参照包路径）。

---

[Context: 使用率约 72%；状态摘要：T-G18 只读复核完成，已生成 `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` 并同步共享盘；核心结论：8 成员/68 包/60 外部/43 gathered/§6.6=5+23+15 等结构事实可复现，但 workspace-skeleton/ledger-format 严重陈旧、测试数 518 vs 519、发布门脚本与证据缺失、340 个缺失路径引用、旧术语 320 行/35 文件、`.gitignore` 仅覆盖 target/；共 15 条发现（高 5、中 9、低 1）。压缩建议：保留本报告、附录 B 抽样结果与 P-01～P-08 通过项，后续修复按 G18-01/02/03/09/13 优先派单。]
