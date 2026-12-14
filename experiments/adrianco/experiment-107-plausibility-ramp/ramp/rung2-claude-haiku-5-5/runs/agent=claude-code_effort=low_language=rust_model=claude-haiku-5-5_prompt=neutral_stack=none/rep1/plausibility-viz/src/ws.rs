//! WebSocket server side (RFC 6455): opening handshake and unmasked text frames.

use crate::{base64, sha1};

pub const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// `Sec-WebSocket-Accept` for a client `Sec-WebSocket-Key`.
pub fn accept_key(client_key: &str) -> String {
    let mut s = client_key.trim().to_string();
    s.push_str(GUID);
    base64::encode(&sha1::sha1(s.as_bytes()))
}

/// The full `101 Switching Protocols` response for a client key.
pub fn handshake_response(client_key: &str) -> String {
    format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\r\n",
        accept_key(client_key)
    )
}

/// A single final, unmasked text frame (server to client frames are never masked).
pub fn text_frame(payload: &[u8]) -> Vec<u8> {
    encode_frame(0x1, payload)
}

/// A close frame with no status code.
pub fn close_frame() -> Vec<u8> {
    encode_frame(0x8, &[])
}

fn encode_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 10);
    out.push(0x80 | opcode);
    let len = payload.len();
    if len < 126 {
        out.push(len as u8);
    } else if len <= u16::MAX as usize {
        out.push(126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_example_accept_key() {
        assert_eq!(
            accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn handshake_response_contains_accept() {
        let r = handshake_response("dGhlIHNhbXBsZSBub25jZQ==");
        assert!(r.starts_with("HTTP/1.1 101 "));
        assert!(r.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"));
        assert!(r.ends_with("\r\n\r\n"));
    }

    #[test]
    fn short_text_frame() {
        assert_eq!(text_frame(b"hi"), vec![0x81, 0x02, b'h', b'i']);
    }

    #[test]
    fn empty_and_boundary_lengths() {
        assert_eq!(text_frame(b""), vec![0x81, 0x00]);
        let p125 = vec![b'x'; 125];
        let f = text_frame(&p125);
        assert_eq!(&f[..2], &[0x81, 125]);
        assert_eq!(f.len(), 2 + 125);
    }

    #[test]
    fn medium_text_frame() {
        let p126 = vec![b'x'; 126];
        let f = text_frame(&p126);
        assert_eq!(&f[..4], &[0x81, 126, 0x00, 126]);
        assert_eq!(f.len(), 4 + 126);

        let p65535 = vec![b'x'; 65535];
        let f = text_frame(&p65535);
        assert_eq!(&f[..4], &[0x81, 126, 0xFF, 0xFF]);
    }

    #[test]
    fn large_text_frame_uses_64bit_length() {
        let p = vec![b'y'; 65536];
        let f = text_frame(&p);
        assert_eq!(f[0], 0x81);
        assert_eq!(f[1], 127);
        assert_eq!(&f[2..10], &65536u64.to_be_bytes());
        assert_eq!(f.len(), 10 + 65536);
    }

    #[test]
    fn close_frame_bytes() {
        assert_eq!(close_frame(), vec![0x88, 0x00]);
    }
}
