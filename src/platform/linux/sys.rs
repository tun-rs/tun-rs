use libc::{c_int, ifreq, in6_ifreq};
use nix::{ioctl_read, ioctl_read_bad, ioctl_write_int, ioctl_write_ptr, ioctl_write_ptr_bad};

ioctl_read_bad!(siocgifflags, 0x8913, ifreq);
ioctl_write_ptr_bad!(siocsifflags, 0x8914, ifreq);
ioctl_read_bad!(siocgifaddr, 0x8915, ifreq);
ioctl_write_ptr_bad!(siocsifaddr, 0x8916, ifreq);
ioctl_write_ptr_bad!(siocsifaddr_in6, 0x8916, in6_ifreq);
ioctl_write_ptr_bad!(siocdifaddr, 0x8936, ifreq);
ioctl_write_ptr_bad!(siocdifaddr_in6, 0x8936, in6_ifreq);
ioctl_read_bad!(siocgifdstaddr, 0x8917, ifreq);
ioctl_write_ptr_bad!(siocsifdstaddr, 0x8918, ifreq);
ioctl_read_bad!(siocgifbrdaddr, 0x8919, ifreq);
ioctl_write_ptr_bad!(siocsifbrdaddr, 0x891a, ifreq);
ioctl_read_bad!(siocgifnetmask, 0x891b, ifreq);
ioctl_write_ptr_bad!(siocsifnetmask, 0x891c, ifreq);
ioctl_write_ptr_bad!(siocsifnetmask_in6, 0x891c, in6_ifreq);
ioctl_read_bad!(siocgifmtu, 0x8921, ifreq);
ioctl_write_ptr_bad!(siocsifmtu, 0x8922, ifreq);
ioctl_write_ptr_bad!(siocsifname, 0x8923, ifreq);

ioctl_read_bad!(siocgifhwaddr, 0x8927, ifreq);
ioctl_write_ptr_bad!(siocsifhwaddr, 0x8924, ifreq);
ioctl_read_bad!(tx_queue_len, 0x8942, ifreq);
ioctl_write_ptr_bad!(change_tx_queue_len, 0x8943, ifreq);

ioctl_read!(tungetiff, b'T', 210, c_int);

ioctl_write_ptr!(tunsetiff, b'T', 202, c_int);
ioctl_write_int!(tunsetpersist, b'T', 203);
ioctl_write_int!(tunsetowner, b'T', 204);
ioctl_write_int!(tunsetgroup, b'T', 206);
ioctl_write_int!(tunsetoffload, b'T', 208);
ioctl_write_ptr!(tunsetvnethdrsz, b'T', 216, c_int);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tun_integer_ioctls_accept_values() {
        let _: unsafe fn(c_int, libc::c_ulong) -> nix::Result<c_int> = tunsetpersist;
        let _: unsafe fn(c_int, libc::c_ulong) -> nix::Result<c_int> = tunsetowner;
        let _: unsafe fn(c_int, libc::c_ulong) -> nix::Result<c_int> = tunsetgroup;
        let _: unsafe fn(c_int, libc::c_ulong) -> nix::Result<c_int> = tunsetoffload;
    }
}
