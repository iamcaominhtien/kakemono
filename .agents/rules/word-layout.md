---
trigger: glob
globs: "src/word/**, src/layout/**, src/chart/**, tests/word*.rs"
description: "Rules for Word input (src/word), charts (src/chart), and page layout (src/layout) fidelity."
---

# Word Input and Page Layout (`src/word`, `src/layout`, `src/chart`)

- Both readers (`docx.rs` for `.docx`, `doc/` for `.doc`) fill the same intermediate form
  (`ir.rs`); `build.rs` alone decides what each paragraph is. A rule about styles goes there.
- The test samples are `tests/data/word/sample.docx` (pandoc, from `sample.md`) and `sample.doc`
  (LibreOffice), with `vector.docx` and `chart.docx` written by `make-vector-docx.py` and
  `make-chart-docx.py` (`python3 -I tests/data/word/make-chart-docx.py`); a change to the reading
  shows in `tests/data/snapshots/word-sample.txt`.
- Charts (`src/chart/`, shared with `src/excel/`): `read.rs`/`chartex.rs` read a chart part into a
  `Chart` (cached values only), `svg/` draws it, `table.rs` gives its data table, `place.rs` makes
  the figure and the table a document shows. The `.doc` reader leaves charts out.
- A Word document has no pages (`Document::pages` is empty) and its pictures are stored in
  `Document::pictures` (`ImageSpec::embedded`): renderers must not assume a page to draw from.
- The page layout (`src/word/fmt/` → `src/layout/`) is a second reading of the same file, with
  every formatting property: a layout rule (line height, row height, page break) is checked
  against Word's own PDFs with `scripts/word-fidelity.py` on the corpus of
  `tests/data/word-corpus.tsv` (downloaded, not committed). A change that raises the totals
  should raise the minimums in `.github/workflows/ci.yml` too; one that lowers them is a
  regression. `scripts/compare-layout.py REF.pdf OURS.pdf --diff` shows the lines that differ.
