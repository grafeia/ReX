# ReX &nbsp; [![](https://tokei.rs/b1/github/cbreeden/rex)](https://github.com/cbreeden/rex)

<p align="center"><img src="rex.png" alt="ReX logo" width="300px"/></p>
<h3 align="center">Typesetting Mathematics</h3>

# Samples

You can try ReX live [here](https://retex.github.io/iReX/editor.html)!  Simply type in a formula in the editor and click the display on the top to update the rendering.

Note: ReX rendered all of these examples in SVG, but due to limitations in SVG rendering on GitHub, we need to convert them to PNG.
See the `samples/` folder for the original SVG source.

### The Quadratic Fromula
`x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}`

![Example](samples/The_Quadratic_Fromula.png)

### Double angle formula for Sine
`\sin(\theta + \phi) = \sin(\theta)\cos(\phi) + \sin(\phi)\cos(\theta)`

![Example](samples/Double_angle_formula_for_Sine.png)

### Divergence Theorem
`\int_D (\nabla \cdot F)\,\mathrm{d}V = \int_{\partial D} F \cdot n\,\mathrm{d}S`

![Example](samples/Divergence_Theorem.png)

### Standard Deviation
`\sigma = \sqrt{ \frac{1}{N} \sum_{i=1}^N (x_i - \mu)^2 }`

![Example](samples/Standard_Deviation.png)

### Fourier Inverse
`f(x) = \int_{-\infty}^{\infty} \hat f(\xi) e^{2\pi i \xi x}\,\mathrm{d}\xi`

![Example](samples/Fourier_Inverse.png)

### Cauchy-Schwarz Inequality
`\left\vert \sum_k a_kb_k \right\vert \leq \left(\sum_k a_k^2\right)^{\frac12}\left(\sum_k b_k^2\right)^{\frac12}`

![Example](samples/Cauchy-Schwarz_Inequality.png)

### Exponent
`e = \lim_{n \to \infty} \left(1 + \frac{1}{n}\right)^n`

![Example](samples/Exponent.png)

### Ramanujan's Identity
`\frac{1}{\pi} = \frac{2\sqrt{2}}{9801} \sum_{k=0}^\infty \frac{ (4k)! (1103+26390k) }{ (k!)^4 396^{4k} }`

![Example](samples/Ramanujan's_Identity.png)

### A surprising identity
`\int_{-\infty}^{\infty} \frac{\sin(x)}{x}\,\mathrm{d}x = \int_{-\infty}^{\infty}\frac{\sin^2(x)}{x^2}\,\mathrm{d}x`

![Example](samples/A_surprising_identity.png)

### Another gem from Ramanujan
`\frac{1}{\left(\sqrt{\phi\sqrt5} - \phi\right) e^{\frac{2}{5}\pi}} = 1 + \frac{e^{-2\pi}}{1 + \frac{e^{-4\pi}}{1 + \frac{e^{-6\pi}}{1 + \frac{e^{-8\pi}}{1 + \cdots}}}}`

![Example](samples/Another_gem_from_Ramanujan.png)

### Another gem from Cauchy
`f^{(n)}(z) = \frac{n!}{2\pi i} \oint \frac{f(\xi)}{(\xi - z)^{n+1}}\,\mathrm{d}\xi`

![Example](samples/Another_gem_from_Cauchy.png)

### An unneccesary number of scripts
`x^{x^{x^x_x}_{x^x_x}}_{x^{x^x_x}_{x^x_x}}`

![Example](samples/An_unneccesary_number_of_scripts.png)

### Quartic Function
`\mathop{\overbrace{c_4x^4 + c_3x^3 + c_2x^2 + c_1x + c_0}}\limits^{\gray{\mathrm{Quartic}}}`

![Example](samples/Quartic_Function.png)

### Another fun identity
`3^3 + 4^4 + 3^3 + 5^5 = 3435`

![Example](samples/Another_fun_identity.png)

# Install

First note that ReX is currently in heavy development and is not intended to be used in any way other than for testing and debugging.
That being said, you can install ReX using a Rust compiler.  Instructions are found [here](https://www.rustup.rs/).

ReX builds as a library plus examples; there is no binary. To render one formula:

```
cargo run --example render -- fonts/xits.otf 'x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}' out.svg
cargo run --example render --features vello_cpu -- fonts/xits.otf 'x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}' out.png 32
```

`--example layout_dump` prints the layout tree for a formula, which is where metric
questions are answered; `--example qc` renders a grid of test formulas (SVG, and also a PNG
when `vello_cpu` is enabled). `--example parse_error` takes one formula and prints either
`ok` or the error snippet and its JSON, which is the whole error API in one place.

# Renderers

Layout is renderer independent: `Renderer::render` walks the layout and calls a `Backend`
(`symbol`, `rule`, `bbox`, `begin_color`/`end_color`). Three backends ship:

* `SvgBackend` — always available. Writes filled `<path>`s, so the file needs no font.
* `VelloBackend` (feature `vello`) — records into a `vello::Scene`. Turning that into
  pixels needs a wgpu device, so it is the backend for GPU hosts.
* `CpuBackend` (feature `vello_cpu`) — rasterises on the CPU into a `vello_cpu::Pixmap`
  and PNG, without a GPU. That is the one for tests and the command line.

`BoundsBackend` draws nothing and reports the ink box, which a backend needs before it can
be sized (a pixmap, a texture). Glyphs stay `pathfinder_content::Outline`s internally and
are converted to kurbo paths in `render::bez`; `pathfinder_renderer`, `pathfinder_export`
and `pathfinder_color` are no longer used.

# Errors

A formula that does not parse comes back as a `ParseError`: the kind of failure
plus the byte range of the input it is about. Both are data a caller can read,
match on, or serialise; `Display` only turns them into one line of text.

```rust
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub span: Span,                    // start..end, byte offsets, end exclusive
}

pub struct Span { pub start: usize, pub end: usize }
```

`span()` returns the range as `std::ops::Range<usize>`. `Error::span()`, which is
what layout returns, gives `Option<Range<usize>>`: `None` for layout and font
errors, which are not about a place in the formula. A kind carries the facts,
not only a message: an unrecognised command has a `NameInfo { name, span }`, a
missing macro argument a `MissingArgument { command, command_span, needed, got }`
naming the command and how many arguments arrived, an environment mismatch a
`MismatchedEnvironment { opened, closed, opener }` with the span of the opening
`\begin{...}`, and so on. For a group that is never closed the span runs to the
end of the input; an error at the end of the input is an empty span there.

`format_error(input, &err)` renders the error the way a compiler does, with the
message, the line, and the range underlined. Carets count characters, not bytes,
so a formula with non-ASCII symbols still lines up:

```
error: unrecognized command `\foo`
 --> 1:11
  |
1 | x = \frac{\foo}{2}
  |           ^^^^
```

`examples/render.rs` prints exactly that to stderr and exits non-zero when the
formula does not parse.

Every error and payload type is `Serialize`, so a front end, an editor or a
logging pipeline can take the error as JSON instead of parsing the message.
Kinds are internally tagged with `type`, in snake_case, and the payload fields
sit next to the tag:

```json
{"kind":{"type":"unrecognized_command","name":"foo","span":{"start":10,"end":14}},"span":{"start":10,"end":14}}
```

The JSON above is for that same `x = \frac{\foo}{2}`: the range is the `\foo` in
it, and the kind carries the name as well as the span, so a caller does not have
to parse the message to get the facts back.

`ParseError::to_json()` gives that in one line, `to_json_pretty()` with
indentation. `Error::to_json()` wraps it as `{"parse": {...}}`, or
`{"layout": {...}}` for a layout or font error. The spans in the JSON are byte
offsets into the input, as above; line and column are computed from the input by
`format_error`, since the error does not carry the input text.

# Tests

`cargo test` runs the unit tests in `src` and four integration tests that need a math
font with a MATH table:

* `tests/pass_fail.rs` — every snippet in `tests/data/passfail.yaml` under `Pass` has to
  parse and lay out, every one under `Fail` has to be refused.
* `tests/layout.rs` — `tests/data/layout.yaml`, laid out and recorded object by object
  (glyph id, scale, position, rules, colour groups) into `tests/data/layout.bincode`.
  The test fails when the recording differs from the baseline and writes the old and new
  objects of every changed formula to `tests/out/layout.html`.
* `tests/style.rs` — the same for the weight/style matrix, `tests/data/style.bincode`.

The font is not in the repository, so the tests take one from `REX_TEST_FONT`:

```text
REX_TEST_FONT=fonts/xits.otf cargo test
```

A checkout may instead keep a copy at `tests/data/math-font.otf` (ignored by git); without
either the integration tests print that they are skipping and return. Which formulas are
refused is recorded too: a few `\mathbb`/`\mathscr`/`\mathfrak` combinations have no letter
in Unicode, so the font has no glyph and the layout refuses them, and the baseline pins
that as much as it pins the ones that draw.

Glyph ids only mean something in one font, so a baseline carries a fingerprint of the
font bytes and refuses to be compared against another font, instead of reporting every
formula as changed. To re-record a baseline after an intended change:

```text
cargo test -- --ignored          # save_layout, save_style
```

That rewrites the `.bincode` and the SVG gallery in `tests/out/`. Only do it when the
change is wanted: the baselines are the record of what the layout produces.

# License

ReX is primarily distributed under the terms of both the MIT license and
the Apache License (Version 2.0), with portions covered by various BSD-like
licenses.

See LICENSE-APACHE, and LICENSE-MIT for details.
