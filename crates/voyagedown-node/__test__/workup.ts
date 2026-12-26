import { existsSync } from "node:fs";
import { resolve } from "node:path";

import { Fs } from "@d0paminedriven/fs";

/**
 *
 * For `Fs` derived methods
 *
 * to access any path, use the *Tmp styled methods
 *
 * to leverage the cwd, use the standard methods
 *
 * eg
 *
 * `readTmp` &rarr; Absolute, uses `resolve(...paths)` where `typeof paths = string[]`
 *
 * `fileToBuffer`&rarr; Standard, uses `relative(process.cwd(), path_arg_is_what_falls_in_here)`
 */
export class WorkupService extends Fs {
  constructor() {
    super(process.cwd());
  }

  public readAbsPath(paths: string[]) {
    return resolve(...paths);
  }

  /**
   * A BPE of four merges in the `1.0` layout Voyage publishes: small enough to
   * read, and to say by hand what a text counts as.
   */
  public get smallTokenizer() {
    return Buffer.from(
      JSON.stringify({
        version: "1.0",
        truncation: null,
        padding: null,
        added_tokens: [],
        normalizer: null,
        pre_tokenizer: null,
        post_processor: null,
        decoder: null,
        model: {
          type: "BPE",
          dropout: null,
          unk_token: null,
          continuing_subword_prefix: null,
          end_of_word_suffix: null,
          fuse_unk: false,
          byte_fallback: false,
          ignore_merges: false,
          vocab: { h: 0, e: 1, l: 2, o: 3, he: 4, hel: 5, hell: 6, hello: 7 },
          merges: ["h e", "he l", "hel l", "hell o"]
        }
      })
    );
  }

  /** The bounds `voyage-multimodal-3.5` publishes in its `client_config.json`. */
  public get imageLimits() {
    return {
      pixelsMin: 50_000,
      pixelsMax: 2_000_000,
      pixelsPerToken: 560
    } as const;
  }

  /**
   * Voyage's own `tokenizer.json`, which is 7 MB and is not committed. Fetch it
   * from https://huggingface.co/MongoDB/voyage-context-4/resolve/main/tokenizer.json
   * to run the suites that count with it.
   */
  public get voyageTokenizerPath() {
    return "__test__/fixtures/private/tokenizer.json" as const;
  }

  public get hasVoyageTokenizer() {
    return existsSync(
      this.readAbsPath([process.cwd(), this.voyageTokenizerPath])
    );
  }

  public get voyageTokenizer() {
    return this.fileToBuffer(this.voyageTokenizerPath);
  }

  /**
   * Texts chosen for where a tokenizer's splitter can go wrong, each with the
   * count Voyage's Python client gives it for `voyage-context-4`.
   */
  public get counted() {
    return [
      ["", 0],
      ["hello world", 2],
      ["Hello, world! It's a test.", 9],
      ["DON'T stop; we'Re here. I'LL go, they'd say.", 17],
      ["line one\nline two\n\n\nline five\r\n   \n", 10],
      ["   leading and trailing   ", 5],
      ["\t\ttabs\tand    spaces", 6],
      ["1234567890 3.14159 2026-12-26", 29],
      ["naïve café résumé", 7],
      ["nai\u0308ve cafe\u0301 re\u0301sume\u0301", 7],
      ["日本語のテキストと中文文本。한국어도", 14],
      ["emoji 👩‍👩‍👧‍👦 🇺🇸 🎉🎉", 20],
      ["<|endoftext|> and <|im_start|>user<|im_end|>", 6],
      ['fn main() { println!("{}", 1 + 2); }', 13],
      ["const x = {a: 1, b: [2, 3]} satisfies Record<string, unknown>;", 23],
      ["https://example.com/a/b?c=d&e=f#g", 12],
      ["ÀÉÎÕÜ ß ø Ω Ж ع ह", 13],
      ["a".repeat(1000), 125],
      ["The quick brown fox jumps over the lazy dog. ".repeat(200), 2001]
    ] as const;
  }

  /**
   * Image sizes, each with the pixels and tokens Voyage's Python client counts
   * it as for `voyage-multimodal-3.5`.
   */
  public get sized() {
    return [
      { width: 1, height: 1, pixels: 50_000, tokens: 89 },
      { width: 100, height: 100, pixels: 50_000, tokens: 89 },
      { width: 250, height: 200, pixels: 50_000, tokens: 89 },
      { width: 224, height: 224, pixels: 50_176, tokens: 89 },
      { width: 1000, height: 1000, pixels: 1_000_000, tokens: 1785 },
      { width: 1414, height: 1414, pixels: 1_999_396, tokens: 3570 },
      { width: 2000, height: 1000, pixels: 2_000_000, tokens: 3571 },
      { width: 4000, height: 3000, pixels: 2_000_000, tokens: 3571 }
    ] as const;
  }
}
