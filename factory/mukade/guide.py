"""Render an offline release guide from explicit catalog data, without classification."""
from __future__ import annotations

from datetime import datetime, timezone
from html import escape
from hashlib import sha256
import json
from .custom_instructions import provenance_ids
from pathlib import Path
import re

from .core import (catalog_source_ids, parse_router, read_json_object, validate_capabilities_and_router,
                   validate_plugin_identity)
from .credentials import USED_BY, declared_credentials, in_order
from .delivery import (allows_empty_catalog, discovery_errors, load_delivery, session_text, unregistered_active_hooks,
                       validate_delivery)
from .entries import load_entries
from .factory import prompts_dir
from .routing import (catalog_digest, catalog_entries, resolve_selection, selection_step_id, step_capability,
                      validate_classification, validate_stack)
from .sources import NO_LICENSE, parse_capabilities
from .system_section import injected_text


GUIDE_TEMPLATE = Path(__file__).with_name("guide.html")
GRAPH_VENDOR = Path(__file__).with_name('vendor') / 'cytoscape'


# Keep the optional translation for imported packages separate from Mukade's English UI.
_ITALIAN = json.loads(GUIDE_TEMPLATE.with_name("guide.it.json").read_text(encoding="utf-8"))
_I18N: dict[str, dict[str, str]] = {
    "en": {
        "lang": "en",
        "meta_desc": "Navigable map of intents and capabilities for this release.",
        "page_title": "Release map",
        "skip": "Skip to graph",
        "controls_aria": "Graph controls",
        "paths": "Paths",
        "intents": "Intents",
        "intent_label": "Declared catalog intent",
        "intent_opt": "Choose an intent",
        "reset": "Reset",
        "graph_aria": "Navigable capability graph",
        "scroll_aria": "Capability graph, scrollable",
        "canvas_aria": "Interactive graph. Drag to pan, scroll to zoom. Keyboard: arrows, plus and minus; Tab reaches nodes.",
        "nodes_aria": "Graph nodes",
        "status_init": "Click a node for details.",
        "noscript": "The interactive graph requires JavaScript. The complete catalog is available below.",
        "how_h2": "How the coordinator works",
        "catalog_h2": "Complete catalog",
        "sources_h2": "Release sources",
        "close_aria": "Close details",
        "role_label": "Responsibilities:",
        "intents_h3": "Intents and activation",
        "intents_note": "The AI evaluates the desired outcome and context. These intents are not keyword triggers.",
        "excludes_label": "Exclusions and boundaries",
        "no_excludes": "No additional exclusion declared.",
        "stack_h3": "Technical constraints",
        "no_stack": "No stack constraint declared. Activation still requires explicit AI selection.",
        "prec_h3": "Precedence and collaboration",
        "after_label": "Declared prerequisites (after)",
        "no_after": "No prerequisite declared: can be selected directly.",
        "succ_label": "Capabilities declaring this prerequisite",
        "no_succ": "None. Completion does not automatically trigger later steps.",
        "needs_label": "Conditional prerequisites (needs): judged per task by the AI",
        "only_if": "Only when:",
        "none_declared": "None declared.",
        "prec_note": "Arrows indicate precedence, not automatic triggers. A completed step is skipped only when all its outputs are recorded in the active map.",
        "same_role_label": "Other capabilities sharing this role: mutually exclusive",
        "no_same_role": "No other capability shares this role.",
        "conflicts_label": "Explicitly declared conflicts",
        "no_conflicts": "No conflict declared; this does not guarantee semantic compatibility.",
        "outputs_h3": "Outputs and work handoff",
        "no_outputs": "No output declared.",
        "reads_label": "Outputs of other capabilities used when recorded (reads)",
        "from_word": "from",
        "no_reads": "None declared: works from the request and project.",
        "outputs_note": "Each output has a single owner in a plan. Handoff to downstream steps is explicit in recorded_outputs.",
        "tools_h3": "Required tools",
        "no_tools": "No tool declared.",
        "req_word": "required",
        "opt_word": "optional",
        "hooks_h3": "Operational hooks and triggers",
        "no_hooks": "No hook adopted in the catalog. Does not cover uninspected upstream files.",
        "event_word": "Event:",
        "action_word": "Action:",
        "policy_word": "Policy:",
        "no_hook_tools": "No tool declared for this hook.",
        "hooks_note": "A hook with policy active is registered by the release on the hosts listed under Release sources. Any other hook is passive metadata: the host checks tools, permissions and conditions. The guide neither installs nor runs anything.",
        "delivery_h4": "Delivered as",
        "form_capability": "on-demand capability",
        "form_always-on": "text in every session",
        "form_hook": "active hook",
        "form_mcp-server": "MCP server registered by the plugin",
        "form_package-tool": "tool of the package's MCP server",
        "form_command": "command the user types",
        "commands_h3": "Commands the user types",
        "commands_note": "The model is not offered them. Each INSTALL.md says how its host types them, or why it carries none.",
        "form_dropped": "not carried",
        "always_on_h3": "Text added to every session",
        "always_on_note": "characters, paid by every session on hosts that register it.",
        "wirings_h3": "Hooks registered by the release",
        "checks_h3": "Verification checks",
        "no_checks": "No check declared.",
        "intent_checks_label": "Checks a step with this intent answers:",
        "checks_note": "Listing checks is not proof of passing results.",
        "full_instr_summary": "Complete instructions and provenance",
        "examples_summary": "Illustrative paths in text",
        "no_cap_exec": "no capability is executed.",
        "unification_summary": "Catalog unification decisions",
        # JS runtime strings
        "root_label": "AI Choice",
        "root_access": "AI Choice: workflow, commands and sources",
        "show_details": "show details",
        "needs_tap_mid": " requires ",
        "needs_tap_if": " first only when: ",
        "reads_tap": "Data that can flow: ",
        "other_intents": "Other intents",
        "constraint_prefix": "Constraint: ",
        "rel_prereq": "Prerequisites",
        "rel_dep": "Direct dependents",
        "cond_prereq_prefix": "Conditional prerequisite: ",
        "cond_only_if": " — only when: ",
        "rel_reads": "Can consume outputs from (when recorded)",
        "rel_feeds": "Its outputs can feed",
        "rel_role": "Same role: mutually exclusive",
        "rel_conflicts": "Declared conflicts",
        "full_card": "Full specification",
        "no_extra": "No additional detail available.",
        "sel_example": "Selected example",
        "graph_lib": "Graph library",
        "rel_meta": "Release metadata",
        "gen_at": "Generated: ",
        "cat_digest": "Catalog digest: ",
        "status_ex": "Example: ",
        "status_steps": " steps",
        "status_clarify": "clarification required",
        "status_none": "no active capability",
        "status_intent": "Intent: ",
        "status_caps": " capabilities",
        "status_idle": "Drag a node to move it, drag background to pan, scroll to zoom. Click a node for details.",
        "no_examples": "No illustrative path in this release.",
        # The panel of API keys, rendered into the page and never into the script's data (keys_ prefix)
        "keys_h2": "API keys",
        "keys_note": "The tools of this package read these environment variables. This page lists their names, never a key.",
        "keys_first_h3": "Get these first",
        "keys_then_h3": "Then, in this order",
        "keys_all_h3": "All keys",
        "keys_col_env": "Variable",
        "keys_col_service": "Service",
        "keys_col_unlocks": "What it unlocks",
        "keys_col_need": "Need",
        "keys_col_used": "Used by",
        "keys_required": "required",
        "keys_optional": "optional",
        "keys_route": "How it is received:",
        "keys_used_sources": "Sources:",
        "keys_used_capabilities": "Capabilities:",
        "keys_used_tools": "Tools:",
        "keys_none": "—",
    },
    "it": _ITALIAN["labels"],
}


def _workflow_html(lang: str, command_escaped: str) -> str:
    if lang == "it":
        return _ITALIAN["workflow"].replace("{command}", command_escaped)
    return (
        '<p>The host AI interprets the request and project context, compares intents and exclusions, and selects capabilities. '
        'It never uses keyword matching to pick a skill.</p>'
        '<p>Grey lines connect the AI choice node to capabilities with no unconditional prerequisites: they are available entry points, '
        'not steps to run all at once. Solid blue arrows indicate unconditional <code>after</code> prerequisites. '
        'Dashed orange arrows indicate conditional prerequisites (<code>needs</code>): the label summarizes the condition in at most 5 words; '
        'click the arrow or target node to read the full condition judged per task by the AI. Data flow (<code>reads</code>) is hidden in '
        'the base view because it depends on the chosen workflow: selecting a path reveals solid green arrows where a producer precedes a '
        'reader; selecting an intent reveals dashed green arrows showing potential data handoffs.</p>'
        '<p>One capability executes at a time, with a single owner per output; conflicting capabilities and incompatible variants are '
        'rejected before execution. Prerequisites are skipped only when all declared outputs are already recorded.</p>'
        '<details><summary>AI decision outcomes</summary>'
        '<p><code>selected</code>: runs the validated path. Single-step tasks run directly when no map is active; multi-step plans confirm first.</p>'
        '<p><code>needs_clarification</code>: asks targeted questions and stops. <code>no_match</code>: reports unsupported scope and stops.</p>'
        '<p><code>classification-required</code>: returns prompt and catalog so the host AI can author a classification JSON.</p></details>'
        f'<details><summary>Commands</summary><pre><code>/{command_escaped}\n'
        'python mukade.py plan --compact --task "&lt;task&gt;" --project "&lt;project&gt;"\n'
        'python mukade.py plan --task "&lt;task&gt;" --project "&lt;project&gt;" --classification-json &lt;json&gt; --confirm\n'
        'python mukade.py resume --project "&lt;project&gt;"</code></pre>'
        '<p>The host passes JSON as the coordinator tool payload or as a CLI argument. For mapped steps, submit outputs and verification checks atomically with the step binding:</p>'
        '<pre><code>python mukade.py step --project "&lt;project&gt;" --map-id &lt;map_id&gt; --capability &lt;capability&gt; --step-json &lt;json&gt;\n'
        'python mukade.py complete --project "&lt;project&gt;" --map-id &lt;map_id&gt;</code></pre>'
        '<p>To replace an active map: supply a fresh classification with <code>plan --new</code>. The browser executes no commands.</p></details>'
        '<details><summary>Tools, hooks and precedence</summary>'
        '<p><code>stack:*</code> tokens express technical compatibility, not keyword triggers. The host checks tool availability and permissions. '
        'A hook is registered by the release only when delivery.json declares it active; every other hook is passive metadata. The guide executes nothing.</p></details>'
    )


def _graph_library() -> tuple[dict, str]:
    """Embed the reviewed local browser dependency and its full license offline."""
    metadata = json.loads((GRAPH_VENDOR / 'manifest.json').read_text(encoding='utf-8'))
    bundle = (GRAPH_VENDOR / 'cytoscape.min.js').read_bytes()
    license_bytes = (GRAPH_VENDOR / 'LICENSE').read_bytes()
    if (sha256(bundle).hexdigest() != metadata['sha256'] or
            sha256(license_bytes).hexdigest() != metadata['license_sha256']):
        raise ValueError('Guide graph library or license differs from its reviewed pin')
    script = bundle.decode('utf-8')
    if '</script' in script.lower():
        raise ValueError('Guide graph bundle cannot be safely embedded inline')
    return metadata, script


def _text(value: object) -> str:
    return escape(str(value), quote=True)


def _items(values: list[str], empty: str) -> str:
    if not values:
        return f'<p class="empty-value">{_text(empty)}</p>'
    return '<ul>' + ''.join(f'<li>{_text(item)}</li>' for item in values) + '</ul>'


def _cap_links(identifiers: list[str], empty: str) -> str:
    if not identifiers:
        return f'<p class="empty-value">{_text(empty)}</p>'
    return '<ul>' + ''.join(
        f'<li><a href="#cap-{_text(identifier)}">{_text(identifier)}</a></li>'
        for identifier in identifiers
    ) + '</ul>'


def _capability_html(cap: dict, catalog: list[dict], tr: dict[str, str]) -> str:
    """Display declared fields and relationships; do not derive semantic additions."""
    identifier = _text(cap['id'])
    peers = [other['id'] for other in catalog if other['role'] == cap['role'] and other['id'] != cap['id']]
    successors = [other['id'] for other in catalog if cap['id'] in other['after']]
    conflicts = [other['id'] for other in catalog if other['id'] != cap['id'] and
                 (other['id'] in cap['conflicts'] or cap['id'] in other['conflicts'])]
    constraints = tr['no_stack'] if cap['when'] == '—' else cap['when']
    parts = [
        f'<details class="capability" id="cap-{identifier}" data-capability="{identifier}">',
        f'<summary><span class="cap-title">{_text(cap["title"])}</span><code>{identifier}</code></summary>',
        '<div class="cap-body">',
        f'<p><strong>{_text(tr["role_label"])}</strong> {_text(cap["role"])}</p>',
        f'<h3>{_text(tr["intents_h3"])}</h3>',
        f'<p>{_text(tr["intents_note"])}</p>',
    ]
    for intent in cap['intents']:
        parts.extend([
            f'<h4><code>{_text(intent["id"])}</code></h4>',
            f'<p>{_text(intent["description"])}</p>',
            f'<p><strong>{_text(tr["excludes_label"])}</strong></p>',
            _items(intent['excludes'], tr['no_excludes']),
        ])
        if cap.get('intent_checks'):
            parts.extend([f'<p><strong>{_text(tr["intent_checks_label"])}</strong></p>',
                          _items(cap['intent_checks'][intent['id']], tr['no_checks'])])
    parts.extend([
        f'<h3>{_text(tr["stack_h3"])}</h3>', f'<p>{_text(constraints)}</p>',
        f'<h3>{_text(tr["prec_h3"])}</h3>',
        f'<p><strong>{_text(tr["after_label"])}</strong></p>',
        _cap_links(cap['after'], tr['no_after']),
        f'<p><strong>{_text(tr["succ_label"])}</strong></p>',
        _cap_links(successors, tr['no_succ']),
        f'<p><strong>{_text(tr["needs_label"])}</strong></p>',
        _items([f"{need['capability']} — {need['label']}. {tr['only_if']} {need['when']} ({need['reason']})" for need in cap.get('needs', [])],
               tr['none_declared']),
        f'<p>{_text(tr["prec_note"])}</p>',
        f'<p><strong>{_text(tr["same_role_label"])}</strong></p>',
        _cap_links(peers, tr['no_same_role']),
        f'<p><strong>{_text(tr["conflicts_label"])}</strong></p>',
        _cap_links(conflicts, tr['no_conflicts']),
        f'<h3>{_text(tr["outputs_h3"])}</h3>', _items(cap['outputs'], tr['no_outputs']),
        f'<p><strong>{_text(tr["reads_label"])}</strong></p>',
        _items([f"{key} — {tr['from_word']} {next((other['id'] for other in catalog if key in other['outputs']), '?')}"
                for key in cap.get('reads', [])],
               tr['no_reads']),
        f'<p>{_text(tr["outputs_note"])}</p>',
        f'<h3>{_text(tr["tools_h3"])}</h3>',
    ])
    if not cap['tools']:
        parts.append(f'<p>{_text(tr["no_tools"])}</p>')
    for tool in cap['tools']:
        requirement = tr['req_word'] if tool['required'] else tr['opt_word']
        parts.append(f'<p><strong>{_text(tool["name"])} ({_text(requirement)})</strong><br>{_text(tool["purpose"])}</p>')
    parts.append(f'<h3>{_text(tr["hooks_h3"])}</h3>')
    if not cap['hooks']:
        parts.append(f'<p>{_text(tr["no_hooks"])}</p>')
    for hook in cap['hooks']:
        parts.extend([
            f'<p><strong>{_text(tr["event_word"])}</strong> {_text(hook["event"])}<br>',
            f'<strong>{_text(tr["action_word"])}</strong> {_text(hook["action"])}<br>',
            f'<strong>{_text(tr["policy_word"])}</strong> {_text(hook["policy"])}</p>',
            _items(hook['tools'], tr['no_hook_tools']),
        ])
    parts.extend([
        f'<p>{_text(tr["hooks_note"])}</p>',
        f'<h3>{_text(tr["checks_h3"])}</h3>',
        _items([f"{name} — {tr['only_if']} {cap['check_conditions'][name]}" if name in cap.get('check_conditions', {})
                else name for name in cap['checks']], tr['no_checks']),
        f'<p>{_text(tr["checks_note"])}</p>',
        f'<details class="instructions"><summary>{_text(tr["full_instr_summary"])}</summary>',
        f'<pre class="source-body">{_text(cap["body"])}</pre></details>',
        '</div></details>',
    ])
    return '\n'.join(parts)


def _public_source(source: dict) -> dict:
    """What the guide shows of a source: its name, pin, licence, copyright and public web address."""
    public = {key: source[key] for key in ('id', 'pin', 'release', 'commit', 'copyright') if key in source}
    public['license'] = source.get('license') or NO_LICENSE
    url = str(source.get('repo_url') or '')
    if url.startswith('https://'):  # a local checkout path never reaches the page
        public['repo_url'] = url
    return public


def _sources_html(sources: list[dict], delivery: dict | None = None, tr: dict | None = None, *,
                  system_prompt: str | None = None) -> str:
    """Pins and, when the package records them, the AI-authored delivery decisions. Nothing is derived here."""
    delivery, tr = delivery or {}, tr or _I18N['en']
    parts = ['<div class="source-list">']
    for source in sources:
        pin = source['pin']
        revision = source.get('release', '') if pin == 'release' else pin
        parts.extend([
            '<article class="source-entry">',
            f'<h3>{_text(source["id"])}</h3>',
            f'<p>{_text(source["license"])} · {_text(revision)}</p>',
            f'<p><code>{_text(source["commit"])}</code></p>',
        ])
        if source.get('repo_url'):
            link = _text(source['repo_url'])
            parts.append(f'<p><a href="{link}" rel="noopener noreferrer">{link}</a></p>')
        if source.get('copyright'):
            parts.append(f'<p>{_text(source["copyright"])}</p>')
        decisions = [d for d in delivery.get('decisions', []) if d['source'] == source['id']]
        if decisions:
            parts.append(f'<details><summary>{_text(tr["delivery_h4"])}</summary>')
            for item in decisions:
                targets = ' → ' + ', '.join(item['targets']) if item['targets'] else ''
                parts.append(f'<p><strong>{_text(tr["form_" + item["form"]])}{_text(targets)}</strong><br>'
                             f'{_text(item["content"])}<br>{_text(item["reason"])}</p>')
            parts.append('</details>')
        parts.append('</article>')
    custom = delivery.get('custom_instructions')
    if custom:
        for path, sha in custom['files'].items():
            parts.extend(['<article class="source-entry">', f'<h3>{_text(path)}</h3>',
                          f'<p><code>{_text(sha)}</code></p>'])
            for item in delivery.get('decisions', []):
                if item['source'] == path:
                    targets = ' → ' + ', '.join(item['targets']) if item['targets'] else ''
                    parts.append(f'<p><strong>{_text(tr["form_" + item["form"]])}{_text(targets)}</strong><br>'
                                 f'{_text(item["content"])}<br>{_text(item["reason"])}</p>')
            parts.append('</article>')
    text = system_prompt if system_prompt is not None else (delivery.get('always_on') or '')
    if text:
        parts.extend([
            '<article class="source-entry">', f'<h3>{_text(tr["always_on_h3"])}</h3>',
            f'<pre class="source-body">{_text(text)}</pre>',
            f'<p>{len(text)} {_text(tr["always_on_note"])}</p>', '</article>',
        ])
    if delivery.get('hooks'):
        parts.extend(['<article class="source-entry">', f'<h3>{_text(tr["wirings_h3"])}</h3>'])
        for wiring in delivery['hooks']:
            matcher = f' ({wiring["matcher"]})' if wiring['matcher'] else ''
            parts.append(f'<p><strong>{_text(wiring["host"])} · {_text(wiring["event"] + matcher)}</strong> → '
                         f'{_text(wiring["capability"])}<br><code>{_text(" ".join(wiring["run"]))}</code></p>')
        parts.append('</article>')
    if delivery.get('commands'):
        parts.extend(['<article class="source-entry">', f'<h3>{_text(tr["commands_h3"])}</h3>',
                      f'<p>{_text(tr["commands_note"])}</p>'])
        for command in delivery['commands']:
            hint = f' {command["argument_hint"]}' if command.get('argument_hint') else ''
            parts.append(f'<p><strong><code>{_text(command["name"] + hint)}</code></strong> → '
                         f'{_text(", ".join(command["capabilities"]))}<br>{_text(command["description"])}<br>'
                         f'{_text(command["task"])}</p>')
        parts.append('</article>')
    parts.append('</div>')
    return '\n'.join(parts)


# The style of the panel of API keys. It is added to the page only when the package declares credentials, so the
# page of a package that declares none stays what it was, to the byte (the template holds its placeholder, empty).
_KEYS_STYLE = """
    .keys{max-width:1000px;margin:0 auto;padding:18px 25px 6px}
    .keys>h2{font-size:22px;margin-bottom:6px}
    .keys-note{font-size:12px;color:var(--muted)}
    .keys h3{font-size:13px;margin:16px 0 8px}
    .keys ol{list-style:none;margin:0;padding:0}
    .keys ol li+li{margin-top:0}
    .keys-first{display:grid;grid-template-columns:repeat(auto-fit,minmax(250px,1fr));gap:10px}
    .keys-first li{padding:12px 14px;background:var(--white);border:2px solid var(--blue);border-radius:9px}
    .keys-then{display:grid;gap:7px}
    .keys-then li{padding:9px 12px;background:var(--white);border:1px solid var(--line);border-radius:7px}
    .keys li p{font-size:12px;margin-top:6px}
    .keys-rank{display:inline-block;min-width:22px;height:22px;margin-right:6px;padding:0 5px;border-radius:11px;background:var(--blue);color:#fff;font-size:11px;font-weight:650;line-height:22px;text-align:center}
    .keys-need{display:inline-block;padding:0 7px;border:1px solid var(--line);border-radius:10px;color:var(--muted);font-size:11px;white-space:nowrap}
    .keys-need.is-required{border-color:var(--blue);color:var(--blue)}
    .keys-route{font-size:11px;color:var(--muted)}
    .keys-scroll{overflow:auto;max-height:min(46vh,420px);background:var(--white);border:1px solid var(--line);border-radius:7px}
    .keys table{width:100%;min-width:640px;border-collapse:collapse;font-size:12px}
    .keys th,.keys td{padding:8px 10px;text-align:left;vertical-align:top;border-bottom:1px solid var(--line)}
    .keys th{position:sticky;top:0;background:var(--pale);font-size:11px;white-space:nowrap}
    .keys tr:last-child td{border-bottom:0}
    @media(max-width:640px){.keys{padding:14px 13px 4px}.keys-first{grid-template-columns:1fr}}
    @media print{.keys{max-width:none;padding:0}.keys-scroll{max-height:none;overflow:visible;border:0}.keys th{position:static}.keys-first li{break-inside:avoid}}"""


def _key_need(entry: dict, tr: dict[str, str]) -> str:
    return tr['keys_required'] if entry['required'] else tr['keys_optional']


def _key_route(entry: dict, tr: dict[str, str]) -> str:
    return (f'<span class="keys-route"><strong>{_text(tr["keys_route"])}</strong> {_text(entry["route"])}</span>'
            if entry.get('route') else '')


def _key_used(used_by: dict | None, tr: dict[str, str]) -> str:
    """The lists a credential declares as used_by, one line for each, in a fixed order of the three groups."""
    groups = [f'<span class="keys-used"><strong>{_text(tr["keys_used_" + group])}</strong> '
              + ', '.join(f'<code>{_text(name)}</code>' for name in used_by[group]) + '</span>'
              for group in USED_BY if (used_by or {}).get(group)]
    return '<br>'.join(groups) or _text(tr['keys_none'])


def _key_card(entry: dict, tr: dict[str, str]) -> str:
    """One ranked credential, set apart: its rank, name, service, whether it is required, what it unlocks, how it comes."""
    mark = ' is-required' if entry['required'] else ''
    route = f'<p>{_key_route(entry, tr)}</p>' if entry.get('route') else ''
    return (f'<li><span class="keys-rank">{_text(entry["rank"])}</span> <code>{_text(entry["env"])}</code> '
            f'<strong>{_text(entry["service"])}</strong> <span class="keys-need{mark}">{_text(_key_need(entry, tr))}</span>'
            f'<p>{_text(entry["unlocks"])}</p>{route}</li>')


def _key_row(entry: dict, tr: dict[str, str]) -> str:
    route = f'<br>{_key_route(entry, tr)}' if entry.get('route') else ''
    return (f'<tr><td><code>{_text(entry["env"])}</code></td><td>{_text(entry["service"])}</td>'
            f'<td>{_text(entry["unlocks"])}{route}</td><td>{_text(_key_need(entry, tr))}</td>'
            f'<td>{_key_used(entry.get("used_by"), tr)}</td></tr>')


def _keys_html(credentials: list[dict], tr: dict[str, str]) -> str:
    """The panel of API keys: shown at once, outside the collapsed reference, and only for a package that declares them.

    It displays the declared entries and nothing else: the ones with a rank first in rank order (the first three set
    apart as the ones to get first), then a table of all of them. Nothing is inferred, filtered or reordered except
    by `rank`. Without entries it is the empty string, and the page is the one the package always had.
    """
    if not credentials:
        return ''
    ordered = in_order(credentials)
    ranked = [entry for entry in ordered if 'rank' in entry]
    parts = ['<section class="keys" id="api-keys" aria-labelledby="api-keys-title">',
             f'<h2 id="api-keys-title">{_text(tr["keys_h2"])}</h2>', f'<p class="keys-note">{_text(tr["keys_note"])}</p>']
    for heading, group, name in ((tr['keys_first_h3'], ranked[:3], 'keys-first'), (tr['keys_then_h3'], ranked[3:], 'keys-then')):
        if group:
            parts += [f'<h3>{_text(heading)}</h3>', f'<ol class="{name}">' + ''.join(_key_card(e, tr) for e in group) + '</ol>']
    heads = ''.join(f'<th scope="col">{_text(tr[name])}</th>' for name in
                    ('keys_col_env', 'keys_col_service', 'keys_col_unlocks', 'keys_col_need', 'keys_col_used'))
    parts += [f'<h3 id="api-keys-all">{_text(tr["keys_all_h3"])}</h3>',
              '<div class="keys-scroll" tabindex="0" role="region" aria-labelledby="api-keys-all">',
              f'<table><thead><tr>{heads}</tr></thead><tbody>' + ''.join(_key_row(e, tr) for e in ordered) + '</tbody></table>',
              '</div>', '</section>']
    return '\n'.join(parts) + '\n    '


def _examples(dist: Path, rows: list, capabilities: dict, digest: str, stack_conflicts: list[list[str]] | None = None) -> list[dict]:
    """Validate AI-authored illustrative decisions; never invent example selections."""
    path = dist / 'guide-examples.json'
    document = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(document, dict) or set(document) != {'examples'} or not isinstance(document['examples'], list) or not document['examples']:
        raise ValueError('Guide requires a nonempty examples array in guide-examples.json')
    result = []
    expected = {'title', 'task', 'stack_tokens', 'status', 'selections', 'reason', 'questions'}
    for example in document['examples']:
        if not isinstance(example, dict) or set(example) != expected:
            raise ValueError('Guide example requires title and explicit host-classification fields')
        if any(not isinstance(example[key], str) or not example[key].strip() for key in ('title', 'task')):
            raise ValueError('Guide example title and task must be nonempty strings')
        stack = example['stack_tokens']
        if not isinstance(stack, list) or any(not isinstance(token, str) for token in stack) or len(set(stack)) != len(stack):
            raise ValueError('Guide example stack_tokens must contain distinct strings')
        validate_stack(set(stack), conflict_groups=stack_conflicts)
        decision = {key: value for key, value in example.items() if key != 'title'}
        decision['catalog_digest'] = digest
        context = {key: decision[key] for key in ('task', 'stack_tokens', 'catalog_digest')}
        decision = validate_classification(decision, context, capabilities)
        # Repeated capabilities keep one step each (`<capability>#<n>`), as the runtime plans them.
        steps = resolve_selection(rows, [selection_step_id(selection) for selection in decision['selections']], set(stack),
                                  set(), {key: cap.conflicts for key, cap in capabilities.items()},
                                  conflict_groups=stack_conflicts)
        intents = {selection_step_id(selection): selection['intent'] for selection in decision['selections']}
        result.append({**example, 'path': list(dict.fromkeys(step_capability(step) for step in steps)),
                       'steps': [{'step': step, 'capability': step_capability(step), 'intent': intents.get(step)}
                                 for step in steps]})
    return result


def _examples_html(examples: list[dict], tr: dict[str, str]) -> str:
    parts = [f'<details class="instructions"><summary>{_text(tr["examples_summary"])}</summary>']
    for example in examples:
        parts.extend([f'<h3>{_text(example["title"])}</h3>', f'<p>{_text(example["task"])}</p>'])
        if example['steps']:
            parts.append('<ol>' + ''.join(
                f'<li><a href="#cap-{_text(step["capability"])}">{_text(step["step"])}</a>'
                + (f' <code>{_text(step["intent"])}</code>' if step['intent'] else '') + '</li>'
                for step in example['steps']) + '</ol>')
        else:
            parts.append(f'<p>{_text(example["status"])}: {_text(tr["no_cap_exec"])}</p>')
        parts.append(f'<p>{_text(example["reason"])}</p>')
        if example['questions']:
            parts.append(_items(example['questions'], ''))
    parts.append('</details>')
    return '\n'.join(parts)


def guide_data(dist: Path, plugin: dict, sources: list[dict], *, packaged: bool = True) -> dict:
    """What the guide shows of a package, read from its actual files; the one data model of the release guide
    and of the project view (`mukade factory project info`).

    `dist` is a built release (`packaged`, the default) or a package folder (its delivery document is then
    checked against the owner Markdown folder, and the prompts are the package's own, else the factory's).
    Returns the catalog (each capability with its title, body, checks and check scope), the public side of each
    source, the catalog digest, the resolved illustrative examples and the delivery document the catalog was
    checked against (None without one). The time a page was generated is the page's, not part of this.
    Validates as the build does and raises ValueError on an invalid catalog.
    """
    errors = validate_plugin_identity(plugin)
    if errors:
        raise ValueError('Invalid guide plugin: ' + '; '.join(errors))
    capabilities = parse_capabilities(dist / 'capabilities')
    rows = parse_router(dist / 'ROUTER.md')
    source_ids = catalog_source_ids(sources)
    delivery = load_delivery(dist, packaged=packaged)
    errors = (unregistered_active_hooks(capabilities) if delivery is None
              else validate_delivery(delivery, capabilities, source_ids))
    if errors:
        raise ValueError('Invalid guide delivery: ' + '; '.join(errors))
    entries_doc = load_entries(dist)
    errors = discovery_errors(delivery, entries_doc, capabilities, plugin)
    if errors:
        raise ValueError('; '.join(errors))
    errors = validate_capabilities_and_router(
        capabilities, rows, provenance_ids(source_ids, delivery), plugin_slug=plugin.get('slug'),
        allow_empty=allows_empty_catalog(delivery, capabilities, source_ids),
    )
    if errors:
        raise ValueError('Invalid guide catalog: ' + '; '.join(errors))
    by_id = {cap.id: cap for cap in capabilities}
    catalog = catalog_entries(rows, by_id)
    prompt = ((dist / 'prompts' if packaged else prompts_dir(dist)) / 'classify.md').read_text(encoding='utf-8')
    digest = catalog_digest(catalog, by_id, prompt, delivery)
    manifest_file = dist / 'sources.json'
    stack_conflicts = None
    if manifest_file.is_file():
        m_doc = read_json_object(manifest_file)
        if isinstance(m_doc.get('stack'), dict):
            stack_conflicts = m_doc['stack'].get('conflicts')
    examples = _examples(dist, rows, by_id, digest, stack_conflicts=stack_conflicts)
    for entry in catalog:
        cap = by_id[entry['id']]
        entry['title'] = next((line[2:].strip() for line in cap.body.splitlines() if line.startswith('# ')), cap.id)
        entry['body'] = cap.body
        entry['checks'] = list(cap.checks)
        entry['intent_checks'] = {key: list(names) for key, names in cap.intent_checks.items()}
        entry['check_conditions'] = dict(cap.check_conditions)
    system_prompt = injected_text(session_text(delivery), plugin, capabilities,
                                  entries_doc['entries'] if entries_doc else None)
    return {
        'plugin': {key: plugin[key] for key in ('name', 'slug', 'command', 'version')},
        'capabilities': catalog,
        'sources': [_public_source(source) for source in sources],
        'catalog_digest': digest,
        'examples': examples,
        'delivery': delivery,
        'system_prompt': system_prompt,
    }


def write_release_guide(dist: Path, plugin: dict, sources: list[dict]) -> Path:
    """Read the actual packaged artifacts, then generate the mandatory GUIDE.html."""
    shown = guide_data(dist, plugin, sources)
    lang = plugin.get('language', 'en')
    if lang not in _I18N:
        raise ValueError(f"Unsupported guide language: {lang}")
    tr = _I18N[lang]
    graph_library, graph_script = _graph_library()
    delivery, catalog, examples = shown['delivery'], shown['capabilities'], shown['examples']
    credentials = declared_credentials(delivery)
    public_sources = shown['sources']
    data = {
        'plugin': shown['plugin'],
        'capabilities': catalog,
        'sources': public_sources,
        'catalog_digest': shown['catalog_digest'],
        'generated_at': datetime.now(timezone.utc).isoformat(timespec='seconds'),
        'examples': examples,
        'graph_library': graph_library,
        # The script reads its own strings only: the panel of API keys is rendered into the page, so its strings (and
        # the credentials) never enter the data, and the data of a package that declares none is what it always was.
        'i18n': {name: text for name, text in tr.items() if not name.startswith('keys_')},
    }
    serialized = json.dumps(data, ensure_ascii=False).replace('&', '\\u0026').replace('<', '\\u003c').replace('>', '\\u003e')
    serialized = serialized.replace('\u2028', '\\u2028').replace('\u2029', '\\u2029')
    catalog_notes = (f'<details class="instructions catalog-notes"><summary>{_text(tr["unification_summary"])}</summary>'
                     f'<pre class="source-body">{_text((dist / "ROUTER.md").read_text(encoding="utf-8"))}</pre></details>')
    cmd_escaped = _text(plugin['command'])
    replacements = {
        '__MUKADE_LANG__': _text(tr['lang']),
        '__MUKADE_META_DESC__': _text(tr['meta_desc']),
        '__MUKADE_PAGE_TITLE__': _text(tr['page_title']),
        '__MUKADE_SKIP__': _text(tr['skip']),
        '__MUKADE_CONTROLS_ARIA__': _text(tr['controls_aria']),
        '__MUKADE_PATHS__': _text(tr['paths']),
        '__MUKADE_INTENTS__': _text(tr['intents']),
        '__MUKADE_INTENT_LABEL__': _text(tr['intent_label']),
        '__MUKADE_INTENT_OPT__': _text(tr['intent_opt']),
        '__MUKADE_RESET__': _text(tr['reset']),
        '__MUKADE_GRAPH_ARIA__': _text(tr['graph_aria']),
        '__MUKADE_SCROLL_ARIA__': _text(tr['scroll_aria']),
        '__MUKADE_CANVAS_ARIA__': _text(tr['canvas_aria']),
        '__MUKADE_NODES_ARIA__': _text(tr['nodes_aria']),
        '__MUKADE_STATUS_INIT__': _text(tr['status_init']),
        '__MUKADE_NOSCRIPT__': _text(tr['noscript']),
        '__MUKADE_HOW_H2__': _text(tr['how_h2']),
        '__MUKADE_WORKFLOW_HTML__': _workflow_html(lang, cmd_escaped),
        '__MUKADE_CATALOG_H2__': _text(tr['catalog_h2']),
        '__MUKADE_SOURCES_H2__': _text(tr['sources_h2']),
        '__MUKADE_CLOSE_ARIA__': _text(tr['close_aria']),
        '__MUKADE_TITLE__': _text(plugin['name']),
        '__MUKADE_VERSION__': _text(plugin['version']),
        '__MUKADE_DATA__': serialized,
        '__MUKADE_CONTENT__': '\n'.join(_capability_html(cap, catalog, tr) for cap in catalog) + '\n' + _examples_html(examples, tr) + '\n' + catalog_notes,
        '__MUKADE_SOURCES__': _sources_html(public_sources, delivery, tr, system_prompt=shown['system_prompt']),
        '__MUKADE_KEYS__': _keys_html(credentials, tr),
        '__MUKADE_KEYS_STYLE__': _KEYS_STYLE if credentials else '',
        '__MUKADE_GRAPH_LIBRARY__': graph_script,
    }
    template = GUIDE_TEMPLATE.read_text(encoding='utf-8')
    if any(token not in template for token in replacements):
        raise ValueError('Release guide template is missing required content placeholders')
    rendered = re.sub('|'.join(re.escape(token) for token in replacements),
                      lambda match: replacements[match.group()], template)
    destination = dist / 'GUIDE.html'
    destination.write_text(rendered, encoding='utf-8', newline="\n")
    return destination
