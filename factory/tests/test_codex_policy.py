"""The generated Codex plugin delivers persistent developer instructions."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

import pytest

from mukade import build_release
from mukade.adapters import write_adapters
from mukade.factory import runtime_source


POLICY = 'Keep the full scope. Quotes " and ${data} are text; café remains intact.'


def prepare(project):
    manifest = json.loads((project / 'sources.json').read_text(encoding='utf-8'))
    manifest['plugin'].update(slug='policy-probe', command='policy-probe', name='Policy Probe')
    (project / 'sources.json').write_text(json.dumps(manifest), encoding='utf-8')
    delivery = {'decisions': [
        {'source': 'demo', 'content': 'Procedure', 'form': 'capability', 'targets': ['x'], 'reason': 'Task-specific.'},
        {'source': 'demo', 'content': 'Working rules', 'form': 'always-on', 'targets': [], 'reason': 'Every task.'},
    ], 'always_on': POLICY}
    (project / 'delivery.json').write_text(json.dumps(delivery), encoding='utf-8')


def test_codex_plugin_declares_instructions_for_every_session_boundary_and_subagent(portable_project, tmp_path):
    prepare(portable_project)
    release = build_release(portable_project / 'sources.json', portable_project, tmp_path / 'release with spaces')
    root = release / 'adapters/codex'
    manifest = json.loads((root / 'plugin.json').read_text(encoding='utf-8'))
    assert manifest['name'] == 'policy-probe'
    assert manifest['extensions']['com.openai']['hooks'] == './hooks/hooks.json'
    hooks = json.loads((root / 'hooks/hooks.json').read_text(encoding='utf-8'))['hooks']
    assert set(hooks) == {'SessionStart', 'SubagentStart'}
    injected = (root / 'policy.md').read_text(encoding='utf-8')
    assert injected.startswith('# Mukade system: Policy Probe\n') and injected.endswith('\n\n' + POLICY)
    [session] = hooks['SessionStart']
    for event in ('startup', 'resume', 'clear', 'compact', 'fork'):
        assert re.fullmatch(session['matcher'], event)
    assert not re.fullmatch(session['matcher'], 'unrelated')
    [child] = hooks['SubagentStart']
    assert 'matcher' not in child
    for event, group in (('SessionStart', session), ('SubagentStart', child)):
        [hook] = group['hooks']
        assert hook['type'] == 'command'
        env = dict(os.environ, PLUGIN_ROOT=str(root))
        command = ([shutil.which('powershell'), '-NoProfile', '-Command', hook['command'] + '; exit $LASTEXITCODE']
                   if os.name == 'nt' else ['sh', '-c', hook['command']])
        result = subprocess.run(command, cwd=tmp_path, env=env, capture_output=True, encoding='utf-8')
        assert result.returncode == 0, result.stderr
        # The Mukade system section first, then the declared policy, as in every host's policy.md (ADR-0037).
        assert json.loads(result.stdout) == {'hookSpecificOutput': {
            'hookEventName': event, 'additionalContext': injected,
        }}
    launcher = root / 'skills/policy-probe/mukade.py'
    for _ in range(2):
        result = subprocess.run([sys.executable, str(launcher), 'session-context'], cwd=tmp_path,
                                capture_output=True, encoding='utf-8')
        assert result.returncode == 0, result.stderr
        assert result.stdout.strip() == injected.strip()
    note = (root / 'INSTALL.md').read_text(encoding='utf-8')
    assert 'developer' in note and 'trust' in note
    assert 'does not register' not in note


def test_codex_root_manifest_names_no_hooks_when_the_adapter_registers_none(portable_project, tmp_path):
    # Every valid release registers a hook (a skill brings the Mukade system section, a package without one has
    # always-on text), so the adapters are written again from a release's own files with nothing to register.
    release = build_release(portable_project / 'sources.json', portable_project, tmp_path / 'release')
    dist = tmp_path / 'nothing registered'
    dist.mkdir()
    for name in ('ROUTER.md', 'NOTICE.md', 'sources.json', 'GUIDE.html', 'guide-examples.json'):
        shutil.copy2(release / name, dist / name)
    for folder in ('capabilities', 'prompts', 'LICENSES'):
        shutil.copytree(release / folder, dist / folder)
    plugin = json.loads((release / 'sources.json').read_text(encoding='utf-8'))['plugin']
    write_adapters(dist, plugin, runtime_source(portable_project), capabilities=[], delivery=None, factory_runtime=False)
    root = dist / 'adapters/codex'
    assert not (root / 'hooks').exists() and not (root / 'policy.md').exists()
    manifest = json.loads((root / 'plugin.json').read_text(encoding='utf-8'))
    assert manifest['name'] == plugin['slug'] and 'extensions' not in manifest
    note = (root / 'INSTALL.md').read_text(encoding='utf-8')
    assert 'com.openai' not in note and '/hooks' not in note
    # The release it was written from registers hooks, names them in the root manifest and says where they load.
    built = release / 'adapters/codex'
    assert json.loads((built / 'plugin.json').read_text(encoding='utf-8'))['extensions'] == {
        'com.openai': {'hooks': './hooks/hooks.json'}}
    assert (built / 'hooks/hooks.json').is_file()
    installed = (built / 'INSTALL.md').read_text(encoding='utf-8')
    assert '`com.openai` extension' in installed and 'before 0.175.0' in installed
    # Only discovery was observed on that client: the note must not claim the hooks ran there.
    assert 'discovered live on Codex CLI 0.177.3' in installed and 'not trusted or run there' in installed
    assert 'run live' not in installed
    assert '/hooks' in installed


def test_broken_session_policy_reports_failure_instead_of_silently_going_missing(portable_project, tmp_path):
    prepare(portable_project)
    release = build_release(portable_project / 'sources.json', portable_project, tmp_path / 'release')
    root = release / 'adapters/codex/skills/policy-probe'
    (root / 'delivery.json').write_text('{broken', encoding='utf-8')
    result = subprocess.run([sys.executable, str(root / 'mukade.py'), 'session-context'], cwd=tmp_path,
                            capture_output=True, encoding='utf-8')
    assert result.returncode != 0
    assert 'delivery' in result.stderr.lower()
    assert not result.stdout


@pytest.mark.parametrize('event', ['SessionStart', 'SubagentStart'])
@pytest.mark.parametrize('policy', ['{"rule":"Preserve scope"}', '[Keep every requested outcome.]'])
def test_hook_output_envelopes_json_looking_policy_as_context(portable_project, tmp_path, event, policy):
    prepare(portable_project)
    delivery_path = portable_project / 'delivery.json'
    delivery = json.loads(delivery_path.read_text(encoding='utf-8'))
    delivery['always_on'] = policy
    delivery_path.write_text(json.dumps(delivery), encoding='utf-8')
    release = build_release(portable_project / 'sources.json', portable_project, tmp_path / 'release')
    launcher = release / 'adapters/codex/skills/policy-probe/mukade.py'
    result = subprocess.run([sys.executable, str(launcher), 'session-context', '--hook-event', event],
                            cwd=tmp_path, capture_output=True, encoding='utf-8')
    assert result.returncode == 0, result.stderr
    output = json.loads(result.stdout)
    assert set(output) == {'hookSpecificOutput'} and output['hookSpecificOutput']['hookEventName'] == event
    assert output['hookSpecificOutput']['additionalContext'].endswith('\n\n' + policy)
