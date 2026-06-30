//! Stable identifiers (GUIDs) for the KOTOBA-X TIP.
//!
//! These constants are the *contract* between the DLL, the installer, and
//! Windows' TSF registry. They must never change once shipped, or existing
//! installs break. They are defined here in a platform-neutral way so they can
//! be unit-tested in CI and reused by the installer manifest generator.
//!
//! GUID generation: produced once with `uuidgen`-equivalent and frozen.
//!   * CLSID_KOTOBAX_TIP        — COM class id of the TIP object.
//!   * GUID_KOTOBAX_PROFILE     — TSF language profile id.
//!   * GUID_KOTOBAX_DISPLAY_ATTR_INPUT / _CONVERTED — display attribute ids for
//!     the composition (underline) and converted (live-convert) text.

/// Minimal, platform-neutral GUID mirror of Windows' `GUID` layout so the same
/// constants compile and test on Linux CI. On Windows we provide `From`/`Into`
/// conversions to `windows_core::GUID` in `guids_windows.rs`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl GUID {
    pub const fn from_values(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        GUID { data1, data2, data3, data4 }
    }

    pub const fn zeroed() -> Self {
        GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] }
    }
}

impl core::fmt::Display for GUID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

impl core::fmt::Debug for GUID {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{{{self}}}")
    }
}

// {7B5D9A10-4C2E-4F6B-9A3D-2E1F0C8B7A60}
pub const CLSID_KOTOBAX_TIP: GUID =
    GUID::from_values(0x7B5D9A10, 0x4C2E, 0x4F6B, [0x9A, 0x3D, 0x2E, 0x1F, 0x0C, 0x8B, 0x7A, 0x60]);

// {1F2A3B4C-5D6E-7F80-91A2-B3C4D5E6F708}
pub const GUID_KOTOBAX_PROFILE: GUID =
    GUID::from_values(0x1F2A3B4C, 0x5D6E, 0x7F80, [0x91, 0xA2, 0xB3, 0xC4, 0xD5, 0xE6, 0xF7, 0x08]);

// {2A3B4C5D-6E7F-8091-A2B3-C4D5E6F70819} — input (composition) display attr.
pub const GUID_KOTOBAX_DISPLAY_ATTR_INPUT: GUID =
    GUID::from_values(0x2A3B4C5D, 0x6E7F, 0x8091, [0xA2, 0xB3, 0xC4, 0xD5, 0xE6, 0xF7, 0x08, 0x19]);

// {3B4C5D6E-7F80-91A2-B3C4-D5E6F708192A} — converted (live-convert) display attr.
pub const GUID_KOTOBAX_DISPLAY_ATTR_CONVERTED: GUID =
    GUID::from_values(0x3B4C5D6E, 0x7F80, 0x91A2, [0xB3, 0xC4, 0xD5, 0xE6, 0xF7, 0x08, 0x19, 0x2A]);

/// TSF text-service profile language id (LANGID for Japanese: 0x0411).
pub const LANGID_JAPANESE: u16 = 0x0411;

#[cfg(windows)]
impl From<GUID> for windows_core::GUID {
    fn from(g: GUID) -> Self {
        windows_core::GUID::from_values(g.data1, g.data2, g.data3, g.data4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_formats_canonical() {
        assert_eq!(
            GUID_KOTOBAX_PROFILE.to_string(),
            "1F2A3B4C-5D6E-7F80-91A2-B3C4D5E6F708"
        );
    }

    #[test]
    fn all_ids_distinct() {
        let ids = [
            CLSID_KOTOBAX_TIP,
            GUID_KOTOBAX_PROFILE,
            GUID_KOTOBAX_DISPLAY_ATTR_INPUT,
            GUID_KOTOBAX_DISPLAY_ATTR_CONVERTED,
        ];
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                assert_ne!(ids[i], ids[j], "GUIDs {i} and {j} collide");
            }
        }
    }
}
