# Speech data

`cmudict.txt.gz` is the CMU Pronouncing Dictionary (https://github.com/cmusphinx/cmudict,
`cmudict.dict` on `master`, 2026-12-24), BSD-2-Clause style licence in `LICENSE.txt`
(credited in the repository's `NOTICE`). It keeps each word's first pronunciation only, one
`word PHONES...` line per word (126,052 words), gzipped with no timestamp. `anim`'s
`pronounce.rs` reads it once (`dictionary`).

To make it again: keep the lines of `cmudict.dict` whose word has no `(2)`-style suffix, drop
`#` comments, and `gzip -n -9`.
