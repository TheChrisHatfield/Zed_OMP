use gpui::{AnyElement, App, Entity, PromptLevel, ScrollHandle, WindowHandle, prelude::*};
use project::agent_server_store::{AllAgentServersSettings, CustomAgentServerSettings};
use settings::SettingsStore;
use ui::{Button, ButtonStyle, Divider, prelude::*};
use util::ResultExt as _;
use workspace::MultiWorkspace;

use super::omp_status_check::{self, Readiness, StatusLine};
use crate::SettingsWindow;

/// The two agents this fork is built around (T057 state display, T066 readiness check).
const OMP_AGENT_NAMES: [&str; 2] = ["omp (Strata)", "omp (Claude)"];

/// What the Status section shows. Lives as long as the page is on screen; opening the page checks again.
#[derive(Default)]
struct StatusState {
    lines: Vec<StatusLine>,
    checking: bool,
    started: bool,
}

/// Reads the two agent entries from the settings, then runs the checks off the main thread.
/// Read-only: it starts and stops nothing (R-OMP-5).
fn start_status_check(state: Entity<StatusState>, cx: &mut App) {
    let agents: Vec<(&'static str, Option<std::path::PathBuf>)> = {
        let servers = cx
            .global::<SettingsStore>()
            .get::<AllAgentServersSettings>(None);
        OMP_AGENT_NAMES
            .iter()
            .map(|name| {
                let command = match servers.get(*name) {
                    Some(CustomAgentServerSettings::Custom { command, .. }) => {
                        Some(command.path.clone())
                    }
                    _ => None,
                };
                (*name, command)
            })
            .collect()
    };
    state.update(cx, |state, cx| {
        state.checking = true;
        state.started = true;
        cx.notify();
    });
    cx.spawn(async move |cx| {
        let lines = cx
            .background_spawn(async move { omp_status_check::check_all(&agents) })
            .await;
        state.update(cx, |state, cx| {
            state.lines = lines;
            state.checking = false;
            cx.notify();
        });
    })
    .detach();
}

fn render_status_section(state: &Entity<StatusState>, cx: &App) -> impl IntoElement {
    let snapshot = state.read(cx);
    let rows = snapshot.lines.iter().map(|line| {
        let (word, color) = match line.readiness {
            Readiness::Ready => ("ready", Color::Success),
            Readiness::Attention => ("needs attention", Color::Warning),
            Readiness::Missing => ("missing", Color::Error),
        };
        h_flex()
            .gap_2()
            .child(Label::new(line.name.clone()))
            .child(Label::new(word).color(color))
            .child(
                Label::new(line.detail.clone())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
    });
    let checking = snapshot.checking;
    let state = state.clone();
    v_flex()
        .py_2()
        .gap_1()
        .child(
            h_flex()
                .gap_4()
                .justify_between()
                .child(Label::new("Status"))
                .child(
                    Button::new(
                        "omp-status-check",
                        if checking {
                            "Checking..."
                        } else {
                            "Check again"
                        },
                    )
                    .style(ButtonStyle::Outlined)
                    .label_size(LabelSize::Small)
                    .disabled(checking)
                    .on_click(move |_, _, cx| start_status_check(state.clone(), cx)),
                ),
        )
        .children(rows)
        .child(
            Label::new("Read only: this page never starts, stops or writes omp or Strata.")
                .size(LabelSize::XSmall)
                .color(Color::Muted),
        )
}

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
        description: "Switches the fast service tier on or off (omp says so when the model has none, as the local Qwen model does).",
        command: "/fast",
        buttons: &[("On", "on"), ("Off", "off")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Effort",
        description: "How hard the agent reasons. \"Show\" prints the current level.",
        command: "/effort",
        buttons: &[
            ("Off", "off"),
            ("Auto", "auto"),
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
        name: "Skill listing",
        description: "Lists the available skills in the system prompt for this session only.",
        command: "/skillful",
        buttons: &[("On", "on"), ("Off", "off"), ("Status", "status")],
        dangerous_argument: None,
    },
    OmpToggle {
        name: "Slow mode",
        description: "Flex tier on OpenAI and Google models, low priority on Claude subscriptions; omp says so when the model has no slow mode.",
        command: "/slow",
        buttons: &[("On", "on"), ("Off", "off")],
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
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) -> AnyElement {
    let original_window = settings_window.original_window;

    let status = window.use_keyed_state("omp-status", cx, |_, _| StatusState::default());
    if !status.read(cx).started {
        start_status_check(status.clone(), cx);
    }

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
        .child(render_status_section(&status, cx))
        .child(Divider::horizontal())
        .child(rows)
        .into_any_element()
}
