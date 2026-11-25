//! The field's puzzle pieces (YS::JIGSAWPIECE; see `crate::pieces`): the
//! init's owned check (FUN_14041b1a0), the take within reach each tick
//! (FUN_14041b070), and the native `jigsaw_get` (1:364, FUN_140431820),
//! which sets a piece's owned bit for a script.
use super::camp_menu::CampRes;
use super::drive_fx;
use super::room_area::{AreaRes, RoomPart};
use super::room_spawn::spawn_model;
use super::room_state::Game;
use crate::area::LoadedArea;
use crate::pieces::{EFFECT_IDLE, EFFECT_TAKEN, FADE_FRAMES, FieldPiece, PieceState, in_reach};
use bevy::prelude::*;
use visual::area_fog::FogMaterial;

/// The effect owners of the area's pieces (one each, so a take fades only
/// its own piece's effect 0).
const PIECE_FX: u8 = 0xec;
const PIECE_FX_COUNT: usize = 4;

/// The unattended `--piece-tour`: Sora stands 200 in front of the area's
/// first waiting piece at tick 20 and walks to it from tick 40.
const TOUR_PLACE: u64 = 20;
const TOUR_WALK: u64 = 40;
const TOUR_STAND: f32 = 200.;
const TOUR_STEP: f32 = 6.;
const TOUR_UNDER: f32 = 50.;
pub const CAPTURES: [u64; 5] = [30, 60, 80, 110, 160];
pub const END: u64 = 220;

fn owner(k: usize) -> u8 {
    PIECE_FX + (k % PIECE_FX_COUNT) as u8
}

fn owned(camp: Option<&CampRes>, p: &FieldPiece) -> bool {
    let (Some(c), Some(r)) = (camp, p.record.as_ref()) else {
        return false;
    };
    c.puzzles.owned.contains(&(r.puzzle, r.piece))
}

/// FUN_1403ba720: Sora is in the object list and his flags (+0x120) hold
/// neither 0x10000000 nor 0x80000. [I] A knocked out Sora is taken to be
/// what those bits mark here.
fn sora_can_act(game: &Game) -> bool {
    game.sora.vitals.hp > 0
}

/// One tick of the area's pieces, and the pieces scripts gave.
pub fn tick(
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    mut camp: Option<ResMut<CampRes>>,
) {
    // FUN_140431820: `jigsaw_get(puzzle, piece)` sets the owned bit alone.
    for got in std::mem::take(&mut game.treasure.jigsaw_got) {
        if let Some(c) = camp.as_mut() {
            c.puzzles.owned.insert(got);
        }
        let tick = game.tick;
        game.event(serde_json::json!({"event":"jigsaw_get","tick":tick,
            "puzzle":got.0,"piece":got.1}));
    }
    let Some(mut area) = area else { return };
    let tick = game.tick;
    if game.tours.piece {
        tour(&mut game, &area, tick);
    }
    let sora = Vec3::from_array(game.sora.player.position);
    let can_act = sora_can_act(&game);
    for k in 0..area.current.pieces.len() {
        let p = &mut area.current.pieces[k];
        match p.state {
            PieceState::Unread => {
                // FUN_14041b1a0: an owned piece is removed as it is made;
                // the rest start effect 0 (FUN_1403b6670(obj, 0, 1, 0, 0)).
                if owned(camp.as_deref(), p) {
                    p.state = PieceState::Gone;
                    continue;
                }
                p.state = PieceState::Waiting;
                if let Some(pax) = p.kind.pax.clone() {
                    game.fx_state.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax,
                            id: EFFECT_IDLE,
                            owner: owner(k),
                        },
                        anchor: drive_fx::Anchor::World {
                            at: p.position,
                            pitch: 0.,
                            yaw: p.yaw,
                        },
                    });
                }
            }
            PieceState::Waiting if can_act && in_reach(sora, p.position) => {
                take(&mut game, p, k, camp.as_deref_mut());
            }
            _ => {}
        }
    }
}

/// FUN_14041b070's take.
fn take(game: &mut Game, p: &mut FieldPiece, k: usize, camp: Option<&mut CampRes>) {
    let tick = game.tick;
    if let Some(r) = p.record
        && let Some(c) = camp
    {
        // FUN_1403e7570, then FUN_1403ad9a0(name) → FUN_1401595d0.
        c.puzzles.owned.insert((r.puzzle, r.piece));
        if let Some(name) = c.journal_source.as_ref().and_then(|j| j.texts.get(&r.name)) {
            game.treasure.treasure_texts.push(name.clone());
        }
    }
    // FUN_1402be6a0(handle, 8.0), then effect 1 and the object's removal.
    game.fx_state.fx_fade.push((owner(k), FADE_FRAMES));
    if let Some(pax) = p.kind.pax.clone() {
        game.fx_state.fx_queue.push(drive_fx::Placed {
            req: drive_fx::FxRequest {
                pax,
                id: EFFECT_TAKEN,
                owner: owner(k),
            },
            anchor: drive_fx::Anchor::World {
                at: p.position,
                pitch: 0.,
                yaw: p.yaw,
            },
        });
    }
    p.state = PieceState::Gone;
    game.event(
        serde_json::json!({"event":"piece_taken","tick":tick,"object":p.object,
        "puzzle":p.record.map(|r| r.puzzle),"piece":p.record.map(|r| r.piece),
        "at":p.position.to_array()}),
    );
}

/// The tour's walk to the first waiting piece.
fn tour(game: &mut Game, area: &AreaRes, tick: u64) {
    if tick == 1 {
        let list: Vec<_> = area
            .current
            .pieces
            .iter()
            .map(|p| {
                serde_json::json!({"object":p.object,"at":p.position.to_array(),"yaw":p.yaw,
                "puzzle":p.record.map(|r| r.puzzle),"piece":p.record.map(|r| r.piece)})
            })
            .collect();
        game.event(serde_json::json!({"event":"pieces","list":list}));
    }
    let Some(p) = area
        .current
        .pieces
        .iter()
        .find(|p| p.state == PieceState::Waiting)
    else {
        return;
    };
    let front = Vec3::new(p.yaw.sin(), 0., p.yaw.cos());
    if (TOUR_PLACE..TOUR_WALK).contains(&tick) {
        let to = p.position + front * TOUR_STAND;
        game.sora.player.position = [to.x, p.position.y - TOUR_UNDER, to.z];
        game.sora.player.yaw = (-front.x).atan2(-front.z);
    }
    if tick >= TOUR_WALK {
        let at = Vec3::from_array(game.sora.player.position);
        let to = Vec3::new(p.position.x - at.x, 0., p.position.z - at.z);
        let step = to.normalize_or_zero() * TOUR_STEP.min(to.length());
        game.sora.player.position[0] += step.x;
        game.sora.player.position[2] += step.z;
        // A tour aid: Sora is held at the height window's centre, as a
        // piece may stand on a ledge the walk does not climb.
        game.sora.player.position[1] = p.position.y - TOUR_UNDER;
    }
}

/// Shows waiting pieces and hides the rest.
pub fn present(area: Option<Res<AreaRes>>, mut roots: Query<(&PieceRoot, &mut Visibility)>) {
    let Some(area) = area else { return };
    for (root, mut visibility) in &mut roots {
        let shown = area
            .current
            .pieces
            .get(root.0)
            .is_some_and(|p| p.state == PieceState::Waiting);
        let want = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}

/// A piece's root entity.
#[derive(Component)]
pub struct PieceRoot(pub usize);

/// Spawns the pieces' models under `parent`, hidden until their first tick.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
) {
    for (i, p) in area.pieces.iter().enumerate() {
        let root = commands
            .spawn((
                RoomPart,
                PieceRoot(i),
                ChildOf(parent),
                Transform::from_translation(p.position).with_rotation(Quat::from_rotation_y(p.yaw)),
                Visibility::Hidden,
            ))
            .id();
        for (_, entity) in spawn_model(
            commands,
            &p.kind.model,
            &p.kind.pose,
            root,
            meshes,
            materials,
            images,
        ) {
            if let Some(entity) = entity {
                commands.entity(entity).insert(RoomPart);
            }
        }
    }
}
