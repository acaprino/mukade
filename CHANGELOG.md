# Changelog

One section per release, newest first: `## <version>` and what changed for whoever uses the app. The section of the
version the files hold is the release's notes on GitHub; the pull request into main is refused without it.

## 0.0.1

- `mukade ask <harness> <prompt>` sends one prompt to a harness's own program, headless, and prints its answer, as
  text or as JSON with the session it was kept in, the model the harness reports, the tokens and cost it counted.
  Choose the model, provider, effort and session, keep nothing in the harness's store with `--ephemeral`, offer no
  tools with `--no-tools`, pass any other setting after `--`. Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent,
  DeepSeek Harness and Antigravity CLI can be asked; an option a harness cannot honour is refused, never dropped.
- `mukade models [<harness>]` lists the models a harness can be asked to use: Codex, OpenCode and Pi list their
  own, Claude Code's documented aliases come from mukade's catalog. Without a harness, every installed one.
- `mukade harnesses --json` says for each harness whether it can be asked (`ask`) and where its models come from
  (`models`).
- `ask` reports the tokens of the run alone, a continued Codex or Hermes session included, with the cache's reads
  and writes apart from the input. Stopping mukade (Ctrl+C, `SIGTERM`) stops the harness and everything it
  started, and cleans up after it (`kind: interrupted`). A session can be continued from any folder (Pi too); an
  OpenCode session id its store lacks is refused instead of answered in a new conversation; `--no-tools` leaves
  no MCP tool to Claude Code or OpenCode.
- The numbering starts again from 0.0.1: the earlier releases (1.x) were withdrawn and their downloads are gone.
