//! Length-prefixed gRPC / gRPC-Web framing.

/// Encode a single gRPC / gRPC-Web length-prefixed frame.
/// Layout: `1 byte flags | 4 byte big-endian length | message bytes`.
pub fn encode_grpc_frame(message: &[u8], compressed: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + message.len());
    out.push(if compressed { 1 } else { 0 });
    let len = message.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(message);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcFrame {
    pub compressed: bool,
    pub message: Vec<u8>,
}

/// Decode concatenated gRPC frames from a buffer. Stops at the first incomplete frame.
pub fn decode_grpc_frames(buffer: &[u8]) -> Result<Vec<GrpcFrame>, String> {
    let mut frames = Vec::new();
    let mut offset = 0usize;
    while offset + 5 <= buffer.len() {
        let flags = buffer[offset];
        let len = u32::from_be_bytes([
            buffer[offset + 1],
            buffer[offset + 2],
            buffer[offset + 3],
            buffer[offset + 4],
        ]) as usize;
        offset += 5;
        if offset + len > buffer.len() {
            return Err(format!(
                "incomplete gRPC frame: need {len} bytes, have {}",
                buffer.len() - offset
            ));
        }
        frames.push(GrpcFrame {
            compressed: flags & 1 == 1,
            message: buffer[offset..offset + len].to_vec(),
        });
        offset += len;
    }
    if offset != buffer.len() {
        return Err(format!(
            "trailing {} byte(s) after gRPC frames",
            buffer.len() - offset
        ));
    }
    Ok(frames)
}

