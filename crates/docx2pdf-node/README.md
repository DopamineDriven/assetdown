# @d0paminedriven/docx2pdf

Converts Word documents (`.docx`) to PDF in Node, and says whether anything in the document is missing from the PDF.

The layout is done by [`docxide-pdf`](https://github.com/sverrejb/docxide-pdf), a Rust engine built to match Word's own export. What this package adds is the check around it: the source is read before the engine sees it, the PDF is read back afterwards, and the two are compared. It is a native addon with nothing else to install: no Word, no LibreOffice, no service to call.

```sh
npm install @d0paminedriven/docx2pdf
yarn add @d0paminedriven/docx2pdf
pnpm add @d0paminedriven/docx2pdf
```

node &ge; 24

## Quick start

```ts
import { readFile, writeFile } from "node:fs/promises";

import { DocxPdf } from "@d0paminedriven/docx2pdf";

// Make one and keep it: its options are built once.
const converter = new DocxPdf();

const { pdf, pages, report } = await converter.convertAsync(
  await readFile("report.docx")
);

if (report.complete) {
  await writeFile("report.pdf", pdf);
} else {
  console.warn(report.reasons);
  // [ "pictures that could not be checked: 1" ]
}
```

A PDF comes back whether or not the check passes. `report.complete` says whether everything Word would print is in it, and the caller decides what to do when it is not.

## Verbs

| On a `DocxPdf`                  | With the options each call     | Returns                  |
| ------------------------------- | ------------------------------ | ------------------------ |
| `convert(buffer)`               | `docxToPdf(buffer, options?)`  | `{ pdf, pages, report }` |
| `convertUnchecked(buffer)`      | `docxToPdfUnchecked(buffer, options?)` | `{ pdf, fonts }` |

Each has an `...Async` form that does its work on the libuv thread pool and returns a promise.

The unchecked verbs skip reading the PDF back, and so say nothing of whether it is complete. They read the source first all the same, and refuse what the checked verbs refuse.

## What complete means

`report.complete` is true when all of these hold, and `report.reasons` has a line for each one that does not:

- **The text is whole.** Every letter and digit Word would print is in the PDF, at least as often: the body with its tables, lists, and text boxes; the footnotes and endnotes something refers to; the headers and footers a section prints; and the title and the legend of each chart. Hidden text and comments are not printed, so they are not expected. Neither is a stored page number, page count, or date, which is worked out again on printing.
- **Every bitmap picture is matched.** Each place the document uses an ordinary picture, or a metafile that wraps one bitmap, is answered by a picture the PDF paints of the same shape. A picture in a header or a footer needs one match however many pages repeat it.
- **No picture went unchecked.** A true drawing (an EMF or WMF of lines and text, or an SVG, including the SVG Word keeps beside an icon) is set as lines, so there is no painted picture to hold it against. A document with one is reported as not complete, and so is one with a chart that has neither a title nor a legend to be found by.
- **The reader left nothing out** of the source. It reads no diagram (SmartArt), no content brought in from another file, no subdocument, and no field that shows something worked out from its instruction (`EQ`, `LISTNUM`, `AUTONUM`). A document with any of those is reported as not complete, whatever the engine made of it.

```ts
report.text; // { expected: 10592, missing: 0, missingCharacters: [] }
report.pictures; // { expected: 3, matched: 3, unchecked: 0, linked: 0 }
report.fonts; // [ { name: "Times New Roman", bold: false, italic: false }, … ]
report.recordedPages; // 8, the count Word last stored in the file
```

Text is compared as counts of letters and digits, not as words, because two engines break the same text into words differently.

### Charts

The engine draws a chart from the data the document keeps for it: bar, line, pie, doughnut, area, scatter, bubble, and radar charts, their 3-D forms, and the newer waterfall, funnel, treemap, and sunburst. A chart is drawn as lines and text, not painted as a picture, so the check finds it by its words: its title, and what its legend lists (the name of each series, or the slices of a pie). A chart the engine leaves out, such as a stock chart, has none of its words in the PDF and is reported as missing text.

This says the chart is there with its labels. It does not say each bar is the right height, and it does not ask for the labels along the axes, which are thinned to fit.

The check sees what is missing. It does not see what is badly placed: a picture laid over text, or run off the page, is present all the same. Three more things it cannot see:

- **A short loss behind a repeated header.** The count is over the whole PDF, and a header printed on twelve pages leaves eleven spare copies of its letters and digits. A lost table cell made only of those characters would go unnoticed.
- **Shapes drawn in Word.** A line, a box, or an arrow with no text in it is neither text nor a picture.
- **A picture lost beside a spare one of its shape.** Two header logos of one shape, or a cropped picture, are matched more loosely than the rest.

## Fonts

No fonts ship with this package. For each font a document names, the engine looks at the fonts passed in `fonts`, the folders in `fontDirs`, and the machine's own; then at a font the document embeds; then at the substitute Word itself would use. `report.fonts` lists every face that was not found.

A missing font changes how a page looks and where its lines break. It makes a result not complete only when it costs a character.

A server needs a small base set and not a large collection: Carlito and Caladea, which stand in for Calibri and Cambria at the same widths; Liberation, for Arial, Times New Roman, and Courier New; and faces that cover other scripts and symbols, such as Noto. With no fonts at all the engine still converts, in a last-resort face that has Latin letters and digits and little else, and the report says what was lost.

```ts
new DocxPdf({
  fontDirs: ["/usr/share/fonts/extra"],
  fonts: [await readFile("Brand-Regular.otf")]
});
```

The list of the machine's fonts is cached on disk, under the user's cache folder, and a font folder is read again when its modification time changes. `fontCache: false` turns the cache off, and `systemFonts: false` leaves the machine's fonts out.

## Options

| Option             | Default   | What it does                                                                                   |
| ------------------ | --------- | ---------------------------------------------------------------------------------------------- |
| `fonts`            | none      | Font files as bytes, used before an installed face of the same family and style                |
| `fontDirs`         | none      | Folders of fonts searched before the machine's own                                             |
| `systemFonts`      | `true`    | Whether the machine's fonts are searched                                                       |
| `fontCache`        | `true`    | Whether the machine's font list is kept on disk between conversions                            |
| `revisions`        | `"final"` | `"markup"` prints tracked changes where they stand: insertions underlined, deletions struck    |
| `limits`           | see below | The bounds the source is read within                                                           |
| `maxPicturePixels` | none      | The most pixels a picture may claim. There is no ceiling unless one is set                     |

## What is refused

A document is untrusted input, and the engine lays out whatever it is handed. So the source is read first, within bounds and without decoding a picture, and a document that fails any of these is not converted. The call throws, or rejects, with `refused: …` and the reason.

| Refused                                                                     | Bound                         |
| --------------------------------------------------------------------------- | ----------------------------- |
| The file as handed in is too large                                          | `limits.inputBytes`, 64 MiB   |
| The package has too many entries                                            | `limits.entries`, 10,000      |
| One part inflates too far, whether the document names it or not             | `limits.partBytes`, 64 MiB    |
| The parts inflate too far in all                                            | `limits.totalBytes`, 256 MiB  |
| One part the reader reads has too many XML nodes                            | `limits.xmlNodes`, 5,000,000  |
| Content is nested more than 64 levels deep, an equation included            | fixed                         |
| The main part is not `word/document.xml`, the one place the engine looks    | fixed                         |
| Notes, comments, a header, or a footer sit in the package unnamed           | fixed                         |
| A raster picture states no size                                             | fixed                         |
| A raster picture claims over 16,384 pixels for each byte it is stored in    | fixed                         |
| A raster picture claims more pixels than `maxPicturePixels`                 | off unless set                |

The bounds are far above what a real document needs, and a caller that trusts its documents can raise any of the first five. A vector picture is never refused for its size.

Why this is here, measured on files built to do harm, each a few kilobytes: tables nested a thousand deep, or fractions nested twenty thousand deep, overflow the engine's stack, which ends the process and cannot be caught; and a picture whose header claims 100,000 pixels each way has the engine set aside 29 GiB.

The reader finds a document's parts by what the package names, and the engine opens them by their usual names. The two refusals about parts are there so that both read the same document.

What it does not cover, which is why it is no substitute for isolating conversions:

- **A picture made to exhaust memory, unless `maxPicturePixels` is set.** The test on a picture's bytes catches only the plainest lie. A header that lies passes once padding follows it, a truthful solid picture of 100,000 pixels each way is real, and either is still a few kilobytes inside a package. The ceiling is the one thing here that stops them.
- **A large but honest document.** A paragraph of a million runs takes about 25 seconds and 1.6 GiB, and a table of 100,000 rows about 2 seconds and 2.5 GiB.
- **A picture the reader passes over,** or a bitmap inside a drawing.
- **Whatever else the engine does not survive.** It is young software, and only the failures that were measured are refused.
- **An odd but honest picture.** A run-length BMP of nothing but skips, an arithmetic-coded JPEG, a GIF with a small frame on a large screen, or one with no size in its header is refused with the dishonest ones, and one such picture refuses the whole document.

A conversion runs to its end once started: it cannot be interrupted, and this package adds no deadline. A server that must survive any upload runs conversions in a process of their own, with a memory cap and a wall clock.

## Errors

The verbs throw, and the async forms reject, with a message that starts with its category:

| Message                         | When                                                                                             |
| ------------------------------- | ------------------------------------------------------------------------------------------------ |
| `not a Word document: …`        | The bytes are not a `.docx`. A workbook is named as one, and a legacy `.doc` or a locked document as an OLE compound file |
| `refused: …`                    | The document was read and turned away before conversion; see above                               |
| `the layout engine failed: …`   | The engine panicked. The panic is caught and its message follows                                 |

## Supported platforms

| Platform      | Architecture(s)   |
| ------------- | ----------------- |
| macOS         | x64, ARM64        |
| Windows       | x64, ia32, ARM64  |
| Linux (glibc) | x64, ARM64, ARMv7 |
| Linux (musl)  | x64, ARM64        |
| FreeBSD       | x64               |
| Android       | ARM64, ARMv7      |
| WASI          | wasm32            |

Where there is no native addon the package falls back to a WebAssembly build. [`@d0paminedriven/docx2pdf-wasm`](https://www.npmjs.com/package/@d0paminedriven/docx2pdf-wasm) is that build on its own, with entries for a page and for a worker runtime. Under WebAssembly there is no font cache, the machine's fonts are not seen, and a failure of the engine cannot be caught; its README says more.

## License

MIT. The engine, `docxide-pdf`, is compiled in and is licensed under Apache-2.0; its license text ships as `LICENSE-docxide-pdf`.
