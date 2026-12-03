---
trigger: glob
globs: "docs/**, *.md"
description: "Rules for the mdBook documentation site (docs/site/), links, and SEO metadata."
---

# Documentation Site (`docs/site/`)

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
