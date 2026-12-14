//! The debug menu's own windows: a big list or a tool can open in a window
//! of its own beside the menu, movable, resizable, minimized or filled like
//! the menu, several at once. A window's state is a `Pane`; while one is
//! handled its pane is swapped into the menu's own fields, so the menu's
//! input, actions and drawing serve it unchanged.
use super::window::{self, Hit, Layout};
use super::*;

/// One window's own state (the menu's are its fields of these names).
pub(super) struct Pane {
    page: Page,
    cursor: usize,
    top: usize,
    search: String,
    searching: bool,
    slide: f32,
    slide_from: f32,
    cursor_at: f32,
    tab_at: f32,
    shown: [f32; 4],
    minimized: bool,
    rect: [f32; 4],
    maximized: bool,
    hover: Hit,
    press: Option<Press>,
    last_click: Option<(f64, Hit)>,
    context: Option<Context>,
    layout: Layout,
    shown_rows: Vec<Action>,
    pub(super) view: View,
    row_glow: Vec<f32>,
    button_glow: [f32; 3],
    knobs: Vec<f32>,
    knobs_of: Option<(Page, usize)>,
    flash: Option<(Action, f32)>,
    scroll_shift: f32,
    scrolled: (Page, usize),
    number: Option<(Action, String)>,
    appear: f32,
    pub(super) closing: bool,
}

impl Pane {
    fn new(page: Page, rect: [f32; 4]) -> Self {
        Self {
            page,
            cursor: 0,
            top: 0,
            search: String::new(),
            searching: false,
            slide: 0.,
            slide_from: 0.,
            cursor_at: 0.,
            tab_at: 0.,
            // It grows from its middle (`animate`).
            shown: {
                let (x, y) = ((rect[0] + rect[2]) / 2., (rect[1] + rect[3]) / 2.);
                [x - 20., y - 20., x + 20., y + 20.]
            },
            minimized: false,
            rect,
            maximized: false,
            hover: Hit::Outside,
            press: None,
            last_click: None,
            context: None,
            layout: Layout::new(rect, 1., false, false, 0).without_side(),
            shown_rows: Vec::new(),
            view: View::default(),
            row_glow: Vec::new(),
            button_glow: [0.; 3],
            knobs: Vec::new(),
            knobs_of: None,
            flash: None,
            scroll_shift: 0.,
            scrolled: (page, 0),
            number: None,
            appear: 0.,
            closing: false,
        }
    }

    /// Whether it is typing: its search, its page, a typed number.
    pub(super) fn typing(&self) -> (bool, Page, bool) {
        (self.searching, self.page, self.number.is_some())
    }

    /// Closed and faded out.
    pub(super) fn gone(&self) -> bool {
        self.closing && self.appear <= 0.
    }

    /// The mouse lets go (the menu closed).
    pub(super) fn press_off(&mut self) {
        self.press = None;
        self.context = None;
        self.hover = Hit::Outside;
        self.number = None;
    }

    /// Whether the mouse at `p` is over it (with its edges' grab).
    fn under(&self, p: Vec2) -> bool {
        let f = self.layout.frame();
        !self.closing
            && self.view.visible()
            && window::inside([f[0] - 4., f[1] - 4., f[2] + 4., f[3] + 4.], p)
    }
}

/// A window of the menu's own.
pub(super) struct Child {
    /// Stable while it is open (the list's order is the drawing order).
    pub(super) id: u32,
    /// The page it opened on: Back there closes it.
    pub(super) root: Page,
    pub(super) pane: Pane,
    arrived: bool,
}

impl DebugMenu {
    /// Swaps `p` with the menu's own window fields.
    pub(super) fn swap_pane(&mut self, p: &mut Pane) {
        use std::mem::swap;
        swap(&mut self.page, &mut p.page);
        swap(&mut self.cursor, &mut p.cursor);
        swap(&mut self.top, &mut p.top);
        swap(&mut self.search, &mut p.search);
        swap(&mut self.searching, &mut p.searching);
        swap(&mut self.slide, &mut p.slide);
        swap(&mut self.slide_from, &mut p.slide_from);
        swap(&mut self.cursor_at, &mut p.cursor_at);
        swap(&mut self.tab_at, &mut p.tab_at);
        swap(&mut self.shown, &mut p.shown);
        swap(&mut self.minimized, &mut p.minimized);
        swap(&mut self.prefs.rect, &mut p.rect);
        swap(&mut self.prefs.maximized, &mut p.maximized);
        swap(&mut self.hover, &mut p.hover);
        swap(&mut self.press, &mut p.press);
        swap(&mut self.last_click, &mut p.last_click);
        swap(&mut self.context, &mut p.context);
        swap(&mut self.layout, &mut p.layout);
        swap(&mut self.shown_rows, &mut p.shown_rows);
        swap(&mut self.view, &mut p.view);
        swap(&mut self.row_glow, &mut p.row_glow);
        swap(&mut self.button_glow, &mut p.button_glow);
        swap(&mut self.knobs, &mut p.knobs);
        swap(&mut self.knobs_of, &mut p.knobs_of);
        swap(&mut self.flash, &mut p.flash);
        swap(&mut self.scroll_shift, &mut p.scroll_shift);
        swap(&mut self.scrolled, &mut p.scrolled);
        swap(&mut self.number, &mut p.number);
        swap(&mut self.appear, &mut p.appear);
        swap(&mut self.closing, &mut p.closing);
    }

    /// Runs `f` with child `i`'s pane in the menu's fields.
    pub(super) fn with_child<R>(
        &mut self,
        children: &mut [Child],
        i: usize,
        f: impl FnOnce(&mut Self, &mut bool) -> R,
    ) -> R {
        let c = &mut children[i];
        self.swap_pane(&mut c.pane);
        self.child_at = Some(c.id);
        self.child_root = Some(c.root);
        let r = f(self, &mut c.arrived);
        self.child_at = None;
        self.child_root = None;
        self.swap_pane(&mut c.pane);
        r
    }

    /// The pages that open in a window of their own unless the person
    /// chose otherwise (right-click > Open here / Open in its own window).
    pub(super) fn opens_as_window(&self, page: Page) -> bool {
        let key = format!("{page:?}");
        if self.prefs.docked.contains(&key) {
            return false;
        }
        self.prefs.windowed.contains(&key)
            || matches!(
                page,
                Page::Tab(Tab::Enemies)
                    | Page::Colour(_)
                    | Page::WorldEvents
                    | Page::MenuFlags
                    | Page::Rooms(_)
                    | Page::Tuning
                    | Page::Body
                    | Page::Objects(_)
            )
    }

    /// Opens `page` in a window of its own (or brings its open one to the
    /// front), with the keys.
    pub(super) fn open_child(&mut self, page: Page) {
        self.focused = true;
        if let Some(c) = self.children.iter().find(|c| c.root == page) {
            self.keys_to = Some(c.id);
            self.raise = Some(c.id);
            return;
        }
        let key = format!("{page:?}");
        let n = self.children.len() + self.opened.len();
        let rect = self
            .prefs
            .windows
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, r)| *r)
            .unwrap_or_else(|| {
                // Beside the menu, each further one a step down.
                let main = self.main_rect();
                // The Enemies window holds its list and a model preview
                // side by side (`Layout::with_preview`).
                let enemies = page == Page::Tab(Tab::Enemies);
                let (w, h) = if enemies { (470., 340.) } else { (300., 300.) };
                // (Its left side when the right has no room; the Enemies
                // window keeps to the screen's right edge instead.)
                let x = if main[2] + 8. + w <= window::right() {
                    main[2] + 8.
                } else if enemies {
                    (window::right() - 8. - w).max(window::left())
                } else {
                    (main[0] - 8. - w).max(window::left())
                };
                let y = main[1] + 12. * (n % 8) as f32;
                [x, y, x + w, y + h]
            });
        let rect = window::moved(rect, Vec2::ZERO);
        self.next_child += 1;
        let id = self.next_child;
        self.opened.push(Child {
            id,
            root: page,
            pane: Pane::new(page, rect),
            arrived: false,
        });
        self.keys_to = Some(id);
    }

    /// The menu's own place while a child's pane is swapped in.
    fn main_rect(&self) -> [f32; 4] {
        if self.child_at.is_some() {
            self.main_place
        } else {
            self.prefs.rect
        }
    }

    /// The child under the mouse, or holding a press or a popup: it gets
    /// the mouse this frame (None: the menu).
    pub(super) fn mouse_owner(&self, cursor: Option<Vec2>) -> Option<u32> {
        if self.press.is_some() || self.context.is_some() {
            return None;
        }
        if let Some(c) = self
            .children
            .iter()
            .find(|c| c.pane.press.is_some() || c.pane.context.is_some())
        {
            return Some(c.id);
        }
        let p = cursor?;
        self.children
            .iter()
            .rev()
            .find(|c| c.pane.under(p))
            .map(|c| c.id)
    }

    /// Whether a child window is under the mouse or holding a press.
    pub(super) fn children_take_mouse(&self) -> bool {
        self.children.iter().any(|c| {
            c.pane.view.visible() && (c.pane.hover != Hit::Outside || c.pane.press.is_some())
        })
    }

    /// The windows' views, the menu's first, in drawing order.
    pub fn views(&self) -> impl Iterator<Item = &View> {
        std::iter::once(&self.view).chain(self.children.iter().map(|c| &c.pane.view))
    }

    /// Keeps each child's place in the settings, by its page.
    pub(super) fn keep_child_places(&mut self) {
        for c in &self.children {
            let key = format!("{:?}", c.root);
            match self.prefs.windows.iter_mut().find(|(k, _)| *k == key) {
                Some((_, r)) => *r = c.pane.rect,
                None => self.prefs.windows.push((key, c.pane.rect)),
            }
        }
    }
}
