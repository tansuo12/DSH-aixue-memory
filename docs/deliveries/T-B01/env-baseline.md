# T-B01 环境与 DSH 基线准备报告

> 历史证据说明：本文为历史交付快照；构建机主目录路径中的账户名已脱敏为 `<用户>`，仅保留路径语义。

| 项 | 值 |
|---|---|
| 任务卡 | T-B01 — 环境与 DSH 基线准备 |
| 责任角色 | 后端 |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 执行主机 | `team-10-p7jbx`，Linux 6.18.5 x86_64，Debian GNU/Linux 13 (trixie) |
| 唯一主交付物 | `docs/deliveries/T-B01/env-baseline.md`（本文件） |
| 交付副本 | `<历史工作区>/rust-rewrite/deliveries/T-B01/` |
| 关联输入 | 历史非官方 TS 包快照压缩包（已解压至 `<历史工作区>/handoff`）；意图澄清 v8（`<历史工作区>/.../rust-rewrite/docs/dao-rust-intent-clarification-2026-12-19.md`） |
| 结论 | Linux x64 工具链全部就绪并实测通过；DSH 目标 commit 在官方公开仓库不可达，按任务卡规则改用官方最新 master，已显式记录不可达原因、实际 commit 与版本差异；Windows 未实测 |

---

## 1. 结论

1. **真实版本已核验**：`gcc 14.2.0` / `make 4.4.1`、`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`、`rustup` 仅安装 `1.100.1-x86_64-unknown-linux-gnu`（active, default）、`node v24.24.0`（≥ 24.9）、`pnpm 10.12.4` 可用。
2. **edition 2024 smoke test 通过**：临时 crate 固定 `channel = "1.100.1"`、`edition = "2024"`、`rust-version = "1.100.1"`，`cargo check` 退出码 0，`cargo test` 退出码 0（1 passed, 0 failed），实测使用 edition 2024 的 let-chain 语法。
3. **cargo-deny 与 cargo-audit 可运行**：`cargo-deny 0.22.3`、`cargo-audit 0.23.0` 均已安装并实际执行；**许可证口径暂按 MIT + 两者默认策略，许可证清单待用户确认**。
4. **DSH 基线**：目标 commit `f021872327827989da576a8d7e58def98444ec55` 不可达（公开仓库 `upload-pack: not our ref`，GitHub commit 页面 404，公开仓库无任何历史非官方 TS 包快照）；按任务卡“不可达则用官方最新”的规则，取官方公开最新 `master`：`9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`（2026-12-17 19:31:37 +0800），本地路径 `<历史工作区>/dsh-baseline`。**行为基线仍以历史非官方 TS 包快照（282/282 SHA-256 校验通过，源 commit `f0218723…`）为准**，官方最新仅作公开参考快照，未静默替换。
5. **失败项**已在 §6 逐条记录；**Windows x64 未实测**（本卡不阻塞，按 Q6 由用户本地实测后反馈），已在 §7 显式标注。
6. **手工步骤**见 §8，涵盖环境复现、版本校验与失败重试。

### 验收条件对照

| 验收条件 | 结果 | 证据位置 |
|---|---|---|
| 1 真实版本输出 | 通过（Linux x64） | §2、`evidence/env-versions.txt` 【外部历史】 |
| 2 edition 2024 smoke test | 通过（check/test 均退出 0） | §3、`evidence/smoke-check-test.log` 【外部历史】 |
| 3 cargo-deny / cargo-audit 可运行 | 通过；许可证清单待用户确认 | §4、`evidence/cargo-deny.log`、`evidence/cargo-audit.log`、`evidence/cargo-audit.json` 【外部历史】 |
| 4 DSH 基线 | 目标 commit 不可达；已按规则取官方最新并标注差异 | §5、`evidence/dsh-baseline.log`、`evidence/handoff-verify.log` 【外部历史】 |
| 5 失败项逐条记录 | 已完成（F-01–F-04）；Windows 未实测已标注 | §6、§7 |
| 6 完整手工步骤 | 已完成 | §8 |

---

## 2. 环境与真实版本输出

### 2.1 安装位置与系统变更

| 组件 | 实际路径 / 版本 | 说明 |
|---|---|---|
| C 编译链 | `gcc (Debian 14.2.0-19) 14.2.0`、`cc` 同、`GNU Make 4.4.1`、glibc 2.41、`build-essential 12.12` | 经 `deb.debian.org` + 代理安装；原 `mirrors.volces.com` 不可达（见 F-03） |
| apt 源变更 | `/etc/apt/sources.list.d/debian.sources` 由 `http://mirrors.volces.com/debian*` 改为 `http://deb.debian.org/debian*` | 原文件备份于 `<历史工作区>/setup/debian.sources.orig` |
| Rust 工具链 | `rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`、`rustup 1.29.4 (373310ae7 2026-12-15)` | `RUSTUP_HOME=/home/<用户>/.rustup`、`CARGO_HOME=/home/<用户>/.cargo`；二进制已链接到 `/usr/local/bin/{rustc,cargo,rustup,rustdoc,cargo-clippy,clippy-driver}` |
| 已安装工具链 | `1.100.1-x86_64-unknown-linux-gnu (active, default)` | 仅此一条；组件：`cargo`、`rust-std`、`rustc`（profile minimal） |
| Node | `v24.24.0`，`/opt/nodejs/node-v24.24.0-linux-x64/bin/node` | 由官方 tarball 安装；`/usr/local/bin/{node,npm,npx,corepack}` 已指向新版本；SHA-256 与 `SHASUMS256.txt` 一致（`e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17`） |
| npm | `11.21.3` | 随 Node v24.24.0 附带 |
| pnpm | `10.12.4` | 环境原有 `/usr/local/bin/pnpm -> /opt/trae/package-managers/node_modules/.bin/pnpm`，在 Node v24.24.0 下可用；未改动 |
| cargo-deny | `cargo-deny 0.22.3` | `cargo install --locked cargo-deny cargo-audit` 安装，`/home/<用户>/.cargo/bin/cargo-deny`，已链接到 `/usr/local/bin/cargo-deny` |
| cargo-audit | `cargo-audit-audit 0.23.0` | 同上，`/usr/local/bin/cargo-audit` |
| 历史非官方 TS 包快照 | `<历史工作区>/handoff` | 解压自 `dao-rust-handoff-2026-12-19.zip`；`MANIFEST.json` 282 文件 SHA-256 全部一致 |

> 环境说明：本云主机访问外网需经 `HTTP_PROXY=HTTPS_PROXY=http://127.0.0.1:18080`；`sudo` 会清除该环境变量，故 apt 需显式传 `-o Acquire::http::Proxy=...`（见 §8）。`LC_ALL=zh_CN.UTF-8` 在本机无对应 locale，会打印 `setlocale` 警告，不影响任何命令结果。

### 2.2 版本输出（原始命令与输出）

```text
captured_at=2026-12-20T01:14:07+08:00

## OS / architecture
$ uname -srm
Linux 6.18.5 x86_64
$ uname -m
x86_64
$ grep -E "^(PRETTY_NAME|VERSION_ID)=" /etc/os-release
PRETTY_NAME="Debian GNU/Linux 13 (trixie)"
VERSION_ID="13"
$ ldd --version | head -1
ldd (Debian GLIBC 2.41-12+deb13u6) 2.41

## C toolchain
$ gcc --version
gcc (Debian 14.2.0-19) 14.2.0
$ cc --version
cc (Debian 14.2.0-19) 14.2.0
$ make --version
GNU Make 4.4.1
$ dpkg-query -W -f='${Package} ${Version}\n' build-essential gcc make libc6-dev
build-essential 12.12
gcc 4:14.2.0-1
libc6-dev 2.41-12+deb13u6
make 4.4.1-2

## Rust
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ rustc -vV
rustc 1.100.1 (20ddd0171 2026-11-25)
binary: rustc
commit-hash: 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf
commit-date: 2026-11-25
host: x86_64-unknown-linux-gnu
release: 1.100.1
LLVM version: 23.1.5
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
$ rustup toolchain list
1.100.1-x86_64-unknown-linux-gnu (active, default)
$ rustup show
Default host: x86_64-unknown-linux-gnu
rustup home:  /home/<用户>/.rustup

installed toolchains
--------------------
1.100.1-x86_64-unknown-linux-gnu (active, default)

active toolchain
----------------
name: 1.100.1-x86_64-unknown-linux-gnu
active because: it's the default toolchain
installed targets:
  x86_64-unknown-linux-gnu
$ rustup component list --installed
cargo-x86_64-unknown-linux-gnu
rust-std-x86_64-unknown-linux-gnu
rustc-x86_64-unknown-linux-gnu
$ rustup --version
rustup 1.29.4 (373310ae7 2026-12-15)
info: This is the version for the rustup toolchain manager, not the rustc compiler.
info: the currently active `rustc` version is `rustc 1.100.1 (20ddd0171 2026-11-25)`

## Node / pnpm
$ node --version
v24.24.0
$ node -p process.execPath
/opt/nodejs/node-v24.24.0-linux-x64/bin/node
$ npm --version
11.21.3
$ pnpm --version
10.12.4
$ command -v node npm pnpm
/usr/local/bin/node
/usr/local/bin/npm
/usr/local/bin/pnpm

## Other
$ git --version
git version 2.47.3
$ which node pnpm rustc cargo
/usr/local/bin/node
/usr/local/bin/pnpm
/usr/local/bin/rustc
/usr/local/bin/cargo
```

干净环境（`env -i HOME=/home/<用户> PATH=/usr/local/bin:/usr/bin:/bin`）复核：

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
$ rustup toolchain list
1.100.1-x86_64-unknown-linux-gnu (active, default)
$ node --version
v24.24.0
$ pnpm --version
10.12.4
$ cargo deny --version
cargo-deny 0.22.3
$ cargo audit --version
cargo-audit-audit 0.23.0
exit=0
```

结论：Rust 确认为 **1.100.1**，Node **v24.24.0 ≥ 24.9**，pnpm **10.12.4 可用**，C 编译链可用。

---

## 3. edition 2024 smoke test

- 临时 crate 路径：`<历史工作区>/smoke-2024`（不进入交付仓库，仅用于本卡验证）。
- 固定工具链：`rust-toolchain.toml` 指定 `channel = "1.100.1"`。
- 清单声明：`edition = "2024"`、`rust-version = "1.100.1"`、`license = "MIT"`。
- 测试用例使用 edition 2024 才允许的 let-chain 语法（`if let Some(v) = value && v == 2 { ... }`），确保验证的是 edition 2024 而非仅编译开关。

### 3.1 crate 文件

`rust-toolchain.toml`：

```toml
[toolchain]
channel = "1.100.1"
profile = "minimal"
```

`Cargo.toml`：

```toml
[package]
name = "edition2024-smoke"
version = "0.1.0"
edition = "2024"
rust-version = "1.100.1"
license = "MIT"
description = "T-B01 edition 2024 / rust-version 1.100.1 smoke test crate"
publish = false

[dependencies]
```

`src/main.rs`：

```rust
fn main() {
    let msg = format!("edition-2024 smoke ok: {}", 1 + 1);
    println!("{msg}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn edition_2024_let_chains_compile_and_pass() {
        let value = Some(2);
        let sum = if let Some(v) = value && v == 2 { v * 3 } else { 0 };
        assert_eq!(sum, 6);
        assert_eq!(format!("edition-2024 smoke ok: {}", sum), "edition-2024 smoke ok: 6");
    }
}
```

`deny.toml`（临时许可证策略，见 §4）：

```toml
# T-B01 临时策略：许可证口径暂按 MIT（待用户确认）；
# advisories / bans / sources 采用 cargo-deny 默认策略。
[licenses]
allow = ["MIT"]

[advisories]

[bans]

[sources]
```

### 3.2 完整命令、退出码与输出

> 已执行 `cargo clean` 后重新运行，确保是实际编译而非全缓存。中间出现的 `warning: unused import` 已在正式运行前从测试模块移除，以下为最终干净运行的完整输出。

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
exit=0
$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)
exit=0
$ rustup toolchain list
1.100.1-x86_64-unknown-linux-gnu (active, default)
exit=0
$ cargo metadata --no-deps --format-version 1
{"packages":[{"name":"edition2024-smoke","version":"0.1.0","id":"path+file://<历史工作区>/smoke-2024#edition2024-smoke@0.1.0","license":"MIT","license_file":null,"description":"T-B01 edition 2024 / rust-version 1.100.1 smoke test crate","source":null,"dependencies":[],"targets":[{"kind":["bin"],"crate_types":["bin"],"name":"edition2024-smoke","src_path":"<历史工作区>/smoke-2024/src/main.rs","edition":"2024","doc":true,"doctest":false,"test":true}],"features":{},"manifest_path":"<历史工作区>/smoke-2024/Cargo.toml","metadata":null,"publish":[],"authors":[],"categories":[],"keywords":[],"readme":null,"repository":null,"homepage":null,"documentation":null,"edition":"2024","links":null,"default_run":null,"rust_version":"1.100.1"}],"workspace_members":["path+file://<历史工作区>/smoke-2024#edition2024-smoke@0.1.0"],"workspace_default_members":["path+file://<历史工作区>/smoke-2024#edition2024-smoke@0.1.0"],"resolve":null,"target_directory":"<历史工作区>/smoke-2024/target","build_directory":"<历史工作区>/smoke-2024/target","version":1,"workspace_root":"<历史工作区>/smoke-2024","metadata":null}
exit=0

$ cargo check
    Checking edition2024-smoke v0.1.0 (<历史工作区>/smoke-2024)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.60s
exit=0

$ cargo test
   Compiling edition2024-smoke v0.1.0 (<历史工作区>/smoke-2024)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.71s
     Running unittests src/main.rs (target/debug/build/edition2024-smoke/aaad2b13b2a2c8f4/out/edition2024_smoke-aaad2b13b2a2c8f4)

running 1 test
test tests::edition_2024_let_chains_compile_and_pass ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

exit=0
```

结论：**edition 2024 + `rust-version = "1.100.1"` 在固定工具链 1.100.1 下可编译、可测试**。`cargo metadata` 输出明确包含 `"edition":"2024"` 与 `"rust_version":"1.100.1"`。

---

## 4. cargo-deny 与 cargo-audit

### 4.1 安装

```text
$ cargo install --locked cargo-deny cargo-audit
...
   Installing /home/<用户>/.cargo/bin/cargo-deny
   Installed package `cargo-deny v0.22.3`
...
   Installing /home/<用户>/.cargo/bin/cargo-audit
   Installed package `cargo-audit v0.23.0` (executable `cargo-audit`)
     Summary Successfully installed cargo-deny, cargo-audit!
cargo_install_exit=0
```

安装期间 `cargo install --locked` 提示其锁定依赖中有 yanked 包（`serde 1.0.229`、`serde_core 1.0.229`、`serde_derive 1.0.229`、`pin-project-lite 0.2.17`），仅为告警，安装成功（退出码 0）。详见 `evidence/cargo-install.log`。 【外部历史】

版本：

```text
$ cargo deny --version
cargo-deny 0.22.3
$ cargo audit --version
cargo-audit-audit 0.23.0
```

### 4.2 cargo-deny 实际执行（策略加载）

**临时许可证口径（许可证清单待用户确认）**：`[licenses] allow = ["MIT"]`；`[advisories]`、`[bans]`、`[sources]` 采用 cargo-deny 默认策略。该口径为 T-B01 临时策略，正式依赖许可证清单需在后续任务中由用户确认。

首次无配置直接执行（记录为失败项 F-04）：退出码 4，提示 `unable to find a config path, falling back to default config`，默认配置下 MIT 未被显式允许而 `licenses FAILED`。

写入 `deny.toml` 后的实际执行（已去除 ANSI 色彩控制符；时间戳为 UTC）：

```text
$ cargo deny --version
cargo-deny 0.22.3
exit=0
$ cargo deny --log-level info check
2026-12-19 17:22:55 [INFO] using config from <历史工作区>/smoke-2024/deny.toml
2026-12-19 17:22:55 [INFO] fetching crates for <历史工作区>/smoke-2024/Cargo.toml
2026-12-19 17:22:55 [INFO] No advisory database configured, falling back to default 'https://github.com/RustSec/advisory-db'
2026-12-19 17:22:55 [INFO] fetched crates in 279.349973ms
2026-12-19 17:22:55 [INFO] gathering crates for <历史工作区>/smoke-2024/Cargo.toml
2026-12-19 17:22:55 [INFO] gathered 1 crates in 171ms
2026-12-19 17:22:55 [INFO] advisory database https://github.com/RustSec/advisory-db fetched in 9.953630519s
2026-12-19 17:22:55 [INFO] no workspace dependencies were declared
2026-12-19 17:22:55 [INFO] loading index metadata for crates...
2026-12-19 17:22:55 [INFO] checking bans...
2026-12-19 17:22:55 [INFO] checking licenses...
2026-12-19 17:22:55 [INFO] bans checked in 0ms
2026-12-19 17:22:55 [INFO] checking sources...
2026-12-19 17:22:55 [INFO] cached index metadata loaded in 3ms
2026-12-19 17:22:55 [INFO] checking advisories...
2026-12-19 17:22:55 [INFO] sources checked in 0ms
2026-12-19 17:22:55 [INFO] advisories checked in 0ms
2026-12-19 17:22:55 [INFO] licenses checked in 35ms
 advisories ok: 0 errors, 0 warnings, 0 notes
       bans ok: 0 errors, 0 warnings, 0 notes
   licenses ok: 0 errors, 0 warnings, 1 notes
    sources ok: 0 errors, 0 warnings, 0 notes
exit=0
```

### 4.3 cargo-audit 实际执行

```text
$ cargo audit --version
cargo-audit-audit 0.23.0
exit=0
$ cargo audit
    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1663 security advisories (from /home/<用户>/.cargo/advisory-db)
    Updating crates.io index
    Scanning Cargo.lock for vulnerabilities (1 crate dependencies)
exit=0
```

`cargo audit --json`（退出码 0）：

```json
{"database":{"advisory-count":1663,"last-commit":"c5d0516f42507460e57f18636b3dccc07e4344cb","last-updated":"2026-12-19T15:52:15+01:00"},"lockfile":{"dependency-count":1},"settings":{"target_arch":[],"target_os":[],"severity":null,"ignore":[],"informational_warnings":["unmaintained","unsound","notice"]},"vulnerabilities":{"found":false,"count":0,"list":[]},"warnings":{}}
```

结论：两者均已安装并可运行，策略加载正常。**许可证口径暂按 MIT + cargo-deny/cargo-audit 默认策略；许可证清单（含后续第三方依赖）待用户确认。**

---

## 5. DSH 基线

### 5.1 目标 commit 与约定

- 期望基线：DSH monorepo `master`，commit `f021872327827989da576a8d7e58def98444ec55`（MANIFEST 记录：`2026-12-18T21:41:56+08:00`，subject `feat(experimental): merge host-confirmed duplicate memories`，源路径 `D:\deepseek`）。
- 官方仓库：`https://github.com/deepseek-ai/deepseek-harness.git`（仓库页面 HTTP 200，可公开访问）。
- 历史非官方 TS 包快照来源：`dao-rust-handoff-2026-12-19.zip`，解压于 `<历史工作区>/handoff`。

### 5.2 不可达证据

```text
$ git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55
fatal: remote error: upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55
exit=128

$ curl -sS -o /dev/null -w 'repo_page_http=%{http_code}\n' https://github.com/deepseek-ai/deepseek-harness
repo_page_http=200
$ curl -sS -o /dev/null -w 'commit_page_http=%{http_code}\n' https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55
commit_page_http=404

$ git ls-remote --heads origin
9e7a0955611d0ce6ad198b8b750cbb90ee1d120b	refs/heads/master
$ git ls-remote --tags origin | wc -l
52

$ git cat-file -t f021872327827989da576a8d7e58def98444ec55
fatal: git cat-file: could not get object info
exit=128
```

公开最新 `master` 的内容检查（历史非官方 TS 包快照与文档均不存在）：

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```text
$ git ls-tree --name-only HEAD packages/experimental/ | wc -l
83
$ git ls-tree --name-only HEAD packages/experimental/ | grep -i dao | wc -l
0
$ git ls-tree -r --name-only HEAD | grep -E 'packages/experimental/(dao|client-ui-dao)|docs/plans/.*dao' | wc -l
0
$ git ls-tree --name-only HEAD docs/ | grep -c '^docs/plans'
0
```

**不可达原因**：目标 commit 不属于 `deepseek-ai/deepseek-harness` 公开仓库对象库（`upload-pack` 返回 `not our ref`，commit 页面 404，`git cat-file` 失败）；`git ls-remote` 仅列出 `refs/heads/master` 与 52 个 tag，无目标 commit；公开仓库 `master` 下 83 个 experimental 包中无任何 `dao-*` 包，也无 `docs/plans` 目录。目标 commit 应属内部/未公开历史（历史非官方 TS 包快照 MANIFEST 记录源路径为 `D:\deepseek`）。 【外部历史】

### 5.3 实际获取的官方基线

| 项 | 值 |
|---|---|
| 本地路径 | `<历史工作区>/dsh-baseline`（只读参考，未修改源码；`git status --short` 为空） |
| 官方仓库 | `https://github.com/deepseek-ai/deepseek-harness.git` |
| 获取方式 | `git init` → `git remote add origin <官方仓库>` → `git fetch --depth 1 origin master` → `git checkout FETCH_HEAD`（浅克隆，detached HEAD） |
| 实际 commit | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` |
| commit 时间 / 主题 | `2026-12-17 19:31:37 +0800` / `Merge pull request #10732 from deepseek-harness/worktree-sync-release-dsh-0.3.0-0.3.0-rc.4-to-master` |
| 获取时间 | 2026-12-20 01:05:45 +0800（首次 FETCH_HEAD 时间）；2026-12-20 01:19:21 +0800 为取证重新 fetch 的时间 |
| 位置状态 | detached HEAD at `FETCH_HEAD`，无本地修改 |

### 5.4 与目标 commit / 历史非官方 TS 包快照的差异及影响

| 对比项 | 目标 commit（历史非官方 TS 包快照记录） | 实际官方最新（`9e7a095…`） | 影响 |
|---|---|---|---|
| commit | `f021872327827989da576a8d7e58def98444ec55` | `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b` | 不是同一提交；目标提交在公开仓库不可得 |
| commit 时间 | 2026-12-18 21:41:56 +0800 | 2026-12-17 19:31:37 +0800 | 公开 master 早于目标提交 1 天以上 |
| 历史非官方 TS 包快照（9 个 TS 包） | 历史非官方 TS 包快照含 270 文件（总计 282 文件含文档/README/MANIFEST） | 公开 `packages/experimental/` 83 个目录中 **0 个** `dao-*` 包；全树匹配 DAO 路径 0 条 | 官方最新**不能**作为 DAO 行为基线或原 TS spec 运行宿主 |
| DAO 文档 | 11 份 `docs/plans`、`docs/subsystems` 文档 | 公开仓库无 `docs/plans` 目录 | 同上 【外部历史】 |
| 包版本 | 历史非官方 TS 包快照均 `0.3.0-rc.2`，`engines.dsh: ">=0.3.0-rc.1 <0.4.0"`，`license: MIT` | 根 `package.json`：`version: 0.3.0-rc.4`、`engines.node: "^24.22.3 || >=26.13.1"`、`packageManager: "pnpm@11.28.5"` | 版本线与依赖工具版本不同；后续若运行公开仓需 pnpm 11.28.5，本卡只要求 pnpm 可用（当前 10.12.4） |
| 历史非官方 TS 包快照完整性 | — | 本地解压校验：MANIFEST 282 文件，`verified_ok=282, missing=0, sha256_mismatch=0` | 行为基线以历史非官方 TS 包快照为准，完整性已核验 |

**结论与影响**：

- 已按任务卡要求**显式**改用官方最新，不存在静默替换；实际 commit 为 `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`。
- **DAO 重写的行为基线仍为历史非官方 TS 包快照**（源 commit `f0218723…`），不得用公开最新替代；公开最新缺少历史非官方 TS 包快照与文档，无法在其上运行原 TS 80 个 spec 或搭建 Q5 要求的可运行宿主基线。
- 若后续需要按 Q5 在云主机跑原 TS spec，需用户提供内部仓库访问方式或目标 commit `f0218723…` 的可用镜像；在此之前该项为外部依赖阻塞，不属于本卡环境安装失败。

---

## 6. 失败项逐条记录

### F-01 DSH 目标 commit 不可达

- **命令**：`git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55`
- **退出码**：128
- **stderr 摘录**：`fatal: remote error: upload-pack: not our ref f021872327827989da576a8d7e58def98444ec55`
- **环境信息**：Linux 6.18.5 x86_64 Debian 13；`git 2.47.3`；远程 `https://github.com/deepseek-ai/deepseek-harness.git`；经 `http://127.0.0.1:18080` 代理；仓库页面 200。
- **已尝试修复**：检查 commit 页面（404）、`git cat-file -t`（exit 128）、`git ls-remote --heads/--tags`（仅 master 与 52 tags）、浅克隆官方最新并检查内容（无历史非官方 TS 包快照/文档）。
- **下一步**：按任务卡规则采用官方最新并显式标注差异；请用户/上游提供目标 commit 或内部仓库访问，以解除 Q5 基线运行阻塞。

### F-02 rustup 默认阿里云镜像缺少 1.100.1（404）

- **命令**：`RUSTUP_HOME=/tmp/rustup-mirror-test RUSTUP_DIST_SERVER=https://mirrors.aliyun.com/rustup RUSTUP_UPDATE_ROOT=https://mirrors.aliyun.com/rustup/rustup rustup toolchain install 1.100.1 --profile minimal`
- **退出码**：1
- **stderr 摘录**：`error: could not download nonexistent rust version '1.100.1-x86_64-unknown-linux-gnu': could not download file from 'https://mirrors.aliyun.com/rustup/dist/rust-1.100.1-x86_64-unknown-linux-gnu.tar.gz.sha256' ... http request returned an unsuccessful status code: 404`
- **环境信息**：主机预置 `RUSTUP_DIST_SERVER=https://mirrors.aliyun.com/rustup`、`RUSTUP_UPDATE_ROOT=https://mirrors.aliyun.com/rustup/rustup`；代理 `127.0.0.1:18080`；官方 `https://static.rust-lang.org/dist/channel-rust-1.100.1.toml` 可达（HTTP 200）。
- **已尝试修复**：显式覆盖 `RUSTUP_DIST_SERVER=https://static.rust-lang.org`、`RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup` 后执行 `rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain 1.100.1`，安装成功（`rustc 1.100.1`）。
- **下一步**：无。后续若重装 Rust，需保留该环境变量覆盖（见 §8）。

### F-03 apt 源不可达与 sudo 丢失代理导致 C 编译链安装失败

- **命令与退出码**：
  1. `sudo apt-get update`：退出码 0（仅警告，索引未更新）；stderr 摘录：`Cannot initiate the connection to mirrors.volces.com:80 (240e:940:e010:...): connect (101: 网络不可达)`、`Could not connect to mirrors.volces.com:80 (106.112.195.228), connection timed out`、`W: Some index files failed to download. They have been ignored, or old ones used instead.`。复现（临时空 lists 目录 + 原源）：`apt_volces_exit=0`，同上警告。
  2. `sudo apt-get install -y build-essential`：失败；stderr 摘录：`E: Package 'build-essential' has no installation candidate`（该次命令经 `| tail` 管道未保留原始退出码；按失败处理并记录，未伪造码值）。
  3. 换 `deb.debian.org` 后 `sudo apt-get -o Acquire::ForceIPv4=true update`：stderr 摘录 `Unable to connect to deb.debian.org:http:`，`E: Package 'build-essential' has no installation candidate`（同因：`sudo` 重置环境导致未带代理；见下）。
- **环境信息**：Debian 13 x86_64；系统代理 `HTTP_PROXY=http://127.0.0.1:18080` 仅对普通用户进程生效，`sudo` 默认 `env_reset` 清除了代理；apt 对 IPv6 优先但本机 IPv6 不可达。
- **已尝试修复**：备份 `/etc/apt/sources.list.d/debian.sources` 至 `<历史工作区>/setup/debian.sources.orig`，将 URI 改为 `http://deb.debian.org/debian*`（curl 可达 HTTP 200）；最终使用 `sudo -E` 并显式传 `-o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080` 执行 `apt-get update` 与 `apt-get install -y build-essential`，安装成功（`gcc 14.2.0`、`make 4.4.1`）。
- **下一步**：无。系统 apt 源已改为 `deb.debian.org`；后续 apt 安装需带代理参数（见 §8）。

### F-04 cargo-deny 默认配置拒绝 MIT 许可证

- **命令**：`cargo deny check`（无 `deny.toml`）
- **退出码**：4
- **stderr 摘录**：
  - `WARN unable to find a config path, falling back to default config`
  - `error[rejected]: failed to satisfy license requirements` / `license = "MIT"` / `rejected: license is not explicitly allowed`
  - `advisories ok, bans ok, licenses FAILED, sources ok`
- **环境信息**：Linux x86_64；`cargo-deny 0.22.3`；`<历史工作区>/smoke-2024`。
- **已尝试修复**：写入临时 `deny.toml`：`[licenses] allow = ["MIT"]`，`advisories`/`bans`/`sources` 使用默认策略；重跑 `cargo deny --log-level info check` 退出码 0，四类检查全部 ok。
- **下一步**：许可证清单待用户确认；后续项目引入依赖后按确认后的清单更新策略并重新审计。

---

## 7. 未实测项与待确认项

1. **Windows x64 未实测**（显式标注，本卡不阻塞）：本卡仅在 Linux x64 云主机执行；Windows 安装与构建由用户本地实测后反馈（Q6 口径）。
2. **许可证清单待用户确认**：当前 cargo-deny 许可证口径仅为临时策略 `allow = ["MIT"]` + 默认 `advisories`/`bans`/`sources`；cargo-audit 使用默认策略。正式依赖许可证清单需用户确认。
3. **DSH 目标 commit 不可达**：公开官方仓库最新不含历史非官方 TS 包快照；原 TS spec 运行/云主机行为基线的搭建依赖目标 commit 或内部仓库，需用户或上游批准提供。
4. **pnpm 版本差异**：当前 `pnpm 10.12.4` 满足“pnpm 可用”；公开 DSH 根清单声明 `packageManager: pnpm@11.28.5`，若后续运行公开仓工具链可能需升级 pnpm，届时单独评估。
5. **cargo 工具安装期 yanked 告警**：`serde 1.0.229`、`serde_core 1.0.229`、`serde_derive 1.0.229`、`pin-project-lite 0.2.17` 在 `cargo install --locked` 过程中被提示 yanked；安装退出码 0，工具可运行；如未来重装出现解析失败，可去掉 `--locked` 或等待上游更新。

---

## 8. 手工复现步骤

> 以下命令均在本次云主机（Debian 13 x86_64，需经代理 `http://127.0.0.1:18080`）实测。若目标机器可直连外网，可去掉所有 `-o Acquire::*::Proxy=...` 与代理相关环境变量。`sudo` 会清除代理环境变量，故必须显式传递。

### 8.1 C 编译链（apt）

```bash
# 1) 备份并切换 apt 源（原 mirrors.volces.com 在本机不可达）
sudo cp /etc/apt/sources.list.d/debian.sources <历史工作区>/setup/debian.sources.orig
sudo sed -i 's|http://mirrors.volces.com/debian|http://deb.debian.org/debian|g' /etc/apt/sources.list.d/debian.sources

# 2) 用代理更新并安装
PROXY=http://127.0.0.1:18080
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY \
  update
sudo -E DEBIAN_FRONTEND=noninteractive apt-get \
  -o Acquire::http::Proxy=$PROXY -o Acquire::https::Proxy=$PROXY \
  install -y build-essential

# 3) 校验
gcc --version | head -1
cc --version | head -1
make --version | head -1
```

### 8.2 Rust 1.100.1（rustup，固定工具链）

```bash
# 关键：覆盖环境预置的阿里云镜像（该镜像无 1.100.1，见 F-02）
export RUSTUP_HOME=/home/<用户>/.rustup
export CARGO_HOME=/home/<用户>/.cargo
export RUSTUP_DIST_SERVER=https://static.rust-lang.org
export RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o <历史工作区>/setup/rustup-init.sh
sh <历史工作区>/setup/rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain 1.100.1

# 链接到 PATH
for b in cargo rustc rustdoc rustup cargo-clippy clippy-driver; do
  sudo ln -sf /home/<用户>/.cargo/bin/$b /usr/local/bin/$b
done

# 校验
rustc --version
cargo --version
rustup toolchain list
```

期望：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`、`1.100.1-x86_64-unknown-linux-gnu (active, default)`。

### 8.3 Node ≥ 24.9 与 pnpm

```bash
cd <历史工作区>/setup
curl -sS -O https://nodejs.org/dist/v24.24.0/node-v24.24.0-linux-x64.tar.xz
curl -sS https://nodejs.org/dist/v24.24.0/SHASUMS256.txt | grep 'node-v24.24.0-linux-x64.tar.xz'
sha256sum node-v24.24.0-linux-x64.tar.xz   # 应为 e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17

sudo mkdir -p /opt/nodejs
sudo tar -xJf node-v24.24.0-linux-x64.tar.xz -C /opt/nodejs
for b in node npm npx corepack; do
  sudo ln -sf /opt/nodejs/node-v24.24.0-linux-x64/bin/$b /usr/local/bin/$b
done

# pnpm 为环境预置（/usr/local/bin/pnpm -> /opt/trae/package-managers/node_modules/.bin/pnpm）
node --version   # v24.24.0
npm --version    # 11.21.3
pnpm --version   # 10.12.4
```

### 8.4 edition 2024 smoke crate

```bash
mkdir -p <历史工作区>/smoke-2024/src && cd <历史工作区>/smoke-2024

cat > rust-toolchain.toml <<'EOF'
[toolchain]
channel = "1.100.1"
profile = "minimal"
EOF

cat > Cargo.toml <<'EOF'
[package]
name = "edition2024-smoke"
version = "0.1.0"
edition = "2024"
rust-version = "1.100.1"
license = "MIT"
description = "T-B01 edition 2024 / rust-version 1.100.1 smoke test crate"
publish = false

[dependencies]
EOF

cat > src/main.rs <<'EOF'
fn main() {
    let msg = format!("edition-2024 smoke ok: {}", 1 + 1);
    println!("{msg}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn edition_2024_let_chains_compile_and_pass() {
        let value = Some(2);
        let sum = if let Some(v) = value && v == 2 { v * 3 } else { 0 };
        assert_eq!(sum, 6);
        assert_eq!(format!("edition-2024 smoke ok: {}", sum), "edition-2024 smoke ok: 6");
    }
}
EOF

cat > deny.toml <<'EOF'
# 临时策略：许可证口径暂按 MIT（待用户确认）；其余采用 cargo-deny 默认策略。
[licenses]
allow = ["MIT"]

[advisories]

[bans]

[sources]
EOF

# 校验与运行
rustc --version
cargo --version
rustup toolchain list
cargo metadata --no-deps --format-version 1   # 确认 "edition":"2024" 与 "rust_version":"1.100.1"
cargo clean
cargo check; echo "check_exit=$?"
cargo test;  echo "test_exit=$?"
```

期望：`check_exit=0`、`test_exit=0`、`test result: ok. 1 passed; 0 failed`。

### 8.5 cargo-deny 与 cargo-audit

```bash
export CARGO_HOME=/home/<用户>/.cargo
cargo install --locked cargo-deny cargo-audit
sudo ln -sf /home/<用户>/.cargo/bin/cargo-deny /usr/local/bin/cargo-deny
sudo ln -sf /home/<用户>/.cargo/bin/cargo-audit /usr/local/bin/cargo-audit

cd <历史工作区>/smoke-2024
cargo deny --version
cargo deny --log-level info check
cargo audit --version
cargo audit
cargo audit --json
```

期望：`cargo-deny 0.22.3`、`cargo-audit-audit 0.23.0`；`cargo deny check` 四类全部 ok、退出码 0；`cargo audit` 退出码 0 且加载 1663 条 advisory、0 漏洞。

### 8.6 DSH 基线获取与核验（只读）

> 【外部历史】以下代码/输出引用外部或历史证据路径（不在本仓库，仅保留历史取证语义）。
```bash
mkdir -p <历史工作区>/dsh-baseline && cd <历史工作区>/dsh-baseline
git init -q
git remote add origin https://github.com/deepseek-ai/deepseek-harness.git

# 1) 尝试目标 commit（预期失败：not our ref，exit 128）
git fetch --depth 1 origin f021872327827989da576a8d7e58def98444ec55; echo "fetch_target_exit=$?"

# 2) 目标不可达：按任务卡取官方最新 master
git fetch --depth 1 origin master
git checkout -q FETCH_HEAD

# 3) 取证
git rev-parse HEAD
git log -1 --format='%H%n%ci%n%s'
git cat-file -t f021872327827989da576a8d7e58def98444ec55; echo "cat_file_exit=$?"
git ls-remote --heads origin
git ls-tree --name-only HEAD packages/experimental/ | wc -l
git ls-tree --name-only HEAD packages/experimental/ | grep -i dao | wc -l
git ls-tree -r --name-only HEAD | grep -E 'packages/experimental/(dao|client-ui-dao)|docs/plans/.*dao' | wc -l
curl -sS -o /dev/null -w 'commit_page_http=%{http_code}\n' \
  https://github.com/deepseek-ai/deepseek-harness/commit/f021872327827989da576a8d7e58def98444ec55
```

期望：目标 fetch 退出 128；实际 HEAD `9e7a0955611d0ce6ad198b8b750cbb90ee1d120b`；`packages/experimental/` 83 项、`dao` 匹配 0；commit 页面 404。

### 8.7 历史非官方 TS 包快照完整性校验

```bash
cd <历史工作区>/handoff
python3 - <<'PY'
import json, hashlib, pathlib
m = json.load(open('MANIFEST.json'))
ok = miss = bad = 0
for f in m['files']:
    p = pathlib.Path(f['path'])
    if not p.exists():
        miss += 1
    elif hashlib.sha256(p.read_bytes()).hexdigest() != f['sha256']:
        bad += 1
    else:
        ok += 1
print(f'ok={ok} missing={miss} mismatch={bad}')
PY
```

期望：`ok=282 missing=0 mismatch=0`。

### 8.8 失败重试速查

| 现象 | 原因 | 处理 |
|---|---|---|
| `apt-get update` 报 `mirrors.volces.com ... 网络不可达/timeout` | 原镜像不可达 | 换 `http://deb.debian.org/debian*`；`sudo` 下显式 `-o Acquire::http::Proxy=...` |
| `apt-get install` 报 `Unable to connect to deb.debian.org:http:` | `sudo` 清除代理 | 用 `sudo -E` 并显式传入 `-o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080` |
| `rustup` 报 `could not download nonexistent rust version 1.100.1... 404` | 预置 `RUSTUP_DIST_SERVER` 指向阿里云镜像，无 1.100.1 | 设置 `RUSTUP_DIST_SERVER=https://static.rust-lang.org` 与 `RUSTUP_UPDATE_ROOT=https://static.rust-lang.org/rustup` 后重装 |
| `git fetch` 目标 commit 报 `upload-pack: not our ref ...` | 目标 commit 不在公开仓库 | 按任务规则改用官方最新并记录差异；向用户/上游索取内部仓库或目标 commit |
| `cargo deny check` 退出 4、`license is not explicitly allowed` | 默认配置无许可证允许清单 | 写入 `deny.toml`，按待确认口径设 `allow = ["MIT"]`（正式清单待用户确认） |

---

## 9. 交付物与文件清单

### 9.1 放置路径

- 工作区主交付物：`<历史工作区>/docs/rust-rewrite/env-baseline.md`（对应仓库相对路径 `docs/deliveries/T-B01/env-baseline.md`）。
- 交付副本目录：`<历史工作区>/rust-rewrite/deliveries/T-B01/`。
- 交付内容：
  - `env-baseline.md`（本文件）
  - `SHA256SUMS.txt`（标准 `sha256sum -c` 格式清单）
  - `FILES.tsv`（本目录文件字节数 / SHA-256 / 路径清单）
  - `evidence/env-versions.txt` 【外部历史】
  - `evidence/smoke-check-test.log` 【外部历史】
  - `evidence/cargo-deny.log` 【外部历史】
  - `evidence/cargo-audit.log` 【外部历史】
  - `evidence/cargo-audit.json` 【外部历史】
  - `evidence/cargo-install.log` 【外部历史】
  - `evidence/dsh-baseline.log` 【外部历史】
  - `evidence/handoff-verify.log` 【外部历史】
  - `evidence/smoke-2024/{Cargo.toml,rust-toolchain.toml,deny.toml,src/main.rs}` 【外部历史】

### 9.2 证据文件清单（字节数与 SHA-256）

以下为 `<历史工作区>/setup/logs/` 原始证据文件（复制到交付目录 `evidence/` 后字节数与哈希一致）： 【外部历史】

| 文件 | 字节数 | SHA-256 |
|---|---:|---|
| `env-versions.txt` | 2233 | `9e460b23694bdc8a5c4bef74494c1ed6c97727332fe740eaff4725589641757b` |
| `smoke-check-test.log` | 2898 | `368763e29b5a6748933a43250810191e975b81f629a6804b36179304e1ef50c4` |
| `cargo-deny.log` | 1821 | `49929ae85e1c9d47ebc3fcba2b0cdac807c20f1f265b9657591e88f8190d3b68` |
| `cargo-audit.log` | 413 | `c93d99c35d7409e27223f08c77aa735b7ff067e93f19338601c77b22c1336525` |
| `cargo-audit.json` | 373 | `c003e96c938ad28863f43a5f084cb82845a308b5699c7c8757c5a7156c0482c9` |
| `dsh-baseline.log` | 2153 | `40a2591ec4f86882d79dd8b6134f41bdae7f747b1502fb49f8ce483f4c61f749` |
| `handoff-verify.log` | 1258 | `569ca556c1fe60d710aa28506f13eeaa60a44ecc46037170fc77827262c91813` |

> `env-baseline.md` 自身的字节数与 SHA-256 无法写入自身内容，见 `deliveries/T-B01/SHA256SUMS.txt` 与本次回报；`cargo-install.log` 为安装全量日志，其字节数与 SHA-256 同样列于 `SHA256SUMS.txt`。 【外部历史】

---

## 10. 下一步

1. 向 dsh-eng-manager 回报本卡结果（含本文件字节数与 SHA-256）。
2. 请用户确认许可证清单口径（当前临时按 MIT + 默认策略）。
3. 请用户/上游决定 DSH 基线路径：提供目标 commit `f0218723…` 或内部仓库访问；在此之前 Q5 所需原 TS spec 运行与宿主基线保持阻塞。
4. Linux 环境已就绪，可继续 Rust 工作区搭建与后续实现任务；Windows x64 由用户本地实测后反馈。
