//! Overwriting a secret's bytes before they are given back.

/// Overwrites bytes with zeros, so that what the file held does not stay behind in memory
/// that is about to be given back.
pub(crate) fn wipe(bytes: &mut [u8]) {
    bytes.fill(0);
    // Nobody reads these bytes again, so a compiler could decide that the zeros need not be
    // written at all. `black_box` tells it to assume that someone does read them. The
    // standard library promises no more than its best effort here.
    std::hint::black_box(bytes);
}

/// Overwrites a text's bytes with zeros and leaves it empty.
pub(crate) fn wipe_string(text: &mut String) {
    wipe(&mut std::mem::take(text).into_bytes());
}

/// Bytes that may hold a secret: overwritten with zeros when they are dropped, wherever that
/// happens, a channel that nobody reads among the places.
pub struct Wiped(pub Vec<u8>);

impl Drop for Wiped {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::{wipe, wipe_string};

    #[test]
    fn wipe_zeroes_every_byte() {
        let mut bytes = b"Bearer secret".to_vec();
        wipe(&mut bytes);
        assert_eq!(bytes, vec![0; 13]);
    }

    #[test]
    fn a_wiped_text_is_left_empty() {
        let mut text = "secret".to_string();
        wipe_string(&mut text);
        assert_eq!(text, "");
    }
}
