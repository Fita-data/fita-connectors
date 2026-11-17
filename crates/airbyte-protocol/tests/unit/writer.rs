//! `MessageWriter`: one JSON object per line.

use airbyte_protocol::*;

#[test]
fn writes_one_line_per_message() {
    let mut writer = MessageWriter::new(Vec::new());
    writer
        .write(&AirbyteMessage::log(LogLevel::Info, "a\nb"))
        .unwrap();
    writer
        .write(&AirbyteMessage::connection_succeeded())
        .unwrap();
    let out = String::from_utf8(writer.into_inner()).unwrap();
    assert_eq!(out.lines().count(), 2);
    assert!(out.ends_with('\n'));
}
