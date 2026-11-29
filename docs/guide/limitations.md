# Limitations

- Tables whose cells hold matrices, long paragraphs or irregular rows stay pictures (`medium`,
  `friendly`) or text placed by position (`hard-95`).
- Formulas with `\underbrace`, a drawing, or symbols the PDF gives no Unicode code for stay
  pictures; a character with no code at all shows as `�` in `medium`/`friendly`.
- Formulas inside the text are found from their fonts and scripts: a fraction or a root set on
  several levels inside a line (`β₂/√β₁` stacked) is not rebuilt, and its pieces read as scripts.
- `hard-95` uses Latin Modern for TeX papers and the reader's fonts otherwise, so letter shapes may
  differ slightly; positions and line widths match.
- Author–year citations are not linked yet; scanned and encrypted PDFs are not supported.
- Word documents are one column (the page and column layout of the PDF is not kept), and figures
  are pictures.
- Word input: formulas made with MathType 2 (MTEF 2, in very old `.doc` files) stay pictures;
  floating shapes and text boxes are read where they are anchored in the flowing outputs; the page
  layout has no true transparency (a transparent fill is blended over white) and draws rounded
  and freeform shapes as their bounding rectangle.
- Excel input: `.xls`, `.ods` and `.csv` are not read; pivot tables and comments are left out;
  formulas show the value saved in the file; forms drawn on a grid stay sparse tables (or their
  text) in the document outputs, not rebuilt forms.
- PowerPoint input: `.ppt` (PowerPoint 97–2003), `.odp` and Keynote files are not read;
  animations, audio, video, comments and effects (shadows, glow, 3-D) are left out; in the pages,
  curved connectors are drawn straight, and some lines break one word earlier than PowerPoint's
  (its spaces are a little narrower than the open fonts').
- Unusual layouts may be read wrongly: `inspect` shows what was detected.
