//! A DNS server that says that every name is this device, so that phones open the setup page.

/// The largest answer. Longer questions get none.
pub const MAX_ANSWER: usize = 512;

const HEADER: usize = 12;
/// A pointer to the name in the question, type A, class IN, not to be remembered, and 4 bytes.
const RECORD: [u8; 12] = [0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 0, 0, 4];

/// Writes the answer to a DNS question, and returns its length. `None` if it is not a question.
pub fn answer(question: &[u8], address: [u8; 4], answer: &mut [u8; MAX_ANSWER]) -> Option<usize> {
    let (header, rest) = question.split_at_checked(HEADER)?;
    // One question, and not an answer.
    if header.get(2)? & 0x80 != 0 || header.get(4..6)? != [0, 1] {
        return None;
    }
    let mut end = 0_usize;
    loop {
        let label = usize::from(*rest.get(end)?);
        end = end.checked_add(1)?;
        match label {
            0 => break,
            1..=63 => end = end.checked_add(label)?,
            _ => return None,
        }
    }
    let kind = rest.get(end..end.checked_add(4)?)?;
    let asked = rest.get(..end.checked_add(4)?)?;
    // Only addresses of version 4. For the rest, the name exists but has nothing.
    let has_address = kind == [0, 1, 0, 1];

    let flags = [0x84 | (header.get(2)? & 1), 0x80];
    let counts = [0, 1, 0, u8::from(has_address), 0, 0, 0, 0];
    let record: &[u8] = if has_address { &RECORD } else { &[] };
    let address: &[u8] = if has_address { &address } else { &[] };
    let mut length = 0_usize;
    for part in [header.get(..2)?, &flags, &counts, asked, record, address] {
        let next = length.checked_add(part.len())?;
        answer.get_mut(length..next)?.copy_from_slice(part);
        length = next;
    }
    Some(length)
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use super::{MAX_ANSWER, answer};
    use alloc::vec::Vec;

    const NAME: &[u8] = b"\x07example\x03com\0";

    fn ask(kind: u8) -> Option<Vec<u8>> {
        let mut question = b"\xab\xcd\x01\0\0\x01\0\0\0\0\0\0".to_vec();
        question.extend_from_slice(NAME);
        question.extend_from_slice(&[0, kind, 0, 1]);
        let mut buffer = [0; MAX_ANSWER];
        let length = answer(&question, [192, 168, 0, 1], &mut buffer)?;
        buffer.get(..length).map(<[u8]>::to_vec)
    }

    #[test]
    fn every_name_is_this_device() {
        let mut expected = b"\xab\xcd\x85\x80\0\x01\0\x01\0\0\0\0".to_vec();
        expected.extend_from_slice(NAME);
        expected.extend_from_slice(b"\0\x01\0\x01\xc0\x0c\0\x01\0\x01\0\0\0\0\0\x04\xc0\xa8\0\x01");
        assert_eq!(ask(1), Some(expected));
    }

    #[test]
    fn has_no_address_of_version_6() {
        let answer = ask(28).unwrap_or_default();
        assert_eq!(answer.get(6..8), Some([0, 0].as_slice()));
    }

    #[test]
    fn ignores_what_is_not_a_question() {
        let mut buffer = [0; MAX_ANSWER];
        let mut try_with = |bytes: &[u8]| answer(bytes, [0; 4], &mut buffer);
        assert_eq!(try_with(b""), None);
        assert_eq!(try_with(b"\0\0\x01\0\0\x01\0\0\0\0\0\0"), None);
        assert_eq!(
            try_with(b"\0\0\x81\0\0\x01\0\0\0\0\0\0\0\0\x01\0\x01"),
            None
        );
        assert_eq!(try_with(b"\0\0\x01\0\0\x01\0\0\0\0\0\0\x3fabc"), None);
        assert_eq!(
            try_with(b"\0\0\x01\0\0\x01\0\0\0\0\0\0\xc0\x0c\0\x01\0\x01"),
            None
        );
    }
}
