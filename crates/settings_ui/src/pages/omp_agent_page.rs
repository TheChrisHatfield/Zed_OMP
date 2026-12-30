use gpui::{AnyElement, PromptLevel, ScrollHandle, WindowHandle, prelude::*};
use ui::{Button, ButtonStyle, Divider, prelude::*};
use util::ResultExt as _;
use workspace::MultiWorkspace;

use crate::SettingsWindow;

/// One omp feature that is switched by a slash command rather than an ACP config option.
/// (Model, Thinking level and Mode are ACP config options: the agent panel's own options
/// menu shows them and Zed saves their defaults per agent.)
struct OmpToggle {
    name: &'static str,
    description: &'static str,
    /// The slash command without its argument, for example `/browser`.
    command: &'static str,
    /// Button label and the argument it sends (empty argument sends the bare command).
    buttons: &'static [(&'static str, &'static str)],
    /// Dangerous options ask for confirmation before they are turned on.
    dangerous_argument: Option<&'static str>,
}

const OMP_TOGGLES: &[OmpToggle] = &[
    OmpToggle {
        name: "Plan mode",
        description: "The agent plans before it acts.",
        command: "/plan",
        buttons: &[("On", "on"), ("Off", "off")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Fast mode",
        description: "Switches the fast service tier on or off.",
        command: "/fast",
        buttons: &[("Toggle", "")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Effort",
        description: "How hard the agent reasons. \"Show\" prints the current level.",
        command: "/effort",
        buttons: &[
            ("Minimal", "minimal"),
            ("Low", "low"),
            ("Medium", "medium"),
            ("High", "high"),
            ("Show", ""),
        ],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Extended context",
        description: "Lets the agent use a larger context window.",
        command: "/extended-context",
        buttons: &[("On", "on"), ("Off", "off"), ("Status", "status")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Browser",
        description: "Run omp's browser tool without a window, or with one.",
        command: "/browser",
        buttons: &[("Headless", "headless"), ("Visible", "visible")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Advisor",
        description: "Turns omp's advisor on or off.",
        command: "/advisor",
        buttons: &[("On", "on"), ("Off", "off"), ("Status", "status")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Text tools",
        description: "Allow tool calls written as text. omp marks this as dangerous.",
        command: "/text-tools",
        buttons: &[("On", "on"), ("Off", "off"), ("Status", "status")],
        dangerous_argument: Some("on"),
    },
];

/// Sends `command` to the active agent thread in the window the settings were opened from.
fn send_command(
    original_window: Option<WindowHandle<MultiWorkspace>>,
    command: String,
    cx: &mut App,
) {
    let Some(original_window) = original_window else {
        return;
    };
    cx.activate(true);
    original_window
        .update(cx, |_, window, cx| {
            window.activate_window();
            window.dispatch_action(
                Box::new(zed_actions::agent::SendAgentCommand { command }),
                cx,
            );
        })
        .log_err();
}

fn render_toggle_row(
    index: usize,
    toggle: &'static OmpToggle,
    original_window: Option<WindowHandle<MultiWorkspace>>,
) -> impl IntoElement {
    let buttons = toggle
        .buttons
        .iter()
        .enumerate()
        .map(|(button_ix, (label, argument))| {
            let command = if argument.is_empty() {
                toggle.command.to_string()
            } else {
                format!("{} {}", toggle.command, argument)
            };
            let needs_confirmation = toggle.dangerous_argument == Some(*argument);
            Button::new(format!("omp-{index}-{button_ix}"), *label)
                .style(ButtonStyle::Outlined)
                .label_size(LabelSize::Small)
                .on_click(move |_, window, cx| {
                    if !needs_confirmation {
                        send_command(original_window, command.clone(), cx);
                        return;
                    }
                    let answer = window.prompt(
                        PromptLevel::Warning,
                        &format!("Turn on \"{}\"?", toggle.name),
                        Some(toggle.description),
                        &["Turn on", "Cancel"],
                        cx,
                    );
                    let command = command.clone();
                    cx.spawn(async move |cx| {
                        if answer.await == Ok(0) {
                            cx.update(|cx| send_command(original_window, command, cx));
                        }
                    })
                    .detach();
                })
        });

    h_flex()
        .py_2()
        .gap_4()
        .justify_between()
        .child(
            v_flex().child(Label::new(toggle.name)).child(
                Label::new(toggle.description)
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            ),
        )
        .child(h_flex().gap_1().children(buttons))
}

pub(crate) fn render_omp_agent_page(
    settings_window: &SettingsWindow,
    scroll_handle: &ScrollHandle,
    _window: &mut Window,
    _cx: &mut Context<SettingsWindow>,
) -> AnyElement {
    let original_window = settings_window.original_window;

    let mut rows = v_flex().gap_1();
    for (index, toggle) in OMP_TOGGLES.iter().enumerate() {
        if index > 0 {
            rows = rows.child(Divider::horizontal());
        }
        rows = rows.child(render_toggle_row(index, toggle, original_window));
    }

    v_flex()
        .id("omp-agent-page")
        .size_full()
        .pt_2p5()
        .px_8()
        .pb_16()
        .track_scroll(scroll_handle)
        .overflow_y_scroll()
        .child(Label::new("omp Agent Options"))
        .child(
            Label::new(
                "Each button sends the command to the open agent thread. Model, Thinking level and Mode are in the agent panel's options menu. Clear the message box first; a draft is never overwritten.",
            )
            .size(LabelSize::Small)
            .color(Color::Muted),
        )
        .child(rows)
        .into_any_element()
}
