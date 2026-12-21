# PowerShell and Bash recipes

[Manual](README.md) · [Command reference](commands.md) · [Swarm](swarm.md) · [Troubleshooting](troubleshooting.md)

Put `mukade` and `vago` on your path. In Help, fill out each example and pick the tab for your shell. On GitHub, replace each value in braces with a quoted argument. Leave secrets out of shared commands.

## Read only the turns you need

```sh
mukade list claude_code --archived false
```

Choose a finished session, check its working directory and copy the full ID. Inspect metadata first. Then look at a preview with long strings shortened.

```mukade
mukade overview claude_code {SESSION_ID}
mukade dump claude_code {SESSION_ID} --clip 4096
```

`--clip` limits each string. The total can still be large. To look for a word in a [large session](../reading-large-sessions.md), search complete records as they arrive.

**PowerShell**

```powershell
$sid = Read-Host 'Claude Code session ID'
mukade dump claude_code $sid --stream | Select-String -SimpleMatch 'parser'
```

**Bash**

```bash
read -r -p 'Claude Code session ID: ' sid
mukade dump claude_code "$sid" --stream | grep -F 'parser'
```

The filter prints JSON records containing the word. To import the session later, create a complete dump without `--stream` or `--clip`.

## Copy a Claude Code session into a separate Pi store

Open the project folder. Use a short, finished session. Each example creates a temporary destination, reads the receipt and looks up the new ID. Bash uses `jq`.

**PowerShell**

```powershell
$sid = Read-Host 'Claude Code session ID'
$trial = Join-Path ([IO.Path]::GetTempPath()) ("mukade-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $trial | Out-Null
$raw = mukade hop claude_code $sid pi --dest-root $trial --cwd $PWD.Path
if ($LASTEXITCODE -ne 0) { throw "Inspect $trial before retrying" }
$receipt = $raw | ConvertFrom-Json
$receipt.manifest.losses
mukade overview pi $receipt.id --root $trial
```

**Bash**

```bash
read -r -p 'Claude Code session ID: ' sid
trial=$(mktemp -d) && echo "$trial"
if [ -n "$trial" ] && result=$(mukade hop claude_code "$sid" pi --dest-root "$trial" --cwd "$PWD"); then
  printf '%s\n' "$result" | jq '.manifest.losses'
  new_id=$(printf '%s\n' "$result" | jq -er '.id') && mukade overview pi "$new_id" --root "$trial"
else
  printf 'Inspect %s before retrying\n' "$trial"
fi
```

Compare the title, project path and latest prompts. Read [what travels](what-travels.md) if anything is missing. Keep the original. The temporary directory contains a private copy of the conversation.

## Transfer a session to another computer

Choose an unused filename. The exported document can contain paths, source code and tool results. Transfer it over a private channel.

```mukade
mukade dump claude_code {SESSION_ID} --output transfer.json
```

On the second computer, put the document in your working directory and check the Pi profile first. This creates a session there.

```sh
mukade write pi transfer.json --cwd .
```

Look for the returned ID in `mukade list pi`. Add `--children` on both sides when the harnesses support it. See [transfer options](what-travels.md) for branches.

## Continue from a checkout without a transcript

Use a Codex ID with an accessible working directory. `work` inspects Git. `handoff` writes a note and proposes a launch command.

```mukade
mukade work codex {SESSION_ID} --json
mukade handoff codex {SESSION_ID} claude_code
```

Review local changes and the note first. Adding `--run` starts a process with the agent's usual permissions and configuration. Restore a missing checkout before starting. [Work on disk](work-and-handoff.md).

## Ask an agent without tools

Configure Pi and its provider first. This request can use a remote model and incur charges.

```mukade
mukade ask pi {PROMPT} --ephemeral --no-tools --json
```

Read `text` or the reported error. The desktop reader's **Ask** can include an excerpt after you approve it. This example sends only your prompt. [Harness limits](ask-and-models.md).

## Save a local server profile

Start an OpenAI-compatible server and adjust the port if necessary.

```sh
mukade models remote --base-url http://127.0.0.1:11434/v1
```

Replace `MODEL_ID` with a returned ID and `8192` with its real context window. The next command saves configuration to disk.

```sh
mukade endpoints add local --protocol openai-chat --base-url http://127.0.0.1:11434/v1 --model MODEL_ID --context-window 8192
mukade endpoints list
```

```mukade
mukade ask remote --endpoint {PROFILE} --max-tokens 128 --json {PROMPT}
```

Read `ok`, `text` and `truncated`. Increase the output budget if necessary. For an authenticated API, save the profile with `--key-env VARIABLE_NAME`, or seal its key in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) with `--vault --key-stdin`. A vault profile needs `MUKADE_VAULT_PASSPHRASE` in the terminal that runs the command. Keep the key itself out of commands. [Profiles and protocols](remote-models.md).

## Request JSON and call a tool

Save this schema as `answer.json` and choose a profile that supports structured responses.

```json
{"type":"object","properties":{"status":{"type":"string"}},"required":["status"],"additionalProperties":false}
```

```sh
mukade ask remote --endpoint local --schema answer.json --json "Set status to ready"
```

Inspect `structured_via`. Parse the JSON in `text` separately from the outer response. To try a tool, point the next example at a trusted, read-only MCP server. The model can invoke tools and receive their results.

```sh
mukade ask remote --endpoint local --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 1 --json "Read the service status"
```

Review `tool_calls` and `is_error`. Add `--vision` only when the model accepts images and you have permission to share them. [Tool limits](mcp-vision.md).

## Review a plugin sync

```sh
mukade plugins discover
mukade plugins scan
mukade plugins check
```

Inspect `plan.operations`, `plan.warnings`, `plan.blockers` and `errors`. To approve a clear plan, save `{"plan_id":"PLAN_ID"}` in `approval.json` using the exact `plan.id`. Then run `mukade plugins apply --input approval.json`. Review a new plan if anything changes. [Action payloads](plugin-cli.md).

## Inspect a copy before updating it

Identify the copy with `vago list --check-updates --json`. Enter its `target` below to preview the update.

```mukade
vago describe {TARGET} --json
vago update {TARGET} --dry-run --json
```

Review the executable, version, folder and shared profiles. Replace `--dry-run` with `--confirm PLAN_ID` only for the reviewed plan. Request a fresh preview if the plan expires. [Maintenance and recovery](managing-harnesses.md).

## Read the inventory from a script

`mukade serve` accepts one JSON object per line. Each example sends one request and closes stdin.

**PowerShell**

```powershell
'{"id":1,"op":"harness_inventory","args":{}}' | mukade serve
```

**Bash**

```bash
printf '%s\n' '{"id":1,"op":"harness_inventory","args":{}}' | mukade serve
```

The first line reports `schema` and `version`. Match each subsequent reply by `id`. When `ok` is false, inspect `error.kind` and `error.message` even if the process exited with zero. [Protocol and Python client](automation.md).
