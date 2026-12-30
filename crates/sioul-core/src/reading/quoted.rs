// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The message answered or forwarded, as it leaves again below your text: its
//! own HTML, its tables, headings, colours and spacing kept, made safe for
//! whoever receives it (docs/client.md, "The original below your text").
//!
//! The reader's cleaning (`super::clean_html`) writes for Qt's text view, and
//! drops what that view does not need. This one writes for mail programs. Both
//! refuse the same things: what is not on a list does not pass, no script,
//! form nor frame, no relative link, nothing deeper than `super::DEEPEST`.
//! What this one adds: a table's own attributes, and styles read one
//! declaration at a time against `KEPT_STYLES`.
//!
//! What was hidden in the original goes with what it holds: nobody passes on
//! under their name words they never saw. Nothing of the network is named as
//! a picture: a forward writes a link to it, a reply its words.

use super::{Pictures, attributes, escape, picture, shallow, tracking};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The styles kept, by their exact names; `border…`, `padding…` and
/// `margin…` by how they start.
const KEPT_STYLES: &[&str] = &[
    "color", "background-color", "font-weight", "font-style", "text-decoration", "text-align", "vertical-align", "font-size", "font-family",
    "line-height", "width", "height", "max-width", "white-space", "direction",
];

/// The only functions a style's value may call.
const COLOUR_FUNCTIONS: &[&str] = &["rgb", "rgba", "hsl", "hsla"];

/// What a hidden element's style becomes, for `written` to take it out.
const HIDDEN: &str = "display:none";

/// The original's HTML for a message that leaves, safe and close to what it
/// was. `pictures` says what becomes of its pictures: one made by
/// `super::read_to_forward`'s way (`Pictures::embedding`) writes again those
/// the message carries and links to the network's; `Pictures::none` (a reply)
/// leaves the first out and writes the others' words.
pub(super) fn quoted_html(html: &str, pictures: &mut Pictures) -> String {
    let tags: HashSet<&str> = [
        "a", "b", "strong", "i", "em", "u", "s", "strike", "del", "ins", "p", "br", "div", "span", "font", "center", "ul", "ol", "li", "blockquote", "pre", "code",
        "hr", "table", "caption", "colgroup", "col", "thead", "tbody", "tfoot", "tr", "td", "th", "small", "big", "sup", "sub", "dl", "dt", "dd", "h1", "h2", "h3",
        "h4", "h5", "h6", "img",
    ]
    .into_iter()
    .collect();
    // Gone with what they hold: none of it is the message's words.
    let removed: HashSet<&str> = ["style", "script", "head", "title", "svg", "math", "iframe", "object", "template", "select", "textarea", "noembed", "noframes"].into_iter().collect();
    let sized = ["width", "height", "align", "valign", "bgcolor"];
    let mut own: HashMap<&str, HashSet<&str>> = HashMap::new();
    own.insert("a", ["href"].into());
    own.insert("img", ["src", "width", "height", "alt"].into());
    own.insert("font", ["color", "size", "face"].into());
    own.insert("ol", ["start", "type"].into());
    own.insert("table", ["border", "cellpadding", "cellspacing", "width", "align", "bgcolor"].into());
    own.insert("col", ["width", "span"].into());
    own.insert("tr", ["align", "valign", "bgcolor"].into());
    for cell in ["td", "th"] {
        own.insert(cell, sized.into_iter().chain(["colspan", "rowspan", "nowrap"]).collect());
    }
    for block in ["p", "div", "h1", "h2", "h3", "h4", "h5", "h6"] {
        own.insert(block, ["align"].into());
    }
    let cleaned = ammonia::Builder::empty()
        .tags(tags)
        .clean_content_tags(removed)
        .tag_attributes(own)
        .generic_attributes(["style", "dir", "hidden"].into())
        .url_schemes(["http", "https", "mailto", "cid", "data"].into())
        .attribute_filter(|element, attribute, value| kept_attribute(element, attribute, value))
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(None)
        .strip_comments(true)
        .clean(&shallow(&body_kept(html)))
        .to_string();
    written(&cleaned, pictures).trim().to_string()
}

/// The page's own ground and colours, said on its `<body>`, which no message
/// inside another can have: written as a block around it.
fn body_kept(html: &str) -> Cow<'_, str> {
    let lower = html.to_ascii_lowercase();
    match lower.find("<body").filter(|at| lower[at + 5..].starts_with([' ', '\t', '\r', '\n'])) {
        Some(at) => Cow::Owned(format!("{}<div{}", &html[..at], &html[at + 5..])),
        None => Cow::Borrowed(html),
    }
}

/// An attribute as it is kept, or none.
fn kept_attribute<'v>(element: &str, attribute: &str, value: &'v str) -> Option<Cow<'v, str>> {
    let starts = |prefix: &str| value.trim_start().get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix));
    let word = value.trim().to_ascii_lowercase();
    let digits = |most: usize| (1..=most).contains(&word.len()) && word.chars().all(|c| c.is_ascii_digit());
    let fits = match (element, attribute) {
        (_, "style") => return kept_style(value).map(Cow::Owned),
        (_, "hidden") => true,
        (_, "dir") => matches!(word.as_str(), "ltr" | "rtl" | "auto"),
        ("a", "href") => starts("http:") || starts("https:") || starts("mailto:"),
        ("img", "src") => starts("http:") || starts("https:") || starts("cid:") || starts("data:image/"),
        ("img", "alt") => true,
        (_, "width" | "height") => {
            let number = word.strip_suffix("px").or_else(|| word.strip_suffix('%')).unwrap_or(&word);
            (1..=5).contains(&number.len()) && number.chars().all(|c| c.is_ascii_digit() || c == '.')
        }
        (_, "align") => matches!(word.as_str(), "left" | "right" | "center" | "justify"),
        (_, "valign") => matches!(word.as_str(), "top" | "middle" | "bottom" | "baseline"),
        (_, "bgcolor" | "color") => a_colour(&word),
        (_, "colspan" | "rowspan" | "span") => digits(3),
        (_, "border" | "cellpadding" | "cellspacing" | "start") => digits(4),
        ("ol", "type") => matches!(value.trim(), "1" | "a" | "A" | "i" | "I"),
        ("font", "size") => word.trim_start_matches(['+', '-']).len() == 1 && word.ends_with(|c: char| c.is_ascii_digit()),
        ("font", "face") => value.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '\'' | '"')),
        (_, "nowrap") => true,
        _ => false,
    };
    fits.then_some(Cow::Borrowed(value))
}

/// "#1a2b3c", "navy": a colour by its number or its name.
fn a_colour(word: &str) -> bool {
    match word.strip_prefix('#') {
        Some(hex) => (3..=8).contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit()),
        None => (3..=24).contains(&word.len()) && word.chars().all(|c| c.is_ascii_alphabetic()),
    }
}

/// A style's declarations: cut at each ";" outside quotes and brackets, each
/// its name in lower case and its value, without the "!important" that only
/// says which of two styles wins.
fn declarations(style: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (mut start, mut quote, mut depth) = (0, None, 0usize);
    let cuts = style.char_indices().filter_map(|(at, c)| {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ';') if depth == 0 => return Some(at),
            _ => {}
        }
        None
    });
    for end in cuts.chain([style.len()]) {
        if let Some((name, value)) = style[start..end].split_once(':') {
            let value = value.trim();
            let value = value.rfind('!').filter(|&at| value[at + 1..].trim().eq_ignore_ascii_case("important")).map_or(value, |at| value[..at].trim());
            out.push((name.trim().to_ascii_lowercase(), value.to_string()));
        }
        start = (end + 1).min(style.len());
    }
    out
}

/// Whether a value says a length of nothing: "0", "0px", "0.0em".
fn nothing(value: &str) -> bool {
    let number: String = value.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    !number.is_empty() && number.parse::<f32>().is_ok_and(|n| n == 0.0)
}

/// What is kept of a style, one declaration at a time; `HIDDEN` when it hides
/// its element, none when nothing is left. What reaches elsewhere (`url(`,
/// any function but a colour's), escapes, comments and what lies over the
/// rest of the message (a negative margin; `position` is on no list) go.
fn kept_style(style: &str) -> Option<String> {
    let all = declarations(style);
    let said = |name: &str| all.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.to_ascii_lowercase());
    let clipped = said("overflow").is_some_and(|v| v.contains("hidden"));
    let hides = said("display").is_some_and(|v| v == "none")
        || said("visibility").is_some_and(|v| v == "hidden" || v == "collapse")
        || said("opacity").is_some_and(|v| nothing(&v))
        || clipped && ["max-height", "height", "max-width", "width"].iter().any(|n| said(n).is_some_and(|v| nothing(&v)));
    if hides {
        return Some(HIDDEN.into());
    }
    let mut out = String::new();
    for (name, value) in &all {
        let lower = value.to_ascii_lowercase();
        let safe = !value.is_empty() && value.len() <= 300 && !value.contains(['@', '\\', '{', '}', '<', '>', '!']) && !value.contains("/*") && functions_allowed(&lower);
        if !safe {
            continue;
        }
        // The short form of a ground's colour: the colour alone, never a picture.
        if name == "background" {
            if a_colour(&lower) || COLOUR_FUNCTIONS.iter().any(|f| lower.strip_prefix(f).is_some_and(|rest| rest.starts_with('('))) && lower.ends_with(')') && lower.matches(')').count() == 1 {
                push(&mut out, "background-color", value);
            }
            continue;
        }
        let kept = KEPT_STYLES.contains(&name.as_str())
            || (name.starts_with("border") && !name.contains("image"))
            || name.starts_with("padding")
            || (name.starts_with("margin") && !value.split_whitespace().any(|v| v.starts_with('-')));
        if kept {
            push(&mut out, name, value);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn push(out: &mut String, name: &str, value: &str) {
    if !out.is_empty() {
        out.push(';');
    }
    out.push_str(name);
    out.push(':');
    out.push_str(value);
}

/// Whether every function a value calls is a colour's.
fn functions_allowed(lower: &str) -> bool {
    lower.match_indices('(').all(|(at, _)| {
        let name = lower[..at].rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap_or_default();
        COLOUR_FUNCTIONS.contains(&name)
    })
}

/// A font size too small to be seen: its words were hidden.
fn unseen(style: &str) -> Option<bool> {
    let size = style.split(';').rev().find_map(|d| d.strip_prefix("font-size:"))?.trim().to_ascii_lowercase();
    let number: String = size.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let unit = size[number.len()..].trim();
    let number: f32 = number.parse().ok()?;
    Some(number == 0.0 || (number <= 1.0 && matches!(unit, "px" | "pt")))
}

/// An element open while the cleaned HTML is written (`written`).
struct Open {
    name: String,
    /// Its words are too small to be seen; an element inside may say another size.
    unseen: bool,
    /// Where a link leads.
    link: Option<String>,
    /// Something to press was written in the link; a picture of it was left out.
    pressed: bool,
    lost: bool,
}

/// The cleaned HTML written again, in one pass: what was hidden left out, its
/// pictures as `pictures` says. Read from ammonia's output (balanced tags,
/// attributes quoted with `"`).
fn written(html: &str, pictures: &mut Pictures) -> String {
    const VOID: &[&str] = &["br", "hr", "img", "col"];
    let mut out = String::with_capacity(html.len());
    let mut open: Vec<Open> = Vec::new();
    // How many elements are open since one that is hidden, itself counted.
    let mut hidden = 0usize;
    let mut rest = html;
    while !rest.is_empty() {
        let lt = rest.find('<').unwrap_or(rest.len());
        if lt > 0 {
            let text = &rest[..lt];
            if hidden == 0 && !open.last().is_some_and(|o| o.unseen) {
                out.push_str(text);
                if !super::blank_text(text) {
                    pressed(&mut open);
                }
            }
            rest = &rest[lt..];
            continue;
        }
        let mut quoted = false;
        let end = rest
            .char_indices()
            .find(|&(_, c)| {
                quoted ^= c == '"';
                c == '>' && !quoted
            })
            .map_or(rest.len(), |(at, _)| at + 1);
        let tag = &rest[..end];
        rest = &rest[end..];
        let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if tag.starts_with("</") {
            if hidden > 0 {
                hidden -= 1;
                continue;
            }
            if let Some(Open { link: Some(address), pressed: false, lost: true, .. }) = open.pop() {
                // A link that held a picture alone, left out: said by where it leads, else it is lost.
                out.push_str(&escape(&site(&address)));
            }
            out.push_str(tag);
            continue;
        }
        let void = VOID.contains(&name.as_str());
        if hidden > 0 {
            hidden += usize::from(!void);
            continue;
        }
        let said = attributes(tag);
        let get = |wanted: &str| said.iter().find(|(n, _)| n == wanted).map(|(_, v)| v.as_str());
        let style = get("style").unwrap_or_default();
        if style == HIDDEN || tag_says(tag, "hidden") {
            hidden = usize::from(!void);
            continue;
        }
        if name == "img" {
            let linked = open.iter().any(|o| o.link.is_some());
            match one_picture(tag, &said, linked, pictures) {
                None => {}
                Some(shown) if shown.is_empty() => {
                    if let Some(link) = open.iter_mut().rev().find(|o| o.link.is_some()) {
                        link.lost = true;
                    }
                }
                Some(shown) => {
                    out.push_str(&shown);
                    pressed(&mut open);
                }
            }
            continue;
        }
        out.push_str(tag);
        if !void {
            let above = open.last().is_some_and(|o| o.unseen);
            let link = (name == "a").then(|| get("href").map(str::to_string)).flatten();
            open.push(Open { name, unseen: unseen(style).unwrap_or(above), link, pressed: false, lost: false });
        }
    }
    for element in open.iter().rev() {
        out.push_str(&format!("</{}>", element.name));
    }
    out
}

/// Something to press was written in the link open here, if one is.
fn pressed(open: &mut [Open]) {
    if let Some(link) = open.iter_mut().rev().find(|o| o.link.is_some()) {
        link.pressed = true;
    }
}

/// Whether a tag has an attribute without looking at its value ("hidden").
fn tag_says(tag: &str, name: &str) -> bool {
    attributes(tag).iter().any(|(n, _)| n == name)
}

/// "example.org/…": where an address leads, as the reader writes a link.
fn site(address: &str) -> String {
    let Some((_, after)) = address.split_once("://") else { return address.strip_prefix("mailto:").unwrap_or(address).to_string() };
    let site = after.split(['/', '?', '#']).next().unwrap_or(after);
    if after.trim_end_matches('/') == site { site.to_string() } else { format!("{site}/…") }
}

/// One picture of the original: written again when a forward carries it, with
/// its words and its place; one of the network, a link on its words in a
/// forward (its words alone in a link or a reply), nothing when it says it is
/// decoration (`alt=""`). None for a tracking picture, as if it were not there.
fn one_picture(tag: &str, said: &[(String, String)], linked: bool, pictures: &mut Pictures) -> Option<String> {
    let get = |wanted: &str| said.iter().find(|(n, _)| n == wanted).map(|(_, v)| v.as_str());
    let (src, style) = (get("src")?.trim(), get("style").unwrap_or_default());
    if tracking(get("width").and_then(super::pixels), get("height").and_then(super::pixels), style) {
        return None;
    }
    let forwarded = pictures.embedding.is_some();
    let words = get("alt").map(str::trim);
    if ["http:", "https:"].iter().any(|scheme| src.get(..scheme.len()).is_some_and(|s| s.eq_ignore_ascii_case(scheme))) {
        return Some(match words {
            Some("") => String::new(),
            Some(words) if forwarded && !linked => format!("<a href=\"{}\">{}</a>", escape(src), escape(words)),
            Some(words) => escape(words),
            None if forwarded && !linked => format!("<a href=\"{}\">{}</a>", escape(src), escape(&site(src))),
            None => String::new(),
        });
    }
    // One of the message's own: a reply leaves it out; a forward that cannot carry it here attaches it.
    if !forwarded {
        return Some(String::new());
    }
    let Some(mut shown) = picture(tag, pictures) else { return Some(escape(words.unwrap_or_default())) };
    shown.pop();
    shown.push_str(&format!(" alt=\"{}\"", escape(words.unwrap_or_default())));
    if !style.is_empty() {
        shown.push_str(&format!(" style=\"{}\"", escape(style)));
    }
    shown.push('>');
    Some(shown)
}

#[cfg(test)]
mod tests;
