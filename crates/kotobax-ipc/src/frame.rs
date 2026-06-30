//! Length-prefixed framing for the KOTOBA-X IPC.
//!
//! Frame layout on the wire:
//! ```text
//! +---------------------------+----------------------------+
//! | u32 length (LE)           | protobuf payload (length B) |
//! +---------------------------+----------------------------+
//! ```
//!
//! Rationale:
//!   * A fixed 4-byte little-endian prefix is the simplest reliable framing
//!     over a byte stream (Named Pipe message-mode is unreliable across all
//!     Windows versions, so we frame ourselves over byte-mode).
//!   * `MAX_FRAME_LEN` guards against a corrupted/hostile peer allocating
//!     unbounded memory. The hot path stays < 4 KiB; we allow up to 16 MiB for
//!     bulk meta-command payloads (e.g. __要約 of a long selection).

use bytes::{Buf, BufMut, BytesMut};
use prost::Message;

/// Maximum accepted frame size (16 MiB). Anything larger is treated as a
/// protocol violation and aborts the connection.
pub const MAX_FRAME_LEN: usize = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("frame length {0} exceeds maximum {MAX_FRAME_LEN}")]
    TooLarge(usize),
    #[error("protobuf decode error: {0}")]
    Decode(#[from] prost::DecodeError),
    #[error("protobuf encode error: {0}")]
    Encode(#[from] prost::EncodeError),
}

/// Encode a protobuf message into a length-prefixed frame, appending to `dst`.
pub fn encode<M: Message>(msg: &M, dst: &mut BytesMut) -> Result<(), FrameError> {
    let len = msg.encoded_len();
    if len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(len));
    }
    dst.reserve(4 + len);
    dst.put_u32_le(len as u32);
    msg.encode(dst)?;
    Ok(())
}

/// Encode a message into a freshly allocated `Vec<u8>` (convenience for tests
/// and one-shot writes).
pub fn encode_to_vec<M: Message>(msg: &M) -> Result<Vec<u8>, FrameError> {
    let mut buf = BytesMut::new();
    encode(msg, &mut buf)?;
    Ok(buf.to_vec())
}

/// Incremental frame decoder driven by a growing buffer. Feed bytes as they
/// arrive from the pipe and pull out complete messages.
#[derive(Default)]
pub struct FrameReader {
    buf: BytesMut,
}

impl FrameReader {
    pub fn new() -> Self {
        Self { buf: BytesMut::new() }
    }

    /// Append freshly read bytes from the transport.
    pub fn feed(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// Try to decode the next complete frame. Returns `Ok(None)` when more
    /// bytes are needed. On a length-prefix that exceeds `MAX_FRAME_LEN` the
    /// caller should drop the connection.
    pub fn next_frame<M: Message + Default>(&mut self) -> Result<Option<M>, FrameError> {
        if self.buf.len() < 4 {
            return Ok(None);
        }
        // Peek length without consuming.
        let len = u32::from_le_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        if len > MAX_FRAME_LEN {
            return Err(FrameError::TooLarge(len));
        }
        if self.buf.len() < 4 + len {
            return Ok(None); // wait for more bytes
        }
        self.buf.advance(4);
        let payload = self.buf.split_to(len);
        let msg = M::decode(payload)?;
        Ok(Some(msg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{envelope::Body, request::Kind, ConvertRequest, Envelope, Request};

    fn sample_envelope() -> Envelope {
        Envelope {
            request_id: 42,
            session: 7,
            body: Some(Body::Request(Request {
                kind: Some(Kind::Convert(ConvertRequest {
                    reading: "きょうはいいてんき".to_string(),
                    context: None,
                    max_candidates: 9,
                    keybind: 0,
                })),
            })),
        }
    }

    #[test]
    fn roundtrip_single_frame() {
        let env = sample_envelope();
        let bytes = encode_to_vec(&env).unwrap();
        let mut reader = FrameReader::new();
        reader.feed(&bytes);
        let got: Envelope = reader.next_frame().unwrap().expect("one frame");
        assert_eq!(got.request_id, 42);
        assert_eq!(got.session, 7);
    }

    #[test]
    fn partial_then_complete() {
        let env = sample_envelope();
        let bytes = encode_to_vec(&env).unwrap();
        let mut reader = FrameReader::new();
        // Feed all but the last byte: should yield nothing yet.
        reader.feed(&bytes[..bytes.len() - 1]);
        assert!(reader.next_frame::<Envelope>().unwrap().is_none());
        // Feed the final byte: now a full frame appears.
        reader.feed(&bytes[bytes.len() - 1..]);
        assert!(reader.next_frame::<Envelope>().unwrap().is_some());
    }

    #[test]
    fn two_frames_back_to_back() {
        let env = sample_envelope();
        let mut wire = encode_to_vec(&env).unwrap();
        wire.extend(encode_to_vec(&env).unwrap());
        let mut reader = FrameReader::new();
        reader.feed(&wire);
        assert!(reader.next_frame::<Envelope>().unwrap().is_some());
        assert!(reader.next_frame::<Envelope>().unwrap().is_some());
        assert!(reader.next_frame::<Envelope>().unwrap().is_none());
    }

    #[test]
    fn oversized_length_rejected() {
        let mut reader = FrameReader::new();
        // Craft a length prefix beyond MAX_FRAME_LEN.
        reader.feed(&u32::to_le_bytes((MAX_FRAME_LEN as u32) + 1));
        match reader.next_frame::<Envelope>() {
            Err(FrameError::TooLarge(_)) => {}
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }
}
