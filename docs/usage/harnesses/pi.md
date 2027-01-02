# Pi

[Compare harnesses](README.md) · [Native format](../../harnesses/pi.md)

Pi is a convenient destination for a [trial hop](../getting-started.md). Mukade can write the JSONL file and read it back without starting a model. Running the new session still requires Pi and its configured provider.

```powershell
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
mukade list pi
$session = Read-Host 'Full Pi session ID'
mukade dump pi $session --all-branches --output .\tree.json
```

## Quick launch

Press **Alt+4** to open `pi` in the selected folder. Choose at most one project trust option. The session and tool options are independent. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `no-approve` | `--no-approve` | Ignore project-local files that require trust. |
| `approve` | `--approve` | Trust project-local files for this run. They may include executable extensions. This is a project trust decision, separate from tool permissions. |
| `no-session` | `--no-session` | Keep this session in memory. It will be absent from the saved session list. |
| `no-tools` | `--no-tools` | Start with tools disabled. |

See the [Pi command-line reference](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/cli.md). Checked with `pi --help` in 1.12.0.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Sync a Pi package

1. In **Plugins → Library → Add harness**, choose **Pi**. Set **Configuration folder** to the full path of an existing agent directory (usually `.pi/agent` under your home folder). Use separate folders that do not overlap. A portable launcher must match its own profile.
2. In **Add plugin**, choose a trusted, self-contained [Pi package](../../harnesses/pi.md#which-inputs-reach-pi) from a folder, a supported Git repository or a built `.mp`. For [pinned sources](../../harnesses/pi.md#pinned-pi-sources), enter `npm:@scope/name@1.2.3` or `git:host/owner/repo@commit` with the full commit. Use **Check source** and look for **Pi** under **Included**. Select only the intended profile under **Install on** and save.
3. Choose **Check now → Review**. Verify the profile path and version before applying. Check again for **In sync**. Leave [automatic cleanup](../plugins.md#explicit-cleanup-policy) off while inspecting existing installations.
4. From a neutral folder, run `pi --agent-dir "C:\QA\Pi A" list` with your actual agent directory. Repeat the command without `list` to open Pi on the same profile, or use `/reload` there. Check the expected command in completion. A listed package can still have disabled resources or a missing dependency.

**Pi missing from Add harness?** Check the existing columns first. Mukade hides profiles already listed.
For a standard Windows npm installation, choose **Another harness, by hand → Pi** and use the full
paths to `.pi\agent` in your home folder and `npm\pi.cmd` under your roaming AppData folder.
Searching works during a sync. Saving can wait for that sync to finish.

**Already installed through Pi?** Look under **Installed, not in your list**. Use **Add to my list** for a local folder. For a matching npm or Git declaration, check the pinned source first. Choose **Adopt as** to let Mukade replace the declaration with a managed local copy.

Use [Pi's filters](https://github.com/earendil-works/pi/blob/v1.12.0/packages/coding-agent/docs/packages.md#select-package-resources) to disable selected resources. Set `"autoload": false` on a package to load only what you explicitly enable. Leave the entry in place and use **Check now** to record the change. If the entry disappears, [review the filters](../../harnesses/pi.md#what-check-and-apply-protect) before restoring. With an older receipt all four resource types start off. Enable only the ones you want. Extensions run code with Pi's permissions.

**Restore missing or disabled managed copies** can restore an unchanged, unfiltered Pi package. If the files have changed, automatic recovery also needs **Install and update selected plugins**. Leave updates off to review the new build first.

## Find the right file

Mukade looks in `sessions/` under the selected agent directory. Pi sessions saved elsewhere with `--session-dir`, `PI_CODING_AGENT_SESSION_DIR` or `sessionDir` can be absent. Read a known standalone log with `mukade dump pi x --from-file PATH`. Pi also supports source-model summaries from a file.

## Resume in Pi

The receipt's headless form is `pi -p --session FILE "What remains?"`. Pass the session **file path**. The project path inside the transcript matters. Moving a portable folder does not rewrite it. Restore the original checkout location when necessary.

Pi can retain a branch tree and native compaction. A branch that would change the active leaf can be dropped. Set `--dest-protocol` only when you know what Pi's provider uses for reasoning replay.

## Ask or join a room

`mukade models pi` lists configured choices. Select a model ID with `mukade ask pi --model MODEL_ID "Explain this design"`. A separate agent directory can still share resources such as user skills. With `--no-tools`, Pi must support the required switches and the selected history must be compatible. [Chat launch](../chat.md) loads a temporary extension for the session.
