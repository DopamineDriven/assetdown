import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { WorkupService } from "@/__test__/workup.ts";
import {
  DocxPdf,
  __napiBindingTarget,
  docxToPdf,
  docxToPdfAsync,
  docxToPdfUnchecked,
  docxToPdfUncheckedAsync
} from "@/index.js";

/**
 * The WebAssembly build.
 *
 * `yarn test:wasi` sets `NAPI_RS_FORCE_WASI=error`, which makes the generated
 * loader require the wasm binding and throw when there is none. Under plain
 * `yarn test` the native addon loads and this suite skips itself.
 *
 * Two things differ from native here. Async work runs on worker threads over
 * shared memory, so the promise verbs get the attention. And a panic cannot be
 * caught: it ends the thread it is on and the call never answers. The engine
 * panics when it saves its list of the machine's fonts, which WebAssembly has
 * no way to do, so the build must never ask it to.
 */
const t = new WorkupService();
const skip =
  __napiBindingTarget === "native"
    ? "the native addon is loaded; run yarn test:wasi"
    : false;

describe("wasm32-wasi build", { skip }, () => {
  /** Three pictures, each a metafile that wraps one bitmap. */
  const sample = t.getFixtureBuff("Harvati-2003.docx");
  const notDocument = Buffer.from("not a zip at all");
  const isPdf = (bytes: Buffer) =>
    bytes.subarray(0, 5).toString("latin1") === "%PDF-";

  it("should load the wasm32-wasi binding and not the native addon", {}, () => {
    assert.equal(__napiBindingTarget, "wasm32-wasi");
  });
  it(
    "should convert and check a document with no options at all",
    {},
    () => {
      // No options is where the font cache would be on, were it ever on here.
      const { pdf, pages, report } = docxToPdf(sample);
      assert.equal(isPdf(pdf), true);
      assert.equal(pages >= 1, true);
      assert.equal(report.complete, true);
      assert.deepEqual(report.pictures, {
        expected: 3,
        matched: 3,
        unchecked: 0,
        linked: 0
      });
    }
  );
  it(
    "should give the same from a promise, and from a cache that was asked for",
    {},
    async () => {
      const first = docxToPdf(sample);
      const twin = await docxToPdfAsync(sample);
      assert.deepEqual(twin.report, first.report);
      assert.equal(twin.pdf.equals(first.pdf), true);
      // Asking for the cache changes nothing: there is nowhere to keep one.
      const asked = await docxToPdfAsync(sample, { fontCache: true });
      assert.deepEqual(asked.report, first.report);
    }
  );
  it("should take several conversions at once", {}, async () => {
    const converter = new DocxPdf();
    const first = converter.convert(sample);
    const all = await Promise.all(
      Array.from({ length: 6 }, () => converter.convertAsync(sample))
    );
    for (const one of all) {
      assert.deepEqual(one.report, first.report);
    }
  });
  it("should convert without the check, both ways", {}, async () => {
    const now = docxToPdfUnchecked(sample);
    assert.equal(isPdf(now.pdf), true);
    const later = await docxToPdfUncheckedAsync(sample);
    assert.equal(later.pdf.equals(now.pdf), true);
  });
  it(
    "should throw and reject for what is not a Word document, and for one it refuses",
    {},
    async () => {
      assert.throws(() => docxToPdf(notDocument), {
        message: /^not a Word document: /
      });
      await assert.rejects(docxToPdfAsync(notDocument), {
        message: /^not a Word document: /
      });
      await assert.rejects(
        docxToPdfAsync(sample, { limits: { entries: 1 } }),
        { message: /^refused: limit exceeded: / }
      );
    }
  );
});
