#[macro_use]
extern crate serde_derive;

#[macro_use]
extern crate log;

#[macro_use]
mod macros;

pub mod environments;
pub mod error;
pub mod dimensions;
pub mod layout;
pub mod lexer;
pub mod parser;
pub mod render;

pub mod font;
mod functions;

pub use render::*;

// The error types and the snippet renderer live in `error`; they are re-exported
// here so a caller can name them without the module path.
pub use crate::error::{format_error, Error, ExcessScripts, Expected, FontError, LayoutError,
                       MissingArgument, MismatchedEnvironment, NameInfo, ParseError,
                       ParseErrorKind, ScriptKind, Span, SymbolInfo, TokenInfo};
