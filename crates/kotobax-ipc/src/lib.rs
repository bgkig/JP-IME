//! KOTOBA-X IPC: protobuf message types + length-prefixed framing.
//!
//! This crate is the single source of truth for the wire protocol shared by
//! the TSF TIP DLL, the broker, and the engine. It is deliberately
//! platform-neutral so the protocol is exercised by Linux CI too.

/// Generated protobuf types (`mod kotobax` from the .proto package name).
pub mod proto {
    include!(concat!(env!("OUT_DIR"), "/kotobax.rs"));
}

pub mod frame;

pub use frame::{FrameError, FrameReader, MAX_FRAME_LEN};
pub use proto::*;

/// Wire protocol version. Bump on incompatible schema changes; the handshake
/// rejects mismatches so a stale DLL never talks to a new engine.
pub const PROTOCOL_VERSION: u32 = 1;
