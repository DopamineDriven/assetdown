# @d0paminedriven/docx2pdf-wasm

[![CI](https://github.com/DopamineDriven/assetdown/actions/workflows/docx2pdf-node.yml/badge.svg?branch=main)](https://github.com/DopamineDriven/assetdown/actions/workflows/docx2pdf-node.yml)

Converts Word documents (`.docx`) to PDF as WebAssembly, and says whether anything in the document is missing from the PDF.

It is [`@d0paminedriven/docx2pdf`](https://www.npmjs.com/package/@d0paminedriven/docx2pdf) with no native addon behind it: the same Rust converter and the same check, built to run in Node, on a page, and in a worker runtime. Reach for it when the code has to run somewhere a native addon cannot. In Node alone, the main package loads a native addon where there is one and falls back to WebAssembly where there is not.

```sh
npm install @d0paminedriven/docx2pdf-wasm
yarn add @d0paminedriven/docx2pdf-wasm
pnpm add @d0paminedriven/docx2pdf-wasm
```

node &ge; 24. There is nothing else to install, and no flag to pass.

## Which entry to import

| Import                                     | What it is                                                                              | Where it runs                                  |
| ------------------------------------------ | --------------------------------------------------------------------------------------- | ---------------------------------------------- |
| `@d0paminedriven/docx2pdf-wasm`            | In Node, the build with threads. To a bundler building for a browser, the build without | Node; a page (see the limits below)            |
| `@d0paminedriven/docx2pdf-wasm/worker`     | The converter in a Web Worker of its own, answering by a promise                        | A page. This is the one to use in a browser    |
| `@d0paminedriven/docx2pdf-wasm/threads`    | The build with threads                                                                  | Node, and a page that is cross-origin isolated |
| `@d0paminedriven/docx2pdf-wasm/threadless` | The build without threads                                                               | Anywhere WebAssembly runs                      |
| `@d0paminedriven/docx2pdf-wasm/workerd`    | The build without threads, started from a module you compiled                           | A worker runtime such as Cloudflare Workers    |

Every entry says which build it is in `__napiBindingTarget`: `"wasm32-wasi"` with threads, `"wasm32-wasip1"` without. It is never `"native"`.

## In Node

```ts
import { readFile, writeFile } from "node:fs/promises";

import { DocxPdf, __napiBindingTarget } from "@d0paminedriven/docx2pdf-wasm";

// Make one and keep it: its options are built once.
const converter = new DocxPdf({ maxPicturePixels: 2 ** 28 });

const { pdf, pages, report } = await converter.convertAsync(
  await readFile("report.docx")
);
if (report.complete) await writeFile("report.pdf", pdf);
__napiBindingTarget; // "wasm32-wasi"
```

In this build the `*Async` verbs work off the main thread. The verbs, the options, the report, and what is refused are the main package's, and its README describes them.

## On a page

```ts
import { DocxPdfWorker } from "@d0paminedriven/docx2pdf-wasm/worker";

const converter = new DocxPdfWorker();

// `file` is a File, from an <input type="file"> or a drop.
const bytes = new Uint8Array(await file.arrayBuffer());
const { pdf, report } = await converter.docxToPdfAsync(bytes);

const url = URL.createObjectURL(new Blob([pdf], { type: "application/pdf" }));
```

The worker holds its own copy of the build and its memory, and the page stays free while a document is converted. Its verbs are the build's promise verbs, `docxToPdfAsync` and `docxToPdfUncheckedAsync`, with the same answers; a PDF arrives as a `Uint8Array`. `converter.ready` resolves once the worker can answer, and a call made before then waits for it. `converter.terminate()` ends the worker and gives its memory back, which is also the only way to stop a conversion once it has started.

The worker's file and the `.wasm` beside it are in the package's `dist` folder. A bundler that follows `new URL("./worker.js", import.meta.url)` finds them; an app that copies them elsewhere passes the worker's address to `new DocxPdfWorker(url)`.

## What differs from the native addon

- **Fonts.** WebAssembly sees no fonts of the machine it runs on. Pass the fonts a document needs as bytes, in `fonts`; a page can `fetch` them. With none, text is set in the engine's last-resort face, which has Latin letters and digits and little else, and the report says what was lost.
- **The font cache is always off.** There is nowhere to keep one, and `fontCache` changes nothing.
- **A failure of the engine cannot be caught.** In the native addon a panic comes back as `the layout engine failed: …`. Under WebAssembly it ends the instance: on a page the worker reports an error and every waiting call is rejected, and in Node a call on a worker thread never answers. Reading the source first, and refusing what cannot be trusted, is what keeps a hostile document from reaching that point; set `maxPicturePixels` when the documents are not your own.
- **Memory stops at 4 GiB,** and a conversion that needs more ends the same way.

## License

MIT. The engine, [`docxide-pdf`](https://github.com/sverrejb/docxide-pdf), is compiled in and is licensed under Apache-2.0.
