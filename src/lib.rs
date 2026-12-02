#![cfg_attr(docsrs, feature(doc_cfg))]

/*!
# tun-rs: Cross-platform TUN/TAP Library

A high-performance, cross-platform Rust library for creating and managing TUN (Layer 3) and TAP (Layer 2)
network interfaces. This library provides both synchronous and asynchronous APIs with support for advanced
features like offload (TSO/GSO) on Linux and multi-queue support.

## Features

- **Multi-platform Support**: Windows, Linux, macOS, FreeBSD, OpenBSD, NetBSD,
  illumos, Android, iOS, tvOS, and OpenHarmony
- **TUN and TAP Modes**: Support for both Layer 3 (TUN) and Layer 2 (TAP) interfaces
- **Multiple IP Addresses**: Configure multiple IPv4 and IPv6 addresses on a single interface
- **Async Runtime Integration**: Optional integration with Tokio or async-io/async-std
- **Advanced Linux Features**:
  - Offload support (TSO/GSO) for improved performance
  - Multi-queue support for parallel packet processing
  - Generic Receive Offload (GRO) for packet coalescing
- **Packet I/O**: TUN carries IP packets and TAP carries Ethernet frames. Packet
  information is optional on supported platforms.
- **Mobile Support**: Direct file descriptor support for iOS (PacketTunnelProvider) and Android (VpnService)
- **Interruptible I/O**: Cancellation events and receive timeouts for synchronous I/O

## Device Types

The library provides owned and borrowed device types:

1. **`SyncDevice`**: Synchronous I/O operations, suitable for single-threaded or blocking code
2. **`AsyncDevice`**: Asynchronous I/O using either `async_tokio` or `async_io`
3. **`BorrowedSyncDevice` / `BorrowedAsyncDevice`**: Unix variants that do not take ownership of the descriptor

## Quick Start

### Basic Synchronous Example

Create a TUN interface with IPv4 and IPv6 addresses:

```no_run
use tun_rs::DeviceBuilder;

let dev = DeviceBuilder::new()
    .name("utun7")
    .ipv4("10.0.0.12", 24, None)
    .ipv6("CDCD:910A:2222:5498:8475:1111:3900:2021", 64)
    .mtu(1400)
    .build_sync()
    .unwrap();

let mut buf = [0; 65535];
loop {
    let len = dev.recv(&mut buf).unwrap();
    println!("Received packet: {:?}", &buf[..len]);
}
```

### Asynchronous Example (with Tokio)

Add to your `Cargo.toml`:
```toml
[dependencies]
tun-rs = { version = "2", features = ["async"] }
```

Then use async I/O:

```no_run
# #[cfg(feature = "async_tokio")]
use tun_rs::DeviceBuilder;
# #[cfg(feature = "async_tokio")]
# #[tokio::main]
# async fn main() -> std::io::Result<()> {
let dev = DeviceBuilder::new()
    .ipv4("10.0.0.1", 24, None)
    .build_async()?;

let mut buf = vec![0; 65536];
loop {
    let len = dev.recv(&mut buf).await?;
    println!("Received: {:?}", &buf[..len]);
}
# }
# #[cfg(not(feature = "async_tokio"))]
# fn main() {}
```

### Mobile Platforms (iOS/Android)

For iOS and Android, use a configured file descriptor from the system VPN APIs.
Borrow it if the platform retains ownership; use `from_fd` only when ownership is
transferred (for example, Android's `detachFd()`). On Linux, adopted or borrowed
descriptors must use `IFF_NO_PI` and must not use `IFF_VNET_HDR`.

```no_run
#[cfg(unix)]
{
    use tun_rs::BorrowedSyncDevice;
    // Obtain a configured descriptor from the platform VPN API.
    let fd = 7799; // Example value only - obtain from platform VPN APIs
    // SAFETY: the owner keeps the descriptor open while dev is in use.
    let dev = unsafe { BorrowedSyncDevice::borrow_raw(fd).unwrap() };

    let mut buf = [0; 65535];
    loop {
        let len = dev.recv(&mut buf).unwrap();
        println!("Received packet: {:?}", &buf[..len]);
    }
}
```

## Advanced Features

### Multiple IP Addresses

You can add multiple IPv4 and IPv6 addresses to an interface.
The default `address-management` feature is required for `add_address_v4`
on Linux and Windows, and for Linux address enumeration and removal.

```no_run
# use tun_rs::DeviceBuilder;
# fn main() {
let dev = DeviceBuilder::new()
    .ipv4("10.0.0.1", 24, None)
    .build_sync().unwrap();

#[cfg(feature = "address-management")]
{
    dev.add_address_v4("10.1.0.1", 24).unwrap();
    dev.add_address_v4("10.2.0.1", 24).unwrap();
}
dev.add_address_v6("CDCD:910A:2222:5498:8475:1111:3900:2021", 64).unwrap();
# }
```

### Linux Offload (TSO/GSO)

On Linux, enable offload on a TUN (`Layer::L3`) device for improved throughput.
TAP (`Layer::L2`) offload is not supported:

```no_run
#[cfg(target_os = "linux")]
{
    use tun_rs::{DeviceBuilder, IDEAL_BATCH_SIZE, VIRTIO_NET_HDR_LEN};

    let dev = DeviceBuilder::new()
        .offload(true)  // Enable TSO/GSO
        .ipv4("10.0.0.1", 24, None)
        .build_sync().unwrap();

    let mut original_buffer = vec![0; VIRTIO_NET_HDR_LEN + 65535];
    let mut bufs = vec![vec![0u8; 1500]; IDEAL_BATCH_SIZE];
    let mut sizes = vec![0; IDEAL_BATCH_SIZE];

    loop {
        let num = dev.recv_multiple(&mut original_buffer, &mut bufs, &mut sizes, 0).unwrap();
        for i in 0..num {
            println!("Packet {}: {:?}", i, &bufs[i][..sizes[i]]);
        }
    }
}
```

With offload enabled, use `recv_multiple` and `send_multiple` rather than
ordinary packet I/O. Sending requires a reusable `GROTable` and at least
`VIRTIO_NET_HDR_LEN` bytes of headroom in each buffer. UDP offload depends on
kernel support; `udp_gso()` reports whether it is enabled. Linux does not allow
`packet_information(true)` together with offload.

## Platform-Specific Notes

### Windows
- TUN mode requires the [Wintun driver](https://wintun.net/)
- `wintun-embed` embeds the DLL for x86, x86_64, and aarch64 MSVC targets;
  an explicit `wintun_file` selects an external DLL
- TAP mode requires [tap-windows](https://build.openvpn.net/downloads/releases/)
- Administrator privileges required
- DNS servers can be configured with `set_dns_servers` and `clear_dns_servers`

### Linux
- Requires the `tun` kernel module (`modprobe tun`)
- Creating interfaces requires appropriate privileges, such as `CAP_NET_ADMIN`
- Supports offload, multi-queue, persistent devices and optional qdisc backpressure
  (`backpressure(true)` requires Linux 7.3 or later)

### macOS
- TUN interfaces are named `utunN`
- TAP mode uses a pair of `feth` interfaces
- Routes are automatically configured

### BSD (FreeBSD, OpenBSD, NetBSD)
- Routes are automatically configured
- Platform-specific syscall interfaces
- On FreeBSD 12.0 and earlier, live interface rename tracking falls back to the last known name because `TUNGIFNAME` is unavailable

### illumos and mobile platforms
- illumos supports TUN creation with `DeviceBuilder`; names use `tunN`.
- Android, iOS, tvOS and OpenHarmony use externally supplied descriptors.
- On Apple platforms, `utun_fd` enables `apple::utun_fd()` for bounded descriptor
  discovery; it does not transfer ownership.

## Feature Flags

- **`address-management`** (default): Address-management APIs on Linux and
  `add_address_v4` on Windows
- **`async`** (alias for `async_tokio`): Enable async support with Tokio runtime
- **`async_tokio`**: Use Tokio for async I/O operations
- **`async_io`**: Use async-io for async operations (async-std, smol, etc.)
- **`async_std`** (alias for `async_io`): Use the async-io backend
- **`async_framed`**: Enable framed I/O with futures and an async backend
- **`interruptible`**: Enable interruptible I/O operations
- **`wintun-embed`**: Embed Wintun on supported Windows MSVC targets
- **`utun_fd`**: Enable Apple utun descriptor discovery
- **`bindgen`**: Generate Windows Wintun bindings at build time
- **`experimental`**: Enable experimental features (unstable)

Choose exactly one async backend; enabling both is a compile error.

## Safety

This library uses `unsafe` code in several places:
- File descriptor manipulation on Unix platforms
- FFI calls to platform-specific APIs (Windows, BSD)
- Direct memory access for performance-critical operations

Follow the safety and ownership requirements documented for each unsafe API.

## Performance Considerations

- Use `recv_multiple`/`send_multiple` on Linux with offload enabled for best throughput
- Enable multi-queue on Linux for parallel packet processing across CPU cores
- Consider the async API for high-concurrency scenarios
- Adjust MTU based on your network requirements (default varies by platform)

## Error Handling

All I/O operations return `std::io::Result` with platform-specific error codes.
Common error scenarios include:
- Permission denied (need root/administrator)
- Device name conflicts
- Platform-specific driver issues
- Invalid configuration parameters
*/

#[cfg(any(
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "illumos",
))]
pub use crate::builder::*;
pub use crate::platform::*;

#[cfg_attr(docsrs, doc(cfg(any(feature = "async_io", feature = "async_tokio"))))]
#[cfg(any(feature = "async_io", feature = "async_tokio"))]
mod async_device;

#[cfg_attr(docsrs, doc(cfg(any(feature = "async_io", feature = "async_tokio"))))]
#[cfg(any(feature = "async_io", feature = "async_tokio"))]
pub use async_device::*;

#[cfg(any(
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "illumos",
))]
mod builder;
mod platform;

/// Length of the protocol information header used on some platforms.
///
/// On certain Unix-like platforms (macOS, iOS), TUN interfaces may include a 4-byte
/// protocol information header before each packet. This constant represents that header length.
///
/// When packet information is enabled through `DeviceBuilder` on a supported platform,
/// packets include a platform-specific header. Its contents differ across platforms:
/// for example, Apple utun uses the address family while Linux uses a TUN PI header.
///
/// # Example
///
/// ```no_run
/// use tun_rs::PACKET_INFORMATION_LENGTH;
///
/// let mut buf = vec![0u8; PACKET_INFORMATION_LENGTH + 1500];
/// // Read packet with header
/// // let len = dev.recv(&mut buf)?;
/// // Skip the header to get the actual packet
/// // let packet = &buf[PACKET_INFORMATION_LENGTH..len];
/// ```
pub const PACKET_INFORMATION_LENGTH: usize = 4;
