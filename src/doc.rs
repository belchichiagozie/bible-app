//! A long scrolling text: paragraphs of styled spans, cards, folds and links.
//!
//! Everything is measured when the text or the width changes, but only what is on screen is drawn.
use crate::{
    app::Action,
    find::Found,
    theme::{self, Palette, SANS, SERIF},
};
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, Galley, Id, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2,
    scroll_area::{DragScroll, ScrollSource},
    text::{LayoutJob, LayoutSection, TextFormat},
    text_selection::LabelSelectionState,
    vec2,
};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ink {
    #[default]
    Text,
    Muted,
    Accent,
    Rubric,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub sans: bool,
    pub bold: bool,
    pub italic: bool,
    pub raised: bool,
    pub underline: bool,
    pub ink: Ink,
    /// Points; 0 for the reader's chosen size.
    pub points: f32,
    /// Times the size.
    pub scale: f32,
    /// "y", "g", "b" or nothing.
    pub highlight: String,
}

impl Style {
    pub fn text() -> Self {
        Self { scale: 1.0, ..Default::default() }
    }
    pub fn ui(points: f32) -> Self {
        Self { sans: true, points, scale: 1.0, ..Default::default() }
    }
    pub fn muted() -> Self {
        Self { ink: Ink::Muted, ..Self::ui(13.5) }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }
    pub fn link(mut self) -> Self {
        self.ink = Ink::Accent;
        self.underline = true;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Span {
    pub text: String,
    pub style: Style,
    pub action: Option<Action>,
}

impl Span {
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        Self { text: text.into(), style, action: None }
    }
    pub fn on(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

#[derive(Clone, Debug)]
pub enum Body {
    Text(Vec<Span>),
    /// The line that opens and closes a fold.
    Fold(usize, String),
    /// A button as wide as the column.
    Card(Vec<Span>, Action),
    Buttons(Vec<(String, bool, Action)>),
    Rule,
    /// Side by side where there is room, else one above the other, each under its label.
    Columns(Vec<(String, Vec<Block>)>),
}

#[derive(Clone, Debug)]
pub struct Block {
    pub body: Body,
    /// Shown only while this fold is open.
    pub fold: Option<usize>,
    pub indent: f32,
    pub above: f32,
    pub below: f32,
    pub line_height: f32,
    /// A bar down the left side: coloured when `Some(true)`.
    pub bar: Option<bool>,
    /// Part of the source text, which `reveal` searches.
    pub source: bool,
    /// Names the block so that it can be scrolled to.
    pub tag: String,
    marks: Vec<Range<usize>>,
}

impl Block {
    pub fn new(body: Body) -> Self {
        Self {
            body,
            fold: None,
            indent: 0.0,
            above: 0.0,
            below: 0.0,
            line_height: 1.4,
            bar: None,
            source: false,
            tag: String::new(),
            marks: Vec::new(),
        }
    }
    pub fn text(spans: Vec<Span>) -> Self {
        Self::new(Body::Text(spans))
    }
    pub fn line(text: impl Into<String>, style: Style) -> Self {
        Self::text(vec![Span::new(text, style)])
    }
    pub fn gap(mut self, above: f32, below: f32) -> Self {
        (self.above, self.below) = (above, below);
        self
    }
    pub fn leading(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }
    pub fn fold(mut self, fold: usize) -> Self {
        self.fold = Some(fold);
        self
    }
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = tag.into();
        self
    }

    /// The text of a paragraph, joined from its spans.
    pub fn plain(&self) -> String {
        match &self.body {
            Body::Text(spans) | Body::Card(spans, _) => spans.iter().map(|s| s.text.as_str()).collect(),
            Body::Fold(_, text) => text.clone(),
            _ => String::new(),
        }
    }
}

/// Where to scroll once the text is laid out.
#[derive(Clone, Debug, PartialEq)]
pub enum Goto {
    Offset(f32),
    /// The top of the block with this tag.
    Block(String),
    /// The place in the text of a block, in the middle of the window.
    Text(usize, usize),
    /// The same, so many points below the top.
    Hold(usize, usize, f32),
}

enum Shape {
    Text(Arc<Laid>),
    Fold(usize, Arc<Laid>),
    Card(Arc<Laid>, Action),
    Button(Arc<Laid>, bool, Action),
    Rule,
    Bar(bool),
}

struct Item {
    rect: Rect,
    shape: Shape,
    /// The block it came from; columns count as part of their block.
    block: usize,
}

/// Text ready to draw. `order` is the stretches of the original text in the order they are drawn,
/// which differs only where Hebrew runs right to left.
struct Laid {
    job: Arc<LayoutJob>,
    order: Vec<Range<usize>>,
    /// The end of each span in the original text, with what it does.
    spans: Vec<(usize, Option<Action>)>,
    text: String,
}

#[derive(Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub open: Vec<bool>,
    pub goto: Option<Goto>,
    /// How far down it is scrolled.
    pub offset: f32,
    items: Vec<Item>,
    height: f32,
    key: Option<Key>,
    jumps: usize,
}

/// What the layout depends on, besides the text.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    width: f32,
    size: f32,
    palette: Palette,
    pixels: f32,
}

/// How a document sits in its panel.
#[derive(Clone, Copy)]
pub struct Page {
    pub size: f32,
    pub margin: f32,
    /// The widest the text may be.
    pub widest: f32,
    pub top: f32,
}

impl Page {
    pub fn text_width(&self, full: f32) -> f32 {
        full - 2.0 * self.margin.max((full - self.widest) / 2.0).round()
    }
    /// Whether two columns are too narrow to stand side by side.
    pub fn stacks(&self, full: f32) -> bool {
        self.text_width(full) < PAIR_BREAK * self.size
    }
}

const PAIR_BREAK: f32 = 26.0; // columns narrower than this many ems are stacked
const BAR: f32 = 13.0;

impl Doc {
    /// Replace the text, keeping the scroll position unless `goto` is set.
    pub fn set(&mut self, blocks: Vec<Block>, open: Vec<bool>) {
        self.blocks = blocks;
        self.open = open;
        self.key = None;
    }

    pub fn toggle(&mut self, fold: usize) {
        if let Some(open) = self.open.get_mut(fold) {
            *open = !*open;
            self.key = None;
        }
    }

    /// Mark what `find` picks out of the source text of `blocks`, and scroll to it.
    pub fn reveal(&mut self, blocks: Range<usize>, find: impl Fn(&str) -> Found) {
        let mut text = String::new();
        let mut places = Vec::new();
        for i in blocks {
            if self.blocks[i].source {
                text.push('\n');
                places.push((i, text.len()));
                text.push_str(&self.blocks[i].plain());
            }
        }
        let found = find(&text);
        let Some(first) = found.best.first() else { return };
        for (n, &(i, start)) in places.iter().enumerate() {
            let end = places.get(n + 1).map_or(text.len(), |next| next.1 - 1);
            let inside = found.all.iter().filter(|m| m.start < end && m.end > start);
            self.blocks[i].marks = inside.map(|m| m.start.max(start) - start..m.end.min(end) - start).collect();
            if (start..end).contains(&first.start) {
                self.goto = Some(Goto::Text(i, first.start - start));
                if let Some(fold) = self.blocks[i].fold {
                    self.open[fold] = true;
                }
            }
        }
        self.key = None;
    }

    pub fn marked(&self) -> Vec<String> {
        self.blocks.iter().flat_map(|b| b.marks.iter().map(|m| b.plain()[m.clone()].to_owned())).collect()
    }

    /// Every link and button now laid out, with its text and place. For the tests.
    pub fn actions(&self) -> Vec<(String, Action)> {
        let mut out = Vec::new();
        for item in &self.items {
            match &item.shape {
                Shape::Text(laid) => {
                    let mut start = 0;
                    for (end, action) in &laid.spans {
                        out.extend(action.clone().map(|a| (laid.text[start..*end].to_owned(), a)));
                        start = *end;
                    }
                }
                Shape::Card(laid, action) | Shape::Button(laid, true, action) => {
                    out.push((laid.text.clone(), action.clone()));
                }
                _ => {}
            }
        }
        out
    }

    pub fn show(&mut self, ui: &mut Ui, id: &str, page: Page) -> Option<Action> {
        let palette = theme::palette(ui.ctx());
        let full = ui.available_width();
        let margin = page.margin.max((full - page.widest) / 2.0).round();
        let key = Key { width: full - 2.0 * margin, size: page.size, palette, pixels: ui.ctx().pixels_per_point() };
        if self.key != Some(key) {
            // Hold the text at the top still while it reflows.
            let hold = if self.key.is_some() && self.goto.is_none() { self.top_of_view(ui) } else { None };
            self.key = Some(key);
            self.lay_out(ui, key, page.top);
            self.goto = self.goto.take().or(hold);
        }
        let view = ui.available_height();
        if self.goto.is_some() {
            // A fresh scroll area: egui would spring back from places past the end of the last page.
            self.jumps += 1;
        }
        let drag = if by_touch(ui) { DragScroll::Always } else { DragScroll::Never };
        let source = ScrollSource { drag, ..Default::default() };
        let mut area = ScrollArea::vertical().id_salt((id, self.jumps)).auto_shrink(false).scroll_source(source);
        if let Some(goto) = self.goto.take() {
            let last = (self.height - view).max(0.0);
            self.offset = self.find_offset(ui, &goto, view).clamp(0.0, last);
            area = area.vertical_scroll_offset(self.offset);
        }
        let mut clicked = None;
        let output = area.show_viewport(ui, |ui, viewport| {
            ui.set_height(self.height);
            let origin = ui.max_rect().min + vec2(margin, 0.0);
            for (i, item) in self.items.iter().enumerate() {
                if item.rect.max.y < viewport.min.y || item.rect.min.y > viewport.max.y {
                    continue;
                }
                let id = Id::unique((id, "item", i));
                if let Some(action) = item.show(ui, id, origin, palette) {
                    clicked = Some(action);
                }
            }
        });
        self.offset = output.state.clamped_offset().y;
        if let Some(Action::Fold(fold)) = clicked {
            self.toggle(fold);
            return None;
        }
        clicked
    }

    fn top_of_view(&self, ui: &Ui) -> Option<Goto> {
        if self.offset <= 0.0 {
            return None;
        }
        let item = self.items.iter().find(|i| matches!(i.shape, Shape::Text(_)) && i.rect.max.y > self.offset)?;
        let Shape::Text(laid) = &item.shape else { return None };
        let galley = laid.galley(ui);
        let row = galley.rows.iter().position(|r| item.rect.min.y + r.rect().max.y > self.offset)?;
        let y = item.rect.min.y + galley.rows[row].rect().min.y;
        let byte = laid.places(&galley).find(|(r, ..)| *r == row).map_or(0, |(_, _, unit)| unit);
        Some(Goto::Hold(item.block, byte, y - self.offset))
    }

    fn find_offset(&self, ui: &Ui, goto: &Goto, view: f32) -> f32 {
        let text = |block: usize, byte: usize| {
            let mut items = self.items.iter().filter(|i| i.block == block);
            let Some(item) = items.find(|i| !matches!(i.shape, Shape::Bar(_))) else { return Rect::NOTHING };
            let (Shape::Text(laid) | Shape::Card(laid, _) | Shape::Fold(_, laid)) = &item.shape else { return item.rect };
            let galley = laid.galley(ui);
            let row = laid.places(&galley).find(|(.., unit)| *unit >= byte).map_or(0, |(row, ..)| row);
            galley.rows.get(row).map_or(item.rect, |r| r.rect().translate(item.rect.min.to_vec2()))
        };
        match goto {
            Goto::Offset(offset) => *offset,
            Goto::Block(tag) => {
                let block = self.blocks.iter().position(|b| b.tag == *tag);
                let item = block.and_then(|b| self.items.iter().find(|i| i.block == b));
                item.map_or(0.0, |i| i.rect.min.y - 8.0)
            }
            Goto::Text(block, byte) => {
                let rect = text(*block, *byte);
                if rect.is_positive() { rect.center().y - view / 2.0 } else { 0.0 }
            }
            Goto::Hold(block, byte, below) => {
                let rect = text(*block, *byte);
                if rect.is_positive() { rect.min.y - below } else { self.offset }
            }
        }
    }

    fn lay_out(&mut self, ui: &Ui, key: Key, top: f32) {
        let mut items = Vec::new();
        let mut y = top;
        let mut bar: Option<(usize, f32)> = None; // a run of blocks with a bar: its first item, its top
        for (i, block) in self.blocks.iter().enumerate() {
            if block.fold.is_some_and(|f| !self.open.get(f).copied().unwrap_or(true)) {
                continue;
            }
            let starts_bar = block.bar.is_some() && !block.tag.is_empty();
            if (starts_bar || block.bar.is_none()) && let Some((item, from)) = bar.take() {
                close_bar(&mut items, item, from);
            }
            if let (true, Some(active)) = (starts_bar, block.bar) {
                bar = Some((items.len(), y));
                items.push(Item { rect: Rect::from_min_size(pos2(0.0, y), Vec2::ZERO), shape: Shape::Bar(active), block: i });
            }
            y = self.place(ui, key, block, i, pos2(0.0, y), key.width, &mut items);
        }
        if let Some((item, from)) = bar {
            close_bar(&mut items, item, from);
        }
        self.items = items;
        self.height = y + 96.0;
    }

    /// Lay out one block at `at` and return the y below it.
    #[expect(clippy::too_many_arguments)]
    fn place(&self, ui: &Ui, key: Key, block: &Block, index: usize, at: Pos2, width: f32, items: &mut Vec<Item>) -> f32 {
        let indent = block.indent * key.size + if block.bar.is_some() { BAR } else { 0.0 };
        let (x, width) = (at.x + indent, (width - indent).max(40.0));
        let mut y = at.y + block.above * key.size;
        let mut push = |x: f32, y: f32, size: Vec2, shape: Shape| {
            items.push(Item { rect: Rect::from_min_size(pos2(x, y), size), shape, block: index });
        };
        match &block.body {
            Body::Text(spans) => {
                let (laid, size) = lay(ui, key, spans, &block.marks, block.line_height, width);
                push(x, y, vec2(width, size.y), Shape::Text(laid));
                y += size.y;
            }
            Body::Fold(fold, text) => {
                let open = self.open.get(*fold).copied().unwrap_or(true);
                let text = format!("{} {text}", if open { "⏷" } else { "⏵" });
                let (laid, size) = lay(ui, key, &[Span::new(text, Style::ui(15.0).bold())], &[], 1.4, width);
                let height = size.y.max(26.0);
                push(x, y, vec2(width, height), Shape::Fold(*fold, laid));
                y += height;
            }
            Body::Card(spans, action) => {
                let (laid, size) = lay(ui, key, spans, &[], block.line_height, width - 20.0);
                push(x, y, vec2(width, size.y + 14.0), Shape::Card(laid, action.clone()));
                y += size.y + 14.0;
            }
            Body::Buttons(buttons) => {
                let mut left = x;
                for (label, enabled, action) in buttons {
                    let (laid, size) = lay(ui, key, &[Span::new(label, Style::ui(15.0))], &[], 1.4, f32::INFINITY);
                    push(left, y, vec2(size.x + 20.0, 34.0), Shape::Button(laid, *enabled, action.clone()));
                    left += size.x + 28.0;
                }
                y += 34.0;
            }
            Body::Rule => {
                push(x, y, vec2(width, 1.0), Shape::Rule);
                y += 1.0;
            }
            Body::Columns(columns) => {
                let stacked = width < PAIR_BREAK * key.size;
                let gap = 1.4 * key.size;
                let each = if stacked { width } else { (width - gap * (columns.len() as f32 - 1.0)) / columns.len() as f32 };
                let (mut lowest, mut from) = (y, y);
                for (n, (label, blocks)) in columns.iter().enumerate() {
                    let mut below = from;
                    let left = if stacked { x } else { x + n as f32 * (each + gap) };
                    if stacked {
                        let label = Block::line(label, Style::ui(13.0).bold().ink(Ink::Accent));
                        below = self.place(ui, key, &label, index, pos2(left, below), each, items);
                    }
                    for inner in blocks {
                        below = self.place(ui, key, inner, index, pos2(left, below), each, items);
                    }
                    lowest = lowest.max(below);
                    if stacked {
                        from = below + 0.4 * key.size;
                    }
                }
                y = lowest;
            }
        }
        y + block.below * key.size
    }
}

fn close_bar(items: &mut [Item], item: usize, from: f32) {
    let below = items[item..].iter().map(|i| i.rect.max.y).fold(from, f32::max);
    items[item].rect = Rect::from_min_max(pos2(0.0, from), pos2(3.0, below));
}

/// Whether there is a touch screen. egui cannot tell until it is first touched, which is too late for that touch.
fn by_touch(ui: &Ui) -> bool {
    cfg!(target_os = "android") || ui.input(|i| i.has_touch_screen())
}

impl Item {
    fn show(&self, ui: &mut Ui, id: Id, origin: Pos2, p: Palette) -> Option<Action> {
        let rect = self.rect.translate(origin.to_vec2());
        match &self.shape {
            Shape::Rule => {
                ui.painter().hline(rect.x_range(), rect.min.y, Stroke::new(1.0, p.line));
                None
            }
            Shape::Bar(active) => {
                if *active {
                    ui.painter().rect_filled(rect, 0.0, p.accent);
                }
                None
            }
            Shape::Text(laid) => {
                let galley = laid.galley(ui);
                // On a touch screen dragging scrolls, so only a mouse selects text.
                let sense = if by_touch(ui) { Sense::click() } else { Sense::click_and_drag() };
                let response = ui.interact(rect, id, sense);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &laid.text));
                let under = |pos: Option<Pos2>| {
                    pos.and_then(|pos| laid.action_at(&galley, pos - rect.min.to_vec2()))
                };
                let hovered = if response.hovered() { under(response.hover_pos()) } else { None };
                let clicked = response.clicked().then(|| under(response.interact_pointer_pos())).flatten();
                LabelSelectionState::label_text_selection(ui, &response, rect.min, galley, p.ink, Stroke::NONE);
                if hovered.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                clicked
            }
            Shape::Fold(fold, laid) => {
                let response = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, true, &laid.text));
                laid.paint(ui, rect.left_center(), p.ink);
                focus_ring(ui, &response, rect, p);
                response.clicked().then_some(Action::Fold(*fold))
            }
            Shape::Card(laid, action) => {
                let response = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &laid.text));
                let line = if response.hovered() { p.muted } else { p.line };
                ui.painter().rect(rect, 6.0, p.bg, Stroke::new(1.0, line), StrokeKind::Inside);
                laid.paint(ui, rect.left_center() + vec2(10.0, 0.0), p.ink);
                focus_ring(ui, &response, rect, p);
                response.clicked().then(|| action.clone())
            }
            Shape::Button(laid, enabled, action) => {
                let sense = if *enabled { Sense::click() } else { Sense::hover() };
                let response = ui.interact(rect, id, sense);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, *enabled, &laid.text));
                let line = if *enabled && response.hovered() { p.muted } else { p.line };
                ui.painter().rect(rect, 6.0, p.bg, Stroke::new(1.0, line), StrokeKind::Inside);
                let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(rect));
                if !enabled {
                    ui.set_opacity(0.4);
                }
                laid.paint(ui, rect.left_center() + vec2(10.0, 0.0), p.ink);
                focus_ring(ui, &response, rect, p);
                response.clicked().then(|| action.clone())
            }
        }
    }
}

fn focus_ring(ui: &Ui, response: &egui::Response, rect: Rect, p: Palette) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.5, p.accent), StrokeKind::Outside);
    }
}

// ---------------------------------------------------------- text

fn is_hebrew(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{05ff}' | '\u{fb1d}'..='\u{fb4f}')
}

fn format(style: &Style, key: Key, line_height: f32, marked: bool) -> TextFormat {
    let p = key.palette;
    let base = if style.points > 0.0 { style.points } else { key.size };
    let size = base * style.scale * if style.raised { 0.6 } else { 1.0 };
    let color = match style.ink {
        Ink::Text => p.ink,
        Ink::Muted => p.muted,
        Ink::Accent => p.accent,
        Ink::Rubric => p.rubric,
    };
    let sans = style.sans || style.raised;
    TextFormat {
        font_id: FontId::new(size, theme::family(if sans { SANS } else { SERIF }, style.bold || style.raised)),
        color,
        italics: style.italic,
        background: if marked { p.yellow } else { p.highlight(&style.highlight) },
        underline: if style.underline { Stroke::new(1.0, p.accent) } else { Stroke::NONE },
        line_height: Some((base * line_height).round()),
        valign: if style.raised { Align::TOP } else { Align::BOTTOM },
        ..Default::default()
    }
}

/// A stretch of the text in one format.
struct Run {
    range: Range<usize>,
    format: TextFormat,
}

fn lay(ui: &Ui, key: Key, spans: &[Span], marks: &[Range<usize>], line_height: f32, width: f32) -> (Arc<Laid>, Vec2) {
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let mut runs = Vec::new();
    let mut ends = Vec::new();
    let mut start = 0;
    for span in spans {
        let end = start + span.text.len();
        let mut at = start;
        // Cut the span at the edges of any marks in it.
        for mark in marks.iter().filter(|m| m.start < end && m.end > start) {
            for (range, marked) in [(at..mark.start.max(at), false), (mark.start.max(at)..mark.end.min(end), true)] {
                if !range.is_empty() {
                    runs.push(Run { range, format: format(&span.style, key, line_height, marked) });
                }
            }
            at = mark.end.min(end);
        }
        if at < end || start == end {
            runs.push(Run { range: at..end, format: format(&span.style, key, line_height, false) });
        }
        ends.push((end, span.action.clone()));
        start = end;
    }
    let whole = std::iter::once(0..text.len()).collect::<Vec<_>>();
    let mut laid = Laid { job: Arc::new(job(&text, &runs, &whole, width, &[])), order: whole, spans: ends, text };
    let mut galley = laid.galley(ui);
    if let Some((order, breaks, exact)) = laid.right_to_left(&galley) {
        // Keep the lines as they were: the words now at their edges have other lengths.
        let width = if exact { f32::INFINITY } else { width };
        laid.job = Arc::new(job(&laid.text, &runs, &order, width, &breaks));
        laid.order = order;
        galley = laid.galley(ui);
    }
    let size = galley.size();
    (Arc::new(laid), size)
}

/// `breaks` are places in the text whose space becomes a line break.
fn job(text: &str, runs: &[Run], order: &[Range<usize>], width: f32, breaks: &[usize]) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for stretch in order {
        let first = runs.partition_point(|r| r.range.end <= stretch.start);
        for run in runs[first..].iter().take_while(|r| r.range.start < stretch.end) {
            let (from, to) = (run.range.start.max(stretch.start), run.range.end.min(stretch.end));
            let start = job.text.len();
            job.text.push_str(&text[from..to]);
            for &at in breaks.iter().filter(|b| (from..to).contains(b)) {
                job.text.replace_range(start + at - from..start + at - from + 1, "\n");
            }
            let byte_range = start.into()..job.text.len().into();
            match job.sections.last_mut() {
                Some(last) if last.format == run.format => last.byte_range.end = byte_range.end,
                _ => job.sections.push(LayoutSection { leading_space: 0.0, wrap_indent: 0.0, byte_range, format: run.format.clone() }),
            }
        }
    }
    if job.sections.is_empty() {
        job.sections.extend(runs.first().map(|r| LayoutSection {
            leading_space: 0.0, wrap_indent: 0.0,
            byte_range: 0.into()..0.into(),
            format: r.format.clone(),
        }));
    }
    job
}

impl Laid {
    fn galley(&self, ui: &Ui) -> Arc<Galley> {
        // egui keeps the result while it is in use.
        ui.ctx().fonts_mut(|f| f.layout_job((*self.job).clone()))
    }

    /// Draw one or more lines, centred on `left`.
    fn paint(&self, ui: &Ui, left: Pos2, ink: Color32) {
        let galley = self.galley(ui);
        let top = left - vec2(0.0, galley.size().y / 2.0);
        ui.painter().galley(top, galley, ink);
    }

    /// The text in units, as drawn: a character, or a whole stretch of Hebrew. A shaped Hebrew word
    /// may not have one glyph for each character, so it can only be counted as a whole.
    fn units(&self) -> Vec<(Range<usize>, bool)> {
        let mut units: Vec<(Range<usize>, bool)> = Vec::new();
        for stretch in &self.order {
            for (i, c) in self.text[stretch.clone()].char_indices() {
                let at = stretch.start + i;
                let range = at..at + c.len_utf8();
                match units.last_mut() {
                    Some((last, true)) if is_hebrew(c) && last.end == at => last.end = range.end,
                    _ => units.push((range, is_hebrew(c))),
                }
            }
        }
        units
    }

    /// (row, glyph, place in the original text) for each glyph.
    fn places(&self, galley: &Galley) -> impl Iterator<Item = (usize, usize, usize)> {
        let units = self.units();
        let mut out = Vec::new();
        let mut unit = 0;
        let mut in_hebrew = false;
        for (r, row) in galley.rows.iter().enumerate() {
            for (g, glyph) in row.glyphs.iter().enumerate() {
                let hebrew = is_hebrew(glyph.chr);
                if in_hebrew && !hebrew {
                    unit += 1; // past the Hebrew word
                }
                in_hebrew = hebrew;
                let Some((range, _)) = units.get(unit) else { break };
                out.push((r, g, range.start));
                if !hebrew {
                    unit += 1;
                }
            }
            if row.ends_with_newline {
                if in_hebrew {
                    unit += 1;
                    in_hebrew = false;
                }
                unit += 1;
            }
        }
        out.into_iter()
    }

    fn action_at(&self, galley: &Galley, pos: Pos2) -> Option<Action> {
        if self.spans.iter().all(|(_, action)| action.is_none()) {
            return None;
        }
        let row = galley.rows.iter().position(|r| r.rect().y_range().contains(pos.y))?;
        let x = pos.x - galley.rows[row].pos.x;
        let glyphs = &galley.rows[row].glyphs;
        let mut here = self.places(galley).filter(|(r, ..)| *r == row);
        let (.., byte) = here.find(|(_, g, _)| {
            let glyph = &glyphs[*g];
            glyph.advance_width > 0.0 && (glyph.pos.x..glyph.pos.x + glyph.advance_width).contains(&x)
        })?;
        self.spans.iter().find(|(end, _)| byte < *end)?.1.clone()
    }

    /// Hebrew phrases read from right to left. Each word is already shaped that way; this puts the words
    /// of a phrase in order, line by line. Returns the new order, the spaces that end lines and whether
    /// those account for every line, or `None` if there is no phrase of more than one word.
    fn right_to_left(&self, galley: &Galley) -> Option<(Vec<Range<usize>>, Vec<usize>, bool)> {
        if !self.text.chars().any(is_hebrew) {
            return None;
        }
        let units = self.units();
        let mut first_in_row: Vec<usize> = Vec::new(); // the unit each row starts with
        let mut last_row = usize::MAX;
        for (row, _, byte) in self.places(galley) {
            if row != last_row {
                first_in_row.push(units.partition_point(|(range, _)| range.start < byte));
                last_row = row;
            }
        }
        let mut order: Vec<Range<usize>> = Vec::new();
        let mut breaks = Vec::new();
        let (mut changed, mut exact) = (false, true);
        let push = |order: &mut Vec<Range<usize>>, range: &Range<usize>| match order.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => order.push(range.clone()),
        };
        for (n, &from) in first_in_row.iter().enumerate() {
            let to = first_in_row.get(n + 1).copied().unwrap_or(units.len());
            let row = units.get(from..to).unwrap_or_default();
            if n + 1 < first_in_row.len() {
                match row.last().map(|(range, _)| (range.start, &self.text[range.clone()])) {
                    Some((at, " ")) => breaks.push(at),
                    Some((_, "\n")) => {}
                    _ => exact = false,
                }
            }
            let mut i = 0;
            while i < row.len() {
                // From one Hebrew word to the last before any other letters.
                let reach = |i: usize| {
                    let neutral = |(range, hebrew): &(Range<usize>, bool)| {
                        *hebrew || !self.text[range.clone()].chars().any(|c| c.is_alphanumeric() || c == '\n')
                    };
                    let stretch = row[i..].iter().take_while(|u| neutral(u)).count();
                    row[i..i + stretch].iter().rposition(|(_, hebrew)| *hebrew).map_or(i, |last| i + last)
                };
                let mut last = if row[i].1 { reach(i) } else { i };
                changed |= last > i;
                // Brackets opened in the phrase close in it, and each takes the other's place.
                let mut turned: Vec<usize> = (i..=last).collect();
                let (mut open, mut at) = (Vec::new(), i);
                while at <= last && last > i {
                    match &self.text[row[at].0.clone()] {
                        "(" | "[" => open.push(at),
                        ")" | "]" => {
                            if let Some(start) = open.pop() {
                                turned.swap(start - i, at - i);
                            }
                        }
                        _ => {}
                    }
                    let next = row.get(at + 1).map(|(range, _)| &self.text[range.clone()]);
                    if at == last && !open.is_empty() && matches!(next, Some(")" | "]")) {
                        last += 1;
                        turned.push(last);
                    }
                    at += 1;
                }
                for &unit in turned.iter().rev() {
                    push(&mut order, &row[unit].0);
                }
                i = last + 1;
            }
        }
        changed.then_some((order, breaks, exact))
    }
}
