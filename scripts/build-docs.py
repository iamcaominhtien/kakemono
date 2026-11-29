"""Build the documentation site with mdBook.

    python3 scripts/build-docs.py            # writes target/book/ (open target/book/index.html)
    python3 scripts/build-docs.py --check    # the same, and exits 1 on a link to a missing file

The pages are the Markdown files of `docs/` (not `docs/site/` and `docs/superpowers/`) and
`ARCHITECTURE.md`, `CONTRIBUTING.md` and `CHANGELOG.md` at the root. They are copied to
`target/book-src/` first, where every relative link is made to work on the site: a link to
another page of the site becomes the relative path between the two pages, and a link to any
other file of the repository (the sources, `python/README.md`, ...) becomes its address on
GitHub. The files themselves are not changed, so the links keep working on GitHub too.
`docs/site/` holds the mdBook settings (`book.toml`), the table of contents (`SUMMARY.md`) and
the style sheet.

After the build, `docs/site/seo.toml` is applied to the pages: a title and a description for each,
the canonical address, the tags of link previews (Open Graph, Twitter), the structured data of the
home page, `noindex` on the 404 page, and `sitemap.xml` and `robots.txt` at the root of the site.

Needs mdBook 0.5 (`cargo install mdbook --locked`).
"""

import html
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STAGE = os.path.join(ROOT, "target", "book-src")
SITE = "docs/site"
REPO = "https://github.com/iamcaominhtien/kakemono"
ROOT_PAGES = ["ARCHITECTURE.md", "CONTRIBUTING.md", "CHANGELOG.md"]
NOT_PAGES = {"docs/site", "docs/superpowers", "docs/GUIDE.md"}

LINK = re.compile(r"(\]\()([^)\s]+)((?:\s+\"[^\"]*\")?\))")
SUMMARY_LINK = re.compile(r"\]\(([^)#\s]+\.md)\)")
SUMMARY_ENTRY = re.compile(r"\[([^\]]+)\]\(([^)#\s]+\.md)\)")

#: The longest description a search engine shows whole, in characters.
DESCRIPTION_LIMIT = 160
#: A description cut at the end of a sentence is at least this long.
DESCRIPTION_SENTENCE_MIN = 70
SEO = "seo.toml"
SUMMARY_FILE = "SUMMARY.md"


def staged_files():
    """Map the path of each file of the site in the repository to its path on the site."""
    files = {}
    for base, dirs, names in os.walk(os.path.join(ROOT, "docs")):
        rel = os.path.relpath(base, ROOT)
        if rel in NOT_PAGES:
            dirs[:] = []
            continue
        for name in names:
            path = os.path.join(rel, name)
            if path not in NOT_PAGES:
                files[path] = path[len("docs/") :]
    for name in ROOT_PAGES:
        files[name] = name
    return files


def rewrite(text, source, files, rendered, broken):
    """`text` of the page `source` with its relative links made to work on the site."""
    here = os.path.dirname(source)
    stage_dir = os.path.dirname(files[source])
    out, fenced = [], False
    for line in text.split("\n"):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        if not fenced:
            line = LINK.sub(lambda m: m.group(1) + fix(m.group(2), here, stage_dir, files, rendered, broken, source) + m.group(3), line)
        out.append(line)
    return "\n".join(out)


def fix(target, here, stage_dir, files, rendered, broken, source):
    if re.match(r"[a-z][a-z0-9+.-]*:", target) or target.startswith(("#", "/")):
        return target
    path, hash_, anchor = target.partition("#")
    repo_path = os.path.normpath(os.path.join(here, path))
    site_path = files.get(repo_path)
    if site_path is not None and (not site_path.endswith(".md") or site_path in rendered):
        return os.path.relpath(site_path, stage_dir).replace(os.sep, "/") + hash_ + anchor
    full = os.path.join(ROOT, repo_path)
    if os.path.isdir(full):
        return f"{REPO}/tree/main/{repo_path}{hash_}{anchor}"
    if os.path.isfile(full):
        return f"{REPO}/blob/main/{repo_path}{hash_}{anchor}"
    broken.append(f"{source}: {target}")
    return target


def plain(text):
    """`text` without its Markdown: links, emphasis, code and tags."""
    text = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"<[^>]+>", "", text)
    text = re.sub(r"[`*_]{1,3}", "", text)
    return re.sub(r"\s+", " ", text).strip()


def describe(markdown):
    """The description of a page: its first paragraph, cut at the end of a sentence or a word
    within `DESCRIPTION_LIMIT` characters; empty when the page starts with nothing but code."""
    lines, fenced = [], False
    for line in markdown.split("\n"):
        line = line.strip()
        if line.startswith("```"):
            fenced = not fenced
            continue
        if fenced:
            continue
        block = line.startswith(("#", "<", "|", "- ", "* ", "+ ", ">", "!")) or re.match(r"\d+\. ", line)
        if not line or block:
            if lines:
                break
            continue
        lines.append(line)
    text = plain(" ".join(lines))
    if len(text) <= DESCRIPTION_LIMIT:
        return text
    cut = text[:DESCRIPTION_LIMIT]
    end = max(cut.rfind(". "), cut.rfind("? "))
    if end >= DESCRIPTION_SENTENCE_MIN:
        return cut[: end + 1]
    return cut[: cut.rfind(" ")].rstrip(",;:") + "…"


def page_head(title, description, url, image, verification=None):
    """The `<head>` tags of a page that tell search engines and link previews what it is."""
    tags = [
        f'<meta name="description" content="{html.escape(description)}">',
        f'<link rel="canonical" href="{url}">',
        '<meta property="og:type" content="website">',
        '<meta property="og:site_name" content="kakemono">',
        f'<meta property="og:title" content="{html.escape(title)}">',
        f'<meta property="og:description" content="{html.escape(description)}">',
        f'<meta property="og:url" content="{url}">',
        f'<meta property="og:image" content="{image}">',
        '<meta name="twitter:card" content="summary">',
    ]
    if verification:
        tags.append(f'<meta name="google-site-verification" content="{html.escape(verification)}">')
    return "\n        ".join(tags)


def structured_data(description, site_url):
    """The home page's description for search engines, as schema.org JSON-LD."""
    data = {
        "@context": "https://schema.org",
        "@type": "SoftwareSourceCode",
        "name": "kakemono",
        "description": description,
        "url": site_url,
        "codeRepository": REPO,
        "programmingLanguage": "Rust",
        "license": "https://opensource.org/licenses/MIT",
    }
    body = json.dumps(data, ensure_ascii=False, indent=2).replace("</", "<\\/")
    return f'<script type="application/ld+json">\n{body}\n</script>'


def seo(book, stage, summary):
    """Apply `docs/site/seo.toml` to the pages of the built site `book`, and write its sitemap
    and `robots.txt`. `stage` is the folder of the Markdown pages, `summary` the text of
    `SUMMARY.md`."""
    with open(os.path.join(ROOT, SITE, SEO), "rb") as f:
        config = tomllib.load(f)
    site_url = config["site-url"]
    image = site_url + config["image"]
    pages = [(title, path) for title, path in SUMMARY_ENTRY.findall(summary)]
    urls = []
    for sidebar_title, path in pages:
        target = os.path.join(book, path[: -len(".md")] + ".html")
        with open(target, encoding="utf-8") as f:
            page = f.read()
        with open(os.path.join(stage, path), encoding="utf-8") as f:
            text = f.read()
        shown = path[: -len(".md")] + ".html"
        url = site_url if shown == "index.html" else site_url + shown
        title = config["titles"].get(path) or f"{sidebar_title} - kakemono"
        description = config["descriptions"].get(path) or describe(text)
        old = re.search(r"<meta name=\"description\" content=\"[^\"]*\">", page)
        old_title = re.search(r"<title>[^<]*</title>", page)
        if old is None or old_title is None:
            sys.exit(f"{shown}: no <title> or description in the page that mdBook wrote")
        description = description or html.unescape(old.group(0).split('content="')[1][:-2])
        head = page_head(title, description, url, image, config.get("google-site-verification"))
        if path == "index.md":
            head += "\n        " + structured_data(description, site_url)
        page = page.replace(old.group(0), head, 1)
        page = page.replace(old_title.group(0), f"<title>{html.escape(title)}</title>", 1)
        with open(target, "w", encoding="utf-8") as f:
            f.write(page)
        urls.append(url)
    not_found = os.path.join(book, "404.html")
    with open(not_found, encoding="utf-8") as f:
        page = f.read()
    page = page.replace("</head>", '<meta name="robots" content="noindex">\n    </head>', 1)
    with open(not_found, "w", encoding="utf-8") as f:
        f.write(page)
    entries = "".join(f"  <url><loc>{html.escape(url)}</loc></url>\n" for url in urls)
    with open(os.path.join(book, "sitemap.xml"), "w", encoding="utf-8") as f:
        f.write(
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' + entries + "</urlset>\n"
        )
    with open(os.path.join(book, "robots.txt"), "w", encoding="utf-8") as f:
        f.write(f"User-agent: *\nAllow: /\n\nSitemap: {site_url}sitemap.xml\n")


def main():
    check = "--check" in sys.argv[1:]
    files = staged_files()
    summary = open(os.path.join(ROOT, SITE, SUMMARY_FILE), encoding="utf-8").read()
    rendered = set(SUMMARY_LINK.findall(summary))
    missing = sorted(p for p in rendered if p not in files.values())
    if missing:
        sys.exit("SUMMARY.md lists pages that do not exist: " + ", ".join(missing))

    shutil.rmtree(STAGE, ignore_errors=True)
    broken = []
    for source, site_path in files.items():
        dest = os.path.join(STAGE, site_path)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        if source.endswith(".md"):
            if site_path not in rendered:
                continue
            with open(os.path.join(ROOT, source), encoding="utf-8") as f:
                text = f.read()
            with open(dest, "w", encoding="utf-8") as f:
                f.write(rewrite(text, source, files, rendered, broken))
        else:
            shutil.copyfile(os.path.join(ROOT, source), dest)
    shutil.copyfile(os.path.join(ROOT, SITE, SUMMARY_FILE), os.path.join(STAGE, SUMMARY_FILE))

    if broken:
        print("Links to files that do not exist:", *broken, sep="\n  ", file=sys.stderr)
        if check:
            sys.exit(1)
    if shutil.which("mdbook") is None:
        sys.exit("mdbook not found: cargo install mdbook --locked")
    subprocess.run(["mdbook", "build", os.path.join(ROOT, SITE)], check=True)
    seo(os.path.join(ROOT, "target", "book"), STAGE, summary)
    print("Built target/book/index.html")


if __name__ == "__main__":
    main()
