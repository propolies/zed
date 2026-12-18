# Features in our Zed fork

This guide covers the changes on `custom`. See [TODO.md](TODO.md) for planned work.

## GitHub releases

The [fork release workflow](.github/workflows/fork_release.yml) checks the **last commit** in each push to `custom` on `propolies/zed`. End the full commit message with one of these lowercase suffixes. A push without a valid suffix skips the builds.

| Example commit message | Installers |
| --- | --- |
| `Fix sidebar scrolling [mac]` | macOS disk image for Apple silicon only |
| `Fix terminal startup [win]` | Windows installers for ARM64 and x64 |
| `Update agent chat [mac, win]` | All three installers in one release |

Spaces around the comma are optional and either order works. If the commit has a body, put the suffix at the end of the body. After all selected builds succeed, the workflow publishes only to [this fork's GitHub Releases](https://github.com/propolies/zed/releases) with a tag like `custom-857b3aa3f63e`.

On a Mac with Apple silicon, download `Zed-aarch64.dmg`. On Windows, choose `aarch64` for ARM64 or `x86_64` for x64. These builds use the standard Zed stable install locations and can replace an existing Zed installation. Download updates from the fork's releases page. The builds skip upstream auto-updates.

The Mac app uses an ad-hoc signature without Apple notarization. No paid developer account or App Store submission is involved. If macOS blocks first launch and you trust the download, follow [Apple's Open Anyway instructions](https://support.apple.com/en-us/102445). The Windows installers are unsigned and may also trigger a warning.

## Start a Linear task

Hover over a project heading in the **Threads** sidebar, choose **Start New Task**, and paste a Linear branch name such as `propolies/dev-42-fix-search`. The branch name must be unused locally.

- **Sign in to Linear** connects through Linear's MCP server. Zed can add or enable the server and returns focus to the editor after sign-in.
- **Start** asks Codex to implement the issue and run the relevant checks.
- **Plan** lets you add optional notes. Choose **Discuss with Codex** or press **Enter** to ask for a plan and tell Codex to wait for approval before implementing it.

Both **Start** and **Discuss with Codex** create a worktree from `origin/main`, switch to the new branch, and launch Codex (`codex-acp`) in the background. Zed names the thread after the issue key and title.

The prompt includes the issue URL, description, branch, and available comments. It tells Codex to treat issue text as background information and use Linear MCP for any missing context. If more comments are available, the prompt includes the next page cursor when supplied.

## Continue work in a fresh thread

Choose **Continue in a New Thread** on a thread or **Continue Branch in a New Thread** on a branch heading. Enter the next instructions and press **Enter** or choose **Start with Codex**.

- Zed reopens the workspace if necessary, checks out the original branches, and starts a fresh Codex thread with the same title. The transcript stays in the old thread.
- The prompt says work may already be underway and includes the working directories, branches, and your new instructions. Zed refreshes Linear context for issue keys it finds in branch names. Branches without an issue key work without Linear.
- **Review and Fix** starts a fresh Codex thread with that same context. It appends the branch review request after any instructions you typed. You can leave the input empty.
- A spinner on the thread or branch shows progress while you work elsewhere. If startup fails, the dialog keeps your instructions for a retry.

## Agent settings and chat

- **Start New Task** shows your chat defaults for access mode, model, reasoning effort, and fast mode when available. Confirmed choices become the new defaults. If Codex reports different settings, Zed holds the first message for review.
- **Per-thread settings** persist across restarts. Reopening a thread restores its supported agent options, including changes reported by the agent.
- **Review and Fix** asks the agent in the current thread to review all changes on the branch, fix issues it's confident about, and ask before making uncertain fixes. It preserves your draft and queues the request if the agent is busy.
- When a user message scrolls out of view, a one-line preview stays at the top of the chat until the next user message reaches it. Long previews end with an ellipsis.
- **Commit & Push** asks the agent to commit and push all changes on the current branch. It preserves your draft and queues the request if the agent is busy.
- **Create Issue** lets you describe a Linear issue. **Assign to me** is on by default. **Insert into Chat** adds a folded prompt at the cursor. Sending the message asks the agent to create and tag the issue through Linear MCP.
- In **Create Issue**, press **Enter** to insert, **Shift+Enter** for a new line, or **Escape** to cancel. **Ctrl+Enter** also inserts on Windows and Linux, as does **Cmd+Enter** on macOS.

## Threads sidebar

- Hover over a thread to see its full title, even when the row shows a branch label. The tooltip appears above the row when space allows.
- **Branch labels** turn `propolies/dev-42-fix-search` into **Fix search**, with `propolies` and `dev-42` shown separately. You can search by any of these labels.
- **Branch groups** put threads on the same branch together, most recently active first. Each row keeps its title, agent icon, and activity status.
- Archive one thread or choose **Archive All Threads on This Branch** to include even threads hidden by search. Archiving the active group selects the first remaining nonempty thread if available.
- **Discard Draft** hides an empty draft in the main worktree until you explicitly start a new thread.

## Terminals and dev servers

- A spinner marks the project heading and the thread or terminal row where a command is running, even if the command produces no output. Switching threads leaves the indicator on the original row.
- **Start Dev Servers** runs `pnpm --filter client dev` and `pnpm --filter server dev` in dedicated **Client** and **Server** terminals for that row. They open in the background, reuse tabs on restart, and skip servers already running.
- **Stop Dev Servers** stops only that row's dev servers, including any still starting. Other terminal commands keep running.

## Workspace and build changes

- The Project panel button reads **files** and the Git panel button reads **diff**. The Git panel keeps the tabs and change list visible and omits the commit editor footer.
- Agent threads index messages and tool calls by ID to avoid repeatedly scanning long conversations.
- The [release channel](crates/zed/RELEASE_CHANNEL) defaults to `stable`. The [Cargo profiles](Cargo.toml) disable debug symbols, and [Windows MSVC builds](.cargo/config.toml) disable PDB generation.

## Uncommitted UI changes

- **Create Issue** appears as an icon beside **Add Context**.
- **Follow** and **Stop Following** move into the **Add Context** menu.
- **Stop Generation** stays in agent chat. The sidebar stop button controls dev servers only.
