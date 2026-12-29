use crate::{
    builder::DeviceConfig,
    platform::{macos::sys::*, unix::sockaddr_union},
    ToIpv4Address, ToIpv4Netmask, ToIpv6Address, ToIpv6Netmask,
};

//const OVERWRITE_SIZE: usize = std::mem::size_of::<libc::__c_anonymous_ifr_ifru>();

use crate::platform::macos::batch::{
    check_recv_bufs, check_send_bufs, send_multiple_loop, SendOnce,
};
use crate::platform::macos::tuntap::TunTap;
use crate::platform::unix::device::{ctl, ctl_v6};
use crate::platform::unix::Tun;
use crate::platform::ETHER_ADDR_LEN;
use libc::{self, c_char, c_short, IFF_RUNNING, IFF_UP};
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{io, mem, net::IpAddr, os::unix::io::AsRawFd, ptr, sync::RwLock};

/// A TUN device using the TUN macOS driver.
pub struct DeviceImpl {
    pub(crate) tun: TunTap,
    pub(crate) op_lock: RwLock<()>,
    pub(crate) associate_route: AtomicBool,
}

impl DeviceImpl {
    /// Create a new `Device` for the given `Configuration`.
    pub(crate) fn new(config: DeviceConfig) -> io::Result<Self> {
        let associate_route = config.associate_route;
        let tun_tap = TunTap::new(config)?;
        let associate_route = if tun_tap.is_tun() {
            associate_route.unwrap_or(true)
        } else {
            false
        };
        let device_impl = DeviceImpl {
            tun: tun_tap,
            op_lock: RwLock::new(()),
            associate_route: AtomicBool::new(associate_route),
        };
        Ok(device_impl)
    }
    pub(crate) fn from_tun(tun: Tun) -> io::Result<Self> {
        Ok(Self {
            tun: TunTap::Tun(tun),
            op_lock: RwLock::new(()),
            associate_route: AtomicBool::new(true),
        })
    }
    #[cfg(any(feature = "async_io", feature = "async_tokio"))]
    #[inline]
    pub(crate) fn writable_fd(&self) -> std::os::fd::RawFd {
        self.tun.writable_fd()
    }
    /// Prepare a new request.
    fn request(&self) -> io::Result<libc::ifreq> {
        self.tun.request()
    }
    fn request_v6(&self) -> io::Result<in6_ifreq> {
        self.tun.request_v6()
    }

    pub(crate) fn calc_dest_addr(&self, addr: IpAddr, netmask: IpAddr) -> io::Result<IpAddr> {
        let prefix_len = ipnet::ip_mask_to_prefix(netmask)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
        Ok(ipnet::IpNet::new(addr, prefix_len)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?
            .broadcast())
    }

    /// Set the IPv4 alias of the device.
    fn add_address(
        &self,
        addr: Ipv4Addr,
        dest: Ipv4Addr,
        mask: Ipv4Addr,
        associate_route: bool,
    ) -> io::Result<()> {
        let tun_name = self.name_impl()?;
        unsafe {
            let mut req: ifaliasreq = mem::zeroed();
            ptr::copy_nonoverlapping(
                tun_name.as_ptr() as *const c_char,
                req.ifra_name.as_mut_ptr(),
                tun_name.len(),
            );
            req.ifra_addr = sockaddr_union::from((addr, 0)).addr;
            req.ifra_broadaddr = sockaddr_union::from((dest, 0)).addr;
            req.ifra_mask = sockaddr_union::from((mask, 0)).addr;

            if let Err(err) = siocaifaddr(ctl()?.as_raw_fd(), &req) {
                return Err(io::Error::from(err));
            }
            if let Err(e) = self.add_route(addr.into(), mask.into(), associate_route) {
                log::warn!("{e:?}");
            }
            Ok(())
        }
    }
    fn remove_route(&self, addr: IpAddr, netmask: IpAddr, associate_route: bool) -> io::Result<()> {
        if !associate_route {
            return Ok(());
        }
        let if_index = self.if_index_impl()?;
        let mut manager = route_manager::RouteManager::new()?;
        let net = ipnet::IpNet::with_netmask(addr, netmask)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
        let prefix_len = net.prefix_len();
        let route = route_manager::Route::new(net.network(), prefix_len)
            .with_gateway(addr)
            .with_if_index(if_index);
        manager.delete(&route)?;
        Ok(())
    }
    fn add_route(&self, addr: IpAddr, netmask: IpAddr, associate_route: bool) -> io::Result<()> {
        if !associate_route {
            return Ok(());
        }
        let if_index = self.if_index_impl()?;
        let mut manager = route_manager::RouteManager::new()?;
        let net = ipnet::IpNet::with_netmask(addr, netmask)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
        let prefix_len = net.prefix_len();
        let route = route_manager::Route::new(net.network(), prefix_len)
            .with_gateway(addr)
            .with_if_index(if_index);
        manager.add(&route)?;
        Ok(())
    }
    fn remove_all_address_v4(&self, associate_route: bool) -> io::Result<()> {
        let mut req_v4 = self.request()?;

        if let Ok(addrs) = crate::platform::get_if_addrs_by_name(self.name_impl()?) {
            for v in addrs {
                let Some(addr) = v.address.ip_addr() else {
                    continue;
                };
                let Some(netmask) = v.address.netmask() else {
                    continue;
                };
                if addr.is_ipv6() || netmask.is_ipv6() {
                    continue;
                }
                unsafe {
                    req_v4.ifr_ifru.ifru_addr = sockaddr_union::from((addr, 0)).addr;
                    if let Err(err) = siocdifaddr(ctl()?.as_raw_fd(), &req_v4) {
                        return Err(io::Error::from(err));
                    }
                }
                if let Err(e) = self.remove_route(addr, netmask, associate_route) {
                    log::warn!("remove_route {addr}-{netmask},{e}")
                }
            }
        }
        Ok(())
    }
    /// Sets the IPv4 network address, netmask, and an optional destination address.
    /// Remove all previous set IPv4 addresses and set the specified address.
    fn set_network_address_impl<IPv4: ToIpv4Address, Netmask: ToIpv4Netmask>(
        &self,
        address: IPv4,
        netmask: Netmask,
        destination: Option<IPv4>,
        associate_route: bool,
    ) -> io::Result<()> {
        let netmask = netmask.netmask()?;
        let address = address.ipv4()?;
        let default_dest = self.calc_dest_addr(address.into(), netmask.into())?;
        let IpAddr::V4(default_dest) = default_dest else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid destination for address/netmask",
            ));
        };
        let dest = destination
            .map(|v| v.ipv4())
            .transpose()?
            .unwrap_or(default_dest);
        self.remove_all_address_v4(associate_route)?;
        self.add_address(address, dest, netmask, associate_route)?;
        Ok(())
    }
    pub(crate) fn name_impl(&self) -> io::Result<String> {
        self.tun.name()
    }
}

// Public User Interface
impl DeviceImpl {
    /// Retrieves the name of the network interface.
    pub fn name(&self) -> io::Result<String> {
        let _guard = crate::platform::unix::read_operation_lock(&self.op_lock);
        self.name_impl()
    }
    /// System behavior:
    /// On macOS, adding an IP to a feth interface will automatically add a route,
    /// while adding an IP to an utun interface will not.
    ///
    /// If false, the program will not modify or manage routes in any way, allowing the system to handle all routing natively.
    /// If true (default), the program will automatically add or remove routes to provide consistent routing behavior across all platforms.
    /// Set this to be false to obtain the platform's default routing behavior.
    pub fn set_associate_route(&self, associate_route: bool) {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        if self.tun.is_tun() {
            self.associate_route
                .store(associate_route, Ordering::Relaxed);
        }
    }
    /// Retrieve whether route is associated with the IP setting interface, see [`DeviceImpl::set_associate_route`]
    pub fn associate_route(&self) -> bool {
        let _guard = crate::platform::unix::read_operation_lock(&self.op_lock);
        self.associate_route.load(Ordering::Relaxed)
    }
    /// Enables or disables the network interface.
    ///
    /// If `value` is true, the interface is enabled by setting the IFF_UP and IFF_RUNNING flags.
    /// If false, the IFF_UP flag is cleared. The change is applied using a system call.
    pub fn enabled(&self, value: bool) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        unsafe {
            let ctl = ctl()?;
            let mut req = self.request()?;

            if let Err(err) = siocgifflags(ctl.as_raw_fd(), &mut req) {
                return Err(io::Error::from(err));
            }

            if value {
                req.ifr_ifru.ifru_flags |= (IFF_UP | IFF_RUNNING) as c_short;
            } else {
                req.ifr_ifru.ifru_flags &= !(IFF_UP as c_short);
            }

            if let Err(err) = siocsifflags(ctl.as_raw_fd(), &req) {
                return Err(io::Error::from(err));
            }

            Ok(())
        }
    }
    /// Retrieves the current MTU (Maximum Transmission Unit) for the interface.
    pub fn mtu(&self) -> io::Result<u16> {
        let _guard = crate::platform::unix::read_operation_lock(&self.op_lock);
        unsafe {
            let ctl = ctl()?;
            let mut req = self.request()?;

            if let Err(err) = siocgifmtu(ctl.as_raw_fd(), &mut req) {
                return Err(io::Error::from(err));
            }

            let r: u16 = req.ifr_ifru.ifru_mtu.try_into().map_err(io::Error::other)?;
            Ok(r)
        }
    }
    /// Sets the MTU (Maximum Transmission Unit) for the interface.
    pub fn set_mtu(&self, value: u16) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        self.tun.set_mtu(value)
    }
    /// Sets the IPv4 network address, netmask, and an optional destination address.
    /// Remove all previous set IPv4 addresses and set the specified address.
    pub fn set_network_address<IPv4: ToIpv4Address, Netmask: ToIpv4Netmask>(
        &self,
        address: IPv4,
        netmask: Netmask,
        destination: Option<IPv4>,
    ) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        let associate_route = self.associate_route.load(Ordering::Relaxed);
        self.set_network_address_impl(address, netmask, destination, associate_route)
    }
    /// Add IPv4 network address and netmask to the interface.
    ///
    /// On macOS, this automatically calculates and configures the destination address
    /// based on the network address and netmask. If `associate_route` was enabled during
    /// device creation, the route will be automatically configured.
    ///
    /// # Arguments
    ///
    /// * `address` - The IPv4 address to add
    /// * `netmask` - The network mask (can be specified as a prefix length or full netmask)
    ///
    /// # Example
    ///
    /// ```no_run
    /// # #[cfg(target_os = "macos")]
    /// # {
    /// use tun_rs::DeviceBuilder;
    ///
    /// let dev = DeviceBuilder::new()
    ///     .ipv4("10.0.0.1", 24, None)
    ///     .build_sync()?;
    ///
    /// // Add additional IPv4 addresses
    /// dev.add_address_v4("10.0.1.1", 24)?;
    /// dev.add_address_v4("10.0.2.1", 24)?;
    /// println!("Added multiple IPv4 addresses");
    /// # }
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Platform
    ///
    /// macOS only. Requires administrator privileges.
    pub fn add_address_v4<IPv4: ToIpv4Address, Netmask: ToIpv4Netmask>(
        &self,
        address: IPv4,
        netmask: Netmask,
    ) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        let associate_route = self.associate_route.load(Ordering::Relaxed);
        let netmask = netmask.netmask()?;
        let address = address.ipv4()?;
        let default_dest = self.calc_dest_addr(address.into(), netmask.into())?;
        let IpAddr::V4(default_dest) = default_dest else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid destination for address/netmask",
            ));
        };
        self.add_address(address, default_dest, netmask, associate_route)?;
        Ok(())
    }
    /// Remove an IP address from the interface.
    pub fn remove_address(&self, addr: IpAddr) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        let is_associate_route = self.associate_route.load(Ordering::Relaxed);
        unsafe {
            match addr {
                IpAddr::V4(addr_v4) => {
                    let mut req_v4 = self.request()?;
                    req_v4.ifr_ifru.ifru_addr = sockaddr_union::from((addr_v4, 0)).addr;
                    if let Err(err) = siocdifaddr(ctl()?.as_raw_fd(), &req_v4) {
                        return Err(io::Error::from(err));
                    }
                    if let Ok(addrs) = crate::platform::get_if_addrs_by_name(self.name_impl()?) {
                        for v in addrs.iter().filter(|v| v.address.ip_addr() == Some(addr)) {
                            let Some(netmask) = v.address.netmask() else {
                                continue;
                            };
                            if let Err(e) = self.remove_route(addr, netmask, is_associate_route) {
                                log::warn!("remove_route {addr}-{netmask},{e}")
                            }
                        }
                    }
                }
                IpAddr::V6(addr) => {
                    let mut req_v6 = self.request_v6()?;
                    req_v6.ifr_ifru.ifru_addr = sockaddr_union::from((addr, 0)).addr6;
                    if let Err(err) = siocdifaddr_in6(ctl_v6()?.as_raw_fd(), &req_v6) {
                        return Err(io::Error::from(err));
                    }
                }
            }

            Ok(())
        }
    }
    /// Add an IPv6 address and netmask to the interface.
    ///
    /// Configures the IPv6 address and prefix length on the TUN device.
    ///
    /// # Arguments
    ///
    /// * `addr` - The IPv6 address to add
    /// * `netmask` - The network mask (can be specified as a prefix length or full netmask)
    ///
    /// # Example
    ///
    /// ```no_run
    /// # #[cfg(target_os = "macos")]
    /// # {
    /// use tun_rs::DeviceBuilder;
    ///
    /// let dev = DeviceBuilder::new()
    ///     .ipv4("10.0.0.1", 24, None)
    ///     .build_sync()?;
    ///
    /// // Add IPv6 addresses
    /// dev.add_address_v6("fd00::1", 64)?;
    /// dev.add_address_v6("fd00::2", 64)?;
    /// println!("Added IPv6 addresses");
    /// # }
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Platform
    ///
    /// macOS only. Requires administrator privileges.
    pub fn add_address_v6<IPv6: ToIpv6Address, Netmask: ToIpv6Netmask>(
        &self,
        addr: IPv6,
        netmask: Netmask,
    ) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        let addr = addr.ipv6()?;
        unsafe {
            let tun_name = self.name_impl()?;
            let mut req: in6_ifaliasreq = mem::zeroed();
            ptr::copy_nonoverlapping(
                tun_name.as_ptr() as *const c_char,
                req.ifra_name.as_mut_ptr(),
                tun_name.len(),
            );
            req.ifra_addr = sockaddr_union::from((addr, 0)).addr6;
            let network_addr = ipnet::IpNet::new(
                addr.into(),
                crate::builder::validated_ipv6_prefix(&netmask)?,
            )
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
            let mask = network_addr.netmask();
            req.ifra_prefixmask = sockaddr_union::from((mask, 0)).addr6;
            req.in6_addrlifetime.ia6t_vltime = 0xffffffff_u32;
            req.in6_addrlifetime.ia6t_pltime = 0xffffffff_u32;
            req.ifra_flags = IN6_IFF_NODAD;
            if let Err(err) = siocaifaddr_in6(ctl_v6()?.as_raw_fd(), &req) {
                return Err(io::Error::from(err));
            }
        }
        Ok(())
    }
    /// Set MAC address on L2 layer
    pub fn set_mac_address(&self, eth_addr: [u8; ETHER_ADDR_LEN as usize]) -> io::Result<()> {
        let _guard = crate::platform::unix::write_operation_lock(&self.op_lock);
        self.tun.set_mac_address(eth_addr)
    }
    /// Retrieve MAC address for the device
    pub fn mac_address(&self) -> io::Result<[u8; ETHER_ADDR_LEN as usize]> {
        let _guard = crate::platform::unix::read_operation_lock(&self.op_lock);
        self.tun.mac_address()
    }
}

// Batched I/O, mirroring the Linux `send_multiple` / `recv_multiple` API.
impl DeviceImpl {
    /// Sets the maximum number of packets the utun driver queues on the device socket
    /// (`UTUN_OPT_MAX_PENDING_PACKETS`).
    ///
    /// The kernel default is 1: after handing one packet to the socket, utun pauses the
    /// interface until the socket is read. In that mode every read returns exactly one
    /// packet, so [`recv_multiple`](Self::recv_multiple) can never batch. Raising this value
    /// lets packets accumulate so that a single `recvmsg_x` call can return many of them.
    ///
    /// The device socket drops packets with `ENOBUFS` once its queued bytes reach
    /// `SO_RCVBUF` (512 KB by default), so this method also tries to grow `SO_RCVBUF` to
    /// hold `max_pending_packets` packets of the current MTU. If the receive buffer cannot be
    /// grown enough (it is capped by `kern.ipc.maxsockbuf`), the value is reduced to what fits.
    /// Use [`max_pending_packets`](Self::max_pending_packets) to read back the effective value.
    ///
    /// # Platform
    ///
    /// macOS utun only. Returns `Unsupported` for feth-based TAP devices.
    pub fn set_max_pending_packets(&self, max_pending_packets: u32) -> io::Result<()> {
        let TunTap::Tun(tun) = &self.tun else {
            return Err(io::Error::from(ErrorKind::Unsupported));
        };
        if max_pending_packets == 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "max_pending_packets must be greater than 0",
            ));
        }
        let fd = tun.as_raw_fd();
        let packet_size = self.mtu()? as usize + crate::PACKET_INFORMATION_LENGTH;
        // Keep 1/8 of the receive buffer as headroom, like sing-tun does.
        let wanted_buffer = (max_pending_packets as usize * packet_size)
            .saturating_mul(8)
            .div_ceil(7);
        let mut buffer = getsockopt_int(fd, libc::SOL_SOCKET, libc::SO_RCVBUF)? as usize;
        if buffer < wanted_buffer {
            let mut size = wanted_buffer.min(libc::c_int::MAX as usize);
            while size > buffer {
                if setsockopt_int(fd, libc::SOL_SOCKET, libc::SO_RCVBUF, size as libc::c_int)
                    .is_ok()
                {
                    break;
                }
                size /= 2;
            }
            buffer = getsockopt_int(fd, libc::SOL_SOCKET, libc::SO_RCVBUF)? as usize;
        }
        // Multiply before dividing so that this is the exact inverse of `wanted_buffer`
        // (`buffer / 8 * 7` would round down and lose one packet).
        let fit = (buffer.saturating_mul(7) / 8 / packet_size).max(1);
        let pending = (max_pending_packets as usize).min(fit);
        if pending < max_pending_packets as usize {
            log::warn!(
                "max_pending_packets reduced from {max_pending_packets} to {pending} \
                 to fit SO_RCVBUF ({buffer} bytes)"
            );
        }
        setsockopt_int(
            fd,
            libc::SYSPROTO_CONTROL,
            UTUN_OPT_MAX_PENDING_PACKETS,
            pending as libc::c_int,
        )
    }
    /// Retrieves the maximum number of packets the utun driver queues on the device socket.
    ///
    /// See [`set_max_pending_packets`](Self::set_max_pending_packets).
    ///
    /// # Platform
    ///
    /// macOS utun only. Returns `Unsupported` for feth-based TAP devices.
    pub fn max_pending_packets(&self) -> io::Result<u32> {
        let TunTap::Tun(tun) = &self.tun else {
            return Err(io::Error::from(ErrorKind::Unsupported));
        };
        let value = getsockopt_int(
            tun.as_raw_fd(),
            libc::SYSPROTO_CONTROL,
            UTUN_OPT_MAX_PENDING_PACKETS,
        )?;
        Ok(value as u32)
    }
    /// Sends multiple packets in a batch.
    ///
    /// On utun devices the packets are submitted with the private `sendmsg_x` syscall
    /// (up to 64 packets per syscall). If `sendmsg_x` is unavailable, or the device is a
    /// feth-based TAP, the packets are written one at a time.
    ///
    /// # Arguments
    ///
    /// * `bufs` - The packets to send. The packet data of `bufs[i]` is `bufs[i][offset..]`.
    /// * `offset` - The byte offset within each buffer where the packet data begins.
    ///
    /// # Returns
    ///
    /// Returns the total number of bytes successfully sent, or an I/O error. As on Linux, an
    /// error does not stop the remaining packets from being sent; the last error is
    /// returned. Note that `sendmsg_x` does not report how many packets were consumed when
    /// it fails, so the whole failing batch is treated as consumed.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # #[cfg(target_os = "macos")]
    /// # {
    /// use tun_rs::DeviceBuilder;
    ///
    /// let dev = DeviceBuilder::new()
    ///     .ipv4("10.0.0.1", 24, None)
    ///     .build_sync()?;
    ///
    /// let offset = 0;
    /// let mut bufs: Vec<Vec<u8>> = vec![/* IP packets starting at `offset` */];
    /// let bytes_sent = dev.send_multiple(&mut bufs, offset)?;
    /// println!("Sent {} bytes across {} packets", bytes_sent, bufs.len());
    /// # }
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Platform
    ///
    /// Available on Linux and macOS. The Linux version additionally takes a `GROTable`.
    pub fn send_multiple<B: AsRef<[u8]>>(&self, bufs: &[B], offset: usize) -> io::Result<usize> {
        self.send_multiple0(bufs, offset, |tun, bufs| {
            tun.send_multiple_once(bufs, offset)
        })
    }
    pub(crate) fn send_multiple0<B: AsRef<[u8]>>(
        &self,
        bufs: &[B],
        offset: usize,
        send_once: impl FnMut(&TunTap, &[B]) -> Result<SendOnce, (usize, io::Error)>,
    ) -> io::Result<usize> {
        let mut send_once = send_once;
        self.check_send_multiple(bufs, offset)?;
        send_multiple_loop(bufs, |bufs| send_once(&self.tun, bufs))
    }
    pub(crate) fn check_send_multiple<B: AsRef<[u8]>>(
        &self,
        bufs: &[B],
        offset: usize,
    ) -> io::Result<()> {
        check_send_bufs(bufs, offset, self.tun.ignore_packet_info())
    }
    /// Receives multiple packets in a batch.
    ///
    /// On utun devices the packets are received with the private `recvmsg_x` syscall
    /// (up to 64 packets per syscall). If `recvmsg_x` is unavailable, or the device is a
    /// feth-based TAP, a single packet is received.
    ///
    /// **Note:** utun only queues one packet on the device socket by default, so this returns
    /// a single packet per call unless [`set_max_pending_packets`](Self::set_max_pending_packets)
    /// (or [`DeviceBuilder::max_pending_packets`](crate::DeviceBuilder::max_pending_packets))
    /// has been used to raise the limit.
    ///
    /// # Arguments
    ///
    /// * `bufs` - Buffers to store the received packets. Packet `i` is written to
    ///   `bufs[i][offset..]`.
    /// * `sizes` - Receives the size of each packet. Must have the same length as `bufs`.
    /// * `offset` - The byte offset within each buffer where packet data should be written.
    ///
    /// # Returns
    ///
    /// Returns the number of packets received, or an I/O error.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # #[cfg(target_os = "macos")]
    /// # {
    /// use tun_rs::DeviceBuilder;
    ///
    /// let dev = DeviceBuilder::new()
    ///     .ipv4("10.0.0.1", 24, None)
    ///     .build_sync()?;
    ///
    /// // Let utun queue more than one packet, otherwise every call returns one packet.
    /// dev.set_max_pending_packets(64)?;
    ///
    /// let mut bufs = vec![vec![0u8; 1500]; 64];
    /// let mut sizes = vec![0usize; 64];
    /// let offset = 0;
    /// loop {
    ///     let num_packets = dev.recv_multiple(&mut bufs, &mut sizes, offset)?;
    ///     for i in 0..num_packets {
    ///         let packet = &bufs[i][offset..offset + sizes[i]];
    ///         println!("Received packet {}: {} bytes", i, packet.len());
    ///     }
    /// }
    /// # }
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Platform
    ///
    /// Available on Linux and macOS. The Linux version additionally takes an
    /// `original_buffer` used for offload.
    pub fn recv_multiple<B: AsRef<[u8]> + AsMut<[u8]>>(
        &self,
        bufs: &mut [B],
        sizes: &mut [usize],
        offset: usize,
    ) -> io::Result<usize> {
        check_recv_bufs(bufs, sizes, offset)?;
        self.tun.recv_multiple_once(bufs, sizes, offset)
    }
}

fn getsockopt_int(
    fd: libc::c_int,
    level: libc::c_int,
    name: libc::c_int,
) -> io::Result<libc::c_int> {
    let mut value: libc::c_int = 0;
    let mut len = mem::size_of::<libc::c_int>() as libc::socklen_t;
    let ret = unsafe {
        libc::getsockopt(
            fd,
            level,
            name,
            &mut value as *mut _ as *mut libc::c_void,
            &mut len,
        )
    };
    if ret < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(value)
}

fn setsockopt_int(
    fd: libc::c_int,
    level: libc::c_int,
    name: libc::c_int,
    value: libc::c_int,
) -> io::Result<()> {
    let ret = unsafe {
        libc::setsockopt(
            fd,
            level,
            name,
            &value as *const _ as *const libc::c_void,
            mem::size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    if ret < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
