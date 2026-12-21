// Plan W, Task 1: the write side of a project, as data. The checks of what a person types, the shapes of the requests the runtime reads (compared with the keys of
// crates/plugin-factory/src/project_jobs.rs), the words of the runs, and the fake service's write actions with the refusals of the runtime (fake-transport.js), which every later screen of the
// plan is tested on. Pure data under Node: nothing here renders.
import test from 'node:test';
import assert from 'node:assert/strict';
import type { Job, Plugin } from '../src/plugins/types.ts';
import {
  ADAPTATION_RUN_MINUTES, AI_RUN_NOTE, BUDGET_HINT, CHANGED, DEFAULT_BUDGET, MAX_BUDGET, MOVE_FROZEN_HELP, MOVE_TO_HELP, CODEX_CANNOT, NOT_PROVED, NOT_CANCELLABLE, NO_RELEASE_REPOSITORY, PROJECT_RUN_MINUTES, RELEASE_ABOUT,
  RELEASE_INIT, RELEASE_INIT_HINT, RELEASE_NOTE, REPOSITORY_FIELDS, SAVING_PHASE, VERSION_STEPS,
  agentRefusal, busyReason, canCancel, editBlockedReason, changePayload, checkBudget, checkFolder, checkInputs, checkInstructions, checkRecords, checkRepository, checkSlug, checkSource, checkText,
  defaultStep, deletePayload, editPayload, endedBetween, inputLines, instructionDiff, isFullPath, jobTitle, lastOver, newProjectPayload, newRecordId,
  operationWords, outcomeOf, parseBudget, releasePayload, releasedLine, repositoryOf, runLimit, runningJob, runningOn, slugOf, startedAt, upsertJob,
  EXTRACT_HARNESSES, extractPayload, extractedLine, indexProjectPlugins, ACTIONS_NOTE, activityLine, exporterUpgrade, missingBuilds, rebuildPayload,
  adaptationTitle, costLabel, holdsBudget, runNote, frozenNeedsCommit, moveTarget, newProjectDefaults, phaseWords,
} from '../src/plugins/pages/project/write/jobs.ts';
import { createTransport } from './fake-transport.js';

const BAD_BUDGET = 'The AI budget must be above 0 and at most 100 USD';
const BAD_SLUG = 'The plugin id is lowercase letters and digits joined by dashes, such as my-plugin';
const NOT_A_SOURCE = 'An input is an https:// address or the full path of a folder on this computer';
const keys = (value: object): string[] => Object.keys(value).sort();
/** The changes of an existing project, in the order a menu lists them. */
const CHANGE_OPERATIONS = ['harmonize', 'add_input', 'remove_input', 'move_pin', 'instructions'] as const;
const DIGEST = 'a'.repeat(64);

test('Sync and Plugin Synthesis match an existing project plugin by source, legacy link or verified archive', () => {
  const plugin: Plugin = { id: 'registered', name: 'Registered', policy: 'stable', source: 'https://github.com/example/store', targets: [], distributions: [], pinned_version: '' };
  const project = { id: 'local', path: 'D:/Projects/Fieldnotes/Fieldnotes.mp' };
  const source = { ...plugin, source: String.raw`\\?\D:\projects\fieldnotes\fieldnotes.mp` };
  const linked = { ...plugin, project: 'local' };
  const verified = { ...plugin, resolved_project: { path: project.path.toUpperCase(), digest: DIGEST, harnesses: ['codex'] } };
  assert.equal(indexProjectPlugins([verified, linked, source])(project), source);
  assert.equal(indexProjectPlugins([verified, linked])(project), linked);
  assert.equal(indexProjectPlugins([verified])(project), verified);
  assert.equal(indexProjectPlugins([source])({ id: 'other', path: 'D:/Other/Fieldnotes.mp' }), undefined);
});

// ---------- what a person types ----------
test('the constants are the runtime\'s: the default and the largest budget, and the agent it needs', () => {
  assert.equal(DEFAULT_BUDGET, 5);
  assert.equal(MAX_BUDGET, 100);
  assert.match(CODEX_CANNOT, /^Codex cannot make or change a project: it runs Mukade's work folder read-only/);
  assert.match(NOT_PROVED, /needs Claude Code, Hermes Agent or OpenCode/);
  assert.equal(CHANGED, 'The project file changed since it was opened: open it again and repeat the change');
  assert.deepEqual(VERSION_STEPS.map(s => s.value), ['patch', 'minor', 'major']);
  assert.match(AI_RUN_NOTE, /^Claude Code does it on this computer with its own credentials, and spends at most the budget below\./);
  assert.match(AI_RUN_NOTE, /stops after 120 minutes/, 'the note says the limit of a project run');
  assert.match(AI_RUN_NOTE, /read and write whatever you can/, 'and what the run can reach');
  assert.match(BUDGET_HINT, /settings \(plugins, hooks, instructions\) load into every turn/, 'the budget says what loads into every turn');
  assert.deepEqual([PROJECT_RUN_MINUTES, ADAPTATION_RUN_MINUTES], [120, 30]);
  assert.equal(SAVING_PHASE, 'Building and saving the project');
});

test('a plugin id is kebab-case and not one already listed, in the runtime\'s words', () => {
  for (const good of ['my-plugin', ' my-plugin ', 'x2-y3', 'a', 'a'.repeat(64)]) assert.equal(checkSlug(good), null, good);
  for (const bad of ['My Plugin', '', '   ', '-a', 'a-', 'a--b', 'a_b', 'a b', 'A', 'caffè', 'a'.repeat(65)]) assert.equal(checkSlug(bad), BAD_SLUG, JSON.stringify(bad));
  assert.equal(checkSlug('notes', ['notes']), 'A project for notes is already in your list');
  assert.equal(checkSlug('notes', { projects: ['other'], plugins: ['notes'] }), 'A plugin named notes is already in your list: choose another plugin id');
  assert.equal(checkSlug('notes', { projects: ['other'] }), null);
  assert.equal(checkSlug('notes', []), null);
});

test('the plugin id a name suggests: accents dropped, other runs of characters a dash, at most 64 characters', () => {
  assert.equal(slugOf('Docs Kit'), 'docs-kit');
  assert.equal(slugOf('Caffè Società!'), 'caffe-societa');
  assert.equal(slugOf('  --My_Plugin v2 '), 'my-plugin-v2');
  assert.equal(slugOf('???'), '');
  assert.equal(slugOf('a'.repeat(80)), 'a'.repeat(64));
  assert.equal(slugOf('a'.repeat(63) + ' b'), 'a'.repeat(63));
  assert.equal(checkSlug(slugOf('Docs Kit')), null);
});

test('a text of a field is one line (required, 200 characters, no control character) or a request in words (optional, 4000, plain)', () => {
  assert.equal(checkText('My plugin', 'The project name'), null);
  assert.equal(checkText('   ', 'The project name'), 'The project name is required');
  assert.equal(checkText('two\nlines', 'The project name'), 'The project name must be one line of at most 200 characters');
  assert.equal(checkText('tab\there', 'The author'), 'The author must be one line of at most 200 characters');
  assert.equal(checkText('x'.repeat(201), 'The author'), 'The author must be one line of at most 200 characters');
  assert.equal(checkText('x'.repeat(200), 'The author'), null);
  assert.equal(checkText('\u00e8'.repeat(200), 'The author'), null, 'characters, not bytes');
  assert.equal(checkText('\u{1F600}'.repeat(200), 'The author'), null, 'a character is a code point, not a UTF-16 unit');
  assert.equal(checkText('next\u0085line', 'The author'), 'The author must be one line of at most 200 characters', 'a C1 control character is a control character');
  assert.equal(checkText('', 'The request', true), null);
  assert.equal(checkText('a\nb\tc\r\nd', 'The request', true), null);
  assert.equal(checkText('x'.repeat(4000), 'The request', true), null);
  assert.equal(checkText('x'.repeat(4001), 'The request', true), 'The request must be at most 4000 characters');
  assert.equal(checkText('bell\u0007', 'The request', true), 'The request must be plain text');
});

test('an input is an https address without spaces or the full path of a folder: the runtime\'s source rule', () => {
  for (const good of ['https://github.com/a/b', 'https://github.com/a/b#skills', ' https://github.com/a/b ', 'C:\\Users\\x\\repo', 'C:/Users/x/repo', 'D:\\Progetti\\Caff\u00e8 Societ\u00e0\\skills',
    '\\\\server\\share\\repo']) assert.equal(checkSource(good), null, good);
  for (const bad of ['http://x', 'relative/folder', 'repo', 'C:foo', 'C:', '\\\\', 'HTTPS://github.com/a/b', 'github.com/a/b']) assert.equal(checkSource(bad), NOT_A_SOURCE, bad);
  assert.equal(checkSource(''), 'Where the input comes from is required');
  assert.equal(checkSource('   '), 'Where the input comes from is required');
  assert.equal(checkSource('https://'), "An input's address must be an https:// address without spaces");
  assert.equal(checkSource('https://a b'), "An input's address must be an https:// address without spaces");
  assert.equal(checkSource('https://a\tb'), 'Where the input comes from must be one line of at most 200 characters');
  assert.equal(checkSource('https://' + 'a'.repeat(200)), 'Where the input comes from must be one line of at most 200 characters');
  assert.equal(isFullPath('/usr/x'), true, 'a root passes: the runtime asks the machine it runs on');
  assert.equal(isFullPath('\\\\server\\x'), true);
  assert.equal(isFullPath('C:\\'), true);
  assert.equal(isFullPath('C:foo'), false);
});

test('the folder of a new project is one line and a full path; its inputs are one or more sources, at most 20, none twice', () => {
  assert.equal(checkFolder('D:\\Projects'), null);
  assert.equal(checkFolder('D:/Progetti/Caff\u00e8 Societ\u00e0'), null);
  assert.equal(checkFolder('relative/folder'), 'Choose the folder with its full path');
  assert.equal(checkFolder(''), 'The folder is required');
  assert.equal(checkInputs('https://github.com/a/b\n\nD:\\Skills\\writing\n'), null);
  assert.equal(checkInputs(['https://github.com/a/b', ' D:\\Skills\\writing ']), null);
  assert.equal(checkInputs(''), 'Add at least one input: a project is made from plugins and skills');
  assert.equal(checkInputs(['  ']), 'Add at least one input: a project is made from plugins and skills');
  assert.equal(checkInputs(['https://github.com/a/b', 'http://x']), NOT_A_SOURCE);
  assert.equal(checkInputs(['https://a/b', 'https://a/b']), 'The input https://a/b is named twice');
  assert.equal(checkInputs(Array.from({ length: 21 }, (_, n) => `https://example.org/${n}`)), 'At most 20 inputs at once');
  assert.deepEqual(inputLines('a\r\n\r\n  b  \n'), ['a', 'b']);
});

test('a budget is a plain number above 0 and at most 100', () => {
  for (const bad of ['0', '0.0', '101', '100.5', 'abc', '', ' ', '-1', '1e2', '0x10', '5,5', 'NaN', 'Infinity']) assert.equal(checkBudget(bad), BAD_BUDGET, JSON.stringify(bad));
  for (const good of ['0.5', '5', '100', ' 2 ', '.5', '5.', '0.01']) assert.equal(checkBudget(good), null, good);
  assert.equal(parseBudget(' 2.5 '), 2.5);
  assert.ok(Number.isNaN(parseBudget('abc')));
});

test('the repository of a project: none while the address is empty; else an https address, a branch (main when empty) and a prefix', () => {
  assert.deepEqual(checkRepository(null), {});
  assert.deepEqual(checkRepository({ url: '', branch: 'x\ny', tag_prefix: '' }), {}, 'nothing is checked while there is no repository');
  assert.deepEqual(checkRepository({ url: 'https://github.com/o/r', branch: '', tag_prefix: 'p-v' }), {});
  assert.deepEqual(checkRepository({ url: 'git@github.com:o/r', branch: '', tag_prefix: '' }), { url: 'The repository address must be an https:// address' });
  assert.deepEqual(checkRepository({ url: 'https://x.y/a b', branch: '', tag_prefix: '' }), { url: 'The repository address must be an https:// address' });
  assert.deepEqual(checkRepository({ url: 'https://github.com/o/r', branch: 'a\nb', tag_prefix: 'c\td' }),
    { branch: 'The branch must be one line of at most 200 characters', tag_prefix: 'The tag prefix must be one line of at most 200 characters' });
  assert.equal(repositoryOf(null), null);
  assert.equal(repositoryOf({ url: '  ', branch: 'main', tag_prefix: '' }), null);
  assert.deepEqual(repositoryOf({ url: ' https://github.com/o/r ', branch: '', tag_prefix: ' p-v ' }), { url: 'https://github.com/o/r', branch: 'main', tag_prefix: 'p-v' });
  assert.deepEqual(REPOSITORY_FIELDS.map(f => f.key), ['url', 'branch', 'tag_prefix']);
  assert.deepEqual(REPOSITORY_FIELDS.map(f => f.initial), ['', 'main', '']);
});

test('instruction files: Markdown under plain names, none twice, at most 256 KiB, at most 50; and what a sheet changes against the files held', () => {
  assert.equal(checkInstructions([{ path: 'rules.md', text: 'Keep it short.' }, { path: 'team/style.MD', text: null }]), null);
  assert.equal(checkInstructions([]), 'Change at least one instruction file');
  assert.equal(checkInstructions(Array.from({ length: 51 }, (_, n) => ({ path: `f${n}.md`, text: '' }))), 'At most 50 instruction files at once');
  assert.equal(checkInstructions([{ path: '  ', text: '' }]), 'An instruction file needs a name');
  assert.equal(checkInstructions([{ path: 'a'.repeat(198) + '.md', text: '' }]), 'An instruction file needs a name', 'the name is 200 bytes at most');
  assert.equal(checkInstructions([{ path: 'notes.txt', text: '' }]), 'An instruction file is Markdown: its name ends in .md (notes.txt)');
  for (const bad of ['../x.md', 'a\\b.md', 'c:x.md', '/a.md', 'a//b.md', 'dir./x.md', 'a?.md', './x.md']) {
    assert.equal(checkInstructions([{ path: bad, text: '' }]), `An instruction file's name is plain folder and file names separated by / (${bad})`, bad);
  }
  assert.equal(checkInstructions([{ path: 'a.md', text: '' }, { path: 'A.md', text: '' }]), 'The instruction file A.md is named twice');
  assert.equal(checkInstructions([{ path: 'a.md', text: 'x'.repeat(256 * 1024 + 1) }]), 'a.md is larger than 256 KiB');
  assert.equal(checkInstructions([{ path: 'a.md', text: 'x'.repeat(256 * 1024) }]), null);
  const held = [{ path: 'house-style.md', text: 'Short.\n' }, { path: 'old.md', text: 'x' }];
  assert.deepEqual(instructionDiff(held, held), [], 'nothing changed, nothing is sent');
  assert.deepEqual(instructionDiff(held, [{ path: 'house-style.md', text: 'Short and plain.\n' }, { path: ' team\\tone.md', text: 'Friendly.' }]),
    [{ path: 'old.md', text: null }, { path: 'house-style.md', text: 'Short and plain.\n' }, { path: 'team/tone.md', text: 'Friendly.' }]);
  assert.deepEqual(instructionDiff(held, [{ path: 'HOUSE-STYLE.md', text: 'Short.\n' }, { path: 'old.md', text: 'x' }]), [{ path: 'HOUSE-STYLE.md', text: 'Short.\n' }], 'another case is a write, not a removal');
});

test('decision records are what the factory takes: a unique id, a real date, subjects, a text, mukade or you, a true or false binding', () => {
  const record = { id: 'r1', date: '2026-11-10', subjects: ['design-taste'], text: 'One owner per output.', author: 'mukade' as const, binding: false };
  assert.equal(checkRecords([record, { ...record, id: 'you-2026-11-21-1', author: 'you' as const, binding: true }]), null);
  assert.equal(checkRecords([]), null);
  assert.equal(checkRecords([{ ...record, id: '' }]), 'Record 1 needs an id of letters, digits, dots, dashes or underscores');
  assert.equal(checkRecords([{ ...record, id: '-x' }]), 'Record 1 needs an id of letters, digits, dots, dashes or underscores');
  assert.equal(checkRecords([record, record]), 'Two records have the id r1');
  assert.equal(checkRecords([{ ...record, date: '2026-1-1' }]), 'Record r1 needs a date as YYYY-MM-DD');
  assert.equal(checkRecords([{ ...record, date: '2026-02-30' }]), 'Record r1 needs a real date');
  assert.equal(checkRecords([{ ...record, date: '2028-02-29' }]), null, 'a leap day is real');
  assert.equal(checkRecords([{ ...record, subjects: [''] }]), 'Record r1: subjects must be a list of names');
  assert.equal(checkRecords([{ ...record, text: '  ' }]), 'Record r1 needs a text');
  assert.equal(checkRecords([{ ...record, text: 'x'.repeat(20001) }]), 'Record r1 is longer than 20000 characters');
  assert.equal(checkRecords([{ ...record, author: 'bot' as any }]), 'Record r1: the author is mukade or you');
  assert.equal(checkRecords([{ ...record, binding: 'yes' as any }]), 'Record r1: binding must be true or false');
  assert.equal(newRecordId('2026-11-21', []), 'you-2026-11-21-1');
  assert.equal(newRecordId('2026-11-21', [{ id: 'you-2026-11-21-1' }, { id: 'you-2026-11-21-2' }, { id: 'r1' }]), 'you-2026-11-21-3');
});

test('the words of each operation, its default version step and the agent refusal', () => {
  assert.deepEqual(['create', ...CHANGE_OPERATIONS].map(o => operationWords(o as any).submit), ['Create project', 'Harmonize', 'Add input', 'Remove input', 'Move pin', 'Save and harmonize']);
  assert.deepEqual(['create', ...CHANGE_OPERATIONS].map(o => operationWords(o as any).title), ['New project', 'Harmonize again', 'Add an input', 'Remove an input', 'Move a pin', 'Your instructions']);
  for (const operation of ['create', ...CHANGE_OPERATIONS]) {
    const words = operationWords(operation as any);
    assert.ok(words.does.endsWith('.') && words.about.endsWith('.'), operation);
  }
  assert.deepEqual(CHANGE_OPERATIONS.map(defaultStep), ['patch', 'minor', 'minor', 'patch', 'patch']);
  assert.equal(agentRefusal({ ai: { harness: 'codex' }, agent: 'claude-code' }), CODEX_CANNOT, 'the harness of the AI settings wins over the old agent');
  assert.equal(agentRefusal({ agent: 'codex' }), CODEX_CANNOT);
  for (const agent of ['pi', 'deepseek', 'antigravity']) assert.equal(agentRefusal({ ai: { harness: agent } }), NOT_PROVED, agent);
  for (const agent of ['claude-code', 'hermes', 'opencode']) assert.equal(agentRefusal({ ai: { harness: agent } }), null, agent);
  assert.equal(agentRefusal({}), null);
  assert.equal(agentRefusal(undefined), null);
});

test('only Claude Code holds a dollar budget; for Hermes Agent and OpenCode the page says before the run what holds it instead', () => {
  assert.equal(holdsBudget({ ai: { harness: 'claude-code' } }), true);
  assert.equal(holdsBudget(undefined), true);
  for (const agent of ['hermes', 'opencode']) {
    assert.equal(holdsBudget({ ai: { harness: agent } }), false, agent);
    const note = runNote({ ai: { harness: agent } });
    assert.match(note, /cannot hold .+ to a dollar budget: nothing caps what it spends but the time, since each of its steps stops after 120 minutes, and Cancel/, agent);
  }
  assert.match(runNote({ ai: { harness: 'opencode' } }), /Mukade shows what OpenCode says the run cost once it ends\./);
  assert.match(runNote({ ai: { harness: 'hermes' } }), /Hermes does not say what a run cost\./);
  assert.equal(runNote({ ai: { harness: 'claude-code' } }), AI_RUN_NOTE);
  assert.equal(costLabel('Harmonize', '5', false), 'Harmonize · no dollar limit', 'the button never names a limit nobody holds');
});

// ---------- the requests ----------
test('a new project carries every key the runtime reads, each text trimmed as it trims it and sent as it was typed otherwise', () => {
  const payload = newProjectPayload({
    name: ' My <Plugin> & "co" ', slug: ' my-plugin ', author: 'me', folder: ' D:\\Progetti\\Caff\u00e8 Societ\u00e0 ', inputs: 'https://github.com/a/b\r\n\r\n  D:\\Skills\\writing  \n',
    request: ' Merge the two review steps.\r\nKeep it short. ', repository: { url: ' https://github.com/a/b ', branch: '', tag_prefix: '' }, budget: '2.5',
  });
  assert.deepEqual(payload, {
    name: 'My <Plugin> & "co"', slug: 'my-plugin', author: 'me', folder: 'D:\\Progetti\\Caff\u00e8 Societ\u00e0', inputs: [{ source: 'https://github.com/a/b' }, { source: 'D:\\Skills\\writing' }],
    request: 'Merge the two review steps.\nKeep it short.', repository: { url: 'https://github.com/a/b', branch: 'main', tag_prefix: '' }, budget_usd: 2.5,
  });
  // the keys of create(): name, slug, author, folder, inputs[].source, request, repository, budget_usd
  assert.deepEqual(keys(payload), ['author', 'budget_usd', 'folder', 'inputs', 'name', 'repository', 'request', 'slug']);
  const bare = newProjectPayload({ name: 'A', slug: 'a', author: 'me', folder: 'D:\\x', inputs: ['https://github.com/a/b', ' ', 'https://github.com/c/d'], request: '', budget: '5' });
  assert.deepEqual(bare.inputs, [{ source: 'https://github.com/a/b' }, { source: 'https://github.com/c/d' }]);
  assert.equal(bare.repository, null);
  assert.equal(bare.request, '');
  assert.equal(bare.budget_usd, DEFAULT_BUDGET);
});

test('a change carries the digest and only the keys of its operation, with the operation\'s own default step', () => {
  const form = { budget: '5' };
  assert.deepEqual(keys(changePayload('demo', DIGEST, 'harmonize', form)), ['budget_usd', 'digest', 'id', 'operation', 'request', 'step']);
  assert.deepEqual(keys(changePayload('demo', DIGEST, 'add_input', { ...form, source: 'https://github.com/a/b' })), ['budget_usd', 'digest', 'id', 'operation', 'request', 'source', 'step']);
  assert.deepEqual(keys(changePayload('demo', DIGEST, 'remove_input', { ...form, input: 'alpha' })), ['budget_usd', 'digest', 'id', 'input', 'operation', 'request', 'step']);
  assert.deepEqual(keys(changePayload('demo', DIGEST, 'move_pin', { ...form, input: 'alpha' })), ['budget_usd', 'digest', 'id', 'input', 'operation', 'request', 'step', 'to']);
  assert.deepEqual(keys(changePayload('demo', DIGEST, 'instructions', { ...form, instructions: [{ path: 'a.md', text: 'x' }] })), ['budget_usd', 'digest', 'id', 'instructions', 'operation', 'request', 'step']);
  assert.deepEqual(changePayload('demo', DIGEST, 'harmonize', { budget: '0.5', request: ' Merge the two review steps. ' }),
    { id: 'demo', digest: DIGEST, operation: 'harmonize', budget_usd: 0.5, step: 'patch', request: 'Merge the two review steps.' });
  assert.deepEqual(['harmonize', 'add_input', 'remove_input', 'move_pin', 'instructions'].map(o => changePayload('demo', DIGEST, o as any, form).step), ['patch', 'minor', 'minor', 'patch', 'patch']);
  assert.equal(changePayload('demo', DIGEST, 'add_input', { ...form, step: 'major' }).step, 'major');
  assert.equal(changePayload('demo', DIGEST, 'move_pin', { ...form, input: ' alpha ', to: ' v2.0.0 ' }).to, 'v2.0.0');
  assert.equal(changePayload('demo', DIGEST, 'move_pin', { ...form, input: 'alpha' }).to, '', 'empty is the newest release');
  assert.equal(changePayload('demo', DIGEST, 'add_input', { ...form, source: ' D:\\Skills\\Caff\u00e8 Societ\u00e0 ' }).source, 'D:\\Skills\\Caff\u00e8 Societ\u00e0');
  assert.deepEqual(changePayload('demo', DIGEST, 'instructions', { ...form, instructions: [{ path: ' team/tone.md ', text: 'Friendly.' }, { path: 'old.md', text: null }] }).instructions,
    [{ path: 'team/tone.md', text: 'Friendly.' }, { path: 'old.md', text: null }]);
});

test('a budget that is no budget stops the request: the runtime reads a missing or null one as the default and would run at a cost nobody chose', () => {
  assert.throws(() => changePayload('demo', DIGEST, 'harmonize', { budget: '0' }), { message: BAD_BUDGET });
  assert.throws(() => changePayload('demo', DIGEST, 'harmonize', { budget: 'abc' }), { message: BAD_BUDGET });
  assert.throws(() => newProjectPayload({ name: 'A', slug: 'a', author: 'me', folder: 'D:\\x', inputs: 'https://a/b', request: '', budget: '101' }), { message: BAD_BUDGET });
});

test('an edit carries the digest and only what changes; null takes the repository away, as an empty address does', () => {
  assert.deepEqual(editPayload('demo', DIGEST, {}), { id: 'demo', digest: DIGEST });
  assert.deepEqual(editPayload('demo', DIGEST, { name: ' Renamed ', author: ' me ' }), { id: 'demo', digest: DIGEST, name: 'Renamed', author: 'me' });
  assert.deepEqual(editPayload('demo', DIGEST, { repository: null }), { id: 'demo', digest: DIGEST, repository: null });
  assert.deepEqual(editPayload('demo', DIGEST, { repository: { url: ' ', branch: 'main', tag_prefix: '' } }), { id: 'demo', digest: DIGEST, repository: null });
  assert.deepEqual(editPayload('demo', DIGEST, { repository: { url: 'https://github.com/o/r', branch: '', tag_prefix: 'r-v' } }),
    { id: 'demo', digest: DIGEST, repository: { url: 'https://github.com/o/r', branch: 'main', tag_prefix: 'r-v' } });
  assert.deepEqual(editPayload('demo', DIGEST, { changelog: '' }), { id: 'demo', digest: DIGEST, changelog: '' }, 'an empty changelog is a change');
  const record = { id: 'mine-1', date: '2026-11-21', subjects: ['a', 'b'], text: 'A <b> & "c"', author: 'you' as const, binding: true, extra: 1 };
  const sent = editPayload('demo', DIGEST, { records: [record] }).records;
  assert.deepEqual(sent, [{ id: 'mine-1', date: '2026-11-21', subjects: ['a', 'b'], text: 'A <b> & "c"', author: 'you', binding: true }], 'the keys of a record, and the text as it is');
  assert.deepEqual(editPayload('demo', DIGEST, { records: [] }).records, [], 'every record deleted is a change too');
  assert.deepEqual(deletePayload('demo', 7), { id: 'demo', revision: 7 });
});

// ---------- the runs the runtime holds ----------
const run = (over: Partial<Job> = {}): Job => ({ id: 'j1', kind: 'project', project_id: 'demo', operation: 'harmonize', title: 'Harmonize again', status: 'running', phase: 'Opening the project', budget_usd: 5, log_path: 'D:/log/output.log', message: '', time: 100, ...over });

test('a release carries the project, the digest of the file the page read and the switch, and nothing else', () => {
  assert.deepEqual(releasePayload('sample', DIGEST, false), { id: 'sample', digest: DIGEST, init: false });
  assert.deepEqual(releasePayload('sample', DIGEST, true), { id: 'sample', digest: DIGEST, init: true });
  assert.deepEqual(keys(releasePayload('sample', DIGEST, true)), ['digest', 'id', 'init'], 'the runtime reads id, digest, init and dry_run: the page asks for no dry run');
});

test("what is said after a release is the command's own sentence; without one, only whether a commit was pushed", () => {
  assert.equal(releasedLine({ reason: ' Pushed sample.mp to main. ', pushed: true }), 'Pushed sample.mp to main.');
  assert.equal(releasedLine({ reason: 'This file is already released under this version: nothing to do.', pushed: false }), 'This file is already released under this version: nothing to do.');
  assert.equal(releasedLine({ reason: '', pushed: true }), 'The project file was pushed to its repository.');
  assert.equal(releasedLine({ pushed: false }), 'Nothing was pushed.');
  assert.equal(releasedLine({ reason: 5 as unknown as string }), 'Nothing was pushed.', 'a reason that is no text is no sentence');
  assert.equal(releasedLine(null), 'Nothing was pushed.');
});

test('the words of a release say whose push it is, who makes the release, what the switch adds and why a project without a repository has none', () => {
  assert.match(RELEASE_ABOUT, /pushed to its repository with your own Git/);
  assert.match(RELEASE_ABOUT, /the workflow of that repository then makes the release/);
  assert.match(RELEASE_ABOUT, /cannot be taken back from here/);
  assert.match(RELEASE_NOTE, /Mukade asks for none, keeps none and forces nothing/, 'no credential is asked for or kept');
  assert.equal(RELEASE_INIT, 'Add the release workflow when the repository has none');
  assert.match(RELEASE_INIT_HINT, /\.github\/workflows\/release\.yml/);
  assert.match(RELEASE_INIT_HINT, /never replaced/);
  assert.match(NO_RELEASE_REPOSITORY, /^This project names no repository: /);
  for (const said of [RELEASE_ABOUT, RELEASE_NOTE, RELEASE_INIT, RELEASE_INIT_HINT, NO_RELEASE_REPOSITORY]) assert.doesNotMatch(said, /\u2014/, 'no em dash');
});

test('which run goes and on which project, how a run is called, when the runtime stops it and when it cannot be cancelled', () => {
  const adaptation = run({ id: 'a1', kind: undefined, title: undefined, project_id: undefined, operation: undefined, plugin_id: 'p1', harness: 'codex', phase: 'harmonization' });
  assert.equal(runningJob([]), null);
  assert.equal(runningJob([run({ status: 'completed' })]), null);
  assert.equal(runningJob([run({ id: 'x', status: 'failed' }), adaptation, run()])?.id, 'a1', 'an adaptation counts: one run goes at a time');
  assert.equal(runningOn([adaptation, run({ id: 'j2', project_id: 'other' })], 'demo'), null);
  assert.equal(runningOn([adaptation, run()], 'demo')?.id, 'j1');
  assert.equal(busyReason(null), null);
  assert.equal(busyReason(run()), 'Harmonize again is running: one AI run goes at a time. Wait for it to finish, or cancel it.');
  assert.equal(busyReason(adaptation), 'The adaptation of p1 is running: one AI run goes at a time. Wait for it to finish, or cancel it.');
  assert.equal(busyReason(run({ phase: SAVING_PHASE })), 'Harmonize again is running: one AI run goes at a time. Wait for it to finish.', 'no cancel is offered while the project is being saved');
  assert.equal(runningJob([run({ operation: 'rebuild' })]), null, 'a rebuild leaves the AI slot free');
  assert.equal(editBlockedReason(null), null);
  assert.equal(editBlockedReason(run()), 'Harmonize again is changing this project: edits wait for it to finish, or cancel it.');
  assert.equal(editBlockedReason(run({ phase: SAVING_PHASE })), 'Harmonize again is changing this project: edits wait for it to finish.');
  assert.deepEqual([jobTitle(run()), jobTitle(run({ title: undefined })), jobTitle(adaptation), jobTitle({ ...adaptation, plugin_id: undefined })], ['Harmonize again', 'Changing the project', 'The adaptation of p1', 'An adaptation']);
  assert.deepEqual([runLimit(run()), runLimit(adaptation)], [120, 30], 'a project run has its own limit, an adaptation keeps 30 minutes');
  // Once the project is being built and saved the runtime ignores a Cancel: the card offers none. An adaptation has no such phase.
  assert.equal(canCancel(run()), true);
  assert.equal(canCancel(run({ phase: 'AI intake and harmonization' })), true);
  assert.equal(canCancel(run({ phase: SAVING_PHASE })), false);
  assert.equal(canCancel({ ...adaptation, phase: SAVING_PHASE }), true);
  assert.equal(NOT_CANCELLABLE, 'The project is being saved: it cannot be cancelled now');
});

test('the last run of a project that is over, newest first, whatever came of it', () => {
  const jobs = [
    run({ id: 'old-failed', status: 'failed', time: 100 }), run({ id: 'other', project_id: 'other', status: 'failed', time: 500 }),
    run({ id: 'newest', status: 'cancelled', time: '300' as any }), run({ id: 'mid', status: 'completed', time: 200 }), run({ id: 'going', time: 400 }),
  ];
  assert.equal(lastOver(jobs, 'demo')?.id, 'newest');
  assert.equal(lastOver([...jobs, run({ id: 'later', status: 'completed', time: 600 })], 'demo')?.id, 'later', 'a later run that succeeded is the last one over');
  assert.equal(lastOver(jobs, 'nothing'), null);
  assert.equal(startedAt(run({ time: 1700000000 })), 1700000000);
  assert.equal(startedAt(run({ time: '1700000000' })), 1700000000, 'a text of digits is read the same');
  assert.equal(startedAt(run({ time: 'soon' })), 0);
});

test('what a reading of the runs tells that the one before did not: the project runs that were running and are over', () => {
  const adaptation = run({ id: 'a1', kind: undefined });
  const before = [run({ id: 'j1' }), adaptation, run({ id: 'j9', status: 'failed' })];
  const after = [run({ id: 'j1', status: 'completed' }), { ...adaptation, status: 'completed' }, run({ id: 'j9', status: 'failed' }), run({ id: 'j3', status: 'failed' })];
  assert.deepEqual(endedBetween(before, after).map(j => j.id), ['j1'], 'not an adaptation, not a run already over, not one first seen over');
  assert.deepEqual(endedBetween([], after), []);
  assert.deepEqual(endedBetween(before, before), []);
  assert.deepEqual(upsertJob([run({ id: 'a' }), run({ id: 'b' })], run({ id: 'b', status: 'completed' })).map(j => [j.id, j.status]), [['a', 'running'], ['b', 'completed']]);
  assert.deepEqual(upsertJob([run({ id: 'a' })], run({ id: 'n' })).map(j => j.id), ['n', 'a'], 'a new run goes first');
});

test('the outcome of a run is said in the runtime\'s words: its title and its message', () => {
  const saved = 'The project was saved. Use Install via Plugins… to bring the change to your harnesses';
  assert.deepEqual(outcomeOf(run({ status: 'completed', message: saved })), { text: `Harmonize again: ${saved}`, error: false });
  assert.deepEqual(outcomeOf(run({ status: 'completed', message: '' })), { text: 'Harmonize again: done.', error: false });
  assert.deepEqual(outcomeOf(run({ status: 'failed', message: 'The AI run failed (exit code: 1); see output.log. The project file was not changed' })),
    { text: 'Harmonize again failed: The AI run failed (exit code: 1); see output.log. The project file was not changed', error: true });
  assert.deepEqual(outcomeOf(run({ status: 'cancelled', message: 'Job cancelled. The project file was not changed' })), { text: 'Harmonize again was cancelled: Job cancelled. The project file was not changed', error: false });
  assert.deepEqual(outcomeOf(run({ status: 'interrupted', message: 'Previous desktop session ended' })), { text: 'Harmonize again was interrupted: Previous desktop session ended', error: true });
  assert.deepEqual(outcomeOf(run({ status: 'failed', title: undefined, message: '' })), { text: 'The AI run failed.', error: true });
  assert.equal(outcomeOf(run()), null, 'a run that goes has no outcome');
  assert.equal(outcomeOf(run({ status: 'paused' })), null, 'a status this window does not know says nothing');
});

// ---------- the fake service: the runtime's writes and refusals ----------
const harmonize = (fake: any, over: Record<string, unknown> = {}) => ({ id: 'sample', operation: 'harmonize', digest: fake.behind.digest('sample'), budget_usd: 5, step: 'patch', request: '', ...over });
const NEW_PROJECT = { name: 'Docs Kit', slug: 'docs-kit', author: 'me', folder: 'D:/Projects', inputs: [{ source: 'https://github.com/example/docs' }, { source: 'D:/Skills/writing' }], request: '', repository: null, budget_usd: 5 };
const ids = async (fake: any) => (await fake.request('projects') as any[]).map(p => p.id);
const jobsOf = (fake: any) => fake.request('jobs') as Promise<any[]>;
const later = (ms: number) => new Promise(done => setTimeout(done, ms));

test('a change is refused as the runtime refuses it, before any run starts, and a project has a digest of 64 hex digits', async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  assert.match(digest, /^[0-9a-f]{64}$/);
  assert.equal((await fake.request('projects') as any[])[0].digest, digest);
  assert.equal((await fake.request('project', { id: 'sample' }) as any).digest, digest);
  const refused = async (patch: Record<string, unknown>, said: RegExp | string) => {
    const attempt = fake.request('project_job', harmonize(fake, patch));
    await (typeof said === 'string' ? assert.rejects(attempt, { message: said }) : assert.rejects(attempt, { message: said }));
  };
  await refused({ operation: 'rename' }, /^Unknown change rename: it is one of harmonize, add_input, remove_input, move_pin, instructions$/);
  await refused({ id: 'nope' }, 'That project is not in your list');
  await refused({ digest: '0'.repeat(64) }, CHANGED);
  await refused({ digest: undefined }, 'Open the project again: the change names no version of its file');
  await refused({ digest: 'sha256:short' }, 'Open the project again: the change names no version of its file');
  await refused({ budget_usd: 0 }, BAD_BUDGET);
  await refused({ budget_usd: 101 }, BAD_BUDGET);
  await refused({ step: 'huge' }, 'The version step must be patch, minor or major, not huge');
  await refused({ request: 'x'.repeat(4001) }, 'The request must be at most 4000 characters');
  await refused({ operation: 'add_input', source: 'http://x' }, NOT_A_SOURCE);
  await refused({ operation: 'add_input', source: 'https://a b' }, "An input's address must be an https:// address without spaces");
  await refused({ operation: 'remove_input', input: 'nope' }, 'This project has no input nope');
  await refused({ operation: 'move_pin', input: 'nope' }, 'This project has no input nope');
  await refused({ operation: 'instructions', instructions: [] }, 'Change at least one instruction file');
  await refused({ operation: 'instructions', instructions: [{ path: 'notes.txt', text: '' }] }, 'An instruction file is Markdown: its name ends in .md (notes.txt)');
  assert.deepEqual(await jobsOf(fake), [], 'nothing was started');
  assert.equal(fake.behind.digest('sample'), digest, 'and the file is as it was');
});

test('Codex is refused before a run, for a change and for a new project', async () => {
  const fake = createTransport('projects');
  fake.behind.settings({ ai: { engine: 'harness', harness: 'codex', budget_usd: 0.5, api_base: '', model: '', api_key_env: 'MUKADE_API_KEY' }, agent: 'codex' });
  await assert.rejects(fake.request('project_job', harmonize(fake)), { message: CODEX_CANNOT });
  await assert.rejects(fake.request('create_project', NEW_PROJECT), { message: CODEX_CANNOT });
  assert.deepEqual(await jobsOf(fake), []);
});

test('Hermes Agent runs a project with no budget, and the run it records names it', async () => {
  const fake = createTransport('projects');
  fake.behind.settings({ ai: { engine: 'harness', harness: 'hermes', budget_usd: 0.5, api_base: '', model: '', api_key_env: 'MUKADE_API_KEY' }, agent: 'hermes' });
  await fake.request('project_job', harmonize(fake));
  const [started] = await jobsOf(fake);
  assert.equal(started.budget_usd, null, 'no budget is recorded that held nothing');
  fake.behind.finish();
  const after: any = await fake.request('project', { id: 'sample' });
  assert.deepEqual([after.history[0].engine, after.history[0].budget_usd], ['hermes', null]);
});

test('one AI run goes at a time, an adaptation counts, and the project that is being changed is not edited or deleted', async () => {
  const fake = createTransport('projects');
  const started: any = await fake.request('project_job', harmonize(fake, { request: 'Merge the two review steps.' }));
  assert.match(started.id, /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/);
  assert.deepEqual(
    [started.kind, started.status, started.project_id, started.operation, started.title, started.phase, started.budget_usd, started.file, typeof started.time],
    ['project', 'running', 'sample', 'harmonize', 'Harmonize again', 'Opening the project', 5, 'D:/Mukade/data/projects/sample.mp', 'number']);
  assert.match(started.log_path, /output\.log$/);
  const second = /^Another AI run is in progress \(Harmonize again\): wait for it to finish, or cancel it in Activity$/;
  await assert.rejects(fake.request('project_job', harmonize(fake)), { message: second });
  await assert.rejects(fake.request('create_project', NEW_PROJECT), { message: second });
  await assert.rejects(fake.request('edit_project', { id: 'sample', digest: fake.behind.digest('sample'), name: 'X' }), { message: 'An AI run is changing this project: wait for it to finish' });
  assert.equal((await jobsOf(fake)).length, 1);
  fake.behind.finish();
  const [done] = await jobsOf(fake);
  assert.deepEqual([done.status, done.phase, done.message], ['completed', 'Finished', 'The project was saved. Use Install via Plugins… to bring the change to your harnesses']);
  // an adaptation of a plugin is a run too
  await fake.request('adapt', { id: 'commit-helper', harness: 'codex', budget_usd: 2 });
  await assert.rejects(fake.request('project_job', harmonize(fake)), { message: 'Another AI run is in progress (AI intake and harmonization): wait for it to finish, or cancel it in Activity' });
  fake.behind.finish('failed');
  assert.ok(await fake.request('project_job', harmonize(fake)), 'it goes once the other is over');
});

test('a run that completes writes the file as the factory does: the version, the history, the changelog and a new digest, and the old digest is stale', async () => {
  const fake = createTransport('projects');
  const before: any = await fake.request('project', { id: 'sample' });
  const oldDigest = before.digest;
  await fake.request('project_job', harmonize(fake));
  assert.equal(fake.behind.digest('sample'), oldDigest, 'the file is not written while the run goes');
  fake.behind.finish();
  const after: any = await fake.request('project', { id: 'sample' });
  assert.notEqual(after.digest, oldDigest);
  assert.equal(after.digest, fake.behind.digest('sample'));
  assert.deepEqual([after.plugin.version, after.project.version], ['0.5.1', '0.5.1']);
  assert.equal(after.history.length, before.history.length + 1);
  assert.deepEqual([after.history[0].id, after.history[0].version, after.history[0].operation, after.history[0].engine, after.history[0].budget_usd], ['sample-v0.5.1', '0.5.1', 'Harmonize again', 'claude-code', 5]);
  assert.ok(after.changelog.startsWith('# Sample 0.5.1\n\n- Harmonize again.\n\n## 0.5.0'));
  await assert.rejects(fake.request('project_job', harmonize(fake, { digest: oldDigest })), { message: CHANGED });
  assert.ok(await fake.request('project_job', harmonize(fake)), 'on the digest the answer left it goes');
});

test('each operation does its mechanical part when it completes, and a minor or major step moves the version as asked', async () => {
  const fake = createTransport('projects');
  const go = async (patch: Record<string, unknown>): Promise<any> => {
    await fake.request('project_job', harmonize(fake, patch));
    fake.behind.finish();
    return fake.request('project', { id: 'sample' });
  };
  let info = await go({ operation: 'add_input', source: 'https://github.com/example/new-skills#skills', step: undefined });
  assert.equal(info.plugin.version, '0.6.0', 'an input added is a minor step by default');
  assert.deepEqual(info.inputs.map((i: any) => i.id), ['taste-skill', 'genoffice', 'superpowers', 'new-skills']);
  info = await go({ operation: 'remove_input', input: 'genoffice', step: undefined });
  assert.equal(info.plugin.version, '0.7.0');
  assert.deepEqual(info.inputs.map((i: any) => i.id), ['taste-skill', 'superpowers', 'new-skills']);
  assert.ok(!info.decisions.some((d: any) => d.source === 'genoffice'), 'what only that input decided leaves with it');
  info = await go({ operation: 'move_pin', input: 'taste-skill', to: 'v2.0.0' });
  assert.equal(info.plugin.version, '0.7.1');
  assert.equal(info.inputs.find((i: any) => i.id === 'taste-skill').release, 'v2.0.0');
  info = await go({ operation: 'move_pin', input: 'taste-skill', to: '' });
  assert.equal(info.inputs.find((i: any) => i.id === 'taste-skill').release, 'v9.9.9', 'empty is the newest release');
  info = await go({ operation: 'instructions', instructions: [{ path: 'house-style.md', text: 'Short.\n' }, { path: 'team/tone.md', text: 'Friendly.' }] });
  assert.deepEqual(info.instructions, [{ path: 'house-style.md', text: 'Short.\n' }, { path: 'team/tone.md', text: 'Friendly.' }]);
  info = await go({ operation: 'harmonize', step: 'major' });
  assert.equal(info.plugin.version, '1.0.0');
  assert.equal(info.history.length, 2 + 6);
  assert.equal(info.history[0].id, 'sample-v1.0.0');
  // the only input of a project is not removed
  await go({ operation: 'remove_input', input: 'superpowers' });
  await go({ operation: 'remove_input', input: 'new-skills' });
  await assert.rejects(fake.request('project_job', harmonize(fake, { operation: 'remove_input', input: 'taste-skill' })), { message: 'A project needs at least one input: add another before removing taste-skill' });
  // a file to remove that is not there fails the run, and the file is as it was
  const digest = fake.behind.digest('sample');
  await fake.request('project_job', harmonize(fake, { operation: 'instructions', instructions: [{ path: 'gone.md', text: null }] }));
  fake.behind.finish();
  const [failed] = await jobsOf(fake);
  assert.deepEqual([failed.status, failed.message], ['failed', 'The instruction file gone.md is not in the project. The project file was not changed']);
  assert.equal(fake.behind.digest('sample'), digest);
});

test('a run ends by itself when a flag says so, a run that failed says why and leaves the file as it was, and a file written meanwhile fails the run', async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  Object.assign(fake.flags, { runEnds: 'failed', runDelay: 5, runMessage: 'The factory build failed' });
  const started: any = await fake.request('project_job', harmonize(fake));
  assert.equal(started.status, 'running', 'the answer that starts it says it goes');
  await later(60);
  const [failed] = await jobsOf(fake);
  assert.deepEqual([failed.id, failed.status, failed.phase, failed.message], [started.id, 'failed', 'Finished', 'The factory build failed. The project file was not changed']);
  assert.equal(fake.behind.digest('sample'), digest);
  fake.flags.runEnds = 'completed';
  await fake.request('project_job', harmonize(fake));
  await later(60);
  assert.equal((await jobsOf(fake))[0].status, 'completed');
  assert.notEqual(fake.behind.digest('sample'), digest);
  fake.flags.runEnds = '';
  await fake.request('project_job', harmonize(fake));
  fake.behind.touch('sample');
  fake.behind.finish();
  const [stale] = await jobsOf(fake);
  assert.deepEqual([stale.status, stale.message], ['failed', `${CHANGED}. The project file was not changed`]);
  await fake.request('project_job', harmonize(fake));
  fake.behind.phase('Building and saving the project');
  assert.equal((await jobsOf(fake))[0].phase, 'Building and saving the project');
});

test('a run is cancelled as the runtime does: the request says so at once and the run ends, unless it holds', async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  const started: any = await fake.request('project_job', harmonize(fake));
  assert.deepEqual(await fake.request('cancel_job', { id: started.id }), { message: 'Cancellation requested; registry remains unchanged until validation completes' });
  const [cancelled] = await jobsOf(fake);
  assert.deepEqual([cancelled.status, cancelled.phase, cancelled.message], ['cancelled', 'Finished', 'Job cancelled. The project file was not changed']);
  assert.equal(fake.behind.digest('sample'), digest);
  await assert.rejects(fake.request('cancel_job', { id: 'nope' }), { message: 'Job not found' });
  fake.flags.cancelHolds = true;
  const held: any = await fake.request('project_job', harmonize(fake));
  await fake.request('cancel_job', { id: held.id });
  assert.equal((await jobsOf(fake))[0].status, 'running', 'it goes on until it ends');
  fake.behind.finish('cancelled');
  assert.equal((await jobsOf(fake))[0].status, 'cancelled');
});

test('a cancelled run says it in the words of the phase it was in, and in the phase where the project is saved the cancel is ignored', async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  const cancel = async (phase: string | null) => {
    const started: any = await fake.request('project_job', harmonize(fake));
    if (phase) fake.behind.phase(phase);
    await fake.request('cancel_job', { id: started.id });
    return (await jobsOf(fake)).find(j => j.id === started.id);
  };
  // Between the steps of the run (opening the project): the job was cancelled.
  let job = await cancel(null);
  assert.deepEqual([job.status, job.phase, job.message], ['cancelled', 'Finished', 'Job cancelled. The project file was not changed']);
  // During the agent: the runtime cannot tell a cancel from the limit, and says both.
  job = await cancel('AI intake and harmonization');
  assert.deepEqual([job.status, job.phase], ['cancelled', 'Finished']);
  assert.match(job.message, /^The AI run was cancelled\. The project file was not changed$/);
  // While the project is built and saved the runtime refuses a cancel, and the run goes on and ends as it would have.
  const started: any = await fake.request('project_job', harmonize(fake));
  fake.behind.phase(SAVING_PHASE);
  await assert.rejects(fake.request('cancel_job', { id: started.id }), { message: 'The run is building and saving the project: it can no longer be cancelled, and it ends by itself' });
  const [saving] = await jobsOf(fake);
  assert.deepEqual([saving.status, saving.phase], ['running', SAVING_PHASE], 'the cancel was refused');
  fake.behind.finish();
  assert.equal((await jobsOf(fake))[0].status, 'completed');
  assert.notEqual(fake.behind.digest('sample'), digest);
  // An adaptation another client started: the page is not told, its own request is refused, and it says "Job cancelled" whatever it was doing.
  fake.behind.adapt('docs-writer', 'opencode');
  const [adaptation] = await jobsOf(fake);
  assert.deepEqual([adaptation.kind, adaptation.plugin_id, adaptation.harness, adaptation.status], [undefined, 'docs-writer', 'opencode', 'running']);
  await assert.rejects(fake.request('project_job', harmonize(fake)), { message: /^Another AI run is in progress \(/ });
  await fake.request('cancel_job', { id: adaptation.id });
  const [over] = await jobsOf(fake);
  assert.deepEqual([over.status, over.message], ['cancelled', 'Job cancelled']);
});

test('a delete refused as stale moves the registry on, so a second request carries the revision read again', async () => {
  const fake = createTransport('projects');
  await fake.request('open_project', { path: 'D:/Notes/Notes.mp' });
  const revision = ((await fake.request('snapshot')) as any).registry.revision;
  fake.flags.staleDeletes = 1;
  await assert.rejects(fake.request('delete_project', { id: 'notes', revision }), { message: 'Registry revision changed; refresh before saving' });
  assert.deepEqual(await ids(fake), ['sample', 'notes'], 'a refused delete deletes nothing');
  const read = ((await fake.request('snapshot')) as any).registry.revision;
  assert.equal(read, revision + 1);
  assert.equal(fake.flags.staleDeletes, 0);
  const saved: any = await fake.request('delete_project', { id: 'notes', revision: read });
  assert.equal(saved.registry.revision, read + 1);
  assert.deepEqual(await ids(fake), ['sample']);
});

test('the runs are listed newest first, whatever their kind', async () => {
  const fake = createTransport('projects');
  await fake.request('project_job', harmonize(fake));
  fake.behind.finish();
  const second: any = await fake.request('project_job', harmonize(fake));
  assert.equal((await jobsOf(fake))[0].id, second.id);
  assert.equal((await fake.request('snapshot') as any).jobs.length, 2);
});

test('a new project is refused before the run for what the runtime refuses, listed when its run completes, and never written over a file', async () => {
  const fake = createTransport('projects');
  fake.flags.missingFolders = ['D:/Missing'];
  const cases: [Record<string, unknown>, RegExp][] = [
    [{ slug: 'My Plugin' }, /lowercase letters and digits joined by dashes/], [{ name: '  ' }, /^The project name is required$/],
    [{ author: '' }, /^The author is required$/], [{ folder: 'relative/folder' }, /^Choose the folder with its full path$/], [{ folder: 'D:/Missing' }, /^The folder is missing: D:\/Missing$/],
    [{ inputs: [] }, /^Add at least one input: a project is made from plugins and skills$/], [{ inputs: [{ source: 'http://github.com/o/r' }] }, /^An input is an https:\/\/ address or the full path/],
    [{ inputs: [{ source: 'D:/Missing' }] }, /^The folder is missing: D:\/Missing$/], [{ inputs: [{ source: 'https://a/b' }, { source: 'https://a/b' }] }, /^The input https:\/\/a\/b is named twice$/],
    [{ budget_usd: 0 }, /^The AI budget must be above 0 and at most 100 USD$/], [{ repository: { url: 'git@github.com:o/r' } }, /^The repository address must be an https:\/\/ address$/],
    [{ request: 'x'.repeat(4001) }, /^The request must be at most 4000 characters$/],
  ];
  for (const [patch, said] of cases) await assert.rejects(fake.request('create_project', { ...NEW_PROJECT, ...patch }), { message: said }, JSON.stringify(patch));
  // a file that is there is never written over, whatever the slashes and the case
  fake.flags.existingFiles = ['d:\\projects\\docs-kit.mp'];
  await assert.rejects(fake.request('create_project', NEW_PROJECT), { message: 'D:/Projects/docs-kit.mp already exists: choose another folder or plugin id' });
  fake.flags.existingFiles = [];
  assert.deepEqual(await jobsOf(fake), [], 'no run was started');
  const started: any = await fake.request('create_project', NEW_PROJECT);
  assert.deepEqual([started.operation, started.title, started.project_id, started.phase, started.file, started.budget_usd], ['create', 'New project Docs Kit', 'docs-kit', 'Starting the project', 'D:/Projects/docs-kit.mp', 5]);
  assert.deepEqual(await ids(fake), ['sample'], 'listed when it ends, not before');
  fake.behind.finish();
  assert.deepEqual(await ids(fake), ['sample', 'docs-kit']);
  assert.equal((await jobsOf(fake))[0].message, 'The project was created and added to your list. Install it with Install via Plugins…');
  const made: any = await fake.request('project', { id: 'docs-kit' });
  assert.deepEqual([made.project.name, made.project.author, made.project.version, made.plugin.version, made.inputs.map((i: any) => i.id), made.history.length], ['Docs Kit', 'me', '0.1.0', '0.1.0', ['docs', 'writing'], 1]);
  assert.match(made.digest, /^[0-9a-f]{64}$/);
  await assert.rejects(fake.request('create_project', NEW_PROJECT), { message: 'D:/Projects/docs-kit.mp already exists: choose another folder or plugin id' }, 'the file of a listed project is a file that is there');
  await assert.rejects(fake.request('create_project', { ...NEW_PROJECT, folder: 'D:/Elsewhere' }), { message: 'A project for docs-kit is already in your list' });
  // a run that failed leaves nothing
  fake.flags.runEnds = 'failed';
  await fake.request('create_project', { ...NEW_PROJECT, slug: 'second', folder: 'D:/Elsewhere' });
  await later(30);
  assert.deepEqual(await ids(fake), ['sample', 'docs-kit']);
});

test('an edit by hand changes only what it names, on the digest the last write left, and is refused in the factory\'s words', async () => {
  const fake = createTransport('projects');
  const first = fake.behind.digest('sample');
  const record = { id: 'mine-1', date: '2026-11-21', subjects: [' office-docs '], text: ' Keep the Word output first. ', author: 'you', binding: true };
  const done: any = await fake.request('edit_project', { id: 'sample', digest: first, name: 'Sample Plus', repository: null, records: [record], changelog: '# 1.0' });
  assert.deepEqual([done.path, done.digest], ['D:/Mukade/data/projects/sample.mp', fake.behind.digest('sample')]);
  assert.notEqual(done.digest, first);
  const info: any = await fake.request('project', { id: 'sample' });
  assert.deepEqual([info.project.name, info.project.repository, info.project.author], ['Sample Plus', null, 'acaprino']);
  assert.deepEqual(info.records, [{ id: 'mine-1', date: '2026-11-21', subjects: ['office-docs'], text: 'Keep the Word output first.', author: 'you', binding: true }]);
  assert.equal(info.changelog, '# 1.0\n', 'the file ends with a line break');
  await assert.rejects(fake.request('edit_project', { id: 'sample', digest: first, name: 'Stale' }), { message: CHANGED });
  const second: any = await fake.request('edit_project', { id: 'sample', digest: done.digest, repository: { url: 'https://github.com/o/r', branch: '', tag_prefix: 'r-v' } });
  assert.notEqual(second.digest, done.digest);
  assert.deepEqual(((await fake.request('project', { id: 'sample' })) as any).project.repository, { url: 'https://github.com/o/r', branch: 'main', tag_prefix: 'r-v' });
  const digest = second.digest;
  const refused = async (patch: Record<string, unknown>, said: string | RegExp) => {
    const attempt = fake.request('edit_project', { id: 'sample', digest, ...patch });
    await (typeof said === 'string' ? assert.rejects(attempt, { message: said }) : assert.rejects(attempt, { message: said }));
  };
  await refused({}, 'Nothing to change');
  await refused({ name: 'two\nlines' }, /^The project name must be one line of at most 200 characters$/);
  await refused({ name: '  ' }, 'The project name is required');
  await refused({ author: '' }, 'The author is required');
  await refused({ repository: { url: 'ftp://x' } }, 'The repository address must be an https:// address');
  await refused({ records: 'no' }, 'The records must be a list');
  await refused({ records: [{ ...record, date: '2026-02-30' }] }, 'Record mine-1 needs a real date');
  await refused({ records: [record, record] }, 'Two records have the id mine-1');
  await refused({ records: [{ ...record, author: 'bot' }] }, 'Record mine-1: the author is mukade or you');
  await refused({ changelog: 5 }, 'The changelog must be text');
  await assert.rejects(fake.request('edit_project', { id: 'sample', name: 'X' }), { message: 'Open the project again: the edit names no version of its file' });
  await assert.rejects(fake.request('edit_project', { id: 'nope', digest, name: 'X' }), { message: 'That project is not in your list' });
  assert.equal(fake.behind.digest('sample'), digest, 'a refused edit writes nothing');
  assert.deepEqual(((await fake.request('edit_project', { id: 'sample', digest, records: [] })) as any).path, 'D:/Mukade/data/projects/sample.mp');
  assert.deepEqual(((await fake.request('project', { id: 'sample' })) as any).records, [], 'every record deleted');
});

test('a project is deleted with the registry revision the page read, and one that is being changed is not; no project is kept from it', async () => {
  const fake = createTransport('projects');
  fake.flags.pickPath = 'D:/Notes/Notes.mp';
  await fake.request('open_project', { path: 'D:/Notes/Notes.mp' });
  assert.deepEqual(await ids(fake), ['sample', 'notes']);
  const revision = ((await fake.request('snapshot')) as any).registry.revision;
  await assert.rejects(fake.request('delete_project', { id: 'nope', revision }), { message: 'That project is not in your list' });
  await assert.rejects(fake.request('delete_project', { id: 'notes', revision: revision + 5 }), { message: 'Registry revision changed; refresh before saving' });
  await assert.rejects(fake.request('delete_project', { id: 'notes' }), { message: 'Registry revision changed; refresh before saving' });
  await fake.request('project_job', harmonize(fake, { id: 'notes', digest: fake.behind.digest('notes') }));
  await assert.rejects(fake.request('delete_project', { id: 'notes', revision }), { message: 'An AI run is changing this project: wait for it to finish, or cancel it' });
  fake.behind.finish('cancelled');
  const saved: any = await fake.request('delete_project', { id: 'notes', revision });
  assert.equal(saved.registry.revision, revision + 1, 'the answer is the registry, saved');
  assert.deepEqual(await ids(fake), ['sample']);
  // The list reserves no id and no place: the project that was first in it goes the same way.
  const emptied: any = await fake.request('delete_project', { id: 'sample', revision: saved.registry.revision });
  assert.equal(emptied.registry.revision, revision + 2);
  assert.deepEqual(await ids(fake), []);
  assert.ok(await fake.request('create_project', { ...NEW_PROJECT, slug: 'notes', folder: 'D:/Notes' }), 'its file is gone: a new project may take the name');
});

test('the update check says which input is behind, and fails as the upstream does; the folder dialog answers a folder, null or "unknown"', async () => {
  const fake = createTransport('projects');
  const report: any = await fake.request('project_updates', { id: 'sample' });
  assert.equal(report.id, 'sample');
  assert.equal(report.digest, fake.behind.digest('sample'), 'the check names the file it was made on');
  assert.deepEqual(report.inputs.map((i: any) => i.status), ['behind', 'current', 'current']);
  assert.deepEqual([report.inputs[0].id, report.inputs[0].upstream], ['taste-skill', 'v9.9.9']);
  await assert.rejects(fake.request('project_updates', { id: 'nope' }), { message: 'That project is not in your list' });
  fake.flags.updatesError = 'Could not reach github.com';
  await assert.rejects(fake.request('project_updates', { id: 'sample' }), { message: 'Could not reach github.com' });
  assert.deepEqual(await fake.request('pick_folder'), { path: 'D:/Projects' });
  fake.flags.pickFolder = null;
  assert.deepEqual(await fake.request('pick_folder'), { path: null }, 'a dialog closed without a folder');
  fake.flags.noShellActions = true;
  await assert.rejects(fake.request('pick_folder'), { message: 'Unknown registry action: pick_folder' });
});

test("an extract names the project, the harness and the folder, says where the plugin went, writes no project file and is refused in the runtime's words and then in the command's", async () => {
  assert.deepEqual([...EXTRACT_HARNESSES], ['claude-code', 'codex', 'opencode', 'pi', 'hermes', 'antigravity', 'deepseek']);
  assert.deepEqual(extractPayload('sample', 'codex', '  D:/Out  '), { id: 'sample', harness: 'codex', folder: 'D:/Out' });
  assert.equal(extractedLine({ folders: ['D:/Out/hermes', 'D:/Out/hermes-mcp'] }), 'Exported to D:/Out/hermes and D:/Out/hermes-mcp');
  assert.equal(extractedLine(null), 'The plugin was exported.');
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  assert.deepEqual(await fake.request('extract_project', extractPayload('sample', 'codex', 'D:/Out/')), { harness: 'codex', folders: ['D:/Out/codex'] });
  assert.equal(fake.behind.digest('sample'), digest, 'the project file is only read');
  const refused = (harness: string, folder: string, said: string) => assert.rejects(fake.request('extract_project', { id: 'sample', harness, folder }), { message: said }, `${harness} ${folder}`);
  await refused('vim', 'D:/Out', 'No Mukade adapter for the harness vim');
  await refused('codex', 'Out', 'Name the folder to extract into by its full path');
  await refused('pi', 'D:/Out', "This project's build has no adapter for pi: it has claude-code, codex, opencode");
  await refused('codex', 'D:/Out', 'D:/Out/codex already exists: choose another folder');
  await assert.rejects(fake.request('extract_project', { id: 'nope', harness: 'codex', folder: 'D:/Out' }), { message: 'That project is not in your list' });
});

test("a release answers the command's document, passes the switches on, writes no file, and is refused in the runtime's words and then in the command's", async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  const done: any = await fake.request('release_project', { id: 'sample', digest });
  assert.deepEqual(keys(done), ['branch', 'commit', 'file', 'initialized', 'pushed', 'reason', 'repository', 'tag', 'version']);
  assert.deepEqual([done.repository, done.branch, done.file, done.version, done.tag, done.pushed, done.initialized], ['https://github.com/owner/sample', 'main', 'sample.mp', '0.5.0', 'sample-v0.5.0', true, false]);
  assert.match(done.commit, /^[0-9a-f]{40}$/);
  assert.match(done.reason, /^Pushed sample\.mp to main\. No workflow of the repository calls Mukade's store workflow, /, 'a repository without the workflow: the command warns at the end of its sentence');
  assert.equal(fake.behind.digest('sample'), digest, 'a release reads the file and never writes it');
  const init: any = await fake.request('release_project', { id: 'sample', digest, init: true });
  assert.deepEqual([init.pushed, init.initialized, init.reason], [true, true, "Pushed sample.mp and .github/workflows/release.yml to main. The repository's workflow releases it as sample-v0.5.0."]);
  const dry: any = await fake.request('release_project', { id: 'sample', digest, dry_run: true, init: null });
  assert.deepEqual([dry.pushed, dry.commit], [false, null]);
  assert.match(dry.reason, /^Dry run: nothing was pushed\. It would push sample\.mp to main as the commit "Sample 0\.5\.0"\./);
  // the repository already holds this very file, and has its workflow: nothing to push is an answer, not a refusal
  Object.assign(fake.flags, { releaseHeld: true, releaseCaller: true });
  const held: any = await fake.request('release_project', { id: 'sample', digest, init: true });
  assert.deepEqual([held.pushed, held.commit, held.initialized, held.reason], [false, null, false, 'This file is already released under this version: nothing to do.']);
  Object.assign(fake.flags, { releaseHeld: false });
  const called: any = await fake.request('release_project', { id: 'sample', digest });
  assert.equal(called.reason, "Pushed sample.mp to main. The repository's workflow releases it as sample-v0.5.0.");
  // the runtime's refusals, in its order
  const refused = (payload: Record<string, unknown>, said: string) => assert.rejects(fake.request('release_project', payload), { message: said }, JSON.stringify(payload));
  await refused({ id: 'nope', digest }, 'That project is not in your list');
  await refused({ id: 'sample' }, 'Open the project again: the release names no version of its file');
  await refused({ id: 'sample', digest: 'abc' }, 'Open the project again: the release names no version of its file');
  await refused({ id: 'sample', digest, init: 'yes' }, 'init must be true or false');
  await refused({ id: 'sample', digest, dry_run: 1 }, 'dry_run must be true or false');
  // the command's
  await refused({ id: 'sample', digest: DIGEST }, CHANGED);
  fake.flags.releaseError = 'sample-v0.5.0: the same version was already released from another file: change the version';
  await refused({ id: 'sample', digest }, fake.flags.releaseError);
  fake.flags.releaseError = '';
  await fake.request('open_project', { path: 'D:/Notes/Notes.mp' });
  await refused({ id: 'notes', digest: fake.behind.digest('notes') }, 'This project names no repository: give it one with `mukade factory project edit --repository`');
});

test('a project an AI run is changing is not released; the run of another project does not hold a release back, and the file a run wrote is released on its new digest', async () => {
  const fake = createTransport('projects');
  await fake.request('open_project', { path: 'D:/Notes/Notes.mp' });
  const digest = fake.behind.digest('sample');
  await fake.request('project_job', harmonize(fake));
  await assert.rejects(fake.request('release_project', { id: 'sample', digest }), { message: 'An AI run is changing this project: wait for it to finish' });
  fake.behind.finish();
  await assert.rejects(fake.request('release_project', { id: 'sample', digest }), { message: CHANGED }, 'the run wrote the file: the digest the page read is stale');
  const after: any = await fake.request('release_project', { id: 'sample', digest: fake.behind.digest('sample') });
  assert.deepEqual([after.version, after.tag], ['0.5.1', 'sample-v0.5.1'], "the version is the file's, as the run left it");
  // a run of another project: a release is no AI run, and it waits only for a run of its own project
  await fake.request('project_job', harmonize(fake, { id: 'notes', digest: fake.behind.digest('notes') }));
  const beside: any = await fake.request('release_project', { id: 'sample', digest: fake.behind.digest('sample') });
  assert.equal(beside.pushed, true);
  fake.behind.finish('cancelled');
});


// ---------- what a run costs, and the runs that cost nothing (owner, 2026-11-29) ----------

test('a Move pin can take other inputs along: the runtime reads `moves`, the first one with its release', () => {
  const form = { budget: '5', request: '' };
  const one = changePayload('demo', DIGEST, 'move_pin', { ...form, input: 'alpha', to: 'v2' });
  assert.equal(one.moves, undefined, 'one input: the request is as before');
  const many = changePayload('demo', DIGEST, 'move_pin', { ...form, input: 'alpha', to: 'v2', also: ['beta', ' gamma ', 'alpha', ''] });
  assert.deepEqual(many.moves, [{ input: 'alpha', to: 'v2' }, { input: 'beta', to: '' }, { input: 'gamma', to: '' }]);
  assert.equal(changePayload('demo', DIGEST, 'harmonize', { ...form, also: ['beta'] }).moves, undefined, 'only a Move pin moves pins');
});

test('a frozen input moves only to a commit that is named; any other may leave the field empty for the newest', () => {
  const commit = 'c'.repeat(40);
  assert.deepEqual(moveTarget('alpha', '', false), { to: '', error: null });
  assert.deepEqual(moveTarget('alpha', '  ', true), { to: '', error: 'alpha is frozen at the commit that was reviewed: name the commit to move it to' }, "the runtime's own sentence");
  assert.equal(frozenNeedsCommit('alpha'), moveTarget('alpha', '', true).error);
  assert.deepEqual(moveTarget('alpha', commit, true), { to: commit, error: null });
  assert.deepEqual(moveTarget('alpha', 'v2', false), { to: 'v2', error: null });
  assert.match(moveTarget('alpha', 'x'.repeat(201), false).error ?? '', /^The release to move to must be one line/);
  assert.match(MOVE_FROZEN_HELP, /moves only to the commit named here/);
  assert.match(MOVE_TO_HELP, /Leave it empty for the newest release/);
});

test('the builds a file lacks are the harnesses Mukade builds that it does not hold; a rebuild names the file the page read', () => {
  assert.deepEqual(missingBuilds(['claude-code', 'codex', 'hermes', 'opencode', 'pi']), ['antigravity', 'deepseek']);
  assert.deepEqual(missingBuilds([...EXTRACT_HARNESSES]), []);
  assert.deepEqual(missingBuilds([]), [], 'a file with no build at all is a harmonization, not a rebuild');
  assert.equal(missingBuilds(undefined).length, 0);
  assert.deepEqual(rebuildPayload('demo', DIGEST), { id: 'demo', digest: DIGEST });
  assert.match(operationWords('rebuild').about, /No AI run and no cost/);
  assert.match(ACTIONS_NOTE, /No AI and no cost: Rebuild, Release, Export/);
  assert.deepEqual(exporterUpgrade({ built_with_muro: '0.12.0', muro_version: '0.13.1', export_harnesses: [...EXTRACT_HARNESSES] }),
    { needed: true, builtWith: '0.12.0', current: '0.13.1', missing: [] });
  assert.deepEqual(exporterUpgrade({ built_with_mukade: '0.12.0', mukade_version: '0.13.1', export_harnesses: [...EXTRACT_HARNESSES] }),
    { needed: true, builtWith: '0.12.0', current: '0.13.1', missing: [] });
  assert.deepEqual(exporterUpgrade({ built_with_mukade: '0.13.1', mukade_version: '0.13.1', export_harnesses: [...EXTRACT_HARNESSES] }),
    { needed: false, builtWith: '0.13.1', current: '0.13.1', missing: [] });
  assert.equal(exporterUpgrade({ built_with_mukade: null, mukade_version: '0.13.1', export_harnesses: [...EXTRACT_HARNESSES] }).needed, true, 'an older archive without recorded mukade_version can be rebuilt');
  assert.equal(exporterUpgrade({ built_with_mukade: null, mukade_version: '0.13.1', export_harnesses: [] }).needed, false, 'an unbuilt project needs harmonization, not a rebuild');
  assert.equal(exporterUpgrade({ export_harnesses: [...EXTRACT_HARNESSES] }).needed, false, 'without installed mukade_version from older backend, only missing harnesses trigger');
});

test('a running job says what its agent did last and how long ago; before it printed anything, nothing', () => {
  const job: Job = { id: 'j', status: 'running', phase: 'AI intake and harmonization', budget_usd: 5, log_path: '', message: '', time: 1000 };
  assert.equal(activityLine(job, 2000), null);
  assert.equal(activityLine({ ...job, activity: { action: 'Reading capabilities/x.md', updated: 1990 } }, 2000), 'Reading capabilities/x.md · 10 s ago');
  assert.equal(activityLine({ ...job, activity: { action: null, updated: 1800 } }, 2000), 'Last output 3 min ago');
  assert.equal(activityLine({ ...job, activity: { action: 'Running tests', updated: null } }, 2000), 'Running tests');
});

test('the fake runtime rebuilds with no AI and moves several pins in one run', async () => {
  const fake = createTransport('projects');
  const digest = fake.behind.digest('sample');
  const rebuilt: any = await fake.request('rebuild_project', { id: 'sample', digest });
  assert.equal(rebuilt.operation, 'rebuild');
  assert.equal(rebuilt.budget_usd, null);
  fake.behind.finish();
  const info: any = await fake.request('project', { id: 'sample' });
  assert.ok(info.export_harnesses.includes('antigravity'));
  await assert.rejects(fake.request('rebuild_project', { id: 'sample', digest }), { message: CHANGED });
});

// ---------- the words that say a cost, a run and a first form ----------
test('a button that starts an AI run says the most it may spend, as the form says it now; a budget that is no budget adds nothing', () => {
  assert.equal(costLabel('Harmonize', '5'), 'Harmonize · up to $5');
  assert.equal(costLabel('Add input', ' 2.50 '), 'Add input · up to $2.5');
  assert.equal(costLabel('Create project', ''), 'Create project');
  assert.equal(costLabel('Create project', '0'), 'Create project');
  assert.equal(costLabel('Create project', '500'), 'Create project', 'above the most the runtime accepts: the field says so, the button names no amount');
});

test('an adaptation is called by the names of its plugin and its harness, and by the id only of a plugin that left the list', () => {
  const job = { id: 'a', status: 'running', phase: '', budget_usd: 2, log_path: '', message: '', time: 1, plugin_id: 'docs-writer', harness: 'opencode' } as Job;
  assert.equal(adaptationTitle(job, [{ id: 'docs-writer', name: 'Docs Writer' }]), 'AI adaptation of Docs Writer for OpenCode');
  assert.equal(adaptationTitle(job, []), 'AI adaptation of docs-writer for OpenCode');
  assert.equal(adaptationTitle({ ...job, harness: 'my-harness' }, []), 'AI adaptation of docs-writer for my-harness');
  assert.equal(adaptationTitle({ ...job, plugin_id: undefined, harness: undefined }, []), 'An AI adaptation');
});

test('the phases the runtime names in its own terms are said in the words of the card; any other phase stays as the runtime said it', () => {
  assert.equal(phaseWords('AI intake and harmonization'), 'The AI is reading and harmonizing');
  assert.equal(phaseWords('Factory validation and staged build'), 'Checking and building the result');
  assert.equal(phaseWords('Registering the adapters'), 'Saving the adapted build');
  assert.equal(phaseWords(SAVING_PHASE), SAVING_PHASE);
  assert.equal(phaseWords('constructor'), 'constructor');
  assert.equal(phaseWords(undefined), '');
});

test('a new project starts with the author and the folder of the project changed last, and empty with none', () => {
  assert.deepEqual(newProjectDefaults([]), { author: '', folder: '' });
  const older = { path: 'D:/Old/First.mp', project: { author: 'someone', changed: '2026-11-10T09:00:00Z' } };
  const newer = { path: String.raw`C:\Users\you\Projects\Second.mp`, project: { author: 'you', changed: '2026-11-18T12:00:00Z' } };
  assert.deepEqual(newProjectDefaults([older, newer]), { author: 'you', folder: String.raw`C:\Users\you\Projects` });
  assert.deepEqual(newProjectDefaults([newer, older]), { author: 'you', folder: String.raw`C:\Users\you\Projects` });
  assert.deepEqual(newProjectDefaults([{ path: 'First.mp' }]), { author: '', folder: '' }, 'a file that says neither starts the form empty');
});
