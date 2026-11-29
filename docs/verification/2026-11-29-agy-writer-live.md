# The Antigravity writer, live (2026-11-29)

agy 1.5.20 on Windows 11; mukade built by CI (Verify run 46257371220, commit `4e2efc9`). The owner
gave the go-ahead (writing into the real store, one model call).

## Run

```powershell
$env:CLAUDE_CONFIG_DIR = <a scratch store holding fixtures/claude_code/source/c45db7bc…jsonl>
$env:MUKADE_AGY_HOME = "$HOME\.gemini\antigravity-cli"
mukade hop claude_code c45db7bc antigravity --cwd <an empty folder> --resume-prompt "What was my very first request in this conversation? Answer in one short sentence."
```

## Result

- Exit 0. The strict check passed; 2 tool calls travelled as text, 1 reasoning block was dropped.
- The resume ran `agy --conversation <id> --output-format json -p …`; agy answered in the
  conversation mukade wrote (the `conversation_id` check passed) and named the fixture's first
  request (reading `alpha.txt` and `beta.txt`).
- `agy conversations list` and `mukade list antigravity` named the conversation.

This is the condition ADR-0006 sets for registering the writer.

## Cleanup

`agy conversations clean <id>`, then its `brain/<id>/` folder removed; agy's summary cache
(`jetbox_summaries_proto.pb`) put back from the copy taken before the run (it differed only by the
probe's entry). The conversations, `brain/` and summary rows equal the ones before the run.

## Not checked

The interactive window; `--dest-id` against the real store (covered by the tests); Linux, macOS.
