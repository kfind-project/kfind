import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { brotliCompressSync, brotliDecompressSync, constants } from 'node:zlib';

const input = process.argv[2];
const bytes = readFileSync(input);
const compressed = brotliCompressSync(bytes, {
  params: { [constants.BROTLI_PARAM_QUALITY]: 6 },
});
assert.ok(bytes.equals(brotliDecompressSync(compressed)));
writeFileSync(`${input}.br`, compressed);
