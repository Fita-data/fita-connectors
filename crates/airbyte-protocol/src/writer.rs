//! Writes messages to the output, one JSON object per line.

use std::io::{self, BufWriter, Stdout, Write};

use crate::AirbyteMessage;

/// Writes messages as JSON, one per line.
pub struct MessageWriter<W: Write> {
    out: W,
}

impl MessageWriter<BufWriter<Stdout>> {
    /// A buffered writer on stdout. Call [`MessageWriter::flush`] before exiting.
    pub fn stdout() -> Self {
        Self::new(BufWriter::new(io::stdout()))
    }
}

impl<W: Write> MessageWriter<W> {
    pub fn new(out: W) -> Self {
        Self { out }
    }

    pub fn write(&mut self, message: &AirbyteMessage) -> io::Result<()> {
        serde_json::to_writer(&mut self.out, message)?;
        self.out.write_all(b"\n")
    }

    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }

    pub fn into_inner(self) -> W {
        self.out
    }
}
