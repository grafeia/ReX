use crate::error::{ExcessScripts, MismatchedEnvironment, MissingArgument, NameInfo, ParseError,
                   ParseErrorKind, ParseResult, ScriptKind, Span};
use crate::font::{Style, style_symbol, AtomType};
use crate::lexer::{Lexer, Token};
use crate::parser::{
    nodes::{Delimited, ParseNode, Accent, Scripts},
    symbols::Symbol,
    color::RGBA
};
use crate::functions::get_command;
use crate::environments::Environment;
use crate::dimensions::*;

pub fn expression_until_opt<'a>(lex: &mut Lexer<'a>, local: Style, end: Option<Token>) -> ParseResult<Vec<ParseNode>> {
    let mut ml: Vec<ParseNode> = Vec::new();
    loop {
        // TODO: Handle INFIX operators here, once we support them.
        lex.consume_whitespace();
        if Some(lex.current) == end || lex.current.ends_expression() {
            break;
        }

        let node = alt!(command(lex, local),
                        group(lex, local),
                        symbol(lex, local),
                        implicit_group(lex, local));

        // Handle commands that may change the state of the parser
        // ie: fontstyle changes.
        if node.is_none() {
            if let Some(mut nodes) = state_change(lex, local)? {
                ml.append(&mut nodes);
                continue;
            }

            // At this point, if the current `Token` is a Command,
            // then it must be an unrecognized Command.
            if let Token::Command(cmd) = lex.current {
                let span = Span::from(lex.span());
                let name = NameInfo { name: cmd.to_string(), span };
                return Err(ParseError::new(ParseErrorKind::UnrecognizedCommand(name), span));
            }
        }

        // Post-fix operators are handled as a special case since they need
        // access to the currently processed node.
        let node = postfix(lex, local, node)?;

        // If at this point, we still haven't processed a node then we must have
        // an unrecognized symbol (perhaps from non-english, non-greek).
        // TODO: We should allow for more dialects.
        match node {
            Some(n) => ml.push(n),
            None => {
                match lex.current {
                    Token::Symbol(c) => {
                        return Err(lex.error(ParseErrorKind::UnrecognizedSymbol { symbol: c }))
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(ml)
}

pub fn expression_until<'a>(lex: &mut Lexer<'a>, local: Style, end: Token) -> ParseResult<Vec<ParseNode>> {
    expression_until_opt(lex, local, Some(end))
}

/// This function is served as an entry point to parsing input.
/// It can also be used to parse sub-expressions (or more formally known
/// as `mathlists`) which occur when parsing groups; ie: `{<expression>}`.
pub fn expression<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Vec<ParseNode>> {
    expression_until_opt(lex, local, None)
}

/// Process post-fix operators.  Post-fix operators require the previous (optional)
/// node to process.  Post-fix processing only occurs while processing expressions
/// (for example, inside a group). In particular, `\hat 2^2` will parse as
/// `\hat{2}^2` and not `\hat{2^2}`.
fn postfix<'a>(lex: &mut Lexer<'a>, local: Style, mut prev: Option<ParseNode>) -> ParseResult<Option<ParseNode>> {
    let mut superscript = None;
    let mut subscript = None;
    // Where each script was written, so a doubled one can point at both.
    let mut superscript_span: Option<Span> = None;
    let mut subscript_span: Option<Span> = None;
    loop {
        lex.consume_whitespace();
        match lex.current {
            Token::Symbol('_') => {
                let span = Span::from(lex.span());
                lex.next();
                // If we already have a subscript, bail.
                if let Some(first) = subscript_span {
                    let scripts = ExcessScripts {
                        script: ScriptKind::Sub,
                        first,
                        second: span,
                    };
                    return Err(ParseError::new(ParseErrorKind::ExcessiveSubscripts(scripts), span));
                }
                subscript_span = Some(span);
                subscript = Some(required_argument(lex, local)?);
            }
            Token::Symbol('^') => {
                let span = Span::from(lex.span());
                lex.next();
                // If we already have a superscript, bail.
                if let Some(first) = superscript_span {
                    let scripts = ExcessScripts {
                        script: ScriptKind::Super,
                        first,
                        second: span,
                    };
                    return Err(ParseError::new(ParseErrorKind::ExcessiveSuperscripts(scripts), span));
                }
                superscript_span = Some(span);
                superscript = Some(required_argument(lex, local)?);
            }
            Token::Command(cmd) if cmd == "limits" || cmd == "nolimits" => {
                let span = Span::from(lex.span());
                let name = NameInfo { name: cmd.to_string(), span };
                let limits = cmd == "limits";
                lex.next();
                let op = match prev.as_mut() {
                    Some(op) => op,
                    None => {
                        return Err(ParseError::new(
                            ParseErrorKind::LimitsMustFollowOperator(name),
                            span,
                        ))
                    }
                };
                if let AtomType::Operator(_) = op.atom_type() {
                    op.set_atom_type(AtomType::Operator(limits));
                } else {
                    return Err(ParseError::new(
                        ParseErrorKind::LimitsMustFollowOperator(name),
                        span,
                    ));
                }
            }
            _ => break,
        }
    }

    if superscript.is_some() || subscript.is_some() {
        Ok(Some(ParseNode::Scripts(Scripts {
                                       base: prev.map(|b| Box::new(b)),
                                       superscript: superscript,
                                       subscript: subscript,
                                   })))
    } else {
        Ok(prev)
    }
}

/// Theses commands may change the state of the parser.  This includes
/// font style and weight changes.
pub fn state_change<'a>(lex: &mut Lexer<'a>, style: Style) -> ParseResult<Option<Vec<ParseNode>>> {
    use crate::font::Family;
    if let Token::Command(cmd) = lex.current {
        let new_style = match cmd {
            "mathbf" => style.with_bold(),
            "mathit" => style.with_italics(),
            "mathrm" => style.with_family(Family::Roman),
            "mathscr" => style.with_family(Family::Script),
            "mathfrak" => style.with_family(Family::Fraktur),
            "mathbb" => style.with_family(Family::Blackboard),
            "mathsf" => style.with_family(Family::SansSerif),
            "mathtt" => style.with_family(Family::Monospace),
            "mathcal" => style.with_family(Family::Script),
            _ => return Ok(None),
        };

        lex.next();
        lex.cmd_span = Span::from(lex.prev_span());
        return required_argument(lex, new_style).map(Some);
    }

    Ok(None)
}

/// Parse a TeX command. These commands define the "primitive" commands for our
/// typesetting system.  It tires to include a large portion of the TeX primitives,
/// along with the most useful primitives you find from amsmath and LaTeX.
/// This function can error while parsing macro arguments.
pub fn command<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Option<ParseNode>> {
    if let Token::Command(cmd) = lex.current {
        match get_command(cmd) {
            Some(ref cmd) => {
                lex.next();
                // The arguments are parsed by the command's own body, so record
                // which command they belong to before descending.
                lex.cmd_span = Span::from(lex.prev_span());
                cmd.parse(lex, local).map(Some)
            }
            None => Ok(None),
        }
    } else {
        Ok(None)
    }
}

/// Parse the delimiter that follows `\left` or `\right`.
///
/// `open` says which of the two it is: an opening delimiter, or a closing one.
/// The span of the error is the token that should have been the delimiter, or,
/// when the input ends there, an empty span at the end of the input.
fn delimiter<'a>(lex: &mut Lexer<'a>, local: Style, open: bool) -> ParseResult<Symbol> {
    // Where the thing that should have been a delimiter starts, for the errors.
    let start = lex.token_info();
    let node = match symbol(lex, local)? {
        Some(node) => node,
        None if lex.current == Token::EOF => {
            return Err(ParseError::new(ParseErrorKind::UnexpectedEnd, lex.span()))
        }
        None => {
            let span = start.span;
            return Err(ParseError::new(ParseErrorKind::ExpectedSymbol(start), span));
        }
    };
    // `symbol` consumed the token, so this is where it was.
    let span = Span::from(lex.prev_span());

    match node {
        ParseNode::Symbol(sym) => {
            let is_delimiter = sym.atom_type == AtomType::Fence
                || sym.codepoint == '.'
                || if open {
                    sym.atom_type == AtomType::Open
                } else {
                    sym.atom_type == AtomType::Close
                };

            if is_delimiter {
                Ok(sym)
            } else if open {
                Err(ParseError::new(ParseErrorKind::ExpectedOpen(sym.into()), span))
            } else {
                Err(ParseError::new(ParseErrorKind::ExpectedClose(sym.into()), span))
            }
        }
        // An accent or a group is not a delimiter, however it parsed.
        _ => {
            let span = start.span;
            Err(ParseError::new(ParseErrorKind::ExpectedDelimiter { found: start }, span))
        }
    }
}

/// Parse an implicit group.  For example `\left ... \right` is an implicit group.
/// This is one point where we will deviate from TeX a little bit.  We won't
/// characterize every command that will start a new implicit group
/// (for instance, `\frac`).
pub fn implicit_group<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Option<ParseNode>> {
    let token = lex.current;

    if token == Token::Command("left") {
        lex.next();
        let left = delimiter(lex, local, true)?;

        let inner = expression(lex, local)?;
        lex.expect_command("right")?;
        lex.next();
        let right = delimiter(lex, local, false)?;

        Ok(Some(delimited!(left, right, inner)))
    } else if token == Token::Command("begin") {
        let begin_span = Span::from(lex.span());
        lex.next();
        lex.cmd_span = begin_span;
        let env = required_group_with(lex, local, environment_name)?;
        let opener = Span::new(begin_span.start, Span::from(lex.prev_span()).end);
        let node = env.parse(lex, local)?;
        // Environment parsers are required to quit parsing on `\end`.
        // The current token should be this `\end`.
        let end_span = Span::from(lex.span()).start;
        lex.next();
        let end = required_group_with(lex, local, environment_name)?;
        let closer = Span::new(end_span, Span::from(lex.prev_span()).end);
        if env != end {
            let mismatch = MismatchedEnvironment {
                opened: env.name().to_string(),
                closed: end.name().to_string(),
                opener,
            };
            return Err(ParseError::new(
                ParseErrorKind::MismatchedEnvironment(mismatch),
                closer,
            ));
        }

        Ok(Some(node))
    } else {
        Ok(None)
    }
}

/// Parse a group.  Which is defined by `{<expression>}`.
/// This function will return `Ok(None)` if it does not find a `{`,
/// and will `Err` if it finds a `{` with no terminating `}`, or if
/// there is a syntax error from within `<expression>`.
pub fn group<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Option<ParseNode>> {
    if lex.current == Token::Symbol('{') {
        let open = lex.span().start;
        lex.next();
        let inner = expression(lex, local)?;
        if lex.current != Token::Symbol('}') {
            // Everything from the `{` on is unterminated: underline all of it.
            return Err(ParseError::new(
                ParseErrorKind::NoClosingBracket,
                Span::new(open, lex.input.len()),
            ));
        }
        lex.next();
        Ok(Some(ParseNode::Group(inner)))
    } else {
        Ok(None)
    }
}

/// Parse a symbol.  Symbols can be found from a TeX command (like `\infty`)
/// or from a character input.
///
/// Note: there are some `char` inputs that don't work here.  For instance,
/// `{` will not be recognized here and will therefore ParseResult in an `None`.
/// In particular a group should be parsed before a `symbol`.
pub fn symbol<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Option<ParseNode>> {
    match lex.current {
        Token::Command(cs) => {
            if let Some(sym) = Symbol::from_name(cs) {
                lex.next();
                match sym.atom_type {
                    AtomType::Accent | AtomType::Over | AtomType::Under => {
                        let nucleus = required_argument(lex, local)?;
                        Ok(Some(accent!(sym, nucleus)))
                    }
                    _ => {
                        Ok(Some(symbol!(style_symbol(sym.codepoint, local), sym.atom_type)))
                    }
                }
            } else {
                Ok(None)
            }
        }
        Token::Symbol(c) => {
            match codepoint_atom_type(c) {
                None => Ok(None),
                Some(sym) => {
                    lex.next();
                    Ok(Some(symbol!(style_symbol(c, local), sym)))
                }
            }
        }
        _ => Ok(None),
    }
}

/// This method expects to parse a single macro argument.
/// A macro argument will consume a single token, unless the next token starts a group
/// `{<expression>}`. In which case, a `required_argument` will strip the surrounding
/// `{` `}`.  Provided that a custom parser is required, use `require_argument_with`.
///
/// If there is no argument, the error points at the token that was there instead,
/// or at an empty range at the end of the input when the input ended there; the
/// command it belonged to is the one whose body is being parsed (`lex.cmd_span`).
pub fn required_argument<'a>(lex: &mut Lexer<'a>, local: Style) -> ParseResult<Vec<ParseNode>> {
    lex.consume_whitespace();
    let opt_node = alt!(group(lex, local), command(lex, local), symbol(lex, local));

    match opt_node {
        Some(ParseNode::Group(inner)) => Ok(inner),
        Some(node) => Ok(vec![node]),
        _ => {
            // Check for a state change perhaps, otherwise we don't know.
            match state_change(lex, local)? {
                Some(nodes) => Ok(nodes),
                _ => {
                    let missing = MissingArgument {
                        command: lex.cmd_name().to_string(),
                        command_span: lex.cmd_span,
                        needed: 1,
                        got: 0,
                    };
                    Err(lex.error(ParseErrorKind::RequiredMacroArg(missing)))
                }
            }
        }
    }
}

/// This method is similar to `required_argument`, but instead uses a custom parser.
/// For instance, `\color{#012345}{<expression>}` uses a custom parser to parse
/// the color token `#012345`.
pub fn required_argument_with<'a, F, O>(lex: &mut Lexer<'a>, local: Style, f: F) -> ParseResult<O>
    where F: FnOnce(&mut Lexer<'a>, Style) -> ParseResult<O>
{
    lex.consume_whitespace();
    if lex.current == Token::Symbol('{') {
        lex.next();
        lex.consume_whitespace();
        let parsed = f(lex, local)?;
        lex.consume_whitespace();
        lex.expect_symbol('}')?;
        lex.next();
        Ok(parsed)
    } else {
        f(lex, local)
    }
}

pub fn required_group_with<'a, F, O>(lex: &mut Lexer<'a>, local: Style, f: F) -> ParseResult<O>
    where F: FnOnce(&mut Lexer<'a>, Style) -> ParseResult<O>
{
    lex.consume_whitespace();
    if lex.current == Token::Symbol('{') {
        lex.next();
        lex.consume_whitespace();
        let parsed = f(lex, local)?;
        lex.consume_whitespace();
        lex.expect_symbol('}')?;
        lex.next();
        Ok(parsed)
    } else {
        let missing = MissingArgument {
            command: lex.cmd_name().to_string(),
            command_span: lex.cmd_span,
            needed: 1,
            got: 0,
        };
        Err(lex.error(ParseErrorKind::RequiredMacroArg(missing)))
    }
}

pub fn optional_argument_with<'a, F, O>(lex: &mut Lexer<'a>, local: Style, f: F) -> ParseResult<Option<O>>
    where F: for<'l> FnOnce(&'l mut Lexer<'a>, Style) -> ParseResult<Option<O>>
{
    lex.consume_whitespace();
    if lex.current == Token::Symbol('[') {
        lex.next();
        lex.consume_whitespace();
        let parsed = f(lex, local)?;
        lex.consume_whitespace();
        lex.expect_symbol(']')?;
        lex.next();
        Ok(parsed)
    } else {
        Ok(None)
    }
}

/// This method expects that the current token has a given atom type.  This method
/// will frist strip all whitespaces first before inspecting the current token.
/// This function will Err if the expected symbol doesn't have the given type,
/// otherwise it will return `Ok`.
///
/// This function _will_ advance the lexer.
pub fn expect_type<'a>(lex: &mut Lexer<'a>, local: Style, expected: AtomType) -> ParseResult<Symbol> {
    lex.consume_whitespace();
    if let Some(ParseNode::Symbol(sym)) = symbol(lex, local)? {
        // The symbol was consumed, so this is where it was.
        let span = lex.prev_span();
        if sym.atom_type == expected {
            Ok(sym)
        } else {
            let kind = ParseErrorKind::ExpectedAtomType {
                expected: format!("{:?}", expected),
                found: format!("{:?}", sym.atom_type),
            };
            Err(ParseError::new(kind, span))
        }
    } else {
        Err(lex.error(ParseErrorKind::ExpectedSymbol(lex.token_info())))
    }
}

pub fn dimension<'a>(_: &mut Lexer<'a>, _: Style) -> ParseResult<Unit> {
    unimplemented!()
}

/// Match a valid color token. Valid color tokens are:
///  - Ascii name for css color (ie: `red`).
///  - #RRGGBB (ie: `#ff0000` for red)
///  - #RRGGBBAA (ie: `#00000000` for transparent)
///  - `transparent`

// TODO: implement parsing for other formats.
pub fn color<'a>(lex: &mut Lexer<'a>, _: Style) -> ParseResult<RGBA> {
    let (color_str, span) = lex.alphanumeric();
    let span = Span::from(span);
    RGBA::from_name(color_str).ok_or_else(|| {
        let name = NameInfo {
            name: color_str.to_string(),
            span,
        };
        ParseError::new(ParseErrorKind::UnrecognizedColor(name), span)
    })
}

pub fn environment_name<'a>(lex: &mut Lexer<'a>, _: Style) -> ParseResult<Environment> {
    let (name, span) = lex.alphanumeric();
    let span = Span::from(span);
    Environment::try_from_str(name).ok_or_else(|| {
        let info = NameInfo {
            name: name.to_string(),
            span,
        };
        ParseError::new(ParseErrorKind::UnrecognizedEnvironment(info), span)
    })
}

/// This function is the API entry point for parsing tex.
pub fn parse(input: &str) -> ParseResult<Vec<ParseNode>> {
    let mut lexer = Lexer::new(input);
    let local = Style::new();
    let nodes = expression(&mut lexer, local)?;
    if lexer.current != Token::EOF {
        // `}` / `\right` / `\end` / `\cr` that nothing opened.
        let token = lexer.token_info();
        return Err(ParseError::new(
            ParseErrorKind::TrailingToken(token),
            lexer.span(),
        ));
    }

    Ok(nodes)
}

/// Helper function for determining an atomtype based on a given codepoint.
/// This is primarily used for characters while processing, so may give false
/// negatives when used for other things.
fn codepoint_atom_type(codepoint: char) -> Option<AtomType> {
    Some(match codepoint {
             'a' ..= 'z' | 'A' ..= 'Z' | '0' ..= '9' | 'Α' ..= 'Ω' | 'α' ..= 'ω' => AtomType::Alpha,
             '*' | '+' | '-' => AtomType::Binary,
             '[' | '(' => AtomType::Open,
             ']' | ')' | '?' | '!' => AtomType::Close,
             '=' | '<' | '>' | ':' => AtomType::Relation,
             ',' | ';' => AtomType::Punctuation,
             '|' => AtomType::Fence,
             '/' | '@' | '.' | '"' => AtomType::Alpha,
             _ => return None,
         })
}

// --------------
//     TESTS
// --------------

#[cfg(test)]
mod tests {
    use crate::parser::engine::parse;

    #[test]
    fn fractions() {
        let mut errs: Vec<String> = Vec::new();
        should_pass!(errs, parse, [r"\frac\alpha\beta", r"\frac\int2"]);
        should_fail!(errs, parse, [r"\frac \left(1 + 2\right) 3"]);
        should_equate!(errs,
                       parse,
                       [(r"\frac12", r"\frac{1}{2}"),
                        (r"\frac \sqrt2 3", r"\frac{\sqrt2}{3}"),
                        (r"\frac \frac 1 2 3", r"\frac{\frac12}{3}"),
                        (r"\frac 1 \sqrt2", r"\frac{1}{\sqrt2}")]);
        display_errors!(errs);
    }

    #[test]
    fn radicals() {
        let mut errs: Vec<String> = Vec::new();
        // TODO: Add optional paramaters for radicals
        should_pass!(errs,
                     parse,
                     [r"\sqrt{x}",
                      r"\sqrt2",
                      r"\sqrt\alpha",
                      r"1^\sqrt2",
                      r"\alpha_\sqrt{1+2}",
                      r"\sqrt\sqrt2"]);
        should_fail!(errs, parse, [r"\sqrt", r"\sqrt_2", r"\sqrt^2"]);
        should_equate!(errs, parse, [(r"\sqrt2", r"\sqrt{2}")]);
        should_differ!(errs, parse, [(r"\sqrt2_3", r"\sqrt{2_3}")]);
        display_errors!(errs);
    }

    #[test]
    fn scripts() {
        let mut errs: Vec<String> = Vec::new();
        should_pass!(errs,
                     parse,
                     [r"1_2^3",
                      r"_1",
                      r"^\alpha",
                      r"_2^\alpha",
                      r"1_\frac12",
                      r"2^\alpha",
                      r"x_{1+2}",
                      r"x^{2+3}",
                      r"x^{1+2}_{2+3}",
                      r"a^{b^c}",
                      r"{a^b}^c",
                      r"a_{b^c}",
                      r"{a_b}^c",
                      r"a^{b_c}",
                      r"{a^b}_c",
                      r"a_{b_c}",
                      r"{a_b}_c"]);
        should_fail!(errs,
                     parse,
                     [r"1_", r"1^", r"x_x_x", r"x^x_x^x", r"x^x^x", r"x_x^x_x"]);
        should_equate!(errs,
                       parse,
                       [(r"x_\alpha^\beta", r"x^\beta_\alpha"), (r"_2^3", r"^3_2")]);
        display_errors!(errs);
    }

    #[test]
    fn delimited() {
        let mut errs: Vec<String> = Vec::new();
        should_pass!(errs,
                     parse,
                     [r"\left(\right)",
                      r"\left.\right)",
                      r"\left(\right.",
                      r"\left\vert\right)",
                      r"\left(\right\vert"]);
        should_fail!(errs,
                     parse,
                     [r"\left1\right)",
                      r"\left.\right1",
                      r"\left",
                      r"\left.{1 \right."]);
        display_errors!(errs);
    }
}
