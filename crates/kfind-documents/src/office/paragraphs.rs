use super::{Error, Extraction, Part, Story};
use crate::{Cell, Location};
use quick_xml::{Reader, events::Event};

struct Paragraph {
    number: usize,
    story: Story,
    text: String,
}

fn flush(
    p: &mut Paragraph,
    name: &str,
    cells: &[Cell],
    out: &mut Extraction<'_>,
) -> Result<(), Error> {
    if p.text.is_empty() {
        return Ok(());
    }
    let overhead = name.len().saturating_add(std::mem::size_of_val(cells));
    out.remaining = out.remaining.checked_sub(overhead).ok_or(Error::Limit)?;
    out.push(
        std::mem::take(&mut p.text),
        Location::Xml {
            part: name.to_owned(),
            story: p.story,
            paragraph: p.number,
            cells: cells.to_owned(),
        },
    )
}

pub(super) fn read(part: &Part, data: &[u8], out: &mut Extraction<'_>) -> Result<(), Error> {
    let name = &part.name;
    let mut stories: Vec<(usize, Story)> = vec![];
    let mut reader = Reader::from_reader(data);
    reader.config_mut().expand_empty_elements = true;
    let mut stack: Vec<Paragraph> = vec![];
    let mut cells: Vec<Cell> = vec![];
    let mut number = 0;
    let mut table = 0;
    let mut depth: usize = 0;
    let mut skip = None;
    let mut text = false;
    let mut root = false;
    loop {
        let event = reader.read_event().map_err(|_| Error::Invalid)?;
        match event {
            Event::DocType(_) => return Err(Error::Invalid),
            Event::Start(e) => {
                out.charge(1)?;
                if depth == 0 && (root || e.local_name().as_ref() != part.root) {
                    return Err(Error::Invalid);
                }
                root = true;
                depth += 1;
                if skip.is_some() {
                    continue;
                }
                if part.root == "sec" {
                    let story = match e.local_name().as_ref() {
                        "header" => Some(Story::Header),
                        "footer" => Some(Story::Footer),
                        "footNote" => Some(Story::Footnote),
                        "endNote" => Some(Story::Endnote),
                        _ => None,
                    };
                    if let Some(story) = story {
                        if let Some(p) = stack.last_mut() {
                            flush(p, name, &cells, out)?;
                        }
                        stories.push((depth, story));
                    }
                }
                match e.local_name().as_ref() {
                    "del" | "moveFrom" | "drawing" | "object" | "pict" => skip = Some(depth),
                    "vanish" | "webHidden" => {
                        let mut hidden = true;
                        for attribute in e.attributes() {
                            let attribute = attribute.map_err(|_| Error::Invalid)?;
                            if attribute.key.local_name().as_ref() == "val" {
                                hidden = !matches!(attribute.value.as_ref(), "0" | "false" | "off");
                            }
                        }
                        if hidden && stack.last().is_some() && depth >= 3 {
                            skip = Some(depth - 2);
                        }
                    }
                    "p" => {
                        if let Some(parent) = stack.last_mut() {
                            flush(parent, name, &cells, out)?;
                        }
                        number += 1;
                        stack.push(Paragraph {
                            number,
                            story: stories.last().map_or(part.story, |&(_, story)| story),
                            text: String::new(),
                        });
                    }
                    "tbl" => {
                        if let Some(p) = stack.last_mut() {
                            flush(p, name, &cells, out)?;
                        }
                        table += 1;
                        cells.push(Cell {
                            table,
                            row: 0,
                            column: 0,
                        });
                    }
                    "tr" => {
                        let cell = cells.last_mut().ok_or(Error::Invalid)?;
                        cell.row += 1;
                        cell.column = 0;
                    }
                    "tc" => cells.last_mut().ok_or(Error::Invalid)?.column += 1,
                    "t" => text = true,
                    "tab" | "br" | "cr" | "lineBreak" => {
                        if let Some(p) = stack.last_mut() {
                            p.text.push(if e.local_name().as_ref() == "tab" {
                                '\t'
                            } else {
                                '\n'
                            });
                        }
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                if stories.last().is_some_and(|&(at, _)| at == depth) {
                    stories.pop();
                }
                if skip.is_none() {
                    match e.local_name().as_ref() {
                        "p" => flush(&mut stack.pop().ok_or(Error::Invalid)?, name, &cells, out)?,
                        "tbl" => {
                            cells.pop().ok_or(Error::Invalid)?;
                        }
                        "t" => text = false,
                        _ => {}
                    }
                } else if skip == Some(depth) {
                    skip = None;
                }
                depth = depth.checked_sub(1).ok_or(Error::Invalid)?;
            }
            Event::Eof => break,
            other if text && skip.is_none() => {
                let p = stack.last_mut().ok_or(Error::Invalid)?;
                match other {
                    Event::Text(t) => p.text.push_str(&t.xml10_content()),
                    Event::CData(t) => p.text.push_str(&t.xml10_content()),
                    Event::GeneralRef(t) => {
                        let value = t.into_inner();
                        p.text.push_str(
                            &quick_xml::escape::unescape(&format!("&{value};"))
                                .map_err(|_| Error::Invalid)?,
                        );
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if depth != 0 || !stack.is_empty() || !cells.is_empty() || number == 0 {
        return Err(Error::Invalid);
    }
    Ok(())
}
