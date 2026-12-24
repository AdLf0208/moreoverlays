//! More Overlays Updated for Horizon — the chunk-boundary overlay.
//!
//! The pure rules live in [`runtime`] (unit-tested without the game); [`support`]
//! turns them into SDK world lines at the render hook and drives the mod's own
//! config screen. This is the one `impl Hooks` at the crate root, as the SDK
//! requires.

pub mod runtime;
pub mod support;

use mod_api::{
    self, ClientHost, ClientTickPostEvent, CommandEvent, Flow, Hooks, InputKeyEvent,
    RegisterClientCommandsEvent, RenderLevelStageEvent, ScreenCharTypedPreEvent,
    ScreenClosingEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenRenderPostEvent,
};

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

    /// Declare `/moreoverlays config` in this client's own command tree, so
    /// the chat box completes and lists it.
    fn register_client_commands(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        support::declare_client_commands(event);
    }

    /// `/moreoverlays config` opens the jar's config screen.
    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        support::client_command(host, event)
    }

    /// Draw the config screen's panel and widgets while it is open.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        support::draw_config_screen(host, event);
    }

    /// Keys over the config screen go to its widgets (Escape stays the game's).
    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_key(host, event)
    }

    /// A mouse press over the config screen goes to its widgets.
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_mouse(host, event)
    }

    /// The release ends a drag the widgets began.
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_mouse_released(host, event)
    }

    /// A held-button movement over the screen selects text as the field does.
    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_mouse_dragged(host, event)
    }

    /// A typed character over the config screen goes to the focused field.
    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        support::on_screen_char(host, event)
    }

    /// The screen is closing or being replaced: forget its state.
    fn screen_closing(&self, _host: &dyn ClientHost, event: &mut ScreenClosingEvent<'_>) {
        support::on_screen_closing(event);
    }
}
