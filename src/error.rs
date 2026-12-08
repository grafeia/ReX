//! Errors, each with the byte range of the input formula it is about.
//!
//! A [`ParseError`] is data, not a message that only its `Display` arm can read:
//! `kind` holds every fact about what went wrong, `span` says which bytes of the
//! input it is about. `Display` only renders those fields, and
//! [`format_error`] adds the line and column plus an underline, which needs the
//! input the error does not carry.
//!
//! Spans are byte offsets into the input formula: `start` inclusive, `end`
//! exclusive, no line or column (that is computed for display). Every parse
//! error carries one.

use std::fmt;
use std::ops::Range;

use crate::parser::symbols::Symbol;

pub type LayoutResult<T> = ::std::result::Result<T, LayoutError>;
pub type ParseResult<T> = ::std::result::Result<T, ParseError>;

// --------------
//     Spans
// --------------

/// A byte range in the input formula: `start` is inclusive, `end` exclusive.
///
/// Spans index into the string that was parsed. They are kept as a struct (not a
/// `Range<usize>`) so they serialise as `{"start":..,"end":..}`; `From` and
/// `PartialEq` go both ways, so `err.span() == 0..4` reads the same as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }

    /// The empty span at `offset`.
    pub const fn empty(offset: usize) -> Span {
        Span {
            start: offset,
            end: offset,
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    pub fn contains(&self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }
}

impl From<Range<usize>> for Span {
    fn from(range: Range<usize>) -> Span {
        Span::new(range.start, range.end)
    }
}

impl From<Span> for Range<usize> {
    fn from(span: Span) -> Range<usize> {
        span.range()
    }
}

impl PartialEq<Range<usize>> for Span {
    fn eq(&self, other: &Range<usize>) -> bool {
        self.start == other.start && self.end == other.end
    }
}

impl PartialEq<Span> for Range<usize> {
    fn eq(&self, other: &Span) -> bool {
        self.start == other.start && self.end == other.end
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

// --------------
//     Facts
// --------------
//
// Every payload a `ParseErrorKind` carries is a plain owned value, so the error
// can leave the parser (and the input) behind: it serialises to JSON, it can be
// sent to an editor, and no `Display` arm has to know a fact the struct does not.

/// A token as it appeared in the input: its text and where it is.
///
/// `text` is the input slice the token covers, so a command keeps its backslash
/// (`\frac`) and a whitespace token holds the whitespace run. It is empty for
/// the end of input, which has a zero-width span rather than text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TokenInfo {
    pub text: String,
    pub span: Span,
}

/// One token was expected and a different one was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Expected {
    /// The expected token, as it would be written in the input (`\right`, `}`).
    pub expected: String,
    pub found: TokenInfo,
}

/// A macro argument the command needs was not there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingArgument {
    /// The command that needed the argument, without its backslash (`frac`).
    pub command: String,
    /// The span of the command itself (`\frac`), not of the missing argument.
    pub command_span: Span,
    /// How many arguments were being asked for at this point.
    pub needed: usize,
    /// How many were found.
    pub got: usize,
}

/// `\begin{...}` was closed by an `\end{...}` naming a different environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MismatchedEnvironment {
    /// The environment `\begin` opened (`matrix`).
    pub opened: String,
    /// The environment `\end` closed (`pmatrix`).
    pub closed: String,
    /// The span of the whole `\begin{matrix}`.
    pub opener: Span,
}

/// Which script (`_` or `^`) was doubled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptKind {
    Sub,
    Super,
}

/// A subscript or superscript was set twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExcessScripts {
    pub script: ScriptKind,
    /// The span of the first `_` / `^`.
    pub first: Span,
    /// The span of the second one, which the error points at.
    pub second: Span,
}

/// A name the parser read from the input, with the span it occupies.
///
/// `name` is the bare name: a command without its backslash (`left`), a color
/// (`red`), an environment (`matrix`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NameInfo {
    pub name: String,
    pub span: Span,
}

impl<T: AsRef<str>> From<(T, Span)> for NameInfo {
    fn from((name, span): (T, Span)) -> NameInfo {
        NameInfo {
            name: name.as_ref().to_string(),
            span,
        }
    }
}

/// A symbol character together with the atom type it was read as.
///
/// The atom type is held as its name rather than as an [`AtomType`] so the
/// error stays plain data (it comes from `unicode_math`, which does not
/// serialise).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SymbolInfo {
    pub codepoint: char,
    pub atom_type: String,
}

impl From<Symbol> for SymbolInfo {
    fn from(sym: Symbol) -> SymbolInfo {
        SymbolInfo {
            codepoint: sym.codepoint,
            atom_type: format!("{:?}", sym.atom_type),
        }
    }
}

impl fmt::Display for SymbolInfo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "`'{}'` with atom type {}", self.codepoint, self.atom_type)
    }
}

// --------------
//     Errors
// --------------

/// What went wrong, and nothing about where: the span is on [`ParseError`].
///
/// Serialises as an internally tagged enum, `{"type": "...", ...facts}`, with
/// snake_case tag names.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParseErrorKind {
    /// `\foo` is not a command this crate knows.
    UnrecognizedCommand(NameInfo),
    /// A character with no meaning in math mode.
    UnrecognizedSymbol { symbol: char },
    /// A dimension (`1em`) that could not be parsed.
    UnrecognizedDimension,
    /// A color name that is not one of the accepted colors.
    UnrecognizedColor(NameInfo),
    /// An environment name that is not one of the accepted environments.
    UnrecognizedEnvironment(NameInfo),

    /// Something that should have been a math field was not.
    ExpectedMathField(TokenInfo),
    /// One token was expected and another was found.
    ExpectedTokenFound(Expected),
    /// A symbol that can open a `\left ... \right` group was expected.
    ExpectedOpen(SymbolInfo),
    /// A symbol that can close a `\left ... \right` group was expected.
    ExpectedClose(SymbolInfo),
    /// `\bigl` and friends: a symbol of the given atom type was expected.
    ExpectedAtomType { expected: String, found: String },
    /// A token where a symbol was expected.
    ExpectedSymbol(TokenInfo),
    /// The argument of `\vextend` should have been a symbol that can be extended.
    ExpectedOpenGroup,
    /// `\left` or `\right` was followed by something that is not a delimiter at all.
    ExpectedDelimiter { found: TokenInfo },
    /// The column specifier of an `array` (`{c|c}`) holds something else.
    ExpectedArrayColumn(TokenInfo),
    /// The optional position of an `array` (`[t]`) holds something else.
    ExpectedArrayPosition(TokenInfo),

    /// A delimiter was not followed by a symbol.
    MissingSymbolAfterDelimiter(NameInfo),
    /// An accent was not followed by a symbol.
    MissingSymbolAfterAccent(NameInfo),
    /// `\limits` / `\nolimits` did not follow an operator.
    LimitsMustFollowOperator(NameInfo),
    /// A required macro argument was not there.
    ///
    /// The error points at the token that was found where the argument should
    /// have been (`\frac x`, the `x`), or at an empty span at the end of the
    /// input when the input ended there (`\frac`); the command's own span is in
    /// `MissingArgument::command_span`, never in the error span.
    RequiredMacroArg(MissingArgument),
    /// A group was opened with `{` and never closed.
    NoClosingBracket,
    /// `\substack` did not follow a group.
    StackMustFollowGroup(NameInfo),
    /// The accent `\hat` and friends were given no argument.
    AccentMissingArg(NameInfo),
    /// A token that should have been something else.
    FailedToParse(TokenInfo),
    /// A second subscript, after the one that already is set.
    ExcessiveSubscripts(ExcessScripts),
    /// A second superscript, after the one that already is set.
    ExcessiveSuperscripts(ExcessScripts),

    /// The expression was parsed, but the input went on: a leftover `}`,
    /// `\right`, `\end` or `\cr` that nothing opened.
    TrailingToken(TokenInfo),
    /// The input ended in the middle of a construct.
    UnexpectedEnd,
    /// `\begin{...}` and `\end{...}` name different environments.
    MismatchedEnvironment(MismatchedEnvironment),
}

/// A parse error: what went wrong and which bytes of the input it is about.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub span: Span,
}

impl ParseError {
    pub fn new(kind: ParseErrorKind, span: impl Into<Span>) -> ParseError {
        ParseError {
            kind,
            span: span.into(),
        }
    }

    /// The byte range of the input this error is about.
    ///
    /// For a group that is never closed this reaches to the end of the input;
    /// an error at the end of the input is empty there.
    pub fn span(&self) -> Range<usize> {
        self.span.range()
    }

    /// This error as JSON, in the shape the type documents (see the crate README).
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("error serialisation cannot fail")
    }

    /// This error as indented JSON.
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("error serialisation cannot fail")
    }
}

/// Any error laying out a formula: a parse error from the input, or a layout or
/// font error, which has no span in the input.
///
/// Serialises as `{"parse": {...}}` or `{"layout": {...}}` (externally tagged,
/// snake_case names).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Parse(ParseError),
    Layout(LayoutError),
}

impl Error {
    /// The byte range of the input this error is about, if it is about one.
    ///
    /// `None` for layout and font errors: those are not about a place in the
    /// input formula.
    pub fn span(&self) -> Option<Range<usize>> {
        match *self {
            Error::Parse(ref err) => Some(err.span()),
            Error::Layout(_) => None,
        }
    }

    /// This error as JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("error serialisation cannot fail")
    }
}

impl From<ParseError> for Error {
    fn from(e: ParseError) -> Self {
        Error::Parse(e)
    }
}

impl From<LayoutError> for Error {
    fn from(e: LayoutError) -> Self {
        Error::Layout(e)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutError {
    Font(FontError),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FontError {
    MissingGlyphCodepoint(char),
    MissingGlyphGID(u16),
}

impl From<FontError> for LayoutError {
    fn from(e: FontError) -> Self {
        LayoutError::Font(e)
    }
}

// --------------
//     Display
// --------------

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use self::FontError::*;
        match *self {
            MissingGlyphCodepoint(cp) => write!(f, "missing glyph for codepoint'{}'", cp),
            MissingGlyphGID(gid) => write!(f, "missing glyph with gid {}", gid),
        }
    }
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            LayoutError::Font(ref e) => e.fmt(f),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Error::Parse(ref e) => e.fmt(f),
            Error::Layout(ref e) => e.fmt(f),
        }
    }
}

fn token_text(token: &TokenInfo) -> &str {
    if token.text.is_empty() {
        "end of input"
    } else {
        &token.text
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use self::ParseErrorKind::*;
        match *self {
            UnrecognizedCommand(ref cmd) => write!(f, "unrecognized command `\\{}`", cmd.name),
            UnrecognizedSymbol { symbol } => write!(f, "unrecognized symbol '{}'", symbol),
            UnrecognizedDimension => write!(f, "failed to parse a dimension"),
            UnrecognizedColor(ref color) => {
                write!(f, "unrecognized color `{}`", color.name)
            }
            UnrecognizedEnvironment(ref env) => {
                write!(f, "unrecognized environment `{}`", env.name)
            }

            ExpectedMathField(ref field) => {
                write!(f, "expected a math field, found `{}`", token_text(field))
            }
            ExpectedTokenFound(ref e) => {
                write!(f, "expected `{}`, found `{}`", e.expected, token_text(&e.found))
            }
            ExpectedOpen(ref sym) => {
                write!(f, "expected an opening delimiter after `\\left`, found {}", sym)
            }
            ExpectedClose(ref sym) => {
                write!(f, "expected a closing delimiter after `\\right`, found {}", sym)
            }
            ExpectedAtomType {
                ref expected,
                ref found,
            } => write!(f, "expected atom type {}, found {}", expected, found),
            ExpectedSymbol(ref found) => {
                write!(f, "expected a symbol, found `{}`", token_text(found))
            }
            ExpectedOpenGroup => write!(f, "expected a symbol that can be extended"),
            ExpectedDelimiter { ref found } => {
                write!(f, "expected a delimiter, found `{}`", token_text(found))
            }
            ExpectedArrayColumn(ref found) => write!(
                f,
                "expected an array column specifier (`l`, `c`, `r` or `|`), found `{}`",
                token_text(found)
            ),
            ExpectedArrayPosition(ref found) => write!(
                f,
                "expected an array position (`t` or `b`), found `{}`",
                token_text(found)
            ),

            MissingSymbolAfterDelimiter(ref cmd) => {
                write!(f, "missing a symbol after `\\{}`", cmd.name)
            }
            MissingSymbolAfterAccent(ref cmd) => {
                write!(f, "missing a symbol after the accent `\\{}`", cmd.name)
            }
            LimitsMustFollowOperator(ref cmd) => {
                write!(f, "`\\{}` must follow an operator", cmd.name)
            }
            RequiredMacroArg(ref arg) => write!(
                f,
                "`\\{}` is missing a required argument ({} of {} found)",
                arg.command, arg.got, arg.needed
            ),
            NoClosingBracket => write!(f, "failed to find a closing bracket"),
            StackMustFollowGroup(ref cmd) => {
                write!(f, "`\\{}` must follow a group", cmd.name)
            }
            AccentMissingArg(ref cmd) => {
                write!(f, "the accent `\\{}` must have an argument", cmd.name)
            }
            FailedToParse(ref token) => {
                write!(f, "failed to parse `{}`", token_text(token))
            }
            ExcessiveSubscripts(ref scripts) => write!(
                f,
                "excessive number of subscripts: a second `_` at {}",
                scripts.second
            ),
            ExcessiveSuperscripts(ref scripts) => write!(
                f,
                "excessive number of superscripts: a second `^` at {}",
                scripts.second
            ),

            TrailingToken(ref token) => {
                write!(f, "unmatched {}: nothing is open here", token.text)
            }
            UnexpectedEnd => write!(f, "the input ended in the middle of a construct"),
            MismatchedEnvironment(ref e) => write!(
                f,
                "`\\begin{{{}}}` is closed by `\\end{{{}}}`",
                e.opened, e.closed
            ),
        }
    }
}

// --------------
//     Snippets
// --------------

/// The line and column (both 1-based) of `offset` in `input`.
fn line_column(input: &str, offset: usize) -> (usize, usize) {
    let line_start = input[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = input[..line_start].matches('\n').count() + 1;
    let column = input[line_start..offset].chars().count() + 1;
    (line, column)
}

/// Move `offset` back to the previous character boundary if it is inside a
/// character, so slicing never panics on a span that was not built from chars.
fn floor_boundary(input: &str, offset: usize) -> usize {
    let mut offset = offset.min(input.len());
    while offset > 0 && !input.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Render a parse error as a snippet: the message, the line and column, the line
/// of the input it is about, and a run of `^` under the offending bytes.
///
/// ```text
/// error: unrecognized command `\foo`
///  --> 1:11
///   |
/// 1 | x = \frac{\foo}{2}
///   |           ^^^^
/// ```
///
/// Columns and carets are counted in `chars`, not bytes, so they line up for
/// non-ASCII input. A tab in the line is shown as one space, which is also how
/// it is counted, so the carets stay under the right characters. A range that
/// reaches to the end of the line simply ends there; a multi-line range is
/// underlined from its start column to the end of that first line. An empty
/// range (an error at the end of the input) gets a single `^`.
pub fn format_error(input: &str, err: &ParseError) -> String {
    let start = floor_boundary(input, err.span.start);
    let end = floor_boundary(input, err.span.end).max(start);

    let (line, column) = line_column(input, start);
    let line_start = input[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = input[line_start..]
        .find('\n')
        .map(|i| line_start + i)
        .unwrap_or(input.len());

    // A range that runs past this line is underlined to the end of the line.
    let under_end = end.min(line_end).max(start);
    let carets = input[start..under_end].chars().count().max(1);

    let number = line.to_string();
    let gutter = number.len();
    let blank = " ".repeat(gutter + 1);
    let text: String = input[line_start..line_end]
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect();

    format!(
        "error: {}\n{}--> {}:{}\n{}|\n{} | {}\n{}|{}{}",
        err.kind,
        " ".repeat(gutter),
        line,
        column,
        blank,
        number,
        text,
        blank,
        " ".repeat(column),
        "^".repeat(carets),
    )
}

// --------------
//     TESTS
// --------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn error(input: &str) -> ParseError {
        match parse(input) {
            Ok(_) => panic!("{:?} should not have parsed", input),
            Err(err) => err,
        }
    }

    #[test]
    fn unrecognized_command_span() {
        let err = error(r"\foo");
        assert_eq!(err.span(), 0..4);
        match err.kind {
            ParseErrorKind::UnrecognizedCommand(ref cmd) => {
                assert_eq!(cmd.name, "foo");
                assert_eq!(cmd.span, 0..4);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn trailing_token_span() {
        let err = error("x }");
        assert_eq!(err.span(), 2..3);
        match err.kind {
            ParseErrorKind::TrailingToken(ref token) => {
                assert_eq!(token.text, "}");
                assert_eq!(token.span, 2..3);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn no_closing_bracket_span() {
        let err = error("{x");
        assert_eq!(err.span(), 0..2);
        assert_eq!(err.kind, ParseErrorKind::NoClosingBracket);
    }

    #[test]
    fn required_argument_span_at_end_of_input() {
        let err = error(r"\frac");
        assert_eq!(err.span(), 5..5);
        match err.kind {
            ParseErrorKind::RequiredMacroArg(ref arg) => {
                assert_eq!(arg.command, "frac");
                assert_eq!(arg.command_span, 0..5);
                assert_eq!((arg.needed, arg.got), (1, 0));
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn excessive_subscript_span() {
        let err = error("x_x_x");
        assert_eq!(err.span(), 3..4);
        match err.kind {
            ParseErrorKind::ExcessiveSubscripts(ref scripts) => {
                assert_eq!(scripts.script, ScriptKind::Sub);
                assert_eq!(scripts.first, 1..2);
                assert_eq!(scripts.second, 3..4);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn limits_must_follow_operator_span() {
        let err = error(r"x\limits_1");
        assert_eq!(err.span(), 1..8);
        match err.kind {
            ParseErrorKind::LimitsMustFollowOperator(ref cmd) => {
                assert_eq!(cmd.name, "limits");
                assert_eq!(cmd.span, 1..8);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn mismatched_environment_span() {
        let input = r"\begin{matrix}\end{pmatrix}";
        let err = error(input);
        assert_eq!(err.span(), 14..input.len());
        assert_eq!(err.span(), 14..27);
        match err.kind {
            ParseErrorKind::MismatchedEnvironment(ref e) => {
                assert_eq!(e.opened, "matrix");
                assert_eq!(e.closed, "pmatrix");
                assert_eq!(e.opener, 0..14);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn unclosed_right_delimiter_span() {
        let err = error(r"\left(1\right");
        assert_eq!(err.span(), 13..13);
        assert_eq!(err.kind, ParseErrorKind::UnexpectedEnd);
    }

    #[test]
    fn unknown_environment_span() {
        let err = error(r"\begin{foo}x\end{foo}");
        assert_eq!(err.span(), 7..10);
        match err.kind {
            ParseErrorKind::UnrecognizedEnvironment(ref env) => {
                assert_eq!(env.name, "foo");
                assert_eq!(env.span, 7..10);
            }
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn unknown_environment_in_begin_end_pair() {
        // `a` is not an environment, so it fails there, not at the mismatch.
        let err = error(r"\begin{a}\end{b}");
        assert_eq!(err.span(), 7..8);
        match err.kind {
            ParseErrorKind::UnrecognizedEnvironment(ref env) => assert_eq!(env.name, "a"),
            ref other => panic!("wrong kind: {:?}", other),
        }
    }

    #[test]
    fn format_error_single_line() {
        let input = r"x = \frac{\foo}{2}";
        let err = error(input);
        assert_eq!(
            format_error(input, &err),
            "\
error: unrecognized command `\\foo`
 --> 1:11
  |
1 | x = \\frac{\\foo}{2}
  |           ^^^^"
        );
    }

    #[test]
    fn format_error_multi_line() {
        let input = "x = 1 +\n  \\foo + 2";
        let err = error(input);
        assert_eq!(err.span(), 10..14);
        assert_eq!(
            format_error(input, &err),
            "\
error: unrecognized command `\\foo`
 --> 2:3
  |
2 |   \\foo + 2
  |   ^^^^"
        );
    }

    #[test]
    fn format_error_empty_range() {
        let input = r"\frac";
        let err = error(input);
        assert_eq!(
            format_error(input, &err),
            "\
error: `\\frac` is missing a required argument (0 of 1 found)
 --> 1:6
  |
1 | \\frac
  |      ^"
        );
    }

    #[test]
    fn format_error_unicode_counts_chars() {
        let input = "α + \\foo";
        let err = error(input);
        assert_eq!(
            format_error(input, &err),
            "\
error: unrecognized command `\\foo`
 --> 1:5
  |
1 | α + \\foo
  |     ^^^^"
        );
    }

    #[test]
    fn json_unrecognized_command() {
        let value: serde_json::Value =
            serde_json::from_str(&error(r"x = \foo").to_json()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "kind": {
                    "type": "unrecognized_command",
                    "name": "foo",
                    "span": { "start": 4, "end": 8 },
                },
                "span": { "start": 4, "end": 8 },
            })
        );
    }

    #[test]
    fn json_excess_scripts() {
        let value: serde_json::Value =
            serde_json::from_str(&error("x_x_x").to_json()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "kind": {
                    "type": "excessive_subscripts",
                    "script": "sub",
                    "first": { "start": 1, "end": 2 },
                    "second": { "start": 3, "end": 4 },
                },
                "span": { "start": 3, "end": 4 },
            })
        );
    }

    #[test]
    fn json_missing_argument() {
        let value: serde_json::Value = serde_json::from_str(&error(r"\frac").to_json()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "kind": {
                    "type": "required_macro_arg",
                    "command": "frac",
                    "command_span": { "start": 0, "end": 5 },
                    "needed": 1,
                    "got": 0,
                },
                "span": { "start": 5, "end": 5 },
            })
        );
    }

    #[test]
    fn json_unit_kind() {
        let value: serde_json::Value = serde_json::from_str(&error("{x").to_json()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "kind": { "type": "no_closing_bracket" },
                "span": { "start": 0, "end": 2 },
            })
        );
    }

    #[test]
    fn json_pretty_nested_mismatched_environment() {
        let input = r"\begin{matrix}\end{pmatrix}";
        let json = error(input).to_json_pretty();
        assert!(json.starts_with("{\n  \"kind\": {"), "{}", json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "kind": {
                    "type": "mismatched_environment",
                    "opened": "matrix",
                    "closed": "pmatrix",
                    "opener": { "start": 0, "end": 14 },
                },
                "span": { "start": 14, "end": 27 },
            })
        );
    }

    #[test]
    fn json_error_is_tagged() {
        let err = error(r"\foo");
        let value: serde_json::Value =
            serde_json::from_str(&Error::from(err).to_json()).unwrap();
        assert_eq!(value["parse"]["kind"]["type"], "unrecognized_command");
        assert_eq!(value["parse"]["span"]["end"], 4);
    }

    #[test]
    fn span_is_a_range_both_ways() {
        let span = Span::new(2, 5);
        assert_eq!(span, 2..5);
        assert_eq!(Range::<usize>::from(span), 2..5);
        assert_eq!(Span::from(2..5), span);
        assert!(Span::empty(5).is_empty());
    }
}
