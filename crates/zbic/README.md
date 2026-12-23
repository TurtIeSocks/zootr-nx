# zbic

A decoder for ZBIC, the compression of NSO segments from Switch firmware 22
on (NSO flags bit 7): zstd frames with the magic `ZBIC` (0x4349425A) whose
FSE table headers are written with binary interpolative coding.

It is the decoding half of [ruzstd](https://github.com/KillingSpark/zstd-rs)
0.9.1, as published on crates.io, under its MIT license (`LICENSE`, kept as
it came). What changed from it:

- Left out: the encoder, the dictionary builder, the xxhash checksum (the
  `hash` feature) and the crate's tests and corpus.
- `common/mod.rs`: the frame magic is ZBIC's.
- `fse/fse_decoder.rs`: an FSE table header is read by `src/bic.rs`, which
  is ours, instead of as zstd writes it. That leaves `bit_io/bit_reader.rs`
  two bits to read from one byte, so it is gone.
- `decoding/block_decoder.rs` and `decoding/sequence_execution.rs`: a
  block's literals, and the literals after its last sequence, count toward
  the block's size limit. ruzstd 0.9.1 checks neither, so a crafted block
  could decode past it.
- `decoding/errors.rs`: a block's header and its body each say their own
  name when they can't be read. ruzstd 0.9.1 has the two swapped.
- `lib.rs`: adds `decode`, a segment's frames into a buffer of its size,
  and the frame tests. ruzstd's `decoding` and `io` modules stay public.
- A single literals stream must end where its symbols do, as four must,
  and 256 or more Huffman weights are refused however their loop ends.
- A bad RLE code has its own error, and an error that wraps another shows
  its message.
- Tidying: one padding skip, one update for the three code tables, `ilog2`
  for the highest set bit, and no dictionary test that asserted nothing.
