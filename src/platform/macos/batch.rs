//! Batched packet I/O for macOS utun devices using the private `sendmsg_x` / `recvmsg_x`
//! syscalls.
//!
//! Both functions are exported by `libsystem_kernel` but are not part of the public SDK, so
//! they are resolved at runtime through `dlsym`. When a symbol is unavailable the code falls
//! back to issuing one `write`/`read` per call.
//!
//! References:
//! - <https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/socket_private.h>
//! - quinn-udp `apple_fast.rs`

use crate::platform::unix::tun::{generate_packet_information, is_ipv6};
use crate::platform::unix::Tun;
use crate::PACKET_INFORMATION_LENGTH as PIL;
use std::ffi::CStr;
use std::io;
use std::os::fd::AsRawFd;
use std::sync::OnceLock;

/// Maximum number of packets submitted to the kernel per `sendmsg_x`/`recvmsg_x` call.
///
/// XNU silently clamps the message count to `kern.ipc.maxsendmsgx` /
/// `kern.ipc.maxrecvmsgx`; staying below those limits also keeps the on-stack arrays small.
pub(crate) const BATCH_SIZE: usize = 64;

/// `struct msghdr_x` from `bsd/sys/socket_private.h`.
#[repr(C)]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
struct msghdr_x {
    msg_name: *mut libc::c_void,
    msg_namelen: libc::socklen_t,
    msg_iov: *mut libc::iovec,
    msg_iovlen: libc::c_int,
    msg_control: *mut libc::c_void,
    msg_controllen: libc::socklen_t,
    msg_flags: libc::c_int,
    msg_datalen: libc::size_t,
}

impl msghdr_x {
    const fn zeroed() -> Self {
        Self {
            msg_name: std::ptr::null_mut(),
            msg_namelen: 0,
            msg_iov: std::ptr::null_mut(),
            msg_iovlen: 0,
            msg_control: std::ptr::null_mut(),
            msg_controllen: 0,
            msg_flags: 0,
            msg_datalen: 0,
        }
    }
}

const EMPTY_IOVEC: libc::iovec = libc::iovec {
    iov_base: std::ptr::null_mut(),
    iov_len: 0,
};

type SendmsgXFn =
    unsafe extern "C" fn(libc::c_int, *const msghdr_x, libc::c_uint, libc::c_int) -> isize;
type RecvmsgXFn =
    unsafe extern "C" fn(libc::c_int, *mut msghdr_x, libc::c_uint, libc::c_int) -> isize;

/// Resolves a symbol via `dlsym` on first call and caches the result.
fn resolve_symbol(lock: &OnceLock<usize>, name: &CStr) -> Option<usize> {
    let addr =
        *lock.get_or_init(|| unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) as usize });
    (addr != 0).then_some(addr)
}

fn sendmsg_x_fn() -> Option<SendmsgXFn> {
    static ADDR: OnceLock<usize> = OnceLock::new();
    // SAFETY: the address is a non-null symbol returned by `dlsym` whose C signature is
    // `ssize_t sendmsg_x(int, const struct msghdr_x *, u_int, int)`.
    resolve_symbol(&ADDR, c"sendmsg_x")
        .map(|addr| unsafe { std::mem::transmute::<usize, SendmsgXFn>(addr) })
}

fn recvmsg_x_fn() -> Option<RecvmsgXFn> {
    static ADDR: OnceLock<usize> = OnceLock::new();
    // SAFETY: the address is a non-null symbol returned by `dlsym` whose C signature is
    // `ssize_t recvmsg_x(int, const struct msghdr_x *, u_int, int)`.
    resolve_symbol(&ADDR, c"recvmsg_x")
        .map(|addr| unsafe { std::mem::transmute::<usize, RecvmsgXFn>(addr) })
}

const PI_V4: [u8; PIL] = generate_packet_information(false);
const PI_V6: [u8; PIL] = generate_packet_information(true);

fn invalid_offset() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid offset")
}

/// Outcome of a single batched send syscall.
pub(crate) struct SendOnce {
    /// Number of packets handed to the kernel in this call (on error: the number of packets
    /// that were submitted and must be considered consumed).
    pub(crate) packets: usize,
    /// Number of payload bytes sent (excluding the packet information header).
    pub(crate) bytes: usize,
}

/// Validates the arguments of `send_multiple`.
pub(crate) fn check_send_bufs<B: AsRef<[u8]>>(
    bufs: &[B],
    offset: usize,
    check_ip_version: bool,
) -> io::Result<()> {
    for buf in bufs {
        let Some(packet) = buf.as_ref().get(offset..) else {
            return Err(invalid_offset());
        };
        if check_ip_version {
            is_ipv6(packet)?;
        }
    }
    Ok(())
}

/// Validates the arguments of `recv_multiple`.
pub(crate) fn check_recv_bufs<B: AsRef<[u8]>>(
    bufs: &[B],
    sizes: &[usize],
    offset: usize,
) -> io::Result<()> {
    if bufs.is_empty() || bufs.len() != sizes.len() {
        return Err(io::Error::other("bufs error"));
    }
    if bufs.iter().any(|buf| offset > buf.as_ref().len()) {
        return Err(invalid_offset());
    }
    Ok(())
}

/// Drives `send_once` until every packet has been submitted.
///
/// Mirrors the Linux `send_multiple` semantics: an error does not abort the remaining
/// packets (except for `EBADF` or an interrupt), the last error is returned at the end, otherwise the
/// total number of bytes sent is returned.
///
/// `send_once` returns `Ok(SendOnce)` on success, or `Err((consumed, err))` on failure where
/// `consumed` is the number of packets that must be skipped.
pub(crate) fn send_multiple_loop<B: AsRef<[u8]>>(
    bufs: &[B],
    mut send_once: impl FnMut(&[B]) -> Result<SendOnce, (usize, io::Error)>,
) -> io::Result<usize> {
    let mut idx = 0;
    let mut total = 0;
    let mut err = Ok(());
    while idx < bufs.len() {
        match send_once(&bufs[idx..]) {
            Ok(SendOnce { packets, bytes }) => {
                idx += packets;
                total += bytes;
            }
            Err((consumed, e)) => {
                // `Interrupted` only reaches here from an `InterruptEvent`; EINTR is retried
                // by the syscall wrappers.
                if e.raw_os_error() == Some(libc::EBADF) || e.kind() == io::ErrorKind::Interrupted {
                    return Err(e);
                }
                idx += consumed.max(1);
                err = Err(e);
            }
        }
    }
    err?;
    Ok(total)
}

impl Tun {
    /// Submits up to [`BATCH_SIZE`] packets from `bufs` (starting at `offset`) with a single
    /// `sendmsg_x` call.
    ///
    /// The caller must have validated `bufs` with [`check_send_bufs`] and `bufs` must be
    /// non-empty.
    pub(crate) fn send_multiple_once<B: AsRef<[u8]>>(
        &self,
        bufs: &[B],
        offset: usize,
    ) -> Result<SendOnce, (usize, io::Error)> {
        let Some(sendmsg_x) = sendmsg_x_fn() else {
            return match self.send(&bufs[0].as_ref()[offset..]) {
                Ok(bytes) => Ok(SendOnce { packets: 1, bytes }),
                Err(e) => Err((1, e)),
            };
        };
        let ignore_pi = self.ignore_packet_info();
        let cnt = bufs.len().min(BATCH_SIZE);

        let mut hdrs = [msghdr_x::zeroed(); BATCH_SIZE];
        let mut iovs = [[EMPTY_IOVEC; 2]; BATCH_SIZE];

        for i in 0..cnt {
            let packet = &bufs[i].as_ref()[offset..];
            let hdr = &mut hdrs[i];
            let iov = &mut iovs[i];
            if ignore_pi {
                let pi = match is_ipv6(packet) {
                    Ok(true) => &PI_V6,
                    Ok(false) => &PI_V4,
                    Err(e) => return Err((1, e)),
                };
                iov[0] = libc::iovec {
                    iov_base: pi.as_ptr() as *mut _,
                    iov_len: PIL,
                };
                iov[1] = libc::iovec {
                    iov_base: packet.as_ptr() as *mut _,
                    iov_len: packet.len(),
                };
                hdr.msg_iovlen = 2;
                hdr.msg_datalen = PIL + packet.len();
            } else {
                iov[0] = libc::iovec {
                    iov_base: packet.as_ptr() as *mut _,
                    iov_len: packet.len(),
                };
                hdr.msg_iovlen = 1;
                hdr.msg_datalen = packet.len();
            }
            hdr.msg_iov = iov.as_mut_ptr();
        }

        let fd = self.fd.as_raw_fd();
        let n = loop {
            let ret = unsafe { sendmsg_x(fd, hdrs.as_ptr(), cnt as libc::c_uint, 0) };
            if ret >= 0 {
                break (ret as usize).min(cnt);
            }
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            // `sendmsg_x` does not report how many messages were consumed on failure.
            // For WouldBlock/ENOBUFS nothing was sent, otherwise the kernel consumed (and
            // possibly dropped) the whole batch.
            return Err((cnt, err));
        };
        if n == 0 {
            return Err((cnt, io::Error::from(io::ErrorKind::WouldBlock)));
        }
        let bytes = bufs[..n]
            .iter()
            .map(|buf| buf.as_ref().len() - offset)
            .sum();
        Ok(SendOnce { packets: n, bytes })
    }

    /// Receives up to [`BATCH_SIZE`] packets with a single `recvmsg_x` call.
    ///
    /// Packet `i` is written to `bufs[i][offset..]` and its length stored in `sizes[i]`.
    /// The caller must have validated the arguments with [`check_recv_bufs`].
    pub(crate) fn recv_multiple_once<B: AsMut<[u8]>>(
        &self,
        bufs: &mut [B],
        sizes: &mut [usize],
        offset: usize,
    ) -> io::Result<usize> {
        let Some(recvmsg_x) = recvmsg_x_fn() else {
            sizes[0] = self.recv(&mut bufs[0].as_mut()[offset..])?;
            return Ok(1);
        };
        let ignore_pi = self.ignore_packet_info();
        let cnt = bufs.len().min(sizes.len()).min(BATCH_SIZE);

        let mut heads = [[0u8; PIL]; BATCH_SIZE];
        let mut hdrs = [msghdr_x::zeroed(); BATCH_SIZE];
        let mut iovs = [[EMPTY_IOVEC; 2]; BATCH_SIZE];

        for i in 0..cnt {
            let buf = &mut bufs[i].as_mut()[offset..];
            let iov = &mut iovs[i];
            // Older XNU versions reject a `msghdr_x` whose fields other than the iovec are not
            // zero, so only the iovec is filled in here.
            let hdr = &mut hdrs[i];
            if ignore_pi {
                iov[0] = libc::iovec {
                    iov_base: heads[i].as_mut_ptr() as *mut _,
                    iov_len: PIL,
                };
                iov[1] = libc::iovec {
                    iov_base: buf.as_mut_ptr() as *mut _,
                    iov_len: buf.len(),
                };
                hdr.msg_iovlen = 2;
            } else {
                iov[0] = libc::iovec {
                    iov_base: buf.as_mut_ptr() as *mut _,
                    iov_len: buf.len(),
                };
                hdr.msg_iovlen = 1;
            }
            hdr.msg_iov = iov.as_mut_ptr();
        }

        let fd = self.fd.as_raw_fd();
        let n = loop {
            let ret = unsafe { recvmsg_x(fd, hdrs.as_mut_ptr(), cnt as libc::c_uint, 0) };
            if ret >= 0 {
                break (ret as usize).min(cnt);
            }
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(err);
        };
        for i in 0..n {
            let len = hdrs[i].msg_datalen;
            sizes[i] = if ignore_pi {
                len.saturating_sub(PIL)
            } else {
                len
            };
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msghdr_x_layout() {
        // Matches `struct msghdr_x` on 64-bit Darwin.
        assert_eq!(std::mem::size_of::<msghdr_x>(), 56);
        assert_eq!(std::mem::offset_of!(msghdr_x, msg_datalen), 48);
    }

    #[test]
    fn symbols_resolve() {
        assert!(sendmsg_x_fn().is_some());
        assert!(recvmsg_x_fn().is_some());
    }

    #[test]
    fn send_loop_skips_failed_batches() {
        let bufs = vec![vec![0x45u8; 10]; 5];
        let mut calls = 0;
        let r = send_multiple_loop(&bufs, |rest| {
            calls += 1;
            if calls == 1 {
                Err((2, io::Error::from(io::ErrorKind::WouldBlock)))
            } else {
                Ok(SendOnce {
                    packets: rest.len(),
                    bytes: rest.len() * 10,
                })
            }
        });
        assert_eq!(calls, 2);
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
}
