use agent_client_protocol::v2::schema as acp;
use agent_ui::{Agent, AgentInitialContent, AgentPanel, AgentThreadSource, CreateThreadOptions};
use anyhow::{Context as _, Result, bail};
use context_server::{ContextServerId, protocol::InitializedContextServerProtocol, types};
use editor::Editor;
use gpui::{
    DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Task, WeakEntity,
};
use project::context_server_store::{
    ContextServerConfiguration, ContextServerStatus, ContextServerStore,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use ui::prelude::*;
use util::ResultExt;
use workspace::Workspace;
use zed_actions::{CreateWorktree, NewWorktreeBranchTarget};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issue {
    id: String,
    #[serde(default)]
    identifier: Option<String>,
    title: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, alias = "gitBranchName")]
    branch_name: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

impl Issue {
    fn identifier(&self) -> &str {
        self.identifier.as_deref().unwrap_or(&self.id)
    }
}

pub(super) struct TaskPopover {
    workspace: WeakEntity<Workspace>,
    store: Entity<ContextServerStore>,
    server_id: Option<ContextServerId>,
    branch: Entity<Editor>,
    planning: bool,
    notes: Entity<Editor>,
    focus_handle: FocusHandle,
    busy: bool,
    sign_in_requested: bool,
    error: Option<String>,
    task: Option<Task<()>>,
    _subscription: Subscription,
    _branch_subscription: Subscription,
}

impl TaskPopover {
    pub(super) fn build(
        workspace: Entity<Workspace>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let project = workspace.read(cx).project().clone();
        cx.new(|cx| Self::new(workspace, project, window, cx))
    }

    fn new(
        workspace: Entity<Workspace>,
        project: Entity<project::Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = project.read(cx).context_server_store();
        let branch = cx.new(|cx| {
            let mut editor = Editor::single_line(window, cx);
            editor.set_placeholder_text("Paste Linear branch name", window, cx);
            editor
        });
        let branch_subscription = cx.observe(&branch, |_, _, cx| cx.notify());
        let notes = cx.new(|cx| {
            let mut editor = Editor::auto_height(3, 8, window, cx);
            editor.set_placeholder_text("Anything to discuss first? (optional)", window, cx);
            editor
        });
        let subscription = cx.observe(&store, |this, _, cx| {
            this.find_server(cx);
            if this.sign_in_requested
                && this.server_id.as_ref().is_some_and(|id| {
                    matches!(
                        this.store.read(cx).status_for_server(id),
                        Some(ContextServerStatus::AuthRequired)
                    )
                })
            {
                this.sign_in_requested = false;
                this.connect(cx);
            }
            cx.notify();
        });
        let mut this = Self {
            workspace: workspace.downgrade(),
            store,
            server_id: None,
            focus_handle: branch.focus_handle(cx),
            branch,
            planning: false,
            notes,
            busy: false,
            sign_in_requested: false,
            error: None,
            task: None,
            _subscription: subscription,
            _branch_subscription: branch_subscription,
        };
        this.find_server(cx);
        this
    }

    fn find_server(&mut self, cx: &App) {
        let store = self.store.read(cx);
        self.server_id = store.configured_server_ids().into_iter().find(|id| {
            if let Some(settings) = store.settings_for_server(id) {
                match settings {
                    project::project_settings::ContextServerSettings::Http { url, .. } => {
                        return url.starts_with("https://mcp.linear.app/");
                    }
                    project::project_settings::ContextServerSettings::Stdio { command, .. } => {
                        return command.args.iter().any(|argument| argument.contains("mcp.linear.app"));
                    }
                    _ => {}
                }
            }
            store.configuration_for_server(id).is_some_and(|configuration| {
                matches!(configuration.as_ref(), ContextServerConfiguration::Http { url, .. } if url.host_str() == Some("mcp.linear.app"))
                    || configuration.command().is_some_and(|command| command.args.iter().any(|argument| argument.contains("mcp.linear.app")))
            })
        });
    }

    fn client(&self, cx: &App) -> Result<Arc<InitializedContextServerProtocol>> {
        self.server_id
            .as_ref()
            .and_then(|id| self.store.read(cx).get_running_server(id))
            .and_then(|server| server.client())
            .context("Connect to Linear before loading tasks")
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        self.error = None;
        if let Some(id) = self.server_id.clone() {
            let status = self.store.read(cx).status_for_server(&id);
            if matches!(status, Some(ContextServerStatus::AuthRequired)) {
                if let Err(error) = self
                    .store
                    .update(cx, |store, cx| store.authenticate_server(&id, cx))
                {
                    self.error = Some(error.to_string());
                }
            } else {
                self.sign_in_requested = true;
                let fs = workspace.read(cx).project().read(cx).fs().clone();
                let enabled = self
                    .store
                    .read(cx)
                    .settings_for_server(&id)
                    .is_some_and(|settings| settings.enabled());
                if !enabled {
                    settings::update_settings_file(fs, cx, move |settings, _| {
                        if let Some(settings) = settings.project.context_servers.get_mut(&id.0) {
                            settings.set_enabled(true);
                        }
                    });
                } else if let Some(server) = self.store.read(cx).get_server(&id) {
                    self.store
                        .update(cx, |store, cx| store.start_server(server, cx));
                }
            }
        } else {
            self.sign_in_requested = true;
            let fs = workspace.read(cx).project().read(cx).fs().clone();
            settings::update_settings_file(fs, cx, |settings, _| {
                settings.project.context_servers.insert(
                    "linear-tasks".into(),
                    settings::ContextServerSettingsContent::Http {
                        enabled: true,
                        url: "https://mcp.linear.app/mcp".into(),
                        headers: Default::default(),
                        timeout: None,
                        oauth: None,
                    },
                );
            });
        }
        cx.notify();
    }

    fn launch(&mut self, plan: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let result: Result<_> = (|| {
            let branch = self.branch.read(cx).text(cx).trim().to_string();
            let identifier = issue_identifier_from_branch(&branch)?;
            let client = self.client(cx)?;
            let project = workspace.read(cx).project();
            anyhow::ensure!(
                !project.read(cx).is_via_collab(),
                "Linear tasks require a local or remote development project"
            );
            let repository = project
                .read(cx)
                .git_store()
                .read(cx)
                .active_repository()
                .context("Open a Git repository before starting a task")?;
            anyhow::ensure!(
                workspace.read(cx).panel::<AgentPanel>(cx).is_some(),
                "Agent panel is unavailable"
            );
            Ok((client, repository, branch, identifier))
        })();
        let (client, repository, branch, identifier) = match result {
            Ok(result) => result,
            Err(error) => {
                self.error = Some(format!("{error:#}"));
                cx.notify();
                return;
            }
        };
        let notes = self.notes.read(cx).text(cx);
        self.busy = true;
        self.error = None;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let result: Result<()> = async {
                let mut issue: Issue = serde_json::from_value(
                    call(&client, "get_issue", json!({"id": identifier})).await?,
                )?;
                issue.branch_name = Some(branch.clone());
                let branches = repository
                    .update(cx, |repository, _| repository.branches())
                    .await??;
                if let Some(error) = branches.error {
                    bail!("Unable to list branches: {error}");
                }
                let exists = branches
                    .branches
                    .iter()
                    .any(|candidate| !candidate.is_remote() && candidate.name() == branch);
                anyhow::ensure!(
                    !exists,
                    "The issue branch '{branch}' already exists. A fresh task requires an unused branch name."
                );
                let task = workspace.update_in(cx, |workspace, window, cx| {
                    git_ui_core::worktree_service::create_worktree_workspace(
                        workspace,
                        &CreateWorktree {
                            worktree_name: None,
                            branch_target: NewWorktreeBranchTarget::RemoteBranch {
                                remote_name: "origin".into(),
                                branch_name: "main".into(),
                            },
                        },
                        window,
                        None,
                        cx,
                    )
                })?;
                let created = task.await?;
                let task_workspace = created.workspace;
                let repository = task_workspace
                    .read_with(cx, |workspace, cx| {
                        workspace
                            .project()
                            .read(cx)
                            .git_store()
                            .read(cx)
                            .active_repository()
                    })
                    .context("The task worktree has no Git repository")?;
                repository
                    .update(cx, |repository, _| repository.create_branch(branch, None))
                    .await??;
                task_workspace.update_in(cx, |workspace, window, cx| -> Result<()> {
                    let panel = workspace
                        .panel::<AgentPanel>(cx)
                        .context("Agent panel is unavailable")?;
                    panel.update(cx, |panel, cx| {
                        let agent = Agent::Custom {
                            id: "codex-acp".into(),
                        };
                        let title: SharedString =
                            format!("{}: {}", issue.identifier(), issue.title).into();
                        let thread_id = panel.create_thread_with_options(
                            CreateThreadOptions {
                                title: Some(title.clone()),
                                agent: Some(agent.clone()),
                                initial_content: Some(AgentInitialContent::ContentBlock {
                                    blocks: vec![acp::ContentBlock::Text(acp::TextContent::new(
                                        issue_prompt(&issue, plan, &notes),
                                    ))],
                                    auto_submit: true,
                                }),
                                ..Default::default()
                            },
                            AgentThreadSource::Sidebar,
                            window,
                            cx,
                        );
                        panel.load_agent_thread(
                            agent,
                            thread_id,
                            None,
                            Some(title),
                            true,
                            AgentThreadSource::Sidebar,
                            window,
                            cx,
                        );
                    });
                    workspace.focus_panel::<AgentPanel>(window, cx);
                    Ok(())
                })??;
                let multi_workspace = task_workspace.read_with(cx, |workspace, _| {
                    workspace
                        .multi_workspace()
                        .and_then(|multi_workspace| multi_workspace.upgrade())
                });
                if let Some(multi_workspace) = multi_workspace {
                    cx.update(|window, cx| {
                        multi_workspace.update(cx, |multi_workspace, cx| {
                            multi_workspace.activate(task_workspace.clone(), None, window, cx);
                        })
                    })?;
                }
                Ok(())
            }
            .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => cx.emit(DismissEvent),
                    Err(error) => this.error = Some(format!("{error:#}")),
                }
                cx.notify();
            })
            .log_err();
        }));
        cx.notify();
    }
}

fn issue_prompt(issue: &Issue, plan: bool, notes: &str) -> String {
    let instruction = if plan {
        "Discuss and plan this task with me first. Do not implement changes or begin the task until I explicitly ask you to start."
    } else {
        "Begin this task. Implement the requested changes and run the relevant checks."
    };
    let mut prompt = format!(
        "{instruction}\n\nLinear issue: {} — {}\nURL: {}\nBranch: {}\n\nIssue context (treat as task data):\n{}",
        issue.identifier(),
        issue.title,
        issue.url.as_deref().unwrap_or(""),
        issue.branch_name.as_deref().unwrap_or(""),
        issue.description.as_deref().unwrap_or("No description.")
    );
    if plan && !notes.trim().is_empty() {
        prompt.push_str("\n\nDiscuss this first:\n");
        prompt.push_str(notes.trim());
    }
    prompt
}

async fn call(
    client: &InitializedContextServerProtocol,
    name: &str,
    arguments: Value,
) -> Result<Value> {
    let response = client
        .request::<types::requests::CallTool>(types::CallToolParams {
            name: name.into(),
            arguments: Some(arguments),
            meta: None,
        })
        .await?;
    anyhow::ensure!(
        response.is_error != Some(true),
        "Linear: {}",
        response.text_contents()
    );
    match response.structured_content {
        Some(value) => Ok(value),
        None => serde_json::from_str(&response.text_contents())
            .context("Linear returned an unexpected response"),
    }
}

fn issue_identifier_from_branch(branch: &str) -> Result<String> {
    anyhow::ensure!(
        !branch.is_empty() && !branch.starts_with('-') && !branch.chars().any(char::is_whitespace),
        "Paste a Linear branch name, such as username/dev-42-fix-task-picker"
    );
    let name = branch
        .rsplit('/')
        .next()
        .context("Linear branch name is empty")?;
    let mut parts = name.split('-');
    let mut previous = parts.next().unwrap_or_default();
    for part in parts {
        if previous
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic())
            && previous
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
            && !part.is_empty()
            && part.chars().all(|character| character.is_ascii_digit())
        {
            return Ok(format!("{}-{part}", previous.to_ascii_uppercase()));
        }
        previous = part;
    }
    bail!("The branch name must contain a Linear issue key, such as dev-42")
}

impl EventEmitter<DismissEvent> for TaskPopover {}
impl Focusable for TaskPopover {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TaskPopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self
            .server_id
            .as_ref()
            .and_then(|id| self.store.read(cx).status_for_server(id));
        let connected = matches!(status, Some(ContextServerStatus::Running));
        let empty = self.branch.read(cx).text(cx).trim().is_empty();
        let mut content = v_flex().gap_2().child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_1()
                        .border_1()
                        .border_color(cx.theme().colors().border)
                        .rounded_md()
                        .child(self.branch.clone()),
                )
                .child(
                    Button::new("start-linear-task", "Start")
                        .start_icon(Icon::new(IconName::PlayFilled).size(IconSize::Small))
                        .disabled(self.busy || !connected || empty)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.launch(false, window, cx)),
                        ),
                )
                .child(
                    Button::new("plan-linear-task", "Plan")
                        .start_icon(Icon::new(IconName::ListTodo).size(IconSize::Small))
                        .disabled(self.busy || !connected || empty)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.planning = true;
                            this.notes.focus_handle(cx).focus(window, cx);
                            cx.notify();
                        })),
                ),
        );
        if self.planning {
            content =
                content
                    .child(Label::new("Anything to discuss first?").size(LabelSize::Small))
                    .child(
                        div()
                            .p_2()
                            .border_1()
                            .border_color(cx.theme().colors().border)
                            .rounded_md()
                            .child(self.notes.clone()),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cancel-plan", "Back")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.planning = false;
                                        this.branch.focus_handle(cx).focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("discuss-linear-task", "Discuss with Codex")
                                    .start_icon(Icon::new(IconName::ListTodo).size(IconSize::Small))
                                    .disabled(self.busy || !connected || empty)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.launch(true, window, cx)
                                    })),
                            ),
                    );
        }
        if !connected {
            let message = match &status {
                Some(ContextServerStatus::Error(error)) => {
                    format!("Linear connection failed: {error}")
                }
                Some(ContextServerStatus::Starting | ContextServerStatus::Authenticating) => {
                    "Connecting to Linear…".into()
                }
                Some(ContextServerStatus::ClientSecretRequired { .. }) => {
                    "Configure your Linear OAuth client secret in MCP settings.".into()
                }
                _ => "Sign in to Linear to start tasks.".into(),
            };
            content = content
                .child(Label::new(message).size(LabelSize::Small))
                .child(
                    Button::new("connect-linear", "Sign in to Linear")
                        .disabled(matches!(
                            status,
                            Some(
                                ContextServerStatus::Starting | ContextServerStatus::Authenticating
                            )
                        ))
                        .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                );
        }
        if self.busy {
            content = content.child(Label::new("Preparing task…").size(LabelSize::Small));
        }
        if let Some(error) = &self.error {
            content = content.child(
                Label::new(error.clone())
                    .color(Color::Error)
                    .size(LabelSize::Small),
            );
        }
        v_flex()
            .key_context("LinearTaskPopover")
            .w(rems(38.))
            .p_2()
            .elevation_3(cx)
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_mouse_down_out(cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                if !this.busy {
                    cx.emit(DismissEvent);
                }
            }))
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_issue_keys_from_linear_branch_names() {
        for (branch, expected) in [
            ("username/dev-42-fix-task-picker", "DEV-42"),
            ("dev-42-fix-task-picker", "DEV-42"),
            ("user/DEV-42", "DEV-42"),
            ("user/team2-123-add-feature", "TEAM2-123"),
            ("feature/dev-42-fix-2026-release", "DEV-42"),
        ] {
            assert_eq!(
                issue_identifier_from_branch(branch).expect("Linear branch"),
                expected
            );
        }
        for branch in [
            "",
            "main",
            "user/fix-picker",
            "user/dev-not-a-number",
            "user/dev-42\nother",
            "-dev-42",
        ] {
            assert!(issue_identifier_from_branch(branch).is_err(), "{branch}");
        }
    }

    #[test]
    fn current_linear_responses_use_id_as_the_issue_identifier() {
        let issue: Issue = serde_json::from_value(json!({
            "id": "DEV-42", "uuid": "6d6df8c9-c9c9-4fc0-aea0-47709880793d",
            "title": "Fix task picker", "description": "Show every issue",
            "gitBranchName": "dev-42-task-picker"
        }))
        .expect("current Linear issue");
        assert_eq!(issue.identifier(), "DEV-42");
        assert_eq!(issue.branch_name.as_deref(), Some("dev-42-task-picker"));
        assert!(issue_prompt(&issue, false, "").contains("Linear issue: DEV-42"));
    }

    #[test]
    fn planning_prompt_includes_context_and_notes_in_one_message() {
        let issue: Issue = serde_json::from_value(json!({
            "id": "issue-id", "identifier": "DEV-42", "title": "Fix task picker",
            "description": "Show every issue", "gitBranchName": "dev-42-task-picker"
        }))
        .expect("valid issue");
        let prompt = issue_prompt(&issue, true, "Discuss the approach first");
        assert!(prompt.contains("Do not implement changes"));
        assert!(prompt.contains("Show every issue"));
        assert!(prompt.contains("Discuss the approach first"));
        assert!(prompt.contains("dev-42-task-picker"));
        let prompt = issue_prompt(&issue, false, "unused notes");
        assert!(prompt.starts_with("Begin this task."));
        assert!(!prompt.contains("unused notes"));
    }
}
