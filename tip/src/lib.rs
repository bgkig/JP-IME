//! KOTOBA-X Text Services Framework (TSF) Text Input Processor (TIP).
//!
//! This crate compiles to `kotobax_tip.dll`, an in-process COM server that
//! Windows loads into every text-input host (Win32, UWP, Electron, Office,
//! terminals, Chromium). It implements `ITfTextInputProcessorEx` and the event
//! sinks required for a modern IME.
//!
//! Phase 1 scope ("Hello IME"): the COM/DLL plumbing and TSF *registration*
//! that make Windows recognize KOTOBA-X as an input method, plus the GUIDs and
//! the class-factory skeleton. The keystroke -> "あ" insertion path is wired in
//! `tip.rs` (Windows-only) and exercised end-to-end starting in Phase 2 once
//! the edit-session machinery is complete.
//!
//! Why Rust for the TIP (trade-off): TSF is a COM API normally consumed from
//! C++. We choose Rust + the `windows` crate to get memory safety across the
//! long-lived COM object graph (use-after-free / double-free in a TIP crashes
//! every app that loaded it). `panic = "abort"` (workspace profile) guarantees
//! we never unwind across the COM boundary.
//!
//! References:
//!   * TSF overview: https://learn.microsoft.com/windows/win32/tsf/text-services-framework
//!   * ITfTextInputProcessorEx: https://learn.microsoft.com/windows/win32/api/msctf/nn-msctf-itftextinputprocessorex
//!   * Registering a TIP: https://learn.microsoft.com/windows/win32/tsf/registering-a-text-service
//!   * In-proc COM server exports: https://learn.microsoft.com/windows/win32/com/dllgetclassobject

// The whole functional implementation is Windows-only. On other targets we
// expose only the platform-neutral identifiers so the crate still type-checks
// in CI (e.g. `cargo check` on Linux) and the GUID constants can be unit-tested.

pub mod guids;

#[cfg(windows)]
mod tip;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod factory;

#[cfg(windows)]
pub use factory::{DllCanUnloadNow, DllGetClassObject, DllRegisterServer, DllUnregisterServer};

#[cfg(test)]
mod tests {
    use super::guids;

    #[test]
    fn clsid_is_stable_and_nonzero() {
        // The CLSID is the public identity of the IME; it must never be the nil
        // GUID and must match the value registered by the installer.
        assert_ne!(guids::CLSID_KOTOBAX_TIP, guids::GUID::zeroed());
        assert_eq!(
            guids::CLSID_KOTOBAX_TIP.to_string(),
            "7B5D9A10-4C2E-4F6B-9A3D-2E1F0C8B7A60"
        );
    }

    #[test]
    fn profile_guid_distinct_from_clsid() {
        assert_ne!(guids::CLSID_KOTOBAX_TIP, guids::GUID_KOTOBAX_PROFILE);
    }
}
