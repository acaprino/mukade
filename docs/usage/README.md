# Using Mukade

[First steps](getting-started.md) · [Desktop](../desktop.md) · [Command reference](commands.md) · [Troubleshooting](troubleshooting.md)

Press **F1** in Mukade to open this manual offline. Search for a command, option or error in the index. Press Enter to open the first result. Command results have a copy button. Replace uppercase placeholders and review the command before running it. On narrow windows, choose **Index** to see it again. The search box above the article finds text within the current page. Press **F1** again to return to work.

## Find an example

| What do you want to do? | Start here |
| --- | --- |
| Look up a command and see what it changes | [CLI examples by task](examples.md) |
| Transfer a session or query a model | [PowerShell and Bash recipes](recipes.md) |
| Assign work, change roles or follow an agent | [Swarm walkthrough](swarm.md) |
| Review a plugin or build a package | [Plugin actions and factory commands](plugin-cli.md) |
| Understand a failure before retrying | [Exit codes and recovery](troubleshooting.md) |

## Try a local scan

Try a small directory you own. Enter its path in Help, or replace `{FOLDER}` with a quoted path in a terminal. The preview stays on your computer. Copy the command and run it yourself when ready.

```mukade
mukade scan {FOLDER} --depth 2
```

The result shows recognized installations and any search limits reached. Check the paths for private information before sharing the output.

A **harness** is the program you use to run an agent. Its **store** holds conversations. Its **profile** holds the settings, plugins and login state it uses. A program can run with several profiles, and several installations can share one profile. Check both the executable and the folder before changing either.

## Continue a task

1. [Install Mukade and try a copy](getting-started.md). The example uses a separate Pi store, so you can inspect the result first.
2. [Find the right conversation](finding-sessions.md). Match the full ID, project and last turn. For a very large file, [read only what you need](../reading-large-sessions.md).
3. Choose the operation that fits the material you have.

| You have | You want | Use |
| --- | --- | --- |
| A readable session | A new session in another installation | [Hop](moving-sessions.md#mukade-hop) |
| A readable session | A file you can transfer | [Dump and write](moving-sessions.md#move-a-session-to-another-machine) |
| A long or interrupted session | A smaller or more selective history | [Transfer options](what-travels.md) |
| An unreadable chat and a local checkout | A new agent working from the Git state | [Work and handoff](work-and-handoff.md) |
| A particular agent or portable installation | The right path, ID and resume command | [Harness guides](harnesses/README.md) · [Configuration](configuration.md) |

## Set up the environment

- [Inventory with Vago](vago.md) and [preview an install, update, repair or reset](managing-harnesses.md).
- [Install existing plugins](plugins.md) on selected profiles. Review changes and decide whether to automate updates.
- [Organize native plugins](projects.md) in **Plugins → Workflows**. The same guide covers older plugin archives, registries and store workflows. [Factory CLI](factory.md) lists package commands and their arguments.

## Run agents and models

| To do this | Read |
| --- | --- |
| Start a harness with a prompt, or continue an existing thread | [Ask and models](ask-and-models.md) |
| Compare provider limits offline and save a model profile | [Local model registry](model-registry.md) |
| Send a request to an API or a local model server | [Remote endpoints](remote-models.md) |
| Carry API profiles and their keys, encrypted, to another computer | [Profile vault](remote-models.md#keep-profiles-and-keys-in-the-vault) |
| Allow an API model to use MCP tools and see screenshots | [Tool calls and images](mcp-vision.md) |
| Coordinate local agents, send messages or observe a session | [Chat rooms](chat.md) |
| Invite a model with no tools to a room | [Remote members](chat-remote.md) |
| Connect a desktop client or Rust program | [Automation](automation.md) |

Examples use `mukade` and `vago` on your shell's search path. In PowerShell, when running from the release directory, use `.\mukade.exe` and `.\vago.exe` instead. Replace example IDs, paths and endpoint names with your own. A command that starts an agent can use its permissions, credentials and billing account.
