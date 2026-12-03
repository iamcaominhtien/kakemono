---
trigger: glob
globs: "src/powerpoint/**, src/layout/slides/**, tests/powerpoint.rs"
description: "Rules for PowerPoint input (src/powerpoint) and slide PDF layout (src/layout/slides)."
---

# PowerPoint Input (`src/powerpoint`, `src/layout/slides`)

- The slides are read into `word::ir` with Word style names, so `word/build.rs` decides what each
  paragraph is, as for EPUB: a rule about block kinds goes there; a rule about slides (titles in
  text boxes, title slides, page furniture) in `src/powerpoint/rules.rs`, its threshold a
  documented field of `PowerPointConfig` (`src/powerpoint/mod.rs`, re-exported by `src/config.rs`)
  with its unit in the name. Reading order is by position (`order.rs`), not the shape tree's.
- A rule that fixes one deck easily breaks another: compare the titles and headings of the corpus
  (`tests/data/powerpoint-corpus.tsv`, `scripts/fetch-powerpoint-corpus.sh`; not committed) before
  and after, as for Excel's rules.
- The test sample is `tests/data/powerpoint/sample.pptx`, written by
  `python3 -I tests/data/powerpoint/make-sample-pptx.py`; a change to the reading shows in
  `tests/data/snapshots/powerpoint-sample.txt` (the flowing outputs only: the page modes depend on
  the fonts installed).
- A deck read so has no pages (`Document::pages` is empty). Its PDF (`Paper::to_pdf`) is a second
  reading of the file by `src/layout/slides/`, each visible slide drawn as PowerPoint draws it,
  with the Word layout engine's fonts and line breaking; `hard`, `hard-95` and `medium` send that
  PDF through the PDF pipeline (`Paper::laid`). A rule of the pages is checked against
  PowerPoint's PDFs with `scripts/word-fidelity.py --corpus tests/data/powerpoint-corpus --name
  PowerPoint` (CI job `powerpoint-fidelity`); a change to the shared layout code (`para.rs`,
  `flow.rs`, `excel/view.rs`, `chart/`) must keep `scripts/word-fidelity.py` (Word) where it was.
