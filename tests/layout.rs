extern crate rex;
extern crate serde_yaml;

use std::collections::BTreeMap;
use std::convert::AsRef;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use serde_derive::{Deserialize, Serialize};

use rex::font::FontContext;
use rex::render::Renderer;

mod common;
use common::debug_render::Equation;
use common::html_diff;

const LAYOUT_YAML: &str = "tests/data/layout.yaml";
const LAYOUT_HTML: &str = "tests/out/layout.html";
const LAYOUT_BINCODE: &str = "tests/data/layout.bincode";

#[derive(Debug, Serialize, Deserialize)]
struct Tests(BTreeMap<String, Vec<Category>>);

#[derive(Debug, Serialize, Deserialize)]
struct Category {
    #[serde(rename = "Description")]
    description: String,
    #[serde(rename = "Snippets")]
    snippets: Vec<String>,
}

fn collect_tests<P: AsRef<Path>>(path: P) -> Tests {
    let file = File::open(path.as_ref()).expect("failed to open test collection");
    let reader = BufReader::new(file);
    serde_yaml::from_reader(reader).expect("failed to parse test collection")
}

fn render_tests(tests: &Tests, ctx: &FontContext) -> Vec<Equation> {
    let renderer = Renderer::new();
    let mut equations: Vec<Equation> = Vec::new();
    for (category, collection) in tests.0.iter() {
        for snippets in collection {
            for equation in &snippets.snippets {
                let description = format!("{}: {}", category, snippets.description);
                equations.push(common::record(&renderer, ctx, equation, description));
            }
        }
    }
    equations
}

#[test]
fn layout() {
    let (font, font_data) = match common::test_font("layout") {
        Some(font) => font,
        None => return,
    };
    let ctx = FontContext::new(&font);

    let tests = collect_tests(LAYOUT_YAML);
    let rendered = render_tests(&tests, &ctx);
    let history = common::load_baseline(LAYOUT_BINCODE, &font_data);
    let diff = common::equation_diffs(&history, &rendered).unwrap_or_else(|()| {
        panic!(
            "Detected a change in the number of tests. Please be sure to run \
             `cargo test --test layout -- --ignored` to update the tests first.\n\
             Note: This should only be done before there are any changes which can alter \
             the result of a test."
        )
    });

    if !diff.is_empty() {
        let count = diff.len();
        html_diff::write(LAYOUT_HTML, diff);
        panic!(
            "Detected {} formula changes. Please review the changes in `{}`",
            count, LAYOUT_HTML
        );
    }
}

#[test]
#[ignore]
fn save_layout() {
    let (font, font_data) = match common::test_font("save_layout") {
        Some(font) => font,
        None => return,
    };
    let ctx = FontContext::new(&font);

    // Load the tests in yaml, and render it to bincode
    let tests = collect_tests(LAYOUT_YAML);
    let rendered = render_tests(&tests, &ctx);

    let refused = rendered.iter().filter(|eq| eq.error.is_some()).count();
    println!("{} formulas, {} refused by the layout", rendered.len(), refused);

    common::svg::write(LAYOUT_HTML, &rendered, &font_data);
    common::save_baseline(LAYOUT_BINCODE, &font_data, rendered);
}
