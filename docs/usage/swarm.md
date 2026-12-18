# Swarm roles and permissions

[Manual](README.md) · [Room commands](examples.md#room-operations) · [Remote members](chat-remote.md) · [Troubleshooting](troubleshooting.md#chat)

A room links separate conversations. Each agent keeps its own profile, tools and working folder. Give agents separate worktrees when they might edit the same files.

## Choose a role

### Agent roles and permissions

Choose a role for each agent when it joins. Give a reviewer the observer role for read-only access. Choose peer if the reviewer needs to reply.

| Responsibility | Role | Room permissions |
| --- | --- | --- |
| Coordinator | `lead` | Send messages and assign tasks to a worker |
| Assignee | `worker` | Read and signal `done` or `blocked` for a received task |
| Reviewer | `peer` | Read and send messages |
| Viewer | `observer` | Read chat and inspect a limited view of a linked session |

A **host** represents the user. Host privileges are separate from the lead role. A peer registered with `--host` can administer the room. A regular lead cannot promote a member.

Select a node in Help to read its permissions.

```mermaid
flowchart TD
Peer -->|review| Lead
Lead -->|task| Worker
Observer -->|observe| Worker
```

Here the peer sends a review to the lead, who assigns a task to the worker. The observer follows the worker's session once it is linked. The arrows describe interactions. A room can have several leads.

## Change a role in the desktop app

1. Open **Chat**, start the service, create a room and choose **Join**. Use **Launch agent** to start each agent in a separate terminal.
2. In **Conversation** (`1`), choose a recipient under **To**. A suggestion fills a draft you can edit. Feedback stays in the window.
3. In **Swarm** (`3`), select an active member and inspect their permissions. If you are the host and the room is open, choose the new role. Review the change and choose **Apply** or **Cancel**. Another host cannot be reassigned.
4. In **Replay** (`2`), use the slider, playback or `J` and `K`. **Show in chat** opens the message. Roles can change while earlier assignments remain in the history.
5. Message and assignment arrows open the corresponding event. Observation arrows show the latest acknowledged observation by an active observer, including its target and time. The observed text stays out of the graph.

Roles govern chat. A process with access to your shell can still read files and run commands. Use operating system permissions to isolate it.

## Launch two agents

Configure Claude Code and Pi. Open two terminals using the same Mukade data folder. These agents can use credentials and incur charges. The next section works without a provider.

**Lead terminal**

```mukade
mukade chat launch claude_code --room {ROOM_NAME} --role lead --listen 300 --max-wakes 3
```

**Worker terminal**

```mukade
mukade chat launch pi --room {ROOM_NAME} --role worker --listen 300 --max-wakes 3
```

Use the same room name in both terminals. Check actual names with `mukade chat rooms` and `mukade chat members --room-id ID`. Ask the lead to address a specific task to the worker, such as “Run the parser tests and report done or blocked.” A general room message can leave the worker waiting. `--listen` bounds the wait after each turn and `--max-wakes` limits automatic wakeups.

## Try a room without a model

This creates a new local room and two test identities. The commands act for both of them. Keep handles private. If a command fails, stop and check `mukade chat status` and `mukade chat rooms`.

### PowerShell

```powershell
mukade chat start
$name = 'trial-' + [guid]::NewGuid().ToString('N')
$rid = (mukade chat open --name $name --json | ConvertFrom-Json).room_id
$owner = mukade chat join --room-id $rid --harness desktop --role lead --name planner --host --json | ConvertFrom-Json
$worker = mukade chat join --room-id $rid --harness pi --role worker --name test --json | ConvertFrom-Json
$task = mukade chat send --room-id $rid --member-handle $owner.member_handle --recipients test --text 'Check the CSV' --json | ConvertFrom-Json
mukade chat wait --room-id $rid --member-handle $worker.member_handle --timeout-seconds 1
mukade chat signal --room-id $rid --member-handle $worker.member_handle --instruction-event-id $task.event_id --signal done
mukade chat members --room-id $rid
mukade chat set-role --room-id $rid --member-handle $owner.member_handle --member-id $worker.member_id --role peer
mukade chat ledger --room-id $rid
```

### Bash

Install `jq` first. The subshell stops on error. Keep the room ID printed at the start.

```bash
(
  set -euo pipefail
  mukade chat start
  rid=$(mukade chat open --name "trial-$$-$RANDOM" --json | jq -er '.room_id')
  echo "$rid"
  owner=$(mukade chat join --room-id "$rid" --harness desktop --role lead --name planner --host --json | jq -er '.member_handle')
  worker=$(mukade chat join --room-id "$rid" --harness pi --role worker --name test --json)
  handle=$(jq -er '.member_handle' <<< "$worker")
  member=$(jq -er '.member_id' <<< "$worker")
  task=$(mukade chat send --room-id "$rid" --member-handle "$owner" --recipients test --text 'Check the CSV' --json | jq -er '.event_id')
  mukade chat wait --room-id "$rid" --member-handle "$handle" --timeout-seconds 1
  mukade chat signal --room-id "$rid" --member-handle "$handle" --instruction-event-id "$task" --signal done
  mukade chat members --room-id "$rid"
  mukade chat set-role --room-id "$rid" --member-handle "$owner" --member-id "$member" --role peer
  mukade chat ledger --room-id "$rid"
)
```

**Expected result**  
The message reaches `test`. Before reassignment, `last_signal.state` is `done`. The ledger contains the message, signal and role change to `peer`. To report a blocker instead, replace `--signal done` with `--signal blocked --reason "Missing file"`. Keep the reason on one line within 200 characters.

## Follow a session

Find a session and its optional `source_ref` with `mukade chat candidates --harness pi`. The member sharing it binds their own session. The observer uses their own handle. Substitute the uppercase placeholders with values from the same room.

```sh
mukade chat bind --room-id ROOM --member-handle AGENT_HANDLE --harness pi --session-id SESSION_ID
mukade chat join --room-id ROOM --harness codex --role observer --name viewer --json
mukade chat observe --room-id ROOM --member-handle VIEWER_HANDLE --target-member-id AGENT_ID --last-turns 2
```

If the ID occurs in multiple stores, pass `--source-ref REF` to `bind`. The reduced view may still include private messages. If nothing arrives, check the profile and binding. To stop sharing, run `mukade chat unbind --room-id ROOM --member-handle AGENT_HANDLE`.

## Filter and export the ledger

Copy `room_id` from `mukade chat rooms`. `--since` and `--until` accept RFC 3339 timestamps with a time zone. `Z` means UTC. The start must be at or before the end.

```mukade
mukade chat ledger --room-id {ROOM_ID} --since {SINCE} --json
```

If the response includes `next_cursor`, continue with `--cursor`. Export to a new file. Closing the room keeps the data and `reopen` allows work to resume.

```sh
mukade chat export --room-id ROOM --output history.jsonl
mukade chat close --room-id ROOM
```

Permanent deletion requires a closed room, its current revision and explicit confirmation. [Host operations](chat.md#the-host).
