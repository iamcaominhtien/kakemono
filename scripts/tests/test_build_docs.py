"""The descriptions and the head tags that `scripts/build-docs.py` writes into the site."""

import importlib.util
import pathlib

SPEC = importlib.util.spec_from_file_location(
    "build_docs", pathlib.Path(__file__).resolve().parent.parent / "build-docs.py"
)
build_docs = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build_docs)


def test_a_description_is_the_first_paragraph_without_its_markdown():
    page = "# Title\n\nA **bold** word, a `code` word and a [link](x.md).\nSecond line.\n\nNext paragraph.\n"
    assert build_docs.describe(page) == "A bold word, a code word and a link. Second line."


def test_a_description_skips_code_tables_lists_and_html_before_the_first_paragraph():
    page = "<div>\n\n# T\n\n```bash\nkakemono convert x\n```\n\n| a | b |\n| - | - |\n\n- item\n\nThe text.\n"
    assert build_docs.describe(page) == "The text."


def test_a_page_that_starts_with_bold_text_has_a_description():
    assert build_docs.describe("**Prebuilt binaries** for Linux.\n") == "Prebuilt binaries for Linux."


def test_a_page_of_nothing_but_code_has_no_description():
    assert build_docs.describe("```rust\nlet x = 1;\n```\n") == ""


def test_a_long_description_is_cut_at_a_sentence_or_a_word():
    sentence = "This is a sentence of some length that goes on for a while, to be long enough. "
    text = sentence * 4
    cut = build_docs.describe(text)
    assert len(cut) <= build_docs.DESCRIPTION_LIMIT
    assert cut.endswith("enough.")
    words = build_docs.describe("word " * 80)
    assert len(words) <= build_docs.DESCRIPTION_LIMIT
    assert words.endswith("…")


def test_the_head_has_the_canonical_address_and_escapes_quotes():
    head = build_docs.page_head('A "title"', 'It says "hi" & more', "https://x.test/a.html", "https://x.test/i.png", "code")
    assert '<link rel="canonical" href="https://x.test/a.html">' in head
    assert "&quot;hi&quot; &amp; more" in head
    assert 'og:image" content="https://x.test/i.png"' in head
    assert 'google-site-verification" content="code"' in head
    assert "google-site-verification" not in build_docs.page_head("t", "d", "u", "i")


def test_the_structured_data_cannot_close_its_script():
    data = build_docs.structured_data("a </script> b", "https://x.test/")
    assert data.count("</script>") == 1
