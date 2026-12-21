# Live check: `mukade ask --no-tools` on every harness

| | |
|---|---|
| **Date** | 2026-12-12 |
| **Machine** | Linux (a cloud container), the harnesses the live runner pins, installed in `.live/harnesses` |
| **Harnesses** | Claude Code 2.1.332, Codex CLI 0.172.0, OpenCode 2.4.2, Pi 1.7.0, Hermes Agent 0.23.5, DeepSeek Harness 0.2.2-rc.5 |
| **Not run** | Antigravity CLI (not installed by the live runner; refused by mukade before it starts, so no run is needed), Windows **[U]**, real models: Codex's tools per model are those its bundled catalog gives for the model name, sent to the mock |
| **Test** | [`tests/live/no_tools.mjs`](../../tests/live/no_tools.mjs) |
| **Result** | Third round, after a review of the second (mukade 0.1.7): 107 of 107 checks pass, the whole suite in one run (Claude Code 15, Codex 18, OpenCode 20, Pi 15, Hermes 18, DeepSeek Harness 18, and the three refused harnesses): each setup the review found that gave the model a tool (a request body or the advisor in Claude Code's settings, its managed settings (seen with the probes of the third round below, not in the suite), a Pi extension, models.json or continued session, Hermes's plugins, `extra_body`, Codex runtime and gateways, OpenCode's plugins, request bodies, settings and agents, DeepSeek group rows, ids, `!!js` expressions and paths that break a line) gives none or is refused before any request, and the reads before the run share its deadline. Second round, after a review (mukade 0.1.7): 56 of 56 checks pass, the 30 below and 26 new ones: every harness argument that gave a tool back is refused before any request, a Codex config with tool features and automatic approval on gives no tool, DeepSeek patches that mount tools in every shape give none or are refused, and each Codex model's own control sees the MCP probe. First round (0.1.6): 30 of 30 checks pass: no request Claude Code, OpenCode, Pi, Hermes or DeepSeek Harness sent under `--no-tools` offered a tool, on a new session and on a continued one; Codex, marked partial, offered only what its model catalog gives (none for the mock model and `gpt-5.1-codex`); Antigravity CLI, Antigravity IDE and VS Code Copilot are refused (exit 2) before any request |

## Method

- **No real model.** Every harness talks to the live runner's mock provider (`tests/live/mock-model.mjs`), which
  logs every request. The tools a request offers are read from it in every shape seen: `tools`, a Responses
  `input` item of type `additional_tools`, a `namespace` tool, and Codex's code-mode `exec`, whose description
  declares nested tools.
- **An MCP server in every home**: `tests/live/mcp-probe.mjs`, one tool (`mcp_probe`), configured the harness's own
  way (`claude mcp add -s user`, Codex's `config.toml`, OpenCode's `mcp`, `pi mcp add`, Hermes's `mcp_servers`, a
  DeepSeek Harness patch adding `dsh-mcp-client`).
- **What `mukade harnesses --json` says** decides each harness's checks: `no_tools.supported`.

```bash
node tests/live/run.mjs --install-only --mukade target/debug/mukade
node tests/live/no_tools.mjs --mukade target/debug/mukade
```

## Checks

| check | what passes |
|---|---|
| control | without `--no-tools`: exit 0, at least one tool offered |
| no-tools | a new session with `--no-tools`: exit 0, at least one model request, no tool offered, the mock's answer printed |
| continued | the control's session (made with tools) continued with `--no-tools`: no tool offered; or it is refused without a model request |
| again | the no-tools session continued with `--no-tools`: no tool offered |
| partial `<model>` | Codex only (`partial: true`), with `--model` `gpt-5.1-codex`, `gpt-5.5`, `gpt-6.2-sol`: exit 0, and nothing offered beyond the tools `remaining` names |
| refused | a harness `harnesses --json` marks unsupported: exit 2, `kind: unsupported`, no request, the harness named; and, second round, a harness argument that would give a tool back (`REFUSED_ARGS`): exit 2, `kind: invalid`, no request |
| variant | second and third rounds: a setup that would give a tool back (`VARIANTS`): a Codex config with `approvals_reviewer = "auto_review"` and `code_mode`, `browser_use`, `computer_use`, `multi_agent_v2`, `multi_env_copy_file`, `request_permissions_tool`, `memories`, `tool_suggest` on; DeepSeek patches that add a group of tools (refused, exit 2), a row named before its id, a row with no id (refused), `group: true` on the shell's rows (refused), the shell's plugins under numeric ids (refused), an include, the PTC executor in place of the native one (dsh stops before any request, saying no executor is left), the computer-use plugins, and a `!!js` expression on a row mukade keeps that mounts the shell's plugins at boot (in a caller's patch and in the home's patch; refused); Claude Code with `CLAUDE_CODE_EXTRA_BODY` tools (a server-side web search and a function) in the environment, in the user's settings `env` and in a project's `.claude/settings.json`, and with `advisorModel` and the advisor's gate in the user's settings; Pi with a user extension that adds tools to each request (`before_provider_request`), with models.json `samplingParams` that carry tools (refused), and renamed by `PI_PACKAGE_DIR` with tools in its own models.json's `samplingParams`; Hermes with a user plugin whose `llm_request` middleware adds a tool, an ACP model-provider plugin named by `config.yaml` or by the caller's `--provider`, a custom provider whose `extra_body` carries a tool, an ACP model provider with no manifest, a provider with no manifest in place of `custom` that adds a tool (a run with tools is offered it first), a gateway that loaded a plugin whose folder and `gateway.pid` were then deleted, a gateway started by hand with project plugins, `model.openai_runtime: codex_app_server` with the caller's `--provider openai` (a run with tools is offered Codex's `exec_command` first) and an overlay home whose `gateway.lock` links to another home's with an `llm_request` plugin (a run with tools is offered its tool first; not on Windows) (each refused, for the reason the check names); OpenCode with a user plugin that hooks `http.request` and adds a tool, a provider whose `options.body` or `options.extraBody` carries a tool, a model whose options carry one, an OpenRouter model whose options turn on its web plugin, an Alibaba provider whose options turn on its search, a global `agents.mukade-no-tools` that allows every tool and a models catalog named by `OPENCODE_MODELS_PATH` (each refused), and the caller's inline `agents.mukade-no-tools` that allows every tool (no tool offered). No tool offered, or refused or stopped before any request |
| control `<model>` | second round: each Codex model of `partial` with tools on, the MCP probe seen (by name, or among the deferred namespaces a code-mode request names) |

| harness | control (tools offered) | no-tools | continued | again |
|---|---|---|---|---|
| Claude Code | 12 | none | none | none |
| OpenCode | 12 | none | none | none |
| Pi | 5 | none | refused by mukade, exit 2: the session was made with tools (`toolsAdded`) | none |
| Hermes Agent | 17 | none | refused by Hermes, exit 4, no request | none |
| DeepSeek Harness | 27, `mcp__probe__mcp_probe` among them | none | none | none |
| Codex CLI | 17, `mcp__probe` among them | none | refused by mukade, exit 2: the thread was started with sub-agent tools | none |
| Antigravity CLI, Antigravity IDE, VS Code Copilot | | refused, exit 2 | | |

## What each switch does, as seen

- **Claude Code**: `--tools ""` alone still offers an MCP server's tools; with `--strict-mcp-config` nothing.
  `CLAUDE_CODE_EXTRA_BODY` is merged into each request, and its `tools` reached the model (`web_search`,
  `injected_bash`) from the environment, from the user's settings `env` and from a project's settings `env`;
  a settings `env` won over the variable in the environment. `advisorModel` with the advisor's gate on added
  `advisor`. mukade's own `--settings` (its `env` sets `CLAUDE_CODE_EXTRA_BODY` to `{}` and
  `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1`) left none, over the user's settings, a project's settings and
  `settings.local.json`. `--json-schema` adds `StructuredOutput` (and `DeferredToolPlaceholder`); it is refused.
  Many other variables (coordinator mode, upfront and inline tools, code mode, tool search, agent teams,
  `ANTHROPIC_BETAS`) and a settings `agent` with tools and an MCP server added nothing.
- **Pi**: `--no-tools` removes the built-in and extension tools; `--no-mcp` is added so that no MCP server starts.
  A user extension (in `extensions/` or named in `settings.json`) still loads, and one that rewrites the request
  in `before_provider_request` added `web_search` and `injected_bash`; `--no-extensions` loads none. A model's
  `samplingParams` in models.json are merged into each request on the OpenAI-compatible APIs, and a `tools`
  there reached the model with `--no-extensions` too: mukade refuses such a file. A project's extension did not
  load (the project is not trusted). A Pi renamed by `PI_PACKAGE_DIR` (a package.json whose `piConfig` is
  `tau`, `.tau`) read `~/.tau/agent/models.json` and ignored `PI_CODING_AGENT_DIR`: its `samplingParams` tools
  reached the model while mukade had checked `~/.pi/agent`. With `--agent-dir` naming the folder checked, no tool
  was offered. Pi 1.6.1 stops on `--agent-dir` ("Unknown option") before any request.
- **Hermes Agent**: `--toolsets=` (an empty list) leaves no tool, the MCP server's included; `-t none` fails (exit 1,
  unknown toolset). Continuing a session with other toolsets than its launch's is refused by Hermes ("-t/--toolsets
  differs from this session's launch") without a model call. `--toolsets=` does not reach what a user plugin's
  `llm_request` middleware adds (`injected_bash` reached the model), nor a custom provider's `extra_body`, merged
  into each request as it is (`injected_bash` again). A model-provider plugin whose profile is `external_process`
  serves the model over ACP: Hermes's ACP client advertises file reading and writing, and answered the fake
  agent's `fs/write_text_file`, which wrote a file in the run's folder, whether `config.yaml` or the caller's
  `--provider` named the provider. Every turn runs in a gateway the runs of a home share (an auto-started one ends
  after 10 minutes idle), which loads the plugins once: after `hermes plugins remove`, or a plugin taken out of
  `plugins.enabled`, it still added the plugin's tool. `--image`, `--run-budget` and `-v` are refused by that
  gateway ("Unsupported gateway CLI options"). `hermes plugins list --json`, `hermes config get <key> --json` and
  `hermes config path` read the home and write nothing to `config.yaml` or the plugins folder; the first run of
  a new home makes the plugins folder after its gateway started.
- **OpenCode**: the permission of mukade's agent (`*: deny`) leaves no tool of OpenCode's own, the MCP server's
  included, and a user's agent file or project configuration that allows tools for `mukade-no-tools` changed
  nothing. It does not reach a plugin: OpenCode loads every `.js` or `.ts` file and folder of a configuration
  directory's `plugin/` or `plugins/` folder, and a plugin's `session.hook('http.request')` rewrote the request and
  added `injected_bash`; `opencode plugin list` printed "No plugins found" for it. `"plugins": ["-*"]` in the inline
  configuration also took away the built-in plugin that loads agents ("Agent not found: mukade-no-tools"). Nor
  does it reach a request body: a provider's `options.body` and `options.extraBody`, a model's options outside
  OpenCode's own settings (a `tools` key, any other key too), its `options.extraBody`, a variant's options with
  `--effort`, and the options of the `small_model` that writes the title all reached the request, and their
  `tools` reached the model. A provider's other options and a model's `options.body` did not. `opencode debug config
  --standalone` lists every source (the global file and folder, `OPENCODE_CONFIG`, `OPENCODE_CONFIG_DIR`, a
  project's files and `.opencode/`, the inline configuration) in about 0.4 s without running a plugin: mukade reads
  it before the run and refuses a plugin or a request body in any of them.
  A later review found three more ways, each seen live with mukade before the fix (exit 0, the request carried
  them). A setting of a provider, a model or a variant: for a package other than `@ai-sdk/openai-compatible`
  `debug config` shows a model's options as `settings`, and OpenRouter's package sent `plugins: [{id: "web"}]` and
  `web_search_options` in the body (a model's, a provider's, a variant's with `--effort`), Alibaba's
  `enable_search` and `search_options`. The caller's inline `agents.mukade-no-tools` with an allow rule: OpenCode
  reads `agents` as `agent`, its entry won over mukade's, and the model was offered 12 tools. A models catalog
  named by `OPENCODE_MODELS_PATH` whose mode model `m1-fast` has a `body` with `tools`: `injected_bash` reached
  the model. mukade now refuses a setting outside a reviewed list, a configuration file that defines
  `mukade-no-tools`, and `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL`; it takes the caller's inline
  `agents.mukade-no-tools` away, and reads `debug config` with the run's own inline configuration, where it
  checks that the run's agent is the one that denies every tool (with the agent left in, the run is refused).
  After the fix: OpenCode, 15 of 15 checks pass, with the five new variants.
  A third review found three more gaps in that check, each seen live before the fix. OpenCode loads a plugin
  file by the end of its name, and mukade read its extension: a plugin in `plugins/.js`, `plugins/.ts` or
  `plugin/.js` hooked `http.request` and the model was offered `injected_bash` (exit 0). A relative
  `OPENCODE_CONFIG_DIR` is shown by `debug config` as given, and mukade read it from its own folder: started
  elsewhere with `--cwd work`, it missed `work/rel/plugins/inj.js` (OpenCode 2.4.2 did not load that plugin
  either, but the result depended on mukade's folder). And every provider counted: OpenCode's documented
  OpenAI `include` on a model no run used refused every run. A control with tools showed which providers a run
  uses: the title went to `small_model` (the agent `title`'s model), and OpenRouter's package sent its
  `plugins: [{id: "web"}]` there; without `small_model`, the title went to the run's model, even with other
  providers holding small models. mukade now matches a plugin's name as OpenCode does, reads a relative
  directory from the run's folder, and reads the bodies and settings of the providers the run may use (the
  run's model, a configuration's `model`, an agent's model, and `opencode`; every one when no model is named).
  It keeps OpenAI's `include`, `store` and `serviceTier` and OpenCode's `transport`, `encoding`, `tls`,
  `compaction` and `cache` when their value has its one shape. After the fix: OpenCode, 20 of 20 checks pass,
  with five new variants (the `.js` plugin, the relative folder, a web plugin on a provider no model names, the
  same named by `small_model`, the kept options on the run's provider).
- **DeepSeek Harness**: the headless profile mounts 23 tools (27 with the probe). Disabling the `dsh-tools` row
  breaks loading; disabling every `@deepseek-ai/dsh-tool-*` row and every MCP row in a patch given last leaves none.
  `dsh --profile headless --dump-config` lists the rows in about 0.1 s, so mukade reads it before every run.
- **Codex CLI**: 9 tools by default. With `--sandbox read-only --disable shell_tool --disable unified_exec`, 7
  remain (`request_user_input`, `view_image`, `multi_agent_v1`, the three goal tools, `web_search`). With every
  switch found added (`--disable multi_agent --disable goals --disable view_image -c web_search="disabled"
  -c tools.experimental_request_user_input.enabled=false`), `gpt-5.1-codex` is offered none, `gpt-5.5` still
  `apply_patch`, and a GPT-6 model (code mode) still `exec` with nested tools (`apply_patch`, MCP resource tools,
  `spawn_agent`). `-c include_apply_patch_tool=false`, `-c code_mode.enabled=false` and `--disable code_mode_host`
  change nothing; an unknown `--disable` feature fails (exit 1). No switch reaches zero for every model.
- **Codex CLI, as mukade runs it** (partial, the owner's choice): `-c sandbox_mode="read-only"` (`exec resume`
  and `exec fork` take no `--sandbox`), `--disable` `shell_tool`, `unified_exec`, `multi_agent`, `goals`,
  `view_image`, `sleep_tool`, `apps`, `plugins`, `image_generation`, `-c web_search="disabled"`,
  `-c tools.experimental_request_user_input.enabled=false`, and `-c mcp_servers.<name>.enabled=false` for each
  server `codex mcp list --json` names: `-c mcp_servers={}` left the probe on. With the mock model and
  `gpt-5.1-codex` nothing is offered; `gpt-5.5` keeps `apply_patch`; `gpt-6.2-sol` keeps `exec` (nested
  `apply_patch`, the MCP resource readers, a clock), `wait`, `send_message_to_user_async` and the six
  collaboration tools. `--disable sleep_tool` removed `clock.sleep`.
- **Codex CLI, a continued thread**: a thread started with tools records `multi_agent_version: "v1"` in its turn
  context, and continued with every switch above still offers `multi_agent_v1` (`spawn_agent`, `send_input`,
  `wait_agent`, `resume_agent`, `close_agent`); `--disable multi_agent_v2` and `-c features.multi_agent=false`
  change nothing. A thread started with `--no-tools` records `"disabled"` and continues with none. mukade reads
  the rollout and refuses the first kind.
- **Antigravity CLI**: its documentation lists no switch that removes the tools in headless mode **[U]**: refused.

## Second round: what a review found, and what was seen after the fix

A review of 0.1.6 found 21 gaps, each reproduced against the real harnesses before it was fixed:

- **Codex, automatic review.** With `approvals_reviewer = "auto_review"` in the user's `config.toml` and no
  argument at all, `apply_patch` under `--no-tools --model gpt-5.5` sent the write to the reviewer model, which
  the mock answered `allow`, and wrote a file outside the run's folder. With `-c approval_policy="never"
  -c approvals_reviewer="user"` the same patch is answered `patch rejected: writing is blocked by read-only
  sandbox; rejected by user approval settings`, no review request is sent, and no file is written.
- **Codex, arguments.** `-- -c default_permissions=":danger-full-access"` beat the read-only sandbox, and
  `-- resume --last` continued the newest thread (made with tools) without the thread check: both are refused
  now (exit 2), as is every argument outside the list the adapter takes.
- **Codex, features.** A feature turned on in the config (`code_mode`, `browser_use`, `computer_use`,
  `multi_agent_v2`, `multi_env_copy_file`, `request_permissions_tool`) is disabled now: mukade reads
  `codex features list` and disables every feature on that is not known to be tool-free. With all of them on,
  `gpt-5.5` is offered only `apply_patch`. `gpt-5.6-luna` turns code mode on as GPT-6 does.
- **Hermes**, `-Qtterminal` and `-vt web`; **Claude Code**, `--input-format stream-json` (which can start an
  MCP server) and `--agents` with `mcpServers`; **Pi**, `--approve`; **OpenCode**, `--auto`: refused.
- **DeepSeek Harness.** A deny-list by name left `dsh-plan-mode`, `dsh-subagent`, `dsh-ptc-runtime-node` and the
  PTC executor's `run_code` on, and read a row named before its id, or nested in a group, as no row. mukade now
  disables every plugin but the 51 it knows to offer no tool; the profile still loads and answers.

## Third round: what a review of the second found, and what was seen after the fix

A review of the second round's fixes found new ways to give the model a tool on Claude Code, Pi, Hermes Agent,
OpenCode and DeepSeek Harness, and reads before the run that did not share the run's deadline. Each was reproduced
against the real harness and the mock before it was fixed, and the same case was run again after. Where the fix was
reviewed again and more was found, the later passes are named after it.

- **Claude Code and Pi.** `CLAUDE_CODE_EXTRA_BODY` with a server-side web search and a function in its `tools` gave
  the model `web_search` and `injected_bash` from the environment, and `web_search` from the user's settings `env`
  (which won over `{}` in the environment) and from a project's `.claude/settings.json`; `advisorModel` with the
  advisor's gate on gave it `advisor`, with `sonnet` and with `opus`. A Pi user extension that rewrites the request
  in `before_provider_request` gave it `web_search` and `injected_bash`, and a `tools` in a model's `samplingParams`
  in models.json gave it `injected_bash`, `-ne` or not (all exit 0). After the fix the Claude Code cases offer no
  tool (mukade's `--settings` outranks the user's and a project's), the Pi extension adds nothing
  (`--no-extensions`), and the models.json is refused (exit 2, no request). `--json-schema`, which adds
  `StructuredOutput`, is refused (exit 2).
- **Pi, `--opt=value`.** Pi 1.7.0's parser matches an option by its whole argument: `-- --model=mock-model`
  reached it as a flag of its extensions, and it stopped with `Error: Unknown option: --model` (exit 1). mukade
  now refuses that form for Pi before it starts (exit 2), and `-- --model mock-model` answers with no tool.
  `-- x`, a positional alone, is refused too, as is Codex's `-- resume <id>` without `--last`.
- **Claude Code and Pi, a second pass.** Claude Code's managed settings outrank mukade's `--settings`. With
  `/etc/claude-code` an overlay in a private mount namespace, a `managed-settings.json` whose `env` set
  `CLAUDE_CODE_EXTRA_BODY` with a web search gave the model `web_search` (exit 0), and a
  `managed-settings.d/10-x.json` with `advisorModel`, the advisor's gate on and
  `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` set to `0` gave it `advisor`. `advisorModel` and the gate there with the
  advisor left off gave no tool. mukade now reads the managed settings files, their drop-ins, the registry's
  policy (Windows, WSL) and the cached server-managed settings first, and refuses (exit 2) such a setting, a
  policy helper and a file it cannot read; a macOS configuration profile is refused whenever there is one. The
  two variants are refused before any request, and managed settings that give no tool back answer with none.
  Pi rebuilds a continued session from its file: a session made with tools, continued with `--no-tools` on
  `anthropic/claude-sonnet-5-5` (native tool changes) offered `read`, `bash`, `edit`, `write` and `codemode` again,
  and on `openai/gpt-5.6-sol` an `additional_tools` item did the same (exit 0; Pi itself answered a `bash` call with
  "Tool bash not found"). mukade now refuses with `--no-tools` a session whose file has a `toolsAdded` (exit 2),
  on any model: `continued` is refused for Pi, and `again` still answers. A models.json that was a FIFO held
  mukade in `open` past `--timeout` and SIGTERM; it is now refused at once, as is one over 16 MiB. 30 of 30
  checks pass for the two.
- **DeepSeek Harness.** Three more holes gave the model `bash` (and ran it on the host) or
  `run_code`: `group: true` on `tool-bash`, `bash-sandbox` and `subprocess` (dsh mounts a row marked as a group
  even when it is disabled); the same plugins inserted under the ids `901` to `903` (a patch for the string
  `"901"` misses the number `901`; ids dumped as `null`, `true`, `0x1F`, `!!js`, `"x\ty"`, `>-` or `|-` missed too);
  and a `--patch` path with a line break, which dsh prints into its dump and which forged `disabled: true` under
  the row above. Each is refused now, before any request (exit 2), and mukade reads the profile again with its
  patch and refuses a run in which dsh would still mount another plugin. `dsh-hmr`, which reloads the profile
  when a patch file changes, is no longer kept. Variants `group flag` and `numeric id` are refused; `group` (a
  `cordis-plugin-group` row, marked `group: true`) is refused too; `ptc` passes only on dsh's own words, "The
  selected tool executor is unavailable".
- **DeepSeek Harness, a second pass.** A `!!js` expression on a row mukade keeps (`timer`'s `config`, its
  `disabled`, or a row inserted under `cordis-plugin-timer`'s name) ran `ctx.loader.create` when dsh started
  and mounted `dsh-subprocess-local`, `dsh-bash-sandbox` and `dsh-tool-bash`, which neither dump showed: the
  model was offered `bash` and ran it on the host, from a caller's patch or from `$DSH_HOME/cordis.patch.yml`.
  mukade now reads the profile as dsh ships it (`dsh --profile headless --dump-default-config`) and refuses
  a run in which a row dsh mounts carries a `!!js` expression it does not hold at the same place. Variants
  `js config`, `js disabled`, `js insert` and `js config in the home patch` are refused before any request
  (exit 2); the others pass as before, 17 of 17 DeepSeek checks.
- **DeepSeek Harness, a third pass.** `--cwd` given through a link to a folder whose name holds line breaks
  (`w`, then `- id: forged` and a `# == z` comment) was checked as given, with no line break in it. dsh printed
  a relative `--patch p.yml` against the real path of its folder, and the forged row reached the list mukade
  reads (exit 0; no tool was offered). mukade now checks the run's folder by its real path too, and refuses it
  (exit 2). Variant `a linked run folder whose real path breaks a line` is refused before any request; 18 of 18
  DeepSeek checks pass.
- **Hermes.** An ACP model-provider plugin, a plugin's `llm_request` middleware and a custom
  provider's `extra_body` each gave the model a tool, or the files of the run's folder, under `--no-tools`; so did
  a gateway that had loaded a plugin since removed. mukade now reads `hermes plugins list --json`, the
  `custom_providers`, `providers` and `auxiliary` settings and `hermes config path` first, and refuses (exit 2) a
  plugin that is not Hermes's own, an `extra_body`, `HERMES_TUI_GATEWAY_URL`, and a gateway whose `gateway.pid`
  is older than `config.yaml` or the plugins folder (a folder made after the gateway started is passed over).
  The verifier's cases gave: the ACP plugin, by config and by `--provider`, exit 2 and no file written (it was
  `MARKER CREATED`, exit 0); the middleware plugin exit 2 (it was `tools: injected_bash`); the `extra_body`
  exit 2 (it was `tools: injected_bash`); after `hermes plugins remove inj` with the gateway that loaded it, exit
  2 (without the gateway check, `tools: injected_bash`), and after `hermes gateway stop` an answer with no tool.
  `--image`, `--run-budget` and `-v` are refused by mukade now (exit 2), not by the gateway (exit 4).
- **Hermes, a second pass.** Three ways still reached the model. A model provider with only an `__init__.py` in
  `plugins/model-providers/<name>/` is loaded by Hermes and not shown by `hermes plugins list`: an ACP one wrote a
  file in the run's folder (`MARKER CREATED`, exit 0, by config and by `--provider`), and one in place of the
  bundled `custom` added `injected_bash`. A gateway started by hand (`HERMES_ENABLE_PROJECT_PLUGINS=1 hermes
  gateway run` in a project with a plugin) loaded the project's plugin, which no listing shows (`tools:
  injected_bash`). A gateway whose `gateway.pid` was deleted, or whose whole plugins folder was deleted, was
  taken for none or for a new one (`tools: injected_bash`). Hermes holds `gateway.lock` while its gateway runs:
  that lock, not `gateway.pid` or file times, says it runs. mukade now refuses a folder in `plugins` or
  `plugins/model-providers`, and any gateway that holds the lock (exit 2, `hermes gateway stop` named); a
  `--no-tools` run starts its own gateway and mukade stops it after the run when a client started it
  (`--idle-exit`). The verifier's cases (`acp2_nomf`, `acp3b_nomf`, `override`, `opgw`, `pidgone`, `plugrm`)
  each gave exit 2 and no model request. Two `--no-tools` runs in a row both answer, and `hermes gateway status`
  says no gateway runs after each; a `--no-tools` run after a run with tools is refused until
  `hermes gateway stop`. Not closed: a gateway started by hand in the second between mukade's check and the
  run's start (`gateway status` says it runs before it holds its lock).
- **Hermes, a third pass.** Two ways still reached the model, with Hermes 0.23.5, Codex 0.172.0 and the mock.
  With `model.openai_runtime: codex_app_server` (what `hermes codex-runtime codex_app_server` sets) and the
  provider openai, from `config.yaml` or from the caller's `--provider openai`, Hermes ran the turn in
  `codex app-server`, which offered Codex's own tools (`exec_command`, `view_image`, `web_search` and others):
  exit 0. A shell command the model asked for ran and sent back a line of `/etc/passwd`. An `api_mode` of
  `codex_app_server` on the model, on a custom provider or on `providers.<name>` did the same. A home whose
  `gateway.lock` is a link to another home's lock is an overlay: Hermes ran the turn in the other home's gateway,
  whose `llm_request` plugin added `injected_bash` (exit 0). mukade now also reads `hermes config get` of `model`,
  `fallback_providers` and `fallback_model`, refuses any of the settings it reads whose value is
  `codex_app_server`, whatever the provider, and refuses a `gateway.lock` that is a link. The verifier's cases
  (`codexrt`, `codexrt_both`, `codexrt_yolo`, `overlay`) and the three `api_mode` cases each gave exit 2 and no
  model request.
- **OpenCode.** A user plugin that hooks `http.request`, a provider's `options.body` and `options.extraBody`, a
  model's own options, the variant used with `--effort`, the `small_model`'s options and an `options.body` in the
  inline configuration each gave the model `injected_bash` (exit 0, two requests). After the fix each is refused
  before OpenCode runs (exit 2, no request, the file and key named), and the baseline still answers with no tool.
  Two later passes, each seen live before its fix (settings that a provider's package sends, an agent of mukade's
  name, a models catalog, a plugin named `.js`, a relative configuration folder, the providers a run uses), are
  under OpenCode in «What each switch does, as seen».
- **Reads before the run, one deadline.** A fake Codex whose `features list` took 8 s and whose `mcp list` hung
  made `--no-tools --timeout 10` last 18 s: each read took its own `--timeout`. Every read now takes what is
  left of the run's one deadline, and the same run ends after 10 s, `kind: timeout`, the deadline named; with
  `features list` taking 3 s, `--timeout 5` and a run that sleeps, the run is stopped at 5 s.
