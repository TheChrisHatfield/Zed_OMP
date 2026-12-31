//! ZOMP status-bar entry for the two omp agents (T097 first slice, FR-036).
//!
//! Always visible, with or without an open folder. It writes nothing and starts nothing: it only
//! opens the existing onboarding page, where `omp (Claude)` and `omp (Strata)` are one click each.

use gpui::App;
use ui::{Button, ButtonCommon, ButtonSize, Clickable, Context, Render, Tooltip, Window, prelude::*};
use workspace::{HideStatusItem, ItemHandle, StatusItemView};
use zed_actions::OpenOnboarding;

pub struct AgentSetupButton;

impl AgentSetupButton {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AgentSetupButton {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for AgentSetupButton {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child(
            Button::new("omp-agent-setup", "omp agents")
                .start_icon(Icon::new(IconName::ZedAgent).size(IconSize::Small))
                .size(ButtonSize::Compact)
                .tab_index(0isize)
                .aria_label("Set up and start the omp agents")
                .tooltip(Tooltip::text(
                    "omp agents: set up omp (Claude) or omp (Strata) and start one",
                ))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(OpenOnboarding), cx);
                }),
        )
    }
}

impl StatusItemView for AgentSetupButton {
    fn set_active_pane_item(
        &mut self,
        _active_pane_item: Option<&dyn ItemHandle>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    /// No hide entry: the owner wants this one always reachable (FR-036).
    fn hide_setting(&self, _: &App) -> Option<HideStatusItem> {
        None
    }
}
