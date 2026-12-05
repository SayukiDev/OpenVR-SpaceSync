// SPDX-License-Identifier: AGPL-3.0-only
// Linux abstract Unix SOCK_SEQPACKET IPC client for driver_spacesync.

use std::mem::{offset_of, size_of};
use std::os::fd::RawFd;
use std::time::Duration;

use anyhow::{Result, bail};

use crate::protocol::{PROTOCOL_VERSION, Request, Response, ResponseType, SPACESYNC_SOCKET_NAME};

pub struct IpcClient {
    fd: RawFd,
}

impl Default for IpcClient {
    fn default() -> Self {
        Self::new()
    }
}

impl IpcClient {
    pub fn new() -> Self {
        Self { fd: -1 }
    }

    pub fn is_connected(&self) -> bool {
        self.fd >= 0
    }

    pub fn disconnect(&mut self) {
        if self.fd >= 0 {
            // SAFETY: self.fd is an owned valid socket descriptor.
            unsafe {
                libc::close(self.fd);
            }
            self.fd = -1;
        }
    }

    pub fn try_connect(&mut self) -> bool {
        if self.connect_internal(100).is_ok() {
            true
        } else {
            self.disconnect();
            false
        }
    }

    pub fn send_blocking(&mut self, request: &Request) -> Response {
        if !self.is_connected() {
            return Response::default();
        }
        match self.send(request).and_then(|()| self.receive()) {
            Ok(resp) => resp,
            Err(_) => {
                self.disconnect();
                Response::default()
            }
        }
    }

    fn send(&self, request: &Request) -> Result<()> {
        let bytes = request.as_bytes();
        // SAFETY: self.fd is a connected socket, bytes points to valid initialized memory.
        let n = unsafe {
            libc::send(
                self.fd,
                bytes.as_ptr().cast(),
                bytes.len(),
                libc::MSG_NOSIGNAL,
            )
        };
        if n != bytes.len() as isize {
            bail!(
                "Error writing IPC request: {}",
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }

    fn receive(&self) -> Result<Response> {
        let mut resp = Response::default();
        let buf = resp.as_bytes_mut();
        // SAFETY: self.fd is a connected socket, buf points to valid writable memory.
        let n = unsafe { libc::recv(self.fd, buf.as_mut_ptr().cast(), buf.len(), 0) };
        if n < 0 {
            bail!(
                "Error reading IPC response: {}",
                std::io::Error::last_os_error()
            );
        }
        if n != size_of::<Response>() as isize {
            bail!("Invalid IPC response with size {n}");
        }
        Ok(resp)
    }

    fn set_rcv_timeout(&self, timeout: Duration) {
        let tv = libc::timeval {
            tv_sec: timeout.as_secs() as libc::time_t,
            tv_usec: timeout.subsec_micros() as libc::suseconds_t,
        };
        // SAFETY: valid socket fd and properly sized timeval struct.
        unsafe {
            libc::setsockopt(
                self.fd,
                libc::SOL_SOCKET,
                libc::SO_RCVTIMEO,
                (&raw const tv).cast(),
                size_of::<libc::timeval>() as libc::socklen_t,
            );
        }
    }

    fn connect_internal(&mut self, wait_ms: u64) -> Result<()> {
        self.disconnect();
        // SAFETY: creating an AF_UNIX SOCK_SEQPACKET socket.
        let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0) };
        if fd < 0 {
            bail!("socket() failed: {}", std::io::Error::last_os_error());
        }
        self.fd = fd;

        // SAFETY: zeroed sockaddr_un is valid.
        let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        let name = SPACESYNC_SOCKET_NAME.as_bytes();
        // Abstract namespace socket: leading NUL byte followed by name.
        for (i, &b) in name.iter().enumerate() {
            addr.sun_path[1 + i] = b as libc::c_char;
        }
        let len = (offset_of!(libc::sockaddr_un, sun_path) + 1 + name.len()) as libc::socklen_t;

        // SAFETY: addr and len describe a valid abstract unix socket address.
        let rc = unsafe { libc::connect(self.fd, (&raw const addr).cast(), len) };
        if rc != 0 {
            bail!("SpaceSync driver unavailable");
        }

        self.set_rcv_timeout(Duration::from_millis(wait_ms));
        self.send(&Request::handshake())?;
        let resp = self.receive()?;
        self.set_rcv_timeout(Duration::from_secs(2));

        if resp.kind != ResponseType::Handshake || resp.protocol_version() != Some(PROTOCOL_VERSION) {
            bail!(
                "Incorrect driver version (client: {}, driver: {:?})",
                PROTOCOL_VERSION,
                resp.protocol_version()
            );
        }
        Ok(())
    }
}

impl Drop for IpcClient {
    fn drop(&mut self) {
        self.disconnect();
    }
}
