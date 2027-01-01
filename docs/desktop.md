# Mukade desktop guide

Open **mukade-ui.exe** on Windows. The title bar holds four places: Sessions, Chat, Harnesses and Plugins. Beside them, three buttons that work everywhere open **Search everything**, **Settings** and **Help**. The sidebar lists what each place contains. On a narrow window, the places move to the foot and the sidebar opens from the menu button. Press **Ctrl+K** to find an action by name.

## Run and build

Use the [Windows x64 release](https://github.com/acaprino/mukade/releases/latest). Run the installer or extract the entire ZIP to a writable local directory. Keep **mukade.exe**, **mukade-chat.exe**, **vago.exe**, **mukade-plugin-cli.exe**, its compatibility alias **muro.exe**, **mukade-plugins.exe**, **mukade-synthesis.exe**, the desktop program and its resources together. The window needs WebView2.

By default, the programs share a folder called `mukade-data` beside them. To choose another one, set `MUKADE_DATA_DIR` to an absolute path before starting any of the programs. For chat, choose a private folder outside Git repositories and synchronized locations such as OneDrive.

This guide also ships as `README-desktop.md`. The [online manual](https://github.com/acaprino/mukade/tree/main/docs/usage) covers the command line. Contributors can follow the [build instructions](https://github.com/acaprino/mukade/blob/develop/docs/development.md).

## The window

Open **Help** or press **F1** to read the offline manual even if the command line is unavailable. Use the index to search across guides, or the document's search field to step through matches on the current page. Narrow windows show **Index** to reopen the index. Interactive examples prepare PowerShell and Bash commands for you to review and copy. They never run commands. Press **F1** again to return to your previous view.

Use **Ctrl+K** to find commands available in the current view and **Shift+?** for shortcuts. **F6** moves through regions. Arrow keys, Home, End and Page Up or Page Down navigate the focused list or reader. **Esc** leaves a field or goes back one step, from the conversation to the overview and the list. Choose light, dark or system appearance from the command palette. Open **Settings** with **Ctrl+,** to inspect this installation.

## Find a conversation

1. Open **Sessions**. Choose an installation in the sidebar, then a project folder. **All** includes every listed project. Check **Unknown** if the agent saved no folder.
2. Filter the list by title, folder or ID. Expand a parent to see forks and subagents. For a profile kept elsewhere, press **+** above the list, choose **Scan folder** and select its containing directory.
3. Select a row. The pane beside the list shows its **Overview**: folder, date, parent, work on disk and rooms. The store path is under **Technical details**. Press **Enter**, or choose **Conversation**, to read it. Expand individual tool calls or switch to **Raw** to inspect saved records. **D** switches between the overview and the conversation. The overview or the conversation stays shown while you move through the list. From **Raw** or **Ask**, another session opens on its conversation.
4. Press **T** to switch between recent turns and all turns. The conversation opens at the end and refreshes a live session when its file changes. Wait for the current turn to finish before making a copy.

Where the window has no room for both, the list and the session take turns. **Sessions** or **Esc** leads back to the list.

## Multilingual search

Type a topic in your own language, even when the answer is in another language. Try searching Help for agent permissions or exporting a session. A result can share the meaning of your query without sharing a word. Review the surrounding text before acting on a match.

| Where | What to search |
| --- | --- |
| **Help** (F1) | Use the index for topics, commands and examples across all guides. Enter opens the first result. **Find in document** looks for text on the current page. |
| **Sessions** | Filter titles, IDs and folders in the selected installation. Matching rows keep their position in the tree. Open a session to search its content. |
| **Conversation** | Press **Ctrl+F** to search the loaded turns, including tool calls and results. With the focus in the list, it filters the sessions. Choose **All** for earlier turns. Use **Enter** and **Shift+Enter** to move through matches in relevance order. Expand collapsed blocks to read them. |
| **Chat** | Search the sidebar for a room by name, ID or topic. Press **Ctrl+F** in Conversation or Replay to search events. Combine a topic with member and event filters. Matches stay in chronological order. Clear the query to restore the full view. |
| **Search everything** (Ctrl+Shift+F) | Search guides, room names, members, messages, session listings across installations and the loaded conversation. Select a group for more results. Open a result with the arrow keys and **Enter**. |

Double quotes limit results to a phrase, ignoring case and accents. For example, try `"mukade chat rooms"`. IDs, switches and paths work best as literal text. The global search uses a snapshot of up to 20 rooms for messages, prioritizing open rooms. It searches the first page of each room by meaning, plus events already loaded in the active room. It can also find literal message text beyond that page. Open a room to search its loaded history.

Search runs locally. A background worker combines BM25 keyword ranking with the bundled [multilingual Potion model](https://huggingface.co/minishlab/potion-multilingual-128M). Keyword results are available while the model loads and if it fails to load. No provider, API key or Internet connection is needed. The index lives in memory. Long blocks use a limited excerpt for meaning. For a literal search of complete records beyond the reader preview, use `mukade dump --stream` and search its output locally.

## Ask about a session

Open the **Ask** tab of a session, choose an installed Claude Code, OpenCode or Pi and select how many recent turns to include. Mukade takes visible prompts and answers from the loaded turns, up to 16,000 characters. It leaves out tool calls, results, attachments, reasoning blocks and raw records. A follow-up can include the preceding question and a portion of the answer from the same harness.

Expand **Exact text to send** to check for private information. **Edit question** returns to the draft. **Send once** runs the selected harness with tools disabled in a separate ephemeral session. The provider may retain the text and charge for the request. The original conversation stays unchanged. Questions, answers and feedback stay with their session until you close the window.

## Copy a session to a different harness

Select a readable session and choose **Hop**. A hop creates a separate native session. Worktree changes, dependencies and logins stay on the original machine.

1. Choose the destination installation. Use **More options → Folder** when the checkout has a different full path. The destination model, provider and version can be supplied here if detection failed.
2. Start with **none** for compaction. **Portable** reuses a saved summary and the following turns. **Summary** asks the source model for a new summary and can cost money. **Native** adds a destination compaction record where supported.
3. Check the plan. Include subagents if you need their individual transcripts. Select all branches for supported histories. A fork listed as a separate session needs its own hop.
4. Leave the prompt blank to stop after the write. A prompt starts the destination agent after the transfer. Review the project and permissions before asking the agent to act.
5. Confirm the hop once. Wait for the receipt before closing the window.

The receipt gives the **new ID**, location, resume command and any losses. Inspect converted tools, omitted entries and standalone subagents. **A second copy** means this unchanged source was already written to that destination. **Show in sessions** opens the new row. **Resume in terminal** starts an interactive agent where available. DeepSeek Harness provides a headless command you can copy and complete with a task.

If the app reports an uncertain outcome, reload the destination and check the new ID or path first. A failed prompt or child write can leave a valid parent session behind.

## Move to another computer

### Export a session

Open the **⋯** menu of the session and use **Export** or **Export as…** to save a Mukade JSON document. Treat it as sensitive. Transfer the document and the project files separately. On the other machine press **+** above the list, choose **Import document**, select the document and installation, and set **Folder** to the local checkout. Check the receipt just as you would after a hop.

## Work on disk and Start in…

A **hosted** row can represent a Codex conversation stored on ChatGPT. An **unreadable** row may be an index entry whose file is gone. In either case Mukade cannot copy the conversation.

When a local folder exists, look at **Work on disk** in the overview. Look for uncommitted changes and commits absent from known remote branches. The check uses local Git information, so its remote view is only as recent as the last fetch.

Choose **Start in…** to review an editable handoff note. Add the task goal, decisions and outstanding checks yourself. **Start** saves the note under `handoffs` in the data folder and opens the selected harness in the project directory with a prompt to read it. This starts a new conversation and may contact a provider.

## Chat

1. Choose **Chat**, start the service and create a room. In another terminal, `mukade chat status` should report the same data directory.
2. Choose **Launch agent**, the harness and a working folder. Both settings join immediately. **Start now** is the default and may use credits. **Wait for an @mention** starts the first model turn only when someone addresses this agent. Read the proposed command. Codex and Hermes may require a separate trust step.
3. Join from the window as a peer or lead to write as the user. Check **To** before sending. Press **Enter** to send or **Shift+Enter** for a new line. A lead can address instructions to workers.
4. Follow messages and task status in **Conversation**. **Members** shows [agent status](usage/chat.md#agent-status-in-members) and linked sessions. A direct message to a lead or peer shows **No reply** after a minute. A joined host can use **Retire member** to revoke the agent's room access. **Rejoin** recovers the window's own stale membership. The update suggestion prepares an editable draft. Feedback on a message stays in this window.
5. In **Swarm**, select an agent to inspect its role and permissions. Arrows show direct exchanges, assignments and observations. A joined host can choose a new role for an active agent in an open room. Review the change before applying it. Room roles do not change the agent's local tool permissions.
6. Follow a task or message arrow to **Replay**. Press **J** or **K** to step through events, drag the slider or start playback. **Show in chat** returns to the selected message. An observation arrow selects the observer and shows the time of its latest acknowledgment. Observed session contents stay out of the graph.

Closing a room preserves its history and allows reopening. Deleting a room removes its history after confirmation. Stopping the service leaves rooms and messages on disk. A remote member can send room content to its API provider.

## Harnesses

Press **Ctrl+Shift+N** for [Quick launch](usage/harnesses/README.md#quick-launch). Choose a system or portable copy, search **All recent** or **This harness**, or browse to another folder. Hold **Alt** in search to view folders and harnesses in **Matrix**. Choose **CLI settings → Flag guide** to review native arguments and their effects. Pin a working setup to **F2**, **F3** or **F4**. Choose **Save as defaults** only for options you want on every Quick launch of that harness.

Use **All copies** in the sidebar to compare versions, status and the program Mukade runs. Select a column heading to sort. Narrow windows show a list. **Needs attention** and **Portable** filter the same list. **By harness** shows cards with the standard store and other installations. Select a copy in either view to see its location, profile, login information and other programs sharing that profile. **Check for updates** reads upstream feeds. A failed feed leaves the latest version unknown.

- **Scan → A folder…** finds custom stores and registers portable copies. **Scan → This computer** covers a wider area and can be stopped. **Forget copy** removes a registration for a missing folder.
- **Install**, **Update** and **Repair** show a plan. Close affected sessions and read the paths before confirming. **History** lists recent maintenance events.
- **Clean** removes the listed disposable data. **Reset** permanently erases a profile, including sessions and local logins. Uninstalling a portable copy deletes its entire folder. Back up the profile and pause plugin sync before destructive changes.

<a id="plugin-synthesis"></a>

## Plugins

The sidebar has four sections. **Library** says which plugin goes to which profile. **Workflows** says when their skills run. **Projects** builds a plugin from others. **Activity** lists what Mukade did and why.

### Library

Choose **Add harness** to select a profile and **Add plugin** to select a folder, repository or project. **Check source** shows available builds. Select target profiles under **Install on**, choose an update policy and run **Check now**. Review the proposed paths and changes, apply them and inspect **Activity**.

Automatic sync starts off. An open review pauses automatic changes. If you enable **Keep syncing in the system tray**, closing the window can leave sync running. Use **Quit Mukade** to stop it: a sync already under way finishes in the background. Removing a row normally leaves installed copies in place. Check the removal policy before enabling cleanup.

### Plugin workflows

In **Workflows**, select an enabled profile to see its goals and ordered skills. Search by goal, skill or shortcut. **Paused** shows which workflows need attention and why. Open a row to change the goal, its exclusions or the order of its steps. Use **Configure** to [add goals and session rules](usage/projects.md#configure-a-profile-manually). Preview the instructions and approve the changes. For Codex, use **Check now** and apply the plan in **Library**. Other hosts need a compatible SessionStart hook.

### Package projects

Use **Projects** to open an existing `.mp` archive or make a plugin from skills and repositories. Set the authoring agent in **AI settings**, then use **New project** to define the inputs. The agent can read files, run commands and incur charges.

Open only trusted collections. Opening one can install its sources on enabled profiles. Each project opens in **List**. Select an input to see what it contributes or try an example to see its steps. Switch to **Decision graph** to inspect relationships inside the combined package.

Review the sources, decisions and runs. **Harmonize again** asks the agent to reconcile changed inputs. **Rebuild (no AI)** uses existing decisions and advances the plugin version. Test a representative request, then **Export to folder** for one variant or **Install via Plugins** to choose profiles.

## Keyboard shortcuts

| Where | Keys |
| --- | --- |
| Window | **Ctrl+K** commands · **Ctrl+,** settings · **Ctrl+Shift+F** search everything · **Esc** back |
| Views | **C** chat · **M** harnesses · **Ctrl+F** filter where available |
| Sessions | **Enter** open the conversation · **O** scan folder · **R** reload · **D** overview or conversation · **H** hop · **E** export · **I** import · **Shift+R** resume · **S** start in · **Shift+S** launch in the session folder |
| Conversation | **J** / **K** scroll · **G** top · **Shift+G** bottom · **T** turn range |
| Chat | **N** new room · **L** launch agent · **1** conversation · **2** replay · **3** swarm · **J** / **K** next or previous event |
| Harnesses | **U** check for updates · **D** copy details |
| Quick launch | **Ctrl+Shift+N** all harnesses · **Alt+1** Claude Code · **Alt+2** Codex · **Alt+3** OpenCode · **Alt+4** Pi · **Alt+5** Hermes · **Alt+6** DeepSeek · **Alt+7** Antigravity CLI |
| Inside Quick launch | **F1** shortcuts · **Ctrl+F** search · **Ctrl+P** pin setup · **Ctrl+M** Focus or Matrix · **Ctrl+K** actions · **F2–F4** recall a pin · **Enter** in search or **Ctrl+Enter** launch · **Shift+Enter** in search resume or review a hop |

Launch options include `--scan <directory>` (repeatable), `--turns N` (default 50, zero opens all turns) and `--background` for background startup.

## If the window cannot reach a program

Open **Settings → About** and compare the installed paths and versions. Restore the complete release folder, then choose **Retry**. Harnesses may still show Vago's inventory when the main CLI is unavailable. Before upgrading, quit the window and launched agents and stop the chat service. Afterward restart the service and review any trust requests.

[More troubleshooting](https://github.com/acaprino/mukade/blob/main/docs/usage/troubleshooting.md) · [Report a problem](https://github.com/acaprino/mukade/issues/new)
