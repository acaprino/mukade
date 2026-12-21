# What agy needs to open a conversation database it did not write (2026-11-29)

agy 1.5.19 on Windows 11, installed by winget. The owner gave the go-ahead for this run
(writing into the real store `~/.gemini/antigravity-cli`, with model calls): agy has no variable
that moves its store.

## Answer

A writer is feasible. agy lists a conversation from its `conversations/<id>.db` alone, and
`agy --conversation <id> -p` continues a database written from scratch, with its history.

## Probes

Three databases under new ids, copied into the real store:

| probe | what it held | listed | opened | recalled |
|---|---|---|---|---|
| copy | pond's agy 1.2.0 headless conversation, ids replaced | yes | yes | its first prompt |
| synth | written from scratch: `trajectory_meta`, `trajectory_metadata_blob`, two steps | yes | yes | the word it was told |
| nometa | synth without `trajectory_metadata_blob` | yes | yes | the word it was told |

Each run used `--model gemini-3.8-flash-low --output-format json`; each returned `status:
SUCCESS` and the `conversation_id` asked for.

## The set that was enough

- `PRAGMA user_version = 1`, WAL journal mode, the seven tables with agy's own `CREATE TABLE`
  statements.
- `trajectory_meta`: a new trajectory id, the conversation id, `trajectory_type` 4, `source` 17.
- `steps`, `step_format` 0, `status` 3, the `metadata` column equal to the payload's field 5:
  - user input (type 14): payload `{1: 14, 4: 3, 5: metadata, 19: {2: text, 3: {1: text}}}`;
  - planner response (type 15): `{1: 15, 4: 3, 5: metadata, 20: {1: text, 6: "bot-<uuid>",
    8: text, 12: 2}}`;
  - metadata: `{1: created time, 3: 4 (user) or 2 (model), 12: execution id,
    20: {1: trajectory id, 2: step index (left out at 0), 4: conversation id}}`.
- `trajectory_metadata_blob` (`id` `main`) is not needed to open, but it carries the folder
  (`{1: {1: uri, 3: ""}, 2: time, 3: uuid, 6: conversation id, 7: uri,
  18: "default-cli-project"}`, `uri` as `file:///D:/...`); agy took the summary's
  `workspace_uris` from it.

agy added the rest itself on the first resume: `gen_metadata`, `executor_metadata`, the row in
`conversation_summaries.db` and the `brain/<id>/` folder. A writer creates none of them.

## Cleanup, and what `clean` leaves

`agy conversations clean --dry-run <id>...` matched exactly the three probes; `--yes <id>...`
removed their databases and summary rows. It left their `brain/<id>/` folders, removed by hand
after checking they held only the probes. The store's `conversations/` and `brain/` listings
then equalled the ones taken before the run. Always pass ids: without them `clean` matches
conversations by age or size.

Found later the same day: agy keeps a summary cache of its own (`jetbox_summaries_proto.pb`),
which restored the probes' rows in `conversation_summaries.db` on the next runs. With agy closed,
the cache was put back from the copy taken before the run (it differed only by the probes'
entries) and the rows without a database were deleted. `agy conversations list` then showed the
conversations there were before, and no row came back.

## Not checked

- The interactive window (`agy --conversation <id>` without `-p`).
- Tool steps written by another program (tools travel as text in this round).
- Linux and macOS.
- A conversation mukade itself wrote: the live check of the writer (ticket 06) does it, as
  ADR-0006 requires before the writer is registered.
