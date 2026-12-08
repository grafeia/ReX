//! Parse one TeX string and report what is wrong with it, as a compiler does.
//!
//! ```text
//! cargo run --example parse_error -- 'x = \frac{\foo}{2}'
//! ```
//!
//! The snippet goes to stderr and the same error as JSON to stdout, which is the
//! shape an editor or a front end would consume.

use std::process::ExitCode;

fn main() -> ExitCode {
    let tex = match std::env::args().nth(1) {
        Some(tex) => tex,
        None => {
            eprintln!("usage: parse_error <tex>");
            return ExitCode::FAILURE;
        }
    };
    match rex::parser::parse(&tex) {
        Ok(_) => {
            println!("ok");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{}", rex::format_error(&tex, &err));
            println!("{}", err.to_json());
            ExitCode::FAILURE
        }
    }
}
