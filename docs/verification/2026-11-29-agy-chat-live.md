# An agy member in a mukade chat room, live (2026-11-29)

agy 1.5.20 on Windows 11; mukade built by CI (Verify run 46258131479, commit `affb37c`). The
owner gave the go-ahead (a few model calls, temporary folders). `MUKADE_DATA_DIR` was a temporary
folder; `MUKADE_AGY_HOME` named agy's store where the service started.

## Run

```
mukade chat start
mukade chat open --name probe
mukade chat join --host --room-id <room> --harness claude_code --role peer --name owner
mukade chat launch antigravity --room probe --listen 150 --max-wakes 1 -- -p "Say READY and the member name mukade chat gave you. Do not call any tool." --model gemini-3.8-flash-low --output-format json
mukade chat send --room-id <room> --member-handle <owner> --recipients antigravity-1 --text "Reply with exactly the word TANGERINE. Do not call any tool."
mukade chat stop
```

The message was sent while the member listened at the end of its first turn.

## Result

- agy joined as `antigravity-1` (the ledger: `join`, then `bind`).
- It answered `READY antigravity-1`, so the introduction injected at `SessionStart` reached the
  model; then `TANGERINE`: the `Stop` hook's wait returned the message and the turn went on.
- Exit 0. Nothing was written in the launch folder's working directory, and
  `~/.gemini/config/mcp_config.json` was unchanged.

This run used the launch kit as it was then (a plugin added with `--add-dir`), since replaced
([workspace order](2026-11-29-agy-hooks.md#workspace-order)).

**Run again with the hooks in the project** (Verify run 46259465221, commit `6b76802`, same
commands): the same result, `READY antigravity-1` then `TANGERINE`. The project's
`.agents/hooks.json` already held a hook of another name: it was kept, the `mukade` entry was
added beside it, and the file held no credential.

## Sending, through `chat connect` (same day, commit `6b76802`)

`mukade chat connect antigravity` against the real `~/.gemini/config/mcp_config.json` (empty);
`agy mcp list` showed `mukade  http  enabled`. A member was launched with
`--settings <file>` holding `{"permissions":{"allow":["mcp(mukade/*)"]}}` (this session only):
in print mode agy denies a tool that needs approval and goes on.

- First try, the prompt forbidding other tools: `chat_send` reached the server and was refused
  (`unknown field`): agy had not read the tool's schema and sent `message` for `text`.
- Second try, free to read the schema: the ledger holds `message antigravity-1 HELLO-FROM-AGY`.
- `chat disconnect antigravity` left `{"mcpServers":{}}`; the empty file was put back.

## The handoff command

`agy -i "Reply with exactly: HANDOFF-OK"`, run without a terminal: a conversation appeared whose
first message was that prompt, answered `HANDOFF-OK`; the process stayed up until stopped. It
recorded **no workspace folder**.

The owner then ran `agy -i "Reply with OK"` in a real terminal (1.5.20), from the home folder: it
answered, the conversation records that folder, and agy added it to `trustedWorkspaces` in
`~/.gemini/antigravity-cli/settings.json`, a file that was not there before. So the missing folder
above came from running without a terminal. A project folder was not tried.

## Cleanup

`agy conversations clean <id>`, its `brain/<id>/` removed, agy's summary cache put back from the
copy taken before (it differed only by this conversation).

## Not checked

The interactive window (its approval of mukade's tools, its folder-trust question, `agy
--conversation <id>`); Linux and macOS.
