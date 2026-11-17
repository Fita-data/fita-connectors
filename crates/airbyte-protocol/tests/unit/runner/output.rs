//! Output that cannot be written fails the run, whatever the command.

use std::io::{self, Write};
use std::process::ExitCode;

use airbyte_protocol::*;

use crate::support::*;

/// Fails every write, or only the flush.
struct Broken {
    on_write: bool,
}

impl Write for Broken {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.on_write {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
        } else {
            Ok(buf.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
    }
}

#[test]
fn output_that_cannot_be_written_fails_the_run() {
    let files = Files::new();
    let config = files.write("config.json", "{}");
    let catalog = files.catalog(&["users"]);
    for args in [
        vec!["spec"],
        vec!["check", "--config", &config],
        vec!["discover", "--config", &config],
        vec!["read", "--config", &config, "--catalog", &catalog],
    ] {
        for on_write in [true, false] {
            let mut out = MessageWriter::new(Broken { on_write });
            let argv = std::iter::once("fake-source").chain(args.iter().copied());
            let code = run_with(&Fake, "fake-source", "1.2.3", argv, &mut out);
            assert_eq!(code, ExitCode::FAILURE, "{args:?}, on_write: {on_write}");
        }
    }
}
