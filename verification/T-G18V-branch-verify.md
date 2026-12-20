# T-G18V 分支独立验证报告

- 任务：T-G18V 独立验证三组未合并的 T-G18 修复分支
- 验证角色：DSH-DAO测试
- 验证时间：2026-12-20（Asia/Shanghai）
- 基线：`main` = `6be44566bb9477b7ea39241e0722de756df6cfe6`
- 结论摘要：**三组目标分支均无法验证，按验收口径判 FAIL（环境阻塞，非代码缺陷判定）**；`main` 基线独立复跑通过（74 suites / 519 passed / 0 failed / 1 ignored）。

## 1. 结论

| 对象 | 声称提交 | 结论 | 说明 |
|---|---|---|---|
| `trae/agent-dfb1bbdcad79679a`（T-G18 报告） | `78a681f` | **FAIL（BLOCKED）** | 本地无该对象/引用；远端读取需认证，fetch/ls-remote 均 exit 128；报告文件 web 访问 404 |
| `trae/agent-4b1b6e0bee5dec50`（G18-01/02 修复稿） | `06d6f1c` | **FAIL（BLOCKED）** | 本地无该对象/引用；远端读取需认证，fetch/ls-remote 均 exit 128；改动与修复均未取得 |
| `trae/agent-Fel7W2`（G18-04/05/06/08/12 修复稿） | `a67e91c` | **FAIL（BLOCKED）** | 本地无该对象/引用；远端读取需认证，fetch/ls-remote 均 exit 128；改动与修复均未取得 |
| `main` 基线（仅作对照） | `6be4456` | **PASS** | 独立复跑 `cargo test --workspace --locked`：74 suites / 519 passed / 0 failed / 1 ignored；静态检查 PASS |

**重要限定**：上述三个 FAIL 表示“未取得证据、未通过验证”，不是对分支代码行为或修复正确性的缺陷认定。没有读到代码和 T-G18 报告，不能对 G18-01/02/04/05/06/08/12 作任何成立或不成立的判断。

## 2. 范围与允许操作执行情况

- 允许：只读检出临时工作树、只读校验与测试、归档原始输出；不合并、不推送、不改被审分支、不动 `main`。
- 实际：
  - 未合并、未推送、未改动任何分支引用。
  - 未对 `main` 或工作区既有文件做修改。
  - 仅在 `verification/` 新增本报告与 `verification/T-G18V-evidence/` 原始日志。
  - 测试工具链安装在 `/tmp/tg18v`，`CARGO_TARGET_DIR` 指向 `/tmp/tg18v/target-native`，未在仓库内产生构建产物。
- 工作区起始状态：`HEAD` 位于 `trae/agent-93822c03671c96fc`（与 `main` 同指 `6be4456`），该克隆为仅含 `main` 的单提交 shallow/grafted 克隆。

## 3. 验收条件逐项结果

| 验收条件 | 结果 | 证据 |
|---|---|---|
| 逐分支核对 SHA 与改动文件清单 | **未通过（阻塞）** | 三个 SHA 本地 `git cat-file -t` 均报 `Not a valid object name`；`git ls-remote`/`git fetch` 均报无法读取 GitHub 用户名，exit 128。见第 4.1 节与 `01-branch-probe.txt` |
| 独立复跑或核验 CI 日志（含 519 passed / 74 suites 口径） | **部分通过** | `main` 基线独立复跑：74 suites / 519 passed / 0 failed / 1 ignored，与任务给定基线口径一致。4 个指定 CI run 的日志无法访问（`gh` 未登录、web 404）。见第 4.2、4.3 节 |
| 逐条核对 G18-01/02/04/05/06/08/12 声称修复是否成立 | **未验证（阻塞）** | 未取得任何目标分支代码，且仅存在于 dfb1bb 分支的 T-G18 报告 web 404，连问题定义都无法读取 |
| 确认无代码行为改动或回归 | **未验证（阻塞）** | 无分支代码，无法做 diff 或运行分支测试 |
| 输出每分支 PASS/FAIL、遗留项与证据 | **已完成** | 本报告第 1、4、5、6 节与归档原始日志 |

## 4. 原始命令输出与证据

所有原始日志归档于 `verification/T-G18V-evidence/`：

| 文件 | 内容 |
|---|---|
| `00-repo-state.txt` | 仓库分支、引用、对象数、remote 配置、工作区状态 |
| `01-branch-probe.txt` | 三个分支与 `main` 的 ls-remote、cat-file、fetch 原始输出 |
| `02-ci-probe.txt` | `gh auth status`、4 个 CI run 的 `gh run view` 与 web 访问结果 |
| `03-web-probe.txt` | 仓库、三个分支页、T-G18 报告 raw 地址的未认证 HTTP 状态 |
| `04-main-static-checks.txt` | `main` 基线 `check-deps.py`、`check-unsafe.sh`、`check-spdx-headers.py` 输出 |
| `main-cargo-test-raw.log` | `main` 基线 `cargo test --workspace --locked` 完整原始输出（含 ANSI 颜色） |
| `main-cargo-test-summary.txt` | 从原始日志解析的测试计数与 74 条 `test result:` 明细 |

### 4.1 分支与 SHA 探测（摘要）

原始输出文件：`verification/T-G18V-evidence/01-branch-probe.txt`

```text
+ git ls-remote origin refs/heads/trae/agent-dfb1bbdcad79679a
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
+ git cat-file -t 78a681f
fatal: Not a valid object name 78a681f
exit=128
+ git ls-remote origin refs/heads/trae/agent-4b1b6e0bee5dec50
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
+ git cat-file -t 06d6f1c
fatal: Not a valid object name 06d6f1c
exit=128
+ git ls-remote origin refs/heads/trae/agent-Fel7W2
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
+ git cat-file -t a67e91c
fatal: Not a valid object name a67e91c
exit=128
+ GIT_TERMINAL_PROMPT=0 git fetch origin refs/heads/trae/agent-dfb1bbdcad79679a
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
+ GIT_TERMINAL_PROMPT=0 git fetch origin refs/heads/trae/agent-4b1b6e0bee5dec50
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
+ GIT_TERMINAL_PROMPT=0 git fetch origin refs/heads/trae/agent-Fel7W2
fatal: could not read Username for 'https://github.com': terminal prompts disabled
exit=128
```

本地仓库事实（`00-repo-state.txt`）：

```text
+ git branch -a -vv
  main                        6be4456 [origin/main] T-I00: Rust 基线（workspace + ledger + memory + tools + MCP + sidecar + standalone）
* trae/agent-93822c03671c96fc 6be4456 T-I00: Rust 基线（workspace + ledger + memory + tools + MCP + sidecar + standalone）
  remotes/origin/HEAD         -> origin/main
  remotes/origin/main         6be4456 T-I00: Rust 基线（workspace + ledger + memory + tools + MCP + sidecar + standalone）
+ git for-each-ref --format='%(refname) %(objectname)'
refs/heads/main 6be44566bb9477b7ea39241e0722de756df6cfe6
refs/heads/trae/agent-93822c03671c96fc 6be44566bb9477b7ea39241e0722de756df6cfe6
refs/remotes/origin/HEAD 6be44566bb9477b7ea39241e0722de756df6cfe6
refs/remotes/origin/main 6be44566bb9477b7ea39241e0722de756df6cfe6
remote.origin.fetch +refs/heads/main:refs/remotes/origin/main
in-pack: 356
```

未认证 web 探测（`03-web-probe.txt`）：

```text
https://github.com/tansuo12/DSH-aixue-memory -> 404
https://github.com/tansuo12/DSH-aixue-memory/tree/trae/agent-dfb1bbdcad79679a -> 404
https://github.com/tansuo12/DSH-aixue-memory/tree/trae/agent-4b1b6e0bee5dec50 -> 404
https://github.com/tansuo12/DSH-aixue-memory/tree/trae/agent-Fel7W2 -> 404
https://raw.githubusercontent.com/tansuo12/DSH-aixue-memory/trae/agent-dfb1bbdcad79679a/governance/T-G18/T-G18-pushed-baseline-review-2026-12-20.md -> 404
```

### 4.2 指定 CI run 核验（摘要）

原始输出文件：`verification/T-G18V-evidence/02-ci-probe.txt`

```text
+ gh auth status
You are not logged into any GitHub hosts. To log in, run: gh auth login
exit=1
+ gh run view 50618365638 --repo tansuo12/DSH-aixue-memory
gh: To use GitHub CLI in automation, set the GH_TOKEN environment variable.
exit=4
+ curl -sS -o /dev/null -w '%{http_code}\n' https://github.com/tansuo12/DSH-aixue-memory/actions/runs/50618365638
404
...（50620086689、50621197194、50622078598 同样为 gh exit=4、HTTP 404）
```

因此，任务给定的 `50618365638 / 50620086689 / 50621197194 / 50622078598` 四个 run 的日志与分支对应关系均未能独立核验。

### 4.3 `main` 基线独立复跑（对照证据）

工具链：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`，由仓库 `rust-toolchain.toml` 覆盖生效。测试环境初始无 Rust 与 `cc`，已在 `/tmp` 安装固定版本工具链与 `gcc 14.2.0`，未写入仓库。

原始输出文件：`verification/T-G18V-evidence/main-cargo-test-raw.log`；解析结果：`verification/T-G18V-evidence/main-cargo-test-summary.txt`。

```text
+ cargo test --workspace --locked
...
suites/test-result-lines = 74
passed = 519
failed = 0
ignored = 1
measured = 0
filtered_out = 0
```

静态检查（`04-main-static-checks.txt`）：

```text
+ python3 scripts/check-deps.py
RESULT=PASS
exit=0
+ bash scripts/check-unsafe.sh
RESULT=PASS
exit=0
+ python3 scripts/check-spdx-headers.py
spdx_header_files=OK (187/187)
RESULT=PASS
exit=0
```

说明：CI 工作流中的 `cargo-deny`、`cargo-audit` 与许可证负向证明步骤未在本次基线复跑中执行（环境未预装对应工具，且不影响 519 passed / 74 suites 口径核对）。

## 5. G18 条目核对状态

| 条目 | 声称所在分支 | 核对结果 |
|---|---|---|
| G18-01 / G18-02 | `trae/agent-4b1b6e0bee5dec50` (`06d6f1c`) | **未验证（BLOCKED）**：分支对象不可取得 |
| G18-04 / G18-05 / G18-06 / G18-08 / G18-12 | `trae/agent-Fel7W2` (`a67e91c`) | **未验证（BLOCKED）**：分支对象不可取得 |
| T-G18 报告 | `trae/agent-dfb1bbdcad79679a` (`78a681f`) | **未验证（BLOCKED）**：分支对象不可取得，报告 raw 地址 404 |

未引用任何实现者自述，也未将任务描述中的“修复稿”当作已成立事实。

## 6. 阻塞与缺陷记录

### BLK-T-G18V-01：目标分支对象及 T-G18 报告不可读取（阻塞验收）

- 现象：本地仓库仅有 `main` 单提交；三个目标分支引用和提交对象都不存在；`git ls-remote`/`git fetch` 因无 GitHub 凭据失败。
- 影响：无法核对 SHA、改动文件清单、diff、修复声称与回归。
- 复现步骤：
  1. 在任务工作区执行 `GIT_TERMINAL_PROMPT=0 git ls-remote origin refs/heads/trae/agent-dfb1bbdcad79679a`，返回 `could not read Username for 'https://github.com'`，exit 128。
  2. 执行 `git cat-file -t 78a681f`（以及 `06d6f1c`、`a67e91c`），返回 `Not a valid object name`，exit 128。
  3. 对 `trae/agent-4b1b6e0bee5dec50`、`trae/agent-Fel7W2` 执行 `GIT_TERMINAL_PROMPT=0 git fetch origin <ref>`，同样 exit 128。
- 原始证据：`verification/T-G18V-evidence/00-repo-state.txt`、`01-branch-probe.txt`、`03-web-probe.txt`。

### BLK-T-G18V-02：GitHub Actions 日志不可读取（阻塞 CI 核验）

- 现象：`gh auth status` 未登录；`gh run view` 要求 `GH_TOKEN`；未认证 web 访问 4 个 run 均 404。
- 影响：无法独立核验任务给定的 4 个 CI run 的分支、suites、passed/failed/ignored 结果。
- 复现步骤：
  1. 执行 `gh auth status`，返回未登录，exit 1。
  2. 执行 `gh run view 50618365638 --repo tansuo12/DSH-aixue-memory`，返回需设置 `GH_TOKEN`，exit 4。
  3. 其余 3 个 run 同法复现；未认证 `curl` 均返回 404。
- 原始证据：`verification/T-G18V-evidence/02-ci-probe.txt`、`03-web-probe.txt`。

## 7. 遗留项与下一步（需 dsh-eng-manager 决策/补环境）

1. **需提供分支读取条件（二选一）**：
   - 为任务环境配置只读 GitHub 凭据（如 `GH_TOKEN` 或 git credential），允许 fetch 三个目标分支与读取 Actions 日志；或
   - 由具备权限的一侧导出三个分支的 `git bundle`（含 `78a681f`、`06d6f1c`、`a67e91c` 及基线 `6be4456`）与 4 个 CI run 的原始日志，放入共享目录 `/trae/shared/agv2_91ad06ff155f2db53244e021456c004c0fadab2d/T-G18V/`，路径回传后复核。
2. 取得分支后需重跑：SHA 与 `git diff --name-status 6be4456..<sha>` 核对、各分支独立 `cargo test --workspace --locked`、`cargo check` 与静态检查、G18-01/02/04/05/06/08/12 逐条代码与测试证据核对。
3. 本次结论仅为环境阻塞与基线对照，不构成分支合并批准；`main` 基线可合并性结论不适用于三个未读取的分支。

## 8. 操作合规声明

- 未合并、未推送、未创建分支、未 checkout/修改任何被审分支、未改动 `main`。
- 仅新增 `verification/T-G18V-branch-verify.md` 与 `verification/T-G18V-evidence/`；`git status --porcelain=v1` 仅显示该未跟踪验证目录。
- 所有结论均来自本角色自身执行的命令输出。
