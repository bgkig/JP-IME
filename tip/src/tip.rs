//! The KOTOBA-X text service COM object.
//!
//! Phase 1 implements `ITfTextInputProcessorEx`: TSF calls `ActivateEx` when
//! our IME becomes active in a thread and `Deactivate` when it goes away. We
//! register the key-event sink so that, from Phase 2, keystrokes flow into the
//! composition / conversion pipeline. For the "Hello IME" milestone the sink
//! converts a single key into the hiragana "あ" to prove the end-to-end path.
//!
//! References:
//!   * ITfTextInputProcessorEx::ActivateEx:
//!     https://learn.microsoft.com/windows/win32/api/msctf/nf-msctf-itftextinputprocessorex-activateex
//!   * ITfKeyEventSink:
//!     https://learn.microsoft.com/windows/win32/api/msctf/nn-msctf-itfkeyeventsink
//!   * ITfThreadMgr / ITfThreadMgrEx:
//!     https://learn.microsoft.com/windows/win32/api/msctf/nn-msctf-itfthreadmgr

#![cfg(windows)]

use std::cell::RefCell;
use std::sync::atomic::Ordering;

use windows::core::{implement, AgileReference, Result};
use windows::Win32::Foundation::{BOOL, FALSE, TRUE, WPARAM};
use windows::Win32::UI::TextServices::{
    ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfTextInputProcessor,
    ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl, ITfTextInputProcessor_Impl,
    ITfThreadMgr,
};

use crate::factory::OBJECT_COUNT;

/// Per-activation state held while the TIP is active in a thread.
struct ActiveState {
    thread_mgr: AgileReference<ITfThreadMgr>,
    client_id: u32,
}

/// The COM object Windows instantiates as our IME. `#[implement]` generates the
/// vtable plumbing; we implement the two TSF processor interfaces by hand.
#[implement(ITfTextInputProcessorEx, ITfTextInputProcessor, ITfKeyEventSink)]
pub struct KotobaxTextService {
    state: RefCell<Option<ActiveState>>,
}

/// Alias used by the class factory: the COM interface produced from the object.
pub type ITfTextInputProcessorEx_holder = ITfTextInputProcessorEx;

impl KotobaxTextService {
    pub fn new() -> Self {
        OBJECT_COUNT.fetch_add(1, Ordering::SeqCst);
        KotobaxTextService { state: RefCell::new(None) }
    }
}

impl Drop for KotobaxTextService {
    fn drop(&mut self) {
        OBJECT_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
}

// --- ITfTextInputProcessor (base) ------------------------------------------

impl ITfTextInputProcessor_Impl for KotobaxTextService_Impl {
    fn Activate(&self, ptim: windows::core::Ref<'_, ITfThreadMgr>, tid: u32) -> Result<()> {
        // Delegate to the Ex variant with no extra flags.
        self.ActivateEx(ptim, tid, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        // Unadvise the key sink and drop our thread-manager reference.
        if let Some(active) = self.state.borrow_mut().take() {
            if let Ok(tm) = active.thread_mgr.resolve() {
                if let Ok(keystroke_mgr) = tm.cast::<ITfKeystrokeMgr>() {
                    // Best-effort unadvise; ignore errors during teardown.
                    let _ = unsafe { keystroke_mgr.UnadviseKeyEventSink(active.client_id) };
                }
            }
        }
        Ok(())
    }
}

// --- ITfTextInputProcessorEx ------------------------------------------------

impl ITfTextInputProcessorEx_Impl for KotobaxTextService_Impl {
    fn ActivateEx(
        &self,
        ptim: windows::core::Ref<'_, ITfThreadMgr>,
        tid: u32,
        _dwflags: u32,
    ) -> Result<()> {
        let thread_mgr = ptim.ok()?;
        // Register our key-event sink so we receive keystrokes.
        let keystroke_mgr: ITfKeystrokeMgr = thread_mgr.cast()?;
        // SAFETY: we pass our own object as the sink interface.
        let this: ITfKeyEventSink = self.cast()?;
        unsafe {
            keystroke_mgr.AdviseKeyEventSink(tid, &this, TRUE)?;
        }
        *self.state.borrow_mut() = Some(ActiveState {
            thread_mgr: AgileReference::new(&thread_mgr.clone())?,
            client_id: tid,
        });
        tracing::info!(tid, "KOTOBA-X TIP activated");
        Ok(())
    }
}

// --- ITfKeyEventSink (Hello-IME keystroke handling) -------------------------

impl ITfKeyEventSink_Impl for KotobaxTextService_Impl {
    fn OnSetFocus(&self, _fforeground: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(
        &self,
        _pic: windows::core::Ref<'_, windows::Win32::UI::TextServices::ITfContext>,
        wparam: WPARAM,
        _lparam: windows::Win32::Foundation::LPARAM,
    ) -> Result<BOOL> {
        // Phase 1: we claim alphabetic keys (VK 'A'..'Z') so we can echo "あ".
        Ok(is_handled_key(wparam))
    }

    fn OnKeyDown(
        &self,
        _pic: windows::core::Ref<'_, windows::Win32::UI::TextServices::ITfContext>,
        wparam: WPARAM,
        _lparam: windows::Win32::Foundation::LPARAM,
    ) -> Result<BOOL> {
        // Phase 1 milestone: a handled key triggers insertion of "あ" via an
        // edit session. The edit-session implementation that performs the
        // actual ITfInsertAtSelection lands together with the composition
        // manager in Phase 2; here we acknowledge handling so the host does not
        // also process the key.
        if is_handled_key(wparam).as_bool() {
            tracing::debug!(vk = wparam.0, "KOTOBA-X would insert あ (Phase 2 edit session)");
            return Ok(TRUE);
        }
        Ok(FALSE)
    }

    fn OnTestKeyUp(
        &self,
        _pic: windows::core::Ref<'_, windows::Win32::UI::TextServices::ITfContext>,
        _wparam: WPARAM,
        _lparam: windows::Win32::Foundation::LPARAM,
    ) -> Result<BOOL> {
        Ok(FALSE)
    }

    fn OnKeyUp(
        &self,
        _pic: windows::core::Ref<'_, windows::Win32::UI::TextServices::ITfContext>,
        _wparam: WPARAM,
        _lparam: windows::Win32::Foundation::LPARAM,
    ) -> Result<BOOL> {
        Ok(FALSE)
    }

    fn OnPreservedKey(
        &self,
        _pic: windows::core::Ref<'_, windows::Win32::UI::TextServices::ITfContext>,
        _rguid: *const windows::core::GUID,
    ) -> Result<BOOL> {
        Ok(FALSE)
    }
}

/// True for keys the Phase-1 IME handles (alphabetic VK codes 0x41..=0x5A).
fn is_handled_key(wparam: WPARAM) -> BOOL {
    let vk = wparam.0 as u32;
    if (0x41..=0x5A).contains(&vk) {
        TRUE
    } else {
        FALSE
    }
}
