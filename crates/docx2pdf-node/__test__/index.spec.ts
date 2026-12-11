import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { WorkupService } from "@/__test__/workup.ts";
import {
  DocxPdf,
  docxToPdf,
  docxToPdfAsync,
  docxToPdfUnchecked,
  docxToPdfUncheckedAsync
} from "@/index.js";
import type { DocxPdfOptions, MissingFont } from "@/index.js";

class DocxPdfTest extends WorkupService {
  /**
   * Every conversion here leaves the machine's fonts out, so each result is the same on every
   * machine: text is set in the engine's last-resort face, which has Latin letters and digits
   * and little else.
   */
  public get plain() {
    return {
      systemFonts: false,
      fontCache: false
    } as const satisfies DocxPdfOptions;
  }

  public isPdf(bytes: Buffer) {
    return bytes.subarray(0, 5).toString("latin1") === "%PDF-";
  }

  /** Font faces as `name`, `name bold`, `name italic`, or `name bold italic`, in order. */
  public faces(fonts: MissingFont[]) {
    return fonts
      .map(
        (font) =>
          `${font.name}${font.bold ? " bold" : ""}${font.italic ? " italic" : ""}`
      )
      .sort();
  }
}

const t = new DocxPdfTest();
/** Three pictures, each a metafile that wraps one bitmap, and text the last-resort face has. */
const sample = t.getFixtureBuff("Harvati-2003.docx");
/** Text with characters the last-resort face lacks. */
const lossy = t.getFixtureBuff("Ongoing-Research-Notes.docx");
const first = docxToPdf(sample, t.plain);

describe("docxToPdf", () => {
  it("should return a PDF with its page count", {}, () => {
    assert.equal(t.isPdf(first.pdf), true);
    assert.equal(first.pages >= 1, true);
  });
  it(
    "should report a document whose text and pictures all came through as complete",
    {},
    () => {
      const { report } = first;
      assert.equal(report.complete, true);
      assert.deepEqual(report.reasons, []);
      assert.deepEqual(report.warnings, []);
      assert.equal(report.text.expected > 10_000, true);
      assert.equal(report.text.missing, 0);
      assert.deepEqual(report.text.missingCharacters, []);
      assert.deepEqual(report.pictures, {
        expected: 3,
        matched: 3,
        unchecked: 0,
        linked: 0
      });
      // What Word last recorded in the file.
      assert.equal(report.recordedPages, 8);
    }
  );
  it("should name each font face it could not find", {}, () => {
    assert.deepEqual(t.faces(first.report.fonts), [
      "Times New Roman",
      "Times New Roman bold",
      "Times New Roman italic"
    ]);
    for (const font of first.report.fonts) {
      assert.equal(font.replaces, undefined);
    }
  });
  it(
    "should hand the PDF back with what is missing when characters were lost",
    {},
    () => {
      const { pdf, pages, report } = docxToPdf(lossy, t.plain);
      assert.equal(t.isPdf(pdf), true);
      assert.equal(pages >= 1, true);
      assert.equal(report.complete, false);
      assert.equal(report.text.missing > 0, true);
      assert.equal(report.text.missing < report.text.expected, true);
      assert.deepEqual(report.reasons, [
        `letters and digits missing from the PDF: ${report.text.missing} of ${report.text.expected}`
      ]);
      let counted = 0;
      for (const missing of report.text.missingCharacters) {
        assert.equal([...missing.character].length, 1);
        assert.equal(missing.count > 0, true);
        counted += missing.count;
      }
      assert.equal(counted, report.text.missing);
    }
  );
});

describe("the same conversion every way it can be asked for", () => {
  it("should give the same PDF and report from docxToPdfAsync", {}, async () => {
    const twin = await docxToPdfAsync(sample, t.plain);
    assert.equal(twin.pdf.equals(first.pdf), true);
    assert.equal(twin.pages, first.pages);
    assert.deepEqual(twin.report, first.report);
  });
  it(
    "should give the same from a DocxPdf, called once or many times",
    {},
    async () => {
      const converter = new DocxPdf(t.plain);
      assert.equal(converter instanceof DocxPdf, true);
      const now = converter.convert(sample);
      assert.equal(now.pdf.equals(first.pdf), true);
      assert.deepEqual(now.report, first.report);
      // Three at once, on worker threads, sharing the one set of options.
      const later = await Promise.all([
        converter.convertAsync(sample),
        converter.convertAsync(lossy),
        converter.convertAsync(sample)
      ]);
      const [one, two, three] = later;
      assert.deepEqual(one.report, first.report);
      assert.equal(two.report.complete, false);
      assert.deepEqual(three.report, first.report);
      assert.equal(three.pdf.equals(first.pdf), true);
    }
  );
});

describe("unchecked conversion", () => {
  it(
    "should return the PDF and the missing fonts and no report, all four ways",
    {},
    async () => {
      const converter = new DocxPdf(t.plain);
      const results = [
        docxToPdfUnchecked(sample, t.plain),
        await docxToPdfUncheckedAsync(sample, t.plain),
        converter.convertUnchecked(sample),
        await converter.convertUncheckedAsync(sample)
      ];
      for (const result of results) {
        assert.deepEqual(Object.keys(result).sort(), ["fonts", "pdf"]);
        assert.equal(result.pdf.equals(first.pdf), true);
        assert.deepEqual(t.faces(result.fonts), t.faces(first.report.fonts));
      }
    }
  );
});

describe("options", () => {
  it("should convert with no options at all", {}, () => {
    // The machine's fonts are in play here, so only what holds on any machine is asked.
    const { pdf, pages, report } = docxToPdf(sample);
    assert.equal(t.isPdf(pdf), true);
    assert.equal(pages >= 1, true);
    assert.deepEqual(report.pictures, first.report.pictures);
    assert.equal(report.text.expected, first.report.text.expected);
  });
  it(
    "should print tracked changes as markup, which changes nothing where there are none",
    {},
    () => {
      const marked = docxToPdf(sample, { ...t.plain, revisions: "markup" });
      assert.deepEqual(marked.report, first.report);
      const last = docxToPdf(sample, { ...t.plain, revisions: "final" });
      assert.deepEqual(last.report, first.report);
    }
  );
  it("should search the font folders it is given", {}, () => {
    // A folder with no fonts in it leaves everything as it was.
    const out = docxToPdf(sample, {
      ...t.plain,
      fontDirs: [t.absPath(["__test__"])],
      fonts: []
    });
    assert.deepEqual(out.report, first.report);
  });
  it(
    "should refuse a document past a bound of the reader before converting it",
    {},
    async () => {
      const options = {
        ...t.plain,
        limits: { entries: 1 }
      } as const satisfies DocxPdfOptions;
      const message =
        /^refused: limit exceeded: the package has \d+ entries; the limit is 1$/;
      const converter = new DocxPdf(options);
      assert.throws(() => docxToPdf(sample, options), { message });
      assert.throws(() => docxToPdfUnchecked(sample, options), { message });
      assert.throws(() => converter.convert(sample), { message });
      assert.throws(() => converter.convertUnchecked(sample), { message });
      await assert.rejects(docxToPdfAsync(sample, options), { message });
      await assert.rejects(docxToPdfUncheckedAsync(sample, options), {
        message
      });
      await assert.rejects(converter.convertAsync(sample), { message });
      await assert.rejects(converter.convertUncheckedAsync(sample), {
        message
      });
    }
  );
  it(
    "should turn no picture away for its size until a ceiling is set",
    {},
    async () => {
      const photographs = t.getFixtureBuff("Muscles-of-mastication.docx");
      const open = docxToPdf(photographs, t.plain);
      assert.equal(t.isPdf(open.pdf), true);
      assert.deepEqual(
        [open.report.pictures.expected, open.report.pictures.matched],
        [7, 7]
      );
      const generous = docxToPdf(photographs, {
        ...t.plain,
        maxPicturePixels: 2 ** 28
      });
      assert.deepEqual(generous.report, open.report);
      const tight = {
        ...t.plain,
        maxPicturePixels: 1
      } as const satisfies DocxPdfOptions;
      const message =
        /^refused: limit exceeded: word\/media\/\S+ claims \d+ pixels; the limit is 1$/;
      assert.throws(() => docxToPdf(photographs, tight), { message });
      assert.throws(() => docxToPdfUnchecked(photographs, tight), { message });
      await assert.rejects(new DocxPdf(tight).convertAsync(photographs), {
        message
      });
    }
  );
  it(
    "should refuse a bound that is not a whole number of 0 or more",
    {},
    async () => {
      const bad = {
        ...t.plain,
        limits: { xmlNodes: 1.5 }
      } as const satisfies DocxPdfOptions;
      const message = "limit must be a whole number of 0 or more: xmlNodes";
      assert.throws(() => docxToPdf(sample, bad), { message });
      assert.throws(() => docxToPdfUnchecked(sample, bad), { message });
      assert.throws(() => new DocxPdf(bad), { message });
      await assert.rejects(docxToPdfAsync(sample, bad), { message });
      await assert.rejects(docxToPdfUncheckedAsync(sample, bad), { message });
      assert.throws(
        () => docxToPdf(sample, { ...t.plain, maxPicturePixels: -1 }),
        {
          message:
            "limit must be a whole number of 0 or more: maxPicturePixels"
        }
      );
    }
  );
});

describe("what is not a Word document", () => {
  it("should throw, and reject, saying so", {}, async () => {
    const converter = new DocxPdf(t.plain);
    for (const bytes of [Buffer.alloc(0), Buffer.from("not a zip at all")]) {
      const message = /^not a Word document: /;
      assert.throws(() => docxToPdf(bytes, t.plain), { message });
      assert.throws(() => docxToPdfUnchecked(bytes, t.plain), { message });
      assert.throws(() => converter.convert(bytes), { message });
      await assert.rejects(docxToPdfAsync(bytes, t.plain), { message });
      await assert.rejects(converter.convertAsync(bytes), { message });
      await assert.rejects(converter.convertUncheckedAsync(bytes), { message });
    }
  });
  it(
    "should name a legacy document or a locked one for what it is",
    {},
    () => {
      const ole = Buffer.from([
        0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0
      ]);
      assert.throws(() => docxToPdf(ole, t.plain), {
        message:
          "not a Word document: OLE compound file: a legacy .doc, or a document protected with a password"
      });
    }
  );
});
