//! Puzzle pieces in the field (objentry type 0x18, YS::JIGSAWPIECE: made by
//! FUN_14041b010 from the object factory FUN_1403df930, init FUN_14041b1a0,
//! per tick FUN_14041b070). Every piece is the one object F_EX260, which names
//! no motion set and whose archive has no texture: its look is its effect 0.
//!
//! On init the piece finds its `15jigsaw.bin` row by the place and its
//! object argument 1 (FUN_1403e72c0); an owned piece removes itself at once,
//! otherwise it starts effect 0 and keeps the handle. Each tick, while Sora
//! can act (FUN_1403ba720), a Sora within reach takes it: the owned bit is set
//! (FUN_1403e7570), the piece's name goes to the prize window (FUN_1401595d0),
//! effect 0 fades over 8 frames (FUN_1402be6a0), effect 1 plays, and the piece
//! removes itself. A piece with no row still plays the take, but gives nothing.
use bevy::prelude::*;
use data::journal_table::Piece;
use data::model_inspection::InspectionModel;
use data::objentry::ObjectEntry;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use std::sync::Arc;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// FUN_1403df930: the object type the factory makes a JIGSAWPIECE of.
pub const OBJECT_TYPE: u8 = 0x18;
/// FUN_14041b070 (DAT_1405b532c, DAT_140623be0, DAT_1405b3a48): Sora's
/// height over the piece, less 50, is within 90 either way, and the flat
/// distance is at most 80.
const HEIGHT_CENTRE: f32 = 50.;
const HEIGHT_REACH: f32 = 90.;
const REACH: f32 = 80.;
/// DAT_140623bac: effect 0's fade out, in frames.
pub const FADE_FRAMES: f32 = 8.;
/// The piece's own effects: its look while it waits, and its take.
pub const EFFECT_IDLE: u16 = 0;
pub const EFFECT_TAKEN: u16 = 1;

/// The piece object's model and effects (`obj/F_EX260`).
pub struct PieceKind {
    pub model: InspectionModel,
    /// The bind pose's vertex positions (the object names no motion set).
    pub pose: Vec<Vec3>,
    pub pax: Option<Arc<data::object_effect::Pax>>,
}

impl PieceKind {
    pub fn load(source: &ProbeSource, library: &mut Library, object: &ObjectEntry) -> Result<Self> {
        let model_name = String::from_utf8_lossy(&object.model_name).into_owned();
        let found = library
            .find(&format!("obj/{model_name}.mdlx"))
            .ok_or_else(|| format!("obj/{model_name}.mdlx is not installed"))?;
        // F_EX260's archive holds no texture: its look is its effect alone,
        // and it is drawn with no mesh of its own.
        let model = data::model_inspection::read_model_at(
            source,
            found.index,
            found.ordinal,
            found.name_hash,
        )
        .ok()
        .and_then(|mut models| (!models.is_empty()).then(|| models.remove(0)));
        let (model, pose) = match model {
            Some(mut model) => {
                model.merge_parts_by_texture();
                let bind = model
                    .skinning
                    .bind_pose(data::model_pose::PoseProfile::Modern)?;
                let pose = bind
                    .position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect();
                (model, pose)
            }
            None => (InspectionModel::empty(), Vec::new()),
        };
        let pax = data::object_effect::read_file_pax(library, &format!("obj/{model_name}.a.us"))
            .map(Arc::new);
        Ok(PieceKind { model, pose, pax })
    }
}

/// What the piece is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceState {
    /// Not made yet: the save decides on the first tick (FUN_14041b1a0).
    Unread,
    /// Standing with effect 0 running.
    Waiting,
    /// Taken, or owned when the area started: the object is gone.
    Gone,
}

pub struct FieldPiece {
    pub kind: Arc<PieceKind>,
    pub object: u32,
    /// Scene position (Y up) and yaw.
    pub position: Vec3,
    pub yaw: f32,
    /// Its `15jigsaw.bin` row (FUN_1403e72c0), if the place has one.
    pub record: Option<Piece>,
    pub state: PieceState,
}

/// FUN_1403e72c0: the first row of this world, room and object argument 1.
pub fn record(pieces: &[Piece], world: u8, room: u8, argument: u8) -> Option<&Piece> {
    pieces
        .iter()
        .find(|p| p.world == world && p.room == room && p.set == argument)
}

/// FUN_14041b070's reach, in scene coordinates (Y up). The engine takes
/// Sora's position less the piece's with Y down, so its height test is on
/// the piece's height over Sora: from 40 below him to 140 above.
pub fn in_reach(sora: Vec3, piece: Vec3) -> bool {
    let d = sora - piece;
    let engine_dy = -d.y;
    if (engine_dy - HEIGHT_CENTRE).abs() > HEIGHT_REACH {
        return false;
    }
    Vec2::new(d.x, d.z).length() <= REACH
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(world: u8, room: u8, set: u8, puzzle: u8) -> Piece {
        Piece {
            puzzle,
            piece: 0,
            name: 0,
            world,
            room,
            set,
            flag: 0,
        }
    }

    #[test]
    fn a_piece_finds_its_row_by_place_and_argument() {
        let rows = [piece(2, 6, 1, 4), piece(2, 7, 2, 4), piece(2, 7, 3, 3)];
        assert_eq!(record(&rows, 2, 7, 3).map(|p| p.puzzle), Some(3));
        assert_eq!(record(&rows, 2, 6, 1).map(|p| p.puzzle), Some(4));
        assert!(record(&rows, 2, 6, 2).is_none());
    }

    #[test]
    fn the_reach_is_a_flat_80_and_a_height_window_over_sora() {
        let p = Vec3::new(0., 100., 0.);
        // Sora 50 under the piece: the window's centre.
        assert!(in_reach(Vec3::new(80., 50., 0.), p));
        assert!(!in_reach(Vec3::new(81., 50., 0.), p));
        // The piece 140 over Sora is the top, 40 under him the bottom.
        assert!(in_reach(Vec3::new(0., -40., 0.), p));
        assert!(!in_reach(Vec3::new(0., -41., 0.), p));
        assert!(in_reach(Vec3::new(0., 140., 0.), p));
        assert!(!in_reach(Vec3::new(0., 141., 0.), p));
    }
}
