//! TSF text-service registration.
//!
//! A TIP must do two things to be usable:
//!   1. Register its COM CLSID under `HKCR\CLSID\{clsid}\InprocServer32` so COM
//!      can load the DLL (`ThreadingModel = Apartment`).
//!   2. Register itself with TSF via `ITfInputProcessorProfiles` (the language
//!      profile) and `ITfCategoryMgr` (declare it a keyboard TIP that supports
//!      the relevant categories).
//!
//! References:
//!   * Registering a text service:
//!     https://learn.microsoft.com/windows/win32/tsf/registering-a-text-service
//!   * ITfInputProcessorProfiles::AddLanguageProfile:
//!     https://learn.microsoft.com/windows/win32/api/msctf/nf-msctf-itfinputprocessorprofiles-addlanguageprofile
//!   * ITfCategoryMgr::RegisterCategory:
//!     https://learn.microsoft.com/windows/win32/api/msctf/nf-msctf-itfcategorymgr-registercategory
//!   * GUID_TFCAT_TIP_KEYBOARD:
//!     https://learn.microsoft.com/windows/win32/tsf/predefined-categories

#![cfg(windows)]

use windows::core::{Error, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD,
};

use crate::guids::{CLSID_KOTOBAX_TIP, GUID_KOTOBAX_PROFILE, LANGID_JAPANESE};

const DESCRIPTION: &str = "KOTOBA-X 日本語 IME";

/// Return the full path of *this* loaded DLL (needed for InprocServer32).
fn module_path() -> Result<HSTRING> {
    // Passing a null HMODULE would give the EXE; we need the DLL handle. The
    // `windows` crate exposes the DLL's HINSTANCE via the linker-provided
    // `__ImageBase` symbol on MSVC. We obtain it through GetModuleHandle of our
    // own export, but the simplest robust approach is GetModuleFileNameW with
    // the HMODULE captured at DllMain; for Phase 1 we read it from the address
    // of a function in this module.
    let mut buf = [0u16; 260];
    // SAFETY: hmodule from the address of this function's module.
    let h = unsafe { module_handle_from_address(module_path as *const ()) };
    let len = unsafe { GetModuleFileNameW(Some(h), &mut buf) };
    if len == 0 {
        return Err(Error::from_win32());
    }
    Ok(HSTRING::from_wide(&buf[..len as usize]))
}

/// Resolve the HMODULE that contains `addr` (i.e. our DLL).
/// Uses GetModuleHandleExW with GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS.
unsafe fn module_handle_from_address(
    addr: *const (),
) -> windows::Win32::Foundation::HMODULE {
    use windows::Win32::System::LibraryLoader::{
        GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    let mut hmod = windows::Win32::Foundation::HMODULE::default();
    let _ = GetModuleHandleExW(
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        PCWSTR(addr as *const u16),
        &mut hmod,
    );
    hmod
}

/// Write a single (default or named) REG_SZ value, creating the key path.
fn set_string_value(root: HKEY, subkey: &str, name: Option<&str>, value: &str) -> Result<()> {
    let mut hkey = HKEY::default();
    let subkey_w = HSTRING::from(subkey);
    unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
        let value_w = HSTRING::from(value);
        // Length in bytes including the trailing NUL.
        let bytes = std::slice::from_raw_parts(
            value_w.as_ptr() as *const u8,
            (value_w.len() + 1) * 2,
        );
        let name_h = name.map(HSTRING::from);
        let name_ptr = name_h
            .as_ref()
            .map(|h| PCWSTR(h.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let res = RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
        res.ok()?;
    }
    Ok(())
}

fn clsid_string() -> String {
    format!("{{{}}}", CLSID_KOTOBAX_TIP)
}

/// Step 1: register the COM in-proc server (CLSID -> DLL path).
fn register_com_server() -> Result<()> {
    let clsid = clsid_string();
    let key = format!("CLSID\\{clsid}");
    set_string_value(HKEY_CLASSES_ROOT, &key, None, DESCRIPTION)?;
    let inproc = format!("{key}\\InprocServer32");
    let path = module_path()?;
    set_string_value(HKEY_CLASSES_ROOT, &inproc, None, &path.to_string())?;
    // Apartment threading: TSF TIPs run on an STA. See MSDN "Registering a
    // Text Service".
    set_string_value(HKEY_CLASSES_ROOT, &inproc, Some("ThreadingModel"), "Apartment")?;
    Ok(())
}

/// Step 2: register the TSF language profile and category.
fn register_tsf_profile() -> Result<()> {
    let clsid: GUID = CLSID_KOTOBAX_TIP.into();
    let profile: GUID = GUID_KOTOBAX_PROFILE.into();
    unsafe {
        let profiles: ITfInputProcessorProfiles =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.Register(&clsid)?;
        let desc: Vec<u16> = DESCRIPTION.encode_utf16().collect();
        profiles.AddLanguageProfile(
            &clsid,
            LANGID_JAPANESE,
            &profile,
            &desc,
            // No icon file for Phase 1.
            &[],
            0,
        )?;

        let categories: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        // Declare ourselves a keyboard TIP.
        categories.RegisterCategory(&clsid, &GUID_TFCAT_TIP_KEYBOARD, &clsid)?;
    }
    Ok(())
}

pub fn register_server() -> Result<()> {
    register_com_server()?;
    register_tsf_profile()?;
    Ok(())
}

/// Reverse of `register_server`.
pub fn unregister_server() -> Result<()> {
    let clsid: GUID = CLSID_KOTOBAX_TIP.into();
    let profile: GUID = GUID_KOTOBAX_PROFILE.into();
    unsafe {
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = profiles.RemoveLanguageProfile(&clsid, LANGID_JAPANESE, &profile);
            let _ = profiles.Unregister(&clsid);
        }
        if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(
            &CLSID_TF_CategoryMgr,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = categories.UnregisterCategory(&clsid, &GUID_TFCAT_TIP_KEYBOARD, &clsid);
        }
    }
    // Remove CLSID registry tree.
    let key = HSTRING::from(format!("CLSID\\{}", clsid_string()));
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CLASSES_ROOT, PCWSTR(key.as_ptr()));
    }
    Ok(())
}
