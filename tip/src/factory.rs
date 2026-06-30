//! COM in-process server entry points and class factory for the TIP DLL.
//!
//! Windows loads `kotobax_tip.dll` and calls `DllGetClassObject` to obtain an
//! `IClassFactory`, then `CreateInstance` to build the `KotobaxTextService`
//! object that implements `ITfTextInputProcessorEx`.
//!
//! References:
//!   * DllGetClassObject:  https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-dllgetclassobject
//!   * DllCanUnloadNow:    https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-dllcanunloadnow
//!   * IClassFactory:      https://learn.microsoft.com/windows/win32/api/unknwn/nn-unknwn-iclassfactory
//!   * Self-registration:  https://learn.microsoft.com/windows/win32/com/dllregisterserver

#![cfg(windows)]

use std::sync::atomic::{AtomicU32, Ordering};

use windows::core::{implement, IUnknown, Interface, GUID, HRESULT};
use windows::Win32::Foundation::{BOOL, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_POINTER, S_FALSE, S_OK};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};

use crate::guids::CLSID_KOTOBAX_TIP;
use crate::tip::KotobaxTextService;

/// Global server lock count. COM may unload the DLL only when this reaches 0
/// and there are no outstanding object references (`DllCanUnloadNow`).
pub(crate) static SERVER_LOCKS: AtomicU32 = AtomicU32::new(0);
/// Live object count, incremented in object constructors.
pub(crate) static OBJECT_COUNT: AtomicU32 = AtomicU32::new(0);

#[implement(IClassFactory)]
struct KotobaxClassFactory;

impl IClassFactory_Impl for KotobaxClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: windows::core::Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut core::ffi::c_void,
    ) -> windows::core::Result<()> {
        // Aggregation is not supported.
        if !punkouter.is_null() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        if ppvobject.is_null() || riid.is_null() {
            return Err(E_POINTER.into());
        }
        // Construct the text service and query for the requested interface.
        let service: ITfTextInputProcessorEx_holder = KotobaxTextService::new().into();
        unsafe {
            let unknown: IUnknown = service.cast()?;
            let riid = &*riid;
            unknown.query(riid, ppvobject).ok()
        }
    }

    fn LockServer(&self, flock: BOOL) -> windows::core::Result<()> {
        if flock.as_bool() {
            SERVER_LOCKS.fetch_add(1, Ordering::SeqCst);
        } else {
            SERVER_LOCKS.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

// `KotobaxTextService` is created and returned as its COM interface. The
// `windows` crate's `#[implement]` on the service produces the concrete type;
// we alias it here for readability.
use crate::tip::ITfTextInputProcessorEx_holder;

/// COM in-proc export: hand back a class object (factory) for our CLSID.
///
/// # Safety
/// Called by COM with valid out pointers; we validate them defensively.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    if *rclsid != GUID::from(CLSID_KOTOBAX_TIP) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = KotobaxClassFactory.into();
    match factory.query(&*riid, ppv) {
        S_OK => S_OK,
        _ => E_NOINTERFACE,
    }
}

/// COM in-proc export: may the DLL be unloaded now?
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECT_COUNT.load(Ordering::SeqCst) == 0 && SERVER_LOCKS.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

/// COM in-proc export: register the TIP in the system (called by regsvr32 and
/// by the MSIX/MSI installer). Delegates to `registry`.
#[no_mangle]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    match crate::registry::register_server() {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}

/// COM in-proc export: unregister the TIP.
#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    match crate::registry::unregister_server() {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}
