use std::fmt;
use std::ops::Range;

use crate::dimensions::Unit;
use crate::error::{Expected, NameInfo, ParseError, ParseErrorKind, ParseResult, Span, TokenInfo};
use crate::parser::color::RGBA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token<'a> {
    Command(&'a str),
    Symbol(char),
    WhiteSpace,
    EOF,
}

impl<'a> Token<'a> {
    #[cfg_attr(rustfmt, rustfmt_skip)]
    pub fn ends_expression(self) -> bool {
        match self {
            Token::EOF
            | Token::Symbol('}')
            | Token::Command("right")
            | Token::Command(r"\")
            | Token::Command(r"end")
            | Token::Command(r"cr") => true,
            _ => false,
        }
    }

    /// The token as it would be written in the input: `\frac`, `x`, ` `, and
    /// the empty string for the end of input.
    pub fn text(self) -> String {
        match self {
            Token::Command(name) => format!("\\{}", name),
            Token::Symbol(c) => c.to_string(),
            Token::WhiteSpace => " ".to_string(),
            Token::EOF => String::new(),
        }
    }
}

/// The lexer: the input, the token it is on, and where that token is.
///
/// Every token carries its byte range (`span()` for `current`, `prev_span()`
/// for the one before it), whitespace excluded, so the parser can say exactly
/// which bytes an error is about. `ControlSequence` spans include the
/// backslash: the span of `\frac` is all four bytes, not just the name.
#[derive(Clone, Copy, Debug)]
pub struct Lexer<'a> {
    pub input: &'a str,

    /// The position of where _next_ token to be lexed begins.
    pub pos: usize,

    /// The position of where `self.current` begins.
    pub prev_pos: usize,

    /// The token currently being processed.
    pub current: Token<'a>,

    /// The byte range of `current`.
    current_span: Span,

    /// The byte range of the token before `current`.
    previous: Span,

    /// The span of the command whose body is being parsed (`\frac` while its
    /// arguments are read), set by `parser::engine::command` and the other
    /// places that consume a command that takes arguments.
    ///
    /// A parse body reads it into a local before parsing any argument, so that
    /// a nested command cannot overwrite a span it still needs.
    pub cmd_span: Span,
}

impl<'a> Lexer<'a> {
    /// Create a new lexer, whose current token is the first token
    /// to be processed.
    pub fn new(input: &'a str) -> Lexer<'a> {
        let mut lex = Lexer {
            input: input,
            pos: 0,
            prev_pos: 0,
            current: Token::EOF,
            current_span: Span::empty(0),
            previous: Span::empty(0),
            cmd_span: Span::empty(0),
        };

        lex.next();
        lex
    }

    /// Advanced to the next token to be processed, and return it.
    /// This will also modify `Lexer.current`.
    pub fn next(&mut self) -> Token<'a> {
        self.previous = self.current_span;
        self.prev_pos = self.pos;

        let (token, end) = match self.next_char() {
            Some(c) if c.is_whitespace() => {
                self.advance_while_whitespace();
                (Token::WhiteSpace, self.pos)
            }
            Some('\\') => self.control_sequence(),
            Some(c) => (Token::Symbol(c), self.pos),
            None => (Token::EOF, self.pos),
        };

        self.current = token;
        // The end of input is an empty span at the end of the input, so an error
        // about it prints a caret past the last character instead of under one.
        self.current_span = if token == Token::EOF {
            Span::empty(self.input.len())
        } else {
            Span::new(self.prev_pos, end)
        };

        debug!("{:?} at {}", self.current, self.current_span);
        self.current
    }

    /// The byte range of `current`, whitespace excluded.
    ///
    /// A whitespace token spans its whitespace run, the end of input an empty
    /// range at the end of the input.
    pub fn span(&self) -> Range<usize> {
        self.current_span.range()
    }

    /// The byte range of the token before `current`.
    pub fn prev_span(&self) -> Range<usize> {
        self.previous.range()
    }

    /// `current` as data: its text and its span.
    pub fn token_info(&self) -> TokenInfo {
        TokenInfo {
            text: self.text(self.current_span).to_string(),
            span: self.current_span,
        }
    }

    /// The token before `current` as data.
    pub fn prev_token_info(&self) -> TokenInfo {
        TokenInfo {
            text: self.text(self.previous).to_string(),
            span: self.previous,
        }
    }

    /// An error of this kind about the current token.
    pub fn error(&self, kind: ParseErrorKind) -> ParseError {
        ParseError::new(kind, self.current_span)
    }

    fn text(&self, span: Span) -> &'a str {
        let start = span.start.min(self.input.len());
        let end = span.end.min(self.input.len()).max(start);
        &self.input[start..end]
    }

    /// The name of the command in `cmd_span`, without the leading backslash.
    pub fn cmd_name(&self) -> &'a str {
        if self.cmd_span.is_empty() || self.cmd_span.start >= self.input.len() {
            ""
        } else {
            &self.input[self.cmd_span.start + 1..self.cmd_span.end]
        }
    }

    /// The command in `cmd_span`: its name and the span of the whole `\cmd`.
    pub fn cmd_info(&self) -> NameInfo {
        NameInfo {
            name: self.cmd_name().to_string(),
            span: self.cmd_span,
        }
    }

    /// Check that the current token is `expected`. The error carries both
    /// tokens and the span of the one that was found.
    pub fn expect(&self, expected: Token<'a>) -> ParseResult<()> {
        if self.current == expected {
            Ok(())
        } else {
            Err(self.error(ParseErrorKind::ExpectedTokenFound(Expected {
                expected: expected.text(),
                found: self.token_info(),
            })))
        }
    }

    pub fn expect_command(&self, expected: &str) -> ParseResult<()> {
        match self.current {
            Token::Command(name) if name == expected => Ok(()),
            _ => Err(self.error(ParseErrorKind::ExpectedTokenFound(Expected {
                expected: format!("\\{}", expected),
                found: self.token_info(),
            }))),
        }
    }

    pub fn expect_symbol(&self, expected: char) -> ParseResult<()> {
        if self.current == Token::Symbol(expected) {
            Ok(())
        } else {
            Err(self.error(ParseErrorKind::ExpectedTokenFound(Expected {
                expected: expected.to_string(),
                found: self.token_info(),
            })))
        }
    }

    pub fn expect_whitespace(&self) -> ParseResult<()> {
        self.expect(Token::WhiteSpace)
    }

    pub fn expect_eof(&self) -> ParseResult<()> {
        self.expect(Token::EOF)
    }

    /// If the current token being processed from the lexer
    /// is a `WhiteSpace` then continue to call `.next()`
    /// until `lex.current` is the first non-whitespace token.
    /// This method is indepotent, so that calling this method
    /// twice has no effect.
    pub fn consume_whitespace(&mut self) {
        if self.current != Token::WhiteSpace {
            return;
        }
        self.advance_while_whitespace();
        self.next();
    }

    /// This method is the same as [consume_whitespace],
    /// except that it does not process the next token.
    fn advance_while_whitespace(&mut self) {
        while let Some(c) = self.current_char() {
            if !c.is_whitespace() {
                break;
            }
            self.pos += c.len_utf8();
        }
    }

    /// Lex a control sequence.  This method assumes that
    /// `self.pos` points to the first character after `\`.
    /// The cursor will advance through the control sequence
    /// name, and consume all whitespace proceeding.  Returns
    /// the token along with the position just past the name,
    /// so the token's span keeps the backslash but not the
    /// whitespace that follows it.
    fn control_sequence(&mut self) -> (Token<'a>, usize) {
        let start = self.pos;

        // The first character is special in that a non-alphabetic
        // character is valid, but will terminate the lex.
        let end = match self.next_char() {
            None => return (Token::EOF, self.pos),
            Some(c) if !c.is_alphabetic() => self.pos,
            _ => {
                // Otherwise Proceed until the first non alphabetic.
                while let Some(c) = self.current_char() {
                    if !c.is_alphabetic() {
                        break;
                    }
                    self.pos += c.len_utf8();
                }
                self.pos
            }
        };

        // Consume all whitespace proceeding a control sequence
        self.advance_while_whitespace();
        (Token::Command(&self.input[start..end]), end)
    }

    /// This method will parse a dimension.  It assumes
    /// that the lexer is currently pointed to the first valid
    /// character in a dimension.  So it may be necessary to
    /// consume_whitespace() prior to using this method.
    pub fn dimension(&mut self) -> ParseResult<Option<Unit>> {
        // utter crap, rewrite.
        unimplemented!()
    }

    /// Expect to find an {<inner>}, and return <inner> along with the span of
    /// the whole `{<inner>}`. An unclosed group fails with `NoClosingBracket`,
    /// spanning from the `{` to the end of the input.
    pub fn group(&mut self) -> ParseResult<(&'a str, Range<usize>)> {
        self.consume_whitespace();
        let open = self.current_span.start;
        self.expect_symbol('{')?;

        let start = self.pos;
        let end = match self.input[self.pos..].find('}') {
            Some(pos) => start + pos,
            None => {
                return Err(ParseError::new(
                    ParseErrorKind::NoClosingBracket,
                    Span::new(open, self.input.len()),
                ))
            }
        };

        // Place cursor immediately after }
        self.pos = end + 1;
        self.next();
        Ok((&self.input[start..end], open..end + 1))
    }

    /// Match a segment of alphanumeric characters.  This method will
    /// return an empty string if there are no alphanumeric characters, and
    /// always the byte range it consumed.
    pub fn alphanumeric(&mut self) -> (&'a str, Range<usize>) {
        // This method expects that the next "Token" is a sequence of
        // alphanumerics.  Since `current_char` points at the first
        // non-parsed token, we must check the current Token to proceed.
        let start = match self.current {
            Token::Symbol(c) if c.is_alphanumeric() => self.prev_pos,
            _ => return ("", self.current_span.start..self.current_span.start),
        };

        while let Some(c) = self.current_char() {
            if !c.is_alphanumeric() {
                break;
            }
            self.pos += c.len_utf8()
        }
        let end = self.pos;
        let result = &self.input[start..end];
        self.next();
        (result, start..end)
    }

    // Match a valid Color.  A color is defined as either:
    //   1. Alphabetic name for a valid CSS color.
    //   2. #RRGGBB (that is a # followed by 6 digits)
    //   3. #RRGGBBAA (that is a # followed by 8 digits)

    pub fn color(&mut self) -> ParseResult<RGBA> {
        unimplemented!()
    }

    fn next_char(&mut self) -> Option<char> {
        match self.current_char() {
            None => None,
            Some(c) => {
                self.pos += c.len_utf8();
                Some(c)
            }
        }
    }

    fn current_char(&mut self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }
}

impl<'a> fmt::Display for Token<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Token::Command(cmd) => write!(f, r#""\{}""#, cmd),
            Token::Symbol(c) => write!(f, r"'{}'", c),
            Token::WhiteSpace => write!(f, r"' '"),
            Token::EOF => write!(f, "EOF"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::error::ParseErrorKind;
    use crate::lexer::{Lexer, Token};

    #[test]
    fn lex_tokens() {
        macro_rules! assert_eq_token_stream {
            ($left:expr, $right:expr) => {{
                let mut left  = Lexer::new($left);
                let mut right = Lexer::new($right);

                loop {
                    let l_tok = left.next();
                    let r_tok = right.next();

                    assert_eq!(l_tok, r_tok);
                    if l_tok == Token::EOF {
                        break
                    }
                }
            }}
        }

        assert_eq_token_stream!(r"\cs1", r"\cs 1");
        assert_eq_token_stream!(r"\cs1", r"\cs    1");
        assert_eq_token_stream!(r"\cs?", "\\cs\n\n\t?");
        assert_eq_token_stream!(r"\test\test", r"\test   \test");
        assert_eq_token_stream!(r"1     +       2", r"1 + 2");
        assert_eq_token_stream!(r"123\", "123");
    }

    #[test]
    fn lex_group() {
        macro_rules! assert_group {
            ($input:expr, $result:expr, $span:expr) => {
                let mut l = Lexer::new($input);
                assert_eq!(l.group(), Ok(($result, $span)));
                assert!(!(l.current == Token::Symbol('}')));
            }
        }

        assert_group!("{1}", "1", 0..3);
        assert_group!("   {  abc } ", "  abc ", 3..11);
        assert_group!("{}", "", 0..2);

        // This doesn't seem correct:
        // assert_group!("{{}}", Ok("{"));
    }

    #[test]
    fn lex_group_without_closing_bracket() {
        let mut lex = Lexer::new("{x");
        match lex.group() {
            Err(err) => {
                assert_eq!(err.span(), 0..2);
                assert_eq!(err.kind, ParseErrorKind::NoClosingBracket);
            }
            other => panic!("expected an error, got {:?}", other),
        }
    }

    #[test]
    fn lex_alphanumeric() {
        macro_rules! assert_alphanumeric {
            ($input:expr, $result:expr, $span:expr) => {
                let mut lex = Lexer::new($input);
                assert_eq!(lex.alphanumeric(), ($result, $span));
            }
        }

        // Ends on EOF
        assert_alphanumeric!("abc", "abc", 0..3);
        assert_alphanumeric!("", "", 0..0);

        // Ends on Whitespace
        assert_alphanumeric!("123 ", "123", 0..3);
        assert_alphanumeric!(" 123", "", 0..0);

        // End on Command
        assert_alphanumeric!(r"\pi2", "", 0..0);
        assert_alphanumeric!(r"2\alpha", "2", 0..1);

        // End on non-alphanumeric
        assert_alphanumeric!("{abc}", "", 0..0);
        assert_alphanumeric!("abc!", "abc", 0..3);
    }

    #[test]
    fn lex_spans() {
        // `\frac` spans the backslash and the name, not the whitespace after it.
        let mut lex = Lexer::new(r"\frac {1}{2}");
        assert_eq!(lex.current, Token::Command("frac"));
        assert_eq!(lex.span(), 0..5);
        assert_eq!(lex.token_info().text, r"\frac");

        lex.next();
        assert_eq!(lex.current, Token::Symbol('{'));
        assert_eq!(lex.span(), 6..7);
        assert_eq!(lex.prev_span(), 0..5);

        lex.next();
        assert_eq!(lex.current, Token::Symbol('1'));
        assert_eq!(lex.span(), 7..8);
        assert_eq!(lex.prev_span(), 6..7);

        // A whitespace token spans its whole run.
        let mut lex = Lexer::new("x  ");
        assert_eq!(lex.span(), 0..1);
        lex.next();
        assert_eq!(lex.current, Token::WhiteSpace);
        assert_eq!(lex.span(), 1..3);
        assert_eq!(lex.token_info().text, "  ");

        // The end of input is an empty span at the end of the input.
        lex.next();
        assert_eq!(lex.current, Token::EOF);
        assert_eq!(lex.span(), 3..3);
        assert_eq!(lex.token_info().text, "");
    }
}
