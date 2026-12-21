"""Native package entrypoints for AI-authored policy, without source code or host configuration writes."""
from __future__ import annotations

import json
from pathlib import Path

from .commands import ARGUMENTS


def _write_json(path: Path, value: object) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


def _servers_js(servers: list[dict], package_url: str) -> str:
    """The declared servers as JS data, with the package root of this install in place (ADR-0030).

    Neither host gives a plugin-root variable inside a server entry, so the module resolves its own location.
    """
    return ('const serverRoot = fileURLToPath(new URL(%s, import.meta.url));\n'
            # A function, not a string: replaceAll reads $$, $& and $' in a replacement string.
            'const place = (value) => value.replaceAll("<package_root>", () => serverRoot);\n'
            'const servers = %s.map((server) => ({...server, args: server.args.map(place),\n'
            '  env: Object.fromEntries(Object.entries(server.env).map(([key, value]) => [key, place(value)]))}));\n'
            % (json.dumps(package_url), json.dumps(list(servers), ensure_ascii=True, indent=2)))


_ANCHOR_JS = r'''import { createHash } from "node:crypto";
import { lstatSync, realpathSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
const _MAP_ID_RE = /^[0-9a-f]{32}$/;
const _STEP_REF_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*(?:#[1-9][0-9]*)?$/;

const hash = (data) => createHash("sha256").update(data).digest("hex");
function checkoutState(project, windows) {
  const fileId = (s) => windows ? `${s.ino}:${s.birthtimeNs}` : `${s.dev}:${s.ino}`;
  const folder = fileId(statSync(project, {bigint: true}));
  for (let dir = project; ; dir = path.dirname(dir)) {
    const marker = path.join(dir, ".git");
    const info = statSync(marker, {bigint: true, throwIfNoEntry: false});
    if (info?.isDirectory()) {
      const config = path.join(marker, "config");
      const bytes = statSync(config, {throwIfNoEntry: false})?.isFile() ? readFileSync(config, "latin1") : "";
      const urls = bytes.match(/^[ \t]*url[ \t]*=[^\r\n]*/gim) || [];
      return {
        identity: `${folder}:git:${fileId(info)}:${hash(Buffer.from(urls.join("\n"), "latin1"))}`,
        gitDir: marker,
      };
    }
    if (info?.isFile()) {
      const contents = readFileSync(marker);
      const pointer = contents.toString("utf8");
      const gitDir = pointer.startsWith("gitdir:") ? pointer.slice(7).trim() : "";
      return {
        identity: `${folder}:gitfile:${fileId(info)}:${hash(contents)}`,
        gitDir: gitDir ? path.resolve(dir, gitDir) : undefined,
      };
    }
    if (dir === path.dirname(dir)) return {identity: folder};
  }
}

function activeAnchor(slug, name) {
  try {
    const project = realpathSync.native(process.cwd());
    const windows = process.platform === "win32";
    const checkout = checkoutState(project, windows);
    const key = hash((windows ? project.toLowerCase() : project) + "\0" + checkout.identity);
    const override = process.env.MUKADE_STATE_HOME || process.env.MURO_STATE_HOME;
    const metadata = (name) => statSync(path.join(checkout.gitDir, name), {throwIfNoEntry: false});
    const gitDir = checkout.gitDir && metadata("HEAD")?.isFile()
      && (metadata("objects")?.isDirectory() || metadata("commondir")?.isFile()) ? checkout.gitDir : undefined;
    const parent = override || gitDir || [process.env.TMPDIR, process.env.TEMP, process.env.TMP, tmpdir()]
      .find((candidate) => candidate && statSync(candidate, {throwIfNoEntry: false})?.isDirectory());
    const uid = !override && !gitDir ? process.getuid?.() : undefined;
    const scope = override ? "projects" : uid === undefined ? "workflow-state" : "workflow-state-" + uid;
    const root = path.join(parent, scope);
    if (uid !== undefined) {
      const info = lstatSync(root);
      if (!info.isDirectory() || info.uid !== uid || (info.mode & 0o077) !== 0) return "";
    }
    const file = realpathSync.native(path.join(root, key, slug, "state.json"));
    const relative = path.relative(realpathSync.native(override || gitDir ? parent : root), file);
    if (relative === ".." || relative.startsWith(".." + path.sep) || path.isAbsolute(relative)) return "";
    const raw = readFileSync(file, "utf8");
    const state = JSON.parse(raw);
    if (!state || typeof state !== "object" || state.schema_version !== 2 || state.map_status !== "active"
        || typeof state.map_id !== "string" || !_MAP_ID_RE.test(state.map_id)
        || !Array.isArray(state.plan) || state.plan.length === 0 || state.plan.length > 25
        || !state.plan.every((s) => typeof s === "string" && _STEP_REF_RE.test(s))) {
      return "";
    }
    const outputs = state.outputs === undefined ? {} : state.outputs;
    if (!outputs || typeof outputs !== "object" || Array.isArray(outputs)) {
      return "";
    }
    const count = Object.keys(outputs).length;
    return `Active ${name} map ${state.map_id}: plan ${state.plan.join(", ")} (${count} outputs recorded). Run resume or amend before changing plan.`;
  } catch {
    return "";
  }
}
'''


def write_pi_adapter(root: Path, plugin: dict, has_policy: bool, servers: list[dict] = (), *,
                     reminder: str = "", prompts: dict[str, str] | None = None) -> None:
    """Expose the skills and, when declared, one structured Pi system-prompt section, turn reminder, MCP servers and
    the commands the user types as prompt templates (`prompts`: file stem to Markdown; ADR-0044)."""
    manifest = {"name": plugin["slug"], "version": plugin["version"], "type": "module",
                "pi": {"skills": ["./skills"], "extensions": []}}
    if prompts:
        # With a `pi` manifest Pi loads only the resource types it lists, so the templates are listed.
        manifest["pi"]["prompts"] = ["./prompts"]
        (root / "prompts").mkdir()
        for name, text in prompts.items():
            (root / "prompts" / f"{name}.md").write_text(text, encoding="utf-8", newline="\n")
    if reminder:
        (root / "reminder.md").write_text(reminder, encoding="utf-8", newline="")
    if has_policy or reminder:
        manifest["pi"]["extensions"] = ["./extensions/policy.js"]
        (root / "extensions").mkdir(exist_ok=True)
        section = json.dumps("mukade_policy_" + plugin["slug"])
        rem_section = json.dumps("mukade_reminder_" + plugin["slug"])
        anchor_section = json.dumps("mukade_anchor_" + plugin["slug"])
        if reminder:
            imports = 'import { readFileSync } from "node:fs";\nimport path from "node:path";\n\n'
            reads = (('const policy = readFileSync(new URL("../policy.md", import.meta.url), "utf8");\n' if has_policy else '')
                     + 'const reminder = readFileSync(new URL("../reminder.md", import.meta.url), "utf8");\n\n'
                     + _ANCHOR_JS + '\n')
            body = (
                (f'    event.systemPromptOptions.sections[{section}] = policy;\n' if has_policy else '')
                + f'    event.systemPromptOptions.sections[{rem_section}] = reminder;\n'
                + f'    const anchor = activeAnchor({json.dumps(plugin["slug"])}, {json.dumps(plugin["name"])});\n'
                + f'    if (anchor) {{\n      event.systemPromptOptions.sections[{anchor_section}] = anchor;\n    }} else {{\n      delete event.systemPromptOptions.sections[{anchor_section}];\n    }}\n'
            )
        else:
            imports = 'import { readFileSync } from "node:fs";\n\n'
            reads = 'const policy = readFileSync(new URL("../policy.md", import.meta.url), "utf8");\n'
            body = f'    event.systemPromptOptions.sections[{section}] = policy;\n'
        (root / "extensions" / "policy.js").write_text(
            imports + reads
            + 'export default function packagePolicy(pi) {\n'
            '  pi.on("before_agent_start", (event) => {\n'
            + body
            + '  });\n'
            '}\n', encoding="utf-8", newline="\n")
    if servers:
        manifest["pi"]["extensions"].append("./extensions/mcp.js")
        (root / "extensions").mkdir(exist_ok=True)
        # Pi does not save an extension's servers: they are registered again at every load.
        (root / "extensions" / "mcp.js").write_text(
            'import { fileURLToPath } from "node:url";\n\n'
            + _servers_js(servers, "../skills/" + plugin["command"])
            + '\nexport default function packageServers(pi) {\n'
            '  for (const {name, command, args, env} of servers) {\n'
            '    pi.registerMcpServer(name, {command, args, env});\n'
            '  }\n'
            '}\n', encoding="utf-8", newline="\n")
    _write_json(root / "package.json", manifest)


def _packaged_skills(root: Path) -> list[dict]:
    """Compile only factory-generated SKILL frontmatter; never inspect absorbed source scripts."""
    skills = []
    for path in sorted((root / "skills").glob("*/SKILL.md")):
        text = path.read_text(encoding="utf-8")
        frontmatter, separator, body = text.removeprefix("---\n").partition("\n---\n")
        if not text.startswith("---\n") or not separator:
            raise ValueError(f"Generated skill has no frontmatter: {path}")
        fields = {}
        for line in frontmatter.splitlines():
            key, _, value = line.partition(":")
            if key in {"name", "description"}:
                value = value.strip()
                fields[key] = json.loads(value) if value.startswith('"') else value
        if not fields.get("name") or not fields.get("description"):
            raise ValueError(f"Generated skill needs a name and description: {path}")
        skills.append({"id": fields["name"], **fields, "path": path.relative_to(root).as_posix(),
                       "content": body.strip()})
    return skills


def write_opencode_adapter(root: Path, plugin: dict, has_policy: bool, servers: list[dict] = (), *,
                           reminder: str = "", commands: list[dict] = (), registrations: list[dict] | None = None) -> None:
    """A dependency-free OpenCode V2 plugin: skills, optional outgoing system text, turn reminder, MCP servers and
    the commands the user types (`commands`: name, description and the text sent, with `$ARGUMENTS`; ADR-0044)."""
    _write_json(root / "package.json", {"name": plugin["slug"], "version": plugin["version"],
                                       "type": "module", "exports": {".": "./index.js"}})
    _write_json(root / "skills.json", _packaged_skills(root) if registrations is None else registrations)
    if reminder:
        (root / "reminder.md").write_text(reminder, encoding="utf-8", newline="")
    policy_read = ('const policy = readFileSync(new URL("./policy.md", import.meta.url), "utf8");\n'
                   if has_policy else "")
    reminder_read = (
        'const reminder = readFileSync(new URL("./reminder.md", import.meta.url), "utf8");\n'
        + _ANCHOR_JS
        if reminder else ""
    )
    policy_hooks = '''    const appendPolicy = (event) => {
      if (!event.system.some((part) => part.type === "text" && part.text === policy)) {
        event.system.push({type: "text", text: policy});
      }
    };
    for (const kind of ["context", "compaction", "generate", "title"]) {
      await ctx.session.hook(kind, appendPolicy);
    }
''' if has_policy else ""
    reminder_hooks = f'''    const appendReminder = (event) => {{
      const anchor = activeAnchor({json.dumps(plugin["slug"])}, {json.dumps(plugin["name"])});
      const text = anchor ? reminder + "\\n" + anchor : reminder;
      for (let i = event.system.length - 1; i >= 0; i--) {{
        const part = event.system[i];
        if (part && part.type === "text" && typeof part.text === "string" && part.text.startsWith(reminder)) {{
          event.system.splice(i, 1);
        }}
      }}
      event.system.push({{type: "text", text}});
    }};
    await ctx.session.hook("generate", appendReminder);
''' if reminder else ""
    server_data = _servers_js(servers, "./skills/" + plugin["command"]) if servers else ""
    server_setup = '''    await ctx.mcp.transform((editor) => {
      for (const {name, command, args, env} of servers) {
        editor.set(name, {type: "local", command: [command, ...args], environment: env});
      }
    });
''' if servers else ""
    command_setup = ""
    if commands:
        _write_json(root / "commands.json", list(commands))
        label = json.dumps(plugin["name"])
        command_setup = f'''    try {{
      if (typeof ctx.command?.transform !== "function" || typeof ctx.session?.prompt !== "function") {{
        console.warn({label} + ": this OpenCode offers no command API or prompt handoff, so its commands are not registered");
        return;
      }}
      const commands = JSON.parse(readFileSync(new URL("./commands.json", import.meta.url), "utf8"));
      const marker = {json.dumps(ARGUMENTS)};
      await ctx.command.transform((editor) => {{
        for (const {{name, description, text}} of commands) {{
          editor.add({{name, description, execute: async ({{sessionID, prompt, delivery}}) => {{
            const words = typeof prompt?.text === "string" ? prompt.text : "";
            const offset = text.indexOf(marker);
            const request = {{...prompt, sessionID, delivery, text: text.replace(marker, () => words)}};
            // Prompt attachments carry spans into the user's original text.
            for (const kind of ["files", "agents", "skills"]) {{
              if (!request[kind]) continue;
              request[kind] = request[kind].map((attachment) => {{
                const mention = attachment.mention;
                if (!mention) return attachment;
                return {{...attachment, mention: {{...mention, start: mention.start + offset, end: mention.end + offset}}}};
              }});
            }}
            await ctx.session.prompt(request);
          }}}});
        }}
      }});
    }} catch (error) {{
      console.warn({label} + ": its commands are not registered:", error);
    }}
'''
    path_import = 'import path from "node:path";\n' if reminder else ''
    (root / "index.js").write_text(
        'import { readFileSync } from "node:fs";\n'
        + path_import
        + 'import { fileURLToPath } from "node:url";\n\n'
        'const skills = JSON.parse(readFileSync(new URL("./skills.json", import.meta.url), "utf8"));\n'
        + policy_read + reminder_read + server_data + '\nexport default {\n'
        f'  id: {json.dumps(plugin["slug"])},\n'
        '  async setup(ctx) {\n'
        '    await ctx.skill.transform((editor) => {\n'
        '      for (const skill of skills) {\n'
        '        editor.add({...skill, path: fileURLToPath(new URL(skill.path, import.meta.url))});\n'
        '      }\n'
        '    });\n'
        + policy_hooks + reminder_hooks + server_setup + command_setup + '  },\n};\n', encoding="utf-8",
        newline="\n")
