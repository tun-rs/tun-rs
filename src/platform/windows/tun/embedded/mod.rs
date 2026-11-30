//! In-memory loading of the unmodified official Wintun DLL. See README.md.

use memory_module::{MemoryFreeLibrary, MemoryGetProcAddress, MemoryLoadLibraryRegistered};
use std::{ffi::c_void, io, ptr::NonNull};

#[cfg(target_arch = "x86")]
static WINTUN: &[u8] = include_bytes!("../../../../../vendor/wintun-0.14.1/x86.dll");
#[cfg(target_arch = "x86_64")]
static WINTUN: &[u8] = include_bytes!("../../../../../vendor/wintun-0.14.1/amd64.dll");
#[cfg(target_arch = "aarch64")]
static WINTUN: &[u8] = include_bytes!("../../../../../vendor/wintun-0.14.1/arm64.dll");

pub(super) struct Module(NonNull<c_void>);

// SAFETY: symbol resolution requires an exclusive borrow and finishes before
// publication. Wintun synchronizes its own state, and Arc<WintunApi> outlives
// all its handles.
unsafe impl Send for Module {}
unsafe impl Sync for Module {}

impl Module {
    pub(super) fn load() -> io::Result<Self> {
        // SAFETY: Module owns the handle and outlives its Wintun consumers.
        let module = unsafe {
            MemoryLoadLibraryRegistered(
                WINTUN.as_ptr().cast(),
                WINTUN.len(),
                windows_sys::w!("tun-rs-wintun"),
            )
        };
        NonNull::new(module.cast_mut())
            .map(Self)
            .ok_or_else(io::Error::last_os_error)
    }

    pub(super) fn symbol(&mut self, name: &[u8]) -> io::Result<*mut c_void> {
        if name.last() != Some(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unterminated symbol",
            ));
        }
        // SAFETY: the module is live and name is a terminated byte string.
        let pointer = unsafe { MemoryGetProcAddress(self.0.as_ptr(), name.as_ptr().cast()) };
        if pointer.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(pointer.cast())
        }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: owning Module is dropped after its last consumer.
        unsafe { MemoryFreeLibrary(self.0.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use super::Module;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };

    fn owner(address: *const u16) -> Option<*mut std::ffi::c_void> {
        let mut module = std::ptr::null_mut();
        let result = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                address,
                &mut module,
            )
        };
        (result != 0).then_some(module)
    }

    #[test]
    fn module_lookup_resolves_wintun_itself_and_unregisters_on_drop() {
        let native = owner(owner as *const () as _).unwrap();
        let system = owner(GetModuleHandleExW as *const () as _).unwrap();
        let mut first = Module::load().unwrap();
        let mut second = Module::load().unwrap();
        let address = first.symbol(b"WintunCreateAdapter\0").unwrap();
        let other = second.symbol(b"WintunCreateAdapter\0").unwrap();
        let first_base = owner(address.cast()).unwrap();
        let second_base = owner(other.cast()).unwrap();
        assert_ne!(first_base, native);
        assert_ne!(first_base, system);
        assert_ne!(first_base, second_base);
        let export =
            unsafe { GetProcAddress(first_base, windows_sys::s!("WintunCreateAdapter")) }.unwrap();
        assert_eq!(export as *const () as *mut std::ffi::c_void, address);
        let mut filename = [0u16; 256];
        let length =
            unsafe { GetModuleFileNameW(first_base, filename.as_mut_ptr(), filename.len() as u32) }
                as usize;
        assert!(length > 0 && length < filename.len());
        let filename_text = String::from_utf16(&filename[..length]).unwrap();
        assert!(filename_text.contains("\\Memory\\tun-rs-wintun-"));
        assert!(filename_text.ends_with(".dll"));
        assert_eq!(unsafe { GetModuleHandleW(filename.as_ptr()) }, first_base);
        let basename = filename_text.rsplit('\\').next().unwrap();
        let basename: Vec<u16> = basename.encode_utf16().chain(Some(0)).collect();
        assert_eq!(unsafe { GetModuleHandleW(basename.as_ptr()) }, first_base);
        // The PnP APIs acquire a module reference for their asynchronous
        // callbacks. Exercise the matching Windows reference/release path.
        let mut retained = std::ptr::null_mut();
        assert_ne!(
            unsafe {
                GetModuleHandleExW(
                    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                    address.cast(),
                    &mut retained,
                )
            },
            0
        );
        assert_eq!(retained, first_base);
        assert_ne!(unsafe { FreeLibrary(retained) }, 0);
        assert_eq!(owner(address.cast()), Some(first_base));
        assert_eq!(owner(GetModuleHandleExW as *const () as _), Some(system));
        // The real ntdll export must agree with KernelBase without any hook.
        let ntdll = unsafe { GetModuleHandleW(windows_sys::w!("ntdll.dll")) };
        assert!(!ntdll.is_null());
        let original =
            unsafe { GetProcAddress(ntdll, windows_sys::s!("RtlPcToFileHeader")) }.unwrap();
        let original = unsafe {
            std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(
                    *mut std::ffi::c_void,
                    *mut *mut std::ffi::c_void,
                ) -> *mut std::ffi::c_void,
            >(original)
        };
        let mut base = std::ptr::null_mut();
        assert_eq!(unsafe { original(address, &mut base) }, first_base);
        assert_eq!(base, first_base);
        drop(first);
        assert_eq!(owner(address.cast()), None);
        assert!(unsafe { GetModuleHandleW(basename.as_ptr()) }.is_null());
        assert!(unsafe { original(address, &mut base) }.is_null());
        assert_eq!(owner(other.cast()), Some(second_base));
        drop(second);
        assert_eq!(owner(other.cast()), None);
    }
}
