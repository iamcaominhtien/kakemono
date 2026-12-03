---
trigger: glob
globs: "src/epub/**, src/html/**, tests/epub.rs, tests/web_pages.rs"
description: "Rules for EPUB input (src/epub) and web page input (src/html)."
---

# EPUB and Web Page Input (`src/epub`, `src/html`)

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
