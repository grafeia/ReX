#![allow(non_upper_case_globals)]
extern crate rex;

use rex::font::FontContext;
use rex::render::Renderer;

mod common;
use common::debug_render::Equation;
use common::html_diff;

static STYLE_HTML: &str = "tests/out/style.html";
static STYLE_BINCODE: &str = "tests/data/style.bincode";

const LATIN_LOWER: &'static str = "abcdefghijklmnopqrstuvwxyz";
const LATIN_UPPER: &'static str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGIT: &'static str = "1234567890";
const OTHER: &'static str = "\\nabla\\partial";
const GREEK_LOWER: &'static str = "\\alpha\\beta\\gamma\\delta\\epsilon\\varepsilon\\zeta\
     \\zeta\\eta\\theta\\vartheta\\iota\\kappa\\lambda\\mu\\nu\
     \\xi\\phi\\rho\\varrho\\sigma\\tau\\upsilon\\phi\\varphi\\chi\\psi\\omega";
const GREEK_UPPER: &'static str = "\\Alpha\\Beta\\Gamma\\Delta\\Epsilon\\Zeta\\Eta\\Theta\\Iota\\Kappa\
     \\Lambda\\Mu\\Nu\\Pi\\Rho\\Sigma\\Tau\\Upsilon\\Phi\\Chi\\Psi\\Omega";

static CONTENTS: &[&'static str] = &[LATIN_LOWER,
                                     LATIN_UPPER,
                                     DIGIT,
                                     OTHER,
                                     GREEK_LOWER,
                                     GREEK_UPPER];
static WEIGHTS: &[&'static str] = &[r"", r"\mathit{", r"\mathbf{"];
static STYLES: &[&'static str] = &[r"",
                                   r"\mathrm{",
                                   r"\mathscr{",
                                   r"\mathfrak{",
                                   r"\mathsf{",
                                   r"\mathbb{",
                                   r"\mathtt{"];

fn tex_style(weight: &str, style: &str, content: &str) -> String {
    // Calculate worst case size
    let size = weight.len() + style.len() + content.len() + 4;
    let mut result = String::with_capacity(size);

    if weight != "" {
        result += weight;
    }

    if style != "" {
        result += style;
    }

    result += content;

    if weight != "" {
        result += "}";
    }

    if style != "" {
        result += "}";
    }

    result
}

fn render_styles(ctx: &FontContext) -> Vec<Equation> {
    // The number of combinations for:
    //  - Upto one weight and upto one sytyle.
    //  - Two weights and upto one style.
    let size = (WEIGHTS.len() + 1) * STYLES.len() * CONTENTS.len();
    let mut vec: Vec<Equation> = Vec::with_capacity(size);
    let renderer = Renderer::new();

    for weight in WEIGHTS {
        for style in STYLES {
            for content in CONTENTS {
                let tex = tex_style(weight, style, content);
                // Some combinations have no letter in Unicode at all (`\mathbb` over
                // lowercase, `\mathscr` over a capital that only exists in a few
                // shapes), so the font has no glyph and the layout refuses them. That
                // is recorded in the baseline like every other outcome, not skipped.
                vec.push(common::record(&renderer, ctx, &tex, String::new()));
            }
        }
    }

    vec
}

#[test]
fn style() {
    let (font, font_data) = match common::test_font("style") {
        Some(font) => font,
        None => return,
    };
    let ctx = FontContext::new(&font);

    let rendered = render_styles(&ctx);
    let bincode = common::load_baseline(STYLE_BINCODE, &font_data);
    let diff = common::equation_diffs(&bincode, &rendered)
        .expect("detected a change in the number of style tests");

    if !diff.is_empty() {
        let count = diff.len();
        html_diff::write(STYLE_HTML, diff);
        panic!(
            "Detected {} formula changes. Please review the changes in `{}`",
            count, STYLE_HTML
        );
    }
}

#[test]
#[ignore]
fn save_style() {
    let (font, font_data) = match common::test_font("save_style") {
        Some(font) => font,
        None => return,
    };
    let ctx = FontContext::new(&font);

    let rendered = render_styles(&ctx);
    let refused = rendered.iter().filter(|eq| eq.error.is_some()).count();
    println!("{} formulas, {} refused by the layout", rendered.len(), refused);

    common::svg::write(STYLE_HTML, &rendered, &font_data);
    common::save_baseline(STYLE_BINCODE, &font_data, rendered);
}
