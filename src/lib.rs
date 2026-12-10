//! More Overlays Updated for Horizon — the chunk-boundary overlay.
//!
//! The pure rules live in [`runtime`] (unit-tested without the game); [`support`]
//! turns them into SDK world lines at the render hook. This is the one
//! `impl Hooks` at the crate root, as the SDK requires.

pub mod runtime;
pub mod support;

use mod_api::{self, ClientHost, ClientTickPostEvent, Hooks, InputKeyEvent, RenderLevelStageEvent};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// F9 cycles the four chunk-boundary render modes, as the jar's key does.
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        support::on_key(host, event);
        support::on_light_key(host, event);
    }

    /// The jar's config reload poll: re-read the file when it changed, so an
    /// edit made while the game runs takes effect without a relaunch.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        support::on_client_tick(host);
    }

    /// Draw the chunk grid and the light/mob-spawn overlay on the world view.
    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        support::draw(host, event);
    }
}
