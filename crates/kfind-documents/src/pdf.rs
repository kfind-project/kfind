use super::{Error, Extraction, Location};
use pdfluent_extract::{ExtractionLimits, PageExtractor};
use pdfluent_lopdf::{Document, LoadOptions, ObjectId, content::Operation};

// The extractor reports text matrix origins and positive glyph heights before
// applying the page graphics transform. Empty show operators need not produce
// blocks, so only use a transform shared by every text operation on the page.
fn page_transform(pdf: &Document, id: ObjectId, ops: &[Operation]) -> Option<[f64; 4]> {
    let mut current = Some([1., 1., 0., 0.]);
    let mut stack = Vec::new();
    let mut common = None;
    let mut external = false;
    for op in ops {
        match op.operator.as_str() {
            "q" => stack.push(current),
            "Q" => current = stack.pop()?,
            "cm" => {
                current = current.and_then(|[sx, sy, x, y]| {
                    let [a, b, c, d, e, f] = op.operands.as_slice() else {
                        return None;
                    };
                    if b.as_float().ok()? != 0. || c.as_float().ok()? != 0. {
                        return None;
                    }
                    Some([
                        sx * f64::from(a.as_float().ok()?),
                        sy * f64::from(d.as_float().ok()?),
                        x + sx * f64::from(e.as_float().ok()?),
                        y + sy * f64::from(f.as_float().ok()?),
                    ])
                });
            }
            "Do" => external = true,
            "Tj" | "TJ" | "'" | "\"" => {
                let transform = current?;
                if common.is_some_and(|prev| prev != transform) {
                    return None;
                }
                common = Some(transform);
            }
            _ => {}
        }
    }
    let [sx, sy, x, y] = common?;
    if sx <= 0. || sy == 0. || common == Some([1., 1., 0., 0.]) {
        return None;
    }
    if external {
        let (direct, inherited) = pdf.get_page_resources(id).ok()?;
        for resources in direct.into_iter().chain(
            inherited
                .into_iter()
                .filter_map(|key| pdf.get_dictionary(key).ok()),
        ) {
            if !resources.has(b"XObject") {
                continue;
            }
            let objects = resources.get_deref(b"XObject", pdf).ok()?.as_dict().ok()?;
            for (name, _) in objects.iter() {
                let stream = objects.get_deref(name, pdf).ok()?.as_stream().ok()?;
                if stream.dict.get(b"Subtype").ok()?.as_name().ok()? != b"Image" {
                    return None;
                }
            }
        }
    }
    Some([sx, sy, x, y])
}

pub(super) fn read(bytes: &[u8], out: &mut Extraction<'_>) -> Result<(), Error> {
    let limits = out.limits;
    let mut options = LoadOptions::new()
        .max_file_bytes(limits.input_bytes)
        .max_decompressed_size(limits.decoded_bytes);
    options.strict = true;
    let pdf = Document::load_mem_with_options(bytes, options).map_err(|e| match e {
        pdfluent_lopdf::Error::InvalidPassword => Error::Encrypted,
        pdfluent_lopdf::Error::DocumentTooLarge { .. }
        | pdfluent_lopdf::Error::StreamTooLarge { .. } => Error::Limit,
        _ => Error::Invalid,
    })?;
    if pdf.is_encrypted() || pdf.was_encrypted() {
        return Err(Error::Encrypted);
    }
    out.charge(pdf.objects.len())?;
    let mut budget = ExtractionLimits::default();
    budget.stream_bytes = Some(limits.decoded_bytes);
    budget.resource_bytes = Some(limits.decoded_bytes);
    let mut extractor = PageExtractor::new(&pdf, budget);
    let mut seen = std::collections::HashSet::new();
    for (index, id) in pdf.page_iter().enumerate() {
        out.check()?;
        if index >= limits.pages {
            return Err(Error::Limit);
        }
        if !seen.insert(id) {
            return Err(Error::Invalid);
        }
        let page = index + 1;
        let (mut blocks, ops) = extractor
            .blocks_and_operations(id, u32::try_from(page).map_err(|_| Error::Limit)?)
            .map_err(|_| Error::Limit)?;
        out.charge(blocks.len())?;
        let transform = page_transform(&pdf, id, &ops);
        drop(ops);
        // Keep glyph spacing in text units. Unequal page scales otherwise move
        // adjacent glyphs across the half-em cell threshold.
        let project = |bounds: [f64; 4]| {
            let Some([sx, sy, x, y]) = transform else {
                return bounds;
            };
            let [left, base, right, top] = bounds;
            let bottom = base * sy + y;
            [
                left * sx + x,
                bottom,
                right * sx + x,
                bottom + (top - base) * sy.abs(),
            ]
        };
        let location = |bounds| {
            let bounds = project(bounds);
            if !bounds.iter().all(|v| v.is_finite()) {
                return Err(Error::Invalid);
            }
            Ok(Location::Pdf { page, bounds })
        };
        let before = out.regions.len();
        blocks.sort_by(|a, b| {
            project(b.bbox)[3]
                .total_cmp(&project(a.bbox)[3])
                .then_with(|| a.bbox[0].total_cmp(&b.bbox[0]))
        });
        let mut line = String::new();
        let mut bounds = [0.0; 4];
        for block in blocks {
            let [left, bottom, right, top] = block.bbox;
            if !block.bbox.iter().all(|x| x.is_finite()) || top < bottom || right < left {
                return Err(Error::Invalid);
            }
            let text = block.actual_text.unwrap_or(block.text);
            let height = top - bottom;
            let gap = left - bounds[2];
            // Group adjacent glyphs on the same baseline. Wider gaps can separate cells.
            if !line.is_empty()
                && (bottom != bounds[1] || top != bounds[3] || gap.abs() >= height * 0.5)
            {
                out.push(std::mem::take(&mut line), location(bounds)?)?;
            }
            if line.is_empty() {
                bounds = block.bbox;
            } else {
                if gap > height * 0.125
                    && !line.ends_with(char::is_whitespace)
                    && !text.starts_with(char::is_whitespace)
                {
                    line.push(' ');
                }
                bounds[2] = bounds[2].max(right);
            }
            if line.len().saturating_add(text.len()) > out.remaining {
                return Err(Error::Limit);
            }
            line.push_str(&text);
        }
        out.push(line, location(bounds)?)?;
        if before == out.regions.len() {
            out.pages_without_text.push(page);
        }
    }
    if seen.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(())
}
