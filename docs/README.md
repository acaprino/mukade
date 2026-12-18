# Mukade documentation

[Manuale utente in italiano](manuale-utente.md) · [Install Mukade and try a first hop](usage/getting-started.md) · [Desktop guide](desktop.md) · [User manual](usage/README.md) · [Command reference](usage/commands.md) · [Troubleshooting](usage/troubleshooting.md)

## Work in the app

| View | What you can do | Learn more |
| --- | --- | --- |
| Sessions | Find a saved conversation, copy it to another agent or export it for another computer. | [Find and inspect](usage/finding-sessions.md) · [Move and resume](usage/moving-sessions.md) · [Transfer options](usage/what-travels.md) |
| Chat | Put agents in a room and follow messages and assignments. | [Local rooms](usage/chat.md) · [Remote members](usage/chat-remote.md) |
| Harnesses | Find copies, inspect shared profiles and preview maintenance. | [Install and maintain](usage/managing-harnesses.md) · [Vago CLI](usage/vago.md) |
| Plugin Synthesis | Create a plugin, reopen a Muro project or rebuild an adapter. | [Projects and migration](usage/projects.md) · [Factory CLI](usage/factory.md) |
| Plugins | Choose which profiles receive a plugin and when to apply changes. | [Review and sync](usage/plugins.md) |

For a specific agent, use the [harness guides](usage/harnesses/README.md). If a chat has no local transcript, [continue from its Git workspace](usage/work-and-handoff.md).

## Use Mukade in a script

- **Run one prompt.** [Ask an installed harness](usage/ask-and-models.md) or [call an API directly](usage/remote-models.md). [Compare model variants](usage/model-registry.md) and [pass tool images to a model](usage/mcp-vision.md).
- **Read history.** Choose [metadata, clipped text, full entries or an importable document](reading-large-sessions.md). [Configure paths](usage/configuration.md) when multiple profiles share a computer.
- **Build a client.** Use the [JSON request protocol or Rust library](usage/automation.md). See the [development guide](development.md) for builds, tests and packaging.

## Change an integration

| Question | Reference |
| --- | --- |
| Which component owns a behavior? | [Architecture and adapter checklist](architecture.md) |
| How do readers and writers represent a session? | [Interchange specification](session-interchange-spec.md) · [Tool conversion tables](tool-conversion-tables.md) |
| Where does each agent store history? | [Harness catalog](reference/harness-catalog.md) · [Native format notes by harness](harnesses/README.md) |
| Which installation operations have supporting evidence? | [Vago design](vago/superpowers/specs/2026-12-08-harness-app-design.md) · [Harness facts](vago/superpowers/specs/2026-12-08-vago-harness-facts.md) · [Recorded runs](vago/verification/) |
| How do plugin projects and stores work? | [Factory](../factory/README.md) · [Project stores](../factory/docs/project-store.md) · [Factory decisions](../factory/docs/adr/README.md) |
| Which decisions apply? | [Architecture decisions and their status](adr/README.md) · [Repository rules](../AGENTS.md) |

## Check a version or investigate a regression

Start with the [release notes](../CHANGELOG.md) and [recorded harness versions](verification/harness-support.md). The [live test guide](live-tests.md) and [regression plan](verification/harness-regression-plan.md) describe distinct checks. For Windows, see the [checklist](verification/windows-checklist.md) and [Vago and plugin run](verification/2026-12-17-vago-plugins-windows.md).

[Verification records](verification/) describe particular builds and environments. Examples include [cross-application tests](verification/2026-12-10-cross-application.md), [native compaction](verification/native-compaction-live.md), [hosted chats](verification/2026-11-21-hosted-chats-live.md), [ask and models](verification/ask-and-models-live.md) and [MCP images](verification/2026-12-16-mcp-vision.md).

For background, consult the [persistence survey](reference/harness-session-persistence-reference.md), [designs](superpowers/specs/), [implementation plans](superpowers/plans/), [reviews](reviews/), [archive](archive/) and [working notes](../next.md). These describe research, proposals or earlier versions. Use the user manual for current instructions.
