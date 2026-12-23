//! Runs the `kakemono` executable itself: the version, conversions and the
//! `formula` subcommand.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The LIGO paper, the one test paper committed to the repository.
const LIGO: &str = "tests/data/1602.03837v1.pdf";

/// Runs `kakemono` with `args`.
fn kakemono(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kakemono"))
        .args(args)
        .output()
        .expect("the kakemono executable runs")
}

/// A fresh, empty directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a blank white picture, which holds no formula.
fn blank_picture(path: &Path) {
    image::RgbImage::from_pixel(40, 20, image::Rgb([255, 255, 255]))
        .save(path)
        .unwrap();
}

#[test]
fn version_names_kakemono() {
    let out = kakemono(&["--version"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("kakemono "));
}

#[test]
fn convert_writes_html_signed_by_kakemono() {
    let dir = scratch("cli-convert");
    let html = dir.join("ligo.friendly.html");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-m",
        "friendly",
        "--fonts",
        "system",
        "-j",
        "1",
        "-o",
        html.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(text.contains(r#"<meta name="generator" content="kakemono (friendly)">"#));
    assert!(text.contains("Converted from PDF by kakemono · friendly mode<"));
}

#[test]
fn convert_writes_a_word_document_when_asked() {
    let dir = scratch("cli-docx");
    // `-o x.docx` is enough to choose the format.
    let docx = dir.join("ligo.docx");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", docx.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let data = std::fs::read(&docx).unwrap();
    assert!(data.starts_with(b"PK\x03\x04"), "a ZIP archive");
    assert!(String::from_utf8_lossy(&data).contains("word/document.xml"));

    // `--format docx` with a directory gives `<stem>.docx`.
    let out = kakemono(&["convert", LIGO, "-j", "1", "-f", "docx", "-o", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("1602.03837v1.docx").is_file());

    let all = kakemono(&["convert", LIGO, "--all", "-f", "docx", "-o", dir.to_str().unwrap()]);
    assert!(!all.status.success());
    assert!(String::from_utf8_lossy(&all.stderr).contains("--all"));
}

#[test]
fn convert_writes_an_epub_book() {
    let dir = scratch("cli-epub");
    // `-o x.epub` is enough to choose the format.
    let epub = dir.join("ligo.epub");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", epub.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let data = std::fs::read(&epub).unwrap();
    // The `mimetype` entry comes first, stored, as the format requires.
    assert!(data.starts_with(b"PK\x03\x04"), "a ZIP archive");
    assert_eq!(&data[30..38], b"mimetype");
    assert_eq!(&data[38..58], b"application/epub+zip");
    let text = String::from_utf8_lossy(&data);
    assert!(text.contains("EPUB/package.opf") && text.contains("EPUB/nav.xhtml"));

    // `--format epub` with a directory gives `<stem>.epub`.
    let out = kakemono(&["convert", LIGO, "-j", "1", "-f", "epub", "-o", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("1602.03837v1.epub").is_file());

    // The book holds its pictures.
    let files = kakemono(&["convert", LIGO, "--images", "files", "-o", epub.to_str().unwrap()]);
    assert!(!files.status.success());
    assert!(String::from_utf8_lossy(&files.stderr).contains("--images files"));
}

#[test]
fn convert_writes_markdown_with_an_image_folder() {
    let dir = scratch("cli-markdown");
    // `-o x.md` is enough to choose the format; pictures go to a folder.
    let md = dir.join("ligo.md");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--image-dir",
        "images",
        "-o",
        md.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&md).unwrap();
    assert!(text.starts_with("Selected for a Viewpoint"), "{}", &text[..200]);
    assert!(text.contains("\n# Observation of Gravitational Waves from a Binary Black Hole Merger\n"));
    assert!(text.contains("](images/001-fig.png)"));
    assert!(dir.join("images/001-fig.png").is_file());

    // `--images inline` embeds them instead.
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "-f",
        "md",
        "--images",
        "inline",
        "-o",
        dir.join("inline").to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(dir.join("inline/1602.03837v1.md")).unwrap();
    assert!(text.contains("](data:image/png;base64,"));
    assert!(!dir.join("inline/1602.03837v1_assets").exists());

    let outside = kakemono(&["convert", LIGO, "--image-dir", "../x", "-o", md.to_str().unwrap()]);
    assert!(!outside.status.success());
}

#[test]
fn markdown_mode_chooses_how_tables_are_written() {
    let dir = scratch("cli-markdown-mode");
    let md = dir.join("ligo.md");
    let convert = |mode: &str| {
        let out = kakemono(&["convert", LIGO, "-j", "1", "-m", mode, "-o", md.to_str().unwrap()]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        std::fs::read_to_string(&md).unwrap()
    };
    // Table I of the LIGO paper has no header row: medium keeps it as an
    // HTML table, friendly adapts it to a pipe table with an empty header.
    let medium = convert("medium");
    assert!(medium.contains("<tr><td>Primary black hole mass</td>"));
    let friendly = convert("friendly");
    assert!(!friendly.contains("<table>"));
    assert!(friendly.contains("|  |  |\n| --- | --- |\n| Primary black hole mass | "));
    // Markdown has no pages to keep.
    let hard = kakemono(&["convert", LIGO, "-m", "hard-95", "-o", md.to_str().unwrap()]);
    assert!(!hard.status.success());
    assert!(String::from_utf8_lossy(&hard.stderr).contains("friendly or medium"));
}

#[test]
fn convert_writes_latex_that_compiles() {
    let dir = scratch("cli-latex");
    // `-o x.tex` is enough to choose the format; pictures go to a folder.
    let tex = dir.join("ligo.tex");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", tex.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&tex).unwrap();
    assert!(text.contains("\\documentclass[11pt]{article}"));
    assert!(
        text.contains("{\\LARGE\\bfseries Observation of Gravitational Waves from a Binary Black Hole Merger\\par}")
    );
    assert!(text.contains("{ligo_assets/001-fig.png}"));
    assert!(dir.join("ligo_assets/001-fig.png").is_file());
    assert!(text.ends_with("\\end{document}\n"));

    // LaTeX cannot embed pictures.
    let inline = kakemono(&[
        "convert",
        LIGO,
        "-f",
        "tex",
        "--images",
        "inline",
        "-o",
        tex.to_str().unwrap(),
    ]);
    assert!(!inline.status.success());
    assert!(String::from_utf8_lossy(&inline.stderr).contains("--images inline"));

    // Compiled when pdfLaTeX is installed (it is not needed to build).
    let compiled = Command::new("pdflatex")
        .args(["-interaction=nonstopmode", "-halt-on-error", "ligo.tex"])
        .current_dir(&dir)
        .output();
    match compiled {
        Ok(out) => assert!(
            out.status.success() && dir.join("ligo.pdf").is_file(),
            "pdflatex failed:\n{}",
            String::from_utf8_lossy(&out.stdout)
        ),
        Err(err) => eprintln!("pdflatex not run ({err}): the LaTeX output was not compiled"),
    }
}

/// Runs `typst compile` on `file` in `dir`, when Typst is installed: the
/// output is a PDF. Returns whether it ran.
fn compile_typst(dir: &Path, file: &str) -> bool {
    match Command::new("typst").args(["compile", file]).current_dir(dir).output() {
        Ok(out) => {
            assert!(
                out.status.success(),
                "typst failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            true
        }
        Err(err) => {
            eprintln!("typst not run ({err}): the Typst output was not compiled");
            false
        }
    }
}

#[test]
fn convert_writes_typst_that_compiles() {
    let dir = scratch("cli-typst");
    // `-o x.typ` is enough to choose the format; pictures go to a folder.
    let typ = dir.join("ligo.typ");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", typ.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&typ).unwrap();
    assert!(text.contains("#let doc-layout = \"article\""));
    assert!(text.contains("#kakemono-title[Observation of Gravitational Waves from a Binary Black Hole Merger]"));
    assert!(text.contains("\"ligo_assets/001-fig.png\""));
    assert!(dir.join("ligo_assets/001-fig.png").is_file());
    if compile_typst(&dir, "ligo.typ") {
        assert!(dir.join("ligo.pdf").is_file(), "typst wrote no PDF");
    }

    // The layout can be chosen, for Typst only; Typst cannot embed pictures.
    let book = dir.join("book.typ");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--layout",
        "book",
        "-o",
        book.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        std::fs::read_to_string(&book)
            .unwrap()
            .contains("#let doc-layout = \"book\"")
    );
    if compile_typst(&dir, "book.typ") {
        assert!(dir.join("book.pdf").is_file(), "typst wrote no PDF");
    }
    let md = dir.join("ligo.md");
    let wrong = kakemono(&["convert", LIGO, "--layout", "book", "-o", md.to_str().unwrap()]);
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("--layout"));
    let inline = kakemono(&[
        "convert",
        LIGO,
        "-f",
        "typst",
        "--images",
        "inline",
        "-o",
        typ.to_str().unwrap(),
    ]);
    assert!(!inline.status.success());
    assert!(String::from_utf8_lossy(&inline.stderr).contains("--images inline"));
}

#[test]
fn word_document_can_also_write_its_pictures() {
    let dir = scratch("cli-docx-images");
    let docx = dir.join("ligo.docx");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--images",
        "files",
        "-o",
        docx.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let pictures: Vec<_> = std::fs::read_dir(dir.join("ligo_assets")).unwrap().collect();
    assert_eq!(pictures.len(), 5, "4 figures and 1 formula");
    // The pictures stay in the document too.
    assert!(String::from_utf8_lossy(&std::fs::read(&docx).unwrap()).contains("word/media/image5.png"));
}

#[test]
fn formula_reports_a_picture_it_cannot_read() {
    let dir = scratch("cli-formula");
    let (one, two) = (dir.join("one.png"), dir.join("two.png"));
    blank_picture(&one);
    blank_picture(&two);
    let (one, two) = (one.to_str().unwrap(), two.to_str().unwrap());

    let single = kakemono(&["formula", one]);
    assert!(!single.status.success());
    assert!(String::from_utf8_lossy(&single.stderr).contains("cannot read the formula"));

    let several = kakemono(&["formula", one, two]);
    assert!(several.status.success());
    assert_eq!(String::from_utf8_lossy(&several.stdout).lines().count(), 2);

    let scores = kakemono(&["formula", "--scores", one]);
    assert!(scores.status.success());
    assert!(String::from_utf8_lossy(&scores.stdout).contains("NaN"));
}

/// Runs a TeX engine on `file` in `dir`, when it is installed: the output is
/// a PDF. Returns whether the engine ran.
fn compile_tex(engine: &str, dir: &Path, file: &str) -> bool {
    match Command::new(engine)
        .args(["-interaction=nonstopmode", "-halt-on-error", file])
        .current_dir(dir)
        .output()
    {
        Ok(out) => {
            assert!(
                out.status.success(),
                "{engine} failed:\n{}",
                String::from_utf8_lossy(&out.stdout)
            );
            true
        }
        Err(err) => {
            eprintln!("{engine} not run ({err}): the LaTeX output was not compiled");
            false
        }
    }
}

/// The editable JSON is written with `-o x.json`, applied back with
/// `--content`; edited Vietnamese text (letters that pdfLaTeX's T1 fonts
/// lack) next to Polish (letters that T5 lacks) compiles with pdfLaTeX and
/// XeLaTeX.
#[test]
fn edited_json_gives_latex_that_compiles_in_vietnamese() {
    let dir = scratch("cli-json-vi");
    let json = dir.join("ligo.json");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", json.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("ligo_assets/001-fig.png").is_file());
    let mut content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    for block in content["blocks"].as_array_mut().unwrap() {
        match block["type"].as_str() {
            Some("title") => block["text"] = "Quan sát sóng hấp dẫn từ sự sáp nhập của một hệ hai lỗ đen".into(),
            Some("heading") => block["text"] = "Giới thiệu — Łódź, Straße, œuvre, ặ ữ ỹ Ư".into(),
            _ => {}
        }
    }
    let edited = dir.join("ligo.vi.json");
    std::fs::write(&edited, serde_json::to_string(&content).unwrap()).unwrap();

    let tex = dir.join("vi.tex");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--content",
        edited.to_str().unwrap(),
        "-o",
        tex.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&tex).unwrap();
    assert!(text.contains("Quan sát sóng hấp dẫn"));
    assert!(text.contains("\\usepackage[T5,T1]{fontenc}"));
    assert!(text.contains("\\DeclareUnicodeCharacter{1EB7}{\\kakemonovn{\\d{\\abreve}}}"));
    // Letters that T5 has are no longer replaced by a question mark.
    assert!(!text.contains("\\DeclareUnicodeCharacter{1EB7}{\\kakemonomissing}"));
    for engine in ["pdflatex", "xelatex"] {
        let _ = std::fs::remove_file(dir.join("vi.pdf"));
        if compile_tex(engine, &dir, "vi.tex") {
            assert!(dir.join("vi.pdf").is_file(), "{engine} wrote no PDF");
        }
    }

    // In Typst, every paragraph translated, with a translator's note, which
    // is a footnote; the language is Vietnamese.
    let mut noted = content.clone();
    for block in noted["blocks"].as_array_mut().unwrap() {
        if block["type"] == "paragraph" {
            block["text"] =
                "Sóng hấp dẫn<note>Gravitational waves: <i>sóng hấp dẫn</i>.</note> được dự đoán từ năm 1916.".into();
        }
    }
    std::fs::write(&edited, serde_json::to_string(&noted).unwrap()).unwrap();
    let typ = dir.join("vi.typ");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--content",
        edited.to_str().unwrap(),
        "-o",
        typ.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&typ).unwrap();
    assert!(text.contains("#let lang = \"vi\""));
    assert!(text.contains("Sóng hấp dẫn#footnote[Gravitational waves: #emph[sóng hấp dẫn];.] được dự đoán"));
    if compile_typst(&dir, "vi.typ") {
        assert!(dir.join("vi.pdf").is_file(), "typst wrote no PDF");
    }

    // A JSON file of another PDF, or the --json document, is refused.
    let mut other = content.clone();
    other["source"]["sha256"] = "0".repeat(64).into();
    std::fs::write(&edited, serde_json::to_string(&other).unwrap()).unwrap();
    let out = kakemono(&[
        "convert",
        LIGO,
        "--content",
        edited.to_str().unwrap(),
        "-o",
        tex.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("another file"));
    let hard = kakemono(&["convert", LIGO, "-m", "hard", "--content", json.to_str().unwrap()]);
    assert!(!hard.status.success());
    assert!(String::from_utf8_lossy(&hard.stderr).contains("hard mode"));
}

#[test]
fn convert_writes_chunks_as_json_lines() {
    let dir = scratch("cli-chunks");
    // `-o x.jsonl` is enough to choose the format.
    let file = dir.join("ligo.jsonl");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--chunk-tokens",
        "128",
        "-o",
        file.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let chunks: Vec<serde_json::Value> = std::fs::read_to_string(&file)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(chunks.len() > 10);
    assert!(chunks.iter().all(|chunk| chunk["tokens"].as_u64().unwrap() <= 128));
    assert!(
        chunks
            .iter()
            .any(|chunk| chunk["text"].as_str().unwrap().starts_with("I. INTRODUCTION\n\n"))
    );

    // `--format chunks` with a directory gives `<stem>.chunks.jsonl`.
    let out = kakemono(&["convert", LIGO, "-j", "1", "-f", "chunks", "-o", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("1602.03837v1.chunks.jsonl").is_file());

    // A Word document gives chunks too.
    let word = dir.join("sample.jsonl");
    let out = kakemono(&["convert", WORD_SAMPLE, "-o", word.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        std::fs::read_to_string(&word)
            .unwrap()
            .contains("\"text\":\"Abstract\\n\\n")
    );

    // A tokenizer counts the tokens of chunks only.
    let html = kakemono(&[
        "convert",
        LIGO,
        "--tokenizer",
        "o200k_base",
        "-o",
        dir.join("x.html").to_str().unwrap(),
    ]);
    assert!(!html.status.success());
    assert!(String::from_utf8_lossy(&html.stderr).contains("--tokenizer"));
}

#[cfg(feature = "openai-tokenizers")]
#[test]
fn chunks_can_be_sized_by_an_openai_tokenizer() {
    let dir = scratch("cli-chunks-openai");
    let file = dir.join("ligo.jsonl");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--tokenizer",
        "cl100k_base",
        "-o",
        file.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("tokens,") && !stderr.contains("estimated"), "{stderr}");
}

/// The sample Word document of `tests/data/word`.
const WORD_SAMPLE: &str = "tests/data/word/sample.docx";

#[test]
fn word_document_converts_to_friendly_html() {
    let dir = scratch("cli-word");
    let html = dir.join("sample.friendly.html");
    let out = kakemono(&[
        "convert",
        WORD_SAMPLE,
        "--fonts",
        "system",
        "-o",
        html.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("read docx document"));
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(text.contains("Converted from Word by kakemono · friendly mode"));
}

#[test]
fn word_document_has_every_mode() {
    let dir = scratch("cli-word-modes");
    let out = kakemono(&[
        "convert",
        WORD_SAMPLE,
        "--all",
        "--fonts",
        "system",
        "-o",
        dir.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut written: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(
        written,
        [
            "sample.friendly.html",
            "sample.hard-95.html",
            "sample.hard.html",
            "sample.medium.html"
        ]
    );
    // hard and hard-95 show the pages Word would print; medium shows Word's
    // formatting on one continuous sheet.
    let hard95 = std::fs::read_to_string(dir.join("sample.hard-95.html")).unwrap();
    assert!(hard95.contains("pages") || hard95.contains("page"));
    let medium = std::fs::read_to_string(dir.join("sample.medium.html")).unwrap();
    assert!(medium.contains("class=\"sheet\""), "medium is one sheet");
    assert!(medium.contains("font-family:"), "medium keeps Word's fonts");
}

/// The sample workbook of `tests/data/excel`.
const EXCEL_SAMPLE: &str = "tests/data/excel/sample.xlsx";

#[test]
fn workbook_converts_to_markdown_tables() {
    let dir = scratch("cli-excel-md");
    let md = dir.join("sample.md");
    let out = kakemono(&["convert", EXCEL_SAMPLE, "-o", md.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("read xlsx document"));
    let text = std::fs::read_to_string(&md).unwrap();
    assert!(text.contains("| **Year** |"), "{text}");
    assert!(text.contains("| 1995 | 1995-01-01 |"), "{text}");
}

/// The `header_rows` of the first table of the JSON written for the sample
/// workbook (the `Prices` sheet).
fn prices_header_rows(extra: &[&str], name: &str) -> u64 {
    let dir = scratch(name);
    let json = dir.join("sample.json");
    let mut args = vec!["convert", EXCEL_SAMPLE];
    args.extend_from_slice(extra);
    args.extend(["-o", json.to_str().unwrap()]);
    let out = kakemono(&args);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
    value["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|block| block.get("table"))
        .expect("a table")["header_rows"]
        .as_u64()
        .unwrap()
}

#[test]
fn header_rows_option_sets_the_header_of_workbook_tables() {
    assert_eq!(prices_header_rows(&[], "cli-excel-hdr-auto"), 1);
    assert_eq!(prices_header_rows(&["--header-rows", "0"], "cli-excel-hdr-0"), 0);
    assert_eq!(prices_header_rows(&["--header-rows", "2"], "cli-excel-hdr-2"), 2);
}

#[test]
fn workbook_is_written_as_pdf() {
    let dir = scratch("cli-excel-pdf");
    let pdf = dir.join("sample.pdf");
    let out = kakemono(&["convert", EXCEL_SAMPLE, "-o", pdf.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
}

#[test]
fn workbook_has_every_html_mode() {
    let dir = scratch("cli-excel-modes");
    let out = kakemono(&[
        "convert",
        EXCEL_SAMPLE,
        "--all",
        "--fonts",
        "system",
        "-o",
        dir.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    for mode in ["hard", "hard-95", "medium", "friendly"] {
        let html = std::fs::read_to_string(dir.join(format!("sample.{mode}.html"))).unwrap();
        assert!(html.contains("Prices"), "{mode}");
    }
}

#[test]
fn header_rows_needs_a_workbook_or_is_ignored_for_other_inputs() {
    // The option only applies to workbooks: a PDF is converted as usual.
    let dir = scratch("cli-excel-hdr-pdf");
    let md = dir.join("ligo.md");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-j",
        "1",
        "--header-rows",
        "1",
        "-o",
        md.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// Runs `kakemono` with `args` from the folder `dir`.
fn kakemono_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kakemono"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the kakemono executable runs")
}

/// The files of a ZIP package (a `.docx`): (name, contents).
fn zip_parts(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let le16 = |at: usize| usize::from(u16::from_le_bytes([zip[at], zip[at + 1]]));
    let le32 = |at: usize| u32::from_le_bytes(zip[at..at + 4].try_into().unwrap()) as usize;
    let mut parts = Vec::new();
    let mut at = 0;
    while zip[at..].starts_with(b"PK\x03\x04") {
        let (method, size, name_len, extra_len) = (le16(at + 8), le32(at + 18), le16(at + 26), le16(at + 28));
        let name = String::from_utf8(zip[at + 30..at + 30 + name_len].to_vec()).unwrap();
        let start = at + 30 + name_len + extra_len;
        let raw = &zip[start..start + size];
        let data = if method == 8 {
            let mut out = Vec::new();
            flate2::read::DeflateDecoder::new(raw).read_to_end(&mut out).unwrap();
            out
        } else {
            raw.to_vec()
        };
        parts.push((name, data));
        at = start + size;
    }
    parts
}

/// The colour of the pixel in the middle of a picture file.
fn middle_pixel(data: &[u8]) -> Option<[u8; 3]> {
    let picture = image::load_from_memory(data).ok()?.to_rgb8();
    Some(picture.get_pixel(picture.width() / 2, picture.height() / 2).0)
}

/// A 10 by 10 PNG.
fn square_png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(10, 10, image::Rgb([0, 128, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// The LIGO paper as an editable JSON in `dir`, with replacements: an SVG
/// of the size of the first figure's picture, a missing file for the
/// second, a square PNG for the wide third one, and a PNG on an equation.
/// Returns the edited JSON's path and the SVG.
fn ligo_with_replacements(dir: &Path) -> (PathBuf, String) {
    let json = dir.join("ligo.json");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", json.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    let blocks = content["blocks"].as_array().unwrap();
    let index_of = |kind: &str, nth: usize| {
        blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block["type"] == kind)
            .nth(nth)
            .unwrap()
            .0
    };
    let (first, second, third, equation) = (
        index_of("figure", 0),
        index_of("figure", 1),
        index_of("figure", 2),
        index_of("equation", 0),
    );
    let picture = dir.join(blocks[first]["image"].as_str().unwrap());
    let (width, height) = image::image_dimensions(picture).unwrap();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><rect width="{width}" height="{height}" fill="#eef"/><text x="10" y="40" font-size="30">Hình mới</text></svg>"##
    );
    std::fs::create_dir_all(dir.join("vi")).unwrap();
    std::fs::write(dir.join("vi/fig1.svg"), &svg).unwrap();
    std::fs::write(dir.join("vi/square.png"), square_png()).unwrap();
    content["blocks"][first]["replace_image"] = "vi/fig1.svg".into();
    content["blocks"][second]["replace_image"] = "vi/missing.png".into();
    content["blocks"][third]["replace_image"] = "vi/square.png".into();
    content["blocks"][equation]["replace_image"] = "vi/square.png".into();
    let edited = dir.join("ligo.vi.json");
    std::fs::write(&edited, serde_json::to_string(&content).unwrap()).unwrap();
    (edited, svg)
}

/// A figure's `replace_image`, a path relative to the JSON's folder,
/// replaces its picture in Markdown, Word and friendly HTML; a missing
/// file, a picture of another shape and a block that is not a figure are
/// warnings.
#[test]
fn replace_image_swaps_a_figure_in_every_format() {
    let dir = scratch("cli-replace");
    let (edited, _) = ligo_with_replacements(&dir);
    let edited = edited.to_str().unwrap();
    let elsewhere = std::env::temp_dir();

    let md = dir.join("out/x.md");
    let out = kakemono_in(
        &elsewhere,
        &["convert", ligo_abs(), "--content", edited, "-o", md.to_str().unwrap()],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("missing.png"), "{stderr}");
    assert!(stderr.contains("aspect"), "{stderr}");
    assert!(stderr.contains("not a figure"), "{stderr}");
    let text = std::fs::read_to_string(&md).unwrap();
    assert!(text.contains(".svg)"), "the replaced figure is an SVG file: {text}");

    let docx = dir.join("out/x.docx");
    let out = kakemono_in(
        &elsewhere,
        &["convert", ligo_abs(), "--content", edited, "-o", docx.to_str().unwrap()],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    // The SVG, drawn as a PNG: its light blue fill is in the middle.
    let parts = zip_parts(&std::fs::read(&docx).unwrap());
    assert!(
        parts
            .iter()
            .any(|(name, data)| name.starts_with("word/media/") && middle_pixel(data) == Some([238, 238, 255]))
    );

    let html = dir.join("out/x.friendly.html");
    let out = kakemono_in(
        &elsewhere,
        &[
            "convert",
            ligo_abs(),
            "-m",
            "friendly",
            "--content",
            edited,
            "-o",
            html.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read_to_string(&html).unwrap().contains("data:image/svg+xml"));
}

/// The LIGO paper's absolute path, for commands run from another folder.
fn ligo_abs() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/1602.03837v1.pdf")
}

/// In hard-95, a replaced figure is drawn over its box, and the old text of
/// the figure (its transparent copy) is gone.
#[test]
fn hard95_draws_a_replaced_figure_over_its_box_without_its_old_text() {
    let dir = scratch("cli-replace-hard95");
    let (edited, _) = ligo_with_replacements(&dir);
    let content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&edited).unwrap()).unwrap();
    let id_of = |file: &str| {
        content["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|block| block["type"] == "figure" && block["replace_image"] == file)
            .unwrap()["id"]
            .as_u64()
            .unwrap()
    };
    // The first figure has no text of its own; the third (the square PNG) has.
    let (replaced, with_text) = (id_of("vi/fig1.svg"), id_of("vi/square.png"));
    let html = dir.join("x.hard-95.html");
    let out = kakemono(&[
        "convert",
        LIGO,
        "-m",
        "hard-95",
        "--content",
        edited.to_str().unwrap(),
        "-o",
        html.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let html = std::fs::read_to_string(&html).unwrap();
    assert!(html.contains(&format!(r#"data-kind="figure-picture" data-block="{replaced}""#)));
    assert!(html.contains(&format!(r#"data-kind="figure-picture" data-block="{with_text}""#)));
    assert!(!html.contains(&format!(r#"data-kind="figure-text" data-block="{with_text}""#)));
    assert!(html.contains("data:image/svg+xml"));
}

/// `render-svg` draws an SVG as a PNG of its size times `--scale`, with a
/// picture it names by a path relative to the SVG; a file that is not an
/// SVG is an error that says so.
#[test]
fn render_svg_writes_a_png_of_the_scaled_size() {
    let dir = scratch("cli-render-svg");
    std::fs::write(dir.join("square.png"), square_png()).unwrap();
    std::fs::write(
        dir.join("a.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="20"><image href="square.png" width="20" height="20"/></svg>"#,
    )
    .unwrap();
    let png = dir.join("a.png");
    let out = kakemono_in(
        &std::env::temp_dir(),
        &[
            "render-svg",
            dir.join("a.svg").to_str().unwrap(),
            "-o",
            png.to_str().unwrap(),
            "--scale",
            "2",
        ],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(image::image_dimensions(&png).unwrap(), (80, 40));
    // The picture it names is drawn: the left half is not white.
    let pixel = image::open(&png).unwrap().to_rgb8().get_pixel(10, 20).0;
    assert_eq!(pixel, [0, 128, 255]);

    std::fs::write(dir.join("bad.svg"), "not svg").unwrap();
    let out = kakemono(&[
        "render-svg",
        dir.join("bad.svg").to_str().unwrap(),
        "-o",
        dir.join("b.png").to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot read"));
}

/// The LIGO paper as an editable JSON in `dir`, with the first figure's
/// `replace_image` set to `value`; returns the edited JSON's path and the
/// figure's picture size (pixels of kakemono's own picture of it).
fn ligo_with_one_replacement(dir: &Path, value: &str) -> (PathBuf, (u32, u32)) {
    let json = dir.join("ligo.json");
    let out = kakemono(&["convert", LIGO, "-j", "1", "-o", json.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    let figure = content["blocks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|block| block["type"] == "figure")
        .unwrap();
    let size = image::image_dimensions(dir.join(figure["image"].as_str().unwrap())).unwrap();
    figure["replace_image"] = value.into();
    let edited = dir.join("ligo.vi.json");
    std::fs::write(&edited, serde_json::to_string(&content).unwrap()).unwrap();
    (edited, size)
}

/// An SVG too large to draw is refused with a warning, and the Word
/// document is still written, with the figure's own picture.
#[test]
fn a_huge_replacement_svg_is_refused_and_the_conversion_succeeds() {
    let dir = scratch("cli-replace-huge");
    std::fs::write(
        dir.join("huge.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="400000" height="400000"/>"#,
    )
    .unwrap();
    let (edited, _) = ligo_with_one_replacement(&dir, "huge.svg");
    let docx = dir.join("x.docx");
    let out = kakemono(&[
        "convert",
        LIGO,
        "--content",
        edited.to_str().unwrap(),
        "-o",
        docx.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("too large"));
    assert!(docx.is_file());
}

/// A picture that a replacement SVG names by a path relative to the SVG is
/// found whatever folder kakemono runs from, and kept inside the SVG.
#[test]
fn a_replacement_svg_keeps_the_pictures_it_names() {
    let dir = scratch("cli-replace-href");
    std::fs::create_dir_all(dir.join("vi")).unwrap();
    std::fs::write(dir.join("vi/square.png"), square_png()).unwrap();
    let (edited, (width, height)) = ligo_with_one_replacement(&dir, "vi/fig.svg");
    std::fs::write(
        dir.join("vi/fig.svg"),
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><image href="square.png" width="{width}" height="{height}"/></svg>"#
        ),
    )
    .unwrap();
    let md = dir.join("out/x.md");
    let out = kakemono_in(
        &std::env::temp_dir(),
        &[
            "convert",
            ligo_abs(),
            "--content",
            edited.to_str().unwrap(),
            "-o",
            md.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let svg = std::fs::read_dir(dir.join("out/x_assets"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "svg"))
        .expect("the replaced figure is an SVG file");
    // Drawn, the SVG shows the square picture it names.
    let png = kakemono::backend::svg_to_png(&std::fs::read_to_string(svg).unwrap(), 1.0).unwrap();
    assert_eq!(middle_pixel(&png), Some([0, 128, 255]));
}

/// A replacement of another shape than the figure's box is fitted into it,
/// not stretched: in Word, the picture has the box's shape, the
/// replacement centred in it.
#[test]
fn a_replacement_of_another_shape_is_fitted_not_stretched() {
    let dir = scratch("cli-replace-shape");
    std::fs::write(dir.join("square.png"), square_png()).unwrap();
    let (edited, (width, height)) = ligo_with_one_replacement(&dir, "square.png");
    let docx = dir.join("x.docx");
    let out = kakemono(&[
        "convert",
        LIGO,
        "--content",
        edited.to_str().unwrap(),
        "-o",
        docx.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let box_aspect = width as f32 / height as f32;
    let parts = zip_parts(&std::fs::read(&docx).unwrap());
    let fitted = parts
        .iter()
        .filter(|(name, _)| name.starts_with("word/media/"))
        .any(|(_, data)| {
            image::load_from_memory(data).is_ok_and(|picture| {
                let aspect = picture.width() as f32 / picture.height() as f32;
                (aspect / box_aspect - 1.0).abs() < 0.02
                    && picture.to_rgb8().get_pixel(picture.width() / 2, picture.height() / 2).0 == [0, 128, 255]
            })
        });
    assert!(fitted, "no picture of the box's shape with the square in its middle");
}

/// A Word document laid out as a PDF shows the text of `--content`.
#[test]
fn word_pdf_shows_the_edited_text() {
    let dir = scratch("cli-word-pdf-content");
    let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/word/sample.docx");
    let json = dir.join("sample.json");
    assert!(
        kakemono(&["convert", sample, "-o", json.to_str().unwrap()])
            .status
            .success()
    );
    let mut content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    let heading = content["blocks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|block| block["type"] == "heading")
        .unwrap();
    heading["text"] = "An edited heading".into();
    let edited = dir.join("sample.vi.json");
    std::fs::write(&edited, serde_json::to_string(&content).unwrap()).unwrap();
    let pdf = dir.join("sample.vi.pdf");
    let out = kakemono(&[
        "convert",
        sample,
        "--content",
        edited.to_str().unwrap(),
        "-o",
        pdf.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lines = kakemono(&["lines", pdf.to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&lines.stdout).contains("An edited heading"));
}

/// The mark that [`edited_content`] puts before the text it edits; its ASCII
/// start is what a test looks for in a PDF, whatever the fonts installed.
const EDIT_MARK: &str = "Edited: Đã sửa 漢字";

/// Writes the content of `sample` with [`EDIT_MARK`] before the text of its
/// titles, headings and paragraphs, and returns the path of that file.
fn edited_content(dir: &Path, sample: &str) -> String {
    let json = dir.join("content.json");
    let out = kakemono(&["convert", sample, "-o", json.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut content: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    for block in content["blocks"].as_array_mut().unwrap() {
        if matches!(block["type"].as_str(), Some("title" | "heading" | "paragraph"))
            && let Some(text) = block["text"].as_str()
        {
            block["text"] = format!("{EDIT_MARK} {text}").into();
        }
    }
    let edited = dir.join("content.edited.json");
    std::fs::write(&edited, serde_json::to_string(&content).unwrap()).unwrap();
    edited.to_str().unwrap().to_string()
}

/// Whether the text file at `path` holds [`EDIT_MARK`].
fn shows_the_edits(path: &Path) -> bool {
    std::fs::read_to_string(path).unwrap().contains(EDIT_MARK)
}

/// The article before the name of a format: "an xlsx", "a docx".
fn article(format: &str) -> &'static str {
    if format == "xlsx" { "an" } else { "a" }
}

/// A Word document, a workbook and a presentation show their own layout in
/// every HTML mode but friendly: `--content` is refused there, and `--all`
/// leaves those modes out.
#[test]
fn content_is_refused_where_a_layout_would_drop_it() {
    for (format, sample) in [
        ("docx", "tests/data/word/sample.docx"),
        ("doc", "tests/data/word/sample.doc"),
        ("xlsx", "tests/data/excel/sample.xlsx"),
        ("pptx", "tests/data/powerpoint/sample.pptx"),
    ] {
        let dir = scratch(&format!("cli-content-{format}"));
        let edited = edited_content(&dir, sample);
        let html = dir.join("page.html");
        std::fs::write(&html, "an earlier page").unwrap();
        for mode in ["medium", "hard-95", "hard"] {
            let out = kakemono(&[
                "convert",
                sample,
                "--content",
                &edited,
                "-m",
                mode,
                "-o",
                html.to_str().unwrap(),
            ]);
            assert_eq!(out.status.code(), Some(1), "{format} {mode}");
            assert_eq!(
                String::from_utf8_lossy(&out.stderr),
                format!(
                    "error: the {mode} mode of {} {format} document shows its own layout: \
                     it cannot show edited text from --content; use -m friendly\n",
                    article(format)
                )
            );
            assert_eq!(std::fs::read_to_string(&html).unwrap(), "an earlier page");
        }
        let out = kakemono(&["convert", sample, "--content", &edited, "-o", html.to_str().unwrap()]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(shows_the_edits(&html), "{format} friendly");

        let all = dir.join("all");
        let out = kakemono(&[
            "convert",
            sample,
            "--content",
            &edited,
            "--all",
            "-o",
            all.to_str().unwrap(),
        ]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let note = format!(
            "hard, hard-95 and medium modes skipped: for {} {format} document they show the file's own layout, \
             not the edited text from --content",
            article(format)
        );
        assert!(String::from_utf8_lossy(&out.stderr).contains(&note), "{format}");
        let pages: Vec<PathBuf> = std::fs::read_dir(&all)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "html"))
            .collect();
        assert_eq!(pages, [all.join("sample.friendly.html")], "{format}");
        assert!(shows_the_edits(&pages[0]), "{format} --all");
    }
}

/// An EPUB book and a web page are always friendly: every mode shows the
/// edits of `--content`, and `--all` writes the four of them.
#[test]
fn content_reaches_every_mode_of_a_book_and_a_web_page() {
    for (format, sample) in [
        ("epub", "tests/data/epub/sample.epub"),
        ("html", "tests/data/html/sample.html"),
    ] {
        let dir = scratch(&format!("cli-content-{format}"));
        let edited = edited_content(&dir, sample);
        let all = dir.join("all");
        let out = kakemono(&[
            "convert",
            sample,
            "--content",
            &edited,
            "--all",
            "-o",
            all.to_str().unwrap(),
        ]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(!String::from_utf8_lossy(&out.stderr).contains("skipped"), "{format}");
        for mode in ["hard", "hard-95", "medium", "friendly"] {
            assert!(
                shows_the_edits(&all.join(format!("sample.{mode}.html"))),
                "{format} {mode}"
            );
            let html = dir.join(format!("{mode}.html"));
            let out = kakemono(&[
                "convert",
                sample,
                "--content",
                &edited,
                "-m",
                mode,
                "-o",
                html.to_str().unwrap(),
            ]);
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert!(shows_the_edits(&html), "{format} -m {mode}");
        }
    }
}

/// `--mode` says nothing about a Word or PDF output, so it does not make
/// `--content` refused there; Markdown shows the edits in `medium` too.
#[test]
fn mode_does_not_refuse_content_for_other_outputs() {
    let dir = scratch("cli-content-outputs");
    let sample = "tests/data/word/sample.docx";
    let edited = edited_content(&dir, sample);
    for (mode, name) in [("hard-95", "page.pdf"), ("hard", "page.docx"), ("medium", "page.md")] {
        let file = dir.join(name);
        let out = kakemono(&[
            "convert",
            sample,
            "--content",
            &edited,
            "-m",
            mode,
            "-o",
            file.to_str().unwrap(),
        ]);
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    }
    assert!(shows_the_edits(&dir.join("page.md")));
    let parts = zip_parts(&std::fs::read(dir.join("page.docx")).unwrap());
    let (_, body) = parts.iter().find(|(name, _)| name == "word/document.xml").unwrap();
    assert!(String::from_utf8_lossy(body).contains(EDIT_MARK));
    let lines = kakemono(&["lines", dir.join("page.pdf").to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&lines.stdout).contains("Edited:"));
}

/// With `--all`, a PDF leaves out the hard mode only.
#[test]
fn all_modes_of_a_pdf_leave_out_hard_with_content() {
    let dir = scratch("cli-content-pdf-all");
    let edited = edited_content(&dir, LIGO);
    let all = dir.join("all");
    let out = kakemono(&[
        "convert",
        LIGO,
        "--content",
        &edited,
        "--all",
        "-o",
        all.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("hard mode skipped: it cannot show edited text from --content")
    );
    for mode in ["hard-95", "medium", "friendly"] {
        let page = all.join(format!("1602.03837v1.{mode}.html"));
        assert!(shows_the_edits(&page), "{mode}");
    }
    assert!(!all.join("1602.03837v1.hard.html").exists());
}

#[test]
fn a_saved_page_is_read_at_its_address() {
    let dir = scratch("cli-base-url");
    let page = dir.join("saved.html");
    std::fs::write(
        &page,
        r##"<!doctype html><html><head><title>Saved - Example</title></head><body><article>
        <h1>Saved</h1><p>A page saved from the Web, with <a href="/other">a link</a> to another page
        of its site and <a href="#end">one to its end</a>.</p><h2 id="end">End</h2><p>The end of the page.</p>
        </article></body></html>"##,
    )
    .unwrap();
    let md = dir.join("saved.md");
    let out = kakemono(&[
        "convert",
        page.to_str().unwrap(),
        "--base-url",
        "https://example.org/a/saved.html",
        "-o",
        md.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(&md).unwrap();
    assert!(text.contains("[a link](https://example.org/other)"), "{text}");
    assert!(text.contains("[one to its end](#sec-end)"), "{text}");
    // Not a web page, or not an address: refused.
    let out = kakemono(&[
        "convert",
        LIGO,
        "--base-url",
        "https://example.org/",
        "-o",
        md.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    let out = kakemono(&[
        "convert",
        page.to_str().unwrap(),
        "--base-url",
        "example.org",
        "-o",
        md.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
}

/// The names and contents of the files of `dir`, its folders included.
fn files_of(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_of(&path));
        } else {
            files.push((path.clone(), std::fs::read(&path).unwrap_or_default()));
        }
    }
    files.sort();
    files
}

/// Runs `kakemono` in `dir` and checks that it refuses to write over `what`,
/// with every file of `dir` left as it was.
fn assert_refuses_to_overwrite(dir: &Path, args: &[&str], path: &str, what: &str) {
    let before = files_of(dir);
    let out = kakemono_in(dir, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {stderr}");
    let error = format!("error: {path} is {what}: give -o another name or folder\n");
    assert!(stderr.ends_with(&error), "{args:?}: {stderr}");
    assert_eq!(files_of(dir), before, "{args:?}");
}

/// Writes the content of `sample`, unedited, to `json` in `dir`.
fn export_json(dir: &Path, sample: &str, json: &str) {
    let out = kakemono_in(dir, &["convert", sample, "-o", json]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// A copy of the Word and EPUB samples in a fresh folder.
fn folder_with_documents(name: &str) -> PathBuf {
    let dir = scratch(name);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (from, to) in [
        ("tests/data/word/sample.docx", "sample.docx"),
        ("tests/data/epub/sample.epub", "sample.epub"),
    ] {
        std::fs::copy(repo.join(from), dir.join(to)).unwrap();
    }
    dir
}

#[test]
fn an_output_never_replaces_the_input() {
    let dir = folder_with_documents("cli-overwrite-input");
    let input = "the input file";
    assert_refuses_to_overwrite(&dir, &["convert", "sample.docx", "-f", "docx"], "sample.docx", input);
    assert_refuses_to_overwrite(&dir, &["convert", "sample.epub", "-f", "epub"], "sample.epub", input);
    std::fs::create_dir(dir.join("sub")).unwrap();
    for output in [
        "sample.docx",
        "./sample.docx",
        "sub/../sample.docx",
        "new/../sample.docx",
    ] {
        let args = ["convert", "sample.docx", "-f", "docx", "-o", output];
        assert_refuses_to_overwrite(&dir, &args, output, input);
    }
    std::fs::hard_link(dir.join("sample.docx"), dir.join("hard.md")).unwrap();
    let args = ["convert", "sample.docx", "-o", "hard.md"];
    assert_refuses_to_overwrite(&dir, &args, "hard.md", input);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("sample.docx", dir.join("link.html")).unwrap();
        let args = ["convert", "sample.docx", "-o", "link.html"];
        assert_refuses_to_overwrite(&dir, &args, "link.html", input);
    }
}

#[test]
fn an_output_never_replaces_the_content_file() {
    let dir = folder_with_documents("cli-overwrite-content");
    export_json(&dir, "sample.docx", "sample.json");
    let content = "the --content file";
    // By its default name, by -o, and as the file of --json, before which
    // nothing else is written either.
    for args in [
        &["convert", "sample.docx", "--content", "sample.json", "-f", "json"][..],
        &[
            "convert",
            "sample.docx",
            "--content",
            "sample.json",
            "-o",
            "sample.json",
        ],
        &[
            "convert",
            "sample.docx",
            "--content",
            "sample.json",
            "--json",
            "-o",
            "page.html",
        ],
    ] {
        assert_refuses_to_overwrite(&dir, args, "sample.json", content);
    }
    // Another name for -o would not move the file of --json: that is said.
    let note = "note: --json writes sample.json whatever -o is named: give another folder, or leave out --json";
    for (args, noted) in [
        (&["--json", "-o", "page.html"][..], true),
        (&["-o", "sample.json"], false),
    ] {
        let given = ["convert", "sample.docx", "--content", "sample.json"];
        let out = kakemono_in(&dir, &[&given[..], args].concat());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(stderr.contains(note), noted, "{args:?}: {stderr}");
    }
}

/// `..` after a symbolic link to a folder is the parent of the folder it
/// points to, also when a folder before it is still to be made.
#[cfg(unix)]
#[test]
fn a_path_through_a_linked_folder_never_replaces_the_input() {
    let dir = scratch("cli-overwrite-linked-folder");
    std::fs::create_dir_all(dir.join("real/deep")).unwrap();
    std::fs::create_dir_all(dir.join("work")).unwrap();
    std::os::unix::fs::symlink("../real/deep", dir.join("work/link")).unwrap();
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/word/sample.docx");
    std::fs::copy(&sample, dir.join("real/sample.docx")).unwrap();
    let output = "link/new/../../sample.docx";
    let args = ["convert", "../real/sample.docx", "-f", "docx", "-o", output];
    let out = kakemono_in(&dir.join("work"), &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    let error = format!("error: {output} is the input file: give -o another name or folder\n");
    assert!(stderr.ends_with(&error), "{stderr}");
    let kept = std::fs::read(dir.join("real/sample.docx")).unwrap();
    assert_eq!(kept, std::fs::read(&sample).unwrap());
    assert!(!dir.join("real/deep/new").exists());

    // The output is a link to the input, broken until its folder is made.
    std::os::unix::fs::symlink("new/../../real/sample.docx", dir.join("work/again.docx")).unwrap();
    let output = "new/../again.docx";
    let args = ["convert", "../real/sample.docx", "-f", "docx", "-o", output];
    let out = kakemono_in(&dir.join("work"), &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    let kept = std::fs::read(dir.join("real/sample.docx")).unwrap();
    assert_eq!(kept, std::fs::read(&sample).unwrap());
}

/// A page is first written to `<name>.part`, which must not be a given file
/// either.
#[test]
fn the_temporary_file_of_a_page_never_replaces_a_given_file() {
    let dir = folder_with_documents("cli-overwrite-part");
    export_json(&dir, "sample.docx", "o.html.part.json");
    std::fs::rename(dir.join("o.html.part.json"), dir.join("o.html.part")).unwrap();
    let args = ["convert", "sample.docx", "--content", "o.html.part", "-o", "o.html"];
    assert_refuses_to_overwrite(&dir, &args, "o.html.part", "the --content file");
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/html/sample.html");
    std::fs::copy(page, dir.join("page.html.part")).unwrap();
    let args = ["convert", "page.html.part", "-o", "page.html"];
    assert_refuses_to_overwrite(&dir, &args, "page.html.part", "the input file");
}

#[test]
fn render_svg_never_replaces_its_input() {
    let dir = scratch("cli-render-svg-input");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#;
    std::fs::write(dir.join("a.svg"), svg).unwrap();
    let args = ["render-svg", "a.svg", "-o", "a.svg"];
    assert_refuses_to_overwrite(&dir, &args, "a.svg", "the input file");
}

#[test]
fn an_output_beside_the_given_files_is_written() {
    let dir = folder_with_documents("cli-overwrite-neighbours");
    export_json(&dir, "sample.docx", "content.json");
    let before = files_of(&dir);
    std::fs::create_dir(dir.join("out")).unwrap();
    for args in [
        &["convert", "sample.docx", "-f", "docx", "-o", "copy.docx"][..],
        &["convert", "sample.docx", "-f", "docx", "-o", "out"],
        &[
            "convert",
            "sample.docx",
            "--content",
            "content.json",
            "--all",
            "-o",
            "all",
        ],
        &[
            "convert",
            "sample.docx",
            "--content",
            "content.json",
            "--json",
            "-o",
            "out/page.html",
        ],
        // Again, over the files of the first run.
        &["convert", "sample.docx", "-f", "docx", "-o", "copy.docx"],
    ] {
        let out = kakemono_in(&dir, args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for (path, data) in before {
        assert_eq!(std::fs::read(&path).unwrap(), data, "{}", path.display());
    }
}

#[test]
fn all_with_a_file_as_output_says_to_name_a_folder() {
    let dir = folder_with_documents("cli-all-file");
    std::fs::write(dir.join("notes.txt"), "my notes").unwrap();
    let before = files_of(&dir);
    let out = kakemono_in(&dir, &["convert", "sample.docx", "--all", "-o", "notes.txt"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: --all writes several files, so -o must name a folder: notes.txt is a file\n"
    );
    assert_eq!(files_of(&dir), before);
    let out = kakemono_in(&dir, &["convert", "sample.docx", "--all", "-o", "pages"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("pages/sample.friendly.html").is_file());
}

#[test]
fn table_edits_that_cannot_appear_are_warned_about() {
    let dir = scratch("cli-content-tables-image");
    let ligo = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/1602.03837v1.pdf");
    export_json(&dir, ligo, "content.json");
    let warning = "its table is a picture here (--tables image), so edits to its cells do not appear";
    for (args, warned) in [
        (&["--content", "content.json", "--tables", "image"][..], true),
        (&["--content", "content.json"], false),
        (&["--tables", "image"], false),
    ] {
        let out = kakemono_in(&dir, &[&["convert", ligo, "-o", "page.md"], args].concat());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert_eq!(stderr.contains(warning), warned, "{args:?}: {stderr}");
    }
}

/// A page with an abstract, under the heading "Abstract".
const PAGE_WITH_ABSTRACT: &str = r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<title>A study of tides</title></head><body><article><h1>A study of tides</h1><h2>Abstract</h2>
<p>We measured the tides at three harbours over a full year and compared them with the tables that
sailors have used for a century. The tables remain accurate within a few centimetres.</p>
<h2>Introduction</h2><p>Tides are the regular rise and fall of the sea. They are caused by the pull of
the moon and the sun on the water of the oceans, and by the turning of the Earth.</p></article></body></html>"#;

#[test]
fn a_translated_abstract_heading_gets_no_second_label() {
    let dir = scratch("cli-content-abstract");
    std::fs::write(dir.join("page.html"), PAGE_WITH_ABSTRACT).unwrap();
    export_json(&dir, "page.html", "content.json");
    let json = std::fs::read_to_string(dir.join("content.json")).unwrap();
    let mut content: serde_json::Value = serde_json::from_str(&json).unwrap();
    let heading = content["blocks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|block| block["text"] == "Abstract")
        .expect("the page has an Abstract heading");
    heading["text"] = "Tóm tắt".into();
    std::fs::write(dir.join("edited.json"), content.to_string()).unwrap();
    for name in ["x.html", "x.md", "x.tex", "x.typ", "x.docx", "x.epub"] {
        let out = kakemono_in(&dir, &["convert", "page.html", "--content", "edited.json", "-o", name]);
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        let data = std::fs::read(dir.join(name)).unwrap();
        let text = if name.ends_with(".docx") || name.ends_with(".epub") {
            let parts = zip_parts(&data).into_iter();
            parts
                .filter(|(part, _)| part.ends_with("document.xml") || part.ends_with(".xhtml"))
                .map(|(_, data)| String::from_utf8_lossy(&data).into_owned())
                .collect()
        } else {
            String::from_utf8(data).unwrap()
        };
        assert!(text.contains("Tóm tắt"), "{name}");
        // The labels a renderer adds itself: the style sheet and the class
        // names say "abstract" in lower case or inside a name.
        for label in [
            ">Abstract<",
            "[Abstract]",
            "# Abstract",
            "**Abstract",
            "\\section*{Abstract}",
        ] {
            assert!(!text.contains(label), "{name}: {label}");
        }
        if name.ends_with(".tex") {
            assert!(text.contains("\\renewcommand{\\abstractname}{Tóm tắt}"), "{text}");
        }
    }
}

/// A heading that only looks like "Abstract" to its anchor is not taken for
/// one when its text was not edited.
#[test]
fn an_unedited_heading_with_the_anchor_of_abstract_stays_a_heading() {
    let dir = scratch("cli-abstract-dash");
    for heading in ["Abstract \u{2014}", "[Abstract]", "Abstract?"] {
        let page = PAGE_WITH_ABSTRACT.replace("<h2>Abstract</h2>", &format!("<h2>{heading}</h2>"));
        std::fs::write(dir.join("page.html"), page).unwrap();
        let out = kakemono_in(&dir, &["convert", "page.html", "-o", "x.html"]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let html = std::fs::read_to_string(dir.join("x.html")).unwrap();
        assert!(!html.contains("class=\"abstract-heading\""), "{heading}");
    }
}

/// Two abstracts, one of them translated: the other keeps its name, and a
/// translated second one gets no label.
#[test]
fn each_of_two_abstracts_keeps_its_own_name() {
    let dir = scratch("cli-abstract-two");
    let second = "<h2>Abstract</h2><p>Nous avons mesuré les marées dans trois ports pendant une année entière, \
                  puis comparé ces mesures aux tables des marins.</p><h2>Introduction</h2>";
    let page = PAGE_WITH_ABSTRACT.replace("<h2>Introduction</h2>", second);
    std::fs::write(dir.join("page.html"), page).unwrap();
    export_json(&dir, "page.html", "content.json");
    let json = std::fs::read_to_string(dir.join("content.json")).unwrap();
    for names in [["Tóm tắt", "Abstract"], ["Tóm tắt", "Résumé"]] {
        let mut content: serde_json::Value = serde_json::from_str(&json).unwrap();
        let headings = content["blocks"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|block| block["text"] == "Abstract");
        let mut found = 0;
        for (heading, name) in headings.zip(names) {
            heading["text"] = name.into();
            found += 1;
        }
        assert_eq!(found, 2, "the page has two Abstract headings");
        std::fs::write(dir.join("edited.json"), content.to_string()).unwrap();
        for name in ["x.tex", "x.md", "x.html"] {
            let out = kakemono_in(&dir, &["convert", "page.html", "--content", "edited.json", "-o", name]);
            assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        }
        let latex = std::fs::read_to_string(dir.join("x.tex")).unwrap();
        let named: Vec<&str> = latex
            .lines()
            .filter_map(|line| line.strip_prefix("\\renewcommand{\\abstractname}{"))
            .collect();
        assert_eq!(named, names.map(|name| format!("{name}}}")), "{latex}");
        if names[1] == "Résumé" {
            let md = std::fs::read_to_string(dir.join("x.md")).unwrap();
            assert!(!md.contains("Abstract"), "{md}");
            let html = std::fs::read_to_string(dir.join("x.html")).unwrap();
            assert!(!html.contains(">Abstract<"));
        }
    }
}

#[test]
fn a_pdf_made_into_a_pdf_says_so() {
    let dir = scratch("cli-pdf-again");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(LIGO), dir.join("paper.pdf")).unwrap();
    let before = files_of(&dir);
    let out = kakemono_in(&dir, &["convert", "paper.pdf", "-f", "pdf"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && stderr.contains("already a PDF"), "{stderr}");
    assert_eq!(files_of(&dir), before);
}

#[test]
fn content_of_another_file_says_what_to_do() {
    let dir = folder_with_documents("cli-content-other-file");
    export_json(&dir, "sample.docx", "content.json");
    let out = kakemono_in(
        &dir,
        &["convert", "sample.epub", "--content", "content.json", "-o", "x.md"],
    );
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    let next = ": export a new JSON from this file, or apply this one to the file it was made from\n";
    assert!(
        stderr.contains("made from another file") && stderr.ends_with(next),
        "{stderr}"
    );
    assert!(!dir.join("x.md").exists());
}

#[test]
fn a_pdf_of_an_edited_workbook_or_deck_says_how_it_is_laid_out() {
    for (sample, own) in [
        ("tests/data/excel/sample.xlsx", "Excel prints the sheets"),
        ("tests/data/powerpoint/sample.pptx", "PowerPoint draws the slides"),
    ] {
        let dir = scratch("cli-content-pdf-note");
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join(sample);
        let sample = sample.to_str().unwrap();
        export_json(&dir, sample, "content.json");
        let note = format!("note: with --content the PDF is laid out as a document, not as {own}\n");
        for (args, noted) in [(&["--content", "content.json"][..], true), (&[], false)] {
            let out = kakemono_in(&dir, &[&["convert", sample, "-o", "x.pdf"], args].concat());
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{stderr}");
            assert_eq!(stderr.contains(&note), noted, "{args:?}: {stderr}");
        }
    }
}

/// `--all --content` names the pages of the modes it skips when an earlier
/// run left them in the folder.
#[test]
fn all_modes_with_content_name_the_pages_left_from_an_earlier_run() {
    let dir = folder_with_documents("cli-content-left");
    export_json(&dir, "sample.docx", "content.json");
    let note = "note: already in the folder, without the edits: ";
    let args = [
        "convert",
        "sample.docx",
        "--content",
        "content.json",
        "--all",
        "-o",
        "out",
    ];
    let out = kakemono_in(&dir, &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && !stderr.contains(note), "{stderr}");
    let out = kakemono_in(&dir, &["convert", "sample.docx", "--all", "-o", "out"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let out = kakemono_in(&dir, &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let left: Vec<String> = ["hard", "hard-95", "medium"]
        .iter()
        .map(|mode| format!("out/sample.{mode}.html"))
        .collect();
    assert!(stderr.contains(&format!("{note}{}\n", left.join(", "))), "{stderr}");
}

/// Where no font is installed, a presentation still gives its pages or says
/// what is missing. The fonts are hidden with `unshare`, where it may be
/// used; elsewhere the test does nothing.
#[cfg(target_os = "linux")]
#[test]
fn a_presentation_without_fonts_does_not_panic() {
    let dir = scratch("cli-pptx-no-font");
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/powerpoint/sample.pptx");
    std::fs::copy(sample, dir.join("sample.pptx")).unwrap();
    let hide = "for d in /usr/share/fonts /usr/local/share/fonts; do \
        if [ -d $d ]; then mount -t tmpfs none $d || exit 77; fi; done; exec \"$0\" \"$@\"";
    let run = |args: &[&str]| {
        Command::new("unshare")
            .args(["-rm", "sh", "-c", hide, env!("CARGO_BIN_EXE_kakemono")])
            .args(args)
            .env("HOME", &dir)
            .env_remove("KAKEMONO_FONT_DIRS")
            .current_dir(&dir)
            .output()
    };
    if !run(&["--version"]).is_ok_and(|out| out.status.success()) {
        eprintln!("skipped: `unshare` cannot hide the fonts here");
        return;
    }
    let out = run(&["convert", "sample.pptx", "-o", "x.pdf"]).unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.starts_with("error: no font is installed: "), "{stderr}");
    assert!(!dir.join("x.pdf").exists());
    for mode in ["friendly", "medium", "hard-95", "hard"] {
        let out = run(&["convert", "sample.pptx", "-m", mode, "-o", &format!("{mode}.html")]).unwrap();
        assert!(out.status.success(), "{mode}: {}", String::from_utf8_lossy(&out.stderr));
    }
}
