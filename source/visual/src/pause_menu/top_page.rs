//! The camp menu's top page: its rows and badges, the lights, tabs and help
//! line, and moving between the top level and a page.

use super::*;

impl Camp {
    /// The top page is up and taking input: the PC version lets its Game
    /// Settings overlay open here (FUN_140306790 sets the permission,
    /// FUN_140303260 clears it on any other page, FUN_140304750 at close).
    pub fn top_page_up(&self) -> bool {
        self.state == State::Top
            && self.substate == 1
            && self.pending.is_none()
            && !self.exit
            && !self.closed
            && self.journal.is_none()
    }

    pub(super) fn row_text(&self, bytes: Vec<u8>) -> Text {
        let mut t = Text::new(bytes, TEXT_SIZE);
        t.group_position = false;
        t.keep_rgb = false;
        t
    }

    /// FUN_140306790 + FUN_140306400 + FUN_140367b50: rows, party frame,
    /// status block and settings prompt (also the rebuild on return).
    pub(super) fn build_top(&mut self, seq: &Sequence) {
        let cursor = self
            .data
            .entries
            .iter()
            .position(|e| e.id == self.memory.entry)
            .unwrap_or(0);
        let pitch = seq.groups[TOP_ROWS.appear].text_position_x as f32;
        let mut rows = Vec::new();
        for (i, e) in self.data.entries.clone().iter().enumerate() {
            let idle = if i == cursor {
                TOP_ROWS.selected
            } else {
                TOP_ROWS.idle
            };
            let t = self.row_text(e.label.clone());
            let r = self
                .sprites
                .create(seq, PRIO_ROW, ART, TOP_ROWS.appear, Some(idle), Some(t));
            self.sprites.get_mut(r).offset = [0., pitch * i as f32];
            self.closers.push((r, TOP_ROWS.close));
            rows.push(r);
        }
        // FUN_140306790: a badge on the row of an entry with something
        // new, pulsing (50) until all of it is seen, then dim (49). The
        // Items row asks FUN_14036a8f0(−1) / FUN_14036a7f0(−1).
        let g = &seq.groups[TOP_ROWS.appear];
        let badge_at = [g.light_position_x as f32, g.text_position_y as f32];
        for (i, e) in self.data.entries.clone().iter().enumerate() {
            let Some(all_seen) = self.top_badge(e.id) else {
                continue;
            };
            let b = self.sprites.create(
                seq,
                PRIO_ROW_BADGE,
                ART,
                items::BADGE[all_seen as usize],
                None,
                None,
            );
            self.child(b, rows[i]);
            self.sprites.get_mut(b).offset = badge_at;
        }
        self.top = MenuList::new(rows, cursor);
        let frame = self
            .sprites
            .create(seq, PRIO_FRAME, ART, FRAME[0], Some(FRAME[1]), None);
        self.closers.push((frame, FRAME[2]));
        self.frame_sprite = Some(frame);
        // FUN_1402feb20: the members are added with the frame.
        self.model_time = Some(0.);
        if self.prompt.is_none_or(|p| !self.sprites.alive(p)) {
            let p = self
                .sprites
                .create(seq, PRIO_FRAME, ART, PROMPT[0], Some(PROMPT[1]), None);
            self.closers.push((p, PROMPT[2]));
            self.prompt = Some(p);
        }
        self.status_block = Some(self.build_status_block(seq));
        self.state = State::Top;
        self.substate = 0;
    }

    /// Whether the top entry `id` shows a NEW! badge: `Some(all seen)`.
    pub(super) fn top_badge(&self, id: u8) -> Option<bool> {
        match id {
            0 => {
                let new = self.new_stock_items();
                (!new.is_empty()).then(|| new.iter().all(|i| self.data.items.seen.contains(i)))
            }
            // Customize: any new magic (FUN_14036aa70(−1)).
            2 => self.any_magic_badge(),
            // Abilities: any member's new ability, dim once all are seen.
            1 => {
                let marks: Vec<bool> = self
                    .data
                    .abilities
                    .members
                    .iter()
                    .chain(self.data.abilities.forms.iter().map(|f| &f.own))
                    .filter_map(abilities::MemberAbilities::any_badge)
                    .collect();
                (!marks.is_empty()).then(|| marks.iter().all(|&s| s))
            }
            // Status: any new form or summon (FUN_14036aba0(-1)).
            4 => (self.data.status_new != 0)
                .then_some(self.data.status_new & !self.data.status_seen == 0),
            // Jiminy's Journal: always the pulsing badge.
            5 => self.data.journal_new.then_some(false),
            _ => None,
        }
    }

    pub(super) fn rows_of(&self, state: State) -> (&MenuList, RowGroupsFor) {
        let ui = &self.item_ui;
        match state {
            State::Top => (&self.top, RowGroupsFor::Top),
            State::Items => (&ui.list, RowGroupsFor::Top),
            State::Stock => (&ui.grid.list, RowGroupsFor::Fixed(items::STOCK_ROWS)),
            State::ItemCommand => (&ui.commands, RowGroupsFor::Fixed(items::COMMAND_ROWS)),
            State::UseTarget => (&ui.targets, RowGroupsFor::Fixed(items::COMMAND_ROWS)),
            State::NoEffect | State::ThrowAway => {
                (&ui.choices, RowGroupsFor::Fixed(items::CHOICE_ROWS))
            }
            State::AbilityChars => (&self.ability_ui.chars, RowGroupsFor::AbilityChars),
            State::AbilityList => (&self.ability_ui.list.list, RowGroupsFor::None),
            State::AbilityPopup(_) => (&self.ability_ui.popup, RowGroupsFor::None),
            State::Party => (&self.party_ui.cards, RowGroupsFor::None),
            State::PartySwap => (&self.party_ui.swap, RowGroupsFor::None),
            State::PartyNotice => (&ui.choices, RowGroupsFor::Fixed(items::CHOICE_ROWS)),
            State::CustomizeChars => (&self.custom_ui.chars, RowGroupsFor::Top),
            State::CustomizeList => (&self.custom_ui.list.list, RowGroupsFor::None),
            State::CustomizePopup(_) => (&self.custom_ui.popup.list, RowGroupsFor::None),
            State::CustomizeConfirm | State::EquipReload | State::EquipApBox => {
                (&ui.choices, RowGroupsFor::Fixed(items::CHOICE_ROWS))
            }
            State::Equip => (&self.equip_ui.list.list, RowGroupsFor::None),
            State::EquipPick(_) => (&self.equip_ui.pick.list, RowGroupsFor::None),
            State::StatusList => (&self.status_list, RowGroupsFor::Status),
            State::StatusBrowse => (&self.columns[self.column], RowGroupsFor::None),
            State::Config => (&self.config_list, RowGroupsFor::None),
            State::Notice => (&self.top, RowGroupsFor::None),
        }
    }

    pub(super) fn groups_for(&self, kind: RowGroupsFor, row: usize) -> Option<RowGroups> {
        match kind {
            RowGroupsFor::Top => Some(TOP_ROWS),
            RowGroupsFor::Status => {
                let bit = self.data.status[self.status_rows[row]].bit;
                Some(if bit == 0 || bit > 6 {
                    TOP_ROWS
                } else {
                    FORM_ROWS
                })
            }
            RowGroupsFor::AbilityChars => Some(self.ability_row_groups(row)),
            RowGroupsFor::Fixed(g) => Some(g),
            RowGroupsFor::None => None,
        }
    }

    /// FUN_140303cd0: the glove and LightCur follow the active list; on a
    /// cursor move the rows restart idle and the cursor row its selected
    /// group.
    pub(super) fn driver(&mut self, seq: &Sequence, moved: bool) {
        let state = self.state;
        let (list, kind) = self.rows_of(state);
        let rows = list.rows.clone();
        let cursor = list.cursor;
        let live = rows.iter().any(|&r| self.sprites.alive(r));
        // DAT_140beec22: an empty stock list has no pointer.
        if self.substate == 1 && live && self.item_ui.no_pointer {
            if let Some(g) = self.glove.take() {
                self.sprites.kill(g);
            }
            self.light.kill(&mut self.sprites);
        } else if self.substate == 1 && live {
            if moved {
                for (i, &r) in rows.iter().enumerate() {
                    if let Some(g) = self.groups_for(kind, i) {
                        let group = if i == cursor { g.selected } else { g.idle };
                        self.sprites.set(seq, r, group, None);
                    }
                }
                self.light.retarget();
            }
            let row = rows[cursor];
            // States of list 0x1405baf20 (the stock list here) use G22.
            let group = if matches!(
                state,
                State::Stock
                    | State::AbilityPopup(_)
                    | State::CustomizePopup(_)
                    | State::EquipPick(_)
            ) {
                22
            } else {
                GLOVE
            };
            match self.glove {
                Some(g) if self.sprites.alive(g) => self.sprites.get_mut(g).parent = Some(row),
                _ => {
                    let g = self.sprites.create(seq, PRIO_LIGHT, ART, group, None, None);
                    self.sprites.get_mut(g).parent = Some(row);
                    self.glove = Some(g);
                }
            }
            if self.light.id.is_none_or(|l| !self.sprites.alive(l)) {
                let l = self
                    .sprites
                    .create(seq, PRIO_LIGHT, ART, LIGHT[0], Some(LIGHT[1]), None);
                self.light = LightCur::new(l);
            }
        } else if self.substate == 2 {
            if let Some(g) = self.glove.take() {
                self.sprites.kill(g);
            }
            if let Some(l) = self.light.id
                && self.sprites.alive(l)
                && self.sprites.get(l).player.group != LIGHT[2]
            {
                self.sprites.close(seq, l, LIGHT[2]);
            }
        }
    }

    /// The LightCur on the active row (0x24: on its selected choice) and
    /// each tab's orb on its tab, after the sprite update.
    pub(super) fn place_lights(&mut self, seq: &Sequence) {
        let target_of = |sp: &Sprites, id: Id| {
            let c = sp.context(id);
            let g = &seq.groups[sp.get(id).player.group];
            [
                c[0] + g.light_position_x as f32,
                c[1] + g.text_position_y as f32,
            ]
        };
        if self.light.id.is_some_and(|l| self.sprites.alive(l)) {
            let (list, _) = self.rows_of(self.state);
            if let Some(&row) = list.rows.get(list.cursor) {
                let anchor = if self.state == State::Config {
                    self.sprites.get(row).parent.unwrap_or(row)
                } else {
                    row
                };
                if self.sprites.alive(anchor) {
                    let t = target_of(&self.sprites, anchor);
                    self.light.place(&mut self.sprites, t);
                }
            }
        }
        for tab in self.tabs.iter_mut().flatten() {
            if self.sprites.alive(tab.id) {
                let t = target_of(&self.sprites, tab.id);
                tab.light.place(&mut self.sprites, t);
            }
        }
    }

    /// FUN_1403037d0.
    pub(super) fn top_level(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        let prev = self.top.cursor;
        let (pick, moved) = self.top.input(pad);
        if self.substate == 2 {
            self.wait_top(seq, pick, moved);
            return false;
        }
        let row0 = self
            .top
            .rows
            .first()
            .map(|&r| self.sprites.get(r).player.group);
        if (pick != Pick::None || moved) && row0 == Some(TOP_ROWS.appear) {
            // FUN_1402f81a0: the rows skip their intros.
            for (i, &r) in self.top.rows.clone().iter().enumerate() {
                let g = if i == prev {
                    TOP_ROWS.selected
                } else {
                    TOP_ROWS.idle
                };
                self.sprites.set(seq, r, g, None);
            }
        }
        let row0 = self
            .top
            .rows
            .first()
            .map(|&r| self.sprites.get(r).player.group);
        if self.substate == 0
            && matches!(row0, Some(g) if g == TOP_ROWS.idle || g == TOP_ROWS.selected)
        {
            let help = self.data.entries[self.top.cursor].help.clone();
            self.show_help(seq, help);
            self.substate = 1;
        }
        // Start in a camp kept open is the caller's (it plays its own sound).
        let callers = matches!(pick, Pick::Start) && self.keep_open();
        if let Some(s) = pick_sound(pick, moved, true).filter(|_| !callers) {
            sounds.push(s);
        }
        if moved && self.substate == 1 {
            let help = self.data.entries[self.top.cursor].help.clone();
            self.show_help(seq, help);
        }
        match pick {
            Pick::Start if self.keep_open() => {
                if let Some(d) = self.data.duel.as_mut() {
                    d.start = true;
                }
            }
            Pick::Cancel if self.keep_open() => {
                if let Some(d) = self.data.duel.as_mut() {
                    d.cancel = true;
                }
            }
            Pick::Cancel | Pick::Start => {
                self.memory.entry = self.data.entries[self.top.cursor].id;
                self.exit = true;
            }
            Pick::Row(i) if self.data.entries[i].id >= CALLER_ENTRY => {
                // The caller's choice goes back to it; the camp stays.
                let id = self.data.entries[i].id;
                match self.data.duel.as_mut() {
                    Some(d) => d.picked = Some(id),
                    None => self.mod_pick = Some(id),
                }
            }
            Pick::Row(i) => {
                let entry = self.data.entries[i].clone();
                self.memory.entry = entry.id;
                let pending = match entry.id {
                    0 => Some(State::Items),
                    1 => Some(State::AbilityChars),
                    2 => Some(State::CustomizeChars),
                    3 => Some(State::Party),
                    4 => Some(State::StatusList),
                    7 => Some(State::Config),
                    SETTINGS_ENTRY => Some(State::Config),
                    _ => None,
                };
                // The Settings entry opens the Config screen on the
                // settings pages.
                self.settings_open = entry.id == SETTINGS_ENTRY;
                if let Some(p) = pending {
                    self.leave_top(seq, p, entry.label);
                } else if matches!(entry.id, 5 | 6) {
                    // The curtain comes down while the camp closes.
                    self.journal = Some(entry.id - 4);
                    self.exit = true;
                }
            }
            _ => {}
        }
        moved
    }

    /// The same-frame hand-over (camp-04 §1.1).
    pub(super) fn leave_top(&mut self, seq: &Sequence, pending: State, label: Vec<u8>) {
        self.pending = Some(pending);
        self.tab_text(0, label);
        for &r in &self.top.rows.clone() {
            self.sprites.close(seq, r, TOP_ROWS.close);
        }
        self.hide_help(seq);
        if let Some(f) = self.frame_sprite {
            self.sprites.close(seq, f, FRAME[2]);
        }
        if let Some(s) = self.status_block {
            self.sprites.close(seq, s, STATUS[2]);
        }
        if let Some(p) = self.prompt {
            self.sprites.close(seq, p, PROMPT[2]);
        }
        self.substate = 2;
    }

    /// Substate 2: commit once rows and the status block are gone; any
    /// press kills them at once.
    pub(super) fn wait_top(&mut self, seq: &Sequence, pick: Pick, moved: bool) {
        let rows_dead = self.top.rows.iter().all(|&r| !self.sprites.alive(r));
        let block_dead = self.status_block.is_none_or(|s| !self.sprites.alive(s));
        if rows_dead && block_dead {
            match self.pending.take() {
                Some(State::Items) => self.enter_items(seq, None),
                Some(State::AbilityChars) => self.enter_ability_chars(seq, None),
                Some(State::Party) => self.enter_party(seq),
                Some(State::CustomizeChars) => self.enter_customize_chars(seq),
                Some(State::StatusList) => self.enter_status(seq),
                Some(State::Config) => self.enter_config(seq),
                _ => {}
            }
        } else if pick != Pick::None || moved {
            for &r in &self.top.rows {
                self.sprites.kill(r);
            }
            if let Some(s) = self.status_block {
                self.sprites.kill(s);
            }
        }
    }

    /// FUN_140324480: a tab's text (created by the screen's entry).
    pub(super) fn tab_text(&mut self, i: usize, bytes: Vec<u8>) {
        if let Some(tab) = &self.tabs[i]
            && let Some(t) = self.sprites.get_mut(tab.id).text.as_mut()
        {
            t.bytes = bytes;
            return;
        }
        self.pending_tab_text[i] = Some(bytes);
    }

    /// FUN_140323c60: tab `i` (G75 → 76) at (120·i, 0) with its orb.
    pub(super) fn create_tab(&mut self, seq: &Sequence, i: usize) {
        if self.tabs[i]
            .as_ref()
            .is_some_and(|t| self.sprites.alive(t.id))
        {
            return;
        }
        let bytes = self.pending_tab_text[i].take().unwrap_or_default();
        let mut t = Text::new(bytes, TEXT_SIZE);
        t.group_position = false;
        let id = self
            .sprites
            .create(seq, PRIO_ROW, ART, TAB[0], Some(TAB[1]), Some(t));
        self.sprites.get_mut(id).offset =
            [seq.groups[TAB[0]].text_position_x as f32 * i as f32, 0.];
        self.closers.push((id, TAB[2]));
        let l = self
            .sprites
            .create(seq, PRIO_BAR, ART, LIGHT[0], Some(LIGHT[1]), None);
        self.tabs[i] = Some(Tab {
            id,
            light: LightCur::new(l),
        });
    }

    pub(super) fn close_tab(&mut self, seq: &Sequence, i: usize) {
        if let Some(tab) = &self.tabs[i]
            && self.sprites.alive(tab.id)
        {
            let id = tab.id;
            self.sprites.close(seq, id, TAB[2]);
        }
    }

    pub(super) fn kill_tab(&mut self, i: usize) {
        if let Some(tab) = self.tabs[i].take() {
            self.sprites.kill(tab.id);
            if let Some(l) = tab.light.id {
                self.sprites.kill(l);
            }
        }
    }

    pub(super) fn tab_alive(&self, i: usize) -> bool {
        self.tabs[i]
            .as_ref()
            .is_some_and(|t| self.sprites.alive(t.id))
    }

    /// FUN_1402fa1d0: a live help text only swaps its text (no re-fade
    /// while in G116; a fading one restarts G116); otherwise it is created
    /// on the layout element with that element's (LightPositionX,
    /// TextPositionY).
    pub(super) fn show_help(&mut self, seq: &Sequence, bytes: Vec<u8>) {
        if let Some(h) = self.help
            && self.sprites.alive(h)
        {
            if let Some(t) = self.sprites.get_mut(h).text.as_mut() {
                t.bytes = bytes;
            }
            if self.sprites.get(h).player.group != HELP_IN {
                self.sprites.set(seq, h, HELP_IN, None);
            }
            return;
        }
        let size = seq.groups[HELP_IN].text_scale as f32;
        let mut t = Text::new(bytes, size);
        t.keep_rgb = false;
        let h = self
            .sprites
            .create(seq, PRIO_ROW, ART, HELP_IN, None, Some(t));
        let g = &seq.groups[HELP_PARENTS[1]];
        self.help_offset = [g.light_position_x as f32, g.text_position_y as f32];
        self.help = Some(h);
    }

    /// FUN_1402fa510: the help fades out (G117) and goes.
    pub(super) fn hide_help(&mut self, seq: &Sequence) {
        if let Some(h) = self.help
            && self.sprites.alive(h)
        {
            self.sprites.close(seq, h, HELP_OUT);
        }
    }

    /// The help's parent is the layout element of the current scene: its
    /// context, with its alpha as the colour multiplier (0x200|0x400).
    pub(super) fn place_help(&mut self, layout: &Layout) {
        let Some(h) = self.help else { return };
        if self.layout.dead || !self.sprites.alive(h) {
            return;
        }
        let m = Modifiers::default();
        for (prop, player, origin) in self.layout.player.visible(layout, [0, 0]) {
            if HELP_PARENTS.contains(&prop.group) {
                let seq = &layout.sequences[prop.sequence];
                let c = seq.child_context(player, &m).unwrap_or([0.; 2]);
                let a = seq.context_color(player, &m).map_or(1., |c| c[3]);
                let s = self.sprites.get_mut(h);
                s.base = [origin[0] + c[0], origin[1] + c[1]];
                s.offset = self.help_offset;
                s.multiplier = [1., 1., 1., a];
                return;
            }
        }
    }

    /// Back to the top level (camp-04 §1.3): the rebuild plays no sound.
    pub(super) fn return_top(&mut self, seq: &Sequence) {
        self.kill_tab(0);
        self.kill_tab(1);
        self.kill_tab(2);
        self.build_top(seq);
    }

    /// The Config row under the cursor (for `open_on_config`).
    /// The top-level entry under the cursor (its id).
    pub fn top_entry(&self) -> Option<u8> {
        self.data.entries.get(self.top.cursor).map(|e| e.id)
    }
}

/// A D-pad direction, for [`TouchList`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

fn dir_of(bit: u64) -> Dir {
    match bit {
        bits::DOWN => Dir::Down,
        bits::LEFT => Dir::Left,
        bits::RIGHT => Dir::Right,
        _ => Dir::Up,
    }
}

/// The active list as touch sees it (`main::test_room::camp_menu`).
#[derive(Clone, Debug)]
pub struct TouchList {
    /// Each usable row's anchor in layout space (where the LightCur sits on
    /// it), None while it is scrolled away.
    pub anchors: Vec<Option<[f32; 2]>>,
    pub cursor: usize,
    /// The presses that step the cursor back and forward.
    pub prev: Dir,
    pub next: Dir,
    /// A Config or Settings list, whose rows change with Left and Right.
    pub config: bool,
}

impl Camp {
    /// The list taking input now, for touch; None while the menu opens,
    /// leaves or changes page.
    pub fn touch_list(&self, layout: &Layout) -> Option<TouchList> {
        if self.substate != 1
            || self.pending.is_some()
            || self.exit
            || self.closed
            || self.journal.is_some()
        {
            return None;
        }
        let seq = &layout.sequences[SEQUENCE];
        let (list, _) = self.rows_of(self.state);
        let config = self.state == State::Config;
        // Config and Settings rows scrolled out of the panel keep their
        // sprites; they are not on screen.
        let shown = |i: usize| {
            !config || (self.config_scroll..self.config_scroll + CONFIG_VISIBLE).contains(&i)
        };
        let anchors = list
            .rows
            .iter()
            .take(list.total)
            .enumerate()
            .map(|(i, &r)| {
                let anchor = if config {
                    self.sprites.get(r).parent.unwrap_or(r)
                } else {
                    r
                };
                (shown(i) && self.sprites.alive(anchor)).then(|| {
                    let c = self.sprites.context(anchor);
                    let g = &seq.groups[self.sprites.get(anchor).player.group];
                    [
                        c[0] + g.light_position_x as f32,
                        c[1] + g.text_position_y as f32,
                    ]
                })
            })
            .collect();
        let (prev, next) = list.keys.unwrap_or((bits::UP, bits::DOWN));
        Some(TouchList {
            anchors,
            cursor: list.cursor,
            prev: dir_of(prev),
            next: dir_of(next),
            config,
        })
    }
}
