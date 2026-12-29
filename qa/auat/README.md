# Acceptance tests of the window (AUAT)

What a person does in the released Mukade, written in Gherkin and run by a program. The engine is not here: it is AUAT, the
owner's own tool, kept beside this repository. These files are only what belongs to Mukade.

| File | What it holds |
|---|---|
| `app.mjs` | Which release is tried, how it opens and closes, and the invented conversation it finds |
| `playbook/*.feature` | The cases: `finestra` (window, manual, theme), `sessioni` (conversations), `macchina` (the real mouse) |
| `passi.mjs` | What each sentence of the cases does in the window |

- The program is the released one, downloaded and checked: nothing is compiled. To try another release change `version`.
- Only invented data. No account, no key, no conversation of a person.
- On a person's own computer the run sets `%APPDATA%\dev.mukade.desktop` aside and puts it back: not while Mukade is in use.
- By hand: `desktop_type` writes nothing in Mukade's window, use the clipboard. Closing the app from outside leaves it alive
  without a window: close it with its own button.
