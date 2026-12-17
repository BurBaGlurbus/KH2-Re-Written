//! World-map events: the event tick and refreshing the map's objects
//! around one.

use super::*;

/// FUN_140394050 (with FUN_1403f0b70's draw group set): the objects re-read
/// their looks from the world state after the events' scripts.
pub(super) fn refresh_objects(wm: &mut WorldMap) {
    if let Some(after) = wm.after_world.clone() {
        let tables = wm.tables.clone();
        let (eh, bobs) = (wm.eh_flag, wm.hidden_bobs.len());
        apply_world_state(wm, &after, tables.as_ref(), eh, bobs);
    }
    wm.log
        .push(serde_json::json!({"event":"event_refresh","tick":wm.tick}));
}

/// FUN_1403940b0: op 0x105's pre-refresh, per object (FUN_1403900d0 for
/// symbols, FUN_140397240 for ships) against the state after the scripts.
pub(super) fn pre_refresh(wm: &mut WorldMap) {
    let Some(after) = wm.after_world.clone() else {
        return;
    };
    for i in 0..wm.actors.len() {
        let (state, flags) = wm.actors[i].applied;
        let starts = match wm.actors[i].kind {
            Kind::Symbol(entry) => {
                let before = world_state::WorldRecord {
                    state,
                    flags,
                    ..Default::default()
                };
                let now = after.record(entry.world).copied().unwrap_or_default();
                objects::symbol_pre_refresh(&before, &now)
            }
            Kind::Gumi(route) => objects::gumi_pre_refresh(state, after.symbol_slot(route)),
            Kind::Cursor | Kind::Other(_) => false,
        };
        if starts {
            wm.start_effect(i, objects::effect::PRE_REFRESH);
        }
    }
    wm.log
        .push(serde_json::json!({"event":"event_pre_refresh","tick":wm.tick}));
}

/// FUN_14038de20 → FUN_140390460, when the arrival's events task ends:
/// each open symbol whose world has a new episode starts element 4 once.
pub(super) fn new_episode_effects(wm: &mut WorldMap) {
    for i in 0..wm.actors.len() {
        let Kind::Symbol(entry) = wm.actors[i].kind else {
            continue;
        };
        let any_new = wm.new_worlds.contains(&entry.world);
        if wm.actors[i].episode_effect.is_none()
            && objects::new_episode(wm.actors[i].applied.0, any_new)
        {
            let h = wm.start_effect(i, objects::effect::NEW_EPISODE);
            wm.actors[i].episode_effect = Some(h);
        }
    }
}

/// FUN_14038dc60 / FUN_14038fae0: the queued world events play one after
/// another; while one plays the cursor is held and no reaction or info
/// panel runs (FUN_14038da50). True while an event plays.
pub(super) fn event_tick(wm: &mut WorldMap, ui: &UiRes) -> bool {
    if wm.event.is_none() {
        let Some(id) = wm.event_queue.pop_front() else {
            if !wm.events_ended {
                wm.events_ended = true;
                new_episode_effects(wm);
            }
            return false;
        };
        let script = ui.ui.events.get(&(id as u16)).cloned().unwrap_or_default();
        wm.log.push(
            serde_json::json!({"event":"world_event_start","tick":wm.tick,
            "id":id,"ops":script.len()}),
        );
        wm.event = Some(events::EventPlayer::new(id, script));
    }
    // The message window: the field's advance bits (trigger & 0x40c).
    if let Some(w) = wm.window.as_mut() {
        let advance = wm.pad.pressed & 0x40c != 0;
        let sounds = w.step(advance);
        if w.state == 3 {
            w.close();
        }
        let deleted = w.deleted();
        wm.sounds.extend(sounds);
        if deleted {
            wm.window = None;
            if let Some(p) = wm.event.as_mut() {
                p.message_closed();
            }
        }
    }
    let Some(player) = wm.event.as_mut() else {
        return false;
    };
    let actions = player.tick();
    let done = player.done;
    let id = player.id;
    let mut changes = Vec::new();
    for a in actions {
        match a {
            events::Action::Message { id, tutorial } => {
                let text = ui.ui.message(id);
                match (&ui.ui.window, &ui.ui.event_font) {
                    (Some(sheet), Some(font)) => {
                        wm.window = Some(visual::dialogue::TalkWindow::balloon(
                            &sheet.sequence,
                            text,
                            ui.ui.colours[usize::from(tutorial)],
                            &font.widths,
                        ));
                    }
                    _ => {
                        if let Some(p) = wm.event.as_mut() {
                            p.message_closed();
                        }
                    }
                }
                wm.log
                    .push(serde_json::json!({"event":"event_message","tick":wm.tick,
                    "message":id,"tutorial":tutorial}));
            }
            events::Action::Fade { out, white, n } => {
                if out {
                    wm.fade.fade_out(n, white);
                } else {
                    wm.fade.fade_in(n, white);
                }
            }
            events::Action::Camera {
                target,
                offset,
                frames,
            } => {
                wm.event_camera =
                    Some(wm_camera::EventCamera::new(wm.pose, target, offset, frames));
            }
            events::Action::Refresh => refresh_objects(wm),
            events::Action::PreRefresh => pre_refresh(wm),
            events::Action::ShipToHollowBastion => {
                let hb = wm.actors.iter().position(
                    |a| matches!(a.kind, Kind::Symbol(e) if e.object == objects::SYMBOLS[1].object),
                );
                if let Some(hb) = hb {
                    let (position, yaw) = (wm.actors[hb].position, wm.actors[hb].yaw);
                    let c = &mut wm.actors[wm.cursor];
                    c.position = position;
                    c.yaw = wrap_angle(yaw + std::f32::consts::PI);
                    c.motion = CURSOR_RIDE;
                    c.time = 0.;
                    c.blend = 0.;
                    wm.riding = true;
                }
                wm.log
                    .push(serde_json::json!({"event":"ship_rides","tick":wm.tick,"symbol":hb}));
            }
            events::Action::Sound(s) => wm.sounds.push(s),
            events::Action::Widgets(op) => {
                let WorldMap {
                    scene,
                    archives,
                    sounds,
                    ..
                } = &mut *wm;
                let clips = archives.get(&id).map_or(&[][..], |a| &a.clips[..]);
                changes.extend(scene.apply(&op, clips, sounds));
                wm.log
                    .push(serde_json::json!({"event":"widget_op","tick":wm.tick,
                    "op":format!("{op:?}")}));
            }
            events::Action::Voice(entry) => {
                wm.voices.push((id, entry));
            }
            events::Action::Jump { world, area } => {
                wm.jump = Some(world_state::Target::at(world, area, 0));
            }
            events::Action::JumpProgram { world, program } => {
                let t = world_state::resolve_program(&wm.program_areas, world, program);
                wm.log
                    .push(serde_json::json!({"event":"jump_program","tick":wm.tick,
                    "world":world,"program":program,"area":t.map(|t| t.area)}));
                if t.is_some() {
                    wm.jump = t;
                }
            }
            other => wm
                .log
                .push(serde_json::json!({"event":"event_op","tick":wm.tick,
                "op":format!("{other:?}")})),
        }
    }
    // The widgets' motions (their tasks run after the event's).
    {
        let WorldMap {
            scene,
            archives,
            sounds,
            ..
        } = &mut *wm;
        let clips = archives.get(&id).map_or(&[][..], |a| &a.clips[..]);
        scene.update(clips, sounds);
    }
    if done {
        // The event object's teardown (FUN_14038eda0) clears the widgets
        // (FUN_14038f150): the map shows and the objects refresh.
        changes.extend(wm.scene.clear());
    }
    for c in changes {
        match c {
            widgets::Change::HideMap => wm
                .log
                .push(serde_json::json!({"event":"map_hidden","tick":wm.tick})),
            widgets::Change::ShowMap => refresh_objects(wm),
        }
    }
    if done {
        wm.log
            .push(serde_json::json!({"event":"world_event_end","tick":wm.tick,"id":id}));
        wm.event = None;
        // FUN_14038dc60's end: camera slot 2 clears and ObjCamera blends
        // back.
        if wm.event_camera.take().is_some() {
            wm.camera.suspend();
            if let Some(c) = wm.lock_camera.as_mut() {
                c.suspend();
            }
        }
    }
    true
}
