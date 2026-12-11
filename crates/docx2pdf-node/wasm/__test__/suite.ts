import assert from "node:assert/strict";
import { describe, it } from "node:test";

import type { Rm } from "@d0paminedriven/type-utils/utils";

import { WorkupService } from "@/__test__/workup.ts";

/** What the package exports, as a caller of it sees. */
type Root = typeof import("@d0paminedriven/docx2pdf-wasm");

/** Either build: the same verbs, and its own name for itself. */
type Binding = Rm<Root, "__napiBindingTarget"> & {
  readonly __napiBindingTarget: "wasm32-wasi" | "wasm32-wasip1";
};

/**
 * The WebAssembly package: the verbs of the main one, with no native addon
 * behind them and no entry that looks for one.
 *
 * It holds two builds, and this asks the same of both. The one with threads
 * is what a caller in Node gets from the package's name. The one without is
 * what a page or a worker with no shared memory can run, and is the
 * package's `threadless` entry. Each is imported by the name a caller would
 * use, so the package's own map of entries is what finds it.
 *
 * No conversion here turns the font cache off. The engine cannot keep one
 * under WebAssembly, and panics if it tries; a panic there is not caught. So
 * every conversion that answers is also the build keeping the cache off.
 */
export function wasmSuite(
  binding: Binding,
  flavor: Binding["__napiBindingTarget"]
) {
  const {
    DocxPdf,
    docxToPdf,
    docxToPdfAsync,
    docxToPdfUnchecked,
    docxToPdfUncheckedAsync
  } = binding;
  const fixtures = new WorkupService();
  const notDocument = Buffer.from("not a zip at all");
  const isPdf = (bytes: Buffer) =>
    bytes.subarray(0, 5).toString("latin1") === "%PDF-";

  describe(`the WebAssembly package (${flavor})`, () => {
    /** A short invoice, with a table, a link, and a footnote. */
    const sample = fixtures.getFixtureBuff("lo-pandoc.docx");
    /** A paper of eight pages with three pictures, each a metafile that wraps one bitmap. */
    const pictures = fixtures.getFixtureBuff("Harvati-2003.docx");

    it(
      "should be the build it is said to be, and never a native addon",
      {},
      () => {
        assert.notEqual(binding.__napiBindingTarget, "native");
        assert.equal(binding.__napiBindingTarget, flavor);
      }
    );

    it("should convert a document and say it is all there", {}, () => {
      const { pdf, pages, report } = docxToPdf(pictures);
      assert.equal(isPdf(pdf), true);
      assert.equal(pages >= 1, true);
      assert.equal(report.complete, true);
      assert.deepEqual(report.reasons, []);
      assert.deepEqual(report.pictures, {
        expected: 3,
        matched: 3,
        unchecked: 0,
        linked: 0
      });
      assert.equal(report.recordedPages, 8);
    });

    it("should convert without the check", {}, () => {
      const out = docxToPdfUnchecked(sample);
      assert.deepEqual(Object.keys(out).sort(), ["fonts", "pdf"]);
      assert.equal(isPdf(out.pdf), true);
      assert.equal(out.pdf.equals(docxToPdf(sample).pdf), true);
    });

    it("should give the same answer from each promise", {}, async () => {
      const now = docxToPdf(sample);
      const later = await docxToPdfAsync(sample);
      assert.equal(later.pdf.equals(now.pdf), true);
      assert.deepEqual(later.report, now.report);
      const unchecked = await docxToPdfUncheckedAsync(sample);
      assert.equal(unchecked.pdf.equals(now.pdf), true);
    });

    it("should keep its options in the class, built once", {}, async () => {
      const converter = new DocxPdf({ systemFonts: false, fontCache: true });
      assert.ok(converter instanceof DocxPdf);
      const now = converter.convert(sample);
      const later = await converter.convertAsync(sample);
      assert.deepEqual(later.report, now.report);
      assert.equal(
        (await converter.convertUncheckedAsync(sample)).pdf.equals(now.pdf),
        true
      );
    });

    it(
      "should throw and reject for what is not a Word document, and for one it refuses",
      {},
      async () => {
        assert.throws(
          () => docxToPdf(notDocument),
          /^Error: not a Word document: /
        );
        await assert.rejects(
          docxToPdfAsync(notDocument),
          /^Error: not a Word document: /
        );
        await assert.rejects(
          docxToPdfAsync(sample, { limits: { entries: 1 } }),
          /^Error: refused: limit exceeded: /
        );
        assert.throws(
          () => docxToPdf(sample, { maxPicturePixels: -1 }),
          /^Error: limit must be a whole number of 0 or more: maxPicturePixels$/
        );
      }
    );

    it("should take many calls at once", {}, async () => {
      // More waiting than any pool of workers has hands, and with no pool at all.
      const first = docxToPdf(sample);
      const all = await Promise.all(
        Array.from({ length: 24 }, () => docxToPdfAsync(sample))
      );
      for (const one of all) {
        assert.equal(one.pdf.equals(first.pdf), true);
        assert.deepEqual(one.report, first.report);
      }
    });
  });
}
