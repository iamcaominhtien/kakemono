---
trigger: glob
globs: "src/excel/**, src/layout/workbook/**, tests/excel.rs"
description: "Rules for Excel input (src/excel), workbook sheet view, and workbook PDF layout."
---

# Excel Input (`src/excel`, `src/layout/workbook`)

- `sheet.rs` streams a worksheet into a `Grid`; `regions.rs` cuts it into tables and `build.rs` alone
  decides what each region is (caption, header rows, body, notes, or paragraphs). A rule about
  header rows or regions goes there; its threshold is a documented field of `ExcelConfig`
  (`src/excel/mod.rs`, re-exported by `src/config.rs`), with its unit in the name.
- The test sample is `tests/data/excel/sample.xlsx`, made by LibreOffice from the hand-written
  `sample.fods` (`soffice --headless --convert-to xlsx --outdir tests/data/excel tests/data/excel/sample.fods`),
  and `charts.xlsx` (charts, pictures in a group and in cells), written by
  `python3 -I tests/data/excel/make-chart-xlsx.py`; a change to the reading shows in
  `tests/data/snapshots/excel-sample.txt`.
- A workbook has no pages (`Document::pages` is empty): the HTML modes other than friendly show the
  sheet view (`src/excel/view.rs`): a second reading of the file with the look of every cell
  (`styles.rs` looks, `Grid::looks`, drawing frames), drawn as Excel shows the sheets. Its PDF (`Paper::to_pdf`) is by default printed as Excel prints it
  (`src/layout/workbook/print.rs`, from the same reading: print areas, page setup, breaks, the look
  of every cell, drawn objects); with `WorkbookPdfStyle::Document` (`--pdf-style document`) it is
  laid out by `src/layout/workbook/`, which turns the
  `Document` into the Word layout engine's `FDoc` (tables fitted to the page: smaller, landscape, or
  column groups; header rows repeated); its thresholds are `WorkbookPdfConfig`. A change to the
  shared layout code (`flow.rs`, `para.rs`) must keep `scripts/word-fidelity.py` where it was. Dates are always written ISO, and
  `--header-rows` (`ExcelConfig::header_rows`) overrides the header rules.
- The rules are tried on the corpus of `tests/data/excel-corpus.tsv` (downloaded, not committed):
  a change to the header or region rules should be compared on it, like a rule of the analysis:
  `python3 -I scripts/excel-report.py DIR... --out before.tsv` (sheets, tables, header rows of each
  table, paragraphs), before and after the change, then `diff` the two reports.
  `table_min_fill_ratio` stays 0 because no value separates forms from sparse financial tables there.
