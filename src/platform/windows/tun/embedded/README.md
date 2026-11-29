# Embedded Wintun backend

`tun-rs` embeds the official Wintun 0.14.1 amd64 DLL and its redistribution
license from `vendor/wintun-0.14.1-amd64/`.
[Official release](https://www.wintun.net/builds/wintun-0.14.1.zip)

The `module-registration` feature of
[`memory-module`](https://crates.io/crates/memory-module)
loads the supplied bytes and registers the image so Windows resolves PnP
callbacks to Wintun. Unrecognized Windows layouts return `ERROR_NOT_SUPPORTED`.
