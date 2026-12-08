//! The page a failing layout or style test leaves behind: what the stored result was
//! and what it is now, side by side, as JSON.
//!
//! It used to draw both into one SVG from the stored glyph positions. Glyphs are
//! recorded by glyph id now, not codepoint, so a hand-written SVG would have had to
//! resolve ids through the font to say anything a reader could look at; the object
//! lists are what the test compares, so those are what it prints.

use std::io::Write;
use std::path::Path;

use super::debug_render::Equation;

const HEADER: &str = r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>Render Test Differences</title>
    <style>
        body { font-family: sans-serif; }
        pre { background: #f4f4f4; padding: 0.5em; overflow-x: auto; }
        .old { border-left: 3px solid #3A5BA6; padding-left: 0.5em; }
        .new { border-left: 3px solid #EA312F; padding-left: 0.5em; }
    </style>
</head>
<body>
"#;

const END: &str = "</body></html>\n";

fn write_equation<W: Write>(f: &mut W, old: &Equation, new: &Equation) {
    writeln!(f, "<h2>{}</h2>", old.description).unwrap();
    writeln!(f, "<pre><code>{}</code></pre>", old.tex).unwrap();
    writeln!(f, "<p>old: {}x{} units, {} objects</p>", old.width, old.height, old.render.len()).unwrap();
    writeln!(f, "<div class=\"old\"><pre>{:#?}</pre></div>", old).unwrap();
    writeln!(f, "<p>new: {}x{} units, {} objects</p>", new.width, new.height, new.render.len()).unwrap();
    writeln!(f, "<div class=\"new\"><pre>{:#?}</pre></div>", new).unwrap();
}

pub fn write<P: AsRef<Path>>(path: P, diff: Vec<(Equation, Equation)>) {
    let out = std::fs::File::create(path.as_ref()).expect("failed to create the diff html file");
    let mut writer = std::io::BufWriter::new(out);

    writer.write_all(HEADER.as_bytes()).unwrap();
    for (old, new) in &diff {
        write_equation(&mut writer, old, new);
    }
    writer.write_all(END.as_bytes()).unwrap();
}
