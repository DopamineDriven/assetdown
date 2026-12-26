import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { WorkupService } from "@/__test__/workup.ts";
import { VoyageDown, imageUsage } from "@/index.js";
import type { VoyageTokenCounts } from "@/index.js";

const t = new WorkupService();

describe("VoyageDown", () => {
  const small = new VoyageDown(t.smallTokenizer);
  const texts = ["hello", "", "hhello", "hellohello"];

  it("should count each text in the order given and sum them", {}, () => {
    assert.deepEqual(small.countTokens(texts), {
      counts: [1, 0, 2, 2],
      total: 5
    });
    assert.deepEqual(small.countTokens(["hhello"]), { counts: [2], total: 2 });
  });
  it("should count nothing for a batch of no texts", {}, () => {
    assert.deepEqual(small.countTokens([]), { counts: [], total: 0 });
  });
  it(
    "should resolve the async form to what the sync form returns",
    {},
    async () => {
      assert.deepEqual(
        await small.countTokensAsync(texts),
        small.countTokens(texts)
      );
      assert.deepEqual(await small.countTokensAsync([]), small.countTokens([]));
    }
  );
  it(
    "should load off the JavaScript thread to a tokenizer that counts the same",
    {},
    async () => {
      const opened = await VoyageDown.openAsync(t.smallTokenizer);
      assert.ok(opened instanceof VoyageDown);
      assert.deepEqual(opened.countTokens(texts), small.countTokens(texts));
    }
  );
  it(
    "should load what it was handed when the caller changes its buffer meanwhile",
    {},
    async () => {
      const bytes = t.smallTokenizer;
      const pending = VoyageDown.openAsync(bytes);
      bytes.fill(0);
      assert.deepEqual(
        (await pending).countTokens(texts),
        small.countTokens(texts)
      );
    }
  );
  it(
    "should return the same counts to 32 readers running at once",
    {},
    async () => {
      const expected = small.countTokens(texts);
      const readers = Array.of<Promise<VoyageTokenCounts>>();
      for (let i = 0; i < 32; i++) {
        readers.push(small.countTokensAsync(texts));
      }
      for (const result of await Promise.all(readers)) {
        assert.deepEqual(result, expected);
      }
    }
  );
  it(
    "should throw from the constructor and reject from openAsync for bytes that are not a tokenizer",
    {},
    async () => {
      const message = /^unsupported format: /;
      const notOne = Buffer.from("not a tokenizer");
      assert.throws(() => new VoyageDown(notOne), { message });
      assert.throws(() => new VoyageDown(Buffer.from("{}")), { message });
      assert.throws(() => new VoyageDown(Buffer.of(0xff, 0xfe)), { message });
      await assert.rejects(VoyageDown.openAsync(notOne), { message });
    }
  );
});

describe("imageUsage", () => {
  it("should count an image the way Voyage's client counts it", {}, () => {
    for (const { width, height, pixels, tokens } of t.sized) {
      assert.deepEqual(imageUsage(width, height, t.imageLimits), {
        pixels,
        tokens
      });
    }
  });
  it("should throw for bounds that contradict each other", {}, () => {
    const message = /^invalid limits: /;
    assert.throws(
      () => imageUsage(100, 100, { ...t.imageLimits, pixelsPerToken: 0 }),
      { message }
    );
    assert.throws(
      () => imageUsage(100, 100, { ...t.imageLimits, pixelsMin: 2_000_001 }),
      { message }
    );
  });
});

/**
 * Parity with Voyage's Python client, which is what Voyage bills by.
 *
 * It needs Voyage's own 7 MB `tokenizer.json`, which is not committed; without
 * the file the suite says so and skips itself.
 */
const skip = t.hasVoyageTokenizer
  ? false
  : `no ${t.voyageTokenizerPath}; fetch Voyage's tokenizer.json to run this suite`;

describe("VoyageDown with Voyage's tokenizer", { skip }, () => {
  const voyage = skip === false ? new VoyageDown(t.voyageTokenizer) : undefined;
  const texts = t.counted.map(([text]) => text);
  const counts = t.counted.map(([, count]) => count);

  it("should count each text as Voyage's client counts it", {}, () => {
    assert.ok(voyage);
    assert.deepEqual(voyage.countTokens(texts), { counts, total: 2319 });
  });
  it("should count a text alone as it counts it in a batch", {}, () => {
    assert.ok(voyage);
    for (const [text, count] of t.counted) {
      assert.deepEqual(voyage.countTokens([text]), {
        counts: [count],
        total: count
      });
    }
  });
  it(
    "should resolve the async form to what the sync form returns",
    {},
    async () => {
      assert.ok(voyage);
      assert.deepEqual(await voyage.countTokensAsync(texts), {
        counts,
        total: 2319
      });
    }
  );
  it(
    "should add up a text and two images to Voyage's count for the three together",
    {},
    () => {
      assert.ok(voyage);
      const text = voyage.countTokens(["hello world and more"]).total;
      const large = imageUsage(1000, 1000, t.imageLimits);
      const small = imageUsage(100, 100, t.imageLimits);
      assert.equal(text, 4);
      assert.equal(large.pixels + small.pixels, 1_050_000);
      assert.equal(text + large.tokens + small.tokens, 1878);
    }
  );
});
