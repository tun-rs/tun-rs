# Embedded Wintun backend

`vendor/wintun-0.14.1/` contains the official amd64, arm64 and x86 DLLs
with one shared redistribution license. `wintun-embed` selects `amd64.dll`,
`x86.dll` or `arm64.dll` for the target architecture. ARM32 embedding is not
supported by the loader yet.
[Official release](https://www.wintun.net/builds/wintun-0.14.1.zip)

The `module-registration` feature of
[`memory-module`](https://crates.io/crates/memory-module/0.5.0)
loads the supplied bytes and registers the image so Windows resolves PnP
callbacks to Wintun. Unrecognized Windows layouts return `ERROR_NOT_SUPPORTED`.
