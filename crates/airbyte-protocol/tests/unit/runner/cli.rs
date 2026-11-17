//! The command line: invalid arguments, `--version` and `--help`.

use std::process::ExitCode;

use crate::support::*;

#[test]
fn invalid_arguments_exit_with_2_and_write_no_message() {
    for args in [
        vec![],
        vec!["bogus"],
        vec!["check"],
        vec!["read", "--config", "c.json"],
        vec!["spec", "--unknown"],
    ] {
        let (code, messages) = run_source(&Fake, &args);
        assert_eq!(code, ExitCode::from(2), "{args:?}");
        assert!(messages.is_empty(), "{args:?}");
    }
}

#[test]
fn version_and_help_succeed_without_messages() {
    for args in [["--version"], ["--help"]] {
        let (code, messages) = run_source(&Fake, &args);
        assert_eq!(code, ExitCode::SUCCESS, "{args:?}");
        assert!(messages.is_empty(), "{args:?}");
    }
}
