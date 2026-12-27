# Windows test kit

The scripts behind the Windows cases of the [regression plan](../../../docs/verification/harness-regression-plan.md#scripts):
copies, profiles, moves, running sessions and the tray. They drive the real Codex, Claude Code, Pi and OpenCode against the
[mock model](../../../docs/live-tests.md), with the small plugins kept here. Names and comments are in Italian.

They ran on 17 December 2026 from `D:\Mukade Test`. They have not run since they were copied here, and `condivisa.py` has
never run.

## Prepare a test folder

The scripts write homes, profiles and logs beside their own folder. They refuse to start inside a git checkout.

1. Copy what is in this folder to `D:\Mukade Test`. For another path, correct `catena.sh`, `giro_dev.sh` and `tabella.py`.
   `prova.py` and `ui.mjs` look for the checkout in `D:\Projects\mukade`.
2. Check the SHA-256 of the portable zips and unpack them there: 0.1.9 in `programma 0.1.9`, 0.1.8 in `programma`, the build
   under test in a folder of its own.
3. Install the harnesses. These are the versions of 17 December:

   ```powershell
   $env:npm_config_prefix = 'D:\Mukade Test\Profilo È 日本語\npm globale'
   $env:npm_config_cache = 'D:\Mukade Test\npm-cache'
   New-Item -ItemType Directory -Force $env:npm_config_prefix
   npm install --global '@openai/codex@0.178.0' '@anthropic-ai/claude-code@2.1.351' '@opencode/cli@2.5.1' '@earendil-works/pi-coding-agent@1.10.0'
   ```

## Run

```bash
cd "/d/Mukade Test/strumenti-2"
export PROGRAMMA="D:/Mukade Test/<folder of the build>/Mukade"
python -I -X utf8 prova.py modello            # starts the mock model
python -I -X utf8 isolamento.py claude_code   # runs a case
python -I -X utf8 prova.py ferma-modello      # stops the mock model
```

- Without `PROGRAMMA` the build under test is 0.1.9.
- The cases of group 4, and 2.1 to 2.12 on portable copies, need the copies made with 0.1.8: `s4.py crea`, then
  `s4_stato0.py prepara salva`.
- `giro_dev.sh sempre` runs what the kit covers of the [tests to always run](../../../docs/verification/harness-regression-plan.md#tests-to-always-run),
  on the four harnesses or on those named after it. It starts and stops the mock model itself. It has never run.
- `giro_dev.sh uno`, `due`, `tre` and `quattro` run a whole round, one part each.
- `tabella.py "<folder of the build>"` prints the count of each case and every `FAIL`.
- Each verdict is a line of `R019\prove\registro.jsonl`: `PASS`, `FAIL`, `BLOCKED` or `NOTA`. The commands and their output are
  in `comandi.jsonl`. Both can hold the name of the computer and of the user: they are never committed.

## Repeatable VM playbooks (`accounts/`)

[`accounts/`](accounts/README.md) holds the Node 24 and PowerShell VM suite for all seven CLI harnesses and the two read-only
IDEs, pinned in [`accounts/lab-harnesses.json`](accounts/lab-harnesses.json) and checked against Mukade's catalog by
`tests/live_table.rs`:

- [`accounts/PLAYBOOK.md`](accounts/PLAYBOOK.md) — automated plugin lifecycle, maintenance, edge, journal recovery, loopback
  session delivery, `.mp` project archives and WebView2 plugin flows (`test.ps1 -Plugins`), plus the remaining manual checks.
- [`accounts/MP-WINDOWS.md`](accounts/MP-WINDOWS.md) — `.mp` store and deferred-opening benchmarks (`store`, `opening`,
  `project-window.mjs`).
- [`accounts/CONNECTOR-WINDOWS.md`](accounts/CONNECTOR-WINDOWS.md) — remote HTTP protocol matrix, chat startup stream closure,
  installed CLI continuation and local `llama.cpp` GGUF CPU inference (`test.ps1 -Connector`).
- [`accounts/README.md`](accounts/README.md) — VM preparation (`setup.ps1`), folder-tree/WebView2 latency, 30-direction session
  copies (`matrix.mjs`), token-capped OpenRouter relay (`guarded.mjs`) and signed-in account checks.
