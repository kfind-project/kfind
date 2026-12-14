use super::{Error, Extraction, Story};
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
};
use zip::ZipArchive;

mod paragraphs;

struct Parts<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    remaining: usize,
}

fn safe(path: &str) -> bool {
    !path.contains(['\\', ':', '\0']) && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

impl Parts<'_> {
    fn get(&mut self, name: &str) -> Result<Vec<u8>, Error> {
        if !safe(name) {
            return Err(Error::Invalid);
        }
        let entry = self.archive.by_name(name).map_err(|_| Error::Invalid)?;
        if entry.encrypted() {
            return Err(Error::Encrypted);
        }
        let size = usize::try_from(entry.size()).map_err(|_| Error::Limit)?;
        self.remaining = self.remaining.checked_sub(size).ok_or(Error::Limit)?;
        let mut data = Vec::new();
        entry
            .take(size as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| Error::Invalid)?;
        if data.len() != size {
            return Err(Error::Invalid);
        }
        Ok(data)
    }
}

fn attr(e: &BytesStart<'_>, name: &str) -> Result<String, Error> {
    e.try_get_attribute(name)
        .map_err(|_| Error::Invalid)?
        .ok_or(Error::Invalid)?
        .normalized_value(quick_xml::XmlVersion::Explicit1_0)
        .map(|v| v.into_owned())
        .map_err(|_| Error::Invalid)
}

fn elements(
    bytes: &[u8],
    expected_root: &str,
    out: &mut Extraction<'_>,
    mut visit: impl FnMut(&BytesStart<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut xml = Reader::from_reader(bytes);
    let mut depth = 0usize;
    let mut root = false;
    xml.config_mut().expand_empty_elements = true;
    loop {
        match xml.read_event().map_err(|_| Error::Invalid)? {
            Event::Start(e) => {
                out.charge(1)?;
                if depth == 0 && (root || e.local_name().as_ref() != expected_root) {
                    return Err(Error::Invalid);
                }
                root = true;
                depth += 1;
                visit(&e)?;
            }
            Event::End(_) => depth = depth.checked_sub(1).ok_or(Error::Invalid)?,
            Event::DocType(_) => return Err(Error::Invalid),
            Event::Eof => {
                return if root && depth == 0 {
                    Ok(())
                } else {
                    Err(Error::Invalid)
                };
            }
            _ => {}
        }
    }
}

struct Part {
    name: String,
    root: &'static str,
    story: Story,
}

fn docx(parts: &mut Parts<'_>, out: &mut Extraction<'_>) -> Result<Vec<Part>, Error> {
    let mut types = HashMap::new();
    elements(&parts.get("[Content_Types].xml")?, "Types", out, |e| {
        if e.local_name().as_ref() == "Override" {
            types.insert(attr(e, "PartName")?, attr(e, "ContentType")?);
        }
        Ok(())
    })?;
    let mut names = Vec::new();
    elements(&parts.get("_rels/.rels")?, "Relationships", out, |e| {
        if e.local_name().as_ref() == "Relationship"
            && attr(e, "Type")?.ends_with("/officeDocument")
            && !external(e)?
        {
            let target = attr(e, "Target")?;
            let name = target.strip_prefix('/').unwrap_or(&target);
            if types.get(&format!("/{name}")).is_some_and(|kind| kind == "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml") {
                names.push(Part { name:name.to_owned(), root:"document", story: Story::Body });
            }
        }
        Ok(())
    })?;
    if names.len() != 1 {
        return Err(Error::Unsupported);
    }
    let main = &names[0].name;
    let (dir, file) = main
        .rsplit_once('/')
        .map_or(("", main.as_str()), |(d, f)| (&main[..=d.len()], f));
    let rels = format!("{dir}_rels/{file}.rels");
    let dir = dir.to_string();
    let mut seen = HashMap::from([(main.clone(), Story::Body)]);
    if parts.archive.index_for_name(&rels).is_some() {
        elements(&parts.get(&rels)?, "Relationships", out, |e| {
            if e.local_name().as_ref() == "Relationship" && !external(e)? {
                let (root, story) = match attr(e, "Type")?.rsplit('/').next() {
                    Some("header") => ("hdr", Story::Header),
                    Some("footer") => ("ftr", Story::Footer),
                    Some("footnotes") => ("footnotes", Story::Footnote),
                    Some("endnotes") => ("endnotes", Story::Endnote),
                    _ => return Ok(()),
                };
                let target = attr(e, "Target")?;
                let name = target
                    .strip_prefix('/')
                    .map_or_else(|| format!("{dir}{target}"), String::from);
                match seen.insert(name.clone(), story) {
                    None => names.push(Part { name, root, story }),
                    Some(previous) if previous != story => return Err(Error::Invalid),
                    _ => {}
                }
            }
            Ok(())
        })?;
    }
    Ok(names)
}

fn external(e: &BytesStart<'_>) -> Result<bool, Error> {
    let Some(mode) = e
        .try_get_attribute("TargetMode")
        .map_err(|_| Error::Invalid)?
    else {
        return Ok(false);
    };
    match mode.value.as_ref() {
        "External" => Ok(true),
        "Internal" => Ok(false),
        _ => Err(Error::Invalid),
    }
}

fn hwpx(parts: &mut Parts<'_>, out: &mut Extraction<'_>) -> Result<Vec<Part>, Error> {
    if parts.get("mimetype")? != b"application/hwp+zip" {
        return Err(Error::Unsupported);
    }
    let mut items = HashMap::new();
    let mut spine = vec![];
    elements(&parts.get("Contents/content.hpf")?, "package", out, |e| {
        match e.local_name().as_ref() {
            "item" => {
                if items.insert(attr(e, "id")?, attr(e, "href")?).is_some() {
                    return Err(Error::Invalid);
                }
            }
            "itemref" => spine.push(attr(e, "idref")?),
            _ => {}
        }
        Ok(())
    })?;
    let mut names = vec![];
    for id in spine {
        let name = items.remove(&id).ok_or(Error::Invalid)?;
        if name.starts_with("Contents/section") && name.ends_with(".xml") {
            names.push(Part {
                name,
                root: "sec",
                story: Story::Body,
            });
        }
    }
    if names.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(names)
}

pub(super) fn read(bytes: &[u8], out: &mut Extraction<'_>) -> Result<super::Format, Error> {
    let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::Invalid)?;
    out.charge(archive.len())?;
    let mut unique = HashSet::new();
    for name in archive.file_names() {
        let name = name.map_err(|_| Error::Invalid)?;
        if !safe(name.strip_suffix('/').unwrap_or(&name)) || !unique.insert(name) {
            return Err(Error::Invalid);
        }
    }
    let mut parts = Parts {
        archive,
        remaining: out.limits.decoded_bytes,
    };
    let (format, names) = if parts
        .archive
        .index_for_name("[Content_Types].xml")
        .is_some()
    {
        (super::Format::Docx, docx(&mut parts, out)?)
    } else if parts.archive.index_for_name("mimetype").is_some() {
        (super::Format::Hwpx, hwpx(&mut parts, out)?)
    } else {
        return Err(Error::Unsupported);
    };
    for part in names {
        out.check()?;
        paragraphs::read(&part, &parts.get(&part.name)?, out)?;
    }
    Ok(format)
}
