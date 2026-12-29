//! Reading the command line of a program that may have no terminal.

use clap::Parser;

/// Starts logging and reads the command line. Ends the program for `--help` and mistakes.
#[must_use]
pub fn parse_arguments<T: Parser>(title: &str) -> T {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    T::try_parse().unwrap_or_else(|e| {
        if !has_output() {
            show_message(title, &e.to_string());
        }
        e.exit()
    })
}

pub(crate) fn show_message(title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .show();
}

/// Whether anyone can see what this program prints.
fn has_output() -> bool {
    use std::os::windows::io::AsRawHandle as _;
    !std::io::stderr().as_raw_handle().is_null()
}
