// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A form filled, signed and flattened, written as an update at the end of
//! the original (docs/pdf-forms.md, "The copy"). Every value is checked
//! before anything is written: a value that does not fit says which field
//! and why, and nothing is made.

use super::draw;
use super::{Kind, Node, Opened, POINTS_PER_MM, PageBox, Problem, Xfa, open};
use crate::signature::Signature;
use lopdf::{Dictionary, IncrementalDocument, Object, ObjectId, Stream, dictionary};
use std::collections::BTreeMap;

/// What to do to a form.
#[derive(Debug, Clone, Default)]
pub struct Fill {
    /// Each field's new value, by its whole name, in the order given.
    pub values: Vec<(String, Given)>,
    /// A signature to place.
    pub signature: Option<Signing>,
    /// Draw the fields into the pages and take them out: nothing left to change.
    pub flatten: bool,
}

/// A value given for a field.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// A text, a date (2026-12-14 is written in the field's own format), a
    /// choice's value or label, a box's state ("Yes", "Off").
    Text(String),
    /// A box ticked or not.
    Check(bool),
    /// The choices of a list where several may be.
    Many(Vec<String>),
}

/// A signature to place, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Signing {
    pub picture: Signature,
    pub at: SignAt,
}

/// Where a signature goes.
#[derive(Debug, Clone, PartialEq)]
pub enum SignAt {
    /// In a field's box (a signature field, or any other), fitted, its proportions kept.
    Field(String),
    /// On a page (from 1), its top-left corner `x`, `y` millimetres from the
    /// page's top-left corner as it shows, `width` millimetres wide (0: 50),
    /// and at most `height` high (0: as its proportions make it).
    Place { page: u32, x: f32, y: f32, width: f32, height: f32 },
}

/// A field's value as it will be written.
#[derive(Debug, Clone, PartialEq)]
enum Planned {
    /// A text: its value, and what its box shows (a choice's label).
    Text { value: String, shown: String },
    /// A box's or a button's state ("Off" for none).
    State(String),
    /// A list's values, and where each is among its options.
    Chosen(Vec<String>, Vec<usize>),
}

/// The form filled as asked: the original's bytes, then the update. Nothing
/// is made when a value does not fit (`Problem`).
pub fn fill(bytes: &[u8], request: &Fill) -> Result<Vec<u8>, Problem> {
    let Opened { bytes, doc, nodes, pages, xfa, catalog, .. } = open(bytes)?;
    if xfa == Xfa::Only {
        return Err(Problem::XfaOnly);
    }
    if request.values.is_empty() && request.signature.is_none() && !request.flatten {
        return Err(Problem::Nothing);
    }
    let mut plans: Vec<(usize, Planned)> = Vec::new();
    for (name, given) in &request.values {
        let at = nodes.iter().position(|n| &n.field.name == name).ok_or_else(|| Problem::NoField(name.clone()))?;
        let node = &nodes[at];
        if node.field.read_only || node.id.is_none() {
            return Err(Problem::ReadOnly(name.clone()));
        }
        plans.push((at, plan(node, given)?));
    }
    let mut update = Update { inc: IncrementalDocument::create_from(bytes, doc), helvetica: None, symbols: None, drawings: BTreeMap::new(), names: 0 };
    for (at, planned) in &plans {
        update.apply(&nodes[*at], planned, &pages)?;
    }
    if !plans.is_empty() {
        update.ask_readers_to_draw(catalog)?;
    }
    if let Some(signing) = &request.signature {
        update.sign(&nodes, &pages, signing)?;
    }
    if request.flatten {
        update.flatten(&nodes, catalog)?;
    }
    update.draw_on_pages()?;
    update.save()
}

/// A text that is one of `choices` (their value or label, case aside); its value.
fn one_of(choices: &[super::Choice], given: &str) -> Option<String> {
    let given = given.trim();
    choices.iter().find(|c| c.value == given || c.label == given).or_else(|| choices.iter().find(|c| c.value.eq_ignore_ascii_case(given) || c.label.to_lowercase() == given.to_lowercase())).map(|c| c.value.clone())
}

/// A field's value checked against what it takes.
fn plan(node: &Node, given: &Given) -> Result<Planned, Problem> {
    let field = &node.field;
    let name = || field.name.clone();
    let wrong = || Problem::WrongValue { field: field.name.clone() };
    let not_a_choice = |given: &str| Problem::NotAChoice { field: field.name.clone(), given: given.to_string(), choices: field.options.iter().map(|c| c.label.clone()).collect() };
    match field.kind {
        Kind::Text | Kind::Password | Kind::Date => {
            let Given::Text(text) = given else { return Err(wrong()) };
            let text = if field.multiline { text.replace("\r\n", "\n") } else { text.replace(['\r', '\n'], " ") };
            // A day given as 2026-12-14, written as the field writes its dates.
            let text = match (field.kind, text.trim().parse::<jiff::civil::Date>()) {
                (Kind::Date, Ok(day)) => super::write_date(day, &field.date_format),
                _ => text,
            };
            if field.max_len > 0 && text.chars().count() > field.max_len as usize {
                return Err(Problem::TooLong { field: name(), most: field.max_len });
            }
            Ok(Planned::Text { shown: text.clone(), value: text })
        }
        Kind::Check | Kind::Radio => {
            let on = field.options.first().map_or_else(|| "Yes".to_string(), |c| c.value.clone());
            let state = match given {
                Given::Check(true) if field.kind == Kind::Check => on,
                Given::Check(false) => "Off".to_string(),
                Given::Text(text) => match text.trim().to_lowercase().as_str() {
                    "" | "off" => "Off".to_string(),
                    "false" | "no" | "0" | "non" if field.kind == Kind::Check => "Off".to_string(),
                    "true" | "yes" | "on" | "1" | "x" | "oui" if field.kind == Kind::Check && one_of(&field.options, text).is_none() => on,
                    _ => one_of(&field.options, text).ok_or_else(|| not_a_choice(text.as_str()))?,
                },
                _ => return Err(wrong()),
            };
            Ok(Planned::State(state))
        }
        Kind::Choice => {
            let Given::Text(text) = given else { return Err(wrong()) };
            match one_of(&field.options, text) {
                Some(value) => {
                    let shown = field.options.iter().find(|c| c.value == value).map_or_else(|| value.clone(), |c| c.label.clone());
                    Ok(Planned::Text { value, shown })
                }
                None if text.trim().is_empty() || field.editable || field.options.is_empty() => Ok(Planned::Text { value: text.trim().to_string(), shown: text.trim().to_string() }),
                None => Err(not_a_choice(text.as_str())),
            }
        }
        Kind::List => {
            let wanted: Vec<String> = match given {
                Given::Text(text) if text.trim().is_empty() => Vec::new(),
                Given::Text(text) => vec![text.clone()],
                Given::Many(list) => list.clone(),
                Given::Check(_) => return Err(wrong()),
            };
            if wanted.len() > 1 && !field.multiple {
                return Err(wrong());
            }
            let mut values = Vec::new();
            let mut indices = Vec::new();
            for w in &wanted {
                let value = one_of(&field.options, w).ok_or_else(|| not_a_choice(w.as_str()))?;
                if let Some(i) = field.options.iter().position(|c| c.value == value) {
                    indices.push(i);
                }
                values.push(value);
            }
            indices.sort_unstable();
            Ok(Planned::Chosen(values, indices))
        }
        Kind::Signature | Kind::Button | Kind::File => Err(wrong()),
    }
}

/// The update being made over the original.
struct Update {
    inc: IncrementalDocument,
    helvetica: Option<ObjectId>,
    symbols: Option<ObjectId>,
    /// What each page gets drawn on it, and the objects it names.
    drawings: BTreeMap<ObjectId, (Vec<u8>, Vec<(String, ObjectId)>)>,
    names: u32,
}

impl Update {
    /// An object as it is now: changed here, else as the original has it.
    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.inc.new_document.objects.get(&id).or_else(|| self.inc.get_prev_documents().objects.get(&id))
    }

    /// The object behind references, as it is now.
    fn resolve<'a>(&'a self, object: &'a Object) -> &'a Object {
        let mut at = object;
        for _ in 0..32 {
            match at {
                Object::Reference(id) => match self.object(*id) {
                    Some(next) => at = next,
                    None => return &super::NULL,
                },
                other => return other,
            }
        }
        &super::NULL
    }

    fn dict(&self, id: ObjectId) -> Option<&Dictionary> {
        match self.object(id)? {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }

    /// An object's dictionary to change: the object is copied into the update first.
    fn dict_mut(&mut self, id: ObjectId) -> Result<&mut Dictionary, Problem> {
        self.inc.opt_clone_object_to_new_document(id).map_err(|e| Problem::NotWritten(e.to_string()))?;
        match self.inc.new_document.objects.get_mut(&id) {
            Some(Object::Dictionary(d)) => Ok(d),
            Some(Object::Stream(s)) => Ok(&mut s.dict),
            _ => Err(Problem::NotWritten(format!("object {} is no dictionary", id.0))),
        }
    }

    fn add(&mut self, object: impl Into<Object>) -> ObjectId {
        self.inc.new_document.add_object(object)
    }

    fn helvetica(&mut self) -> ObjectId {
        match self.helvetica {
            Some(id) => id,
            None => {
                let id = self.add(draw::helvetica());
                self.helvetica = Some(id);
                id
            }
        }
    }

    fn symbols(&mut self) -> ObjectId {
        match self.symbols {
            Some(id) => id,
            None => {
                let id = self.add(draw::symbols());
                self.symbols = Some(id);
                id
            }
        }
    }

    /// A field's value written, and each of its widgets drawn anew.
    fn apply(&mut self, node: &Node, planned: &Planned, pages: &BTreeMap<u32, (ObjectId, PageBox)>) -> Result<(), Problem> {
        let Some(id) = node.id else { return Err(Problem::ReadOnly(node.field.name.clone())) };
        let look = draw::look_of(&node.da, node.quadding);
        let _ = pages;
        match planned {
            Planned::Text { value, shown } => {
                {
                    let field = self.dict_mut(id)?;
                    if value.is_empty() {
                        field.remove(b"V");
                    } else {
                        field.set("V", lopdf::text_string(value));
                    }
                    // A rich text value would win over the plain one in Acrobat.
                    field.remove(b"RV");
                    if node.field.kind == Kind::Choice {
                        match node.field.options.iter().position(|c| &c.value == value) {
                            Some(i) => field.set("I", vec![Object::Integer(i as i64)]),
                            None => {
                                field.remove(b"I");
                            }
                        }
                    }
                }
                let font = self.helvetica();
                for widget in node.widgets.iter().filter(|w| w.id.is_some()) {
                    let (w, h) = (widget.rect[2] - widget.rect[0], widget.rect[3] - widget.rect[1]);
                    let comb = if node.field.comb { node.field.max_len } else { 0 };
                    let stream = draw::text(w, h, shown, &look, node.field.multiline, comb, widget.rotation, font);
                    self.appearance(widget.id, stream)?;
                }
            }
            Planned::State(state) => {
                self.dict_mut(id)?.set("V", Object::Name(state.as_bytes().to_vec()));
                for widget in &node.widgets {
                    let Some(wid) = widget.id else { continue };
                    let shown = if widget.on.as_deref() == Some(state.as_str()) || (!widget.drawn && state != "Off") { state.clone() } else { "Off".to_string() };
                    if !widget.drawn {
                        // The form drew no box: Sioul draws its tick, under the state's own name.
                        let (w, h) = (widget.rect[2] - widget.rect[0], widget.rect[3] - widget.rect[1]);
                        let symbols = self.symbols();
                        let (on, off) = draw::check(w, h, widget.rotation, symbols);
                        let on_name = if state != "Off" { state.clone() } else { "Yes".to_string() };
                        let (on, off) = (self.add(on), self.add(off));
                        let mut states = Dictionary::new();
                        states.set(on_name.as_bytes().to_vec(), on);
                        states.set("Off", off);
                        self.dict_mut(wid)?.set("AP", dictionary! { "N" => states });
                    }
                    self.dict_mut(wid)?.set("AS", Object::Name(shown.as_bytes().to_vec()));
                }
            }
            Planned::Chosen(values, indices) => {
                {
                    let field = self.dict_mut(id)?;
                    match values.len() {
                        0 => {
                            field.remove(b"V");
                        }
                        1 => field.set("V", lopdf::text_string(&values[0])),
                        _ => field.set("V", values.iter().map(|v| lopdf::text_string(v)).collect::<Vec<_>>()),
                    }
                    field.set("I", indices.iter().map(|i| Object::Integer(*i as i64)).collect::<Vec<_>>());
                }
                let font = self.helvetica();
                let labels: Vec<String> = node.field.options.iter().map(|c| c.label.clone()).collect();
                for widget in node.widgets.iter().filter(|w| w.id.is_some()) {
                    let (w, h) = (widget.rect[2] - widget.rect[0], widget.rect[3] - widget.rect[1]);
                    let stream = draw::list(w, h, &labels, indices, &look, widget.rotation, font);
                    self.appearance(widget.id, stream)?;
                }
            }
        }
        Ok(())
    }

    /// A widget's normal appearance, made anew.
    fn appearance(&mut self, widget: Option<ObjectId>, stream: Stream) -> Result<(), Problem> {
        let Some(widget) = widget else { return Ok(()) };
        let drawn = self.add(stream);
        self.dict_mut(widget)?.set("AP", dictionary! { "N" => drawn });
        Ok(())
    }

    /// Readers asked to draw the fields again with the form's own fonts, and
    /// an XFA part taken out, so that every reader shows the values written.
    fn ask_readers_to_draw(&mut self, catalog: ObjectId) -> Result<(), Problem> {
        let held = self.dict(catalog).and_then(|c| c.get(b"AcroForm").ok()).cloned();
        let change = |form: &mut Dictionary| {
            form.set("NeedAppearances", true);
            form.remove(b"XFA");
        };
        match held {
            Some(Object::Reference(form)) => change(self.dict_mut(form)?),
            Some(Object::Dictionary(_)) => {
                if let Ok(Object::Dictionary(form)) = self.dict_mut(catalog)?.get_mut(b"AcroForm") {
                    change(form);
                }
            }
            _ => {}
        }
        self.dict_mut(catalog)?.remove(b"NeedsRendering");
        Ok(())
    }

    /// A name for an object drawn on a page, used by nothing else there.
    fn next_name(&mut self) -> String {
        self.names += 1;
        format!("SioulX{}", self.names)
    }

    /// What to draw on a page (operators), and the objects it names.
    fn draw(&mut self, page: ObjectId, content: &str, object: ObjectId) {
        let name = self.next_name();
        let entry = self.drawings.entry(page).or_default();
        entry.0.extend_from_slice(content.replace("{name}", &name).as_bytes());
        entry.1.push((name, object));
    }

    /// The signature's picture placed: in a field's box, or at a place of a page.
    fn sign(&mut self, nodes: &[Node], pages: &BTreeMap<u32, (ObjectId, PageBox)>, signing: &Signing) -> Result<(), Problem> {
        let picture = signing.picture.rgba().map_err(|_| Problem::NotWritten("the signature does not read".into()))?;
        let ratio = picture.width as f32 / picture.height.max(1) as f32;
        // The box it goes in, as the page shows (top-left corner, size, in points).
        let (page_id, page_box, shown) = match &signing.at {
            SignAt::Field(name) => {
                let node = nodes.iter().find(|n| &n.field.name == name).ok_or_else(|| Problem::NoField(name.clone()))?;
                if node.field.kind == Kind::Signature && node.field.value == super::SIGNED {
                    return Err(Problem::Signed(name.clone()));
                }
                let widget = node.widgets.iter().find(|w| w.page.is_some()).ok_or(Problem::BadPlace)?;
                let (number, page_id) = widget.page.ok_or(Problem::BadPlace)?;
                let (_, page_box) = *pages.get(&number).ok_or(Problem::NoPage(number))?;
                (page_id, page_box, page_box.shown_box(widget.rect))
            }
            SignAt::Place { page, x, y, width, height } => {
                let (page_id, page_box) = *pages.get(page).ok_or(Problem::NoPage(*page))?;
                let width = (if *width > 0.0 { *width } else { 50.0 }) * POINTS_PER_MM;
                let height = if *height > 0.0 { *height * POINTS_PER_MM } else { width / ratio };
                let (pw, ph) = page_box.size();
                let (x, y) = (x * POINTS_PER_MM, y * POINTS_PER_MM);
                if x < 0.0 || y < 0.0 || x >= pw || y >= ph || width <= 0.0 || height <= 0.0 {
                    return Err(Problem::BadPlace);
                }
                (page_id, page_box, (x, y, width, height))
            }
        };
        let (bx, by, bw, bh) = shown;
        if bw <= 0.0 || bh <= 0.0 {
            return Err(Problem::BadPlace);
        }
        // Fitted in the box, its proportions kept, centred.
        let (dw, dh) = if bw / bh > ratio { (bh * ratio, bh) } else { (bw, bw / ratio) };
        let (dx, dy) = (bx + (bw - dw) / 2.0, by + (bh - dh) / 2.0);
        // The picture upright as the page shows: its corners in the page's space.
        let low_left = page_box.to_page(dx, dy + dh);
        let low_right = page_box.to_page(dx + dw, dy + dh);
        let high_left = page_box.to_page(dx, dy);
        let matrix = [low_right.0 - low_left.0, low_right.1 - low_left.1, high_left.0 - low_left.0, high_left.1 - low_left.1, low_left.0, low_left.1];
        let image = self.picture(&picture);
        let content = format!("q\n{} cm\n/{{name}} Do\nQ\n", matrix.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(" "));
        self.draw(page_id, &content, image);
        Ok(())
    }

    /// The picture as an image of the file: its colours, and its alpha as a soft mask.
    fn picture(&mut self, picture: &crate::signature::Rgba) -> ObjectId {
        let mut colours = Vec::with_capacity(picture.pixels.len() / 4 * 3);
        let mut alpha = Vec::with_capacity(picture.pixels.len() / 4);
        for p in picture.pixels.chunks_exact(4) {
            colours.extend_from_slice(&p[..3]);
            alpha.push(p[3]);
        }
        let size = |colour: &str| dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => picture.width as i64, "Height" => picture.height as i64, "ColorSpace" => colour, "BitsPerComponent" => 8 };
        let mut mask = Stream::new(size("DeviceGray"), alpha);
        let _ = mask.compress();
        let mask = self.add(mask);
        let mut dict = size("DeviceRGB");
        dict.set("SMask", mask);
        let mut image = Stream::new(dict, colours);
        let _ = image.compress();
        self.add(image)
    }

    /// Each field's appearance drawn into its page, and the fields taken out
    /// of the pages and of the form. A hidden widget, or one with no
    /// appearance, is taken out without being drawn.
    fn flatten(&mut self, nodes: &[Node], catalog: ObjectId) -> Result<(), Problem> {
        let mut gone: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for widget in nodes.iter().flat_map(|n| n.widgets.iter()) {
            let (Some(wid), Some((_, page))) = (widget.id, widget.page) else { continue };
            gone.entry(page).or_default().push(wid);
            if widget.hidden {
                continue;
            }
            let Some(appearance) = self.normal_appearance(wid) else { continue };
            let Some(matrix) = self.placed(appearance, widget.rect) else { continue };
            // Drawn with `Do`, the appearance must say it is a form XObject.
            if self.dict(appearance).is_some_and(|d| !d.has(b"Subtype")) {
                let d = self.dict_mut(appearance)?;
                d.set("Type", "XObject");
                d.set("Subtype", "Form");
            }
            let content = format!("q\n{} cm\n/{{name}} Do\nQ\n", matrix.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(" "));
            self.draw(page, &content, appearance);
        }
        for (page, widgets) in gone {
            let annots = self.dict(page).and_then(|p| p.get(b"Annots").ok()).cloned();
            let keep = |list: &Vec<Object>| -> Vec<Object> { list.iter().filter(|a| a.as_reference().map_or(true, |r| !widgets.contains(&r))).cloned().collect() };
            match annots {
                Some(Object::Reference(list)) => {
                    let kept = match self.object(list) {
                        Some(Object::Array(items)) => keep(items),
                        _ => continue,
                    };
                    self.inc.opt_clone_object_to_new_document(list).map_err(|e| Problem::NotWritten(e.to_string()))?;
                    self.inc.new_document.objects.insert(list, Object::Array(kept));
                }
                Some(Object::Array(items)) => {
                    let kept = keep(&items);
                    let p = self.dict_mut(page)?;
                    if kept.is_empty() {
                        p.remove(b"Annots");
                    } else {
                        p.set("Annots", kept);
                    }
                }
                _ => {}
            }
        }
        let c = self.dict_mut(catalog)?;
        c.remove(b"AcroForm");
        c.remove(b"NeedsRendering");
        Ok(())
    }

    /// A widget's normal appearance as it is now: its own, or that of its state.
    fn normal_appearance(&self, widget: ObjectId) -> Option<ObjectId> {
        let dict = self.dict(widget)?;
        let ap = match self.resolve(dict.get(b"AP").ok()?) {
            Object::Dictionary(d) => d,
            _ => return None,
        };
        // A stream of its own, or its states (in the widget, or an object of their own).
        match ap.get(b"N").ok()? {
            Object::Reference(id) => match self.object(*id)? {
                Object::Stream(_) => Some(*id),
                Object::Dictionary(states) => self.state_shown(dict, states),
                _ => None,
            },
            Object::Dictionary(states) => self.state_shown(dict, states),
            _ => None,
        }
    }

    /// The appearance of the state a widget shows (`/AS`), among its states.
    fn state_shown(&self, widget: &Dictionary, states: &Dictionary) -> Option<ObjectId> {
        let state = widget.get(b"AS").ok().and_then(|s| s.as_name().ok())?;
        states.get(state).ok()?.as_reference().ok().filter(|s| matches!(self.object(*s), Some(Object::Stream(_))))
    }

    /// The matrix that fits an appearance onto its rectangle (ISO 32000,
    /// 12.5.5): its box, through its own matrix, scaled and moved onto the rectangle.
    fn placed(&self, appearance: ObjectId, rect: [f32; 4]) -> Option<[f32; 6]> {
        let dict = self.dict(appearance)?;
        let numbers = |key: &[u8]| -> Option<Vec<f32>> { self.resolve(dict.get(key).ok()?).as_array().ok().map(|a| a.iter().filter_map(|o| self.resolve(o).as_float().ok()).collect()) };
        let bbox = numbers(b"BBox").filter(|b| b.len() == 4)?;
        let m = numbers(b"Matrix").filter(|m| m.len() == 6).unwrap_or_else(|| vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let corners = [(bbox[0], bbox[1]), (bbox[2], bbox[1]), (bbox[0], bbox[3]), (bbox[2], bbox[3])].map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
        let (x0, x1) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c.0), hi.max(c.0)));
        let (y0, y1) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c.1), hi.max(c.1)));
        if x1 - x0 <= f32::EPSILON || y1 - y0 <= f32::EPSILON {
            return None;
        }
        let (sx, sy) = ((rect[2] - rect[0]) / (x1 - x0), (rect[3] - rect[1]) / (y1 - y0));
        Some([sx, 0.0, 0.0, sy, rect[0] - sx * x0, rect[1] - sy * y0])
    }

    /// What each page gets, drawn after its own content: the page's content
    /// put inside `q … Q`, so that a state it leaves changed (a scale, a
    /// colour) does not move what is drawn after it; the objects named in
    /// its resources.
    fn draw_on_pages(&mut self) -> Result<(), Problem> {
        let drawings = std::mem::take(&mut self.drawings);
        for (page, (content, objects)) in drawings {
            let before = self.dict(page).and_then(|p| p.get(b"Contents").ok()).cloned();
            let mut contents: Vec<Object> = match before.as_ref().map(|c| (c, self.resolve(c))) {
                Some((_, Object::Array(list))) => list.clone(),
                Some((Object::Reference(id), _)) => vec![Object::Reference(*id)],
                _ => Vec::new(),
            };
            let mut after = Vec::new();
            if !contents.is_empty() {
                let open = self.add(Stream::new(Dictionary::new(), b"q\n".to_vec()));
                contents.insert(0, Object::Reference(open));
                after.extend_from_slice(b"Q\n");
            }
            after.extend_from_slice(&content);
            let mut drawn = Stream::new(Dictionary::new(), after);
            let _ = drawn.compress();
            let drawn = self.add(drawn);
            contents.push(Object::Reference(drawn));
            self.dict_mut(page)?.set("Contents", contents);
            self.name_objects(page, &objects)?;
        }
        Ok(())
    }

    /// Objects named in a page's resources (`/XObject`): the page's own
    /// resources, those it inherits copied into it first.
    fn name_objects(&mut self, page: ObjectId, objects: &[(String, ObjectId)]) -> Result<(), Problem> {
        let held = self.dict(page).and_then(|p| p.get(b"Resources").ok()).cloned();
        let resources = match held {
            Some(Object::Reference(id)) if self.dict(id).is_some() => Some(id),
            Some(Object::Dictionary(_)) => None,
            _ => {
                // Inherited from the page tree, or none: a copy in the page.
                let mut inherited = Dictionary::new();
                let mut at = self.dict(page).and_then(|p| p.get(b"Parent").ok()).and_then(|o| o.as_reference().ok());
                for _ in 0..32 {
                    let Some(parent) = at else { break };
                    let Some(dict) = self.dict(parent) else { break };
                    if let Ok(found) = dict.get(b"Resources")
                        && let Object::Dictionary(d) = self.resolve(found)
                    {
                        inherited = d.clone();
                        break;
                    }
                    at = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
                }
                self.dict_mut(page)?.set("Resources", inherited);
                None
            }
        };
        // The resources' own `/XObject`: a dictionary inside, or an object of its own.
        let held = match resources {
            Some(id) => self.dict(id).and_then(|r| r.get(b"XObject").ok()).cloned(),
            None => self.dict(page).and_then(|p| p.get(b"Resources").ok()).and_then(|r| r.as_dict().ok()).and_then(|r| r.get(b"XObject").ok()).cloned(),
        };
        if let Some(Object::Reference(own)) = held
            && self.dict(own).is_some()
        {
            let names = self.dict_mut(own)?;
            for (name, id) in objects {
                names.set(name.as_bytes().to_vec(), *id);
            }
            return Ok(());
        }
        let mut names = match held {
            Some(Object::Dictionary(d)) => d,
            _ => Dictionary::new(),
        };
        for (name, id) in objects {
            names.set(name.as_bytes().to_vec(), *id);
        }
        match resources {
            Some(id) => self.dict_mut(id)?.set("XObject", names),
            None => {
                if let Ok(Object::Dictionary(r)) = self.dict_mut(page)?.get_mut(b"Resources") {
                    r.set("XObject", names);
                }
            }
        }
        Ok(())
    }

    /// The original's bytes, then the update. The trailer keeps none of the
    /// original's cross-reference stream's own keys (its filter's
    /// parameters would misread the update's).
    fn save(mut self) -> Result<Vec<u8>, Problem> {
        for key in [b"DecodeParms".as_slice(), b"Filter", b"Length", b"W", b"Index", b"XRefStm", b"Type"] {
            self.inc.new_document.trailer.remove(key);
        }
        let mut out = Vec::new();
        self.inc.save_to(&mut out).map_err(|e| Problem::NotWritten(e.to_string()))?;
        Ok(out)
    }
}
