# DSH-DAO 来源与许可登记台账（T-L01）

| 项 | 值 |
|---|---|
| 任务卡 | T-L01 来源与许可登记 |
| 责任角色 | 后端 |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 唯一主交付物 | `deliveries/T-L01/T-L01-source-license-registry.patch`（可干净应用补丁 + 手工步骤） 【外部历史】 |
| 基线起点 | 最终发布链 `T-I10 → T-I11 → T-I22 → T-I12（f67907e8…）→ T-I16 修订件（e03ba31f…）→ T-L03 v4（8ea044d5…）→ T-I14（650d533f…）→ T-I15（aa9692e6…）→ T-I23（74e18c59…）→ T-I24（11ecf0a9…）→ T-I25（a7af5c40…）→ T-I17（fc7b31e5…）→ T-I13（aafc214c…）→ T-I18（106a489e…）`；T-B04 不再作为发布链步骤，许可证策略与脚本由 T-L03 承接；源文件 SPDX 头由 T-L03 v4 门禁/一次性补齐提供，T-L01 只登记与核验（详见 §4.2、§10） |
| 仓库状态 | `tansuo12/DSH-aixue-memory` 当前为私有仓库，接入中；公开时点待定（留白）；根仓库只读、不合并；按补丁 + 手工步骤交付 |
| 状态声明 | **未获法律批准；当前为私有仓库（公开时点待定）；T-L04 本轮不要求签字/不做发布判定**；本文件是工程来源与许可登记，不构成法律意见；**两时点取证与 NOTICE 已收口；许可证白名单/拒绝族仍待用户最终确认** |

---

## 1. 结论

1. **自有代码**：本项目自有代码自首个提交起采用 MIT；根目录 `LICENSE` 已含 `Copyright (c) 2026 DSH-DAO` 与联系方式行 `Contact: aixue.me/583208922@qq.com`；各 crate `Cargo.toml` 声明 `license = "MIT"`。
2. **上游 DSH 派生关系**：本仓库包含基于 DeepSeek Harness（DSH）DAO 记忆插件与相关包的派生部分（derived work），以 Rust 重写实现；`crates/core/dao-core/src/ledger/` 与 `crates/core/dao-core/src/cold/` 下 DSH 派生/对齐代码的 4 行头（含上游版权声明）由 T-L03 v4 统一补齐；`NOTICE`、`licenses/` 由 T-L01 登记。
3. **Q5 两件事分开记录**：
   - **两时点取证与 NOTICE（已收口）**：
     - **MIT 时点**：历史非官方 TS 包快照压缩包 `dao-rust-handoff-2026-12-19.zip`（sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`，2026-12-19），历史非官方 TS 包快照（9 个 TS 包）均 `license: MIT`；本项目自有代码自首个提交起 MIT；官方公开基线 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` 与 `dsh-v0.3.0-rc.4`（`22a53e17f6b4c38096bfa655da76c46f2f9887b3`）的 `LICENSE` 亦为 MIT，版权行 `Copyright (c) 2026 DeepSeek`。
     - **BSD-3 时点**：DSH 官方 LICENSE 历史中最后一个 BSD-3 提交为 `b67e81ac97647270b3002d78532baf3a5b68cbc3`（提交日期 `2026-06-10T22:58:56+08:00`），该提交 `LICENSE` 为 BSD 3-Clause License，版权行原文 `Copyright (c) 2026, DeepSeek`；随后 `c905c4694e317eff1f529f0fed047c2ce202d11a`（`2026-08-13T13:07:24+08:00`，“Adopt MIT for DSH packages”）改为 MIT。BSD-3 全文与版权行已落地到 `licenses/DSH-BSD-3-Clause.txt`。
     - NOTICE 与两份 license 全文已按上述两时点事实落地。
   - **许可证清单（未收口，仍待用户最终确认）**：`deny.toml` 白名单/拒绝族按 rev2 保留 T-L01/T-VL01 的「待用户最终确认」标记；T-L04 本轮不要求签字/不做发布判定（历史 PENDING 留档外置）；本任务不代替用户批准，也不构成法律意见。
4. **NOTICE**：根目录 `NOTICE` 已写清 DSH 派生关系、MIT 与 BSD-3 两个时点、第三方/借鉴署名，并明确不隶属、不主张官方认可或官方背书（not affiliated with, endorsed by, or sponsored by）。
5. **三处审计**：借鉴清单、版权头、依赖清单逐项结果见 §4；未决项见 §5。借鉴清单与直接依赖中未发现 GPL/AGPL/无许可证代码；无清理动作；传递 npm 依赖等未核项已逐条列明。
6. **头归属与 manifest 补齐**：源文件 SPDX/版权头事实由 T-L03 v4 的 `check-spdx-headers.py` 动态门禁与一次性补齐统一维护（T-L01 不复制该职责、不维护第二套头计数，主补丁已删除全部既有源文件头 hunk）；manifest 不在 T-L03 扫描范围，由补充补丁 `T-L01-manifest-headers.patch` 覆盖当前链仍缺头的 manifest（根 `Cargo.toml`、`crates/core/dao-core/Cargo.toml`、`crates/bins/dao-migrate/Cargo.toml`、`rust-toolchain.toml`），其余 manifest 头由各交付自带；T-L01 的 `check-license-registry.py` 收敛为 provenance 分类 + 派生声明核验；逐项见 §4.2。
7. **不得宣称**：本任务未获法律批准；当前为私有仓库（公开时点待定），T-L04 本轮不要求签字/不做发布判定；`cargo check`/`cargo test` 通过只代表工程校验，不等同法律或发布批准。

---

## 2. 上游基线与 LICENSE 历史查证

### 2.1 官方基线与历史非官方 TS 包快照

| 项 | 值 | 依据 |
|---|---|---|
| 官方仓库 | `https://github.com/deepseek-ai/deepseek-harness` | 公开可达，本机 clone 复核 |
| 官方最新 commit | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` | `git rev-parse HEAD`；提交时间 `2026-12-17T19:31:37+08:00` |
| 根版本 | `0.3.0-rc.4` | 上游根 `package.json` |
| 最近 tag | `dsh-v0.3.0-rc.4` = `22a53e17f6b4c38096bfa655da76c46f2f9887b3` | 上游 tag 列表 |
| 历史非官方 TS 包快照 | `dao-rust-handoff-2026-12-19.zip`；sha256 `bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c`；2026-12-19 | `sha256sum` |
| 历史非官方 TS 包快照源提交 | `f021872327827989da576a8d7e58def98444ec55` 在公开仓库**不可达**（fetch exit 128 `not our ref`，commit 页 404） | 既有 T-B03 证据；本任务不编造其官方元数据，仅登记历史非官方 TS 包快照自述 |
| 历史非官方 TS 包快照内容 | 历史非官方 TS 包快照（9 个 TS 包）均声明 `"license": "MIT"`；179 个源码文件、80 个 spec | 逐包解析 `package.json` 与文件扫描 |

### 2.2 DSH 官方 LICENSE 历史（`git log --follow --format='%H %ad %s' --date=iso -- LICENSE`）

```text
c905c4694e317eff1f529f0fed047c2ce202d11a 2026-08-13 01:46:57 +0800 Adopt MIT for DSH packages
b67e81ac97647270b3002d78532baf3a5b68cbc3 2026-06-10 22:57:44 +0800 Initialize repo with README, AGENTS.md, and CLAUDE.md symlink
```

逐个提交 `git show <sha>:LICENSE` 判定：

| 提交 | 提交日期（`%cI`） | 主题 | LICENSE 类型 | 版权行（原文逐字） | LICENSE sha256 | 判定 |
|---|---|---|---|---|---|---|
| `b67e81ac97647270b3002d78532baf3a5b68cbc3` | `2026-06-10T22:58:56+08:00`（author date `2026-06-10T22:57:44+08:00`） | Initialize repo with README, AGENTS.md, and CLAUDE.md symlink | BSD 3-Clause License | `Copyright (c) 2026, DeepSeek` | `016b90d00affcf71474b7b279100cdee80564014f57482f56d55ca0608219c99` | **LICENSE 历史中最后一个 BSD-3 提交** |
| `c905c4694e317eff1f529f0fed047c2ce202d11a` | `2026-08-13T13:07:24+08:00` | Adopt MIT for DSH packages | MIT License | `Copyright (c) 2026 DeepSeek` | `ebb4f09972aee8608be255debaf78451a68e95c290f55c240dec2ecfa16ea6be` | MIT 起点；`HEAD` 与 tag `dsh-v0.3.0-rc.4` 同哈希 |

判定依据片段（`b67e81ac97647270b3002d78532baf3a5b68cbc3:LICENSE` 原文开头）：

```text
BSD 3-Clause License

Copyright (c) 2026, DeepSeek

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
```

补充证据：`c905c469` 的父提交 `e5819569f42cd46e4dbee0bd2918e7b444cafd13` 的 `LICENSE` 仍为 BSD 3-Clause；最早 tag `dsh-v0.1.0-rc.7` 为 `2026-08-17T19:03:17+08:00`（在 MIT 切换之后），BSD-3 期间无 tag。以上均为 git 只读查证结果，不推测未查到的元数据。

---

## 3. 许可登记与文件放置

### 3.1 许可登记表

| 对象 | 许可 | 版权行 | 落地文件 |
|---|---|---|---|
| DSH-DAO 自有代码 | MIT | `Copyright (c) 2026 DSH-DAO`；联系方式 `aixue.me/583208922@qq.com` | `LICENSE` |
| DSH 上游（MIT 时点） | MIT | `Copyright (c) 2026 DeepSeek` | `licenses/DSH-MIT.txt` |
| DSH 上游（BSD-3 时点） | BSD 3-Clause | `Copyright (c) 2026, DeepSeek` | `licenses/DSH-BSD-3-Clause.txt` |
| DSH 派生/对齐实现 | MIT（上游 MIT 时点；同时登记 BSD-3 时点） | 文件头 `Copyright (c) 2026 DSH-DAO` + `upstream Copyright (c) 2026 DeepSeek` | `crates/core/dao-core/src/ledger/*.rs` 文件头；`NOTICE` |
| 上游 vendor 基础库（Cordis/Schemastery 等，仅 TS 参照依赖） | MIT | `Copyright (c) 2021-present Shigma`（`vendor/http` 为 `2020-present`） | `NOTICE` 第四节省 2；台账 §4.1 |

### 3.2 本补丁新增/修改文件与放置路径

| 路径（仓库根相对） | 类型 | 放置位置 | 说明 |
|---|---|---|---|
| `NOTICE` | 新增 | 仓库根 | DSH 派生关系、MIT/BSD-3 两时点、第三方署名、非官方背书声明 |
| `licenses/DSH-MIT.txt` | 新增 | `licenses/` | 上游 MIT 全文（`9e7a095` / `22a53e17` 原文） |
| `licenses/DSH-BSD-3-Clause.txt` | 新增 | `licenses/` | 上游 BSD-3 全文与版权行（`b67e81ac` 原文） |
| `docs/rust-rewrite/license-provenance.md` | 新增 | `docs/rust-rewrite/` | 本台账：来源、时点、三处审计、未决项、应用/校验命令 |
| `scripts/check-license-registry.py` | 新增 | `scripts/` | 来源/许可登记核验 + provenance 分类与派生声明核验；头部存在性复用 T-L03 `check-spdx-headers.py`（不维护第二套头计数） |
| `T-L01-manifest-headers.patch`（补充补丁） | 独立补丁 | `deliveries/T-L01/` | 为当前链仍缺头的 4 个 manifest 加头；不并入本主补丁 【外部历史】 |
| `LICENSE` | 校验（未改动） | 仓库根 | 已满足 `Copyright (c) 2026 DSH-DAO` 与联系方式行要求 |

> 本主补丁仅新增 5 个文件（`NOTICE`、两份 license 全文、台账、registry 脚本），不修改任何既有源文件、脚本、`Cargo.lock`、`deny.toml` 或业务逻辑；无二进制文件。**头部事实由 T-L03 `check-spdx-headers.py` 维护，T-L01 不复制该职责、不逐文件加头。** 补充补丁 `T-L01-manifest-headers.patch` 单独负责 manifest 头。

---

## 4. 三处审计

### 4.1 审计 A：借鉴清单（借用/派生/第三方代码）

| # | 来源/对象 | 许可以及署名 | 在本仓库的用途/状态 | 结果 |
|---|---|---|---|---|
| A-01 | DeepSeek Harness 官方仓库（`9e7a095…`，`0.3.0-rc.4`，tag `22a53e17…`） | MIT（`Copyright (c) 2026 DeepSeek`）；BSD-3 时点 `b67e81ac…`（`Copyright (c) 2026, DeepSeek`） | 行为、契约与实现参照；本仓库包含基于 DSH 的派生部分（derived work）；`crates/core/dao-core/src/ledger/` 与 `src/cold/` 为 DSH 派生/对齐实现，已加文件头；`NOTICE` + `licenses/` 保留署名 | 通过（登记完整） |
| A-02 | 历史非官方 TS 包快照压缩包（9 个 TS 包） `dao-rust-handoff-2026-12-19.zip`（2026-12-19） | 9/9 历史非官方 TS 包 `package.json` 声明 MIT；无 GPL/AGPL/无许可证声明 | 行为与测试契约参照；未编译进 Rust workspace；`NOTICE` 保留来源 | 通过（有未决，见 §5） |
| A-03 | DSH 上游 vendor 基础库：Cordis、Schemastery 等（仅历史非官方 TS 包依赖） | MIT，`Copyright (c) 2021-present Shigma`；上游 commit 见其 `vendor/README.md` | 仅作为 TS 参照依赖出现；未复制进 Rust 工作区；`NOTICE` 保留署名 | 通过 |
| A-04 | DSH 上游 `native/system`（BSD-3，`Copyright (c) 2026, node-addon-landlock-run contributors`） | BSD-3-Clause | 不在历史非官方 TS 包快照（9 个 TS 包）与依赖链内；未复制、未引用；仅扫描记录 | 不触发署名义务；如后续引入须补登记 |
| A-05 | 上游 `THIRD_PARTY_NOTICES.md` 中 `@deepseek-ai/libreoffice-kit`（MPL-2.0）等组件 | MPL-2.0 等 | 不在历史非官方 TS 包快照（9 个 TS 包）的声明依赖/源码导入中；未借用 | 不触发；如后续借用须登记或隔离 |
| A-06 | 第三方外部直接依赖（历史非官方 TS 包声明） | zod 4.6.6 MIT；`@modelcontextprotocol/server` 2.2.0 MIT；`@modelcontextprotocol/client` 2.2.0 MIT；react/react-dom 19.3.1 MIT；clsx 2.1.1 MIT；`@testing-library/react` 16.3.3 MIT | 仅历史非官方 TS 包声明；Rust 工作区未引入运行时 npm 依赖（新增为 0） | 通过（署名与许可已登记） |
| A-07 | GPL/AGPL/无许可证代码扫描 | — | 扫描历史非官方 TS 包快照源码/`package.json`（SPDX、Copyright、GPL/AGPL/LGPL/UNLICENSED 关键字）0 命中；直接声明依赖无 GPL/AGPL/无许可证 | 未发现需清理项 |

**历史非官方 TS 包快照（9 个 TS 包）逐项结果**：

| 包（`packages/experimental/`） | package.json license | 源码文件 | spec 文件 | 依赖（deps/peer/dev） | 结果 |
|---|---|---:|---:|---|---|
| `client-ui-dao-memory` | MIT | 20 | 6 | 2/2/20 | 通过 |
| `dao-agent-bundle` | MIT | 2 | 1 | 16/1/1 | 通过 |
| `dao-bundle` | MIT | 1 | 0 | 5/1/1 | 通过 |
| `dao-memory` | MIT | 100 | 47 | 2/9/24 | 通过 |
| `dao-memory-cold` | MIT | 19 | 9 | 2/2/5 | 通过 |
| `dao-memory-mcp` | MIT | 6 | 3 | 9/3/6 | 通过 |
| `dao-memory-store` | MIT | 14 | 7 | 3/2/2 | 通过 |
| `dao-substrate` | MIT | 15 | 6 | 0/5/5 | 通过 |
| `dao-tier-b-preview` | MIT | 2 | 1 | 0/1/1 | 通过 |
| **合计** | **9/9 MIT** | **179** | **80** | — | **通过** |

补充核查：包源码导入的 `@deepseek-ai/*` 宿主包去重 46 个，在官方基线 `9e7a095…` 的 `package.json` 全部 `license: MIT`（46/46）；`@deepseek-ai/*` 源码导入未发现其他许可声明。源码内未发现 SPDX/Copyright 文件头（历史非官方 TS 包快照仅以 `package.json` 声明 MIT），已作为未决项记录（§5）。

### 4.2 审计 B：版权头（职责分工）

- **头部事实归属 T-L03**：源文件 SPDX/版权头由 **T-L03 v4** 维护：`scripts/check-spdx-headers.py` 动态门禁扫描 `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`（排除 `target/` 与 `tests/fixtures/`），并负责一次性补齐与后续新增文件的头覆盖；**扫描范围、文件计数与门禁结论以 T-L03 交付及其门禁输出为准**。T-L01 不复制该职责、**不在台账维护第二套头计数**，也不修改任何既有源文件头。
- **T-L01 职责收敛**：`scripts/check-license-registry.py` 只做两件事：
  1. **来源/许可登记核验**：校验 `LICENSE`、`NOTICE`、两份上游 license 全文与台账必需项；
  2. **provenance 分类 + 派生声明核验**：直接调用 `scripts/check-spdx-headers.py` 复用头部存在性结论，并复用其 `source_files()` 同一扫描规则；仅对 `crates/core/dao-core/src/ledger/`、`crates/core/dao-core/src/cold/` 的 DSH 派生文件核验 `DSH-derived`、`DeepSeek Harness`、`Copyright (c) 2026 DeepSeek` 声明，输出 `own`/`dsh_derived` 分类（逐文件见 `evidence/provenance-classification.tsv`）。 【外部历史】
- **CI 接线**：由 **T-L04 发布脚本**承担（已裁定），T-L01 不改 CI。
- **T-I12**：新增 `.rs` 由 T-L03 v4 统一补头并纳入其门禁；`crates/core/dao-core/tests/fixtures/` 下 `.mjs` 生成脚本与 `.json` 数据按 T-L03 门禁排除规则不扫描、不写头，保持夹具原样。
- **T-I16**：新增文件由 T-I16 自带头，不重复处理。
- **链上后续交付（T-I14/T-I15/T-I23/T-I24/T-I25/T-I17/T-I13/T-I18）**：新增/修改源文件均纳入 T-L03 `check-spdx-headers.py` 动态门禁并全部通过；T-L01 不复制头事实、不维护第二套头计数。
- **manifest**：不在 T-L03 扫描范围；当前链 10 个 manifest 中，`crates/core/dao-config/Cargo.toml`、`dao-substrate`、`dao-memory`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone` 已由各交付自带头；补充补丁 `T-L01-manifest-headers.patch` 仅为仍缺头的根 `Cargo.toml`、`crates/core/dao-core/Cargo.toml`、`crates/bins/dao-migrate/Cargo.toml`、`rust-toolchain.toml` 加头（`evidence/manifest-header-audit.tsv`）。 【外部历史】

**覆盖表（哪些有头 / 哪些有意不写 / 依据）**：

| 范围 | 路径 | 有头？/ 事实归属 | 依据 |
|---|---|---|---|
| 源文件（T-L03 门禁范围） | `crates/**/*.rs`、`scripts/**/*.py`、`scripts/**/*.sh`（排除 `tests/fixtures/`、`target/`） | 是；结论与计数以 T-L03 `check-spdx-headers.py` 为准 | T-L03 v4 动态门禁/一次性补齐 + T-I16 自带 + L01 新脚本自带；T-L01 只复用结论 |
| DSH 派生实现 | `crates/core/dao-core/src/ledger/*.rs`、`src/cold/*.rs` | 是（4 行头含上游声明） | T-L03 v4 补齐；T-L01 registry 仅核验派生声明 |
| T-I12 测试与夹具 | `tests/cold_*.rs`；`tests/fixtures/*.mjs`、`cold-number-golden.json` | `.rs` 由 T-L03 v4 覆盖；fixtures 有意不写 | T-L03 门禁排除 `tests/fixtures/`；夹具数据/生成脚本保持原样 |
| T-I16 新件 | `crates/core/dao-config/` 的 `.rs` 与 `Cargo.toml` | 是 | T-I16 自带；不重复处理 |
| T-L03 脚本 | `scripts/check-spdx-headers.py` 等 | 是 | T-L03 v4 自带 |
| 既有 manifest | 根/成员 `Cargo.toml`、`rust-toolchain.toml`（10 个） | 是 | 6 个由各交付自带；4 个仍缺头者由补充补丁 `T-L01-manifest-headers.patch` 加头；manifest 不在 T-L03 扫描范围 |
| 生成锁文件 | `Cargo.lock` | 有意不写 | Cargo 生成并重写；许可证元数据在 `Cargo.toml`/crate 元数据 |
| T-L03 管理配置/CI | `deny.toml`、`.github/workflows/ci.yml` | 有意不写 | 属 T-L03 维护范围，已有策略/CI 说明头 |
| 许可/声明文本 | `LICENSE`、`NOTICE`、`licenses/DSH-MIT.txt`、`licenses/DSH-BSD-3-Clause.txt` | 不适用（自身含版权/许可原文） | 须逐字保留，不能插入 SPDX 注释破坏原文 |
| 文档 | `README.md`、`docs/**/*.md` | 有意不写 | 文档非源文件/manifest；许可由根 `LICENSE`/`NOTICE`/台账覆盖 |

许可/声明文件：`LICENSE`（MIT，`Copyright (c) 2026 DSH-DAO` + 联系方式）、`NOTICE`、`licenses/DSH-MIT.txt`（`Copyright (c) 2026 DeepSeek`）、`licenses/DSH-BSD-3-Clause.txt`（`Copyright (c) 2026, DeepSeek`）均已校验；T-L01 主补丁不包含任何既有源文件头 hunk。

### 4.3 审计 C：依赖清单

#### C-1 Rust 工作区依赖（`Cargo.toml` + `Cargo.lock`，当前链由 T-L03 承接 T-B04 策略）

- 当前最终链的 `Cargo.toml`/`Cargo.lock` 依赖图由 `python3 scripts/check-license-policy.py` 实测：工作区成员 8 个（`dao-core`、`dao-config`、`dao-substrate`、`dao-memory`、`dao-ipc-protocol`、`dao-plugin-sidecar`、`dao-standalone`、`dao-migrate`）；依赖图全部包（`all_package_licenses_allowed=OK (68 packages)`）与 `cargo deny --all-features check licenses` 采集的 43 个 crate 全部通过 T-L03 的 MIT 兼容宽松白名单（MIT/Apache-2.0/BSD-2-Clause/BSD-3-Clause/ISC/Zlib/Unicode-3.0），未发现 GPL/AGPL/无许可证。
- 完整逐包名称/版本/许可证表达式与判定以 `evidence/license-policy.log` 为准（单一事实源，本台账不再维护第二套包清单）；脚本退出码 0，`RESULT=PASS`，`pending_user_confirmation=true`。 【外部历史】
- 许可证清单/拒绝族状态仍「待用户最终确认」（T-L04 本轮不要求签字/不做发布判定；历史 PENDING 留档外置）；本任务不改 `deny.toml`。

#### C-2 历史非官方 TS 包依赖（历史非官方 TS 包快照 `package.json`，仅参照，不进入 Rust 构建）

| 类别 | 清单 | 结果 |
|---|---|---|
| 历史非官方 TS 包快照（9 个 TS 包） | 均 `license: MIT`；直接依赖合计见 §4.1 逐包表 | 通过 |
| 宿主导包 | 源码/依赖涉及的 `@deepseek-ai/*` 去重 46 个，官方基线 `9e7a095…` 全部 MIT | 通过（46/46） |
| 外部直接依赖（runtime） | `zod 4.6.6` MIT；`@modelcontextprotocol/server 2.2.0` MIT（npm registry 版本核验） | 通过 |
| 外部直接依赖（dev） | `@modelcontextprotocol/client 2.2.0` MIT；`react 19.3.1` MIT；`react-dom 19.3.1` MIT；`clsx 2.1.1` MIT；`@testing-library/react 16.3.3` MIT | 通过 |
| 未声明/传递依赖 | 1 处 spec 导入 `vitest` 未在历史非官方 TS 包快照 `package.json` 声明（依赖宿主根）；历史非官方 TS 包快照无 `pnpm-lock.yaml`，npm 传递依赖许可证不可核 | **未决（§5）** |
| GPL/AGPL/无许可证 | 声明依赖与历史非官方 TS 包快照源码扫描未发现 | 未发现需清理项 |
| UI 新增运行时 npm 依赖 | Rust 重写不新增（0） | 通过 |

---

## 5. 未决项与风险（逐条）

1. **许可证清单仍未获最终批准**：`deny.toml` 的白名单与 Rust 依赖许可结论沿用 T-L03（承接 T-B04 策略）的「待用户最终确认」；本任务不代替用户批准，也不构成法律意见。
2. **当前为私有仓库（公开时点待定）**：本轮仅完成来源与许可工程登记；未获法律审查/批准；T-L04 本轮不要求签字/不做发布判定，不得宣称已获法律批准。
3. **历史非官方 TS 包快照源提交不可达**：`f021872327827989da576a8d7e58def98444ec55` 在官方公开仓库不可达（既有证据：`git fetch` exit 128 `not our ref`、commit 页 404）；本台账只引用历史非官方 TS 包快照自述与文件内容，不编造其官方元数据，也无法独立核验其上游归属。
4. **历史非官方 TS 包无 lockfile**：历史非官方 TS 包快照未包含 `pnpm-lock.yaml`/根 `package.json`，历史非官方 TS 包快照的 npm 传递依赖许可证与 `vitest` 归属未能逐项核验；如需完整依赖审计，需用户补充 lockfile 或待相关 TS 代码纳入可审计源后复核。
5. **历史非官方 TS 包快照文件级版权头缺失**：9 个历史非官方 TS 包仅在 `package.json` 声明 MIT，源码无逐文件版权头；历史非官方 TS 包快照为只读输入，未修改；本项目 Rust 实现头由 T-L03 v4 门禁/补齐提供，T-L01 仅登记核验。
6. **上游非 MIT 第三方组件需按需登记**：官方上游存在 `native/system`（BSD-3，node-addon-landlock-run contributors）与 `@deepseek-ai/libreoffice-kit`（MPL-2.0）等组件，未进入历史非官方 TS 包快照（9 个 TS 包）、未复制/引用；后续如借用须先登记并按合规要求处理。
7. **后续交付的增量扫描**：后续交付新增源文件由 T-L03 `scripts/check-spdx-headers.py` 动态门禁自动纳入；T-L01 只在需要时增量核验 own/dsh_derived 分类，不逐文件改头。
8. **BSD-3 时点口径**：按用户 2026-12-20 授权，以 LICENSE 历史中最后一个 BSD-3 提交 `b67e81ac…` 原文记录；若用户后续改变对外登记口径，需同步更新 `NOTICE`、`licenses/DSH-BSD-3-Clause.txt` 与本台账。

---

## 6. 交付物与证据清单

| 交付件 | 路径（本任务交付区） | 说明 |
|---|---|---|
| 唯一主交付物补丁 | `deliveries/T-L01/T-L01-source-license-registry.patch` | rebase 到最终链；只新增 5 个许可/登记文件，无既有源文件头 hunk 【外部历史】 |
| 来源许可头补充补丁 | `deliveries/T-L01/T-L01-manifest-headers.patch` | 当前链仍缺头的 4 个 manifest 加头 【外部历史】 |
| 本台账副本 | `deliveries/T-L01/license-provenance.md` | 与补丁内 `docs/rust-rewrite/license-provenance.md` 逐字节一致 【外部历史】 |
| 文件清单/哈希 | `deliveries/T-L01/FILES.tsv`、`SHA256SUMS.txt` | 交付件清单与校验和 【外部历史】 |
| 证据日志 | `deliveries/T-L01/evidence/` | 全链 apply/reverse、registry/SPDX 门禁、构建/测试、头归属扫描、依赖、链位置事实、校验和 【外部历史】 |

---

## 7. 应用命令（手工步骤）

前置：仓库工作区处于最终发布链 `T-I10 → T-I11 → T-I22 → T-I12（f67907e8…）→ T-I16 修订件（e03ba31f…）→ T-L03 v4（8ea044d5…）→ T-I14（650d533f…）→ T-I15（aa9692e6…）→ T-I23（74e18c59…）→ T-I24（11ecf0a9…）→ T-I25（a7af5c40…）→ T-I17（fc7b31e5…）→ T-I13（aafc214c…）→ T-I18（106a489e…）` 依次应用后的基线（T-B04 不在链内，由 T-L03 承接）。

```bash
# 主补丁（仅 5 个新文件：NOTICE、两份 license、台账、registry 脚本）
git apply --check /path/to/T-L01-source-license-registry.patch
git apply /path/to/T-L01-source-license-registry.patch

# 补充补丁（当前链仍缺头的 4 个 manifest 加头）
git apply --check /path/to/T-L01-manifest-headers.patch
git apply /path/to/T-L01-manifest-headers.patch
```

手工步骤等价操作：只新增 `NOTICE`、`licenses/DSH-MIT.txt`、`licenses/DSH-BSD-3-Clause.txt`、`docs/rust-rewrite/license-provenance.md`、`scripts/check-license-registry.py`；不再修改任何既有源文件。补充补丁为当前链仍缺头的 4 个 manifest 加 2 行头。无二进制、无 lock 文件变更。

---

## 8. 校验命令

```bash
# 1) 来源/许可登记与头分类核验（本任务主校验）
python3 scripts/check-license-registry.py

# 2) T-L03 v4 SPDX 头动态门禁与许可证策略
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh

# 3) 代码与安全约束回归
bash scripts/check-unsafe.sh
cargo check --workspace --all-targets --locked
cargo test --workspace --locked

# 4) 全量本地校验（需要 cargo-deny / cargo-audit；执行 T-L03 步骤）
bash scripts/verify.sh
```

预期：`check-license-registry.py` 输出 `header_existence=reused scripts/check-spdx-headers.py exit=0`、`provenance_classification=own|dsh_derived`、`dsh_derived_declarations=OK`、`RESULT=PASS`；`check-spdx-headers.py` 的扫描/计数/门禁结论以 T-L03 门禁输出为准（原始输出见 `evidence/check-spdx-headers.log`）；`check-license-policy.py` 输出 `RESULT=PASS`；`cargo test` 记录真实 passed/ignored。 【外部历史】

---

## 9. 不写入密钥/个人数据说明

- 本任务未写入任何密钥、token、`.env*`、个人数据或未脱敏日志。
- 本仓库仅按要求在 `LICENSE`/`NOTICE`/源文件头/本台账中包含用户指定的公开联系方式 `aixue.me/583208922@qq.com` 与版权行；未包含其他个人邮箱、用户名或凭据。
- 证据文件仅包含公开仓库 commit/标签/许可文本、公开 npm registry 许可字段与构建命令输出；上游 commit 只记录哈希、时间与主题，不记录作者邮箱。

---

## 10. 链位置与冲突事实

> 本节记录 2026-12-20 最终 rebase（T-L03 v4 最终链）后的事实；不修改 T-I12 / T-I16 / T-L03 交付物。

### 10.1 最终发布链与 T-B04 处置

- 最终发布链：`T-I10 → T-I11 → T-I22 → T-I12（T-I12-cold-index.patch sha256 f67907e89e5d109174e3c85ba9095a6391065751bf4c9330e488c551d3b9ae96）→ T-I16 修订件（T-I16-config-extensions.patch sha256 e03ba31fa7f30b8a9811140d7f6fefeb9327f0875b68c524ae152e04a58dc5b6）→ T-L03 v4（T-L03-ci-gate.patch sha256 8ea044d5a0111952c35ef2f98ba5d1cd58fe0335c429137c794bc1df90edd562）→ T-I14（650d533f…）→ T-I15（aa9692e6…）→ T-I23（74e18c59…）→ T-I24（11ecf0a9…）→ T-I25（a7af5c40…）→ T-I17（fc7b31e5b5dcbe9f59c8a2ea6bb7c5590693c201c08da9df2759245bf2582b9c）→ T-I13（aafc214c6d33431685d8bfa80bb25fb64cb26d8548a3bbb8aa8871ea79f1a408）→ T-I18（106a489e4330db89fdee6eb25c1c020128d3df890aecdbb91a502f585d1ee1ed）→ T-L01 主补丁 → T-L01 补充补丁`。
- **T-B04 不再作为发布链步骤**：许可证策略/脚本与 SPDX 头门禁由 T-L03 承接。历史事实保留：T-B04 与 T-I16 在 `README.md` 双向冲突（`T-I16 → T-B04` 为 `README.md:16`；`T-B04 → T-I16` 为 `README.md:1`）。

### 10.2 主补丁 rebase 结果（去重）

- T-L03 v4 一次性给 44 个既有源文件补齐 SPDX/版权头并新增动态门禁；与此重复的逐文件加头 hunk 已从主补丁全部删除。
- 主补丁现在仅新增 5 个文件：`NOTICE`、`licenses/DSH-MIT.txt`、`licenses/DSH-BSD-3-Clause.txt`、`docs/rust-rewrite/license-provenance.md`、`scripts/check-license-registry.py`；不改 T-L03 / T-I12 / T-I16 任何既有文件。
- 主补丁在当前最终链上 `git apply --check` / `git apply` 与逆序 `-R --check` 均退出 0；补充补丁已按当前链重卷（仅覆盖仍缺头的 4 个 manifest），叠加后同样通过。
- 头归属：T-L03 v4 负责提供、一次性补齐与动态门禁（头部扫描范围、计数与结论以 T-L03 `check-spdx-headers.py` 输出为准）；T-L01 registry 只负责登记、provenance 分类与派生声明核验，不维护第二套头计数；manifest 由补充补丁负责。原始输出见 `evidence/full-chain-apply.log`、`evidence/full-chain-reverse.log`、`evidence/check-spdx-headers.log`、`evidence/verification-summary.log`。 【外部历史】

---

## 11. N-API 依赖 provenance 补充（2026-12-21）

> 本节仅追加 2026-12-21 引入 `dao-napi` 后的依赖来源事实；不修改 T-L01 历史登记与统计口径。
> 许可证策略仍保持 `pending_user_confirmation=true`，白名单/拒绝族待用户最终确认，不构成法律批准。

2026-12-21 按用户指令引入 N-API（`crates/adapters/dao-napi`），`cargo metadata --locked
--all-features --offline` 与 `python scripts/check-license-policy.py` 的当前结果：

- 外部包：87 个（T-L01 历史为 68 个）；`gathered_crates=66`；workspace 成员 10 个，
  外部依赖 77 个；依赖预算 80（tier1 35/80、tier2 77/80、tier3 35/80）；
  `all_package_licenses_allowed=OK (87 packages)`，target graph Linux x64 / Windows x64 均 OK。
- N-API 直接依赖：

| crate | 版本 | 许可 | 用途 |
|---|---|---|---|
| `napi` | 2.16.17 | MIT | N-API 绑定（`dao-napi`） |
| `napi-derive` | 2.16.13 | MIT | JS 导出宏 |
| `napi-build` | 2.2.1 | MIT | `build.rs` 链接配置（`napi-derive-backend` 1.0.75 MIT、`napi-sys` 2.4.0 MIT） |

- 相关新增传递依赖（均命中白名单）示例：`convert_case` 0.6.0 MIT、`libloading` 0.8.9 ISC、
  `semver` 1.0.28 MIT OR Apache-2.0、`syn` 2.0.119/3.0.10 MIT OR Apache-2.0、`proc-macro2`
  1.0.107 MIT OR Apache-2.0、`quote` 1.0.47 MIT OR Apache-2.0、`regex` 1.13.2 MIT OR
  Apache-2.0、`regex-automata` 0.4.19 MIT OR Apache-2.0、`regex-syntax` 0.8.12 MIT OR
  Apache-2.0、`aho-corasick` 1.1.5 Unlicense OR MIT、`memchr` 2.8.4 Unlicense OR MIT、
  `bitflags` 2.13.2 MIT OR Apache-2.0、`cfg-if` 1.0.5 MIT OR Apache-2.0、`unicode-ident`
  1.0.27 (MIT OR Apache-2.0) AND Unicode-3.0、`unicode-segmentation` 1.13.3 MIT OR
  Apache-2.0、`windows-sys` 0.61.2/0.52.0 MIT OR Apache-2.0。
- 2026-12-21 门禁复核：`check-license-policy.py` PASS（87 packages / gathered 66 / 预算内）；
  `test-license-policy.sh` PASS（正对照 + GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL 负样例拒绝）；
  `cargo deny --all-features --log-level info check licenses bans sources` PASS（0 errors/warnings）。
  advisories/audit 的本机镜像证据见 `napi-integration.md` §5.1；不声称使用官方在线 advisory-db。
- 随 N-API 打包的 5 个官方实验包（`@deepseek-ai/dsh-dao-memory`、`dsh-dao-memory-cold`、
  `dsh-dao-memory-store`、`dsh-dao-substrate`、`dsh-client-ui-dao-memory`，版本
  `0.3.0-rc.2`）均为 `MIT`；仅作为 tarball 的 `bundledDependencies` 内嵌，不新增 npm 拉取依赖，
  也不改变本仓库 MIT 许可。
