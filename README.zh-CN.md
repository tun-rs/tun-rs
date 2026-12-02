<div align="center">

# 🚀 tun-rs

### 高性能跨平台 Rust TUN/TAP 库

[![Crates.io](https://img.shields.io/crates/v/tun-rs.svg)](https://crates.io/crates/tun-rs)
[![文档](https://docs.rs/tun-rs/badge.svg)](https://docs.rs/tun-rs/latest/tun_rs)
[![Apache-2.0](https://img.shields.io/github/license/tun-rs/tun-rs?style=flat)](LICENSE)
[![下载量](https://img.shields.io/crates/d/tun-rs.svg)](https://crates.io/crates/tun-rs)

[English](README.md) | **简体中文**

[核心特性](#-核心特性) • [支持的平台](#-支持的平台) • [安装](#-安装) • [快速开始](#-快速开始) • [示例](#-示例) • [文档](#-文档)

</div>

---

## 📖 简介

**tun-rs** 是一个用于创建和管理 TUN、TAP 虚拟网络接口的 Rust 库，提供同步和异步 API，适用于 VPN、隧道及其他网络应用。

## 🌟 核心特性

- **TUN 与 TAP**：分别处理三层 IP 数据包和二层以太网帧。
- **地址管理**：支持为接口配置多个 IPv4 和 IPv6 地址。
- **同步与异步 I/O**：可选 Tokio 或 async-io 后端，以及基于 `Stream`/`Sink` 的帧编解码接口。
- **Linux 优化**：TUN 支持 TSO/GSO、GRO；支持多队列和可选的 qdisc 背压。
- **平台功能**：macOS 使用 `feth` 实现 TAP；Windows 支持 DNS 配置；macOS 和 BSD 支持可配置的路由管理。
- **可中断 I/O**：可选的同步 I/O 中断事件和接收超时。
- **移动端集成**：通过文件描述符接入系统 VPN 接口。

## 💻 支持的平台

| 平台 | TUN | TAP | 说明 |
|------|:---:|:---:|------|
| Linux | ✅ | ✅ | TUN 支持 offload；支持多队列 |
| Windows | ✅ | ✅ | 使用 Wintun DLL（支持的平台可嵌入）或 tap-windows 驱动 |
| macOS | ✅ | ✅ | TAP 使用 `feth` 接口对 |
| FreeBSD | ✅ | ✅ | FreeBSD 12.0 及更早版本无法实时跟踪重命名，回退到最后已知的接口名 |
| OpenBSD | ✅ | ✅ | |
| NetBSD | ✅ | ✅ | |
| Android | ✅ | — | 通过 VpnService |
| iOS / tvOS | ✅ | — | 通过 NEPacketTunnelProvider |
| OpenHarmony | ✅ | — | TUN 支持 |
| illumos | ✅ | — | 通过 `DeviceBuilder` 创建 TUN；接口名格式为 `tunN` |
| 其他 Unix | ✅ | — | 通过原始文件描述符接入 |

未列出的类 Unix 平台可使用原始文件描述符 API 接入平台提供的 TUN 实现。

## 🚀 性能基准

以下结果来自 Linux（Ubuntu 20.04、i7-13700K、DDR5 32GB）上的 [tun-benchmark2](https://github.com/tun-rs/tun-benchmark2)，仅供比较，实际性能取决于工作负载。

| 配置 | 吞吐量 | CPU 使用率 | 内存 | 重传次数 |
|------|--------|------------|------|----------|
| 同步 + offload + 并发 | **70.6 Gbps** | 124% | 10.6 MB | 2748 |
| 异步 + offload | **35.7 Gbps** | 64.9% | 7.4 MB | 0 |
| 异步 + offload + BytesPool | **31.4 Gbps** | 93.0% | 16.0 MB | 0 |
| 同步 + offload + channel | 29.5 Gbps | 90.4% | 14.9 MB | 0 |
| Go + offload + BytesPool | 30.1 Gbps | 101.6% | 39.5 MB | 0 |
| Go + offload | 28.8 Gbps | 64.1% | 4.2 MB | 0 |
| 异步（无 offload） | 8.84 Gbps | 87.6% | 3.7 MB | 326 |

本次测试中，同步并发与 offload 的组合获得最高吞吐量，但也出现了重传；异步方案可提供不同的 CPU 和吞吐量权衡。完整测试方法、图表与结果见 [tun-benchmark2](https://github.com/tun-rs/tun-benchmark2)。

## 📦 安装

在 `Cargo.toml` 中选择一个依赖配置：

```toml
[dependencies]
# 基础同步 API
tun-rs = "2"

# Tokio 异步运行时
tun-rs = { version = "2", features = ["async"] }

# async-std、smol 等基于 async-io 的运行时
tun-rs = { version = "2", features = ["async_io"] }

# Tokio 帧编解码支持
tun-rs = { version = "2", features = ["async", "async_framed"] }

# 精简构建；参见下方地址管理说明
tun-rs = { version = "2", default-features = false }
```

### 功能开关

| Feature | 用途 |
|---------|------|
| `address-management`（默认） | Linux 上启用地址枚举、`set_network_address`、`add_address_v4` 和 `remove_address`；Windows 上启用 `add_address_v4`。关闭后仍可通过 builder 配置初始 IPv4/IPv6 地址。 |
| `async` / `async_tokio` | Tokio 后端，`async` 是别名。 |
| `async_io` / `async_std` | async-io 后端，`async_std` 是别名。 |
| `async_framed` | 帧式 `Stream`/`Sink` API；还需启用一个异步后端。 |
| `interruptible` | 启用 `InterruptEvent` 和可中断的同步 I/O，包括接收超时。 |
| `wintun-embed` | 在 Windows x86、x86_64 和 aarch64 MSVC 目标上嵌入 Wintun。 |
| `utun_fd` | 在 Apple 平台启用 `tun_rs::apple::utun_fd()`。 |
| `bindgen` | 构建时生成 Windows Wintun 绑定，而不是使用内置绑定。 |
| `experimental` | 启用实验性 API；Unix 上的 `shutdown` 目前返回 `Unsupported`。 |

**只能选择一个异步后端**：不能同时启用 `async`/`async_tokio` 与 `async_io`/`async_std`。Cargo 也会合并依赖树中的 feature。

## 🎓 快速开始

### 同步 TUN 接口

```rust
use tun_rs::DeviceBuilder;

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .ipv6("CDCD:910A:2222:5498:8475:1111:3900:2021", 64)
        .mtu(1400)
        .build_sync()?;

    println!("TUN 接口：{}", dev.name()?);
    let mut buf = [0; 1400];
    loop {
        let len = dev.recv(&mut buf)?;
        println!("收到 {} 字节：{:?}", len, &buf[..len]);
    }
}
```

### 使用 Tokio 异步收包

启用 `async` feature，并在应用中添加启用 `macros` 和运行时 feature 的 `tokio` 依赖：

```rust
use tun_rs::DeviceBuilder;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_async()?;

    let mut buf = vec![0; 65536];
    loop {
        let len = dev.recv(&mut buf).await?;
        println!("收到 {} 字节", len);
        // 在此处理发往 TUN 接口的 IP 数据包。
    }
}
```

## 📚 示例

### 多个 IP 地址

在 Linux 和 Windows 上，`add_address_v4` 需要默认启用的 `address-management` feature；Linux 上的 `addresses` 和 `remove_address` 也需要该 feature。不同平台的 API 有所不同，尤其是包装移动端描述符时。

```rust
use tun_rs::DeviceBuilder;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_async()?;

    dev.add_address_v4("10.1.0.1", 24)?;
    dev.add_address_v4("10.2.0.1", 24)?;
    dev.add_address_v6("fd00::1", 64)?;
    dev.add_address_v6("fd00::2", 64)?;
    // dev.remove_address("10.2.0.1".parse().unwrap())?;
    println!("接口地址：{:?}", dev.addresses()?);
    Ok(())
}
```

### 使用原始文件描述符（Unix）

`SyncDevice::from_fd` 和 `AsyncDevice::from_fd` 接管描述符的所有权，即使后续初始化失败也会关闭它。若所有权仍属于系统或调用方，应使用 `BorrowedSyncDevice::borrow_raw` 或 `BorrowedAsyncDevice::borrow_raw`，并确保在借用期间描述符始终有效。异步包装可能改变描述符的非阻塞状态。

```rust
use std::os::fd::RawFd;
use tun_rs::BorrowedSyncDevice;

fn receive(fd: RawFd) -> std::io::Result<()> {
    // SAFETY: 调用方保证 fd 是已配置的 TUN/TAP 描述符，
    // 且在设备使用期间保持打开并避免不兼容的并发操作。
    let dev = unsafe { BorrowedSyncDevice::borrow_raw(fd)? };
    let mut buf = [0; 4096];
    let len = dev.recv(&mut buf)?;
    println!("收到：{:?}", &buf[..len]);
    Ok(())
}
```

在 Linux 上，接管或借用的描述符必须使用 `IFF_NO_PI`，且不得使用 `IFF_VNET_HDR`。仅打开 `/dev/net/tun` 并不足够，还需先通过 `TUNSETIFF` 配置；使用 offload 或 packet information 时应通过 `DeviceBuilder` 创建。Android 可通过 `ParcelFileDescriptor.detachFd()` 转移所有权；iOS 系统拥有的描述符应借用，或复制后再转移。

### Linux offload（TSO/GSO/GRO）

offload 仅支持 TUN（`Layer::L3`）；为 TAP（`Layer::L2`）启用时，构建设备将返回 `InvalidInput`。启用 offload 后，使用批量 API 处理 virtio 头以及数据包分段和合并。这是软件/内核 offload，并不要求硬件 offload。

```rust
use tun_rs::{DeviceBuilder, IDEAL_BATCH_SIZE, VIRTIO_NET_HDR_LEN};

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .offload(true)
        .ipv4("10.0.0.1", 24, None)
        .mtu(1400)
        .build_sync()?;

    let mut original_buffer = vec![0; VIRTIO_NET_HDR_LEN + 65535];
    let mut bufs = vec![vec![0u8; 1500]; IDEAL_BATCH_SIZE];
    let mut sizes = vec![0; IDEAL_BATCH_SIZE];
    loop {
        let count = dev.recv_multiple(&mut original_buffer, &mut bufs, &mut sizes, 0)?;
        for i in 0..count {
            println!("数据包 {}：{} 字节", i, sizes[i]);
        }
    }
}
```

发送时，`send_multiple` 使用可复用的 `GROTable`，每个数据包前至少需预留 `VIRTIO_NET_HDR_LEN` 字节，参见 [`examples/ping_offload.rs`](examples/ping_offload.rs)。启用 offload 时需要内核支持 TCP offload；UDP offload 取决于内核，可通过 `udp_gso()` 查询。Linux 不允许同时启用 `packet_information(true)` 和 offload。

通过 `multi_queue(true)` 和 `try_clone()` 可创建多个队列；`backpressure(true)` 请求 `IFF_BACKPRESSURE`（Linux 7.3 及以上，旧内核会忽略）。Linux 的 `persist()`、`user()` 和 `group()` 可配置持久设备及其所有者和所属组。

### TAP 接口（二层）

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
        println!("以太网帧：{} 字节", len);
    }
}
```

### 可中断的同步 I/O

启用 `interruptible` 后，可将 `InterruptEvent` 与 `recv_intr`、`recv_intr_timeout` 等方法配合使用。在其他线程触发事件可唤醒操作，复用事件前需要重置。参见 [`read_interruptible`](examples/read_interruptible.rs) 和 [`read_timeout`](examples/read_timeout.rs)。

更多示例，包括 ICMP ping 响应和帧编解码，参见 [examples/](examples/)。

## 🔧 平台配置

### Linux

需要加载 TUN 内核模块，并具有 root 权限或 `CAP_NET_ADMIN`。根据工作负载，可启用 offload、使用批量 API 或使用多队列进行并行处理。

```bash
sudo modprobe tun
sudo ./your_app
```

### macOS 和 BSD

默认根据 IP 配置自动管理路由；可通过 `associate_route(false)` 使用系统原生路由行为。macOS TAP 使用 `feth` 接口对和 BPF 进行 I/O，涉及多个文件描述符，使用 `AsRawFd` 时需注意。默认在设备释放时销毁接口对，可通过 `.persist(true)` 保留。

```rust
use tun_rs::{DeviceBuilder, Layer};

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .layer(Layer::L2)
        .ipv4("10.0.0.1", 24, None)
        .build_sync()?;
    println!("macOS TAP 接口：{:?}", dev.name());
    Ok(())
}
```

### Windows

TUN 模式需要匹配架构的 [wintun.dll](https://wintun.net/)，通常放在可执行文件同一目录；TAP 模式需要安装匹配架构的 [tap-windows](https://build.openvpn.net/downloads/releases/) 驱动。创建和配置设备通常需要管理员权限。

Windows x86/x64/ARM64 MSVC 目标可启用 `wintun-embed` 将官方 Wintun DLL 嵌入程序，驱动安装仍需管理员权限；使用 `DeviceBuilder::wintun_file` 可显式选择外部 DLL。详情参见[嵌入式后端说明](src/platform/windows/tun/embedded/README.md)。

```rust
use tun_rs::DeviceBuilder;

fn main() -> std::io::Result<()> {
    let dev = DeviceBuilder::new()
        .ipv4("10.0.0.1", 24, None)
        .build_sync()?;

    #[cfg(windows)]
    {
        let dns = ["1.1.1.1".parse().unwrap()];
        dev.set_dns_servers(&dns)?;
        println!("TUN 版本：{:?}", dev.version());
    }
    Ok(())
}
```

### iOS / tvOS

使用 `NEPacketTunnelProvider` 建立隧道并配置网络，再将系统拥有的描述符借给 Rust。iOS 16 及以上的 KVO 描述符获取方式可能失效。可选的 `utun_fd` feature 提供 `tun_rs::apple::utun_fd()`，搜索描述符 0 至 1023。

**注意**：扫描 utun 描述符不是公开的 NetworkExtension 描述符 API；有限范围可能遗漏目标，存在多个 utun socket 时也可能找到错误的隧道。描述符仍由系统或 provider 所有，借用期间必须保持打开，并在关闭前等待 Rust I/O 停止。

```rust
// 由平台 FFI 调用；provider 必须保持 fd 打开，直到此函数返回。
#[no_mangle]
pub extern "C" fn start_tun(fd: std::os::raw::c_int) {
    // SAFETY: 调用方确保描述符有效且在整个借用期间保持打开。
    let tun = unsafe { tun_rs::BorrowedSyncDevice::borrow_raw(fd).unwrap() };
    let mut buf = [0u8; 1500];
    while let Ok(len) = tun.recv(&mut buf) {
        println!("iOS：收到 {} 字节", len);
    }
}
```

该示例仅展示描述符借用；生产环境还需协调启动、停止和阻塞读取的唤醒。Swift 集成、异步示例及故障排查详见 [iOS/tvOS 集成指南](docs/iOS-Integration.md)。

### Android

通过 `VpnService` 建立接口，并使用 `detachFd()` 将描述符所有权转交给 Rust。示例路由所有 IPv4 流量；可按需缩小路由范围，并保护 VPN 传输 socket 以免流量被路由回 VPN。阻塞模式使同步接收循环在数据包之间等待：

```java
VpnService.Builder builder = new VpnService.Builder();
builder.allowFamily(OsConstants.AF_INET)
    .addAddress("10.0.0.2", 24)
    .addRoute("0.0.0.0", 0)
    .setBlocking(true);
ParcelFileDescriptor vpnInterface = builder.setSession("tun-rs").establish();
if (vpnInterface == null) {
    throw new IllegalStateException("VPN 权限已撤销");
}
int fd = vpnInterface.detachFd();
// 阻塞接收循环不能运行在主线程；通过 JNI 桥接到 Rust。
new Thread(() -> startTunNative(fd)).start();
```

```rust
// 由 JNI 桥接调用的 Rust FFI 入口。
#[no_mangle]
pub extern "C" fn startTunNative(fd: std::os::raw::c_int) {
    // SAFETY: detachFd 已转移已配置 VPN 描述符的所有权。
    let tun = unsafe { tun_rs::SyncDevice::from_fd(fd).unwrap() };
    let mut buf = [0u8; 1500];
    loop {
        match tun.recv(&mut buf) {
            Ok(len) => { /* 处理 buf[..len]。 */ }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                eprintln!("VPN 接收失败：{e}");
                break;
            }
        }
    }
}
```

## 🤝 与其他库比较

| 特性 | tun-rs | go-tun | tun-tap/tokio-tun |
|------|--------|--------|-------------------|
| 峰值吞吐量 | 70.6 Gbps | 30.1 Gbps | 未测试 |
| 内存使用 | 3–16 MB | 39–43 MB | 未知 |
| 异步支持 | Tokio、async-io | Go 运行时 | 因库而异 |
| Linux offload | TSO/GSO、多队列 | TSO/GSO | 无 |
| 多 IP 地址 | 支持 | 不支持 | 不支持 |
| macOS TAP | 支持（feth） | 不支持 | 不支持 |
| 移动端 | iOS、Android | 不支持 | 不支持 |

go-tun 的基准测试在相同环境下进行；其他 Rust 库未在该测试套件中进行基准测试。

## 🛠️ API 概览

```rust
use tun_rs::{DeviceBuilder, Layer};

let dev = DeviceBuilder::new()
    .name("tun0")
    .layer(Layer::L3)             // TUN；Layer::L2 表示 TAP
    .ipv4("10.0.0.1", 24, None)  // 地址、前缀、可选目标地址
    .ipv6("fd00::1", 64)
    .mtu(1400)
    .with(|opts| {
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        opts.offload(true).multi_queue(true);
    })
    .build_sync()?;               // 也可使用 build_async()
```

普通数据包收发使用 `recv` 和 `send`，异步版本使用 `.await`。可通过 `name()`、`mtu()`、`addresses()`、`if_index()` 查询设备信息，并通过 `add_address_v4`、`add_address_v6` 和 `remove_address` 管理地址；可用性受平台和 feature 限制。启用 Linux offload 时请改用上述批量 API。

## 📖 文档

- [API 文档](https://docs.rs/tun-rs)
- [iOS/tvOS 集成指南](docs/iOS-Integration.md)
- [示例](examples/)
- [基准测试详情](https://github.com/tun-rs/tun-benchmark2)

## 🐛 故障排查

<details>
<summary><b>创建 TUN 接口时权限不足</b></summary>

Linux 上使用 `sudo`，或为程序授予 `CAP_NET_ADMIN`：

```bash
sudo ./your_app
sudo setcap cap_net_admin+ep ./your_app
```

BSD/macOS 通常需要提升权限；Windows 请以管理员身份运行。Android/iOS 应通过平台 VPN API 获取描述符。
</details>

<details>
<summary><b>Linux TUN 模块未加载</b></summary>

```bash
sudo modprobe tun
# 持久加载
echo "tun" | sudo tee -a /etc/modules
```
</details>

<details>
<summary><b>Windows 找不到 wintun.dll</b></summary>

从 [wintun.net](https://wintun.net/) 下载匹配架构的 DLL 并放在可执行文件同一目录，或在受支持的 MSVC 目标上启用 `wintun-embed`。
</details>

<details>
<summary><b>未启用 offload 时性能较低</b></summary>

在 Linux 上可考虑启用 `.offload(true)` 并使用批量收发 API。
</details>

<details>
<summary><b>iOS 16+ 上文件描述符返回 nil</b></summary>

`packetFlow.value(forKeyPath: "socket.fileDescriptor")` 可能返回 `nil`。可考虑扫描 utun socket，并遵守 [iOS 集成指南](docs/iOS-Integration.md)中的搜索范围与所有权注意事项。
</details>

## 🙏 参与贡献

欢迎提交 Pull Request；较大的改动建议先通过 issue 讨论。

```bash
git clone https://github.com/tun-rs/tun-rs.git
cd tun-rs
cargo test
cargo build --examples --features async
sudo ./target/debug/examples/read
```

部分测试和示例需要 root 或管理员权限。

## 📄 许可证

本项目采用 [Apache License 2.0](LICENSE)。

## 🌟 致谢

感谢所有[贡献者](https://github.com/tun-rs/tun-rs/graphs/contributors)、网络社区，以及 Tokio 和 async-io 等 Rust 异步生态项目。

---

<div align="center">

**[⬆ 返回顶部](#-tun-rs)**

由 tun-rs 团队用 ❤️ 制作

</div>
