//! Quazal's remote method calls, in their pre-NEX form, and their data types.

/// A cursor over untrusted data: every read can fail.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn bytes(&mut self, length: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(length)?;
        self.0 = tail;
        Some(head)
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(2)?.try_into().ok()?))
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    /// Length (including the terminating NUL), then the characters.
    pub fn string(&mut self) -> Option<String> {
        let length = usize::from(self.u16()?);
        let bytes = self.bytes(length)?;
        let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    /// A 32-bit length, then that many bytes.
    pub fn buffer(&mut self) -> Option<&'a [u8]> {
        let length = self.u32()?.try_into().ok()?;
        self.bytes(length)
    }
}

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn u8(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }

    pub fn u16(self, value: u16) -> Self {
        self.bytes(&value.to_le_bytes())
    }

    pub fn u32(mut self, value: u32) -> Self {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn bytes(mut self, value: &[u8]) -> Self {
        self.0.extend_from_slice(value);
        self
    }

    pub fn string(mut self, value: &str) -> Self {
        let length = value.len() as u16 + 1;
        self.0.extend_from_slice(&length.to_le_bytes());
        self.bytes(value.as_bytes()).u8(0)
    }

    pub fn buffer(self, value: &[u8]) -> Self {
        self.u32(value.len() as u32).bytes(value)
    }
}

#[derive(Debug)]
pub struct Request {
    pub protocol: u8,
    pub call: u32,
    pub method: u32,
    pub parameters: Vec<u8>,
}

impl Request {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut reader = Reader(data);
        let mut body = Reader(reader.buffer()?);
        let protocol = body.u8()?;
        if protocol & 0x80 == 0 {
            return None;
        }
        Some(Request {
            protocol: protocol & 0x7f,
            call: body.u32()?,
            method: body.u32()?,
            parameters: body.0.to_vec(),
        })
    }

    /// The message for a call of our own, in the form `parse` reads.
    pub fn encode(&self) -> Vec<u8> {
        let body = Writer::default()
            .u8(self.protocol | 0x80)
            .u32(self.call)
            .u32(self.method)
            .bytes(&self.parameters);
        Writer::default().buffer(&body.0).0
    }

    pub fn success(&self, data: &[u8]) -> Vec<u8> {
        let body = Writer::default()
            .u8(self.protocol)
            .u8(1)
            .u32(self.call)
            .u32(self.method | 0x8000)
            .bytes(data);
        Writer::default().buffer(&body.0).0
    }

    pub fn error(&self, code: u32) -> Vec<u8> {
        let body = Writer::default()
            .u8(self.protocol)
            .u8(0)
            .u32(code)
            .u32(self.call);
        Writer::default().buffer(&body.0).0
    }
}
