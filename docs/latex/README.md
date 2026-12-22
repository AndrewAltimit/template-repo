# Shared LaTeX Report Style

`report-style.tex` sets the typography, page geometry, headings, tables, figures, and boxes for every LaTeX document in this repository. Each document keeps its own palette, cover, part illustrations, and content.

## Using it

```latex
\documentclass[11pt,letterpaper]{article}
\input{../../latex/report-style}        % path relative to the .tex file
\definecolor{instdark}{HTML}{1C2833}    % document palette
\reporttheme{instdark}{instnavy}{instgold}   % dark, heading, accent
\reportmeta{ETRA-2026-PTR-001}{AI Agents and Political Targeting}
\hypersetup{pdftitle={...}, pdfsubject={...}, pdfkeywords={...}}
\reportbox{warnbox}{Warning}{warningamber}   % environment, default title, color
```

| Command | Purpose |
|---------|---------|
| `\frontheading{...}` | Unnumbered front-matter heading |
| `\reportcontents` | Two-column table of contents |
| `\partbanner{PART I}{Title}{Subtitle}{art}` | Part opener; starts a new page |
| `\rsneed{len}` | Page break only if less than `len` remains |
| `\thead`, `\rowline` | Table header tint, hairline between rows |
| Columns `L{}`, `C{}`, `Y`, `W{}` | Fixed, centered, flexible (`tabularx`), fraction of the text width |
| `rsnode`, `rsnodestrong`, `rsnodeaccent`, `rsflow`, `rslabel` | TikZ styles |

## Conventions

- **Type sizes.** Body text is 11pt Charter. Tables and figure text are about 9pt Helvetica. Nothing on an inside page is smaller than 8pt. If a table or figure does not fit, cut words, restructure it, or split it; do not shrink it.
- **Width.** Tables and figures fill the text width. Use `tabularx` with `Y`, or `longtable` with `W{0.25}` columns that sum to 1.
- **Boxes.** Default to body text. Use a box for something a skimming reader must not miss, at most about one per two pages, never two in a row, and never around a table or a whole subsection.
- **Page fill.** No page should end above roughly 60% of its height, except the last page.
- **Figures.** Each figure makes one point that the text does not already make as well. Arrows end on node borders, labels do not touch lines or one another, and color carries meaning that the caption or a legend explains.
- **Prose.** Lead with the claim. Prefer paragraphs to runs of bullet fragments. Do not use em dashes.
- **Markdown twin.** Where a document has a Markdown edition, both carry the same claims, numbers, dates, and citations.

Build with `automation/ci-cd/build-latex-doc.sh <file.tex> <source-dir>`.
