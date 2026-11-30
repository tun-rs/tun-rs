use super::{wintun_log, wintun_raw as raw};
use raw::{
    BOOL, BYTE, DWORD, GUID, HANDLE, LPCWSTR, NET_LUID, WINTUN_ADAPTER_HANDLE,
    WINTUN_LOGGER_CALLBACK, WINTUN_SESSION_HANDLE,
};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard};

pub(super) enum WintunApi {
    External(raw::wintun),
    #[cfg(all(feature = "wintun-embed", not(docsrs)))]
    Embedded(EmbeddedWintun),
}

pub(super) struct WintunLogger(Arc<WintunApi>);

// The callback belongs to the DLL. Separate loads of the same external DLL
// resolve the same setter, even when they use separate WintunApi instances.
fn logger_users() -> MutexGuard<'static, BTreeMap<usize, usize>> {
    static USERS: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());
    USERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Drop for WintunLogger {
    fn drop(&mut self) {
        let mut users = logger_users();
        let key = self.0.logger_key();
        if let Some(count) = users.get_mut(&key) {
            *count -= 1;
            if *count == 0 {
                // SAFETY: the guard keeps the DLL loaded until the callback is cleared.
                unsafe { self.0.WintunSetLogger(None) };
                users.remove(&key);
            }
        }
    }
}

macro_rules! wintun_api {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)+) => {
        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
        #[allow(non_snake_case)]
        pub(super) struct EmbeddedWintun {
            $($name: unsafe extern "system" fn($($ty),*) -> $ret,)+
        }

        #[cfg(all(feature = "wintun-embed", not(docsrs)))]
        impl EmbeddedWintun {
            fn load() -> io::Result<Self> {
                let mut module = super::embedded::Module::load()?;
                let exports = Self {
                    $($name: {
                        let name = std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(io::Error::other)?;
                        // SAFETY: the bundled official DLL implements wintun.h.
                        // The module stays loaded for the lifetime of the returned pointers.
                        unsafe { *module.get::<unsafe extern "system" fn($($ty),*) -> $ret>(name)? }
                    },)+
                };
                // Keep this process-wide instance loaded for its exports and PnP callbacks.
                // Failed lookups above still drop the module on the loading thread.
                std::mem::forget(module);
                Ok(exports)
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

    fn logger_key(&self) -> usize {
        match self {
            Self::External(dll) => dll.WintunSetLogger as usize,
            #[cfg(all(feature = "wintun-embed", not(docsrs)))]
            Self::Embedded(dll) => dll.WintunSetLogger as usize,
        }
    }

    pub(super) fn enable_logger(self: &Arc<Self>) -> WintunLogger {
        let mut users = logger_users();
        let count = users.entry(self.logger_key()).or_default();
        if *count == 0 {
            // SAFETY: default_logger implements the Wintun logging ABI.
            unsafe { self.WintunSetLogger(Some(wintun_log::default_logger)) };
        }
        *count += 1;
        WintunLogger(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::WintunApi;

    #[test]
    fn explicit_missing_dll_propagates_load_error() {
        let path = std::env::temp_dir().join(format!("missing-wintun-{}.dll", std::process::id()));
        assert!(WintunApi::load(Some(path.to_str().unwrap())).is_err());
    }

    #[test]
    #[cfg(feature = "wintun-embed")]
    fn embedded_wintun_loads_once_without_an_adapter() {
        let _guard = super::super::embedded::lock_module_tests();
        let first = std::thread::spawn(|| WintunApi::load(None))
            .join()
            .unwrap()
            .unwrap();
        let second = WintunApi::load(None).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &second));
        assert!(matches!(&*first, WintunApi::Embedded(_)));
        // SAFETY: this export takes no arguments and may return zero without a driver.
        // Its code must still be callable after the loading thread exits.
        unsafe { second.WintunGetRunningDriverVersion() };
    }

    #[test]
    #[ignore = "creates adapters and requires Wintun and administrator privileges"]
    fn logger_follows_logging_enabled_adapters() {
        use super::super::{TunDevice, MIN_RING_CAPACITY};
        use std::cell::Cell;

        #[cfg(feature = "wintun-embed")]
        let _guard = super::super::embedded::lock_module_tests();
        let _library = WintunApi::load(None).unwrap();
        // Count synchronous Wintun messages on the thread issuing the failed open.
        thread_local! { static MESSAGES: Cell<usize> = const { Cell::new(0) }; }
        env_logger::Builder::new()
            .filter_module(
                "tun_rs::platform::windows::tun::wintun_log",
                log::LevelFilter::Trace,
            )
            .format(|_, _| {
                MESSAGES.set(MESSAGES.get() + 1);
                Ok(())
            })
            .try_init()
            .unwrap();

        let name = format!("TunRsLogger{}", std::process::id());
        let missing = format!("{name}Missing");
        let failed_open_logs = |enabled| {
            MESSAGES.set(0);
            assert!(TunDevice::open(None, &missing, MIN_RING_CAPACITY, false, enabled).is_err());
            MESSAGES.get() > 0
        };
        assert!(failed_open_logs(true));
        assert!(
            !failed_open_logs(false),
            "failed open left the logger installed"
        );

        let create = |name: &str, guid, enabled| {
            TunDevice::create(None, name, "TunRs", guid, MIN_RING_CAPACITY, false, enabled)
        };
        let guid = Some(rand::random());
        let first = create(&format!("{name}First"), guid, true).unwrap();
        assert!(create(&format!("{name}Duplicate"), guid, true).is_err());
        let quiet = create(&name, None, false).unwrap();
        assert!(failed_open_logs(true));
        assert!(failed_open_logs(false));
        let second = TunDevice::open(None, &name, MIN_RING_CAPACITY, false, true).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                drop(first);
                assert!(
                    failed_open_logs(false),
                    "remaining logging adapter lost its logger"
                );
                drop(second);
            });
        });
        assert!(
            !failed_open_logs(false),
            "quiet adapter kept the logger installed"
        );
        drop(quiet);
    }
}
