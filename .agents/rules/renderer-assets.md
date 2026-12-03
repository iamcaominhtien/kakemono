---
trigger: glob
globs: "src/render/friendly/**, src/render/hard95/**, tests/browser/**"
description: "Rules for compact renderer JS/CSS and book-view testing constraints."
---

# Renderer JS and CSS (`src/render/friendly/`, `src/render/hard95/`)

- `src/render/friendly/{friendly.js,book.js,friendly.css}` and `src/render/hard95/` are written
  compactly on purpose. Do not run prettier or reformat whole files: the diff would be huge and
  every snapshot would change.
- The book view (`book.js`) measures layout with CSS columns. `check-friendly.js` checks it for
  near-empty pages, captions apart from their figures, and orphaned headings.
- **Test the book view only when the user asks for it.** Do not run `check-friendly.js` or other
  book-view checks (screenshots, pagination timing) on your own, even after a change to
  `book.js` or to page breaking; mention instead that the book view was not tested.
