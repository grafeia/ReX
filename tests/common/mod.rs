#![allow(dead_code)]
pub mod debug_render;
pub mod html_diff;
pub mod svg;

use std::fs;
use std::io::BufReader;
use std::path::Path;

use serde_derive::{Deserialize, Serialize};

use crate::common::debug_render::{DebugRenderer, Equation};
use rex::font::{FontContext, MathFont};
use rex::layout::{LayoutSettings, Style};
use rex::render::Renderer;

/// The type size every layout test measures at, in layout units per em. The stored
/// extents and glyph positions are in these units.
pub const FONT_SIZE: f64 = 10.0;

/// One recorded collection, with the font it was recorded against.
///
/// A glyph id only means something in one font, so a baseline from one font compared
/// against another would show up as a diff in nearly every formula. Carrying a
/// fingerprint of the font bytes lets the test say that instead.
#[derive(Serialize, Deserialize)]
pub struct Baseline {
    pub font: u64,
    pub equations: Vec<Equation>,
}

/// FNV-1a over the font bytes: stable across toolchains, which `DefaultHasher` is not.
pub fn font_fingerprint(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Read a baseline and check that it belongs to this font.
pub fn load_baseline<P: AsRef<Path>>(path: P, font_data: &[u8]) -> Vec<Equation> {
    let file = fs::File::open(path.as_ref()).expect("failed to open test collection");
    let mut reader = BufReader::new(file);
    let baseline: Baseline = bincode::deserialize_from(&mut reader)
        .expect("failed to load historical test results");

    let expected = font_fingerprint(font_data);
    assert!(
        baseline.font == expected,
        "`{}` was recorded with a different font (fingerprint {:x}, this run {:x}). \
         Regenerate it with `cargo test -- --ignored` using the font it was made with, \
         or point REX_TEST_FONT at that font.",
        path.as_ref().display(),
        baseline.font,
        expected
    );
    baseline.equations
}

pub fn equation_diffs(old: &[Equation], new: &[Equation]) -> Result<Vec<(Equation, Equation)>, ()> {
    if old.len() != new.len() {
        return Err(());
    }

    let mut diff: Vec<(Equation, Equation)> = Vec::new();
    for (left, right) in old.iter().zip(new.iter()) {
        if left != right {
            diff.push((left.clone(), right.clone()));
        }
    }

    Ok(diff)
}

/// Lay one formula out and record what was drawn, or why nothing was.
///
/// A formula the library refuses is recorded with its error rather than skipped: the
/// baseline then pins which snippets are refused too, so one that starts failing is a
/// diff like any other instead of a silent gap.
pub fn record(renderer: &Renderer, ctx: &FontContext, tex: &str, description: String) -> Equation {
    match renderer.layout(tex, LayoutSettings::new(ctx, FONT_SIZE, Style::Display)) {
        Ok(layout) => {
            let (_, _, width, height) = renderer.size(&layout);
            let mut canvas = DebugRenderer::new();
            renderer.render(&layout, &mut canvas);
            Equation {
                tex: tex.to_string(),
                description,
                width,
                height,
                render: canvas.take(),
                error: None,
            }
        }
        Err(e) => Equation {
            tex: tex.to_string(),
            description,
            width: 0.0,
            height: 0.0,
            render: Vec::new(),
            error: Some(e.to_string()),
        },
    }
}

/// Write a baseline for this font.
pub fn save_baseline<P: AsRef<Path>>(path: P, font_data: &[u8], equations: Vec<Equation>) {
    use std::io::BufWriter;

    let baseline = Baseline {
        font: font_fingerprint(font_data),
        equations,
    };
    let out = fs::File::create(path.as_ref()).expect("failed to create the bincode file");
    let mut writer = BufWriter::new(out);
    bincode::serialize_into(&mut writer, &baseline).expect("failed to serialize the test results");
}

/// The bytes of the math font the layout tests measure with.
///
/// A font cannot live in the repository (it is a megabyte of somebody else's work and
/// rex has no font of its own), so the tests take one from `REX_TEST_FONT`. Without it
/// they report that they are skipping and return: there is nothing to compare against,
/// and passing silently would be a lie.
pub fn test_font_data(test: &str) -> Option<Vec<u8>> {
    // A checkout may keep its own copy in the tree (`tests/data/math-font.otf`); it is
    // not in the repository, but a path there saves setting the variable.
    let path = match std::env::var("REX_TEST_FONT") {
        Ok(path) => path,
        Err(_) => {
            const IN_TREE: &str = "tests/data/math-font.otf";
            if Path::new(IN_TREE).is_file() {
                IN_TREE.to_string()
            } else {
                eprintln!(
                    "skipping `{}`: set REX_TEST_FONT to an OpenType math font with a MATH \
                     table (for example latinmodern-math.otf), or put one at {}",
                    test, IN_TREE
                );
                return None;
            }
        }
    };
    Some(fs::read(&path).unwrap_or_else(|e| panic!("cannot read the test font {}: {}", path, e)))
}

/// The parsed form of [`test_font_data`].
pub fn test_font(test: &str) -> Option<(MathFont, Vec<u8>)> {
    let data = test_font_data(test)?;
    match rex::font::parse(&data) {
        Ok(font) => Some((font, data)),
        Err(e) => panic!("cannot parse the test font: {:?}", e),
    }
}
