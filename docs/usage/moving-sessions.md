# Copy, export and resume a conversation

[User manual](README.md) · [Transfer options](what-travels.md) · [Recovery](troubleshooting.md)

| Where will you continue? | Desktop | CLI |
| --- | --- | --- |
| Same installation, same session | Resume | Use the harness's resume command |
| Another installation on this computer | Hop | `mukade hop` |
| Another computer | Export, then Import | `mukade dump`, then `mukade write` |
| A checkout with no readable conversation | Start in… | [`mukade handoff`](work-and-handoff.md) |

## `mukade hop`

A hop reads the selected history, converts it for the destination and creates a new session. It preserves the original session. Any subsequent turns belong to the copy you open. The two histories do not stay synchronized.

```powershell
$source = Join-Path $HOME '.claude'
$target = Join-Path $HOME '.pi\agent'
mukade list claude_code --root $source
$session = Read-Host 'Full Claude Code ID'
mukade hop claude_code $session pi --root $source --dest-root $target --manifest .\transfer.json
```

The example keeps the recorded project folder. Use `--cwd 'D:\work\modules'` when the destination should open another checkout. Set the destination's profile variable when you later run the receipt's command. An explicit `--dest-root` affects this invocation only.

### Rehearse first

Choose a new, empty Pi directory for `--dest-root`. This is a real write into a disposable store. It can also create a local registry record. [Follow the walkthrough](getting-started.md#quick-start) to inspect the copy before using your normal profile.

On desktop, **Hop** shows a plan before writing. Review the destination, the live-session warning, included subagents and forks that must travel separately. For a local conversion, leave the prompt blank and avoid model-generated summaries. Some adapters still invoke the destination's import program.

## Reading the receipt and the manifest

Here is a shortened receipt from the [sample hop](getting-started.md#try-the-same-conversion-from-a-checkout). IDs and absolute paths vary. The four counts are a subset of the full manifest.

```json
{
  "id": "405de4ef-247e-4c28-b068-dd4ee8661691",
  "manifest": {
    "counts": {
      "messages_in": 8,
      "messages_out": 8,
      "tools_omitted": 0,
      "tools_text_form": 2
    },
    "losses": ["tool calls written as text, not translated (2, Agent)"]
  },
  "resume_output": null
}
```

The two `Agent` calls remain readable in Pi. Their original executable form is gone. Equal message counts alone cannot establish that tools, reasoning or attachments survived unchanged.

1. Keep `id` and `location`. Check `manifest.dest` against the intended store. The desktop saves manifests under `manifests/` in its data folder when available.
2. Read `manifest.options`, `counts` and `losses`. Look for unanswered calls, missing results, rewritten IDs, dropped attachments and interrupted turns. Review `children` for standalone copies. The [transfer guide](what-travels.md) explains the choices.
3. Check `manifest.strict` for conversion checks and `manifest.library` for reader and writer versions. Provider acceptance and an actual resume still depend on the target installation.
4. Save the complete receipt when automating. `--manifest` saves just the manifest. Choose a separate new file away from the session stores. A late save error can leave the destination intact.
5. Open the copy before discarding anything. The CLI's `resume` is an argument array. Use each element as one argument in the project directory. Append a prompt where required. `--resume-prompt` starts the destination immediately and places the reply in `resume_output`. This may run tools or incur API charges.

### The hop registry

Mukade records recent copies under `registry/` in its data folder. When a matching copy still exists, `manifest.earlier` identifies it. **A repeated hop normally creates another copy.** A registry warning means Mukade could not record the mapping. It can also affect later links between forks.

For scripts, use [source fingerprints and reserved IDs](automation.md#host-and-automation-options). After an uncertain import, partial child transfer, failed resume or manifest error, [inspect the destination](troubleshooting.md#exit-codes) before repeating the command.

## Move a session to another machine

On the computer with the source, make a **full** export. Use a private transfer folder and a new filename.

```powershell
mukade dump claude_code $session --root $source --output .\session.json
```

Transfer this file securely. It can contain prompts, code, paths, attachments and tool output. Transfer the repository, uncommitted changes and other necessary files separately. Configure the receiving agent there.

## `mukade write`

On the receiving computer, from the folder with the JSON file, choose the destination and a local checkout.

```powershell
mukade write pi .\session.json --root "$HOME\.pi\agent" --cwd 'D:\work\modules'
```

Here `--root` selects the **destination**. Only `hop` takes `--dest-root`. The output is another receipt. Choose branches and summaries at export time. To include subagent sessions, use `--children` on both commands. A clipped preview, a stream of entries and a native transcript cannot substitute for a full Mukade document.

## `mukade document`

To inspect an OpenCode conversion without importing it, supply the destination's project and model information. Replace the three example values with the IDs your installation uses.

```powershell
mukade document opencode claude_code $session --root $source --project-id PROJECT_ID --model-provider PROVIDER_ID --model MODEL_ID
```

This prints the OpenCode document and a conversion report. Use [OpenCode's guide](harnesses/opencode.md) for a native import, or `dump` for a file that `mukade write` can read.
