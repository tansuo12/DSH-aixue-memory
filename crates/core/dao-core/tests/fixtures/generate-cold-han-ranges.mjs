#!/usr/bin/env node
// Generates the embedded HAN_RANGES table from the running Node/V8 Unicode
// Script=Han property (source of truth for the TS reference tokenizer).
// Usage: node crates/core/dao-core/tests/fixtures/generate-cold-han-ranges.mjs
const HAN = /\p{Script=Han}/u
const ranges = []
let start = -1
let previous = -1
let count = 0
for (let cp = 0; cp <= 0x10FFFF; cp += 1) {
  if (cp >= 0xD800 && cp <= 0xDFFF) {
    if (start >= 0) {
      ranges.push([start, previous])
      start = -1
    }
    continue
  }
  if (HAN.test(String.fromCodePoint(cp))) {
    count += 1
    if (start < 0) start = cp
    previous = cp
  } else if (start >= 0) {
    ranges.push([start, previous])
    start = -1
  }
}
if (start >= 0) ranges.push([start, previous])
console.error(`unicode=${process.versions.unicode} codepoints=${count} ranges=${ranges.length}`)
console.log(`// Unicode Script=Han ranges (Unicode ${process.versions.unicode}, ${count} code points, ${ranges.length} ranges).`)
console.log('// Generated from Node/V8 `\\p{Script=Han}` by')
console.log('// crates/core/dao-core/tests/fixtures/generate-cold-han-ranges.mjs.')
console.log('const HAN_RANGES: &[(u32, u32)] = &[')
for (const [a, b] of ranges) {
  console.log(`    (0x${a.toString(16).toUpperCase()}, 0x${b.toString(16).toUpperCase()}),`)
}
console.log('];')
