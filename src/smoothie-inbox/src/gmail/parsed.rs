use std::mem;
use std::ops::Deref;

use mail_parser::{Message, MessageParser, PartType};

pub(super) struct Parsed<'raw>(Message<'raw>);

impl<'raw> Parsed<'raw> {
    pub(super) fn of(raw: &'raw [u8]) -> Option<Self> {
        MessageParser::default().parse(raw).map(Self)
    }
}

impl<'raw> Deref for Parsed<'raw> {
    type Target = Message<'raw>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for Parsed<'_> {
    fn drop(&mut self) {
        let mut parts = mem::take(&mut self.0.parts);
        while let Some(part) = parts.pop() {
            if let PartType::Message(mut forwarded) = part.body {
                parts.append(&mut forwarded.parts);
            }
        }
    }
}
