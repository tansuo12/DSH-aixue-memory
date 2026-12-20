# Windows x64 构建与测试清单（T-B05）

> **状态声明（必读）**
> 1. 本文**未在 Windows 上执行过任何一步**；编写环境为 Linux 沙箱，Windows x64 机器未提供。
> 2. 文中所有「预期/参考值」均来自 **Linux x86_64 实测证据**、交付件配置声明或任务图约定，并逐条标注来源；它们是**对拍参考与判定依据，不是 Windows 观测结果**。
> 3. 本文**不构成通过结论**；Windows 结论只能由用户在本机按本文执行后回填，并由 T-V30/T-G30 归档判定。
> 4. 执行时**不得**为了「让 Windows 通过」而修改测试断言、`deny.toml` 白名单、脚本判定或补丁内容；任何差异按 `fail` 记录并留原始输出。
> 5. 规范唯一来源：`docs/dao-rust-task-graph-routing-2026-12-19.md`（88858 B，sha256 `2d2a7bafb54284637a098ecfdc829e69211cd7070fdeae8fa2d36be71162670f`）T-B05 一节；路径/锁专项承接 `docs/deliveries/T-I22/ledger-lifecycle.md` §6.3（当前件）。 【外部历史】

---

## 0. 使用方式

### 0.1 执行顺序与结论边界

```
E（环境） → P（补丁链） → B（构建/测试/审计） → W（路径与锁专项） → O（可选）
```

- **E/P 未全 pass，不得进入 B**；B 的 `fail` 不得被 W 的 `pass` 抵消。
- 每条用例只能回填 `pass` / `fail` / `blocked` / `not run` 四值之一；`blocked` 与 `not run` **都不等于 pass**。
- 任何一条 `fail` 都必须附：命令、退出码、日志路径、stderr/stdout 原文摘录（≤20 行）、复现步骤。
- Windows 结果只写进 `results.tsv` / 本文回填表，**不得**回填或覆盖 Linux 证据（`deliveries/T-I1*/evidence/`）。 【外部历史】

### 0.2 目录与变量约定

```powershell
# 以普通用户 PowerShell 5.1+ 运行（管理员仅在 W-02/W-04 的 VSS/fsutil 步骤需要）
$WORK     = 'C:\dao-rust\work\dao'          # 空目录，补丁链应用目标
$DELIVERY = 'C:\dao-rust\delivery'          # 从共享目录整份拷贝的 deliveries/ 根 【外部历史】
$FIXTURES = 'C:\dao-rust\fixtures\rust-rewrite-synthetic\synthetic'
$EV       = 'C:\dao-rust\evidence\T-B05'
New-Item -ItemType Directory -Force -Path $WORK, $EV, "$EV\probe" | Out-Null
```

`$DELIVERY` 期望子目录：`T-I10\`、`T-I11\`、`T-I22\`、`T-B04\`、`T-B02\`（夹具）。

### 0.3 留档与判定规则（统一执行器）

以下函数把「命令 → 日志 → 退出码 → results.tsv 行」一次性固化，后续所有用例都用它执行。

```powershell
$ErrorActionPreference = 'Continue'

function Invoke-Logged {
    param([string]$Case, [string]$Name, [scriptblock]$Command)
    $log  = Join-Path $EV "$Name.log"
    $exit = Join-Path $EV "$Name.exit"
    $started = Get-Date
    $global:LASTEXITCODE = 0
    & $Command > $log 2>&1
    $code = $LASTEXITCODE
    $done = Get-Date
    "$code" | Out-File -FilePath $exit -Encoding ascii
    Add-Content -Path (Join-Path $EV 'results.tsv') -Value (
        @($Case, $Name, "exit=$code",
          "elapsed_s=$([math]::Round(($done-$started).TotalSeconds,1))",
          "captured_at=$($done.ToString('o'))",
          "log=$log") -join "`t")
    Write-Host ("[{0}] {1} exit={2} log={3}" -f $Case, $Name, $code, $log)
}

# results.tsv 表头（仅首次执行一次）
"case`tname`texit`telapsed_s`tcaptured_at`tlog" |
    Out-File -FilePath (Join-Path $EV 'results.tsv') -Encoding utf8 -Append
```

判定规则：

| 情形 | 回填值 | 附加要求 |
|---|---|---|
| 退出码 0 且输出与判定依据一致 | `pass` | 记录日志路径与关键字段 |
| 退出码非 0，或输出与判定依据矛盾 | `fail` | 附错误原文、复现步骤、影响的任务验收条件 |
| 前置（工具/权限/网络/机器）不具备 | `blocked` | 写明缺什么、尝试过的命令与原始报错 |
| 主动未执行（可选步骤、无相应交付） | `not run` | 写明原因，不得写「预计通过」 |

### 0.4 一次性手工步骤（在 Windows 本机）

1. 把共享目录 `.../rust-rewrite/deliveries/` **整份**拷贝到 `C:\dao-rust\delivery\`（保留 `T-I10\`、`T-I11\`、`T-I22\`、`T-B02\` 等子目录结构；T-B04 若尚未交付则跳过）。
2. 把 `T-B02\rust-rewrite-synthetic\` 整份拷贝到 `C:\dao-rust\fixtures\rust-rewrite-synthetic\`（`manifests\` 与 `synthetic\` 必须同级保留，B-07 依赖该相对路径）。
3. 新建空目录 `C:\dao-rust\work\dao`、`C:\dao-rust\evidence\T-B05`（第 2 步之外的目录都属临时工作区，不放进任何仓库）。
4. 安装 Rust 1.100.1（E-02）、MSVC Build Tools（E-03）、Git for Windows（E-04）、Python 3.8+（E-05）、`cargo-deny`/`cargo-audit`（E-06）。
5. 按 §0.3 粘贴并执行一次统一执行器，确认 `results.tsv` 表头已生成，再进入 E-01。
6. 全程用 PowerShell 执行 `cargo`/`git`/`python`；仅 B-04 与 B-07 显式调用 Git Bash。

---

## 1. E：前置环境与校验

### 1.1 E-01 操作系统与硬件

```powershell
Invoke-Logged 'E-01' 'env-os' {
    Get-ComputerInfo | Select-Object WindowsProductName, WindowsVersion, OsBuildNumber,
        OsArchitecture, CsSystemType, CsProcessors, CsTotalPhysicalMemory | Format-List
    [Environment]::OSVersion.VersionString
}
```

- **留档**：`$EV\env-os.log`；`env-os.exit`
- **必填字段**：`WindowsProductName`、`OsBuildNumber`、`OsArchitecture`（须 `64 位` / `X64`）、`CsSystemType`、CPU、内存。
- **判定**：`OsArchitecture` 为 x64 且 `OsBuildNumber` 记录成功 → `pass`；非 x64 → `blocked`（本清单不适用 32 位/ARM64）。

### 1.2 E-02 Rust 1.100.1 固定工具链

```powershell
Invoke-Logged 'E-02' 'env-rust' {
    rustup --version
    rustup toolchain list
    rustup toolchain install 1.100.1 --profile minimal
    rustc --version
    cargo --version
    rustc -vV
}
```

- **留档**：`$EV\env-rust.log`；`env-rust.exit`
- **必填字段**：`rustc` 版本串、`cargo` 版本串、`host:` 三元组、`rustup toolchain list` 中的 1.100.1 行。
- **参考值（来源：`docs/deliveries/T-I22/ledger-lifecycle.md` §9.3，Linux 实测）**：
  - `rustc 1.100.1 (20ddd0171 2026-11-25)`
  - `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- **判定依据**：版本号必须正是 `1.100.1`；`host:` 在 Windows 上应为 `x86_64-pc-windows-msvc`（Linux 为 `x86_64-unknown-linux-gnu`，属预期差异，不算失败）。若 `rustup` 自动落到 `stable`/其他版本 → `fail`（静默换版本被禁止），不得继续 B。

### 1.3 E-03 MSVC Build Tools 与 Windows SDK（bundled SQLite 的 C 编译链）

```powershell
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
Invoke-Logged 'E-03' 'env-msvc' {
    Test-Path $vswhere
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationVersion
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find "VC\Tools\MSVC\**\bin\Hostx64\x64\cl.exe"
    Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\Include' -ErrorAction SilentlyContinue | Select-Object Name
    where.exe link.exe
}
```

- **留档**：`$EV\env-msvc.log`；`env-msvc.exit`
- **必填字段**：`cl.exe` 绝对路径、MSVC 版本号、SDK Include 目录名（如 `10.0.26100.0`）、`link.exe` 解析结果。
- **判定**：`cl.exe` 路径存在 → `pass`；缺失 → `blocked`（`rusqlite` bundled 编译必然失败，B 全部为 `blocked`）。
- **注意**：`cl.exe`/`link.exe` **不需要**加入 PATH，`cc` crate 通过 vswhere/注册表查找；但若在 Git Bash 中构建，`/usr/bin/link.exe`（coreutils）可能抢先，**构建与测试统一用 PowerShell 执行**。

### 1.4 E-04 Git、行尾与长路径配置

```powershell
Invoke-Logged 'E-04' 'env-git' {
    git --version
    git config --get core.autocrlf
    git config --get core.longpaths
    Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' -Name LongPathsEnabled
    Get-Command bash -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
}
```

- **留档**：`$EV\env-git.log`；`env-git.exit`
- **必填字段**：`git --version`、`core.autocrlf`、`core.longpaths`、`LongPathsEnabled`、`bash.exe` 路径（Git for Windows 自带）。
- **注意**：`Get-Command bash` 若解析到 `C:\Windows\System32\bash.exe`（WSL），B-04 必须显式改用 `C:\Program Files\Git\bin\bash.exe`，不得混用两套 bash。
- **判定**：`core.autocrlf` 必须为 `false` 或未设置（`core.autocrlf` 输出 `true` → **先执行下面两条再重跑 E-04**，否则补丁与 `.sh` 会被 CRLF 破坏）：

```powershell
git config --global core.autocrlf false
git config --global core.longpaths true
```

### 1.5 E-05 Python

```powershell
Invoke-Logged 'E-05' 'env-python' {
    python --version
    python -c "import sys; print(sys.executable)"
    py -3 --version
}
```

- **留档**：`$EV\env-python.log`；`env-python.exit`
- **必填字段**：解释器路径、版本（`scripts/check-deps.py` 仅用标准库，3.8+ 即可）。
- **判定**：`python --version` 有效（非 Microsoft Store 占位符打开商店）→ `pass`；若 `python` 无效但 `py -3` 有效，记录后统一改用 `py -3` 执行 B-03，并在回填表注明。

### 1.6 E-06 审计工具版本

```powershell
Invoke-Logged 'E-06' 'env-audit-tools' {
    cargo deny --version
    cargo audit --version
}
# 缺失时安装（需网络；版本与 Linux 证据一致）
cargo install cargo-deny  --version 0.22.3 --locked
cargo install cargo-audit --version 0.23.0 --locked
```

- **留档**：`$EV\env-audit-tools.log`；`env-audit-tools.exit`
- **必填字段**：`cargo-deny` 版本、`cargo-audit-audit` 版本。
- **参考值（来源：T-B01/T-I22 §9.3）**：`cargo-deny 0.22.3`、`cargo-audit-audit 0.23.0`。
- **判定**：两者可执行 → `pass`；安装失败（网络/离线）→ B-05/B-06 记 `blocked`，不得记 `pass`。

### 1.7 E-07 长路径策略与 Defender 状态（影响 W-02/W-04）

```powershell
Invoke-Logged 'E-07' 'env-longpath-av' {
    (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem').LongPathsEnabled
    Get-MpComputerStatus | Select-Object AMServiceEnabled, RealTimeProtectionEnabled, AntivirusEnabled
    Get-MpPreference | Select-Object -ExpandProperty ExclusionPath
}
```

- **留档**：`$EV\env-longpath-av.log`；`env-longpath-av.exit`
- **必填字段**：`LongPathsEnabled`（0/1）、实时保护状态、现有排除路径。
- **判定**：仅记录，不单独判 pass/fail；`LongPathsEnabled=0` 时 W-02 的 >260 步骤只能走 `\\?\` 前缀或记 `blocked`。

---

## 2. P：补丁链应用（T-I10 → T-I11 → T-I22 → T-B04）

### 2.1 引用时点的当前件

哈希取自各 `SHA256SUMS.txt`，于 2026-12-20 编写本文时核对一致；**执行时以交付目录当前件为准**，哈希不符即视为交付已更新，须重新核对并记录，不得沿用本表。

| 顺序 | 补丁（`$DELIVERY` 下相对路径） | sha256（引用时点） | 文件数 | 依据 |
|---|---|---|---:|---|
| 1 | `T-I10\T-I10-workspace-skeleton.patch` | `09e56adfcbf27040ad088d187760783946920fb1d05b3ab37f7a572a8a1fd5e1` | 20 | `deliveries/T-I10/SHA256SUMS.txt` 【外部历史】 |
| 2 | `T-I11\T-I11-sqlite-ledger.patch` | `0e2e678464c159683764e8fe3411fc70eebeb50da728f64bfc13b2c96b580eb5` | 16 | `deliveries/T-I11/SHA256SUMS.txt` 【外部历史】 |
| 3 | `T-I22\T-I22-ledger-lifecycle.patch` | `9cc57cd52f7dd33a3d8bcd7a8a7d507278068ceb535617216ed01f248ffb026c` | 12 | `deliveries/T-I22/SHA256SUMS.txt` 【外部历史】 |
| 4 | `T-B04\T-B04-license-audit.patch` | **未知**（编写时 `docs/deliveries/T-B04/` 尚未出现） | — | 任务卡 T-B04 约定的唯一主交付物名 |

> T-B04 编写时清点：`deliveries/` 现存 `T-B01`、`T-B02`、`T-C01`、`T-C02`、`T-I10`、`T-I11`、`T-I22`，无 `T-B04`。P-04 在补丁未就位时**只能记 `blocked`**，不得跳过、不得用旧 `deny.toml` 冒充 T-B04 终态。 【外部历史】

### 2.2 准备空工作区

```powershell
Set-Location $WORK
Invoke-Logged 'P-00' 'work-init' {
    Get-ChildItem -Force                      # 必须为空（除 .git）；非空请换目录，不要在脏树上应用
    git init -q
    git config core.autocrlf false
    git config core.longpaths true
    git rev-parse --is-inside-work-tree
}
```

- **留档**：`$EV\work-init.log`；`work-init.exit`
- **判定**：目录为空且 `git rev-parse` 输出 `true`、退出 0 → `pass`；目录非空 → 换空目录重来（`fail` 不适用）。

### 2.3 P-01 / P-02 / P-03：逐补丁「校验哈希 → `--check` → apply」

```powershell
Set-Location $WORK

Invoke-Logged 'P-01' 'patch-T-I10-sha256' { Get-FileHash -Algorithm SHA256 "$DELIVERY\T-I10\T-I10-workspace-skeleton.patch" | Format-List }
Invoke-Logged 'P-01' 'patch-T-I10-check'  { git apply --check --verbose "$DELIVERY\T-I10\T-I10-workspace-skeleton.patch" }
Invoke-Logged 'P-01' 'patch-T-I10-apply'  { git apply --stat "$DELIVERY\T-I10\T-I10-workspace-skeleton.patch"; git apply "$DELIVERY\T-I10\T-I10-workspace-skeleton.patch" }

Invoke-Logged 'P-02' 'patch-T-I11-sha256' { Get-FileHash -Algorithm SHA256 "$DELIVERY\T-I11\T-I11-sqlite-ledger.patch" | Format-List }
Invoke-Logged 'P-02' 'patch-T-I11-check'  { git apply --check --verbose "$DELIVERY\T-I11\T-I11-sqlite-ledger.patch" }
Invoke-Logged 'P-02' 'patch-T-I11-apply'  { git apply --stat "$DELIVERY\T-I11\T-I11-sqlite-ledger.patch"; git apply "$DELIVERY\T-I11\T-I11-sqlite-ledger.patch" }

Invoke-Logged 'P-03' 'patch-T-I22-sha256' { Get-FileHash -Algorithm SHA256 "$DELIVERY\T-I22\T-I22-ledger-lifecycle.patch" | Format-List }
Invoke-Logged 'P-03' 'patch-T-I22-check'  { git apply --check --verbose "$DELIVERY\T-I22\T-I22-ledger-lifecycle.patch" }
Invoke-Logged 'P-03' 'patch-T-I22-apply'  { git apply --stat "$DELIVERY\T-I22\T-I22-ledger-lifecycle.patch"; git apply "$DELIVERY\T-I22\T-I22-ledger-lifecycle.patch" }
```

- **留档**：`$EV\patch-T-I1*.log/.exit`（9 个文件）
- **必填字段**：`Hash`（小写比对 2.1 表）、`--check` 退出码（须 0）、`apply` 退出码（须 0）、`--stat` 中 `N files changed` 计数。
- **参考值（来源：2.1 表；Linux 侧干净应用记录见 `deliveries/T-I22/evidence/clean-apply.log`）**：文件计数 20 / 16 / 12。 【外部历史】
- **判定**：三个补丁 `check` 与 `apply` 均退出 0 且文件数与表一致 → `pass`；`check` 非 0 但 `Get-FileHash` 与表一致 → `fail`（补丁与当前件链不匹配，须报 dsh-eng-manager，不得手改补丁）；哈希本身不符 → `blocked`（交付已更新，先重取当前件）。

### 2.4 P-04：T-B04 许可证审计补丁

```powershell
Set-Location $WORK
Test-Path "$DELIVERY\T-B04\T-B04-license-audit.patch"     # False → 记 blocked（见本节「连带影响」）

Invoke-Logged 'P-04' 'patch-T-B04-sha256' { Get-FileHash -Algorithm SHA256 "$DELIVERY\T-B04\T-B04-license-audit.patch" | Format-List }
Invoke-Logged 'P-04' 'patch-T-B04-check'  { git apply --check --verbose "$DELIVERY\T-B04\T-B04-license-audit.patch" }
Invoke-Logged 'P-04' 'patch-T-B04-apply'  { git apply --stat "$DELIVERY\T-B04\T-B04-license-audit.patch"; git apply "$DELIVERY\T-B04\T-B04-license-audit.patch" }
```

- **留档**：`$EV\patch-T-B04-*.log/.exit`
- **必填字段**：补丁是否存在、哈希、`--check`/`apply` 退出码、apply 后 `deny.toml` 的 sha256 与 `allow` 集合。
- **判定**：补丁不存在 → `blocked`（原因：T-B04 未交付）；存在且干净应用 → `pass`。
- **连带影响**：P-04 为 `blocked` 时，B-05/B-06 仍可执行，但结果只代表**T-I11 时点**的 `deny.toml`（`allow=["MIT","Zlib"]`），回填表 B-05/B-06 必须加注 `rerun_required=yes`（T-B04 落地后重跑），且不得表述为「许可证审计已通过」。

### 2.5 P-05：链后校验（工具链生效、行尾、工作树状态）

```powershell
Set-Location $WORK
Invoke-Logged 'P-05' 'chain-verify' {
    rustup show active-toolchain
    rustc --version
    (Get-Content -Raw scripts\check-unsafe.sh) -match "`r`n"
    (Get-Content -Raw scripts\check-deps.py)  -match "`r`n"
    Test-Path rust-toolchain.toml
    Get-Content rust-toolchain.toml
    git add -A
    git status --short
    git ls-files --eol scripts/check-unsafe.sh
    Get-ChildItem -Force | Select-Object Name
}
```

- **留档**：`$EV\chain-verify.log`；`chain-verify.exit`
- **必填字段**：`active-toolchain` 文本（须含 `1.100.1` 且注明 `overridden by 'rust-toolchain.toml'`）、CRLF 检测结果（须两个 `False`）、`git ls-files --eol` 结果（须 `i/lf w/lf`）、工作树文件清单。
- **判定**：`active-toolchain` 含 1.100.1、CRLF 检测为 `False`、`--eol` 为 `lf` → `pass`；否则 `fail`（先修 `core.autocrlf` 并重来，不要用编辑器改行尾）。

---

## 3. B：构建、测试与审计

> 统一要求：先设置夹具变量，再执行 B-01..B-07。
> **Windows 的通过阈值不由 Linux 数字定义**：Linux 参考值仅用于「明显不对」的初筛，任何差异都必须逐用例解释，不得直接标 pass。

```powershell
Set-Location $WORK
$env:DAO_SYNTHETIC_FIXTURES = $FIXTURES
Test-Path "$FIXTURES\ledger\ledger-v12-natural.json"     # 须 True，否则先做 B-07
```

### 3.1 命令—留档—字段总表

| 用例 | 命令 | 留档文件 | 必填字段 | 判定依据 |
|---|---|---|---|---|
| B-01 | `cargo check --workspace --all-targets --locked` | `cargo-check.log/.exit` | `exit`、`Finished` 行、`warning:` 计数 | exit 0 |
| B-02 | `cargo test --workspace --locked` | `cargo-test.log/.exit` | 每个测试目标的 `passed/failed/ignored`、合计 | exit 0 且 `failed=0` |
| B-03 | `python scripts/check-deps.py --target x86_64-pc-windows-msvc` | `deps.log/.exit` | `TARGET`、`tier1/2/3` 数值、`RESULT` | exit 0 且 `RESULT=PASS` |
| B-04 | `bash scripts/check-unsafe.sh` | `unsafe.log/.exit` | `crates_checked`、`unsafe_token_occurrences`、`RESULT` | exit 0 且 `RESULT=PASS` |
| B-04p | PowerShell 等价（见 §3.5） | `unsafe-ps.log/.exit` | 同上四项 | 与 B-04 结论一致 |
| B-05 | `cargo deny check` | `deny.log/.exit` | 四类 `ok` 行、`deny.toml` sha256 与 `allow` 集合 | exit 0，四类 0 errors |
| B-06 | `cargo audit` | `audit.log/.exit`、`audit.json` | 扫描包数、`vulnerabilities.count` | exit 0 且 0 漏洞 |
| B-07 | 夹具哈希校验 | `fixtures-sha256.log/.exit` | `OK` 行数、`FAILED` 行数 | exit 0，`FAILED` 为 0 |

### 3.2 B-01 编译检查

```powershell
Invoke-Logged 'B-01' 'cargo-check' { cargo check --workspace --all-targets --locked }
Get-Content "$EV\cargo-check.log" -Tail 20
```

- **参考值**：Linux 侧 `cargo check --workspace --all-targets --locked` 退出 0（`Finished` 行见 `deliveries/T-I22/evidence/cargo-check.log`）。 【外部历史】
- **Windows 关注点**：`rusqlite` bundled 首次编译会调用 `cl.exe`/`lib.exe`；此步失败通常是 E-03 未装全，按 `blocked`/`fail` 分别记（环境缺失=blocked，编译错误=fail）。

### 3.3 B-02 全量测试

```powershell
Invoke-Logged 'B-02' 'cargo-test' { cargo test --workspace --locked }
# 若锁/并发用例在 Windows 上受杀软/同步器干扰而偶发，再执行单线程口径并同时留档（两份都要保留）
Invoke-Logged 'B-02' 'cargo-test-single-thread' { cargo test --workspace --locked -- --test-threads=1 }
```

- **留档**：`cargo-test.log/.exit`（必须）＋`cargo-test-single-thread.log/.exit`（按需）
- **必填字段**：每个测试目标的 `<n> passed; <n> failed; <n> ignored`、合计行、`Running` 行数（参考口径：4 个单测目标 + 6 个集成测试文件 + 2 组 doc-tests，共约 13 个 `Running`/`Doc-tests` 行；以本机实际为准，不得按预期行数裁剪日志）。
- **参考值（来源：`docs/deliveries/T-I22/ledger-lifecycle.md` §9.1/§9.3，Linux 实测，共 53 个用例）**：

```
dao-core unittests src/lib.rs                 1 passed; 0 failed; 0 ignored
dao-core tests/alias_cascade.rs               5 passed; 0 failed; 0 ignored
dao-core tests/erasure_lifecycle.rs          10 passed; 0 failed; 0 ignored
dao-core tests/ledger_concurrency.rs          5 passed; 0 failed; 1 ignored
dao-core tests/ledger_fixtures.rs            13 passed; 0 failed; 0 ignored
dao-core tests/ledger_writer_lock.rs          6 passed; 0 failed; 0 ignored
dao-core tests/outbox_lifecycle.rs            9 passed; 0 failed; 0 ignored
dao-ipc-protocol unittests src/lib.rs         1 passed; 0 failed; 0 ignored
dao-plugin-sidecar unittests src/main.rs      1 passed; 0 failed; 0 ignored
dao-standalone unittests src/main.rs          1 passed; 0 failed; 0 ignored
合计                                         52 passed; 0 failed; 1 ignored
```

- **判定**：`failed=0` 且退出 0 → `pass`；`passed` 数与 52 不一致 → **不要直接判 fail**，先逐目标比对并把差异写进回填表（`suite_counts` 字段），由 T-V30 判定；出现 `failed>0` → `fail`。
- **禁止**：为了让用例通过而加 `#[ignore]`、改断言、跳过 `ledger_writer_lock`。
- **夹具依赖**：`ledger_fixtures`/`outbox_lifecycle` 直读 T-B02 夹具；`DAO_SYNTHETIC_FIXTURES` 未设且本机无 `fixtures/rust-rewrite-synthetic/` 时会出现 `fixtures not found` panic → 属环境问题（先做 B-07），记 `blocked` 而不是 `fail`。

### 3.4 B-03 依赖预算

```powershell
Invoke-Logged 'B-03' 'deps' { python scripts/check-deps.py --target x86_64-pc-windows-msvc }
# `python` 不可用时：py -3 scripts/check-deps.py --target x86_64-pc-windows-msvc
```

- **留档**：`$EV\deps.log/.exit`
- **必填字段**：`TARGET`、`tier1_direct_runtime_dependencies`、`tier1_external_total`、`tier2_external_total`、`tier3_external_total`、`tier3_crosscheck_vs_tier1`、`RESULT`。
- **参考值（来源：`deliveries/T-I11/evidence/deny-targets.log` 中 `--target x86_64-pc-windows-msvc` 的 tier 汇总，Linux 上执行的目标过滤，非 Windows 运行）**： 【外部历史】

```
TARGET=x86_64-pc-windows-msvc
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier2_external_total=31 (limit=60 conservative reference) PASS
tier3_external_total=16 (limit=60) PASS
tier3_crosscheck_vs_tier1=MATCH PASS
RESULT=PASS
```

- **判定**：`RESULT=PASS` 且 `TARGET` 为 `x86_64-pc-windows-msvc` → `pass`。若 `TARGET` 显示 `x86_64-unknown-linux-gnu`，说明漏传 `--target`，该次结果作废重跑。
- **注意**：脚本默认 target 是 Linux 三元组（`DEFAULT_TARGET`），Windows 上**必须**显式传参，否则得到的是 Linux 口径。

### 3.5 B-04 / B-04p：`unsafe` 检查（bash 与 PowerShell 等价）

```powershell
Set-Location $WORK
Invoke-Logged 'B-04' 'unsafe-bash' { & 'C:\Program Files\Git\bin\bash.exe' scripts/check-unsafe.sh }
```

PowerShell 等价写法（B-04p，仅当 Git Bash 不可用或需交叉核对）：

```powershell
Invoke-Logged 'B-04p' 'unsafe-ps' {
    $crates = Get-ChildItem -Path crates -Recurse -Filter Cargo.toml -File |
              Where-Object { $_.FullName -notmatch '\\target\\' }
    $bad = @()
    foreach ($m in $crates) {
        $dir = Split-Path $m.FullName -Parent
        $rootFile = @('src\lib.rs','src\main.rs') |
                    ForEach-Object { Join-Path $dir $_ } |
                    Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $rootFile) { $bad += "no root file: $dir"; continue }
        if (-not (Select-String -Path $rootFile -Pattern '^#!\[forbid\(unsafe_code\)\]' -Quiet)) {
            $bad += "missing forbid: $rootFile"
        }
    }
    $hits = Get-ChildItem -Path crates -Recurse -Filter *.rs -File |
            Select-String -Pattern '\bunsafe\b'
    "crates_checked=$($crates.Count)"
    if ($bad.Count -eq 0) { "forbid_unsafe_code=OK ($($crates.Count)/$($crates.Count) crate roots)" }
    else { $bad | ForEach-Object { "FAIL: $_" } }
    "unsafe_token_occurrences=$(@($hits).Count)"
    if ($bad.Count -eq 0 -and @($hits).Count -eq 0) { "RESULT=PASS" } else { "RESULT=FAIL" }
}
```

- **留档**：`$EV\unsafe-bash.log/.exit`、`$EV\unsafe-ps.log/.exit`
- **必填字段**：`crates_checked`、`forbid_unsafe_code`、`unsafe_token_occurrences`、`RESULT`。
- **参考值（来源：T-I22 §9.3、`deliveries/T-I22/evidence/unsafe.log`）**：`crates_checked=4`、`unsafe_token_occurrences=0`、`RESULT=PASS`。 【外部历史】
- **判定**：B-04 与 B-04p 结论必须一致 → `pass`；不一致 → `fail`（等价写法有偏差，须修清单，不得二选一当通过）。

### 3.6 B-05 许可证/来源/禁用依赖审计

```powershell
Invoke-Logged 'B-05' 'deny' { cargo deny check }
Invoke-Logged 'B-05' 'deny-info' {
    Get-FileHash -Algorithm SHA256 deny.toml | Format-List
    Select-String -Path deny.toml -Pattern '^\s*allow\s*=|^\s*targets\s*=' -Context 0,2
    cargo deny --log-level info check
}
```

- **留档**：`$EV\deny.log/.exit`、`$EV\deny-info.log/.exit`
- **必填字段**：`advisories`/`bans`/`licenses`/`sources` 四行状态与 errors 计数、`deny.toml` 的 sha256、`allow` 集合原文、`targets` 行。
- **参考值（来源：T-I22 §9.3 / §8；`deliveries/T-I11/evidence/deny-targets.log`）**： 【外部历史】

```
advisories ok, bans ok, licenses ok, sources ok
[graph]
targets = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
[licenses]
allow = ["MIT", "Zlib"]          # T-I11 时点；T-B04 落地后应为 7 项白名单
```

- **判定**：退出 0 且四类 0 errors → `pass`（并注明所测 `deny.toml` 的 sha256 与 `allow` 集合）。
- **注意**：`cargo deny` 需要拉取索引元数据；离线环境报网络错误 → `blocked`，不得写「无问题」。
- `[graph] targets` 中同时列了 Linux 目标；按 cargo-deny 的目标过滤语义（不实际编译、只做 cfg 过滤）通常无需在本机 `rustup target add`。若 `cargo deny` 因目标/索引报错，**按原始错误记录并记 `blocked`**，不得删 `targets` 绕过。

### 3.7 B-06 漏洞审计

```powershell
Invoke-Logged 'B-06' 'audit' { cargo audit }
Invoke-Logged 'B-06' 'audit-json' { cargo audit --json | Out-File "$EV\audit.json" -Encoding utf8 }
```

- **留档**：`$EV\audit.log/.exit`、`audit-json.log/.exit`、`$EV\audit.json`
- **必填字段**：`Loaded <n> security advisories`、`Scanning Cargo.lock for vulnerabilities (<n> crate dependencies)`、漏洞条目数（JSON 中 `vulnerabilities.count`）。
- **参考值（来源：T-I22 §9.3）**：退出 0；扫描 35 个包；0 漏洞。
- **判定**：退出 0 且 0 漏洞 → `pass`；有漏洞 → `fail`（不得 `--ignore` 绕过）；advisory-db 拉取失败 → `blocked`。

### 3.8 B-07 夹具完整性（B-02 的前置）

```powershell
Invoke-Logged 'B-07' 'fixtures-sha256' {
    & 'C:\Program Files\Git\bin\bash.exe' -lc "cd '$($FIXTURES -replace '\\','/')' && sha256sum -c ../manifests/sha256-run1.txt"
}
```

- **留档**：`$EV\fixtures-sha256.log/.exit`
- **必填字段**：`OK` 行数、`FAILED` 行数、退出码。
- **参考值（来源：`deliveries/T-B02/rust-rewrite-synthetic/manifests/sha256-run1.txt`，共 95 条）**：95 行 `OK`、退出 0。 【外部历史】
- **判定**：`FAILED` 为 0 且退出 0 → `pass`；夹具拷贝不完整/被修改 → `fail` 并重拷，不得改用其他夹具目录。

---

## 4. W：路径与锁专项（承接 `docs/deliveries/T-I22/ledger-lifecycle.md` §6.3）

### 4.0 探测基座：用交付自带测试二进制打开任意路径

当前交付**没有**只读/可写账本 CLI（`dao-standalone`/`dao-plugin-sidecar` 入口为空实现），因此路径与锁探测统一借 T-I22 交付的测试子进程辅助 `writer_lock_child_helper`（位于 `crates/core/dao-core/tests/ledger_writer_lock.rs`）。其行为（来源：T-I22 补丁原文）：

1. 读环境变量 `DAO_LOCK_CHILD_DB` 指定的账本路径并 `Ledger::open`；
2. 成功则写 `DAO_LOCK_CHILD_READY` 标记文件，**持锁约 400 ms**，然后 `std::process::exit(0)`（不跑 `Drop`，等价于崩溃退出）；
3. 打开失败则 panic，进程退出码非 0。

```powershell
Set-Location $WORK
Invoke-Logged 'W-00' 'child-locate' { cargo test --locked --test ledger_writer_lock --no-run }
$CHILD = (Select-String -Path "$EV\child-locate.log" -Pattern 'Executable tests[\\/]ledger_writer_lock\.rs \(([^)]+)\)').Matches[0].Groups[1].Value
if (-not (Test-Path $CHILD)) {
    $CHILD = (Get-ChildItem 'target\debug\deps\ledger_writer_lock-*.exe' | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
}
$CHILD
```

探测函数（三条，全部只调用上面的测试二进制，不改产品代码）：

```powershell
function Start-Writer {
    param([string]$Db, [string]$Tag)
    Remove-Item -Force -ErrorAction SilentlyContinue "$EV\probe\$Tag.ready"
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName  = $CHILD
    $psi.Arguments = '--exact writer_lock_child_helper --nocapture'
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError  = $true
    $psi.EnvironmentVariables['DAO_LOCK_CHILD_DB']    = $Db
    $psi.EnvironmentVariables['DAO_LOCK_CHILD_READY'] = "$EV\probe\$Tag.ready"
    $p = [System.Diagnostics.Process]::Start($psi)
    $p | Add-Member -NotePropertyName Tag -NotePropertyValue $Tag -PassThru |
         Add-Member -NotePropertyName Started -NotePropertyValue (Get-Date) -PassThru
}

function Wait-Ready {
    param($Writer, [int]$TimeoutMs = 10000)
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    while (-not (Test-Path "$EV\probe\$($Writer.Tag).ready")) {
        if ($Writer.HasExited) { return $false }
        if ((Get-Date) -gt $deadline) { return $false }
        Start-Sleep -Milliseconds 5
    }
    return $true
}

function Complete-Writer {
    param($Writer, [int]$TimeoutMs = 20000)
    if (-not $Writer.WaitForExit($TimeoutMs)) {
        $Writer.Kill()
        Write-Warning "$($Writer.Tag) 超过 ${TimeoutMs}ms 未退出，已强制终止（本次结果记 inconclusive）"
    }
    $out  = $Writer.StandardOutput.ReadToEnd()
    $err  = $Writer.StandardError.ReadToEnd()
    $base = "$EV\probe\$($Writer.Tag)"
    $out | Out-File "$base.out.log" -Encoding utf8
    $err | Out-File "$base.err.log" -Encoding utf8
    "$($Writer.ExitCode)" | Out-File "$base.exit" -Encoding ascii
    Add-Content -Path (Join-Path $EV 'results.tsv') -Value (
        @($Writer.Tag, 'probe-writer', "exit=$($Writer.ExitCode)",
          "elapsed_s=$([math]::Round(((Get-Date) - $Writer.Started).TotalSeconds,2))",
          "captured_at=$((Get-Date).ToString('o'))", "log=$base.out.log") -join "`t")
    [pscustomobject]@{ Tag = $Writer.Tag; ExitCode = $Writer.ExitCode; Out = "$base.out.log"; Err = "$base.err.log" }
}

function Invoke-Writer {
    param([string]$Db, [string]$Tag)
    $w = Start-Writer -Db $Db -Tag $Tag
    Write-Host ("ready={0}" -f (Wait-Ready -Writer $w))
    Complete-Writer -Writer $w
}
```

> **判读约定**
> - `ExitCode = 0`：打开成功（拿到目录写锁，随后自行退出）。
> - `ExitCode ≠ 0`：打开被拒绝或路径非法。**判定「被拒绝」只看退出码非 0**，`LEDGER_WRITER_LOCKED` 字符串是否出现在 stderr 按实际记录（不预设、不代填）；stderr 原文一律留档。
> - 400 ms 持锁窗口是硬约束：第二个进程若在其后才启动会看到「成功」，此时本次探测记 `inconclusive` 并重跑 3 次；**权威判定以仓库内测试 `second_process_writer_is_rejected_and_lock_recovers_after_crash_exit` 为准**（B-02 已跑）。

### 4.1 W-01 大小写不敏感路径与目录锁（§6.3 第 2 项前半）

```powershell
$base = "$env:TEMP\dao-probe-case"
New-Item -ItemType Directory -Force -Path "$base\DaoLedger" | Out-Null
$up  = "$base\DaoLedger\ledger.sqlite"
$low = "$base\daoledger\LEDGER.SQLITE"

# (1) 大小写不敏感确认：同一物理目录/文件
"path_up_exists=$(Test-Path $up) path_low_exists=$(Test-Path $low)"
Invoke-Logged 'W-01' 'case-base' { Get-ChildItem -Force "$base\DaoLedger" | Select-Object Name, Length }

# (2) 大小写变体路径在持锁期间打开 —— 预期被拒绝
$w = Start-Writer -Db $up -Tag 'W01-up'
$ready = Wait-Ready -Writer $w
$lowResult = Invoke-Writer -Db $low -Tag 'W01-low'
(Complete-Writer -Writer $w).ExitCode      # 期望 0
$lowResult | Format-List

# (3) 释放后可重开（同一路径）
(Invoke-Writer -Db $up -Tag 'W01-reopen').ExitCode     # 期望 0

# (4) 收尾事实：大小写变体是否指向同一文件、目录里到底有几个文件
"after_up_exists=$(Test-Path $up) after_low_exists=$(Test-Path $low)"
Invoke-Logged 'W-01' 'case-after' { Get-ChildItem -Force "$base\DaoLedger" | Select-Object Name, Length }
```

| 项 | 预期 | 依据 |
|---|---|---|
| `$low` 在 (2) 之后 `Test-Path` 为 `True`，且 `$base\DaoLedger` 下只有一个 `ledger.sqlite` | 成立 | NTFS 默认大小写不敏感；`docs/deliveries/T-I22/ledger-lifecycle.md` §6.1 |
| `W01-low` 退出码非 0 | 成立 | 锁键取 `canonicalize(parent)` 目录，目录大小写差异归一到同一目录；§5.1/§6.1 |
| `W01-up`、`W01-reopen` 退出码 0 | 成立 | 释放后锁可重取（§5.2） |

- **留档**：`$EV\probe\W01-*.out.log/.err.log/.exit`、`$EV\case-base.log`、`$EV\case-after.log`
- **回填字段**：`path_up_exists`、`path_low_exists`、`after_up_exists`、`after_low_exists`、`low_exit`、`up_exit`、`reopen_exit`、`stderr_has_LEDGER_WRITER_LOCKED`（yes/no，据实）、`dir_listing`。
- **失败判据**：`low_exit=0`（大小写变体绕过了目录锁）或出现两个 `ledger.sqlite` → `fail`，属 §6.3 第 2 项未通过。
- **可选（需管理员）**：`fsutil file setCaseSensitiveInfo "$base\DaoLedger" enable` 后重跑，两拼写成为不同文件、两次打开可各自成功——此属 OS 非默认配置，记为 `informational`，不计入 pass/fail。

### 4.2 W-02 长路径 >260、UNC/映射盘、junction/symlink（§6.3 第 2 项后半）

```powershell
# (1) >260 字符的深层目录
$seg  = '\seg-0123456789'
$deep = "$env:TEMP\dao-probe-long" + ($seg * 14)
"deep_len=$($deep.Length)"
New-Item -ItemType Directory -Force -Path $deep    # LongPathsEnabled=0 时可能失败 → 记 blocked 或改用 \\?\ 前缀
Invoke-Writer -Db "$deep\ledger.sqlite" -Tag 'W02-long' | Format-List
Get-ChildItem -Force $deep | Select-Object Name, Length    # 记录实际落点与 -wal/-shm/lock
[System.IO.Directory]::GetFiles("\\?\$deep") | Select-Object -First 5   # 扩展前缀下确认文件存在

# (2) UNC 路径（管理共享需管理员；不可用则记 blocked）
$unc = "\\localhost\C$\dao-probe-unc\ledger.sqlite"
New-Item -ItemType Directory -Force -Path (Split-Path $unc -Parent) -ErrorAction Continue
Invoke-Writer -Db $unc -Tag 'W02-unc' | Format-List

# (3) 映射盘（subst 仅当前会话有效）
subst X: "$env:TEMP\dao-probe-map"
New-Item -ItemType Directory -Force -Path "$env:TEMP\dao-probe-map" | Out-Null
Invoke-Writer -Db 'X:\ledger.sqlite' -Tag 'W02-mapped' | Format-List
subst X: /D

# (4) junction：指向已被持锁的同一物理目录 —— 预期同样被拒绝
New-Item -ItemType Directory -Force -Path "$env:TEMP\dao-probe-junction-target" | Out-Null
cmd /c mklink /J "$env:TEMP\dao-probe-junction" "$env:TEMP\dao-probe-junction-target"
$wj = Start-Writer -Db "$env:TEMP\dao-probe-junction-target\ledger.sqlite" -Tag 'W02-junction-a'
$null = Wait-Ready -Writer $wj
$jr = Invoke-Writer -Db "$env:TEMP\dao-probe-junction\ledger.sqlite" -Tag 'W02-junction-b'
(Complete-Writer -Writer $wj).ExitCode
$jr | Format-List

# (5) symlink（需开发者模式或管理员；失败记 blocked）
cmd /c mklink /D "$env:TEMP\dao-probe-symlink" "$env:TEMP\dao-probe-junction-target"
Invoke-Writer -Db "$env:TEMP\dao-probe-symlink\ledger.sqlite" -Tag 'W02-symlink' | Format-List
```

| 子项 | 预期 | 依据 |
|---|---|---|
| W-02 长路径 | 打开成功（退出 0）或给出明确错误；若因系统策略失败，须记录 `LongPathsEnabled` 值与错误原文 | §6.1「长路径」行（**完全未验证**，本项就是补这个洞） |
| W-02 UNC | 记录实际结果；成功则须记录 `canonicalize` 后的形态与延迟；建议部署不使用网络共享（§6.2 高风险） | §6.2「跨主机/网络文件系统」 |
| W-02 映射盘 | 打开成功，且与目标目录互相持锁互斥（若映射到同一物理目录） | `canonicalize` 解析后应指向同一目录 |
| W-02 junction 变体 | `W02-junction-b` 退出码非 0（junction 被 `canonicalize` 解析到同一目录 → 目录锁生效） | §6.1「保留名/结尾字符」与 §5.1 目录级锁 |
| W-02 symlink | 同 junction；创建失败记 `blocked` | 同上 |

- **留档**：`$EV\probe\W02-*.out.log/.err.log/.exit`；深层路径长度写入 `results.tsv` 的 `name` 后缀或备注
- **回填字段**：`deep_len`、`W02-long_exit`、`W02-unc_exit`、`W02-mapped_exit`、`W02-junction-a_exit`、`W02-junction-b_exit`、`W02-symlink_exit`、`canonical_form`（如能从 stderr/后续探测获得）、`blocked_reason`。
- **失败判据**：junction/symlink 变体绕过目录锁（两个进程同时成功）→ `fail`（§6.1 已提示该风险）。

### 4.3 W-03 崩溃/强杀后的锁与 WAL 恢复（§6.3 第 3 项）

```powershell
$dbDir = "$env:TEMP\dao-probe-crash"
New-Item -ItemType Directory -Force -Path $dbDir | Out-Null
$db = "$dbDir\ledger.sqlite"

# (1) 模拟崩溃退出：子进程持锁后 exit(0)，不走 Drop
$w = Start-Writer -Db $db -Tag 'W03-crash'
$null = Wait-Ready -Writer $w
(Complete-Writer -Writer $w).ExitCode                    # 期望 0
Get-ChildItem -Force $dbDir | Select-Object Name, Length  # 记录 lock / -wal / -shm 残留

# (2) 崩溃后第二个进程重开 —— 期望成功（OS 已随进程退出发锁）
(Invoke-Writer -Db $db -Tag 'W03-reopen').ExitCode        # 期望 0

# (3) 真正的强制终止：持锁期间 Kill
$w2 = Start-Writer -Db $db -Tag 'W03-kill'
$null = Wait-Ready -Writer $w2
Stop-Process -Id $w2.Id -Force
Start-Sleep -Milliseconds 200
(Complete-Writer -Writer $w2) | Format-List           # 记录被杀进程的退出码与 stderr
Get-ChildItem -Force $dbDir | Select-Object Name, Length
(Invoke-Writer -Db $db -Tag 'W03-after-kill').ExitCode    # 期望 0
```

| 项 | 预期 | 依据 |
|---|---|---|
| 崩溃/强杀后重开 | 退出码 0；`.dao-ledger.writer.lock` 可残留且不阻塞 | §5.2 矩阵末两行；§6.2「崩溃释放」 |
| WAL 恢复 | 重开成功即表示 WAL 可被 SQLite 正常接管；`-wal`/`-shm` 残留必须在 `dir_listing` 中如实记录 | §6.2「WAL/-shm 共享冲突」行（**未验证**） |
| 数据完好 | 由仓库测试断言，Windows 侧以 B-02 中 `second_process_writer_is_rejected_and_lock_recovers_after_crash_exit` 的结果为准 | T-I22 §5.2 |

- **留档**：`$EV\probe\W03-*.out/.err/.exit`；`$EV\probe\W03-dir-*.log`（目录清单）
- **回填字段**：`crash_exit`、`reopen_exit`、`kill_exit`、`after_kill_exit`、`lock_file_present`（yes/no）、`wal_present`、`shm_present`、`suite_counts`（引用 B-02 对应用例结果）。
- **失败判据**：崩溃/强杀后重开非 0（锁未释放）→ `fail`，对应 §6.3 第 3 项。

### 4.4 W-04 `LockFileEx` 强制锁与杀软/同步器/备份并发（§6.3 第 4 项）

```powershell
$avDir = "$env:TEMP\dao-probe-av"
New-Item -ItemType Directory -Force -Path $avDir | Out-Null

# (1) 实时保护开启下的打开/拒绝时延（不添加排除项）
$scan = Start-Job { Start-MpScan -ScanType CustomScan -ScanPath "$env:TEMP\dao-probe-av" }
$w1 = Start-Writer -Db "$avDir\ledger.sqlite" -Tag 'W04-av-a'
$null = Wait-Ready -Writer $w1
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$r  = Invoke-Writer -Db "$avDir\ledger.sqlite" -Tag 'W04-av-b'
$sw.Stop()
"reject_elapsed_ms=$([int]$sw.Elapsed.TotalMilliseconds)"
(Complete-Writer -Writer $w1).ExitCode
Wait-Job $scan -Timeout 120 | Out-Null
Receive-Job $scan | Out-File "$EV\probe\W04-scan-job.log" -Encoding utf8
Remove-Job $scan -Force
$r | Format-List

# (2) 备份/同步并发：持续复制目录，同时做打开/拒绝
$dst = "$env:TEMP\dao-probe-av-backup"
$copy = Start-Job { 1..30 | ForEach-Object {
    robocopy "$env:TEMP\dao-probe-av" "$env:TEMP\dao-probe-av-backup" /MIR /NFL /NDL /NJH /NJS | Out-Null
    Start-Sleep -Milliseconds 100 } }
$w2 = Start-Writer -Db "$avDir\ledger.sqlite" -Tag 'W04-sync-a'
$null = Wait-Ready -Writer $w2
$r2 = Invoke-Writer -Db "$avDir\ledger.sqlite" -Tag 'W04-sync-b'
(Complete-Writer -Writer $w2).ExitCode
Wait-Job $copy -Timeout 180 | Out-Null
Receive-Job $copy | Out-File "$EV\probe\W04-copy-job.log" -Encoding utf8
Remove-Job $copy -Force
$r2 | Format-List

# (3) OneDrive 同步目录（若存在；否则记 blocked）
$oneDrive = $env:OneDrive
"oneDrive=$oneDrive"
```

| 项 | 预期 | 依据 |
|---|---|---|
| 实时保护/扫描并发 | 第二写者仍被拒（退出码非 0）；拒绝延迟记录在案 | §6.2「杀软/索引器/同步器」行（未验证）；§5.1 明确「不进入 busy 等待」 |
| 错误码映射 | 锁占用 → `LEDGER_WRITER_LOCKED`；非 `WouldBlock` 的 I/O 错误 → `MEMORY_STORE_QUARANTINED` | §5.1、§6.2 末行 |
| 备份/同步并发 | 同上；若出现「非锁原因」的打开失败，必须记录原始 stderr 并判 `fail`/`blocked`，不得归因为「环境噪声」 | 同上 |

- **留档**：`$EV\probe\W04-*.out/.err/.exit`；`$EV\probe\W04-scan-job.log`、`W04-copy-job.log`（Job 输出重定向）
- **回填字段**：`av_enabled`、`reject_elapsed_ms`、`av_a_exit`、`av_b_exit`、`sync_a_exit`、`sync_b_exit`、`error_codes_observed`、`oneDrive_path`。
- **失败判据**：出现第二写者成功（`*_b_exit=0` 且在窗口内未超时）→ `fail`；`Start-MpScan` 不可用（第三方 AV/无 Defender）→ 本节基础扫描部分记 `blocked`，VSS 部分默认 `blocked`。
- **说明**：VSS/卷影复制（`diskshadow`/`wmic shadowcopy`）需管理员且 Win11 已弃用 `wmic`，**默认记 `blocked`（需用户授权管理员与卷影组件）**，不虚构结果。

### 4.5 W-05 多进程并发写（恰好一个成功）与并发读（§6.3 第 5 项）

```powershell
$mcDir = "$env:TEMP\dao-probe-multi"
New-Item -ItemType Directory -Force -Path $mcDir | Out-Null
$mcDb = "$mcDir\ledger.sqlite"

# (1) 4 个写者同时启动：期望恰好 1 个成功
for ($round = 1; $round -le 3; $round++) {
    $ws = for ($i = 1; $i -le 4; $i++) { Start-Writer -Db $mcDb -Tag "W05-r$round-w$i" }
    $ws | ForEach-Object { $null = Wait-Ready -Writer $_ }
    $rs = $ws | ForEach-Object { Complete-Writer -Writer $_ }
    "round=$round success=$(($rs | Where-Object ExitCode -eq 0).Count) total=$($rs.Count)"
    $rs | Select-Object Tag, ExitCode | Format-Table
}

# (2) 并发读：目录写锁存在期间，外部只读句柄能否读取数据文件
$wr = Start-Writer -Db $mcDb -Tag 'W05-readlock'
$null = Wait-Ready -Writer $wr
Invoke-Logged 'W-05b' 'concurrent-read' {
    $fs = [System.IO.File]::Open($mcDb, 'Open', 'Read', 'ReadWrite')
    $buf = New-Object byte[] 16
    $null = $fs.Read($buf, 0, 16)
    $fs.Close()
    "header=" + ([System.Text.Encoding]::ASCII.GetString($buf))
}
(Complete-Writer -Writer $wr) | Format-List
```

| 项 | 预期 | 依据 |
|---|---|---|
| 每轮 `success` | `=1` | T-I22 §5.2「子进程持有锁，父进程打开 → `LEDGER_WRITER_LOCKED`」；§6.3 第 5 项 |
| 失败者退出码 | 非 0 | 同上 |
| 并发读 `header` | `SQLite format 3`（目录锁不锁数据文件，外部只读句柄可读） | §6.2「锁类型」：锁文件独立于数据文件 |
| 并发读成功但绕过写锁 | 属已知限制（目录锁不阻止外部工具直接写数据文件），记 `informational` 并写入备注 | §6.2「锁类型」风险 |

- **留档**：`$EV\probe\W05-*.out/.err/.exit`、`$EV\concurrent-read.log/.exit`、每轮汇总写入 `results.tsv`
- **回填字段**：`round1_success`、`round2_success`、`round3_success`、`writer_total=4`、`loser_exit_codes`、`read_header`。
- **失败判据**：任一轮 `success>1` → 先判 `inconclusive` 并重跑 3 轮；仍 `>1` → `fail`（§6.3 第 5 项未通过）。`success=0` 且全部非 0 → 同样 `fail`（无人能写）。
- **限制（必须写进回填备注）**：`Ledger` 的读路径经同一把目录写锁（`open` 即取写锁），当前交付**没有只读打开入口**，因此「多进程并发读账本」只能记 `not run`；上文 (2) 是 OS 层只读句柄探测，不等于账本级并发读。

### 4.6 W-06 非 ASCII/中文、空格、结尾点/空格、保留设备名（§6.3 第 6 项）

```powershell
$odd = "$env:TEMP\dao 探针\账本 目录"
New-Item -ItemType Directory -Force -Path $odd | Out-Null
(Invoke-Writer -Db "$odd\ledger.sqlite" -Tag 'W06-unicode').ExitCode      # 期望 0
Get-ChildItem -Force $odd | Select-Object Name, Length

$space = "$env:TEMP\dao probe space"
New-Item -ItemType Directory -Force -Path $space | Out-Null
(Invoke-Writer -Db "$space\ledger.sqlite" -Tag 'W06-space').ExitCode      # 期望 0

# 结尾点 / 结尾空格（Win32 会剥离，观察是否"静默换文件"）
Invoke-Writer -Db "$env:TEMP\dao-probe-dot.\ledger.sqlite"   -Tag 'W06-trailing-dot'   | Format-List
Invoke-Writer -Db "$env:TEMP\dao-probe-space \ledger.sqlite" -Tag 'W06-trailing-space' | Format-List
Get-ChildItem -Force "$env:TEMP" | Where-Object Name -like 'dao-probe-*' | Select-Object Name

# 保留设备名（预期：创建/打开失败，给出明确错误，不得在别处静默生成文件）
Invoke-Writer -Db "$env:TEMP\CON\ledger.sqlite"  -Tag 'W06-con'  | Format-List
Invoke-Writer -Db "$env:TEMP\NUL\ledger.sqlite"  -Tag 'W06-nul'  | Format-List
Invoke-Writer -Db "$env:TEMP\COM1\ledger.sqlite" -Tag 'W06-com1' | Format-List
Get-ChildItem -Force "$env:TEMP" | Where-Object Name -in 'CON','NUL','COM1' | Select-Object Name
```

| 子项 | 预期 | 依据 |
|---|---|---|
| 中文/非 ASCII + 空格 | 打开成功（退出 0），文件落在预期目录 | §6.1「保留名/结尾字符」行要求明确行为 |
| 结尾点/结尾空格 | 记录**实际落点**；若被 Win32 剥离到另一名字，必须写明，不得视为通过 | §6.3 第 6 项「应为明确错误，不得静默换文件」 |
| `CON`/`NUL`/`COM1` | 打开失败（退出码非 0），stderr 有明确错误；且 `$env:TEMP` 下**没有**新建同名替代文件 | 同上 |

- **留档**：`$EV\probe\W06-*.out/.err/.exit`；落点清单 `$EV\probe\W06-listing.log`
- **回填字段**：`unicode_exit`、`space_exit`、`trailing_dot_exit`、`trailing_dot_actual_path`、`trailing_space_exit`、`trailing_space_actual_path`、`con_exit`、`nul_exit`、`com1_exit`、`unexpected_files`。
- **失败判据**：保留设备名「成功」或在其他位置静默生成库文件 → `fail`（§6.3 第 6 项未通过）。

### 4.7 W-07 WAL/-shm 共享冲突与清理/重命名（§6.3 第 6 项 + §6.2 WAL 行）

```powershell
$walDir = "$env:TEMP\dao-probe-wal"
New-Item -ItemType Directory -Force -Path $walDir | Out-Null
$walDb = "$walDir\ledger.sqlite"

# (1) 无持锁时：开库、退出，检查 -wal/-shm 是否残留
(Invoke-Writer -Db $walDb -Tag 'W07-idle').ExitCode
Get-ChildItem -Force $walDir | Select-Object Name, Length | Out-File "$EV\probe\W07-idle-listing.log"

# (2) 持锁期间尝试重命名/删除目录 —— 预期失败（共享冲突）
$w = Start-Writer -Db $walDb -Tag 'W07-held'
$null = Wait-Ready -Writer $w
Invoke-Logged 'W-07' 'rename-while-locked' {
    Rename-Item -Path $walDir -NewName 'dao-probe-wal-renamed' -ErrorAction Continue
    "rename_ok=$?"
    Remove-Item -Recurse -Force $walDir -ErrorAction Continue
    "remove_ok=$?"
}
(Complete-Writer -Writer $w).ExitCode

# (3) 无持锁时：重命名/删除应成功（清理可行性）
Invoke-Logged 'W-07' 'rename-after-release' {
    Rename-Item -Path $walDir -NewName 'dao-probe-wal-renamed' -ErrorAction Continue
    "rename_ok=$?"
    Rename-Item -Path "$env:TEMP\dao-probe-wal-renamed" -NewName 'dao-probe-wal' -ErrorAction Continue
    "rename_back_ok=$?"
}
Get-ChildItem -Force $walDir | Select-Object Name, Length | Out-File "$EV\probe\W07-final-listing.log"
```

| 项 | 预期 | 依据 |
|---|---|---|
| 持锁期间 rename/delete | 失败（`rename_ok=False`、`remove_ok=False`），错误含共享冲突/占用 | §6.1「文件锁同目录」、§6.2「WAL/-shm 共享冲突」（**未验证**） |
| 释放后 rename | 成功（`True`） | 同上；锁文件常驻但不阻止目录重命名 |
| `-wal`/`-shm` | 如实记录是否残留；残留不阻塞重开（W-03 已覆盖恢复） | §6.2 末行 |

- **留档**：`$EV\probe\W07-*.out/.err/.exit`、`W07-*-listing.log`、`rename-while-locked.log`、`rename-after-release.log`
- **回填字段**：`idle_exit`、`lock_files_listing`、`rename_ok_locked`、`remove_ok_locked`、`rename_ok_released`、`wal_present`、`shm_present`。
- **失败判据**：持锁期间删除/重命名**成功** → `fail`（说明文件共享模式与预期不符，须记录并交 T-V30 判定影响）；释放后无法重命名 → `fail`（部署/清理受阻）。

### 4.8 W 系列与 §6.3 的承接对照

| §6.3 条目 | 本文用例 | 状态（本文） |
|---|---|---|
| 1. `cargo test --workspace` Windows 全量（含 bundled SQLite 编译） | B-01、B-02、B-07 | 待用户执行 |
| 2. 大小写不敏感路径、长路径 >260、UNC/映射盘、junction/symlink | W-01、W-02 | 待用户执行 |
| 3. 持锁强杀/崩溃后第二进程锁恢复与 WAL 恢复 | W-03（+ B-02 对应用例） | 待用户执行 |
| 4. `LockFileEx` 强制锁与杀软/同步器/备份并发 | W-04 | 待用户执行（VSS 默认 blocked） |
| 5. 多进程并发写（恰一个成功）与并发读 | W-05、W-05b | 写：待执行；账本级并发读：`not run`（无只读入口） |
| 6. 非 ASCII/中文、空格、结尾点/空格、保留设备名 | W-06 | 待用户执行 |
| §6.2 WAL/-shm 共享冲突与清理/重命名 | W-07 | 待用户执行 |

---

## 5. O：可选步骤（不影响本卡结论）

| 用例 | 前提 | 命令 | 判读 |
|---|---|---|---|
| O-01 UI 构建/测试 | Node ≥24.9 + pnpm | `node --version`；`pnpm --version`；仓库 UI 目录 `pnpm install --frozen-lockfile` 与 `pnpm test`（命令以 UI 交付文档为准） | 不具备则 `not run` |
| O-02 DSH 插件加载 | 用户 DSH 基线 + 插件产物 | 按 DSH 文档加载插件并交互一次 | 不具备则 `not run` |
| O-03 sidecar/MCP stdout | 双形态交付就绪 | 按 T-I18 交付命令启动 sidecar，校验 stdout 仅协议帧 | 未就绪则 `not run` |

上述三项**不得**用于补齐 B/W 的 `fail`；其结论归 T-V30 的可选证据栏。

---

## 6. 回填模板

### 6.1 `results.tsv` 字段（机器可读，追加写入）

| 列 | 含义 | 示例 |
|---|---|---|
| `case` | 用例编号（E/P/B/W/O） | `W-01` |
| `name` | 命令短名 / 探测标签 | `patch-T-I10-check`、`W01-low` |
| `exit` | 退出码 | `exit=0` |
| `elapsed_s` | 耗时秒 | `elapsed_s=12.4` |
| `captured_at` | ISO8601 本地时间（+08:00） | `captured_at=2026-12-20T10:11:12.3456789+08:00` |
| `log` | 日志绝对路径 | `log=C:\dao-rust\evidence\T-B05\cargo-test.log` |

### 6.2 逐用例回填表（复制到 `verification/T-V30-windows-local-test.md`） 【外部历史】

结果列只填 `pass` / `fail` / `blocked` / `not run`；`备注` 列对 `fail`/`blocked` 必填原因与关联验收条件。

| 用例 | 内容 | 结果 | 关键实测值 | 日志路径 | 备注 |
|---|---|---|---|---|---|
| E-01 | OS/架构/CPU/内存 |  |  |  |  |
| E-02 | Rust 1.100.1 工具链 |  | `rustc=` / `cargo=` / `host=` |  |  |
| E-03 | MSVC + Windows SDK |  | `cl.exe=` / `sdk=` |  |  |
| E-04 | Git/行尾/长路径策略 |  | `autocrlf=` / `LongPathsEnabled=` |  |  |
| E-05 | Python |  | `python=` |  |  |
| E-06 | cargo-deny / cargo-audit |  | `deny=` / `audit=` |  |  |
| E-07 | Defender/排除项/长路径（记录项） |  | `rtp=` |  |  |
| P-01 | T-I10 补丁 sha256/check/apply |  | `files=20` |  |  |
| P-02 | T-I11 补丁 sha256/check/apply |  | `files=16` |  |  |
| P-03 | T-I22 补丁 sha256/check/apply |  | `files=12` |  |  |
| P-04 | T-B04 补丁 |  | `patch_present=` / `deny_allow=` |  |  |
| P-05 | 链后校验（toolchain/eol/status） |  | `active_toolchain=` / `crlf=` |  |  |
| B-01 | `cargo check --workspace --all-targets --locked` |  | `warnings=` |  |  |
| B-02 | `cargo test --workspace --locked` |  | `suite_counts=` / `total=` |  |  |
| B-03 | `check-deps.py --target x86_64-pc-windows-msvc` |  | `tier1/2/3=` |  |  |
| B-04 | `bash scripts/check-unsafe.sh` |  | `crates_checked=` |  |  |
| B-04p | PowerShell 等价 unsafe 检查 |  | `crates_checked=` |  |  |
| B-05 | `cargo deny check` |  | `four_categories=` / `deny_sha256=` |  |  |
| B-06 | `cargo audit` |  | `packages=` / `vulns=` |  |  |
| B-07 | 夹具 sha256 校验 |  | `ok_lines=` / `failed_lines=` |  |  |
| W-00 | 探测基座（测试 exe 定位） |  | `child_exe=` |  |  |
| W-01 | 大小写不敏感路径与目录锁 |  | `low_exit=` / `up_exit=` |  |  |
| W-02 | 长路径/UNC/映射盘/junction/symlink |  | 各子项 exit |  |  |
| W-03 | 崩溃/强杀后锁与 WAL 恢复 |  | `reopen_exit=` / `after_kill_exit=` |  |  |
| W-04 | LockFileEx 与杀软/同步/备份并发 |  | `reject_elapsed_ms=` |  |  |
| W-05 | 多进程并发写（恰一个成功） |  | `round1/2/3_success=` |  |  |
| W-05b | 并发读（OS 层只读句柄） |  | `read_header=` |  |  |
| W-06 | 非 ASCII/空格/结尾点/保留名 |  | 各子项 exit |  |  |
| W-07 | WAL/-shm 与清理/重命名 |  | `rename_ok_locked=` |  |  |
| O-01 | UI 构建/测试（可选） |  |  |  |  |
| O-02 | DSH 插件加载（可选） |  |  |  |  |
| O-03 | sidecar/MCP stdout（可选） |  |  |  |  |

### 6.3 汇总字段（T-V30 归档必填）

```
windows_env        = <OS build / CPU / RAM / rustc / host triple / MSVC 版本 / SDK 版本>
patch_chain        = T-I10 sha256=… ; T-I11 sha256=… ; T-I22 sha256=… ; T-B04 sha256=<缺失记 absent>
deny_state         = deny.toml sha256=… ; allow=[…] ; targets=[…] ; t_b04_applied=yes/no
suite_counts       = <按 B-02 每个测试目标抄录> ; total=… passed / … failed / … ignored
fixture_manifest   = ok_lines=95 failed_lines=0 (或实际)
path_lock_matrix   = W-01..W-07 逐项结果 + 关键值
failures           = <编号列表，每条: 用例 / 退出码 / 日志 / 关联任务验收条件>
blocked_items      = <编号列表，每条: 缺什么 / 已尝试命令 / 错误原文>
not_run_items      = <编号列表，每条: 原因>
conclusion         = <仅描述 Windows 已观测事实，不外推；不得写"等价于 Linux 通过">
```

---

## 7. 已知限制与风险（执行者须知）

1. **本文零 Windows 实测**：任何「预期」不构成平台结论；T-V30 的结论必须来自本机原始输出。
2. **400 ms 探测窗口**：W-01/W-05 的跨进程探测依赖 `writer_lock_child_helper` 的 400 ms 持锁窗口，机器负载高时可能产生 `inconclusive`；权威判定用仓库内测试（B-02），不得用延长窗口的方式改产品代码。
3. **无只读入口**：当前交付无账本只读 CLI，「多进程并发读账本」只能记 `not run`；W-05b 仅是 OS 层只读句柄探测。
4. **T-B04 未就位**：P-04 及 B-05 的白名单口径以 T-I11 时点为准，须在 T-B04 落地后 `rerun_required=yes`。
5. **平台硬依赖**：bundled SQLite 需要 MSVC；`cargo deny`/`cargo audit` 需要网络（索引/advisory-db）；离线只能记 `blocked`。
6. **时序类断言敏感**：`writer_lock_rejection_is_immediate_not_busy_wait`（<500 ms）在实时扫描/同步目录下可能失败；该失败是**真实发现**，不得放宽断言。
7. **行尾**：`core.autocrlf=true` 会同时破坏 `git apply` 与 `scripts/check-unsafe.sh`（CRLF 使 bash 首行报错）；P-05 已设闸门。
8. **禁止事项**：不得修改测试断言/`deny.toml`/脚本判定让 Windows 通过；不得把 `blocked`/`not run` 当 `pass`；不得写入密钥、`.env*`、个人数据或未脱敏日志；不得在根仓库提交或合并。
9. **证据回传**：`$EV` 整目录打包（含 `results.tsv`、所有 `.log/.exit`、`probe\`）交 dsh-eng-manager 转 T-V30/T-G30；日志中若含本机用户名/路径属正常，但不得含凭据。

---

## 8. 交付物与引用

| 文件 | 说明 |
|---|---|
| `docs/deliveries/T-B05/windows-build-test-checklist.md` | 本文件（唯一主交付物） |
| `docs/deliveries/T-B05/windows-build-test-checklist.md` | 交付副本（同一内容） |
| `deliveries/T-B05/SHA256SUMS.txt` | 交付副本哈希 【外部历史】 |
| `deliveries/T-B05/FILES.tsv` | 交付目录文件清单（bytes / sha256 / path） 【外部历史】 |

引用依据：

- `docs/dao-rust-task-graph-routing-2026-12-19.md` T-B05、T-V30、T-I22 相关条目（规范唯一来源）。 【外部历史】
- `docs/deliveries/T-I22/ledger-lifecycle.md` §5.1/§5.2/§6.1/§6.2/§6.3/§9.1/§9.3（锁机制、Windows 未验证清单、Linux 参考值）。
- `docs/deliveries/T-I11/ledger-format.md` §6.2（夹具定位）、`deliveries/T-I11/evidence/deny-targets.log`（Windows target 过滤的 `check-deps` 参考值）。 【外部历史】
- `deliveries/T-I10/skeleton/rust-toolchain.toml`、`scripts/check-deps.py`、`scripts/check-unsafe.sh`（工具链固定与脚本判定口径）。 【外部历史】
- `docs/deliveries/T-B01/env-baseline.md`（审计工具版本口径）。
- `deliveries/T-B02/rust-rewrite-synthetic/manifests/sha256-run1.txt`（95 条夹具哈希）。 【外部历史】
