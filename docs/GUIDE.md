# Detailed guide

The guide is split by topic, one page each. For a quick start, see the [README](../README.md). The
same pages make up the [documentation site](https://iamcaominhtien.github.io/kakemono/), where
they have a sidebar, a search and a dark theme. Benchmark results describe the stated test
environment, not a performance guarantee.

## Getting started

- [Installation](guide/install.md): prebuilt binaries, Cargo, as a library.
- [Usage](guide/usage.md): the command line, options and examples.

## Inputs

- [Word documents](guide/input-word.md) (`.docx`, `.doc`); the design: [Word input](WORD-INPUT.md).
- [Excel workbooks](guide/input-excel.md) (`.xlsx`); the design: [Excel input](EXCEL-INPUT.md).
- [PowerPoint presentations](guide/input-powerpoint.md) (`.pptx`); the design:
  [PowerPoint input](POWERPOINT-INPUT.md).
- [EPUB books](guide/input-epub.md).
- [Web pages](guide/input-web.md).

## Outputs

- [Word](guide/output-word.md), [Markdown](guide/output-markdown.md), [LaTeX](guide/output-latex.md),
  [Typst](guide/output-typst.md) and [EPUB](guide/output-epub.md); [footnotes](guide/footnotes.md)
  in each of them.
- [Editable JSON](guide/json.md): export, edit (translate, correct) and apply back.
- [Chunks for retrieval (RAG)](guide/chunks.md).
- [The analysis as JSON](guide/analysis-json.md).

## Libraries and bindings

- [Use as a library](guide/library.md) (Rust and Python).
- [Bindings for other languages](BINDINGS.md): Node.js, WebAssembly, JVM, .NET and C.

## Reference

- [Limitations](guide/limitations.md).
- [Performance](guide/performance.md).
- [Testing](guide/testing.md).
- [Possible improvements](IMPROVEMENTS.md).
