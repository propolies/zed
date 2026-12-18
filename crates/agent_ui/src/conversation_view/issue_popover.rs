use crate::message_editor::MessageEditor;
use editor::{Editor, EditorEvent};
use gpui::{DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Subscription};
use ui::{Checkbox, PopoverMenu, ToggleState, Tooltip, prelude::*};

pub(super) fn create_issue_button(
    composer: Entity<MessageEditor>,
    disabled: bool,
) -> impl IntoElement {
    PopoverMenu::new("create-issue-menu")
        .anchor(gpui::Anchor::BottomLeft)
        .trigger_with_tooltip(
            IconButton::new("create-issue", IconName::ListTodo)
                .aria_label("Create Linear Issue")
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .disabled(disabled),
            Tooltip::text("Add a Linear issue prompt to this message"),
        )
        .menu(move |window, cx| Some(cx.new(|cx| IssuePopover::new(composer.clone(), window, cx))))
}

struct IssuePopover {
    composer: Entity<MessageEditor>,
    topic: Entity<Editor>,
    assign_to_me: bool,
    _subscription: Subscription,
}

impl IssuePopover {
    fn new(composer: Entity<MessageEditor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let topic = cx.new(|cx| {
            let mut editor = Editor::auto_height(3, 8, window, cx);
            editor.set_placeholder_text("What should the Linear issue be about?", window, cx);
            editor
        });
        let subscription = cx.subscribe(&topic, |_, _, event, cx| {
            if matches!(event, EditorEvent::Edited { .. }) {
                cx.notify();
            }
        });
        Self {
            composer,
            topic,
            assign_to_me: true,
            _subscription: subscription,
        }
    }

    fn insert(&self, window: &mut Window, cx: &mut Context<Self>) {
        let topic = self.topic.read(cx).text(cx);
        if topic.trim().is_empty() {
            return;
        }
        self.composer.update(cx, |composer, cx| {
            composer.insert_linear_issue_prompt(topic.trim(), self.assign_to_me, window, cx);
        });
        self.composer.focus_handle(cx).focus(window, cx);
        cx.emit(DismissEvent);
    }
}

impl EventEmitter<DismissEvent> for IssuePopover {}

impl Focusable for IssuePopover {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.topic.focus_handle(cx)
    }
}

impl Render for IssuePopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .key_context("LinearIssuePopover")
            .elevation_3(cx)
            .w_80()
            .p_3()
            .gap_2()
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| this.insert(window, cx)))
            .child(Label::new("Create Issue"))
            .child(
                div()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().colors().border)
                    .p_2()
                    .child(self.topic.clone()),
            )
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        Checkbox::new("assign-to-me", self.assign_to_me.into())
                            .label("Assign to me")
                            .on_click(cx.listener(|this, state: &ToggleState, _, cx| {
                                this.assign_to_me = state.selected();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("insert-issue-prompt", "Insert into Chat")
                            .style(ButtonStyle::Filled)
                            .disabled(self.topic.read(cx).text(cx).trim().is_empty())
                            .on_click(cx.listener(|this, _, window, cx| this.insert(window, cx))),
                    ),
            )
    }
}
