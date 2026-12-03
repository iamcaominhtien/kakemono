---
trigger: glob
globs: "src/analysis/**, src/config.rs, src/render/json/**, src/render/latex/**, src/render/typst/**, tests/real_papers.rs, tests/cli.rs"
description: "Workflow and invariants for analysis rules (src/analysis), config thresholds, snapshots, editable JSON, LaTeX, and Typst output."
---

# Analysis, Snapshots, and Renderers Workflow

- A new threshold must be a documented field in that stage's config struct (`src/config.rs`). The
  field name ends with its unit: `_em`, `_pt` or `_ratio`. No magic numbers in code.
- A rule that fixes one paper easily breaks another. After each change:
  1. Run the tests again and see which snapshots changed.
  2. Compare the output text before and after on as many papers as you can (the 8 test papers,
     plus other varied papers if you have them).
- Snapshots (`tests/data/snapshots/*.txt`) are hashes of each mode's HTML, of the Word document, of the
  Markdown, of the LaTeX, of the EPUB book, of the JSON and of the chunks.
- The editable JSON (`src/render/json/`) is a published format: a field that changes meaning or
  goes away needs a new `FORMAT_VERSION` and a breaking-change commit (`feat!:`); new fields
  do not.
  - Its read-only fields `citation` (references) and `meta.authors` (front matter) are read from
    the text by heuristics (`citation.rs`, `front.rs`): like a rule of the analysis, a change
    that fixes one citation style easily breaks another, so compare them on many papers
    (`json_references_have_citations` holds the lower bounds).
- The LaTeX output must compile: after a change to `src/render/latex/`, compile a few papers with
  `pdflatex` (and `xelatex` or `lualatex`) when TeX is installed; `tests/cli.rs` compiles the LIGO
  paper when `pdflatex` is on the `PATH`.
- The Typst output must compile too: after a change to `src/render/typst/`, compile the 8 papers,
  a book (both layouts) and some of the Word corpus with `typst compile`; `tests/cli.rs` compiles
  the LIGO paper (and a Vietnamese edit with a note) when `typst` is on the `PATH`. Its settings
  (`#let doc-layout`, `paper`, `fonts`, ...) and the names of the template's functions
  (`kakemono-…`) are what users edit: keep them stable.
  - Changing the renderer's CSS, JS or assets also changes the snapshots, because they are
    embedded with `include_str!`.
  - Update the snapshots only when the output change is intended, and commit them with the code.
- The limits in `tests/real_papers.rs` (broken paragraphs, words still hyphenated, leftover
  characters, ...) matter: when a number gets better, tighten the limit; when it gets worse, it is
  a regression.
- A test for a specific bug goes in `tests/real_papers.rs` and is named after the behaviour, for
  example `ligo_radical_is_a_square_root`.
