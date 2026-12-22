// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 传输层抽象：Unix 文件系统 socket（主用）与 127.0.0.1 回环 TCP（Windows/
//! 跨平台回退）。

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
#[cfg(unix)]
use std::path::Path;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};

use crate::error::SidecarError;
#[cfg(unix)]
use crate::runtime::{ensure_runtime_dir, remove_if_exists};

/// 已绑定的监听器。
pub enum BoundListener {
    #[cfg(unix)]
    Unix(UnixListener, std::path::PathBuf),
    Tcp(TcpListener),
}

impl BoundListener {
    /// 绑定 Unix 文件系统 socket：创建 `0700` 目录、清理残留 socket、
    /// 绑定后把 socket 权限收紧为 `0600`。
    #[cfg(unix)]
    pub fn bind_unix(path: &Path) -> Result<Self, SidecarError> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            ensure_runtime_dir(parent)?;
        }
        remove_if_exists(path)?;
        let listener = UnixListener::bind(path)
            .map_err(|error| SidecarError::runtime(format!("bind unix socket failed: {}", error.kind())))?;
        set_unix_socket_mode(path)?;
        Ok(Self::Unix(listener, path.to_path_buf()))
    }

    /// 绑定 TCP 监听器；只接受 `127.0.0.1`。
    pub fn bind_tcp(address: &str) -> Result<Self, SidecarError> {
        let parsed: SocketAddr = address
            .parse()
            .map_err(|_| SidecarError::Config("listen address must be 127.0.0.1:PORT".to_owned()))?;
        if !parsed.ip().is_loopback() || parsed.ip().to_string() != "127.0.0.1" {
            return Err(SidecarError::Config(
                "tcp transport must bind 127.0.0.1 only".to_owned(),
            ));
        }
        let listener = TcpListener::bind(parsed)
            .map_err(|error| SidecarError::runtime(format!("bind loopback tcp failed: {}", error.kind())))?;
        let local = listener.local_addr().map_err(SidecarError::Io)?;
        if !local.ip().is_loopback() || local.ip().to_string() != "127.0.0.1" {
            return Err(SidecarError::runtime(
                "bound tcp address is not loopback 127.0.0.1",
            ));
        }
        Ok(Self::Tcp(listener))
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        match self {
            #[cfg(unix)]
            Self::Unix(_, _) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "unix socket has no ip address",
            )),
            Self::Tcp(listener) => listener.local_addr(),
        }
    }

    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(listener, _) => listener.set_nonblocking(nonblocking),
            Self::Tcp(listener) => listener.set_nonblocking(nonblocking),
        }
    }

    pub fn accept(&self) -> io::Result<ServerStream> {
        match self {
            #[cfg(unix)]
            Self::Unix(listener, _) => listener.accept().map(|(stream, _)| ServerStream::Unix(stream)),
            Self::Tcp(listener) => listener.accept().map(|(stream, _)| ServerStream::Tcp(stream)),
        }
    }
}

#[cfg(unix)]
fn set_unix_socket_mode(path: &Path) -> Result<(), SidecarError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| SidecarError::runtime(format!("set socket permissions failed: {}", error.kind())))
}

/// 统一服务端流。
pub enum ServerStream {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl ServerStream {
    pub fn try_clone(&self) -> io::Result<Self> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.try_clone().map(Self::Unix),
            Self::Tcp(stream) => stream.try_clone().map(Self::Tcp),
        }
    }

    pub fn shutdown_both(&self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.shutdown(std::net::Shutdown::Both),
            Self::Tcp(stream) => stream.shutdown(std::net::Shutdown::Both),
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.set_read_timeout(timeout),
            Self::Tcp(stream) => stream.set_read_timeout(timeout),
        }
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.set_write_timeout(timeout),
            Self::Tcp(stream) => stream.set_write_timeout(timeout),
        }
    }
}

impl Read for ServerStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.read(buf),
            Self::Tcp(stream) => stream.read(buf),
        }
    }
}

impl Write for ServerStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.write(buf),
            Self::Tcp(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.flush(),
            Self::Tcp(stream) => stream.flush(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_bind_rejects_non_loopback() {
        assert!(BoundListener::bind_tcp("0.0.0.0:0").is_err());
        assert!(BoundListener::bind_tcp("192.0.2.1:0").is_err());
        assert!(BoundListener::bind_tcp("not-an-address").is_err());
    }

    #[test]
    fn tcp_bind_loopback_reports_loopback_address() {
        let listener = BoundListener::bind_tcp("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        assert_eq!(address.ip().to_string(), "127.0.0.1");
    }
}
