//! The gallery the `save_*` tests write: every formula of a collection, drawn by the
//! real SVG backend, so a changed baseline can be looked at rather than only diffed.

use std::io::Write;
use std::path::Path;

use rex::font::FontContext;
use rex::layout::{LayoutSettings, Style};
use rex::render::{Renderer, SvgBackend};

use super::debug_render::Equation;

const HEADER: &str = r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>Render Tests</title>
    <style>
        body { font-family: sans-serif; }
        figure { display: inline-block; margin: 0.5em 1em; }
        svg { border: 1px solid #ddd; }
        pre { background: #f4f4f4; padding: 0.5em; overflow-x: auto; }
    </style>
</head>
<body>
"#;

const END: &str = "</body></html>\n";

/// The type size the gallery is drawn at, in px per em.
const GALLERY_SIZE: f64 = 48.0;

pub fn write<P: AsRef<Path>>(path: P, eqs: &[Equation], font_data: &[u8]) {
    let font = rex::font::parse(font_data).expect("cannot parse the test font");
    let ctx = FontContext::new(&font);
    let renderer = Renderer::new();

    let out = std::fs::File::create(path.as_ref()).expect("failed to create the gallery html file");
    let mut writer = std::io::BufWriter::new(out);

    writer.write_all(HEADER.as_bytes()).unwrap();
    for eq in eqs {
        writeln!(writer, "<h2>{}</h2>", eq.description).unwrap();
        writeln!(writer, "<pre><code>{}</code></pre>", eq.tex).unwrap();
        match renderer.layout(&eq.tex, LayoutSettings::new(&ctx, GALLERY_SIZE, Style::Display)) {
            Ok(layout) => {
                let (_, _, width, height) = renderer.size(&layout);
                writeln!(writer, "<p>{}x{} units</p>", width, height).unwrap();
                let mut backend = SvgBackend::new();
                renderer.render(&layout, &mut backend);
                writeln!(writer, "<figure>{}</figure>", backend.finish()).unwrap();
            }
            Err(e) => {
                writeln!(writer, "<p>failed to lay out: {}</p>", e).unwrap();
            }
        }
    }
    writer.write_all(END.as_bytes()).unwrap();
}
