# AGENTS.md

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

Domain-specific rules are in `.agents/rules/` (loaded automatically when working on matching files):
`analysis.md`, `word-layout.md`, `excel.md`, `powerpoint.md`, `epub-html.md`, `bindings-and-api.md`,
`docs-site.md`, `renderer-assets.md`.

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

## Automatic hooks (`.agents/hooks.json`)

- **After each `edit_file`/`write_file`** (`.agents/hooks/after-edit.sh`):
  - `.rs`: runs `rustfmt`.
  - `.js`: runs `node --check`.
  - `.json`: checks that the JSON is valid.
  - `.sh`: runs `bash -n`.

  Errors (syntax errors, rustfmt failures) are reported back at once so they can be fixed.
- **At the end of a turn** (`.agents/hooks/on-stop.sh`): runs only if the turn changed a `.rs`
  file.
  1. Runs `cargo fmt`, then `cargo clippy --fix`, then `cargo clippy --all-targets -- -D warnings`.
  2. Warnings that clippy cannot fix itself are sent back to the agent to finish (once per turn).

The hooks do not run the tests, which are slow. Run `cargo test --release` yourself before
committing.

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
  | Documentation (`docs`, README, ARCHITECTURE, CLAUDE.md, AGENTS.md) | `documentation` |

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
