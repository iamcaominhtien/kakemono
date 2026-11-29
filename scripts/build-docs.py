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

Needs mdBook 0.5 (`cargo install mdbook --locked`).
"""

import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STAGE = os.path.join(ROOT, "target", "book-src")
SITE = "docs/site"
REPO = "https://github.com/iamcaominhtien/kakemono"
ROOT_PAGES = ["ARCHITECTURE.md", "CONTRIBUTING.md", "CHANGELOG.md"]
NOT_PAGES = {"docs/site", "docs/superpowers", "docs/GUIDE.md"}

LINK = re.compile(r"(\]\()([^)\s]+)((?:\s+\"[^\"]*\")?\))")
SUMMARY_LINK = re.compile(r"\]\(([^)#\s]+\.md)\)")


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


def main():
    check = "--check" in sys.argv[1:]
    files = staged_files()
    summary = open(os.path.join(ROOT, SITE, "SUMMARY.md"), encoding="utf-8").read()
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
    shutil.copyfile(os.path.join(ROOT, SITE, "SUMMARY.md"), os.path.join(STAGE, "SUMMARY.md"))

    if broken:
        print("Links to files that do not exist:", *broken, sep="\n  ", file=sys.stderr)
        if check:
            sys.exit(1)
    if shutil.which("mdbook") is None:
        sys.exit("mdbook not found: cargo install mdbook --locked")
    subprocess.run(["mdbook", "build", os.path.join(ROOT, SITE)], check=True)
    print("Built target/book/index.html")


if __name__ == "__main__":
    main()
