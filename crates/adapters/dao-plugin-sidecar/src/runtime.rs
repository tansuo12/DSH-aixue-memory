// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 运行时文件与单实例锁。
//!
//! - 运行时目录在 Unix 上收紧为 `0700`（目录必须有 owner 执行位才能创建/连接
//!   socket；`0600` 目录无法遍历，因此采用最小可用权限 `0700`）；
//! - socket 与令牌/锁文件在 Unix 上权限为 `0600`；
//! - 单实例锁使用 OS 文件锁（进程退出/崩溃自动释放）叠加进程内注册表，
//!   第二实例立即拒绝；锁文件保留以避免 unlink 竞争；
//! - 优雅关停时删除 socket 与令牌文件；崩溃残留的 socket 由下一个持有锁的实例清理。

use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::json;

use crate::error::SidecarError;

/// 锁文件权限错误类型之外的进程内锁注册表。
static ACTIVE_LOCKS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

fn registry() -> &'static Mutex<HashSet<PathBuf>> {
    ACTIVE_LOCKS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn lock_registry() -> std::sync::MutexGuard<'static, HashSet<PathBuf>> {
    registry().lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn canonical_key(path: &Path) -> PathBuf {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().map(PathBuf::from).unwrap_or_default();
    let resolved = std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    resolved.join(file_name)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), SidecarError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .map_err(|error| SidecarError::runtime(format!("set permissions failed: {}", error.kind())))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), SidecarError> {
    Ok(())
}

/// 创建运行时目录；仅在目录由本进程新建时收紧为 Unix `0700`。
///
/// 已存在的目录不擅自 chmod（避免把 `/tmp` 等用户给定父目录改成 `0700`）；
/// 调用方应为 sidecar 指定专用的 owner-only 运行时目录。
pub fn ensure_runtime_dir(dir: &Path) -> Result<(), SidecarError> {
    if dir.exists() {
        let metadata = std::fs::metadata(dir)
            .map_err(|error| SidecarError::runtime(format!("stat runtime dir failed: {}", error.kind())))?;
        if !metadata.is_dir() {
            return Err(SidecarError::runtime("runtime dir path is not a directory"));
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir)
        .map_err(|error| SidecarError::runtime(format!("create runtime dir failed: {}", error.kind())))?;
    set_mode(dir, 0o700)
}

/// 删除残留文件（不存在视为成功）。
pub fn remove_if_exists(path: &Path) -> Result<(), SidecarError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(SidecarError::runtime(format!(
            "remove stale runtime file failed: {}",
            error.kind()
        ))),
    }
}

/// 优雅关停时清理的 socket / 令牌文件守卫。
#[derive(Debug, Default)]
pub struct RuntimeFiles {
    socket: Option<PathBuf>,
    token: Option<PathBuf>,
}

impl RuntimeFiles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_socket(&mut self, path: PathBuf) {
        self.socket = Some(path);
    }

    pub fn set_token(&mut self, path: PathBuf) {
        self.token = Some(path);
    }

    pub fn socket_path(&self) -> Option<&Path> {
        self.socket.as_deref()
    }

    pub fn token_path(&self) -> Option<&Path> {
        self.token.as_deref()
    }

    /// 显式清理；Drop 时再次 best-effort 清理。
    pub fn cleanup(&mut self) {
        if let Some(path) = self.socket.take() {
            let _ = remove_if_exists(&path);
        }
        if let Some(path) = self.token.take() {
            let _ = remove_if_exists(&path);
        }
    }
}

impl Drop for RuntimeFiles {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// 单实例锁守卫；Drop 时释放 OS 锁与进程内登记。
pub struct SidecarLock {
    key: PathBuf,
    file: Option<File>,
}

impl SidecarLock {
    /// 获取排他单实例锁；已有活动实例时返回 `SidecarError::AlreadyRunning`。
    pub fn acquire(lock_file: &Path) -> Result<Self, SidecarError> {
        if let Some(parent) = lock_file.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            ensure_runtime_dir(parent)?;
        }
        let key = canonical_key(lock_file);
        {
            let active = lock_registry();
            if active.contains(&key) {
                return Err(SidecarError::AlreadyRunning);
            }
        }
        let mut options = OpenOptions::new();
        options.create(true).read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(lock_file)
            .map_err(|error| SidecarError::runtime(format!("open lock file failed: {}", error.kind())))?;
        set_mode(lock_file, 0o600)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(SidecarError::AlreadyRunning),
            Err(TryLockError::Error(error)) => {
                return Err(SidecarError::runtime(format!(
                    "acquire lock failed: {}",
                    error.kind()
                )));
            }
        }
        {
            let mut active = lock_registry();
            if !active.insert(key.clone()) {
                let _ = file.unlock();
                return Err(SidecarError::AlreadyRunning);
            }
        }
        let _ = file.set_len(0);
        let _ = writeln!(file, "{}", std::process::id());
        let _ = file.flush();
        Ok(Self {
            key,
            file: Some(file),
        })
    }
}

impl Drop for SidecarLock {
    fn drop(&mut self) {
        {
            let mut active = lock_registry();
            active.remove(&self.key);
        }
        if let Some(file) = self.file.take() {
            let _ = file.unlock();
            drop(file);
        }
    }
}

/// 写入 `0600` 令牌文件（JSON：token/address/protocolVersion）。
pub fn write_token_file(
    path: &Path,
    token: &str,
    address: &SocketAddr,
    protocol_version: &str,
) -> Result<(), SidecarError> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        ensure_runtime_dir(parent)?;
    }
    remove_if_exists(path)?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dao-sidecar.token".to_owned());
    let temp_path = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    remove_if_exists(&temp_path)?;
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temp_path)
        .map_err(|error| SidecarError::runtime(format!("create token file failed: {}", error.kind())))?;
    set_mode(&temp_path, 0o600)?;
    let payload = json!({
        "token": token,
        "address": address.to_string(),
        "protocolVersion": protocol_version,
    });
    let mut bytes = serde_json::to_vec(&payload).map_err(|_| SidecarError::runtime("encode token file failed"))?;
    bytes.push(b'\n');
    let write_result = file
        .write_all(&bytes)
        .and_then(|()| file.flush());
    drop(file);
    if let Err(error) = write_result {
        let _ = remove_if_exists(&temp_path);
        return Err(SidecarError::runtime(format!(
            "write token file failed: {}",
            error.kind()
        )));
    }
    std::fs::rename(&temp_path, path).map_err(|error| {
        let _ = remove_if_exists(&temp_path);
        SidecarError::runtime(format!("install token file failed: {}", error.kind()))
    })?;
    set_mode(path, 0o600)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dao-sidecar-runtime-{}-{label}-{sequence}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn single_instance_lock_rejects_second_and_releases_on_drop() {
        let dir = temp_dir("lock");
        let lock_path = dir.join("sidecar.lock");
        let first = SidecarLock::acquire(&lock_path).unwrap();
        let second = SidecarLock::acquire(&lock_path);
        assert!(matches!(second, Err(SidecarError::AlreadyRunning)));
        drop(first);
        let third = SidecarLock::acquire(&lock_path).unwrap();
        drop(third);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn runtime_files_have_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("perm");
        let runtime_dir = dir.join("run");
        ensure_runtime_dir(&runtime_dir).unwrap();
        assert_eq!(std::fs::metadata(&runtime_dir).unwrap().permissions().mode() & 0o777, 0o700);
        let token = runtime_dir.join("sidecar.token");
        let address: SocketAddr = "127.0.0.1:12345".parse().unwrap();
        write_token_file(&token, "00", &address, "1.0").unwrap();
        assert_eq!(std::fs::metadata(&token).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn runtime_files_cleanup_removes_socket_and_token() {
        let dir = temp_dir("cleanup");
        let socket = dir.join("x.sock");
        let token = dir.join("x.token");
        std::fs::write(&socket, b"").unwrap();
        std::fs::write(&token, b"").unwrap();
        let mut files = RuntimeFiles::new();
        files.set_socket(socket.clone());
        files.set_token(token.clone());
        files.cleanup();
        assert!(!socket.exists());
        assert!(!token.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
