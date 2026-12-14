# Tables on a page, and line items from them

Status: **approach approved in conversation** (2026-12-13: "that sounds good to me"). This writeup was asked for before any building. The build order in section 7 is the plan, and the ledger in section 9 says where the work stands.

A page of positioned words goes in, and the tables on it come out: columns, heading cells, rows of cells, and typed numbers. The invoice reader then uses those tables to return an invoice's line items, which it returns for no PDF today. Around that sit a handful of smaller fixes to the invoice reader, reported from use of `pdfdown` 0.24.0.

The report this answers is kept beside this file in `reference/`, which git ignores. Nothing from it that names a sender, an invoice, or a count is repeated here, and no figure measured on the archive goes into this file: those are reported in conversation and kept in `reference/`.

## 1. Why

The invoice reader returns header fields (number, date, total) from a PDF, and it returns `items` only for a workbook, where the formulas say which cells a total adds up. For a PDF, a scan, or a picture, `items` is always empty, because nothing here reads a table from a page.

The application that uses these packages has had to build table reading for itself, in TypeScript, on top of the layout: columns from aligned edges, cells from gaps, heading rows, wrapped rows, tables that carry on over a page break. None of that knows anything about invoices or about one company. It is geometry over words, so it belongs in the shared crate, where a PDF's own text, a recognized scan, a TIFF, and a JPEG all get it at once.

## 2. Decisions

| # | Question | Decided or recommended | Why |
| --- | --- | --- | --- |
| 1 | Two layers | **Decided** (2026-12-13). A table primitive on the layout, and the invoice reader using it to fill `items` | The primitive is geometry and serves anyone; choosing the amount column is invoice arithmetic and serves invoices |
| 2 | Where the primitive lives | **Decided.** In `contentdown`, on `PageLayout`: words with positions and nothing else | Every reader that produces a page gets it, recognized pages included |
| 3 | Ruling lines | **Decided.** The PDF reader keeps the straight lines and thin boxes a page draws, and the table reader uses them first where a page has them | A drawn grid is the strongest evidence of where a cell ends. Today the reader counts a page's drawing operators and keeps none of their positions |
| 4 | Order of work | **Decided.** The cheap reader fixes first, then ruling lines, then the table primitive, then its verbs, then `items` | The first fix (listing the candidates for money fields) is what lets the wrong-total reports be diagnosed from outside |
| 5 | What stays out | **Decided.** Which rows of a work order belong to one job, a labor and material split, and any sender's conventions | Those are the application's. The shared crate knows no sender |
| 6 | Label and value pairs | **Decided: later**, as a primitive of its own | Many invoices have no table at all, only figures under labels. That is a separate reading |
| 7 | Reference code | Asked for, not yet answered: the application's TypeScript table reader, to read beside this design | It is checked on real invoices. Until it arrives the design below is built from the description of it |
| 8 | Bare labels for the invoice number (`No.`, `N°`) | Recommended: measured on a sample before they ship, and dropped if they move numbers that were right | A bare `No.` opens many lines that are not the invoice's number |
| 9 | `languages` | Recommended: the documentation is corrected. Every language's labels are always read; the option only says which to prefer where two readings tie | Making it restrict would stop Spanish, French, and German invoices being read for anyone who passes nothing |
| 10 | Noise on stderr | Recommended: the recognizer is told to write its remarks nowhere | A library should not write to its host's stderr |
| 11 | Numbers this adds | Each tolerance the table reader uses is named in section 6 and fixed by measurement, with the value recorded in the ledger | Your standing rule: no bound you were not told of by name |
| 12 | Fixtures | None added. Tracked tests build pages in code, with invented text | Your standing rule |
| 13 | Measuring | A sample of PDFs that have their own text, four threads, seconds a pass. No whole-archive run without asking | Said 2026-12-11 |

## 3. Goals, and what this is not

Goals:

- `tables` returns, for each page, the tables on it: columns with their extent, alignment, and kind; heading cells; rows of cells with their text, their typed number where they hold one, and the words they came from; and which table of the page before it carries on.
- A page that draws its grid is read by its grid. A page that does not is read by how its words line up.
- A PDF invoice whose lines are in a table returns `items`, with a description and an amount for each, and a quantity and a unit price where the table gives them.
- The same holds for a recognized page, with no code of its own.
- The reader fixes of section 5.

Not goals:

- A general document-structure reader. Nested tables, tables set sideways, and cells that span rows are not attempted in this work.
- Choosing between a summary and the detail behind it. Where both add up to the total, the application decides.
- Reading a table from a Word file or a workbook through this. Those formats say where their tables are, and their readers already return them.

What would make it a failure even if it works: a table reader that invents rows, so that `items` holds lines the page does not; or reader fixes that move a number, a date, or a total that was right.

## 4. Approaches considered

**A. By how words line up only.** Cells from gaps in a line, columns from edges that align down the page. Works on every source. On a page with a drawn grid it throws away the best evidence and can split a cell whose text has a wide gap in it.

**B. By ruling lines only.** Exact where a page draws a full grid. Most invoices draw at most a box round the heading and a rule under it, and a recognized page has no drawing at all.

**C. Rulings where a page has a grid, alignment otherwise, one result shape.** Chosen. The two readings share everything after cells are found: heading row, typed numbers, rows, continuation.

For `items`, the amount column is the one whose figures add up to the invoice's total. That is the same idea the workbook reader uses (the total is what the lines come to), with arithmetic standing in for formulas. The alternative, trusting a heading such as `Amount`, was set aside as the first choice: headings vary without end, and a column that adds up needs no heading. A heading is used only to name the other columns.

## 5. The reader fixes

Numbered as in the report.

| # | Reported | What is done | Step |
| --- | --- | --- | --- |
| 8 | `includeCandidates` lists none for money fields | The candidates for subtotal, tax, total, and amount due are listed the same way as those for numbers and dates | 1 |
| 1, 2 | A subtotal, or one section's total, returned as the invoice's | Diagnosed with 8 on real pages, then fixed in how totals are chosen, test first | 1 |
| 7 | Date shapes not read | `05.Sep.2031`, a timestamp (`2031-09-05T10:00:00`), a weekday before the date, and a date that ends its value instead of opening it | 1 |
| 6 | Labels for the invoice number | `Reference Number`, `Cr. Note`, a `Tax Invoice` followed by its number, and the bare forms of decision 8 | 1 |
| 4 | Freight and "Payable in USD" | A freight or shipping label fills `shippingCost`; a currency named in such a phrase is the invoice's | 1 |
| 9 | `languages` appears to do nothing | Decision 9 | 1 |
| 10 | Noise on stderr | Decision 10 | 1 |
| 3 | A part's serial returned as the aircraft's | A serial that stands inside a table's rows is a line's, not the aircraft's | 5 |
| 5 | `items` empty | Section 6 | 5 |
| 11 | No header and footer split on a recognized layout | **Not built in this work.** The table reader turned out not to need it: a table is linked to the one it carries on by where its columns stand, whatever lines lie between. Marking repeated lines on any layout is its own piece, still open | later |

## 6. What gets built

**Ruling lines.** `PageLayout` gains `rulings`: the horizontal and vertical lines a page draws, each as a segment in the same frame as the words. A stroked straight segment is one; a box's outline is four; a filled box thinner than `RULING_THICKNESS` is one along its length. Curves and slanted lines are left out. Lines that run on from each other are joined. Every reader but the PDF's gives an empty list.

As built (step 2): a stroke broader than `RULING_THICKNESS` is a bar and no ruling, and no line shorter than that is kept. Two pieces are one line when they lie within `RULING_JOIN` of each other's line and overlap or end within `RULING_JOIN` of each other; the joined line lies where its longest piece does. A line counts as running across or up when its ends stray no more than a tenth of a point (`HAIR`). Clipping is not followed. A page turned to read upright, by its own text or by the recognizer, gives its rulings in the turned frame with its words.

**Cells and columns.** On a page with a grid (rulings that cross to make at least two columns and two rows), a cell is what the grid encloses. Otherwise a line is split into cells where the gap between two words is wider than `GAP_EM` of the line's type size (the split the invoice reader already makes), and columns are the edges that cells share down the page: right edges for numbers, within `EDGE_TIGHT`, then left edges and centers within `EDGE_LOOSE`.

**A table** is a run of lines, one after another, that fill the same columns: at least `MIN_ROWS` of them, in at least two columns. A line between two rows that fills only a text column belongs to the row above it (a description that wraps). A lone amount on the line under a row belongs to that row.

**The heading row** is the line above the first row whose cells sit over the columns and hold words, not numbers.

**Typed numbers.** A cell that reads as a number is parsed once: its value, its sign (a leading minus, a trailing minus, brackets), its currency where it names one, and which mark it uses for decimals.

**Continuation.** A table at the top of a page continues the last table of the page before when their columns stand at the same places. Lines marked as a page's header or footer are passed over on the way.

**The result**, for each page: its tables, each with `columns` (`x0`, `x1`, alignment, text or number), `heading` cells, `rows` of cells (`text`, `number`, the indexes of its words in the page), its box, whether a grid or alignment found it, and the table it continues.

**Verbs.** In the PDF binding: `tables(buffer)`, `tablesAsync(buffer)`, and `tablesFromLayout(pages)` with its twin for a layout the caller holds (a recognized one, or one read earlier). The other bindings that produce pages can gain the same verbs later without new code in the shared crate.

**`items`.** The invoice reader takes the tables of the pages it reads. A column whose numbers add up to the invoice's total, to the cent, is the amount column, and each of its rows is an item: the row's text cells are its description, and a quantity and a unit price are taken where two other number cells of the row multiply to its amount. Where no column adds up, `items` stays empty and a warning says a table was found whose lines do not come to the total. A total the page gives no label for is not guessed from a table in this work.

The numbers named above: `RULING_THICKNESS` (3 points), `RULING_JOIN` (1 point), `HAIR` (a tenth of a point), `GAP_EM` (existing, 2.5), `EDGE_TIGHT`, `EDGE_LOOSE`, `MIN_ROWS`.

### As built (steps 3 to 5)

Where the building departed from the paragraphs above, this is what stands.

**Cells and columns.** A line is cut at gaps of `GAP_EM` (2.5 em), the cut the invoice reader already makes. Columns are not clustered edges: a column is the cells that stand over each other, a cell standing over a column when they share more than a point across the page (`TOUCH`). A cell over two columns is cut where the columns part it, word by word, when no word of it lies between columns after the first cell; otherwise the line is not a line of the table. Two cells of one line over one column mean the line is cut finer than the table, and a table begins at it. `EDGE_TIGHT_EM` (0.2) and `EDGE_LOOSE_EM` (0.6) only name a column's alignment: whichever of the right edges, the left edges, and the middles of its cells lie closest together, within the loose measure; cells all as wide as each other, to within the tight measure at both edges, are taken as figures or as words are set, by what the column holds.

**A table** needs `MIN_ROWS` (2) lines of two cells or more when one holds a number, and `WORDS_ONLY_ROWS` (3) when none does. A line more than `ROW_GAP_EM` (3 em) below the last is not a line of the table. A line that fills one column carries on the row above when it lies within `WRAP_GAP_EM` (1 em) below it: words under words, where the row holds a number; a number under an empty cell. Otherwise it is a row with one cell, and such rows at the foot of a table are dropped.

**By its grid.** Lines up the page that share at least half (`SHARED`) of the shorter one's length are the sides of one table's columns, and the table is as wide as the lines across that cross them. A line across that spans four fifths (`SPANNED`) of that width marks off rows. Between two such lines the lines of text are one row where no more than one holds a number, and a row each otherwise. Lines meet within a point and a half (`REACH`). A frame with fewer than two rows is no table.

**The heading row** is the first row when it holds no number and the rows under it have a column in which more than half of the filled cells are numbers. A line over a table that its own gaps do not cut is fitted as the heading word by word, when every word stands over one column. A heading set on two lines gives its second line as a row.

**Continuation.** A table is linked to the nearest before it, on its page or on the page before, with as many columns, each overlapping the one in its place and no other. That covers a table cut by a line of prose as well as one carried over a page break, and it needs no marking of page headers and footers.

**The result.** `rows` is an array of rows, each an array of cells, one for each column. A cell has `text`, `number` (`value` with its sign, `currency`, `symbol`, `decimal`), `words` (indexes into the page's words), and `spans` (the line and the stretch of its text, counted as JavaScript counts a string). `continues` has the page's number, the page's place among the pages read, and the table's place on that page.

**Verbs.** `tablesPerPage(buffer)`, `tablesPerPageAsync`, `tablesFromLayout(pages)`, `tablesFromLayoutAsync`, and `tables()` and `tablesAsync()` on the class, in the PDF binding and its WebAssembly builds (the worker client included). They read a PDF's own text; a scan goes through `layoutWithOcr` and `tablesFromLayout`.

**Other formats.** Every reader that reads invoices through the shared page reader returns `items` the same way, Word documents and recognized pictures among them. Workbooks do not: they read by labels alone (`read_pages_by_labels`), and their items still come only from the cells their total adds up.

**`items`.** Tables are followed along their links. A column of figures is the amount column when the rows that state neither a total nor a charge come to the subtotal, the total, or the total less the tax and freight stated apart; failing that, when the rows that state no total (charges among them) come to the total or the subtotal. Columns are asked from the right. Rows that open with a label of a total (`Subtotal`, `Total Parts`, `Amount Due`) are never lines. At least half of the lines must have words. The description is the column of words with the most letters; a quantity and a unit price are the two other columns whose figures multiply to the amount in at least half of the lines, the quantity being the one fewer of whose figures are written as money. Where a second chain also adds up, the first is returned and a warning names the page of the other. Where none does, no items are returned and a warning says so. Rows from the top down to some row (for a table with totals that have no label) are not tried.

**The serial (item 3).** Not as first written. A serial among the item rows is often the aircraft's own, named in a line, so it is not thrown out: it is ranked a tenth (`AMONG_LINES`) below one that stands apart from the lines, and where the one returned stands among the lines a warning says it may be a part's. Each starts from a reasoned value, is checked on the sample, and is written into the ledger with what it was measured against.

## 7. Build order

Each step is test first, leaves the workspace green, and is measured before the next begins. Nobody but Andrew commits, bumps a version, or releases.

1. **Reader fixes** (section 5, step 1 rows), in the order listed. After each: the sample read before and after, with every field that moved looked at.
2. **Ruling lines** in the PDF reader and on `PageLayout`. Measured: how many sample pages draw any, and how many draw a grid.
3. **The table primitive** in `contentdown`: repeated lines, cells, columns, tables, heading, typed numbers, continuation. Measured: how many sample invoices have a table, and in how many some number column adds up to the total the reader returns.
4. **The verbs** in the PDF binding, with twins, declarations, and documentation.
5. **`items`** from tables, and the serial fix. Measured: how many sample invoices return items that come to their total.

Later, not in this work: label and value pairs; the same verbs on the other bindings.

## 8. Testing

Tracked tests build their pages in code (the helper the invoice reader's tests already use, extended with drawn lines) and their PDFs in code where a content stream is what is tested. Text is invented. Each rule gets a test that fails without it, checked by taking the rule out.

The sample is PDFs from the archive that have their own text, read in place. What is measured on it is written to `reference/` and reported in conversation.

## 9. Ledger

One line for each step finished and each ruling made on the way.

- Ruling: the plan is section 7 of this file, not a file of its own. The approach was approved in conversation and one writeup was asked for. If wrong, the cost is splitting this file in two.
- Ruling: the work is done in the main working tree with no branch and no commits, as before. Andrew commits the whole tree for each release.
- Step 1, candidates for money fields (report item 8): done (2026-12-13). `includeCandidates` now lists subtotal, tax, shipping, total, and amount due, each amount once.
- Step 1, wrong totals (items 1, 2) and freight (item 4): done (2026-12-13). Freight is a part of the sum and fills `shippingCost`. A subtotal that only equals a total no longer sets aside a larger total, or amount due, that stands on its page, is as well labeled, and is in the same currency. The totals of a part (`Total Labor`, `Total Parts`, `Total For This ...`) are known to the vocabulary as labels of something else. A label with its amount on its own line takes no second amount from the line below. An amount takes its currency from the code beside it on its line, or in its label. Measured on the sample before and after against the amounts key; the figures are in `reference/pdf-tables-measurements.md`.
- Ruling: a rule that treated any total with words between its label and its amount as the total of a part was built first and withdrawn after measuring: `Total Debit` and `Total incl. VAT` are invoice totals. The vocabulary list replaced it. If wrong, the cost is part totals this list does not name still being offered as totals, which is what happened before.
- Step 1, date shapes (item 7): done (2026-12-13). A named month between marks (`05.Sep.2031`), a moment (`2031-09-05T10:00:00Z`, read as its day, with no zone assumed), and a weekday before the date are read. A date that stands further along in its label's value is read where no label has one at its opening, so no date that was returned moved.
- Step 1, labels for the invoice number (item 6): done (2026-12-13). `Tax Invoice` and `Cr. Note` are labels of the number; `Nº` reads as `N°`; a number in two words (`AB 10045`) is read where no label gave one in one word; and a line that opens with a bare word for a number (`No.`, `Nº`, `Nr`, `Number`) or with a reference (`Reference Number`, `Ref No`, `Our Ref`) gives the number where no label of the invoice's own did, at 0.80. Decision 8 is settled by this: the bare forms ship, because they are asked last and are outside the vocabulary.
- Ruling: the bare forms and `Reference` were first added to the vocabulary as labels, and the two-word reading to the identifier every field shares. Measured, that moved order numbers and serials that were right, so all three were taken out and rebuilt as readings of the invoice number only. If wrong, the cost is a bare `No.` in the middle of a line (not opening it) still going unread.
- Step 1, the currency a page says it is payable in (item 4): done (2026-12-13). A currency's code after `in` (or `en`) on a line that speaks of paying or of prices (`Payable in USD`, `All amounts are in EUR`) is the page's, where no amount, glyph, or column gave one. It is asked last, so no currency that was returned moved.
- Step 1, `languages` (item 9, decision 9): done (2026-12-13). The option's documentation now says what it does: every language's labels are always read, and the option says which to prefer where two readings tie. Changed in the shared crate, in each binding's source, and in each binding's tracked declarations, which carry the same sentence.
- Step 1, noise on stderr (item 10, decision 10): done (2026-12-13). Every Tesseract the recognizer starts is told to write its remarks to the file that keeps nothing (`debug_file`), before it loads its language data, so a failed load is quiet too and is still reported by what is returned. A test reads a nearly blank picture in a process of its own and fails on anything written to stderr. On Windows the file is `nul`, which could not be run here.
- Step 1, each rule taken out in turn (2026-12-13). Every rule added in this step was removed by itself and the tests run: each now has a test that fails without it, the words of each list included. Three rules turned out to change nothing and were deleted instead of tested: a guard against a third word in a two-word number, a guard against a labeled line under a bare number label, and two of the words of paying (the totals labels already cover them).
- Ruling: under a bare number label (`No.`, `Reference Number`) the number is the one word after it. A two-word reading there was built first; on the sample it found nothing the one-word reading did not, and it reads `NO. ORDER 4500012` as a number named `ORDER 4500012`. If wrong, the cost is a two-word number under a bare label going unread.
- Step 1 closed (2026-12-13): format check clean, clippy clean over the workspace with warnings as errors, every workspace test passing, and the literals of every line this work adds looked for in the sample's text and in the report. That last check found values in new tests that had been modeled on real pages; each was replaced with an invented one before anything was handed over.
- Step 2, ruling lines: built (2026-12-13). The PDF reader follows the path operators and the line width, and `PageLayout.rulings` holds the lines a page draws across it and up it, joined, in the frame of its words. In the PDF binding a page object has `rulings` (a page a caller builds may leave it out). Every other reader gives an empty list. `RULING_THICKNESS` is 3 points: measured on the sample at 1, 2, 3, 4, 6, and 12, the count of pages that draw a grid is flat from 2 to 6, so 3 stands. `RULING_JOIN` is 1 point and `HAIR` a tenth of a point, both reasoned and not yet varied. The invoice fields of the sample are the same with rulings read as without. Figures in `reference/pdf-tables-measurements.md`.
- Step 2 closed (2026-12-13): each rule taken out in turn has a test that fails without it (two that changed nothing were deleted: a flag for curves in a filled shape, and a new subpath after a close); format check and clippy clean; every workspace test passing.
- Step 3, the table reader: built (2026-12-13), in `contentdown::tables`. What stands is in section 6 under "As built". Numbers fixed so far by reasoning and by the sample's first reading, not yet each varied: `MIN_ROWS` 2, `WORDS_ONLY_ROWS` 3, `ROW_GAP_EM` 3, `WRAP_GAP_EM` 1, `EDGE_TIGHT_EM` 0.2, `EDGE_LOOSE_EM` 0.6, `TOUCH` 1 point, `REACH` 1.5 points, `SHARED` a half, `SPANNED` four fifths.
- Ruling: columns are cells that stand over each other, not clustered edges, and a cell that runs into the next is cut by the table's own columns. The design's edge tolerances only name a column's alignment. If wrong, the cost is a table whose every row has two columns too close to cut coming out with those two as one.
- Ruling: a table carries another on by where its columns stand, on its own page as well as over a page break, so a table cut by a line of prose is a chain of tables. Report item 11 (marking repeated page headers and footers on any layout) is not needed for this and was not built. If wrong, the cost is a page footer that happens to stand in a table's columns being taken as a row.
- Ruling: the application's own table reader was not available to read beside this (decision 7 was never answered), so step 3 was built from its description. If it does things this one does not, they are found by comparing the two on the work side.
- Step 4, the verbs: built (2026-12-13). The addon, its OCR build, and its WebAssembly builds were rebuilt, their declarations regenerated, and their suites run.
- Step 5, line items and the serial: built (2026-12-13). Measured on the sample before and after; figures in `reference/pdf-tables-measurements.md`.
- Ruling: the serial rule was changed after measuring. Barring every serial among the item rows removed serials that were the aircraft's own. What stands is a lower rank and a warning. If wrong, the cost is a part's serial still returned as the aircraft's where the page gives no other, now with a warning beside it.
- Ruling: where a summary and the detail behind it both come to the total, the first in reading order is returned and the other is named in a warning. Choosing between them stays with the application (decision 5).
- Ruling: the link between tables was loosened once (as many columns, each over the one in its place, a column over its neighbor's place allowed) and put back after measuring: loosened, blocks of labels and values were linked to the tables under them, and invoices that had items lost them. "And no other" stands. If wrong, the cost is a table whose long cells run under the next column's place on one page not being linked to its other half.
- Steps 3 to 5 closed (2026-12-13): each rule of the table reader and of the line items was taken out in turn. Half had no test that failed without them on the first run; each now has one, and those that changed nothing were deleted. Format check and clippy clean, and every workspace test passing.
- Closed for review (2026-12-13): nothing is committed. Each binding that reads invoices was rebuilt and its own suite run against the new reader; the PDF binding's base, OCR, and WebAssembly builds were rebuilt, their declarations regenerated, and their suites run. The recognizer's silence was checked end to end through the OCR build on a scan, a fax image, and a PDF of text. The literals of every added line were looked for in the sample's text and in the report once more.
- Open, for Andrew: whether the application's own table reader can be read beside this one; whether a sheet's page should give a workbook items from tables where its formulas give none; whether rows from the top of a table down to an unlabeled total should be tried as items; and report item 11.
