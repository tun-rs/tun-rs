use super::{wintun_log, wintun_raw as raw};
use raw::{
    BOOL, BYTE, DWORD, GUID, HANDLE, LPCWSTR, NET_LUID, WINTUN_ADAPTER_HANDLE,
    WINTUN_LOGGER_CALLBACK, WINTUN_SESSION_HANDLE,
};
use std::{io, sync::Arc};

pub(super) enum WintunApi {
    External(raw::wintun),
    #[cfg(all(feature = "wintun-embed", not(docsrs)))]
    Embedded(EmbeddedWintun),
}

macro_rules! wintun_api {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)+) => {
        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
        #[allow(non_snake_case)]
        pub(super) struct EmbeddedWintun {
            $($name: unsafe extern "system" fn($($ty),*) -> $ret,)+
            _module: super::embedded::Module,
        }

        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
        impl EmbeddedWintun {
            fn load() -> io::Result<Self> {
                let mut module = super::embedded::Module::load()?;
                Ok(Self {
                    $($name: {
                        let name = std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(io::Error::other)?;
                        // SAFETY: the bundled official DLL implements wintun.h.
                        // _module retains the library for every copied pointer.
                        unsafe { *module.get::<unsafe extern "system" fn($($ty),*) -> $ret>(name)? }
                    },)+
                    _module: module,
                })
            }
        }

        #[allow(non_snake_case)]
        impl WintunApi {
            $(pub(super) unsafe fn $name(&self, $($arg: $ty),*) -> $ret {
                unsafe {
                    match self {
                        Self::External(dll) => dll.$name($($arg),*),
                        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
                        Self::Embedded(dll) => (dll.$name)($($arg),*),
                    }
                }
            })+
        }
    };
}

wintun_api! {
    fn WintunCreateAdapter(name: LPCWSTR, kind: LPCWSTR, guid: *const GUID) -> WINTUN_ADAPTER_HANDLE;
    fn WintunOpenAdapter(name: LPCWSTR) -> WINTUN_ADAPTER_HANDLE;
    fn WintunCloseAdapter(adapter: WINTUN_ADAPTER_HANDLE) -> ();
    fn WintunGetAdapterLUID(adapter: WINTUN_ADAPTER_HANDLE, luid: *mut NET_LUID) -> ();
    fn WintunDeleteDriver() -> BOOL;
    fn WintunGetRunningDriverVersion() -> DWORD;
    fn WintunSetLogger(logger: WINTUN_LOGGER_CALLBACK) -> ();
    fn WintunStartSession(adapter: WINTUN_ADAPTER_HANDLE, capacity: DWORD) -> WINTUN_SESSION_HANDLE;
    fn WintunEndSession(session: WINTUN_SESSION_HANDLE) -> ();
    fn WintunGetReadWaitEvent(session: WINTUN_SESSION_HANDLE) -> HANDLE;
    fn WintunReceivePacket(session: WINTUN_SESSION_HANDLE, size: *mut DWORD) -> *mut BYTE;
    fn WintunReleaseReceivePacket(session: WINTUN_SESSION_HANDLE, packet: *const BYTE) -> ();
    fn WintunAllocateSendPacket(session: WINTUN_SESSION_HANDLE, size: DWORD) -> *mut BYTE;
    fn WintunSendPacket(session: WINTUN_SESSION_HANDLE, packet: *const BYTE) -> ();
}

impl WintunApi {
    pub(super) fn load(path: Option<&str>) -> io::Result<Arc<Self>> {
        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
        if path.is_none() {
            // Keep the DLL's process-global state alive across adapters and retries.
            static INSTANCE: std::sync::Mutex<Option<Arc<WintunApi>>> = std::sync::Mutex::new(None);
            let mut slot = INSTANCE
                .lock()
                .map_err(|_| io::Error::other("Wintun initialization lock poisoned"))?;
            if let Some(api) = slot.as_ref() {
                return Ok(api.clone());
            }
            let api = Arc::new(Self::Embedded(EmbeddedWintun::load()?));
            *slot = Some(api.clone());
            return Ok(api);
        }
        // SAFETY: an explicit library must implement the Wintun ABI.
        let dll =
            unsafe { raw::wintun::new(path.unwrap_or("wintun.dll")) }.map_err(io::Error::other)?;
        Ok(Arc::new(Self::External(dll)))
    }

    pub(super) fn enable_logger(&self) {
        // SAFETY: default_logger implements the Wintun logging ABI.
        unsafe { self.WintunSetLogger(Some(wintun_log::default_logger)) };
    }
}

#[cfg(all(test, feature = "wintun-embed"))]
mod tests {
    use super::WintunApi;
    use std::sync::Arc;

    #[test]
    fn explicit_missing_dll_propagates_load_error() {
        let path = std::env::temp_dir().join(format!("missing-wintun-{}.dll", std::process::id()));
        assert!(WintunApi::load(Some(path.to_str().unwrap())).is_err());
    }

    #[test]
    fn embedded_wintun_loads_once_without_an_adapter() {
        let _guard = super::super::embedded::lock_module_tests();
        let first = WintunApi::load(None).unwrap();
        let second = WintunApi::load(None).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(matches!(&*first, WintunApi::Embedded(_)));
    }
}
