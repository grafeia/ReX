extern crate rex;
extern crate serde_yaml;

use std::fs::File;
use std::io::BufReader;

use serde_derive::{Deserialize, Serialize};

use rex::font::FontContext;
use rex::layout::{LayoutSettings, Style};
use rex::render::Renderer;

mod common;

#[derive(Debug, Serialize, Deserialize)]
struct Tests {
    #[serde(rename = "Pass")]
    pass: Vec<String>,
    #[serde(rename = "Fail")]
    fail: Vec<String>,
}

/// Every snippet in `Pass` has to parse and lay out; every one in `Fail` has to be
/// refused. Both halves run: the `Fail` list was commented out while the parser
/// panicked on bad input instead of returning an error, which is no longer the case.
#[test]
fn pass_fail() {
    let (font, _font_data) = match common::test_font("pass_fail") {
        Some(font) => font,
        None => return,
    };
    let ctx = FontContext::new(&font);
    let renderer = Renderer::new();

    let file = File::open("tests/data/passfail.yaml").expect("failed to open passfail yaml");
    let reader = BufReader::new(file);
    let tests: Tests = serde_yaml::from_reader(reader).expect("failed to parse passfail.yaml");

    let mut failures = 0;
    for test in &tests.pass {
        if let Err(err) = renderer.layout(test, LayoutSettings::new(&ctx, common::FONT_SIZE, Style::Display)) {
            println!("Tex: {}\nShould have passed, failed with: {}", test, err);
            failures += 1;
        }
    }
    for test in &tests.fail {
        if renderer
            .layout(test, LayoutSettings::new(&ctx, common::FONT_SIZE, Style::Display))
            .is_ok()
        {
            println!("Tex: {}\nShould have failed", test);
            failures += 1;
        }
    }

    assert!(
        failures == 0,
        "{} Pass/Fail tests failed ({} should pass, {} should fail).",
        failures,
        tests.pass.len(),
        tests.fail.len()
    );
}
