<div align="center">

# 🚀 tun-rs

### High-Performance Cross-Platform TUN/TAP Library for Rust

[![Crates.io](https://img.shields.io/crates/v/tun-rs.svg)](https://crates.io/crates/tun-rs)
[![Documentation](https://docs.rs/tun-rs/badge.svg)](https://docs.rs/tun-rs/latest/tun_rs)
[![Apache-2.0](https://img.shields.io/github/license/tun-rs/tun-rs?style=flat)](https://github.com/tun-rs/tun-rs/blob/master/LICENSE)
[![Downloads](https://img.shields.io/crates/d/tun-rs.svg)](https://crates.io/crates/tun-rs)

**English** | [简体中文](README.zh-CN.md)

[Features](#-key-features) • [Platforms](#-supported-platforms) • [Installation](#-installation) • [Quick start](#-quick-start) • [Examples](#-examples) • [Documentation](#-documentation)

</div>

---

## 📖 Overview

**tun-rs** is a powerful, production-ready Rust library for creating and managing TUN and TAP virtual network interfaces. Built with performance and cross-platform compatibility in mind, it provides both synchronous and asynchronous APIs to suit your application's needs.

### 🎯 Why Choose tun-rs?

- **🏆 Exceptional Performance**: Achieves up to **70.6 Gbps** throughput with concurrent operations and offload features
- **🌍 True Cross-Platform**: Consistent API across Windows, Linux, macOS, BSD, iOS, Android, and more
- **⚡ Async-Ready**: Native support for `tokio` and `async-io` runtimes
- **🔧 Feature-Rich**: Multiple IP addresses, DNS support, Linux offload, multi-queue, and more
- **🛡️ Production-Tested**: Used in real-world VPN and networking applications
- **📦 Zero Hassle**: Minimal dependencies and straightforward API design

## 🌟 Key Features

### Core Capabilities
- ✅ **Dual Mode Support**: Both TUN (Layer 3) and TAP (Layer 2) interfaces
- ✅ **Multiple IP Addresses**: Assign multiple IPv4 and IPv6 addresses to a single interface
- ✅ **Sync & Async APIs**: Choose between synchronous blocking or async non-blocking operations
- ✅ **Runtime Flexibility**: Optional `tokio` or `async-io` integration for async operations

### Platform-Specific Optimizations
- 🚀 **Software Offload**: Linux TUN GSO segmentation and GRO coalescing
- 🔀 **Multi-Queue**: Leverage multiple CPU cores with multi-queue support on Linux
- 🚦 **Backpressure**: Optional Linux qdisc backpressure on supported kernels
- 🍎 **macOS TAP**: Native TAP implementation using `feth` pairs
- 🪟 **Windows DNS**: Full DNS configuration support on Windows

### Developer Experience
- 🎯 **Packet I/O**: IP packets for TUN and Ethernet frames for TAP; optional packet information on supported platforms
- 🔄 **Automatic Routing**: Configurable route management on macOS and BSD
- 🛑 **Interruptible I/O**: Optional cancellation and receive timeouts for synchronous operations
- 📝 **Rich Examples**: Comprehensive examples for common use cases

## 💻 Supported Platforms

| Platform     | TUN | TAP | Notes |
|--------------|:---:|:---:|-------|
| **Linux**    | ✅  | ✅  | TUN offload; multi-queue support |
| **Windows**  | ✅  | ✅  | Wintun DLL (external or embedded on supported targets) / tap-windows driver |
| **macOS**    | ✅  | ✅* | TAP via feth pairs |
| **FreeBSD**  | ✅  | ✅  | Full support; on FreeBSD 12.0 and earlier, live interface rename tracking falls back to the last known name |
| **OpenBSD**  | ✅  | ✅  | Full support |
| **NetBSD**   | ✅  | ✅  | Full support |
| **Android**  | ✅  | -   | Via VpnService API |
| **iOS**      | ✅  | -   | Via NEPacketTunnelProvider |
| **tvOS**     | ✅  | -   | Via NEPacketTunnelProvider |
| **OpenHarmony** | ✅ | -  | TUN support |
| **illumos** | ✅ | -  | TUN creation via `DeviceBuilder`; names use `tunN` |
| **Other Unix*** | ✅ | -  | Via raw file descriptor |

> **Note**: For unlisted Unix-like platforms, you can use the raw file descriptor API to integrate with platform-specific TUN implementations.

## 🚀 Performance Benchmarks

tun-rs delivers **exceptional performance** compared to other TUN implementations. Benchmarks conducted on Linux (Ubuntu 20.04, i7-13700K, DDR5 32GB) using [tun-benchmark2](https://github.com/tun-rs/tun-benchmark2) show impressive results:

### 🏆 Highlights

- **Peak Performance**: Up to **70.6 Gbps** with concurrent sync operations + offload
- **Best Async Performance**: **35.7 Gbps** async without channel buffering + offload
- **Optimized Async**: **31.4 Gbps** with BytesPool optimization
- **Rust vs Go**: Peak-to-peak, tun-rs achieves **2.3x higher throughput** (70.6 vs 30.1 Gbps)

### 📊 Performance Comparison

| Configuration | Throughput | CPU Usage | Memory | Retransmissions |
|--------------|------------|-----------|--------|-----------------|
| **Sync + Offload + Concurrent** | 🥇 **70.6 Gbps** | 124% | 10.6 MB | 2748 |
| **Async + Offload** | 🥈 **35.7 Gbps** | 64.9% | 7.4 MB | 0 |
| **Async + Offload + BytesPool** | 🥉 **31.4 Gbps** | 93.0% | 16.0 MB | 0 |
| Sync + Offload + Channel | 29.5 Gbps | 90.4% | 14.9 MB | 0 |
| Go + Offload + BytesPool | 30.1 Gbps | 101.6% | 39.5 MB | 0 |
| Go + Offload | 28.8 Gbps | 64.1% | 4.2 MB | 0 |
| Async (no offload) | 8.84 Gbps | 87.6% | 3.7 MB | 326 |

### 💡 Key Takeaways

1. **Offload Matters**: TSO/GSO improved throughput in this benchmark
2. **Concurrent I/O Scales**: Dual-threaded sync operations achieve the highest throughput
3. **Memory Efficiency**: tun-rs uses significantly less memory than Go alternatives
4. **Retransmissions Vary**: The concurrent sync result includes retransmissions; compare configurations for your workload
5. **Flexible Performance Profile**: Choose async for low CPU usage or sync+concurrent for maximum throughput

<details>
<summary>📈 View Full Benchmark Chart</summary>

![Performance Benchmark](https://raw.githubusercontent.com/tun-rs/tun-benchmark2/main/flamegraph/canvas2.png)

</details>

> For detailed benchmark methodology and results, visit [tun-benchmark2](https://github.com/tun-rs/tun-benchmark2)

---

## 📦 Installation
Choose one dependency entry for your `Cargo.toml`:

```toml
[dependencies]
# Base synchronous API (no async runtime required)
tun-rs = "2"

# For Tokio async runtime
tun-rs = { version = "2", features = ["async"] }

# For async-std, smol, or other async-io based runtimes
tun-rs = { version = "2", features = ["async_io"] }

# For framed codec support (with tokio)
tun-rs = { version = "2", features = ["async", "async_framed"] }

# Minimal build; see address-management notes below
tun-rs = { version = "2", default-features = false }
```

### Feature flags

| Feature | Purpose |
|---------|---------|
| `address-management` (default) | On Linux, enables address enumeration, `set_network_address`, `add_address_v4` and `remove_address`; on Windows, enables `add_address_v4`. Initial builder IPv4/IPv6 configuration remains available without it. |
| `async` / `async_tokio` | Tokio backend (`async` is an alias). |
| `async_io` / `async_std` | async-io backend (`async_std` is an alias). |
| `async_framed` | Framed `Stream`/`Sink` API; enable one async backend too. |
| `interruptible` | `InterruptEvent` and interruptible synchronous I/O, including receive timeouts. |
| `wintun-embed` | Embed Wintun on Windows x86, x86_64 and aarch64 MSVC targets. |
| `utun_fd` | Enable `tun_rs::apple::utun_fd()` on Apple targets. |
| `bindgen` | Generate Windows Wintun bindings at build time instead of using bundled bindings. |
| `experimental` | Enable experimental APIs; Unix `shutdown` currently returns `Unsupported`. |

Select **only one** async backend: `async`/`async_tokio` and `async_io`/`async_std` cannot be enabled together. Cargo feature unification also applies across dependencies.

---

## 🎓 Quick Start

### Basic Synchronous TUN Interface

Create and use a TUN interface in just a few lines:

```rust
use tun_rs::DeviceBuilder;

fn main() -> std::io::Result<()> {
    // Create a TUN device with IPv4 and IPv6 addresses
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .ipv6("CDCD:910A:2222:5498:8475:1111:3900:2021", 64)
        .mtu(1400)
        .build_sync()?;

    println!("TUN device created: {}", dev.name()?);
    
    let mut buf = [0; 1400];
    loop {
        let amount = dev.recv(&mut buf)?;
        println!("Received {} bytes: {:?}", amount, &buf[0..amount]);
    }
}
```

### Asynchronous TUN with Tokio

Use async/await for non-blocking I/O:

````rust
use tun_rs::DeviceBuilder;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_async()?;

    println!("Async TUN device ready!");
    
    let mut buf = vec![0; 65536];
    loop {
        let len = dev.recv(&mut buf).await?;
        println!("Received packet: {} bytes", len);
        
        // Process the outgoing IP packet here.
    }
}
````

---

## 📚 Examples

### Multiple IP Addresses
Assign multiple IP addresses to a single interface. The default `address-management`
feature is required for `add_address_v4` on Linux and Windows, and for
`addresses` and `remove_address` on Linux. Platform APIs differ, especially
when wrapping a mobile descriptor.

````rust
use tun_rs::DeviceBuilder;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_async()?;

    // Add multiple IPv4 addresses
    dev.add_address_v4("10.1.0.1", 24)?;
    dev.add_address_v4("10.2.0.1", 24)?;
    
    // Add multiple IPv6 addresses
    dev.add_address_v6("CDCD:910A:2222:5498:8475:1111:3900:2021", 64)?;
    dev.add_address_v6("BDCD:910A:2222:5498:8475:1111:3900:2021", 64)?;

    // Remove addresses when needed
    // dev.remove_address("10.2.0.1".parse().unwrap())?;
    
    println!("All addresses: {:?}", dev.addresses()?);

    let mut buf = vec![0; 65536];
    loop {
        let len = dev.recv(&mut buf).await?;
        println!("Received on multi-IP device: {} bytes", len);
    }
}
````

### Using Raw File Descriptor (Unix)

Create a device from an existing file descriptor (useful for iOS, Android, or custom TUN implementations):

```rust
use tun_rs::SyncDevice;
use std::os::unix::io::RawFd;

fn main() -> std::io::Result<()> {
    // The fd must be a valid file descriptor obtained from:
    // - iOS: duplicate the provider-owned fd before transferring ownership
    // - Android: VpnService.Builder().establish().detachFd()
    // - Linux: a configured TUN/TAP fd (not just an open /dev/net/tun)
    // - Or any other platform-specific TUN device API
    let fd: RawFd = get_tun_fd_from_platform(); // Your platform-specific function
    
    // SAFETY: fd is an open, configured TUN/TAP descriptor whose ownership
    // is transferred to this device.
    let dev = unsafe { SyncDevice::from_fd(fd)? };
    
    // Or borrow without taking ownership
    // let dev = unsafe { tun_rs::BorrowedSyncDevice::borrow_raw(fd)? };

    // Also works with async devices
    // let async_dev = unsafe { tun_rs::AsyncDevice::from_fd(fd)? };

    let mut buf = [0; 4096];
    loop {
        let amount = dev.recv(&mut buf)?;
        println!("Received: {:?}", &buf[0..amount]);
    }
}

// NOTE: This is example-only code. In real applications, obtain the fd from:
// - iOS: duplicate the provider-owned descriptor, or borrow it instead
// - Android: fd = vpnInterface.detachFd() (transfers ownership)
// - Linux: configure /dev/net/tun with TUNSETIFF first, or use DeviceBuilder
fn get_tun_fd_from_platform() -> RawFd {
    // See the iOS and Android sections below for integration guidance
    unimplemented!("Replace with your platform-specific fd acquisition code")
}
```

`from_fd` takes ownership and closes the descriptor even if later setup fails.
Use `BorrowedSyncDevice::borrow_raw` or `BorrowedAsyncDevice::borrow_raw`
when the platform retains ownership; keep the descriptor open throughout the
borrow. Async wrapping may change the descriptor's nonblocking state. On Linux,
adopted or borrowed descriptors must use `IFF_NO_PI` and must not use
`IFF_VNET_HDR`; use `DeviceBuilder` for offload or packet-information mode.

### Linux Offload (TSO/GSO/GRO)

Offload is supported only for TUN (`Layer::L3`); enabling it for TAP
(`Layer::L2`) returns `InvalidInput` when building the device.
With offload enabled, use the batch APIs to handle virtio headers and segment
or coalesce packets. This is software/kernel offload, not a hardware requirement:

````rust
use tun_rs::DeviceBuilder;
#[cfg(target_os = "linux")]
use tun_rs::{IDEAL_BATCH_SIZE, VIRTIO_NET_HDR_LEN};

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    let builder = DeviceBuilder::new()
        .offload(true)  // Enable TSO/GSO
        // .multi_queue(true)  // Enable multi-queue for concurrent I/O
        .ipv4("10.0.0.1", 24, None)
        .mtu(1400);

    let dev = builder.build_sync()?;
    
    // For multi-queue, clone the device for use in other threads
    // let dev_clone = dev.try_clone()?; 
    
    let mut original_buffer = vec![0; VIRTIO_NET_HDR_LEN + 65535];
    let mut bufs = vec![vec![0u8; 1500]; IDEAL_BATCH_SIZE];
    let mut sizes = vec![0; IDEAL_BATCH_SIZE];
    
    loop {
        let num = dev.recv_multiple(&mut original_buffer, &mut bufs, &mut sizes, 0)?;
        println!("Received {} packets in batch", num);
        for i in 0..num {
            println!("Packet {}: {} bytes", i, sizes[i]);
        }
    }
}
````

For sending, `send_multiple` uses a reusable `GROTable` and buffers with at
least `VIRTIO_NET_HDR_LEN` bytes of headroom before each packet; see
[`examples/ping_offload.rs`](examples/ping_offload.rs). TCP offload is required
when enabled; UDP offload depends on kernel support and can be queried with
`udp_gso()`. Linux rejects `packet_information(true)` together with offload.
`backpressure(true)` requests `IFF_BACKPRESSURE` (Linux 7.3+; older kernels
ignore it). On Linux, `persist()`, `user()` and `group()` configure a persistent
device and its owner/group.

### TAP Interface (Layer 2)

```rust
use tun_rs::{DeviceBuilder, Layer};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .layer(Layer::L2)
        .build_async()?;

    let mut buf = vec![0; 65536];
    loop {
        let len = dev.recv(&mut buf).await?;
        println!("Ethernet frame: {} bytes", len);
    }
}
```

### Interruptible synchronous I/O

Enable `interruptible` to use `InterruptEvent` with `recv_intr`,
`recv_intr_timeout`, and related methods. Trigger the event from another thread
to wake an operation; reset it before reuse. See
[`read_interruptible`](examples/read_interruptible.rs) and
[`read_timeout`](examples/read_timeout.rs).

> **💡 More Examples**: Check out [examples/](https://github.com/tun-rs/tun-rs/tree/main/examples) for additional use cases including:
> - ICMP ping responder
> - Framed codec usage
> - Interruptible operations
> - And more!

---

## 🔧 Platform-Specific Setup

### Linux
**Requirements:**
- TUN kernel module must be loaded: `sudo modprobe tun`
- Root privileges or `CAP_NET_ADMIN` capability required

**Performance Tips:**
- Enable offload and use the batch APIs when appropriate for your workload
- Use multi-queue for concurrent operations across multiple cores
- Consider using `recv_multiple()` for batch packet processing

```bash
# Load TUN module
sudo modprobe tun

# Run your application
sudo ./your_app
```

### macOS & BSD
**Automatic Routing:**
tun-rs automatically configures routes based on your IP settings:

```bash
# Example: This route is added automatically for 10.0.0.0/24
sudo route -n add -net 10.0.0.0/24 10.0.0.1
```

**TAP Mode on macOS:**
- Implemented using `feth` interface pairs
- By default the pair is destroyed on drop; `.persist(true)` retains it
- Uses BPF for I/O operations
- Multiple file descriptors involved (be careful with `AsRawFd`)

```rust
use tun_rs::{DeviceBuilder, Layer};

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .layer(Layer::L2)  // TAP mode
        .ipv4("10.0.0.1", 24, None)
        .build_sync()?;
    
    // TAP interface is ready
    println!("macOS TAP device: {:?}", dev.name());
    Ok(())
}
```

### Windows

**TUN Mode:**
1. Download [wintun.dll](https://wintun.net/) matching your architecture (x64, x86, ARM, or ARM64)
2. Place `wintun.dll` in the same directory as your executable
3. Run your application as Administrator

On Windows x86/x64/ARM64 MSVC, enable `wintun-embed` to bundle
the official Wintun DLL in your executable. Driver installation still requires
administrator privileges. To use an external DLL, set `DeviceBuilder::wintun_file`.
[Embedded backend details](src/platform/windows/tun/embedded/README.md)

**TAP Mode:**
1. Install [tap-windows](https://build.openvpn.net/downloads/releases/) matching your architecture
2. Run your application as Administrator

```rust
use tun_rs::DeviceBuilder;

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_sync()?;
    
    // Set DNS servers (Windows-specific)
    #[cfg(windows)]
    {
        let dns = ["1.1.1.1".parse().unwrap()];
        dev.set_dns_servers(&dns)?;
        println!("TUN version: {:?}", dev.version());
    }
    
    Ok(())
}
```

### iOS / tvOS

Integrate with `NEPacketTunnelProvider`. On iOS 16+, the KVO method for
obtaining the descriptor may not work. The search below is an integration
technique, not a public NetworkExtension API; it searches only a bounded range
and may not identify the intended tunnel if several utun sockets exist. The
`utun_fd` feature also exposes `tun_rs::apple::utun_fd()` (searches 0..1024).

```swift
// Swift
class PacketTunnelProvider: NEPacketTunnelProvider {
    
    // Robust method to get file descriptor (iOS 16+ compatible)
    private func getTunnelFileDescriptor() -> Int32? {
        var ctlInfo = ctl_info()
        withUnsafeMutablePointer(to: &ctlInfo.ctl_name) {
            $0.withMemoryRebound(to: CChar.self, capacity: MemoryLayout.size(ofValue: $0.pointee)) {
                _ = strcpy($0, "com.apple.net.utun_control")
            }
        }
        
        // Search for the utun socket (range 0...1024 from WireGuard; typically found quickly)
        for fd: Int32 in 0...1024 {
            var addr = sockaddr_ctl()
            var ret: Int32 = -1
            var len = socklen_t(MemoryLayout.size(ofValue: addr))
            
            withUnsafeMutablePointer(to: &addr) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    ret = getpeername(fd, $0, &len)
                }
            }
            
            if ret != 0 || addr.sc_family != AF_SYSTEM {
                continue
            }
            
            if ctlInfo.ctl_id == 0 {
                ret = ioctl(fd, CTLIOCGINFO, &ctlInfo)
                if ret != 0 {
                    continue
                }
            }
            
            if addr.sc_id == ctlInfo.ctl_id {
                return fd
            }
        }
        return nil
    }
    
    override func startTunnel(options: [String : NSObject]?, completionHandler: @escaping (Error?) -> Void) {
        let tunnelNetworkSettings = createTunnelSettings() // Configure TUN address, DNS, mtu, routing...
        setTunnelNetworkSettings(tunnelNetworkSettings) { [weak self] error in
            guard let self = self else {
                completionHandler(NSError(domain: "TunnelError", code: 1))
                return
            }
            if let error = error {
                completionHandler(error)
                return
            }
            
            // Get the file descriptor using the robust method
            guard let tunFd = self.getTunnelFileDescriptor() else {
                completionHandler(NSError(domain: "TunnelError", code: 2, 
                    userInfo: [NSLocalizedDescriptionKey: "Cannot locate tunnel file descriptor"]))
                return
            }
            
            DispatchQueue.global(qos: .userInitiated).async {
                start_tun(tunFd)
            }
            completionHandler(nil)
        }
    }
}
```

```rust
// Rust FFI
#[no_mangle]
pub extern "C" fn start_tun(fd: std::os::raw::c_int) {
    // SAFETY: the provider keeps fd open while this function runs.
    let tun = unsafe { tun_rs::BorrowedSyncDevice::borrow_raw(fd).unwrap() };
    let mut buf = [0u8; 1500];
    while let Ok(len) = tun.recv(&mut buf) {
        // Process packet
        println!("iOS: received {} bytes", len);
    }
}
```

> **📖 For complete iOS/tvOS integration guide**, including async examples, WireGuardKit method, and troubleshooting, see [docs/iOS-Integration.md](docs/iOS-Integration.md)

### Android

Integrate with Android `VpnService`. This example routes all IPv4 traffic;
use a narrower route if appropriate and protect the VPN transport socket from
being routed back into the VPN. Blocking mode keeps the synchronous receive
loop waiting between packets:

```java
// Java
private void startVpn() {
    VpnService.Builder builder = new VpnService.Builder();
    builder
        .allowFamily(OsConstants.AF_INET)
        .addAddress("10.0.0.2", 24)
        .addRoute("0.0.0.0", 0)
        .setBlocking(true);
    ParcelFileDescriptor vpnInterface = builder
        .setSession("tun-rs")
        .establish();
    if (vpnInterface == null) {
        throw new IllegalStateException("VPN permission was revoked");
    }
    int fd = vpnInterface.detachFd(); // Transfer ownership to Rust
    
    // The blocking receive loop must not run on the main thread.
    new Thread(() -> startTunNative(fd)).start();
}
```

```rust
// Rust FFI entry point, called by a JNI bridge
#[no_mangle]
pub extern "C" fn startTunNative(fd: std::os::raw::c_int) {
    // SAFETY: detachFd transferred ownership of the configured VPN descriptor.
    let tun = unsafe { tun_rs::SyncDevice::from_fd(fd).unwrap() };
    let mut buf = [0u8; 1500];
    loop {
        match tun.recv(&mut buf) {
            Ok(len) => { /* Process packet in buf[..len] */ }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                eprintln!("VPN receive failed: {e}");
                break;
            }
        }
    }
}
```

---

## 🤝 Comparison with Other Libraries

| Feature | tun-rs | go-tun | tun-tap/tokio-tun |
|---------|--------|--------|-------------------|
| **Peak Throughput** | 70.6 Gbps | 30.1 Gbps | Not benchmarked |
| **Memory Usage** | ✅ Low (3-16 MB) | ❌ High (39-43 MB) | Unknown |
| **Cross-Platform** | ✅ 11+ platforms | ⚠️ Limited | ⚠️ Linux/macOS only |
| **Async Support** | ✅ Tokio + async-io | ✅ Go runtime | ⚠️ Varies by lib |
| **Linux Offload** | ✅ TSO/GSO/Multi-queue | ✅ TSO/GSO | ❌ No |
| **Multiple IPs** | ✅ Yes | ❌ No | ❌ No |
| **TAP on macOS** | ✅ Yes (feth) | ❌ No | ❌ No |
| **Mobile Support** | ✅ iOS/Android | ❌ No | ❌ No |

> **Note**: Benchmarks for go-tun were conducted in the same environment. Other Rust TUN libraries lack comprehensive cross-platform support and haven't been benchmarked in our test suite.

---

## 🛠️ API Overview

### Device Creation

```rust
use tun_rs::{DeviceBuilder, Layer};

// Build with configuration
let dev = DeviceBuilder::new()
    .name("tun0")                    // Optional: specify interface name
    .layer(Layer::L3)                // L3 (TUN) or L2 (TAP)
    .ipv4("10.0.0.1", 24, None)     // IPv4 address, prefix, destination
    .ipv6("fd00::1", 64)            // IPv6 address, prefix
    .mtu(1400)                       // Set MTU
    .with(|opts| {
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        opts.offload(true).multi_queue(true);
    })
    .build_sync()?;                  // Or build_async()
```

### Core Operations

```rust
// Receive packet
let mut buf = vec![0; 65536];
let len = dev.recv(&mut buf)?;

// Send packet
dev.send(&packet)?;

// Device information
let name = dev.name()?;
let mtu = dev.mtu()?;
let addresses = dev.addresses()?;
let if_index = dev.if_index()?;

// Address management
dev.add_address_v4("10.1.0.1", 24)?;
dev.add_address_v6("fd00::2", 64)?;
dev.remove_address(addr)?;
```

### Async Operations

```rust
// Async recv/send
let len = dev.recv(&mut buf).await?;
dev.send(&packet).await?;

// Use with tokio::select!
tokio::select! {
    result = dev.recv(&mut buf) => { /* handle */ }
    _ = shutdown_signal => { /* cleanup */ }
}
```

---

## 📖 Documentation

- **API Documentation**: [docs.rs/tun-rs](https://docs.rs/tun-rs)
- **iOS/tvOS Integration**: [docs/iOS-Integration.md](docs/iOS-Integration.md)
- **Examples**: [github.com/tun-rs/tun-rs/tree/main/examples](https://github.com/tun-rs/tun-rs/tree/main/examples)
- **Benchmark Details**: [github.com/tun-rs/tun-benchmark2](https://github.com/tun-rs/tun-benchmark2)

---

## 🐛 Troubleshooting

<details>
<summary><b>Permission denied when creating TUN interface</b></summary>

**Linux**: Run with `sudo` or grant `CAP_NET_ADMIN` capability:
```bash
sudo ./your_app
# Or grant capability
sudo setcap cap_net_admin+ep ./your_app
```
**BSD/macOS**: Appropriate elevated privileges are typically required.

**Windows**: Run as Administrator

**Android/iOS**: Use platform VPN APIs to obtain file descriptor
</details>

<details>
<summary><b>Module not loaded on Linux</b></summary>

```bash
sudo modprobe tun
# Make it persistent
echo "tun" | sudo tee -a /etc/modules
```
</details>

<details>
<summary><b>wintun.dll not found on Windows</b></summary>

1. Download from [wintun.net](https://wintun.net/)
2. Extract the DLL for your architecture (x64, x86, ARM, ARM64)
3. Place in the same directory as your executable
</details>

<details>
<summary><b>Low performance without offload</b></summary>

On Linux, consider offload and the batch APIs:
```rust
let dev = DeviceBuilder::new()
    .offload(true)
    .build_sync()?;
```
</details>

<details>
<summary><b>iOS file descriptor returns nil (iOS 16+)</b></summary>

**Symptom:** `packetFlow.value(forKeyPath: "socket.fileDescriptor")` returns `nil` on iOS 16+

**Alternative:** Search for a utun socket, subject to the bounded-search and
ownership caveats in the [iOS integration guide](docs/iOS-Integration.md).
</details>

---

## 🙏 Contributing

Contributions are welcome! Please feel free to submit a Pull Request. For major changes, please open an issue first to discuss what you would like to change.

### Development

```bash
# Clone repository
git clone https://github.com/tun-rs/tun-rs.git
cd tun-rs

# Run tests (requires root/admin)
cargo test

# Build examples
cargo build --examples --features async

# Run example
sudo ./target/debug/examples/read
```

---

## 📄 License

Licensed under the [Apache License 2.0](LICENSE)

---

## 🌟 Acknowledgments

- Thanks to all [contributors](https://github.com/tun-rs/tun-rs/graphs/contributors)
- Inspired by the networking community's need for high-performance TUN/TAP implementations
- Special thanks to the Rust async ecosystem (tokio, async-io) for making async networking seamless

---

<div align="center">

**[⬆ Back to Top](#-tun-rs)**

Made with ❤️ by the tun-rs team

</div>
