//! A narrow vertical bar down the left edge of the window, like VS Code's activity bar.
//! It reuses the dock panel buttons (`PanelButtons`) that used to sit in the status bar,
//! and adds Search and Problems, which are pane items rather than panels (T020, T029).

use gpui::{Entity, Render, prelude::*};
use theme::ActiveTheme as _;
use ui::{Divider, DividerColor, IconButton, IconName, IconSize, Tooltip, prelude::*};

use crate::dock::PanelButtons;

pub struct ActivityBar {
    left: Entity<PanelButtons>,
    right: Entity<PanelButtons>,
    bottom: Entity<PanelButtons>,
}

impl ActivityBar {
    pub fn new(
        left: Entity<PanelButtons>,
        right: Entity<PanelButtons>,
        bottom: Entity<PanelButtons>,
    ) -> Self {
        Self {
            left,
            right,
            bottom,
        }
    }
}

/// A button that runs an action looked up by its name, so this crate need not depend on the
/// crate that defines it.
fn action_button(
    id: &'static str,
    icon: IconName,
    tooltip: &'static str,
    action_name: &'static str,
) -> impl IntoElement {
    IconButton::new(id, icon)
        .icon_size(IconSize::Small)
        .tooltip(Tooltip::text(tooltip))
        .on_click(
            move |_, window, cx| match cx.build_action(action_name, None) {
                Ok(action) => window.dispatch_action(action, cx),
                Err(error) => log::error!("activity bar: no action {action_name}: {error}"),
            },
        )
}

impl Render for ActivityBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors();
        v_flex()
            .id("activity-bar")
            .h_full()
            .flex_none()
            .w(px(40.))
            .items_center()
            .py_1()
            .gap_1()
            .bg(colors.status_bar_background)
            .border_r_1()
            .border_color(colors.border)
            .child(self.left.clone())
            .child(action_button(
                "activity-bar-search",
                IconName::MagnifyingGlass,
                "Search",
                // Not `workspace::NewSearch`: that opens one more search tab on every click.
                // This goes back to the pane's search tab when it has one (same as ctrl-shift-f).
                "pane::DeploySearch",
            ))
            .child(action_button(
                "activity-bar-problems",
                IconName::Warning,
                "Problems",
                "diagnostics::Deploy",
            ))
            .child(Divider::horizontal().color(DividerColor::Border))
            .child(self.right.clone())
            .child(self.bottom.clone())
    }
}
