# governance/ 与 verification/ 清理补丁交付清单

- 状态：**待用户应用**（未推送、未建 PR、未改写历史、未触碰功能分支）
- 分类依据：`governance-classification-2026-12-21.md`（G-01～G-15 移出，D-01～D-08 删除）
- 基线：`main` = `cc336336d8bcb0636edce60260898868243b2b6e`
- 本地生成分支：`cleanup/governance-verification-2026-12-21`（commit `55011f7`，仅本地，未推送）
- 补丁文件：`/workspace/DSH-aixue-memory-17efz29t/handoff/governance-verification-cleanup-2026-12-21/governance-verification-cleanup-2026-12-21.patch`
  - SHA256：`f169eb3e7b125a087ec2a6be5f9242554d2d2c074416260ce19ac9bd28a36e63`
  - 内容：删除 23 个文件（15 移出 + 8 删除）并删除 `README.md` 第 64–65 行两行目录说明，共 24 个文件变更 / 6,417 行删除
- 归档目录：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/handoff/archive/governance-verification-2026-12-21/`
  - 内容：G-01～G-15 共 15 个文件，保留原路径结构；逐文件 SHA256 与源文件一致（15/15 通过）

## 应用顺序（在干净 main `cc33633` 上）

1. 确认工作树干净且 `git rev-parse HEAD` = `cc336336d8bcb0636edce60260898868243b2b6e`。
2. `git apply --check /workspace/DSH-aixue-memory-17efz29t/handoff/governance-verification-cleanup-2026-12-21/governance-verification-cleanup-2026-12-21.patch`
3. `git apply /workspace/DSH-aixue-memory-17efz29t/handoff/governance-verification-cleanup-2026-12-21/governance-verification-cleanup-2026-12-21.patch`
4. 仅此一个补丁，按单一清理 PR 提交；不要与功能 PR #1～#4 混合。

## 回滚方式

- 方式 A（推荐，应用后未提交或已提交均可反向应用）：
  `git apply -R /workspace/DSH-aixue-memory-17efz29t/handoff/governance-verification-cleanup-2026-12-21/governance-verification-cleanup-2026-12-21.patch`
- 方式 B（从归档与基线恢复）：
  - 移出文件：`cp -a /trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/handoff/archive/governance-verification-2026-12-21/governance/. <repo>/governance/` 与 `.../verification/. <repo>/verification/`（或逐个按下方路径从归档复制）
  - 删除文件：`git checkout cc33633 -- <对应 D-01～D-08 路径>`
  - README：`git checkout cc33633 -- README.md`

## 文件清单与 SHA256（取自主 `cc33633`）

### 移出公开仓库（15 项，已归档并校验一致）

| 编号 | 路径 | SHA256 |
|---|---|---|
| G-01 | `governance/T-G10/T-G10-final-closure-review-2026-12-20.md` | `844147e97a0d676fa54a66bd9882a5ff0d7703c5a3d665bfe542f4ccd7aea10b` |
| G-02 | `governance/T-G11/T-G11-governance-rescan-final-2026-12-20.md` | `5212b6cc7217c70324a796b15908412938c29240f471fbbd0d0d267d3f8ba0bd` |
| G-03 | `governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md` | `e7bdae577a335d125e3ce8f11d4b00d29710a52570fba0dac70ff38c7ec9204f` |
| G-04 | `governance/T-G20/T-G20-governance-rescan-2026-12-20.md` | `cd21d5ecbd08552c674b4e40efb2a3249fe0361def9c82b6c5c0ee77fc9e7be5` |
| G-05 | `governance/T-V03/T-V03-fixtures-verify.md` | `88d3b4e5727c031c2ebad469184963c95c45ca2e393882a2da4a81adf61bd8f3` |
| G-06 | `governance/T-V04/T-V04-env-baseline-verify.md` | `b6196813e1e202980f2b48d7f4454ae240b3346d0b3edd8e2c842d5459f0f12e` |
| G-07 | `governance/T-V10/T-V10-workspace-skeleton-verify.md` | `18df4a198471225610c3dd447c1a90cd13ae66c4208fb0c22b1d70a9cce579b5` |
| G-08 | `governance/T-V11/T-V11-ledger-verify.md` | `6f22c9d680b361cd574d039c1c9eb388eb50232f26efe83a92b41394942256d1` |
| G-09 | `governance/T-V22/T-V22-ledger-lifecycle-verify.md` | `023887e661e8f797cfdab337dec54759ae6e8c280864498692202e30d3481835` |
| G-10 | `verification/T-V15-substrate-p2-verify.md` | `6a2f49cdc71515b3d318a18d83c773737a13aa68a12f083667b0f05f78756dae` |
| G-11 | `verification/T-V17-sidecar-verify.md` | `4c78d8f4fa2fff7290ba58e6200c5d1c6b25e3f45fdb2c62d3f0bb98c6894594` |
| G-12 | `verification/T-V18-standalone-verify.md` | `3bd09cd35ad358b1bb4e6569dea63bd543760a5c88a4352881f89b82a68a1f76` |
| G-13 | `verification/T-V24-tools-verify.md` | `39273ec732b312ba38d7df39090fb6ae559e8ff4f52f1190eda600b6ff34a946` |
| G-14 | `verification/T-V25-mcp-verify.md` | `4a6c8a9c87ef73ea6486f933f0ed1dcc171b5850da9288c3742d3faa0450f6f5` |
| G-15 | `verification/T-VL01R-final-minimal.md` | `0bac95e8f858e0591e0ea9b5a004b5d6ded868a8b2e3293520fabbc11e3a5714` |

### 删除（8 项，未归档）

| 编号 | 路径 | SHA256 |
|---|---|---|
| D-01 | `governance/T-G10/T-G10-core-migration-review.md` | `d3ea33233a51c424afaaba2d94699ec5e44aa05de75acb7f1adfffc50e37b897` |
| D-02 | `governance/T-G10/T-G10-core-migration-rescan-final-2026-12-20.md` | `4b3109898f7c205fbad1de16882062da3a057b6736a45b0597ad21d4c46bd521` |
| D-03 | `governance/T-G11/T-G11-governance-review.md` | `6af2905ec51e4df80bcba05deacae5f8cd2275bde31735f946bb704b87c44b96` |
| D-04 | `governance/T-G11/T-G11-governance-doc-review-2026-12-20.md` | `206fddf68bb17e0984dbdf7cc991bdf5f18b50e97b014a2b40bca0d6257a82de` |
| D-05 | `governance/T-G20/T-G20-governance-review.md` | `cd28f2882789c081a0ca79fae544534f2631bc88db14ed2b85d355767e3118c5` |
| D-06 | `verification/T-VL01-license-release-verify.md` | `afeb7054493036191eaf7628c019ebec1edca183f55e2c261799058aa98ae10d` |
| D-07 | `verification/T-VL01R-license-release-reverify.md` | `3085c94ae6a17d6636d532eec9d4f522b7507e6468b33612235f9df8a514cfed` |
| D-08 | `verification/T-VL01R-incremental-reverify.md` | `ef570ad55ed78d9306ee741255cc58f407c5a1f3a6b9b2fe18cac62c336c8268` |

### 伴随同步（1 项）

- `README.md`：删除第 64–65 行 `├── governance/ …` 与 `└── verification/ …` 两行目录说明。

## 验证命令与结果摘要

在临时 worktree（detached at `cc33633`）中独立执行：

- `git apply --check <patch>` → 通过（exit 0）
- `git apply <patch>` → 应用后 `governance/`、`verification/` 剩余文件 0 个、两目录消失，`README.md` 无 `governance/`、`verification/` 引用；`git status --porcelain` 共 24 项（23 D + 1 M）
- `git apply -R --check <patch>` → 通过（exit 0）
- `git apply -R <patch>` → 回滚后 `git status --porcelain` 为 0 行，23 个文件全部恢复
- 归档校验：15 个移出文件源与归档 SHA256 逐个一致（15/15 OK）
- 归档后已在工作区运行 `git apply --check` 再次确认通过

## 约束核对

- 未 `git push`、未建 PR、未改写历史。
- 未修改 PR #1 正文、历史 commit、PR #1 关联分支 `53060dc` 的 70 个文件及任何功能分支。
- 工作区已切回原分支 `trae/agent-c891b91ba27b0a22`（HEAD = `cc33633`），工作树干净（仅未跟踪的 `handoff/` 交付目录）。
