//! How many render pipelines are still compiling, for a part that holds its
//! screen until the pipelines its first frames asked for are ready.
//!
//! Bevy compiles pipelines asynchronously: a mesh whose pipeline is not
//! ready is not drawn, so a scene shown at once can come in piece by piece
//! (on a loaded PC, seconds later). The render world counts the waiting
//! pipelines after each frame; the main world reads the count.
use bevy::{
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::sync::atomic::{AtomicUsize, Ordering};

static WAITING: AtomicUsize = AtomicUsize::new(0);

/// The pipelines still compiling after the last rendered frame.
pub fn waiting() -> usize {
    WAITING.load(Ordering::Relaxed)
}

fn count(cache: Res<PipelineCache>) {
    WAITING.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

pub struct PipelinesPlugin;

impl Plugin for PipelinesPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
    }
}
