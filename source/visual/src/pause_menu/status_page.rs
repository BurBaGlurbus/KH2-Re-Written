//! The Status page: the status block, its panel and list, the intros, and
//! browsing members.

use super::*;

impl Camp {
    pub(super) fn build_status_block(&mut self, seq: &Sequence) -> Id {
        let n = self.data.panels.members.len();
        let pitch = seq.groups[STATUS[0]].text_position_x as f32;
        self.status_block_with(seq, STATUS, n, |i| [pitch * (n - i) as f32, 0.])
    }

    /// FUN_140367b50 with the value mode 0 (LV/HP/MP): the container in
    /// `groups` (appear, idle, close) and the first `count` members at
    /// `place(i)`.
    pub(super) fn status_block_with(
        &mut self,
        seq: &Sequence,
        groups: [usize; 3],
        count: usize,
        place: impl Fn(usize) -> [f32; 2],
    ) -> Id {
        let sp = &mut self.sprites;
        let status = sp.create(seq, PRIO_PANEL, ART, groups[0], Some(groups[1]), None);
        self.closers.push((status, groups[2]));
        let mut panels = self.data.panels.clone();
        panels.members.truncate(count);
        let sub_size = seq.groups[SUB_ANCHOR].text_scale as f32;
        let row_pitch = seq.groups[SUB_ANCHOR].ui_padding as f32;
        let value_x = seq.groups[SUB_ANCHOR].light_position_x as f32;
        let child = |sp: &mut Sprites, id: Id, parent: Id| {
            sp.attach(id, parent);
            sp.get_mut(id).die_with_parent = true;
        };
        for (i, m) in panels.members.iter().enumerate() {
            let mut name = Text::new(m.name.clone(), TEXT_SIZE);
            name.align = 2;
            name.group_position = false;
            let block = sp.create(seq, PRIO_ROW, ART, BLOCK, None, Some(name));
            child(sp, block, status);
            sp.get_mut(block).offset = place(i);
            let sub = sp.create(seq, PRIO_ROW, ART, SUB_ANCHOR, None, None);
            child(sp, sub, block);
            let values = [
                format!("{}", m.level),
                format!("{}/{}", m.hp, m.max_hp),
                format!("{}/{}", m.mp, m.max_mp),
            ];
            for k in 0..3 {
                let y = row_pitch * k as f32;
                let text = |bytes: Vec<u8>, align: u8| {
                    let mut t = Text::new(bytes, sub_size);
                    t.align = align;
                    t.group_position = false;
                    t.keep_rgb = false;
                    t
                };
                let label = sp.create(
                    seq,
                    PRIO_ROW,
                    ART,
                    STYLES[k],
                    None,
                    Some(text(panels.labels[k].clone(), 0)),
                );
                child(sp, label, sub);
                sp.get_mut(label).offset = [0., y];
                let value = sp.create(
                    seq,
                    PRIO_ROW,
                    ART,
                    STYLES[k],
                    None,
                    Some(text(encode_number(&values[k]), 1)),
                );
                child(sp, value, sub);
                sp.get_mut(value).offset = [value_x, y];
                if k > 0 {
                    let f = sp.create(seq, PRIO_ROW, ART, GAUGE_FRAME, None, None);
                    child(sp, f, sub);
                    sp.get_mut(f).offset = [0., y];
                    let (now, max) = if k == 1 {
                        (m.hp, m.max_hp)
                    } else {
                        (m.mp, m.max_mp)
                    };
                    let bar = sp.create(seq, PRIO_BAR, ART, GAUGE_BARS[k - 1], None, None);
                    child(sp, bar, sub);
                    let s = sp.get_mut(bar);
                    s.offset = [0., y];
                    s.scale = [now as f32 / max.max(1) as f32, 1.];
                }
            }
        }
        status
    }

    /// FUN_140353020: tab 0, the character list and the stat panel.
    pub(super) fn enter_status(&mut self, seq: &Sequence) {
        self.state = State::StatusList;
        self.substate = 0;
        self.create_tab(seq, 0);
        let pitch = seq.groups[TOP_ROWS.appear].text_position_x as f32;
        let cursor = self
            .data
            .status
            .iter()
            .position(|e| e.bit == self.memory.status_bit)
            .unwrap_or(0);
        let mut rows = Vec::new();
        self.status_badges.clear();
        for (i, e) in self.data.status.clone().iter().enumerate() {
            let g = if e.bit == 0 || e.bit > 6 {
                TOP_ROWS
            } else {
                FORM_ROWS
            };
            let queued = if i == cursor { g.selected } else { g.idle };
            let t = self.row_text(e.label.clone());
            let r = self
                .sprites
                .create(seq, PRIO_STATUS_ROW, ART, g.appear, Some(queued), Some(t));
            self.sprites.get_mut(r).offset = [0., pitch * i as f32];
            self.closers.push((r, g.close));
            // FUN_140353020: the badge at the row group's (100, 0).
            let group = self
                .status_badge(e.bit)
                .map_or(BLANK, |seen| items::BADGE[seen as usize]);
            let b = self
                .sprites
                .create(seq, PRIO_STATUS_BADGE, ART, group, None, None);
            self.child(b, r);
            self.sprites.get_mut(b).offset = [
                seq.groups[g.idle].light_position_x as f32,
                seq.groups[g.idle].text_position_y as f32,
            ];
            self.status_badges.push(b);
            rows.push(r);
        }
        self.status_rows = (0..self.data.status.len()).collect();
        self.status_list = MenuList::new(rows, cursor);
        self.status_seen(seq);
        let panel = self.sprites.create(
            seq,
            PRIO_STATUS_PANEL,
            ART,
            STATUS_PANEL[0],
            Some(STATUS_PANEL[1]),
            None,
        );
        self.closers.push((panel, STATUS_PANEL[2]));
        self.panel = Some(panel);
        self.labels.clear();
        self.values.clear();
        let g = &seq.groups[STATUS_LABEL];
        let value_offset = [g.light_position_x as f32, g.text_position_y as f32];
        for _ in 0..20 {
            let mut t = self.row_text(Vec::new());
            t.size = TEXT_SIZE;
            let l = self
                .sprites
                .create(seq, PRIO_STATUS_LABEL, ART, BLANK, None, Some(t));
            self.child(l, panel);
            let mut vt = Text::new(Vec::new(), TEXT_SIZE);
            vt.align = 1;
            vt.group_position = false;
            vt.keep_rgb = false;
            let v = self
                .sprites
                .create(seq, PRIO_STATUS_ROW, ART, VALUE, None, Some(vt));
            self.child(v, l);
            self.sprites.get_mut(v).offset = value_offset;
            self.labels.push(l);
            self.values.push(v);
        }
        self.layout_status_panel(seq);
        let help = self.data.status[cursor].help.clone();
        self.show_help(seq, help);
    }

    /// A form or Summon row's NEW! badge: `Some(all seen)`.
    pub(super) fn status_badge(&self, bit: u8) -> Option<bool> {
        let (new, seen) = (self.data.status_new, self.data.status_seen);
        match bit {
            1..=5 => {
                let m = 1 << (bit - 1);
                (new & m != 0).then_some(seen & m != 0)
            }
            6 => (new & 0x1e0 != 0).then_some(new & 0x1e0 & !seen == 0),
            _ => None,
        }
    }

    /// FUN_140353f10 in 0x17: the cursor resting on a form sees it.
    pub(super) fn status_seen(&mut self, seq: &Sequence) {
        let i = self.status_list.cursor;
        let bit = self.data.status[self.status_rows[i]].bit;
        if !(1..=5).contains(&bit) || self.data.status_new >> (bit - 1) & 1 == 0 {
            return;
        }
        self.data.status_seen |= 1 << (bit - 1);
        if let Some(&b) = self.status_badges.get(i) {
            self.sprites.set(seq, b, items::BADGE[1], None);
        }
    }

    /// FUN_1403540b0: labels and values of the cursor character, compacted
    /// per column at (170·col, 24·rank).
    pub(super) fn layout_status_panel(&mut self, seq: &Sequence) {
        let entry = self.data.status[self.status_rows[self.status_list.cursor]].clone();
        let mut rank = [0usize; 2];
        for k in 0..20 {
            let (l, v) = (self.labels[k], self.values[k]);
            match entry.stats.get(k).cloned().flatten() {
                Some(stat) => {
                    let col = k / 10;
                    let group = STAT_STYLES[stat.style.min(4)].0;
                    let gg = &seq.groups[group];
                    let offset = [
                        gg.text_position_x as f32 * col as f32,
                        gg.ui_padding as f32 * rank[col] as f32,
                    ];
                    rank[col] += 1;
                    self.sprites.set(seq, l, group, None);
                    let s = self.sprites.get_mut(l);
                    s.offset = offset;
                    if let Some(t) = s.text.as_mut() {
                        t.bytes = stat.label;
                    }
                    if let Some(t) = self.sprites.get_mut(v).text.as_mut() {
                        t.bytes = stat.value;
                    }
                }
                None => {
                    self.sprites.set(seq, l, BLANK, None);
                    if let Some(t) = self.sprites.get_mut(l).text.as_mut() {
                        t.bytes.clear();
                    }
                    if let Some(t) = self.sprites.get_mut(v).text.as_mut() {
                        t.bytes.clear();
                    }
                }
            }
        }
    }

    /// FUN_140351db0.
    pub(super) fn status_list(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        let (pick, moved) = self.status_list.input(pad);
        if self.substate == 2 {
            let panel_dead = self.panel.is_none_or(|p| !self.sprites.alive(p));
            let rows_dead = self
                .status_list
                .rows
                .iter()
                .all(|&r| !self.sprites.alive(r));
            let tab_ok = self.pending != Some(State::Top) || !self.tab_alive(0);
            if panel_dead && rows_dead && tab_ok {
                match self.pending.take() {
                    Some(State::StatusBrowse) => self.enter_browse(seq),
                    _ => self.return_top(seq),
                }
            } else if pick != Pick::None || moved {
                if let Some(p) = self.panel {
                    self.sprites.kill(p);
                }
                for &r in &self.status_list.rows {
                    self.sprites.kill(r);
                }
                if self.pending == Some(State::Top) {
                    self.kill_tab(0);
                }
            }
            return false;
        }
        let row0 = self
            .status_list
            .rows
            .first()
            .map(|&r| self.sprites.get(r).player.group);
        let panel_idle = self
            .panel
            .is_some_and(|p| self.sprites.get(p).player.group == STATUS_PANEL[1]);
        let row0_idle = row0.is_some_and(|g| matches!(g, 134 | 132 | 130 | 128));
        if (pick != Pick::None || moved) && !(row0_idle && panel_idle) {
            self.skip_status_intros(seq);
        }
        let row0 = self
            .status_list
            .rows
            .first()
            .map(|&r| self.sprites.get(r).player.group);
        let panel_idle = self
            .panel
            .is_some_and(|p| self.sprites.get(p).player.group == STATUS_PANEL[1]);
        if self.substate == 0
            && row0.is_some_and(|g| matches!(g, 134 | 132 | 130 | 128))
            && panel_idle
        {
            self.substate = 1;
        }
        if let Some(s) = pick_sound(pick, moved, true) {
            sounds.push(s);
        }
        let cursor_entry = self.status_rows[self.status_list.cursor];
        if moved && self.substate == 1 {
            self.layout_status_panel(seq);
            let help = self.data.status[cursor_entry].help.clone();
            self.show_help(seq, help);
            self.status_seen(seq);
        }
        match pick {
            Pick::Start => {
                self.memory.status_bit = self.data.status[cursor_entry].bit;
                self.exit = true;
            }
            Pick::Cancel => {
                self.hide_help(seq);
                self.close_tab(seq, 0);
                self.close_status_list(seq);
                self.memory.status_bit = self.data.status[cursor_entry].bit;
                self.pending = Some(State::Top);
                self.substate = 2;
            }
            Pick::Row(_) => {
                self.hide_help(seq);
                self.close_status_list(seq);
                let label = self.data.status[cursor_entry].label.clone();
                self.pending_tab_text[1] = Some(label);
                self.memory.status_bit = self.data.status[cursor_entry].bit;
                self.pending = Some(State::StatusBrowse);
                self.substate = 2;
            }
            _ => {}
        }
        moved
    }

    pub(super) fn skip_status_intros(&mut self, seq: &Sequence) {
        let cursor = self.status_list.cursor;
        for (i, &r) in self.status_list.rows.clone().iter().enumerate() {
            if let Some(g) = self.groups_for(RowGroupsFor::Status, i) {
                let group = if i == cursor { g.selected } else { g.idle };
                if self.sprites.get(r).player.group == g.appear {
                    self.sprites.set(seq, r, group, None);
                }
            }
        }
        if let Some(p) = self.panel {
            self.sprites.set(seq, p, STATUS_PANEL[1], None);
        }
        for i in 0..self.tabs.len() {
            if let Some(tab) = &self.tabs[i]
                && self.sprites.alive(tab.id)
            {
                let id = tab.id;
                self.sprites.set(seq, id, TAB[1], None);
            }
        }
    }

    pub(super) fn close_status_list(&mut self, seq: &Sequence) {
        if let Some(p) = self.panel {
            self.sprites.close(seq, p, STATUS_PANEL[2]);
        }
        for (i, &r) in self.status_list.rows.clone().iter().enumerate() {
            if let Some(g) = self.groups_for(RowGroupsFor::Status, i) {
                self.sprites.close(seq, r, g.close);
            }
        }
    }

    /// FUN_140352be0 + FUN_140353800: tab 1, the stat browser panel, two
    /// columns of rows with their values, and the "Switch" banner.
    pub(super) fn enter_browse(&mut self, seq: &Sequence) {
        self.state = State::StatusBrowse;
        self.substate = 0;
        self.create_tab(seq, 1);
        let entry = self.data.status[self.status_rows[self.status_list.cursor]].clone();
        let panel = self.sprites.create(
            seq,
            PRIO_PANEL,
            ART,
            BROWSE_PANEL[0],
            Some(BROWSE_PANEL[1]),
            None,
        );
        self.closers.push((panel, BROWSE_PANEL[2]));
        self.panel = Some(panel);
        let g = &seq.groups[BROWSE_ROW];
        let value_offset = [g.light_position_x as f32, g.text_position_y as f32];
        self.values.clear();
        for c in 0..2 {
            let mut rows = Vec::new();
            for _ in 0..10 {
                let t = self.row_text(Vec::new());
                let r = self
                    .sprites
                    .create(seq, PRIO_ROW, ART, BLANK, None, Some(t));
                self.child(r, panel);
                rows.push(r);
            }
            self.columns[c] = MenuList::new(rows, 0);
            self.columns[c].total = 0;
            self.columns[c].mask = (0x73 & !0x10) | 0xc_c000 | 0x3000;
            self.columns[c].page = Some(10);
        }
        for col in 0..2 {
            let mut j = 0;
            for k in col * 10..col * 10 + 10 {
                let Some(stat) = entry.stats.get(k).cloned().flatten() else {
                    continue;
                };
                let row = self.columns[col].rows[j];
                let group = STAT_STYLES[stat.style.min(4)].1;
                let gg = &seq.groups[group];
                let offset = [
                    gg.text_position_x as f32 * col as f32,
                    gg.ui_padding as f32 * j as f32,
                ];
                self.sprites.set(seq, row, group, None);
                let s = self.sprites.get_mut(row);
                s.offset = offset;
                if let Some(t) = s.text.as_mut() {
                    t.bytes = stat.label.clone();
                }
                let mut vt = Text::new(stat.value.clone(), TEXT_SIZE);
                vt.align = 1;
                vt.group_position = false;
                vt.keep_rgb = false;
                let v = self
                    .sprites
                    .create(seq, PRIO_BAR, ART, VALUE, None, Some(vt));
                self.child(v, row);
                self.sprites.get_mut(v).offset = value_offset;
                self.values.push(v);
                j += 1;
            }
            self.columns[col].total = j;
        }
        self.column = 0;
        if self.banner.is_none_or(|b| !self.sprites.alive(b)) {
            let mut t = Text::new(self.data.banner.clone(), TEXT_SIZE);
            t.align = 1;
            t.group_position = false;
            let b = self
                .sprites
                .create(seq, PRIO_ROW, ART, BANNER[0], Some(BANNER[1]), Some(t));
            self.closers.push((b, BANNER[2]));
            self.banner = Some(b);
        }
        self.browse_help(seq);
    }

    /// FUN_140353c40 for 0x18: the help line of the stat under the cursor.
    pub(super) fn browse_help(&mut self, seq: &Sequence) {
        let entry = &self.data.status[self.status_rows[self.status_list.cursor]];
        let col = self.column;
        let cursor = self.columns[col].cursor;
        // FUN_140353f10 in 0x18: Summon's right column sees that summon.
        if entry.bit == 6
            && col == 1
            && let Some(k) = entry.stats[10..20]
                .iter()
                .enumerate()
                .filter(|(_, s)| s.is_some())
                .nth(cursor)
                .map(|(k, _)| k)
        {
            self.data.status_seen |= 1 << (5 + k);
        }
        let entry = &self.data.status[self.status_rows[self.status_list.cursor]];
        let help = entry.stats[col * 10..col * 10 + 10]
            .iter()
            .flatten()
            .nth(cursor)
            .map(|s| s.help.clone());
        if let Some(h) = help {
            self.show_help(seq, h);
        }
    }

    /// FUN_140351a00.
    pub(super) fn status_browse(
        &mut self,
        seq: &Sequence,
        pad: &Pad,
        sounds: &mut Vec<u32>,
    ) -> bool {
        let col = self.column;
        let (pick, mut moved) = self.columns[col].input(pad);
        if self.substate == 2 {
            let panel_dead = self.panel.is_none_or(|p| !self.sprites.alive(p));
            let tab_dead = !self.tab_alive(1);
            let banner_ok = self.pending != Some(State::StatusList)
                || self.banner.is_none_or(|b| !self.sprites.alive(b));
            if panel_dead && tab_dead && banner_ok {
                self.kill_tab(1);
                match self.pending.take() {
                    Some(State::StatusBrowse) => self.enter_browse(seq),
                    _ => self.enter_status_again(seq),
                }
            } else if pick != Pick::None || moved {
                if let Some(p) = self.panel {
                    self.sprites.kill(p);
                }
                self.kill_tab(1);
                if self.pending == Some(State::StatusList)
                    && let Some(b) = self.banner
                {
                    self.sprites.kill(b);
                }
            }
            return false;
        }
        let panel_idle = self
            .panel
            .is_some_and(|p| self.sprites.get(p).player.group == BROWSE_PANEL[1]);
        if (pick != Pick::None || moved) && !panel_idle {
            if let Some(p) = self.panel {
                self.sprites.set(seq, p, BROWSE_PANEL[1], None);
            }
            if let Some(b) = self.banner {
                self.sprites.set(seq, b, BANNER[1], None);
            }
            for i in 0..self.tabs.len() {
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
            .is_some_and(|p| self.sprites.get(p).player.group == BROWSE_PANEL[1]);
        if self.substate == 0 && panel_idle {
            self.substate = 1;
        }
        // FUN_140352b10: L2/R2 need more than one character.
        let valid = self.data.status.len() > 1;
        if let Some(s) = pick_sound(pick, moved, valid) {
            sounds.push(s);
        }
        match pick {
            Pick::Left | Pick::Right => {
                let other = 1 - col;
                if self.columns[other].total > 0 {
                    let index = self.columns[col].cursor;
                    self.column = other;
                    self.columns[other].cursor = index.min(self.columns[other].total - 1);
                    moved = true;
                }
            }
            Pick::Next | Pick::Previous if valid => {
                let n = self.data.status.len();
                let c = self.status_list.cursor;
                let next = if pick == Pick::Next {
                    (c + 1) % n
                } else {
                    (c + n - 1) % n
                };
                self.status_list.cursor = next;
                let e = &self.data.status[self.status_rows[next]];
                self.memory.status_bit = e.bit;
                let label = e.label.clone();
                self.pending_tab_text[1] = Some(label);
                self.hide_help(seq);
                self.close_tab(seq, 1);
                self.close_browse(seq);
                self.pending = Some(State::StatusBrowse);
                self.substate = 2;
            }
            Pick::Start => self.exit = true,
            Pick::Cancel => {
                self.hide_help(seq);
                self.close_tab(seq, 1);
                self.close_browse(seq);
                if let Some(b) = self.banner {
                    self.sprites.close(seq, b, BANNER[2]);
                }
                self.pending = Some(State::StatusList);
                self.substate = 2;
            }
            _ => {}
        }
        if moved && self.substate == 1 {
            self.browse_help(seq);
        }
        moved
    }

    pub(super) fn close_browse(&mut self, seq: &Sequence) {
        if let Some(p) = self.panel {
            self.sprites.close(seq, p, BROWSE_PANEL[2]);
        }
    }

    /// FUN_140353020(0): back to the character list, objects kept.
    pub(super) fn enter_status_again(&mut self, seq: &Sequence) {
        self.enter_status(seq);
    }
}
