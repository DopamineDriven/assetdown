# docx2pdf: Word documents to PDF

Status: **approved** (2026-12-10). Nothing described here is built yet; the build plan is `docx-to-pdf-plan.md` beside this file, and where the two differ on a name or a field the plan is the later word.

A Word document goes in and a PDF comes out, with a report that says whether anything in the document is missing from the PDF. The layout is done by an existing crate, `docxide-pdf`. What this workspace adds is the package around it, the check that nothing was lost, and fixes sent back to that crate for what it gets wrong.

## 1. Why

The platform keeps a PDF copy of each uploaded office document, because that is the form every model can read. Today that copy is made by Adobe's hosted service, which runs Microsoft Word and calls back over a webhook. It costs per document, it cannot run on a development machine (the webhook needs https), and it leaves one document format in three depending on an outside service.

Word documents come first. After PDF they are the format people upload most.

## 2. Decisions

| # | Question | Decided or recommended | Why |
| --- | --- | --- | --- |
| 1 | Which formats | **Decided.** `.docx` only, for now | Your call (2026-12-10): one format to start, and it is the most uploaded after PDF |
| 2 | Self-hosted LibreOffice | **Decided against** | Your call: it costs more to run and is several times slower |
| 3 | The layout engine | **Decided.** `docxide-pdf`, used as a library | Your call, after the comparison in section 4 |
| 4 | Equations | **Decided.** Not in this work. They appear as plain text, as the engine sets them now | Your call: not a worry for now |
| 5 | A crate of its own | **Decided.** A library `docx2pdf` and a binding `docx2pdf-node`, published as `@d0paminedriven/docx2pdf` | The reader packages stay small. The engine brings about 400,000 lines of dependencies that `docxdown` should not carry |
| 6 | No silent loss | Recommended: every conversion is checked against the source, and the result says plainly whether it is complete (section 6) | All three tools tried dropped content from some document without a word. The check is ours, so it holds whatever the engine does |
| 7 | What "complete" means | Recommended: every letter and digit Word would print is in the PDF, every picture that is a bitmap is matched to one painted in the PDF, and the document holds no picture the check cannot verify | Measured in section 6: the rule separates the three tools cleanly, and of the 90 documents it passes 85 for this engine and flags 5, each for a true reason |
| 8 | When a conversion is not complete | Recommended: the PDF is still returned, with `complete: false` and the reason. The caller decides what to do | The platform can fall back to Adobe for those documents while the gaps are closed |
| 15 | A drawing the check cannot verify | Recommended: the conversion is not complete, and the report says a drawing went unchecked | The engine half-draws true vector drawings today. Calling such a PDF complete would be the failure section 3 names first |
| 16 | Where conversion runs | Recommended: in the server process, on the same worker threads the other bindings use. A panic in the engine comes back as an error | It is how every other binding here reads untrusted files. Section 8 says what that does not protect against |
| 18 | Reading before converting | **Decided** (2026-12-10, after the hostile-file measurements of section 8). The source is read through `docxdown` before the engine runs, and a document the reader refuses is not converted: the caller gets an error and no PDF | A 2 KB file of tables nested 997 deep aborts the process, and the reader refuses nesting past 64 levels. The check reads the source anyway, so reading it first costs nothing |
| 19 | Pictures that cannot be trusted | **Decided.** A raster picture that states no size, or claims more than 16,384 pixels for each byte it is stored in, is refused. A vector picture is never refused for its size; the reader reports the extent it declares | A 2 KB file with a picture claiming 100,000 pixels square cost 29 GiB. The test catches only that plainest lie: a header that lies passes once padding follows it, a truthful solid picture of that size is real, and either is still a few kilobytes inside a package (found in review, 2026-12-10) |
| 20 | A ceiling on a picture's pixels | Off by default, and there for the platform to set | It is the one thing that stops a picture made to exhaust memory, and with no default it turns nothing away unasked |
| 21 | The reader and the engine must read the same document | **Added in review** (2026-12-10). The main part must be `word/document.xml`; every part of the package is held to the bounds on size, named or not; and notes, comments, a header, or a footer that sit in the package unnamed refuse it | The reader finds parts by what the package names, and the engine opens them by their usual names. A package could show the reader a harmless body and the engine a hostile one |
| 22 | Content the reader does not read | **Added in review.** A diagram, content brought in from another file, a subdocument, and a field with no stored result are named by the reader as left out, and a document with any is not complete | Otherwise a blank PDF made from a document that is one imported file reads as complete |
| 23 | Charts | **Decided** (2026-12-10): "the chart being intact and legible is what matters". The reader reads each chart as data, with the chart reader the slide and workbook readers already use, and the check finds a chart by its title and by what its legend lists. A chart with neither is unchecked | The engine draws the common kinds as lines and text, so there is no painted picture to match. Its title reached the PDF for all 13 charts in the private set, and its legend for 5 of the 6 that have one; the sixth is a legend the engine left out |
| 17 | The reader's existing bounds | **Decided.** They stay as the defaults, with a way to raise them (section 8). The check reads the source through `ooxmldown`, which already carries bounds | A document past them is refused (decision 18) |
| 9 | Fonts | **Decided.** The package ships none, and the server image installs the base set (section 7). It uses the fonts the caller passes, then the machine's, and reports each font it could not find | Fonts decide how close pages land to Word's. Which fonts the server carries is a deployment choice, and shipping them adds megabytes to every install |
| 10 | The engine's version | Recommended: pinned exactly. Moving to a newer release is a deliberate step, taken after running the test set | It is at 0.23.0 with 17 breaking releases behind it, and its output changes between releases |
| 11 | Fixing the engine | Recommended: fixes go upstream as pull requests. A fork is the fallback, used only for a fix that is needed before upstream takes it | Upstream is active (last release 2026-12-02). Only npm packages are published from this workspace, so a patched dependency is possible if it comes to that |
| 12 | New dependency | `docxide-pdf`, Apache-2.0, pure Rust, named by you. One more is asked for: `unicode-normalization`, which the workspace already compiles through `lopdf`, for folding ligatures and wide forms in the text check | The engine needs no C or C++ library and no system install |
| 13 | Limits | None added. The engine's own behavior on hostile files is noted in section 8 | Your standing rule: no ceiling you were not told of by name |
| 14 | Fixtures | None added by me. Tracked tests use the public Word fixtures already in `crates/docxdown-node/__test__/fixtures/` and documents built in code | Your standing rule |

## 3. Goals, and what this is not

Goals:

- A Word document converts to a PDF whose pages are close to Word's own: same content, same order, tables and pictures drawn properly, page breaks near where Word puts them.
- Every conversion says whether it is complete, and names what is missing when it is not.
- It runs in the server process as a library: no service to host, no network call, well under a second for an ordinary document.
- It works on a development machine the same way it works in production.

Not in this work:

- Excel, PowerPoint, the older `.doc`, and RTF.
- Laying out equations.
- A layout engine of our own.
- Pages identical to Word's, pixel for pixel.
- Any change in the platform's own repository. Section 9 says what the platform would call.

What would make this a failure even if it runs:

- A PDF reported as complete that is missing text or a picture.
- A limit, a timeout, or a size cap that nobody was told about.
- Output that changes because a dependency moved without anyone deciding it should.

## 4. Approaches considered

Each tool was run over the same documents: the public Word fixtures in this repository, and a private set of 90 of the author's own documents from 2012 to 2016. Word's own PDF is the reference for what a page should look like; the PDF Adobe's service returns names Microsoft Word as its creator.

| | `office2pdf` | `dxpdf` | `docxide-pdf` |
| --- | --- | --- | --- |
| How it lays out | Typst, a general typesetter | Its own engine, drawn with Skia (C++) | Its own engine, pure Rust |
| Converted, of 90 | 88 | 85 | 90 |
| Letters and digits missing from the PDF | 0.044% | 1.016% | 0.000% (one character) |
| Ordinary pictures drawn | 138 of 138 | 130 of 130 | 148 of 148 |
| Metafile pictures drawn | 0 of 115 | 91 of 93 | 105 of 116 |
| Page count equal to Word's recorded count | 71 of 87 | 71 of 84 | 75 of 89 |
| Time for all 90 | 21 s | 8 s | 4 s |
| Independent benchmark against Word, 1,000 public documents, 0 to 100 | 47.7 | 39.0 (fails on 181) | 62.2 |

The benchmark is `neurotic_docx_bench`, December 2026 edition. LibreOffice scores 58.8 on it.

The approaches, and why they were set aside:

- **Self-hosted LibreOffice.** The least work and the widest coverage. Set aside by decision 2.
- **Our readers feeding Typst.** One reading of each file, and math comes with it. Set aside because Typst has no tab stops, cannot wrap text around a picture, forces a page break on any change of page setup, and counts line spacing differently from Word. The tools built on it sit low on the benchmark for those reasons.
- **Forking `dxpdf`.** Its pages match Word's closely where it works. Set aside because it fails outright on any document with an embedded object (4 of the 90, 181 of the benchmark's 1,000), loses spaces between words, drops most of an equation's content, depends on Skia, and has not merged outside contributions since September.
- **`docxide-pdf` as the engine, with our check around it.** Chosen. It converted everything, lost nothing measurable, wraps text around pictures, and matches Word's first page of `Harvati-2003.docx` row for row.

What `docxide-pdf` gets wrong on these documents, which is the list of fixes in section 10:

- A drawing kept as a true vector metafile is half drawn: its text appears and its lines do not.
- A picture Word shows turned a quarter is turned, but placed so that it runs off the page (`Harvati-2003.docx`, page 5).
- Labels drawn over a picture as floating shapes are missing in one document, and its picture moves to a second page.
- A table cell that Word centers vertically is set at the top.
- Equations are set as plain text, which loses fractions, subscripts, and brackets.

## 5. What gets built

Three pieces, in this order.

**Additions to `docxdown`,** which the check needs and any caller gains:

- For each picture that is a metafile (EMF or WMF), what is inside it: one bitmap and nothing else, a drawing, or a drawing that contains a bitmap. Reading that takes a walk over the metafile's records; it draws nothing, and it lives in `ooxmldown`, beside the reader of picture formats, so the other Office readers can use it. For the one-bitmap case, also the bitmap's size in pixels, which `images()` leaves out today for every metafile. In the private set, 102 of 110 EMF files are the one-bitmap case.
- For each picture, whether the document crops it.
- For each run of text, whether it is hidden. Word does not print hidden text, and the reader does not tell it apart today.
- For each run of text, whether it is the stored result of a field Word works out again when it prints: a page number, a page count, a date, or a time. The engine works page numbers out itself, so the stored one is stale (a stored 9 printed as 1).
- For each header and footer part, whether any section uses it. The reader returns every such part in the file.
- A way to open a document with bounds other than the defaults (decision 17).

**The library `docx2pdf`.** One function: Word bytes and options in, the PDF and a report out. It calls `docxide-pdf`, then runs the check of section 6 using `docxdown` on the source and `pdfdown` on the PDF.

```rust
pub fn convert(docx: &[u8], options: &Options) -> Result<Converted, Error>

pub struct Converted {
  pub pdf: Vec<u8>,
  pub pages: u32,
  pub report: Report,
}

pub struct Report {
  /// Nothing the check looks for is missing.
  pub complete: bool,
  /// Why not, in words, when `complete` is false: one line for each reason.
  pub reasons: Vec<String>,
  pub text: TextCheck,         // letters and digits Word would print, how many are absent, and which
  pub pictures: PictureCheck,  // bitmap pictures used, how many are matched, and pictures not checked
  pub fonts: Vec<MissingFont>, // the faces the engine could not find
  /// The page count Word last recorded in the file, for comparison. It can be stale.
  pub recorded_pages: Option<u32>,
  pub warnings: Vec<String>,
}
```

Options carry what the engine already takes: fonts as bytes, font folders, whether to use the machine's fonts, and whether tracked changes print as final text (the default) or as markup. They also carry the reader's bounds for the check. `convert` always runs the check. A second verb, `convert_unchecked`, returns the PDF and the missing fonts and nothing else: the two results have different shapes, so they are two functions and not one with an option.

An input that is not a Word document is an error, and so is a panic inside the engine, which is caught and returned with its message. A document the reader refuses, or one holding a picture that cannot be trusted (decisions 18 and 19), is an error too, raised before the engine runs. Everything else returns a PDF and a report.

Options are built once and used for many conversions, so fonts passed as bytes are loaded once and not on every call.

**The binding `docx2pdf-node`.** A class that holds the options, `new DocxPdf(options)`, with `convert(buffer)` and `convertAsync(buffer)` returning `{ pdf, pages, report }`; and `docxToPdf(buffer, options)` with `docxToPdfAsync` for a single conversion. Each has an unchecked twin. A server makes one `DocxPdf` and keeps it. It is built and released the way the other bindings are. The engine is pure Rust, so the native targets the other bindings build should all work. A WebAssembly package is not promised here: the engine states that it builds for one WebAssembly target, and whether it builds for the ones this workspace ships is for the builder to find out.

## 6. The check

The check answers one question: is everything Word would print from this document also in the PDF?

**Text.** From `docxdown`, take the text of the body (its tables, lists, and text boxes included), of the footnotes and endnotes, and of the headers and footers that a section uses. Leave out hidden text and comments, which Word does not print, and the stored results of fields Word works out again. A one-page document whose section has a first-page header of its own prints that header and not its default one, so only that one is expected. From `pdfdown`, take the PDF's text. Reduce both to their letters and digits, lowercased and in Unicode's compatibility form, and count each character. The PDF must have at least as many of every character as the source.

Comparing characters and not words is deliberate. Engines join and split words differently (at a hyphen, in an equation, around a ligature), and a comparison of words reported losses that were not there. A header that repeats on every page gives the PDF more of some characters than the source has, which is fine. When tracked changes are printed as markup, the engine sets deleted and inserted text inline and prints no comments. What must be found is then, for each character, the larger of its counts in the final and the original reading of the source.

**Pictures.** Every place the source uses a bitmap picture must be matched to a picture painted in the PDF, each painted picture counting once:

- A bitmap picture is one in an ordinary format (PNG, JPEG, GIF, and the like) or a metafile that holds exactly one bitmap.
- A match is a painted picture of the same shape: its width over its height within 3% of the source picture's, as placed or as its pixels are, either way up. `docxdown` gives the placed size and the pixel size; `pdfdown`'s layout gives the box of every picture a page paints, pictures inside forms included.
- A picture in a header or a footer needs one match, however many pages repeat it.
- A cropped picture is matched last, by count alone, against what is left over. Its painted shape cannot be foretold: an engine may paint the whole picture and clip it, or cut the pixels.
- A linked picture, which is not in the file, is reported and not expected.
- A true drawing (a metafile of lines and text) cannot be verified this way, because an engine draws it as lines. Its presence makes the conversion not complete (decision 15).

**Fonts and pages.** Each font the engine could not find is reported; the engine does not say what stood in for it. The PDF's page count is reported beside the count Word recorded. Neither makes a conversion incomplete on its own; a missing font shows up in `complete` only when it costs a character.

`complete` is true when the text is whole, every bitmap picture is matched, no picture went unchecked, and the reader left nothing out of the source. The reader says it left something out for a part it could not read and for content it does not read (decision 22).

Pictures are matched in this order. A picture in a header or a footer goes first and takes one painted picture of its shape on every page that has one, so that the copies of a logo are not left over for something else to claim. Each other picture then takes a painted picture nothing has taken, by the shape it is placed at and failing that by the shape of its pixels. A picture that stands in for an SVG the document also holds, as Word stores an icon, is not wanted: the engine draws the SVG.

What the count of text cannot see: a header printed on twelve pages leaves eleven spare copies of its letters and digits, and a short loss elsewhere made only of those characters is covered by them. Closing that needs where each line is on its page, which this check does not use.

How the rule behaved on the private set of 90, with the fonts of the development machine:

| | Converted | Text whole | Every bitmap picture matched | Hold an unchecked drawing | Complete |
| --- | --- | --- | --- | --- | --- |
| `office2pdf` | 88 | 81 | 70 | 4 | 64 |
| `dxpdf` | 85 | 59 | 83 | 1 | 56 |
| `docxide-pdf` | 90 | 89 | 90 | 4 | 85 |

For `docxide-pdf` the five that are not complete are four documents with true drawings, which it does half draw, and one with a Korean character in a font the machine lacked. All five are true reports. Counting notes, headers, and footers changed nothing for this engine: 89 either way. Without the rule for cropped pictures, three more documents were flagged wrongly.

Of the 14 public Word fixtures, 13 were complete. The other is `fonts-sample-dos-word.docx`, for the same Korean character; the private set holds a copy of it, so it is one document counted in both.

The table was measured before the author's font collection was installed on that machine. Run again with it installed, `docxide-pdf` draws the Korean character: the text is whole in all 90, 86 are complete, and all 14 public fixtures are complete. The four left are the documents with true drawings. The other two tools were not run again.

What the check does not see: content that is present but badly placed, such as a picture laid over text or run off the page. That is what section 10 and the comparison against Word's pages are for. It also reads only pictures a PDF paints as picture objects; an engine that wrote them another way would read as missing them, which errs on the safe side.

## 7. Fonts

A document names whatever fonts its author had, and no server will have them all. A missing font is the ordinary case, not the exception, so what matters is what happens then.

`docxide-pdf` ships no fonts. For each font a document names it looks, in order, at:

1. fonts the caller passes, font folders the caller names, and the machine's own;
2. the font embedded in the document, where the author chose to embed it;
3. the alternate name the document records for that font;
4. Word's own rule for a font it cannot find: Cambria for a serif face, Calibri for any other;
5. the open fonts with the same widths as those, Caladea for Cambria and Carlito for Calibri, when the real ones are not there;
6. for a character no font so far has, faces for Chinese, Japanese, and Korean text and for symbols.

Every font not found is reported. Step 4 is what Word itself does on a machine without the font, which is also what happens today: the Word that Adobe runs does not have an author's fonts either.

So the server needs a small base set and not a large collection: Carlito and Caladea, which every missing font falls to; Liberation, for Arial, Times New Roman, and Courier New; and faces that cover other scripts and symbols, such as Noto, so that no character is lost. A substituted font changes how a page looks and where its lines break. It does not change what the page says, and a lost character is what the check of section 6 catches.

The decision is where the base set comes from:

- **The server image installs it** and the platform passes nothing. Simplest for the package. Recommended.
- **A companion package carries it**, and `docx2pdf` uses it when it is installed. Nothing to set up on a bare server, at the cost of several megabytes and one more package to release.

A wider collection can be added on top through the font folders option, where its licenses allow use on a server and embedding in a PDF.

What was measured on the development machine, a Mac with Word installed:

- Of the 90 private documents, 64 name a font the engine cannot find. The font missing most often is Calibri, in 46 of them, with Cambria behind it. Word is installed, but it keeps its fonts inside the application, where the engine does not look. Naming that folder as a font folder brings the 64 down to 21.
- What is left in those 21 is mostly a bold or italic of Wingdings or Symbol, which do not exist as fonts of their own; only 5 of the 21 name anything else. The engine reports the styled symbol faces as missing all the same, so the report of substitutions needs that case taken out before it is shown to anyone.
- A collection of 942 commercial and open fonts changed nothing for the 89 older documents, which name none of them. It is what makes `fonts-sample-dos-word.docx` complete: of the 21 faces that fixture could not find, 13 are in the collection, and its one lost character is drawn. The faces in that sample were picked at random, so which of them a machine has says little about real documents.
- Installing the collection on the machine gave the same list of missing fonts for every document as naming its folder had, with no option set and no cache cleared.
- The count of documents whose page count equals Word's recorded one stayed at 75 of 89 with every set of fonts tried. That measure is too coarse to show what fonts change; a page-by-page comparison against Word's own PDF is the one that will.

## 8. Constraints

- The engine decides what a page looks like. `docx2pdf` does not alter its output.
- A conversion runs to the end once started. The asynchronous form runs on a worker thread from the pool Node shares among its file and network work, four threads unless the server sets more, and cannot be interrupted. A caller that wants a deadline applies its own and discards the late result; the thread stays busy until the conversion ends.
- A panic in the engine is caught and returned as an error. Two things cannot be caught in the process: a crash that aborts it (a stack overflow, or running out of memory), and a conversion that never ends. On the benchmark's hostile files (zip bombs, deep nesting, and the like) the engine scored 83 of 100; how it failed on the rest is not known and is the first thing the builder measures. A platform that wants to be safe from both runs conversions in a child process, which this package does not do for it.
- `docx2pdf` adds no limit on file size, page count, or time. The one bound of its own, a ceiling on a picture's pixels, is off unless the caller sets it (decision 20).
- Measured on hostile files built in code (2026-12-10, engine 0.23.0, no gate): clean errors for an empty file, random bytes, half a file, a package with no document, and an entity bomb. Tables nested 997 deep or more abort the process by overflowing an 8 MiB stack. A picture whose header claims 100,000 pixels square converts in 48 s using 29 GiB. A part inflating to 1 GiB converts in 15 s using 9.7 GiB. A paragraph of a million runs takes 23 s and 1.6 GiB, and a table of 100,000 rows 1.5 s and 1.5 GiB. The gate of decision 18 stops the first and the third, and decision 19 the second when the header lies. The last two are legal documents and still cost what they cost.
- The check reads the source through `ooxmldown`, which already carries bounds: 64 MiB for the file as handed in, 10,000 entries in the archive, 64 MiB for one part once inflated, 256 MiB for all parts read, and 5,000,000 XML nodes in one part. The reader also refuses content nested more than 64 levels deep, which is fixed. A document past any of these is refused before the engine runs, with the bound named (decision 18). The options pass other bounds through to the reader.
- The engine keeps a cache of the machine's font list on disk, on by default. It reads a font folder again when the folder's modification time changes, so newly installed fonts are found without clearing it. The option to turn the cache off is passed through.
- Results that depend on fonts differ between machines. With no fonts at all (measured 2026-12-10 with the machine's fonts turned off) the engine still converts every document and falls back to an unembedded Helvetica, which loses the characters outside its reach: the text is whole in 10 of the 14 public fixtures, every picture is still matched, and the check reports each loss.

## 9. What the platform would call

Out of scope here, stated so the shape is clear. Where the platform now submits a Word document to Adobe and waits for a webhook, it would call `docxToPdfAsync` and get the PDF back in the same step. When `report.complete` is false it can send that document to Adobe as it does today. Everything else stays with Adobe until its format is covered.

## 10. Fixes for the engine

In the order that loses the most content first. Each is a pull request to `docxide-pdf` with a small document that shows the fault.

1. Lines and shapes inside vector metafiles.
2. Floating shapes drawn over a picture, and where their picture lands.
3. Placement of a turned picture.
4. Vertical alignment in a table cell.
5. Equations, when you want them.

Before each, check that upstream has not already fixed it.

## 11. Testing

- **Tracked.** The check's own logic, on text and pictures built in code: a missing character, a missing picture, a repeated header picture, a cropped picture, a drawing. The additions to `docxdown`, on documents and metafiles built in code. Conversions of the public Word fixtures, asserting what holds on any machine: at least one page, every bitmap picture matched, and a report that names each font not found.
- **Fonts for the tests.** Every tracked test that converts turns the machine's fonts off, so it gives the same result on every machine and the test containers need none installed. A fixture whose text is whole without fonts is asserted complete; one that loses characters without them is asserted to be reported so.
- **Private.** The set of 90 documents stays in the ignored `vault` folder. A script there converts all of them and prints the table of section 6, so a new engine release or a fix can be held against the last run.
- **Against Word.** For a document in question, Word on the development machine prints the reference PDF, and the two are compared page by page. The public benchmark publishes Word's PDFs for 1,000 documents, which is a larger reference if one is wanted.

## 12. Left to the builder

- The exact names and fields of the options and the report, within the shapes of section 5.
- How the additions are laid out inside `docxdown`, and how they appear in its binding.
- Measuring, before anything else, how the engine fails on hostile files.
- Which native targets build cleanly, and whether a WebAssembly package is possible.
- The continuous-integration files for the new binding, following the other bindings.
