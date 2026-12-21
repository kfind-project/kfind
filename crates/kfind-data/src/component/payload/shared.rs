use super::{
    ANALYSIS_BYTES, COMPONENT_BYTES, PayloadLayout, StringLayout, StructuralAnalysis, record_words,
};
use crate::DataError;
use crate::component::resource_error;
use std::collections::BTreeMap;

// The wide layout remains available for input exceeding a narrow field.
pub(super) fn encode(
    groups: &[(&String, Vec<StructuralAnalysis>)],
    strings: &BTreeMap<String, u32>,
) -> Option<Vec<u8>> {
    let mut freq = BTreeMap::new();
    for (_, rows) in groups {
        for row in rows {
            *freq.entry(row).or_insert(0usize) += 1;
        }
    }
    let mut ranked: Vec<_> = freq.into_iter().collect();
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let mut bytes = Vec::new();
    bytes.extend(u16::try_from(ranked.len()).ok()?.to_le_bytes());
    let mut ids = BTreeMap::new();
    for (i, (row, _)) in ranked.into_iter().enumerate() {
        ids.insert(row, u16::try_from(i).ok()?);
        bytes.extend(u16::try_from(strings[&row.pos]).ok()?.to_le_bytes());
        bytes.extend(u16::try_from(row.components.len()).ok()?.to_le_bytes());
        let mut start = 0;
        for part in &row.components {
            if part.start != start {
                return None;
            }
            bytes.extend(u16::try_from(part.end).ok()?.to_le_bytes());
            bytes.extend(u16::try_from(strings[&part.pos]).ok()?.to_le_bytes());
            start = part.end;
        }
    }
    for (_, rows) in groups {
        bytes.push(u8::try_from(rows.len()).ok()?);
    }
    for (key, _) in groups {
        bytes.push(u8::try_from(key.len()).ok()?);
    }
    let mut high = Vec::new();
    for (_, rows) in groups {
        for row in rows {
            let [lo, hi] = ids[row].to_le_bytes();
            bytes.push(lo);
            high.push(hi);
        }
    }
    bytes.extend(high);
    Some(bytes)
}

#[derive(Clone, Debug)]
pub(super) struct Pool {
    pub offsets: Vec<u32>,
    // One entry per analysis. WASM keeps the template ID to avoid
    // reconstructing it in linear memory. Native caches the POS directly.
    pub lookup_ids: Vec<u16>,
    pub templates: Vec<[u8; ANALYSIS_BYTES]>,
    pub parts: Vec<[u8; COMPONENT_BYTES]>,
}

fn triple(a: u32, b: u32, c: u32) -> [u8; 12] {
    let mut row = [0; 12];
    row[..4].copy_from_slice(&a.to_le_bytes());
    row[4..8].copy_from_slice(&b.to_le_bytes());
    row[8..].copy_from_slice(&c.to_le_bytes());
    row
}

fn next(input: &mut &[u8]) -> Option<u16> {
    let (bytes, rest) = input.split_first_chunk::<2>()?;
    *input = rest;
    Some(u16::from_le_bytes(*bytes))
}

impl PayloadLayout {
    pub(in crate::component) fn parse_shared(
        source: &str,
        mut input: &[u8],
        surface_count: u32,
        analysis_count: u32,
        component_count: u32,
        string_bytes: &[u8],
        strings: &StringLayout,
    ) -> Result<(Self, BTreeMap<String, u32>), DataError> {
        let invalid = || resource_error(source, "invalid shared analysis table");
        let n = usize::try_from(surface_count).map_err(|_| invalid())?;
        let m = usize::try_from(analysis_count).map_err(|_| invalid())?;
        let total = usize::from(next(&mut input).ok_or_else(invalid)?);
        if total == 0 || total > m || n > m || m > input.len() / 2 || n > input.len() / 2 - m {
            return Err(invalid());
        }
        let mut templates = Vec::with_capacity(total);
        let mut parts = Vec::new();
        let mut lengths = Vec::with_capacity(total);
        for _ in 0..total {
            let pos = u32::from(next(&mut input).ok_or_else(invalid)?);
            let count = next(&mut input).ok_or_else(invalid)?;
            if !strings.contains(pos) {
                return Err(invalid());
            }
            templates.push(triple(
                pos,
                u32::try_from(parts.len()).map_err(|_| invalid())?,
                u32::from(count),
            ));
            let mut start = 0;
            for _ in 0..count {
                let end = next(&mut input).ok_or_else(invalid)?;
                let tag = u32::from(next(&mut input).ok_or_else(invalid)?);
                if end <= start || end > 255 || !strings.contains(tag) {
                    return Err(invalid());
                }
                parts.push(triple(u32::from(start), u32::from(end), tag));
                start = end;
            }
            lengths.push(start);
        }
        if input.len() != 2 * (m + n) {
            return Err(invalid());
        }
        let (counts, rest) = input.split_at(n);
        let (sizes, refs) = rest.split_at(n);
        let (low, high) = refs.split_at(m);
        let mut offsets = Vec::with_capacity(n + 1);
        let mut lookup_ids = Vec::with_capacity(m);
        let mut actual = vec![0u32; strings.len()];
        let mut used = vec![false; total];
        let mut seen = 0u32;
        let mut components = 0u32;
        offsets.push(0);
        for (&count, &len) in counts.iter().zip(sizes) {
            seen += u32::from(count);
            if count == 0 || len == 0 || seen > analysis_count {
                return Err(invalid());
            }
            for _ in 0..count {
                let i = lookup_ids.len();
                let id = u16::from_le_bytes([low[i], high[i]]);
                let slot = usize::from(id);
                let [pos, _, num] = record_words(templates.get(slot).ok_or_else(invalid)?);
                if num != 0 && lengths[slot] != u16::from(len) {
                    return Err(invalid());
                }
                used[slot] = true;
                actual[usize::try_from(pos).map_err(|_| invalid())?] += 1;
                components = components.checked_add(num).ok_or_else(invalid)?;
                lookup_ids.push(if cfg!(target_arch = "wasm32") {
                    id
                } else {
                    u16::try_from(pos).map_err(|_| invalid())?
                });
            }
            offsets.push(seen);
        }
        if seen != analysis_count || components != component_count || used.contains(&false) {
            return Err(invalid());
        }
        let mut stats = BTreeMap::new();
        for (i, count) in actual.into_iter().enumerate().filter(|(_, v)| *v > 0) {
            let pos = strings
                .get(string_bytes, u32::try_from(i).map_err(|_| invalid())?)
                .ok_or_else(invalid)?;
            stats.insert(pos.to_owned(), count);
        }
        let pool = Pool {
            offsets,
            lookup_ids,
            templates,
            parts,
        };
        Ok((
            Self {
                shared: Some(Box::new(pool)),
                surface_count,
                analysis_count,
                component_count,
                offsets_start: 0,
                surface_lengths_start: 0,
                analysis_records_start: 0,
                component_records_start: 0,
            },
            stats,
        ))
    }
}
