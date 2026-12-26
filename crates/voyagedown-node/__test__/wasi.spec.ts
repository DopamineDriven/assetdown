import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { WorkupService } from "@/__test__/workup.ts";
import { VoyageDown, __napiBindingTarget, imageUsage } from "@/index.js";
import type { VoyageTokenCounts } from "@/index.js";

/**
 * The WebAssembly build.
 *
 * `yarn test:wasi` sets `NAPI_RS_FORCE_WASI=error`, which makes the generated
 * loader require the wasm binding and throw when there is none. Under plain
 * `yarn test` the native addon loads and this suite skips itself.
 *
 * What differs from native and gets the attention here is the async forms,
 * which run their work on the runtime's own worker and not on libuv's pool.
 */
const t = new WorkupService();
const skip =
  __napiBindingTarget === "native"
    ? "the native addon is loaded; run yarn test:wasi"
    : false;

describe("wasm32-wasi build", { skip }, () => {
  const small = new VoyageDown(t.smallTokenizer);
  const texts = ["hello", "", "hhello", "hellohello"];

  it("should load the wasm32-wasi binding and not the native addon", {}, () => {
    assert.equal(__napiBindingTarget, "wasm32-wasi");
  });
  it("should count the same as the native build", {}, () => {
    assert.deepEqual(small.countTokens(texts), {
      counts: [1, 0, 2, 2],
      total: 5
    });
    assert.deepEqual(small.countTokens([]), { counts: [], total: 0 });
  });
  it("should count an image the way Voyage's client counts it", {}, () => {
    for (const { width, height, pixels, tokens } of t.sized) {
      assert.deepEqual(imageUsage(width, height, t.imageLimits), {
        pixels,
        tokens
      });
    }
  });
  it(
    "should resolve each async form to what its sync twin returns",
    {},
    async () => {
      assert.deepEqual(
        await small.countTokensAsync(texts),
        small.countTokens(texts)
      );
      const opened = await VoyageDown.openAsync(t.smallTokenizer);
      assert.deepEqual(opened.countTokens(texts), small.countTokens(texts));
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
    "should throw from the sync forms and reject from the async ones for what cannot be read",
    {},
    async () => {
      const message = /^unsupported format: /;
      const notOne = Buffer.from("not a tokenizer");
      assert.throws(() => new VoyageDown(notOne), { message });
      await assert.rejects(VoyageDown.openAsync(notOne), { message });
      assert.throws(
        () => imageUsage(100, 100, { ...t.imageLimits, pixelsPerToken: 0 }),
        { message: /^invalid limits: / }
      );
    }
  );
  it(
    "should count each text as Voyage's client counts it",
    {
      skip: t.hasVoyageTokenizer
        ? false
        : `no ${t.voyageTokenizerPath}; fetch Voyage's tokenizer.json to run this test`
    },
    async () => {
      const voyage = new VoyageDown(t.voyageTokenizer);
      const expected = {
        counts: t.counted.map(([, count]) => count),
        total: 2319
      };
      const all = t.counted.map(([text]) => text);
      assert.deepEqual(voyage.countTokens(all), expected);
      assert.deepEqual(await voyage.countTokensAsync(all), expected);
    }
  );
});
