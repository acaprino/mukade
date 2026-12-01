//! The protobuf wire format, as far as mukade reads and writes it: varints, length-delimited
//! fields and the two fixed widths. No schema: a reader names the field numbers it needs, and every
//! other field is skipped. Groups (wire types 3 and 4, deprecated) are refused.

use anyhow::{Result, bail};

/// One field's value as the wire carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value<'a> {
    Varint(u64),
    Fixed64(u64),
    Bytes(&'a [u8]),
    Fixed32(u32),
}

/// A decoded message: its fields in wire order, repeated numbers kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Message<'a> {
    pub fields: Vec<(u32, Value<'a>)>,
}

fn varint(bytes: &[u8], at: &mut usize) -> Result<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let Some(&byte) = bytes.get(*at) else {
            bail!("protobuf: a varint runs past the end");
        };
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
    }
    bail!("protobuf: a varint longer than ten bytes")
}

fn take<'a>(bytes: &'a [u8], at: &mut usize, len: usize) -> Result<&'a [u8]> {
    let end = at
        .checked_add(len)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| anyhow::anyhow!("protobuf: a field runs past the end"))?;
    let slice = &bytes[*at..end];
    *at = end;
    Ok(slice)
}

impl<'a> Message<'a> {
    /// Decode `bytes` as one message.
    pub fn decode(bytes: &'a [u8]) -> Result<Self> {
        let mut fields = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let key = varint(bytes, &mut at)?;
            let number = u32::try_from(key >> 3)
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| anyhow::anyhow!("protobuf: field number {} is invalid", key >> 3))?;
            let value = match key & 7 {
                0 => Value::Varint(varint(bytes, &mut at)?),
                1 => Value::Fixed64(u64::from_le_bytes(
                    take(bytes, &mut at, 8)?.try_into().expect("eight bytes"),
                )),
                2 => {
                    let len = usize::try_from(varint(bytes, &mut at)?)?;
                    Value::Bytes(take(bytes, &mut at, len)?)
                }
                5 => Value::Fixed32(u32::from_le_bytes(
                    take(bytes, &mut at, 4)?.try_into().expect("four bytes"),
                )),
                other => bail!("protobuf: wire type {other} of field {number} is not read"),
            };
            fields.push((number, value));
        }
        Ok(Message { fields })
    }

    /// Every value of field `number`, in wire order.
    pub fn all(&self, number: u32) -> impl Iterator<Item = Value<'a>> + '_ {
        self.fields
            .iter()
            .filter(move |(n, _)| *n == number)
            .map(|(_, value)| *value)
    }

    /// The last value of field `number`: a singular field's last occurrence wins.
    pub fn get(&self, number: u32) -> Option<Value<'a>> {
        self.all(number).last()
    }

    pub fn varint(&self, number: u32) -> Option<u64> {
        match self.get(number)? {
            Value::Varint(n) => Some(n),
            _ => None,
        }
    }

    pub fn bytes(&self, number: u32) -> Option<&'a [u8]> {
        match self.get(number)? {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// Field `number` as UTF-8 text; `None` when absent or not text.
    pub fn string(&self, number: u32) -> Option<&'a str> {
        std::str::from_utf8(self.bytes(number)?).ok()
    }

    /// Field `number` as an embedded message; `None` when absent or not one.
    pub fn message(&self, number: u32) -> Option<Message<'a>> {
        Message::decode(self.bytes(number)?).ok()
    }

    /// Every value of field `number` that decodes as an embedded message, in wire order.
    pub fn messages(&self, number: u32) -> Vec<Message<'a>> {
        self.all(number)
            .filter_map(|value| match value {
                Value::Bytes(bytes) => Message::decode(bytes).ok(),
                _ => None,
            })
            .collect()
    }

    /// Every value of field `number` that is UTF-8 text, in wire order.
    pub fn strings(&self, number: u32) -> Vec<&'a str> {
        self.all(number)
            .filter_map(|value| match value {
                Value::Bytes(bytes) => std::str::from_utf8(bytes).ok(),
                _ => None,
            })
            .collect()
    }
}

/// A message being written, field by field.
#[derive(Debug, Default)]
pub struct Encoder {
    buf: Vec<u8>,
}

impl Encoder {
    pub fn new() -> Self {
        Self::default()
    }

    fn raw_varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.buf.push((value as u8) | 0x80);
            value >>= 7;
        }
        self.buf.push(value as u8);
    }

    fn key(&mut self, number: u32, wire: u64) {
        self.raw_varint((u64::from(number) << 3) | wire);
    }

    pub fn varint(&mut self, number: u32, value: u64) -> &mut Self {
        self.key(number, 0);
        self.raw_varint(value);
        self
    }

    pub fn fixed64(&mut self, number: u32, value: u64) -> &mut Self {
        self.key(number, 1);
        self.buf.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn bytes(&mut self, number: u32, value: &[u8]) -> &mut Self {
        self.key(number, 2);
        self.raw_varint(value.len() as u64);
        self.buf.extend_from_slice(value);
        self
    }

    pub fn string(&mut self, number: u32, value: &str) -> &mut Self {
        self.bytes(number, value.as_bytes())
    }

    pub fn fixed32(&mut self, number: u32, value: u32) -> &mut Self {
        self.key(number, 5);
        self.buf.extend_from_slice(&value.to_le_bytes());
        self
    }

    /// Field `number` as an embedded message written by `build`.
    pub fn message(&mut self, number: u32, build: impl FnOnce(&mut Encoder)) -> &mut Self {
        let mut inner = Encoder::new();
        build(&mut inner);
        self.bytes(number, &inner.finish())
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_round_trips_through_the_wire() {
        let mut encoder = Encoder::new();
        encoder
            .varint(1, 14)
            .varint(4, 300)
            .message(5, |meta| {
                meta.message(1, |time| {
                    time.varint(1, 1_789_053_255).varint(2, 245_936_849);
                });
            })
            .string(19, "héllo")
            .string(19, "second")
            .fixed64(7, u64::MAX)
            .fixed32(8, 0xdead_beef)
            .varint(536_870_911, u64::MAX);
        let bytes = encoder.finish();
        let message = Message::decode(&bytes).unwrap();
        assert_eq!(message.varint(1), Some(14));
        assert_eq!(message.varint(4), Some(300));
        let time = message.message(5).and_then(|meta| meta.message(1)).unwrap();
        assert_eq!(time.varint(1), Some(1_789_053_255));
        assert_eq!(time.varint(2), Some(245_936_849));
        assert_eq!(message.strings(19), ["héllo", "second"]);
        assert_eq!(message.string(19), Some("second"), "the last one wins");
        assert_eq!(message.get(7), Some(Value::Fixed64(u64::MAX)));
        assert_eq!(message.get(8), Some(Value::Fixed32(0xdead_beef)));
        assert_eq!(message.varint(536_870_911), Some(u64::MAX));
        assert_eq!(message.get(2), None);
        // Writing back the decoded fields gives the same bytes.
        let mut again = Encoder::new();
        for (number, value) in &message.fields {
            match *value {
                Value::Varint(n) => again.varint(*number, n),
                Value::Fixed64(n) => again.fixed64(*number, n),
                Value::Bytes(b) => again.bytes(*number, b),
                Value::Fixed32(n) => again.fixed32(*number, n),
            };
        }
        assert_eq!(again.finish(), bytes);
    }

    #[test]
    fn broken_input_is_refused_not_misread() {
        assert!(Message::decode(&[0x0a, 0x05, b'a']).is_err(), "too short");
        assert!(Message::decode(&[0x08, 0x80]).is_err(), "unfinished varint");
        assert!(Message::decode(&[0x0b]).is_err(), "a group");
        assert!(Message::decode(&[0x00, 0x01]).is_err(), "field zero");
        assert!(Message::decode(&[]).unwrap().fields.is_empty());
        // Text that is not a message stays text: the decode fails and `message` answers None.
        let mut encoder = Encoder::new();
        encoder.string(1, "\u{7}not a message");
        let bytes = encoder.finish();
        assert_eq!(Message::decode(&bytes).unwrap().message(1), None);
    }
}
