# Zed fork TODO

## Agent chat and Threads sidebar

- [ ] Add a button in the agent chat that lists the messages you've sent in the current thread. Clicking a message scrolls to it in the chat.
- [ ] Show Git status beside the branch title in the Threads sidebar. For grouped threads, show it once on the branch heading.
  - Show an orange dot for staged, unstaged, or untracked changes and an up arrow with the number of unpushed commits (e.g. `↑2`). Show both when applicable and neither when the worktree is clean and all commits are pushed.
  - Explain the indicators on hover and update them automatically after edits, commits, and pushes. Support closed workspaces and branches that have never been pushed.
- [x] Make past user messages stick to the top of the chat as you scroll. Limit each sticky message to one line and truncate long text with an ellipsis.
- [x] When hovering over a thread in the left sidebar, show its full name in a tooltip above the thread row.

### Review and Fix

- [x] In agent chat, add a **Review and Fix** button that sends only the message below in the current thread without starting a new one.
- [x] In **Continue in a New Thread**, add a **Review and Fix** button at the far left of the bottom row. Keep **Cancel** and **Start with Codex** on the right. Use the same continuation prompt as **Start with Codex**. Tell Codex it is continuing work on the issue and that some work may already be done. Include the linked Linear issue context (description and available comments), working directory, and branch. Append the message below under **New instructions**.

> Review all changes on this branch and fix any issues you're confident about. If you're unsure whether something is an issue or how to fix it, report it to me and wait for my confirmation before changing it.

## Releases

- [x] Set up opt-in macOS and Windows releases on the fork using commit message suffixes.
- [ ] Publish the first macOS build with `[mac]` and verify it launches on a Mac.
