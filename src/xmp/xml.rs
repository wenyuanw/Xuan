//! RDF/XMP patching. Ranges come from a namespace-aware parser, never from
//! substring searches for a particular prefix. Preserve opaque edits, packet
//! wrappers, XML encoding marks and whitespace outside the changed values.
use super::{Mark, Value};
use roxmltree::{Document, Node, ParsingOptions};
use std::ops::Range;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XMP: &str = "http://ns.adobe.com/xap/1.0/";
const OUR: &str = "https://github.com/wenyuanw/Xuan/ns/1.0/";
const FIELDS: [(&str, &str); 3] = [(XMP, "Rating"), (OUR, "Decision"), (OUR, "Stars")];

struct Field<'a> {
    range: Range<usize>,
    text: &'a str,
}

fn field<'a>(node: Node<'a, '_>, key: (&str, &str)) -> Option<Option<Field<'a>>> {
    let mut value = node.attribute_node(key).map(|attr| Field {
        range: attr.range_value(),
        text: attr.value(),
    });
    for child in node.children().filter(|c| c.has_tag_name(key)) {
        if value.is_some() || child.children().count() != 1 || child.attributes().len() != 0 {
            return None;
        }
        let t = child.first_child()?;
        if !t.is_text() {
            return None;
        }
        value = Some(Field {
            range: t.range(),
            text: t.text()?,
        });
    }
    Some(value)
}

fn render(value: Value) -> [String; 3] {
    let (flag, n) = value;
    [
        if flag == Mark::Reject {
            "-1".into()
        } else {
            n.to_string()
        },
        match flag {
            Mark::Pick => "Pick",
            Mark::Reject => "Reject",
            Mark::None => "None",
        }
        .into(),
        n.to_string(),
    ]
}

fn description(fields: &str) -> String {
    format!(
        r#"<rdf:Description xmlns:rdf="{RDF}" xmlns:xmp="{XMP}" xmlns:xuan="{OUR}" rdf:about=""{fields}/>"#
    )
}

pub(super) fn new(value: Value) -> String {
    let [rating, mark, stars] = render(value);
    let desc = description(&format!(
        r#" xmp:Rating="{rating}" xuan:Decision="{mark}" xuan:Stars="{stars}""#
    ));
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="{RDF}">
  {desc}
 </rdf:RDF>
</x:xmpmeta>
"#
    )
}

// Return the imported values and an optional minimal export patch. Repeated
// or conflicting ratings and packets with a read-only flag are never replaced.
pub(super) fn parse(src: &str, local: Value) -> Option<(Option<Value>, Option<String>)> {
    let doc = Document::parse_with_options(
        src,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 80_000,
            ..Default::default()
        },
    )
    .ok()?;
    let mut roots = doc.descendants().filter(|n| n.has_tag_name((RDF, "RDF")));
    let root = roots.next()?;
    if roots.next().is_some() || !root.is_element() {
        return None;
    }
    let mut values: [Option<Field>; 3] = [None, None, None];
    let mut count = 0;
    for desc in root
        .children()
        .filter(|c| c.has_tag_name((RDF, "Description")))
    {
        if !desc.attribute((RDF, "about")).unwrap_or("").is_empty() {
            return None;
        }
        count += 1;
        for (i, &key) in FIELDS.iter().enumerate() {
            if let Some(f) = field(desc, key)?
                && values[i].replace(f).is_some()
            {
                return None;
            }
        }
    }
    if count == 0 {
        return None;
    }
    let seen = |n: usize| values[n].as_ref().map(|f| f.text.trim());
    let mark = match seen(1) {
        Some("None") => Mark::None,
        Some("Pick") => Mark::Pick,
        Some("Reject") => Mark::Reject,
        Some(_) => return None,
        None => local.0,
    };
    let incoming = if let Some(text) = seen(0) {
        let rating: f32 = text.parse().ok()?;
        if rating == -1. {
            let original = seen(2)
                .and_then(|s| s.parse::<u8>().ok())
                .filter(|s| *s <= 5)
                .unwrap_or(0);
            Some((Mark::Reject, original))
        } else if (0.0..=5.0).contains(&rating) {
            // A third-party Rating alone does not clear a local pick/reject.
            let flag = if seen(1) == Some("Reject") {
                Mark::None
            } else {
                mark
            };
            Some((flag, rating.round() as u8))
        } else {
            return None;
        }
    } else if seen(1).is_some() {
        Some((mark, local.1))
    } else {
        None
    };
    let readonly = doc.descendants().filter_map(|n| n.pi()).any(|pi| {
        if pi.target != "xpacket" {
            return false;
        }
        let v = pi.value.unwrap_or("").replace(char::is_whitespace, "");
        v.contains("end=\"r\"") || v.contains("end='r'")
    });
    if readonly {
        return Some((incoming, None));
    }
    let mut edits = Vec::new();
    let mut add = String::new();
    for (i, output) in render(local).into_iter().enumerate() {
        if let Some(f) = &values[i] {
            if f.text != output {
                edits.push((f.range.clone(), output));
            }
        } else {
            let key = ["xmp:Rating", "xuan:Decision", "xuan:Stars"][i];
            add.push_str(&format!(r#" {key}="{output}""#));
        }
    }
    if !add.is_empty() {
        let range = root.range();
        let at = range.start + src.get(range)?.rfind("</")?;
        edits.push((at..at, format!("{}\n ", description(&add))));
    }
    if edits.is_empty() {
        return Some((incoming, None));
    }
    edits.sort_unstable_by_key(|(r, _)| std::cmp::Reverse(r.start));
    let mut out = src.to_owned();
    for (range, text) in edits {
        out.replace_range(range, &text)
    }
    Some((incoming, Some(out)))
}
