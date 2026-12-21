//! A mod's recipes for new things (its `create` folder): attacks, spells,
//! items, enemies, game-table edits and imported models and animations,
//! read and named as the game loads a mod (`main::mods::creator`); building
//! them into game data is `data::creations`. Mythril Studio, the mod maker
//! (its own repository), writes them and checks them with this same reader.
//! [rewrite design: the original has no such recipes]
pub mod area;
pub mod game_rows;
pub mod import;
pub mod look;
pub mod map;
pub mod mission;
pub mod pattern;
pub mod person;
pub mod recipe;
pub mod scene;
pub mod script;
pub mod tables;
pub mod texture_animation;
pub mod world;
