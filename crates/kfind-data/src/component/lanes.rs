use super::{DataError, resource_error};

// A block bounds temporary storage. Deltas continue across block boundaries.
const BLOCK: usize = 2 * 1024 * 1024;
const LEAF: u32 = 1 << 31;

pub(super) fn pack(index: &mut [u8]) {
    let mut scratch = vec![0; index.len().min(BLOCK)];
    let mut last = 0;
    for block in index.chunks_mut(BLOCK) {
        let n = block.len() / 4;
        for (i, unit) in block.as_chunks::<4>().0.iter().enumerate() {
            let mut word = u32::from_le_bytes(*unit);
            if word & LEAF != 0 {
                let id = word ^ LEAF;
                // Signed difference modulo 2^31, with the sign in the low bit.
                let diff = id.wrapping_sub(last);
                word = LEAF | ((diff << 1) ^ (0u32.wrapping_sub((diff >> 30) & 1)));
                last = id;
            }
            for (j, b) in word.to_le_bytes().into_iter().enumerate() {
                scratch[j * n + i] = b;
            }
        }
        block.copy_from_slice(&scratch[..block.len()]);
    }
}

pub(super) fn unpack(source: &str, index: &mut [u8], groups: u32) -> Result<(), DataError> {
    let mut scratch = vec![0; index.len().min(BLOCK)];
    let mut last = 0u32;
    let mut leaves = 0;
    let mut largest = 0;
    for block in index.chunks_mut(BLOCK) {
        let n = block.len() / 4;
        scratch[..block.len()].copy_from_slice(block);
        for (i, slot) in block.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut word = u32::from_le_bytes([
                scratch[i],
                scratch[n + i],
                scratch[2 * n + i],
                scratch[3 * n + i],
            ]);
            // Only leaf words advance the prefix sum. Branches on interleaved
            // leaf and transition slots are unpredictable in a dense trie.
            let flag = word >> 31;
            let mask = 0u32.wrapping_sub(flag);
            let diff = ((word & !LEAF) >> 1) ^ 0u32.wrapping_sub(word & 1);
            last = last.wrapping_add(diff & mask) & !LEAF;
            largest = largest.max(last);
            leaves += flag;
            word = (word & !mask) | ((LEAF | last) & mask);
            *slot = word.to_le_bytes();
        }
    }
    if largest >= groups {
        return Err(resource_error(source, "invalid Double-Array leaf"));
    }
    if leaves != groups {
        return Err(resource_error(source, "Double-Array leaf count mismatch"));
    }
    Ok(())
}
