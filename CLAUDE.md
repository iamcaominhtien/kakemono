# CLAUDE.md

`kakemono`: a Rust CLI and library that converts arXiv PDF papers (and Word documents, `.docx`
and `.doc`, read by `src/word/`; laid out in pages as Word does by `src/layout/`, which also
writes them as a PDF; Excel workbooks, `.xlsx`, read by `src/excel/`; PowerPoint presentations, `.pptx`, read by `src/powerpoint/` and drawn as pages by
`src/layout/slides/`; EPUB books, `.epub`, read by
`src/epub/` into the form of `src/word/`; and web pages, an `.html` file or an `http(s)` address,
whose article `src/html/` finds and hands to the reader of `src/epub/`) to HTML, in 4 modes, to a
Word document (`.docx`, `src/render/docx/`), to Markdown (`.md`, `src/render/markdown/`), to
LaTeX (`.tex`, `src/render/latex/`), to Typst (`.typ`, `src/render/typst/`, an article or a
printed book), to an EPUB book (`.epub`, `src/render/epub/`), to chunks for
retrieval (`.jsonl`, `src/render/chunks/`) or to editable JSON (`.json`, `src/render/json/`), which `--content` applies back so that any output shows the
edited (for example translated) text:

- `hard`: a copy of every page, with a selectable text layer.
- `hard-95`: like `hard`, but all text is real HTML text placed as in the PDF.
- `medium`: page and column layout kept, text reflowed.
- `friendly`: a single-column article, with a scroll view, a book view and a phone layout.

Read before changing code:

- [ARCHITECTURE.md](ARCHITECTURE.md): pipeline, modules, coding conventions.
- [CONTRIBUTING.md](CONTRIBUTING.md): commit messages.
- [README.md](README.md), the "Testing" section.

## Commands

```bash
cargo build --release
./target/release/kakemono convert <file.pdf | arXiv id> -m friendly -o out/x.friendly.html   # or --all -o out/dir
./target/release/kakemono convert <file.pdf> -o out/x.docx                    # Word document (or -f docx)
./target/release/kakemono convert <file.pdf> -o out/x.md --image-dir images   # Markdown + images/ (or -f md; -m medium keeps HTML tables)
./target/release/kakemono convert <file.pdf> -o out/x.tex                     # LaTeX + x_assets/ (or -f tex)
./target/release/kakemono convert <file.pdf> -o out/x.typ                     # Typst + x_assets/ (or -f typst; --layout book|article)
./target/release/kakemono convert <file.pdf> -o out/x.epub                    # EPUB 3 book (or -f epub)
./target/release/kakemono convert <file.pdf> -o out/x.json                    # editable JSON + x_assets/ (or -f json)
./target/release/kakemono convert <file.pdf> -o out/x.jsonl                   # chunks for RAG (or -f chunks; --tokenizer tokenizer.json)
./target/release/kakemono convert <file.pdf> --content out/x.edited.json -m hard-95   # any output with the edited text
./target/release/kakemono convert <file.docx | file.doc> -o out/x.md         # a Word document as input (all 4 HTML modes too)
./target/release/kakemono convert <file.docx | file.doc> -o out/x.pdf        # a Word document laid out as Word does
./target/release/kakemono convert <file.xlsx> -o out/x.md                    # an Excel workbook as input (every output)
./target/release/kakemono convert <file.xlsx> -o out/x.pdf                   # a workbook printed as Excel prints it (--pdf-style document: as a document)
./target/release/kakemono convert <file.xlsx> --header-rows 1 -o out/x.md    # header rows of every table, given instead of found
./target/release/kakemono convert <file.pptx> -o out/x.md                    # a PowerPoint deck as input (every output)
./target/release/kakemono convert <file.pptx> -o out/x.pdf                   # its visible slides drawn as PowerPoint draws them
./target/release/kakemono convert <file.epub> -o out/x.md                    # an EPUB book as input (any output)
./target/release/kakemono convert <https://... | file.html> -o out/x.md      # a web page as input (any output)
./target/release/kakemono inspect <file.pdf>        # print the detected structure, for debugging
scripts/fetch-test-pdfs.sh                            # download the 7 test papers (once)
scripts/fetch-test-pages.sh                           # download the test web pages (once; tests/web_pages.rs)
python3 scripts/web-bench/fetch.py && /root/.venvs/web-bench/bin/python scripts/web-bench/evaluate.py   # web benchmark (~330 pages)
/root/.venvs/web-bench/bin/python scripts/web-bench/report.py   # its review PDFs (out/web-bench/review/)
python3 scripts/web-bench/perf.py stress --pdf                  # speed and memory on web pages (also sweep, parallel N, formats)
python3 scripts/build-docs.py --check                 # the documentation site (target/book/; needs mdbook 0.5; fails on a broken link)
cargo test --release                                  # unit tests + 8 real papers + snapshots
KAKEMONO_UPDATE_SNAPSHOTS=1 cargo test --release --test real_papers --test word --test excel --test epub   # when output changes ON PURPOSE
KAKEMONO_PRINT_METRICS=1 cargo test --release --test real_papers -- --nocapture  # print each paper's metrics
cargo fmt --check && cargo clippy --all-targets -- -D warnings      # the CI lint gate
node tests/browser/check-friendly.js out/*.friendly.html             # browser checks (book view: only when asked)
node tests/browser/check-hard95.js out/*.hard-95.html
node tests/browser/check-stable.js out/*.medium.html out/*.friendly.html
cd python && maturin develop --release && pytest tests             # Python package (in a venv with maturin, pytest)
cd bindings && cargo test --release -p kakemono-bindings -p kakemono-c   # bindings: façade + C ABI (docs/BINDINGS.md has the rest)
scripts/fetch-word-corpus.sh 8 && python3 scripts/word-fidelity.py   # Word layout vs Word's own PDFs (CI minimums in ci.yml)
python3 scripts/word-crash-test.py DIR...                            # every output of every Word file and Excel workbook: panics, timeouts
python3 -I scripts/excel-report.py DIR... [--out FILE]               # per sheet: tables, header rows, paragraphs (to compare rules)
scripts/fetch-excel-corpus.sh 8                                      # the public workbooks of tests/data/excel-corpus.tsv
scripts/fetch-powerpoint-corpus.sh 8                                 # the public decks of tests/data/powerpoint-corpus.tsv (5 with PowerPoint's PDF)
python3 scripts/word-fidelity.py --corpus tests/data/powerpoint-corpus --name PowerPoint   # slides vs PowerPoint's PDFs (CI minimums in ci.yml)
```

Chromium and Playwright are preinstalled in the cloud environment. Do not run
`playwright install`.

## Tools

Besides Rust and Node, the tests and scripts need:

- Typst: `typst` (0.15), to compile the Typst output (`tests/cli.rs` runs it when it is installed).
- TeX: `pdflatex`, `xelatex`, `lualatex`, with `vntex` (T5, Vietnamese), `fontspec`,
  `multirow`, `booktabs`, `mathtools`, `lmodern`.
- The CI fonts for `word-fidelity.py`: Liberation, Carlito, Caladea, DejaVu, FreeFont.
- Python: `maturin`, `pytest`, `pytest-cov` (pinned in `python/requirements-dev.txt`, installed
  in a venv), and `fonttools`, `pypdf` for `scripts/`; `pipx` for `pipx run pytest scripts/tests`.
- `eval/qasper/`: torch (CPU), sentence-transformers, transformers, docling, `unstructured[pdf]`,
  anthropic, numpy. Install torch and torchvision together from the same index, or docling's
  torchvision does not match torch and transformers fails to import.

A missing tool is installed, not a reason to skip a step (for example compiling the LaTeX
output):

```bash
sudo apt-get install --no-install-recommends texlive-latex-extra texlive-fonts-recommended texlive-xetex texlive-luatex texlive-lang-other lmodern fonts-liberation fonts-crosextra-carlito fonts-crosextra-caladea fonts-dejavu-core fonts-freefont-ttf pipx   # Debian/Ubuntu
brew install --cask mactex-no-gui && brew install pipx typst   # macOS
cargo install --locked typst-cli   # Typst, anywhere
pip install torch torchvision --index-url https://download.pytorch.org/whl/cpu   # eval, in its own venv, then the rest
```

In the cloud environment `kakemono` the setup script installs all of these, fetches the test
papers and builds the release binary. Its venvs are `/root/.venvs/kakemono-py` (the Python
package: `maturin develop` there) and `/root/.venvs/kakemono-eval` (`eval/qasper/`). In
another environment (for example `Default`) none of this is installed: check, then install.

## Automatic hooks (`.claude/settings.json`)

- **After each Edit/Write** (`.claude/hooks/after-edit.sh`):
  - `.rs`: runs `rustfmt`.
  - `.js`: runs `node --check`.
  - `.json`: checks that the JSON is valid.
  - `.sh`: runs `bash -n`.

  Errors (syntax errors, rustfmt failures) are reported back at once so they can be fixed.
- **At the end of a turn** (`.claude/hooks/on-stop.sh`): runs only if the turn changed a `.rs`
  file.
  1. Runs `cargo fmt`, then `cargo clippy --fix`, then `cargo clippy --all-targets -- -D warnings`.
  2. Warnings that clippy cannot fix itself are sent back to Claude to finish (once per turn).

The hooks do not run the tests, which are slow. Run `cargo test --release` yourself before
committing.

## Workflow for changes to the analysis (`src/analysis`)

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

## Word input (`src/word`)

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

## Excel input (`src/excel`)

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

## PowerPoint input (`src/powerpoint`)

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

## EPUB input (`src/epub`)

- The book's XHTML is read into `word::ir` with Word style names, so `word/build.rs` decides what
  each paragraph is, as for Word: a rule about block kinds goes there, a rule about markup in
  `src/epub/html.rs`.
- The test sample is `tests/data/epub/sample.epub` (pandoc, from `tests/data/word/sample.md`): it
  must read like `sample.docx` (`epub_sample_reads_like_the_docx`); a change to the reading shows
  in `tests/data/snapshots/epub-sample.txt`.

## Web pages as input (`src/html`)

- A page is parsed by html5ever, cleaned (`clean.rs`: clutter, the article, title, pictures,
  links; `notes.rs`: notes and the markup of LaTeXML and MediaWiki), and written as XHTML for
  `epub/html.rs`: a rule about block kinds goes in `word/build.rs`, a rule about markup that a
  book can have too in `epub/html.rs`, a rule about web pages only in `src/html/`.
- A rule that cleans one site easily removes the article of another: after a change, compare the
  output of the sample, of the pages of `tests/data/web-pages.tsv` (`scripts/fetch-test-pages.sh`;
  `tests/web_pages.rs` holds their bounds) and the web benchmark (`scripts/web-bench/`: compare
  its F1 per category before and after).
  The thresholds are documented constants of `clean.rs`, their names ending with their unit.
- The test sample is `tests/data/html/sample.html` (pandoc, from `tests/data/word/sample.md`): it
  must read like `sample.docx` and `sample.epub` (`html_sample_reads_like_the_docx`); a change to
  the reading shows in `tests/data/snapshots/html-sample.txt`. Tests of pages at an address use
  `html::read_with` with their own pictures, not the network.

## Bindings (`bindings/`)

- Node.js, WebAssembly, the JVM and .NET share the façade of `bindings/core`: an option, a check
  or a default goes there (`RenderOptions`, `Target::options`), then into each binding's typed
  options (Node `#[napi(object)]` structs, the wasm TypeScript section, the Java and C# option
  classes). Keep the names camelCase and the same everywhere.
- After changing the C ABI (`bindings/c/src/lib.rs`), regenerate `include/kakemono.h` with
  cbindgen; after changing the Node binding, commit the `index.js` and `index.d.ts` that
  `napi build` writes (CI checks both).
- A change to the library's public API that the bindings use can break them: build and test
  them (docs/BINDINGS.md, "Building and testing"); the `Bindings` workflow runs them on every pull
  request.

## Public API and packages

- The crate is published on crates.io and the Python package (`python/`) on PyPI, both by the
  release workflows. Only what `src/lib.rs` re-exports, plus `config`, `model` and `source`, is
  the public API; changing it is a breaking change (`feat!:`/`fix!:`). The `#[doc(hidden)]`
  modules are internals.
- `python/` is a separate crate, not a workspace member: run its `cargo fmt`/`clippy` from inside
  it. Its version is set from the release tag when wheels are built
  (`scripts/set-python-version.py`).
- The package on crates.io holds only what `include` in `Cargo.toml` lists.

## Documentation site (`docs/site/`)

- The site (mdBook, published to GitHub Pages by `.github/workflows/docs.yml`) is built from the
  Markdown files of `docs/` and `ARCHITECTURE.md`, `CONTRIBUTING.md` and `CHANGELOG.md` by
  `scripts/build-docs.py`; `docs/site/SUMMARY.md` is its table of contents, `docs/site/theme/custom.css`
  its style. A new page must be listed in `SUMMARY.md` to appear.
- Write links as relative paths that work on GitHub (`../ARCHITECTURE.md`, `../python/README.md`):
  the script turns them into site links, or GitHub addresses for files outside the site, and
  `--check` fails on a link to a file that does not exist.
- `docs/site/seo.toml` holds what search engines and link previews show: the address of the site,
  the Search Console code, and a title and a description for each page (a page without one gets
  its sidebar title and the start of its first paragraph). A new page needs an entry there for a
  title with keywords and a description of at most 160 characters. The script also writes
  `sitemap.xml`, `robots.txt` (read by crawlers only on a custom domain), canonical links and the
  Open Graph tags.
- The guide is one page per topic in `docs/guide/` (`docs/GUIDE.md` lists them); the README links to those pages.

## Renderer JS and CSS

- `src/render/friendly/{friendly.js,book.js,friendly.css}` and `src/render/hard95/` are written
  compactly on purpose. Do not run prettier or reformat whole files: the diff would be huge and
  every snapshot would change.
- The book view (`book.js`) measures layout with CSS columns. `check-friendly.js` checks it for
  near-empty pages, captions apart from their figures, and orphaned headings.
- **Test the book view only when the user asks for it.** Do not run `check-friendly.js` or other
  book-view checks (screenshots, pagination timing) on your own, even after a change to
  `book.js` or to page breaking; mention instead that the book view was not tested.

## Constraints

- **PDFs:** only the LIGO paper (`tests/data/1602.03837v1.pdf`, CC BY 4.0) is committed. Other
  arXiv papers may not be redistributed: download them with `scripts/fetch-test-pdfs.sh` and keep
  them out of git (`.gitignore` already has `*.pdf`).
- **Clippy:** CI uses a newer clippy than the local one, so it can report extra lints (for example
  `needless_bool`). Check the CI log if the "fmt + clippy" job fails.
- **Commits:** Conventional Commits (`fix(tables): ...`, `feat: ...`), in English, imperative
  mood.

## Pull requests

- Title and description in English.
- **Assignee:** always `iamcaominhtien`.
- **Labels:** add them yourself from what the PR contains, one or more. Use the repository's
  existing labels:

  | PR content | Label |
  | --- | --- |
  | New feature or an improvement to the output (`feat`, `perf`) | `enhancement` |
  | Bug fix (`fix`) | `bug` |
  | Documentation (`docs`, README, ARCHITECTURE, CLAUDE.md) | `documentation` |

  A PR that mixes kinds gets every label that applies. If a PR fits none of these (for example
  CI only, or refactoring only), create a short, lowercase label that names it (`ci`,
  `refactor`, `tests`) rather than leaving the PR unlabelled.
- **Version:** every PR carries its release, except a PR of kind `docs`, `ci`, `test`, `style` or
  `chore` that is not breaking: it is not released and keeps the last version. After creating a PR,
  run `python3 scripts/release.py bump --pr <N>` (or `--title ... --body-file ...` when `gh` cannot
  read the PR); for a PR that is released, commit `chore(release): vX.Y.Z` and push; again after
  changing the title or the description. `bump --release` releases a `docs` PR that must be
  published (a change to the README, which crates.io and PyPI show). Never tag or edit the version
  by hand (CONTRIBUTING.md, "Releases").
- **SonarQube Cloud issues:** after the PR's checks finish, read the new issues SonarQube Cloud
  reports on it and fix them all in the PR, without waiting to be asked. They are public:
  `curl -s "https://sonarcloud.io/api/issues/search?componentKeys=iamcaominhtien_rust-pdf-parser&pullRequest=<N>&resolved=false"`.
  Recurring ones: `rust:S2208` (a wildcard `use x::*` outside a test module: import each name).
