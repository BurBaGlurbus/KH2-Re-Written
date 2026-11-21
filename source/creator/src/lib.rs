//! The Creator Kit (docs/creator-kit.md): the recipes a mod's `create`
//! folder holds, the guide a new mod is given, and what the `kh2create`
//! command needs from the installed game. The game itself reads recipes
//! through `recipe`; building them into game data is `data::creations`.
//! [rewrite design: the original has no such tool]
pub mod game;
pub mod guide;
pub mod import;
pub mod kit;
pub mod look;
pub mod moves;
pub mod recipe;
pub mod tables;
