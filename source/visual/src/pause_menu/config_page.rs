//! The Config page: its pages and rows (the duel rows included), layout,
//! cursor and help, changing a setting, and saving it.

use super::*;

/// The camp entry id of the Settings screen (the rewrite's, under Config).
pub const SETTINGS_ENTRY: u8 = 8;

impl Camp {
    /// The pages the Config screen turns through: the caller's, the
    /// settings pages on the Settings screen, else the exe's page alone.
    pub(super) fn config_pages(&self) -> usize {
        if let Some(d) = &self.data.duel {
            d.names.len().max(1)
        } else if self.settings_pages() {
            crate::settings::PAGES.len() - 1
        } else {
            1
        }
    }

    /// The Settings screen is up (its pages are 1.., after the exe's).
    fn settings_pages(&self) -> bool {
        self.settings_open
            && self.mod_page.is_none()
            && self.data.duel.is_none()
            && self.data.settings.is_some()
    }

    /// [Rewrite] The mod settings page on show, when it is one.
    fn shown_mod_page(&self) -> Option<&ModPage> {
        self.data.mod_pages.get(self.mod_page?)
    }

    /// [Rewrite] A mod settings page from the Abilities character list:
    /// tab 1 names it; Cancel goes back to the list.
    pub(super) fn enter_mod_page(&mut self, seq: &Sequence, page: usize) {
        self.mod_page = Some(page);
        let title = self
            .data
            .mod_pages
            .get(page)
            .map(|p| encode_text(&p.title))
            .unwrap_or_default();
        self.pending_tab_text[1] = Some(title);
        self.enter_config(seq);
        self.create_tab(seq, 1);
    }

    /// [Rewrite] The caller took the mod page's steps: the rows show the
    /// new values.
    pub(super) fn mod_refresh(&mut self, seq: &Sequence) {
        if self.state != State::Config || self.substate != 1 {
            return;
        }
        let Some(rows) = self.shown_mod_page().map(|p| p.rows.clone()) else {
            return;
        };
        if rows == self.mod_seen {
            return;
        }
        if rows.len() != self.choices.len() {
            let cursor = self.config_list.cursor.min(rows.len().saturating_sub(1));
            self.build_config_rows(seq, cursor);
        } else {
            self.config_layout(seq);
        }
        self.config_help(seq);
        self.mod_seen = rows;
    }

    /// The first page index the screen turns through.
    fn first_page(&self) -> usize {
        usize::from(self.settings_pages())
    }

    pub(super) fn page_name(&self) -> Vec<u8> {
        if let Some(d) = &self.data.duel {
            return d.names.get(self.config_page).cloned().unwrap_or_default();
        }
        encode_text(crate::settings::PAGES[self.config_page])
    }

    /// The caller's rows on the current page.
    pub(super) fn duel_rows(&self) -> Option<&[DuelRow]> {
        let d = self.data.duel.as_ref()?;
        Some(d.rows.get(self.config_page).map_or(&[], |r| r.as_slice()))
    }

    /// The caller changed its rows: the Config screen shows the new ones
    /// (rebuilt when their number changed, else laid out again).
    pub(super) fn duel_refresh(&mut self, seq: &Sequence) {
        // The top level's help follows the caller's entry under the cursor.
        if self.data.duel.is_some() && self.state == State::Top && self.substate == 1 {
            let want = &self.data.entries[self.top.cursor].help;
            let changed = self
                .help
                .filter(|&h| self.sprites.alive(h))
                .and_then(|h| self.sprites.get(h).text.as_ref())
                .is_some_and(|t| &t.bytes != want);
            if changed {
                self.show_help(seq, want.clone());
            }
        }
        if self.state != State::Config || self.substate != 1 {
            return;
        }
        // The caller's cursor: its page, then its row.
        let want = self.data.duel.as_mut().and_then(|d| d.cursor.take());
        if let Some((page, _)) = want
            && page != self.config_page
            && page < self.config_pages()
        {
            self.config_page = page;
            let name = self.page_name();
            self.tab_text(1, name);
            self.build_config_rows(seq, want.map_or(0, |(_, r)| r));
            self.config_help(seq);
            self.duel_seen = self
                .duel_rows()
                .map(<[DuelRow]>::to_vec)
                .unwrap_or_default();
            return;
        }
        let name = self.page_name();
        if self.config_pages() > 1 && self.pending_tab_text[1].is_none() {
            let shown = self.tabs[1]
                .as_ref()
                .and_then(|t| self.sprites.get(t.id).text.as_ref())
                .map(|t| t.bytes.clone());
            if shown.is_some_and(|b| b != name) {
                self.tab_text(1, name);
            }
        }
        let Some(rows) = self.duel_rows().map(<[DuelRow]>::to_vec) else {
            return;
        };
        if rows == self.duel_seen && want.is_none() {
            return;
        }
        let cursor = want.map_or(self.config_list.cursor, |(_, r)| r);
        if rows.len() != self.choices.len() {
            self.build_config_rows(seq, cursor.min(rows.len().saturating_sub(1)));
        } else {
            self.config_list.cursor = cursor.min(rows.len().saturating_sub(1));
            self.config_layout(seq);
        }
        self.config_help(seq);
        self.duel_seen = rows;
    }

    /// FUN_140365580 + FUN_140364a10: tab 0, the panel, 8 labels, their
    /// choices and invisible anchor rows. With settings pages, tab 1 names
    /// the page and the Status browser's "Switch" banner marks L2 / R2.
    pub(super) fn enter_config(&mut self, seq: &Sequence) {
        self.state = State::Config;
        self.substate = 0;
        self.create_tab(seq, 0);
        self.config_values = config_values(self.data.config_flags, self.data.game_mode);
        let panel = self.sprites.create(
            seq,
            PRIO_CONFIG_PANEL,
            ART,
            CONFIG_PANEL[0],
            Some(CONFIG_PANEL[1]),
            None,
        );
        self.closers.push((panel, CONFIG_PANEL[2]));
        self.panel = Some(panel);
        self.config_page = if self.mod_page.is_some() {
            0
        } else if self.settings_pages() {
            self.memory
                .config_page
                .clamp(1, crate::settings::PAGES.len() - 1)
        } else if self.data.duel.is_some() {
            self.memory.config_page.min(self.config_pages() - 1)
        } else {
            0
        };
        if self.config_pages() > 1 {
            let name = self.page_name();
            self.tab_text(1, name);
            self.create_tab(seq, 1);
            let banner = self.data.banner.clone();
            self.show_banner(seq, banner);
        }
        let cursor = if self.config_page == 0 && self.data.duel.is_none() && self.mod_page.is_none()
        {
            self.memory.config_row
        } else {
            0
        };
        self.build_config_rows(seq, cursor);
        self.duel_seen = self
            .duel_rows()
            .map(<[DuelRow]>::to_vec)
            .unwrap_or_default();
        self.mod_seen = self
            .shown_mod_page()
            .map(|p| p.rows.clone())
            .unwrap_or_default();
    }

    /// The labels, choices and anchor rows of the current page.
    pub(super) fn build_config_rows(&mut self, seq: &Sequence, cursor: usize) {
        let Some(panel) = self.panel else { return };
        for id in self.config_labels.drain(..) {
            self.sprites.kill(id);
        }
        for id in self.choices.drain(..).flatten() {
            self.sprites.kill(id);
        }
        for &id in &self.config_list.rows {
            self.sprites.kill(id);
        }
        let pitch = seq.groups[CONFIG_LABEL].ui_padding as f32;
        let label_size = seq.groups[CONFIG_LABEL].text_scale as f32;
        let mut rows = Vec::new();
        for i in 0..self.config_row_count() {
            let mut t = Text::new(self.config_view(i).label, label_size);
            t.align = 2;
            t.group_position = false;
            let l = self
                .sprites
                .create(seq, PRIO_PANEL, ART, CONFIG_LABEL, None, Some(t));
            self.child(l, panel);
            self.sprites.get_mut(l).offset = [0., pitch * i as f32];
            self.config_labels.push(l);
            let mut cs = Vec::new();
            for _ in 0..4 {
                let mut t = Text::new(Vec::new(), TEXT_SIZE);
                t.align = 2;
                t.group_position = false;
                let c = self
                    .sprites
                    .create(seq, PRIO_PANEL, ART, BLANK, None, Some(t));
                self.child(c, panel);
                cs.push(c);
            }
            self.choices.push(cs);
            let anchor = self.sprites.create(seq, PRIO_ROW, ART, BLANK, None, None);
            self.sprites.get_mut(anchor).die_with_parent = true;
            rows.push(anchor);
        }
        self.config_list = MenuList::new(rows, cursor);
        self.config_list.page = Some(CONFIG_VISIBLE);
        self.config_scroll = 0;
        self.config_layout(seq);
        self.config_mask();
    }

    pub(super) fn config_row_count(&self) -> usize {
        if let Some(p) = self.shown_mod_page() {
            return p.rows.len();
        }
        if let Some(rows) = self.duel_rows() {
            return rows.len();
        }
        match &self.data.settings {
            Some(s) if self.config_page > 0 => s.rows(self.config_page, &self.data.languages).len(),
            _ => self.data.config.len().min(8),
        }
    }

    /// Row `i` of the current page: label, the choices shown (at most 3;
    /// a longer list shows only the current one, as Game Mode does), the
    /// chosen one and its help.
    pub(super) fn config_view(&self, i: usize) -> ConfigView {
        // A mod's option: its title and the value alone.
        if let Some(p) = self.shown_mod_page() {
            let r = p.rows.get(i).cloned().unwrap_or_default();
            return ConfigView {
                label: encode_text(&r.title),
                shown: vec![encode_text(&r.value)],
                selected: 0,
                help: Some(encode_text(&p.help)),
            };
        }
        if let Some(r) = self.duel_rows().and_then(|rows| rows.get(i)) {
            let (shown, selected) = if r.choices.len() <= 3 {
                (r.choices.clone(), r.selected)
            } else {
                (
                    vec![r.choices.get(r.selected).cloned().unwrap_or_default()],
                    0,
                )
            };
            return ConfigView {
                label: r.label.clone(),
                shown,
                selected,
                help: Some(r.help.clone()),
            };
        }
        if let Some(s) = &self.data.settings
            && self.config_page > 0
        {
            let r = &s.rows(self.config_page, &self.data.languages)[i];
            let (shown, selected) = if r.choices.len() <= 3 {
                (
                    r.choices.iter().map(|c| encode_text(c)).collect(),
                    r.selected,
                )
            } else {
                (vec![encode_text(&r.choices[r.selected])], 0)
            };
            return ConfigView {
                label: encode_text(r.label),
                shown,
                selected,
                help: Some(encode_text(r.help)),
            };
        }
        let row = &self.data.config[i];
        let (shown, selected, v) = if i == 7 {
            let mode = self.data.game_mode.min(3) as usize;
            (
                vec![row.choices.get(mode).cloned().unwrap_or_default()],
                0,
                mode,
            )
        } else {
            let mut shown = row.choices.clone();
            shown.resize(row.choices.len().clamp(1, 3), Vec::new());
            (shown, self.config_values[i], self.config_values[i])
        };
        ConfigView {
            label: row.label.clone(),
            shown,
            selected,
            help: row.help.get(v).cloned(),
        }
    }

    pub(super) fn config_mask(&mut self) {
        let base = (0x73 & !0x10) | 0x3000;
        let sides = if self.data.duel.is_none()
            && self.mod_page.is_none()
            && self.config_page == 0
            && self.config_list.cursor == 7
        {
            0
        } else {
            0xc_0000
        };
        let pages = if self.config_pages() > 1 { 0xc000 } else { 0 };
        // The caller's rows, the Settings screen's and a mod page's also
        // take Decide.
        let decide = if self.data.duel.is_some() || self.settings_pages() || self.mod_page.is_some()
        {
            0x10
        } else {
            0
        };
        self.config_list.mask = base | sides | pages | decide;
    }

    /// FUN_140365a20: each row's choices (selected / unselected looks), the
    /// anchor rows on the selected choice, and the cursor frame.
    pub(super) fn config_layout(&mut self, seq: &Sequence) {
        // [Rewrite] A page longer than the panel scrolls with the cursor.
        let total = self.choices.len();
        let cursor = self.config_list.cursor;
        let mut top = self.config_scroll.min(total.saturating_sub(CONFIG_VISIBLE));
        if cursor < top {
            top = cursor;
        } else if cursor >= top + CONFIG_VISIBLE {
            top = cursor + 1 - CONFIG_VISIBLE;
        }
        self.config_scroll = top;
        let pitch = seq.groups[CONFIG_LABEL].ui_padding as f32;
        for i in 0..total {
            let view = self.config_view(i);
            let shown = (top..top + CONFIG_VISIBLE).contains(&i);
            let line = i as f32 - top as f32;
            if let Some(&l) = self.config_labels.get(i) {
                // A row off the panel draws nothing.
                let group = if shown { CONFIG_LABEL } else { BLANK };
                if self.sprites.get(l).player.group != group {
                    self.sprites.set(seq, l, group, None);
                }
                let s = self.sprites.get_mut(l);
                s.offset = [0., pitch * line];
                if let Some(t) = s.text.as_mut() {
                    t.bytes = if shown {
                        view.label.clone()
                    } else {
                        Vec::new()
                    };
                }
            }
            let n = view.shown.len().clamp(1, 3);
            let pair = CHOICES[n - 1];
            for c in 0..4 {
                let id = self.choices[i][c];
                if c >= n || !shown {
                    self.sprites.set(seq, id, BLANK, None);
                    if let Some(t) = self.sprites.get_mut(id).text.as_mut() {
                        t.bytes.clear();
                    }
                    continue;
                }
                let group = if view.selected == c { pair[0] } else { pair[1] };
                if self.sprites.get(id).player.group != group {
                    self.sprites.set(seq, id, group, None);
                }
                let g = &seq.groups[group];
                let s = self.sprites.get_mut(id);
                s.offset = [g.ui_padding as f32 * c as f32, 26. * line];
                if let Some(t) = s.text.as_mut() {
                    t.bytes = view.shown.get(c).cloned().unwrap_or_default();
                    t.offset = [g.text_position_x as f32, 0.];
                }
            }
            let anchor = self.config_list.rows[i];
            self.sprites.get_mut(anchor).parent = Some(self.choices[i][view.selected.min(n - 1)]);
        }
        self.update_config_frame(seq);
    }

    /// FUN_1403657e0: the cursor frame on the selected choice (substate 1).
    pub(super) fn update_config_frame(&mut self, seq: &Sequence) {
        if self.substate != 1 || self.choices.is_empty() {
            if let Some(f) = self.config_frame.take() {
                self.sprites.kill(f);
            }
            return;
        }
        let row = self.config_list.cursor;
        let view = self.config_view(row);
        let n = view.shown.len().clamp(1, 3);
        let parent = self.choices[row][view.selected.min(n - 1)];
        let group = CHOICES[n - 1][2];
        match self.config_frame {
            Some(f) if self.sprites.alive(f) => {
                if self.sprites.get(f).parent != Some(parent)
                    || self.sprites.get(f).player.group != group
                {
                    self.sprites.set(seq, f, group, None);
                    self.sprites.get_mut(f).parent = Some(parent);
                }
            }
            _ => {
                let f = self.sprites.create(seq, PRIO_BAR, ART, group, None, None);
                self.sprites.get_mut(f).parent = Some(parent);
                self.config_frame = Some(f);
            }
        }
    }

    pub(super) fn config_help(&mut self, seq: &Sequence) {
        if self.choices.is_empty() {
            return;
        }
        if let Some(h) = self.config_view(self.config_list.cursor).help {
            self.show_help(seq, h);
        }
    }

    /// FUN_140364d70; L2 / R2 turn the settings pages.
    pub(super) fn config(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        let (pick, moved) = self.config_list.input(pad);
        if self.substate == 2 && self.pending == Some(State::AbilityChars) {
            // Back to the Abilities character list from a mod page (tab 0
            // stays).
            let panel_dead = self.panel.is_none_or(|p| !self.sprites.alive(p));
            if panel_dead && !self.tab_alive(1) {
                self.pending = None;
                self.mod_page = None;
                self.kill_tab(1);
                self.enter_ability_chars(seq, None);
            } else if pick != Pick::None || moved {
                if let Some(p) = self.panel {
                    self.sprites.kill(p);
                }
                self.kill_tab(1);
            }
            return false;
        }
        if self.substate == 2 {
            let panel_dead = self.panel.is_none_or(|p| !self.sprites.alive(p));
            let banner_dead = self.banner.is_none_or(|b| !self.sprites.alive(b));
            if panel_dead && banner_dead && !self.tab_alive(0) && !self.tab_alive(1) {
                self.banner = None;
                self.return_top(seq);
            } else if pick != Pick::None || moved {
                if let Some(p) = self.panel {
                    self.sprites.kill(p);
                }
                if let Some(b) = self.banner.take() {
                    self.sprites.kill(b);
                }
                self.kill_tab(0);
                self.kill_tab(1);
            }
            return false;
        }
        let panel_idle = self
            .panel
            .is_some_and(|p| self.sprites.get(p).player.group == CONFIG_PANEL[1]);
        if (pick != Pick::None || moved) && !panel_idle {
            if let Some(p) = self.panel {
                self.sprites.set(seq, p, CONFIG_PANEL[1], None);
            }
            for i in 0..2 {
                if let Some(tab) = &self.tabs[i] {
                    let id = tab.id;
                    if self.sprites.alive(id) {
                        self.sprites.set(seq, id, TAB[1], None);
                    }
                }
            }
        }
        let panel_idle = self
            .panel
            .is_some_and(|p| self.sprites.get(p).player.group == CONFIG_PANEL[1]);
        if self.substate == 0 && panel_idle {
            self.substate = 1;
            self.config_help(seq);
            self.update_config_frame(seq);
        }
        // Start in a camp kept open is the caller's (it plays its own sound).
        let callers = matches!(pick, Pick::Start) && self.keep_open();
        if let Some(s) = pick_sound(pick, moved, true).filter(|_| !callers) {
            sounds.push(s);
        }
        if moved {
            self.config_mask();
            self.config_layout(seq);
            self.config_help(seq);
        }
        let picking = self.data.duel.as_ref().is_some_and(|d| d.picking);
        match pick {
            Pick::Row(row) if self.data.duel.is_some() => {
                let page = self.config_page;
                if let Some(d) = self.data.duel.as_mut() {
                    if d.rows
                        .get(page)
                        .and_then(|r| r.get(row))
                        .is_some_and(|r| r.locked)
                    {
                        sounds.pop();
                        sounds.push(SOUND_INVALID);
                    } else {
                        d.decided.push((page, row));
                    }
                }
            }
            Pick::Cancel if picking => {
                if let Some(d) = self.data.duel.as_mut() {
                    d.cancel = true;
                }
            }
            Pick::Next | Pick::Previous if picking => {
                sounds.pop();
                sounds.push(SOUND_INVALID);
            }
            Pick::Row(row) if self.mod_page.is_some() => {
                // Decide steps a mod's option as Right does (a toggle flips).
                if let Some(p) = self.mod_page {
                    self.data.mod_steps.push((p, row, true));
                }
            }
            Pick::Left | Pick::Right if self.mod_page.is_some() => {
                let row = self.config_list.cursor;
                if let Some(p) = self.mod_page {
                    self.data.mod_steps.push((p, row, pick == Pick::Right));
                }
            }
            Pick::Cancel if self.mod_page.is_some() => {
                self.hide_help(seq);
                self.close_tab(seq, 1);
                if let Some(p) = self.panel {
                    self.sprites.close(seq, p, CONFIG_PANEL[2]);
                }
                if let Some(f) = self.config_frame.take() {
                    self.sprites.kill(f);
                }
                self.substate = 2;
                self.pending = Some(State::AbilityChars);
            }
            Pick::Row(row) if self.settings_pages() => {
                if (self.config_page, row) == crate::settings::KEYBOARD_ROW {
                    self.keyboard_request = true;
                } else {
                    // Decide on a setting steps it, as Right does.
                    if let Some(s) = self.data.settings.as_mut() {
                        s.step(self.config_page, row, true, &self.data.languages);
                    }
                    self.config_layout(seq);
                    self.config_help(seq);
                    self.light.retarget();
                }
            }
            Pick::Left | Pick::Right => {
                let row = self.config_list.cursor;
                let page = self.config_page;
                if let Some(d) = self.data.duel.as_mut() {
                    // The caller's row: its step goes back to the caller; a
                    // row this player may not change refuses.
                    if d.rows
                        .get(page)
                        .and_then(|r| r.get(row))
                        .is_some_and(|r| r.locked)
                    {
                        sounds.pop();
                        sounds.push(SOUND_INVALID);
                    } else {
                        d.steps.push((page, row, pick == Pick::Right));
                    }
                } else if self.config_page == 0 {
                    let n = self.data.config[row].choices.len().clamp(1, 3);
                    let v = &mut self.config_values[row];
                    *v = if pick == Pick::Left {
                        (*v + n - 1) % n
                    } else {
                        (*v + 1) % n
                    };
                } else if let Some(s) = self.data.settings.as_mut() {
                    s.step(
                        self.config_page,
                        row,
                        pick == Pick::Right,
                        &self.data.languages,
                    );
                }
                self.config_layout(seq);
                self.config_help(seq);
                self.light.retarget();
            }
            Pick::Next | Pick::Previous => {
                let n = self.config_pages();
                let first = self.first_page();
                let at = self.config_page - first;
                self.config_page = first
                    + if pick == Pick::Next {
                        (at + 1) % n
                    } else {
                        (at + n - 1) % n
                    };
                let name = self.page_name();
                self.tab_text(1, name);
                self.build_config_rows(seq, 0);
                self.config_help(seq);
                self.light.retarget();
            }
            Pick::Start if self.keep_open() => {
                if let Some(d) = self.data.duel.as_mut() {
                    d.start = true;
                }
            }
            Pick::Start => {
                self.save_config();
                self.exit = true;
            }
            Pick::Cancel => {
                self.save_config();
                self.hide_help(seq);
                self.close_tab(seq, 0);
                self.close_tab(seq, 1);
                self.close_banner(seq);
                if let Some(p) = self.panel {
                    self.sprites.close(seq, p, CONFIG_PANEL[2]);
                }
                if let Some(f) = self.config_frame.take() {
                    self.sprites.kill(f);
                }
                self.substate = 2;
                self.pending = Some(State::Top);
            }
            _ => {}
        }
        moved
    }

    /// FUN_140365460: the values back into the save flags; the cursor row
    /// (on the exe's page) and the page are remembered.
    pub(super) fn save_config(&mut self) {
        if self.data.duel.is_some() || self.mod_page.is_some() {
            return;
        }
        self.data.config_flags = config_flags(self.data.config_flags, &self.config_values);
        if self.config_page == 0 {
            self.memory.config_row = self.config_list.cursor;
        } else {
            self.memory.config_page = self.config_page;
        }
    }

    /// The Config values and page into `data` / `memory` now (before the
    /// caller rebuilds the camp).
    pub fn commit_config(&mut self) {
        if self.state == State::Config {
            self.save_config();
        }
    }

    pub fn config_cursor(&self) -> usize {
        self.config_list.cursor
    }

    /// The camp reopened straight on Config, on the remembered page, with
    /// the cursor on `row` (after the caller swapped the text language):
    /// no opening scene and no top level.
    pub fn open_on_config(layout: &Layout, data: Data, memory: Memory, row: usize) -> Self {
        // No tutorial notice opens over it.
        let quiet = Memory {
            notices_seen: u16::MAX,
            ..memory
        };
        let (mut camp, _) = Camp::open(layout, data, quiet);
        camp.memory.notices_seen = memory.notices_seen;
        let seq = &layout.sequences[SEQUENCE];
        camp.layout.set_scene(SCENE_IDLE, None);
        for id in camp.top.rows.clone() {
            camp.sprites.kill(id);
        }
        for id in [camp.frame_sprite, camp.status_block, camp.prompt]
            .into_iter()
            .flatten()
        {
            camp.sprites.kill(id);
        }
        if let Some(h) = camp.help.take() {
            camp.sprites.kill(h);
        }
        // Outside a caller's pages, only the Settings screen's language row
        // reopens the camp this way.
        camp.settings_open = camp.data.settings.is_some();
        let id = if camp.settings_open {
            SETTINGS_ENTRY
        } else {
            7
        };
        let label = camp
            .data
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.label.clone())
            .unwrap_or_default();
        camp.tab_text(0, label);
        camp.enter_config(seq);
        if let Some(p) = camp.panel {
            camp.sprites.set(seq, p, CONFIG_PANEL[1], None);
        }
        for i in 0..2 {
            if let Some(tab) = &camp.tabs[i] {
                let id = tab.id;
                camp.sprites.set(seq, id, TAB[1], None);
            }
        }
        camp.config_list.cursor = row.min(camp.config_list.total.saturating_sub(1));
        camp.config_mask();
        camp.config_layout(seq);
        camp
    }
}
