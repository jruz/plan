use pulldown_cmark as md;

#[derive(Debug, thiserror::Error)]
#[error("invalid Markdown source range at byte {0}")]
pub struct Error(pub usize);

pub struct Block<'source> {
    pub kind: Kind<'source>,
    pub offset: usize,
    pub text: &'source str,
}

pub enum Kind<'source> {
    Heading(md::HeadingLevel),
    List(Vec<Item<'source>>),
    Other,
    Paragraph,
    Rule,
}

pub struct Item<'source> {
    pub checked: Option<bool>,
    pub offset: usize,
    pub text: &'source str,
}

pub struct Task {
    pub checked: bool,
    pub text: String,
}

struct ItemSpan {
    children: Vec<std::ops::Range<usize>>,
    marker: Option<(bool, usize)>,
    range: std::ops::Range<usize>,
}

pub fn tasks(source: &str) -> Result<Vec<Task>, Error> {
    let events = md::Parser::new_ext(source, md::Options::ENABLE_TASKLISTS).into_offset_iter();
    let mut items: Vec<ItemSpan> = Vec::new();
    let mut stack: Vec<(usize, Option<usize>)> = Vec::new();
    for (event, span) in events {
        match event {
            md::Event::Start(md::Tag::Item) => {
                let index = items.len();
                let ancestor = stack.last().and_then(|(_, ancestor)| *ancestor);
                stack.push((index, ancestor));
                items.push(ItemSpan {
                    children: Vec::new(),
                    marker: None,
                    range: span,
                });
            }
            md::Event::End(md::TagEnd::Item) => {
                stack.pop();
            }
            md::Event::TaskListMarker(checked) => {
                if let Some((index, ancestor)) = stack.last_mut()
                    && let Some(item) = items.get_mut(*index)
                {
                    item.marker = Some((checked, span.end));
                    let range = item.range.clone();
                    if let Some(parent) = ancestor.and_then(|parent| items.get_mut(parent)) {
                        parent.children.push(range);
                    }
                    *ancestor = Some(*index);
                }
            }
            md::Event::Start(_)
            | md::Event::End(_)
            | md::Event::Text(_)
            | md::Event::Code(_)
            | md::Event::InlineMath(_)
            | md::Event::DisplayMath(_)
            | md::Event::Html(_)
            | md::Event::InlineHtml(_)
            | md::Event::FootnoteReference(_)
            | md::Event::SoftBreak
            | md::Event::HardBreak
            | md::Event::Rule => (),
        }
    }
    let mut tasks = Vec::new();
    for item in &items {
        let Some((checked, body)) = item.marker else {
            continue;
        };
        let mut text = String::new();
        let mut cursor = body;
        for child in &item.children {
            let error = Error(cursor);
            let part = source.get(cursor..child.start).ok_or(error)?;
            text.push_str(part);
            cursor = child.end;
        }
        let error = Error(cursor);
        let part = source.get(cursor..item.range.end).ok_or(error)?;
        text.push_str(part);
        tasks.push(Task { checked, text });
    }
    Ok(tasks)
}

pub fn blocks(source: &str, offset: usize) -> Result<Vec<Block<'_>>, Error> {
    let body_error = Error(offset);
    let body = source.get(offset..).ok_or(body_error)?;
    let events = md::Parser::new_ext(body, md::Options::ENABLE_TASKLISTS).into_offset_iter();
    let mut depth: usize = 0;
    let mut blocks = Vec::new();
    for (event, span) in events {
        let start = offset + span.start;
        let range_error = Error(start);
        match event {
            md::Event::Start(tag) if depth == 0 => {
                let text = body.get(span).ok_or(range_error)?;
                let kind = block_kind(&tag);
                blocks.push(Block {
                    kind,
                    offset: start,
                    text,
                });
                depth += 1;
            }
            md::Event::Start(tag) => {
                if let Some(Block {
                    kind: Kind::List(items),
                    ..
                }) = blocks.last_mut()
                    && depth == 1
                    && matches!(tag, md::Tag::Item)
                {
                    let text = body.get(span).ok_or(range_error)?;
                    items.push(Item {
                        offset: start,
                        text,
                        checked: None,
                    });
                }
                depth += 1;
            }
            md::Event::End(_) => depth -= 1,
            md::Event::TaskListMarker(checked) => {
                if let Some(Block {
                    kind: Kind::List(items),
                    ..
                }) = blocks.last_mut()
                    && depth == 2
                    && let Some(item) = items.last_mut()
                {
                    item.checked = Some(checked);
                }
            }
            md::Event::Rule if depth == 0 => {
                let text = body.get(span).ok_or(range_error)?;
                blocks.push(Block {
                    offset: start,
                    text,
                    kind: Kind::Rule,
                });
            }
            md::Event::Text(_) | md::Event::Html(_) | md::Event::InlineHtml(_) if depth == 0 => {
                let text = body.get(span).ok_or(range_error)?;
                blocks.push(Block {
                    offset: start,
                    text,
                    kind: Kind::Other,
                });
            }
            md::Event::Text(_)
            | md::Event::Code(_)
            | md::Event::InlineMath(_)
            | md::Event::DisplayMath(_)
            | md::Event::Html(_)
            | md::Event::InlineHtml(_)
            | md::Event::FootnoteReference(_)
            | md::Event::SoftBreak
            | md::Event::HardBreak
            | md::Event::Rule => (),
        }
    }
    Ok(blocks)
}

fn block_kind<'source>(tag: &md::Tag<'_>) -> Kind<'source> {
    if let md::Tag::Heading { level, .. } = tag {
        return Kind::Heading(*level);
    }
    if matches!(tag, md::Tag::Paragraph) {
        return Kind::Paragraph;
    }
    if matches!(tag, md::Tag::List(None)) {
        let items = Vec::new();
        return Kind::List(items);
    }
    Kind::Other
}
