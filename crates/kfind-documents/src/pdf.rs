use super::{Error, Extraction, Location};
use pdfluent_extract::{ExtractionLimits, PageExtractor};
use pdfluent_lopdf::{Document, LoadOptions};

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
    if pdf.objects.len() > limits.objects {
        return Err(Error::Limit);
    }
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
        let mut blocks = extractor
            .blocks(id, u32::try_from(page).map_err(|_| Error::Limit)?)
            .map_err(|_| Error::Limit)?;
        let before = out.document.regions.len();
        blocks.sort_by(|a, b| {
            b.bbox[3]
                .total_cmp(&a.bbox[3])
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
                out.push(std::mem::take(&mut line), Location::Pdf { page, bounds })?;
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
        out.push(line, Location::Pdf { page, bounds })?;
        if before == out.document.regions.len() {
            out.document.pages_without_text.push(page);
        }
    }
    if seen.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(())
}
