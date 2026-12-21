import assert from 'node:assert/strict';
import { test } from 'node:test';
import { commandText, fieldsOf, fold, inputError, search } from '../src/help.ts';

test('search ranks a heading before a body match and accepts accents and multiple words', () => {
  const lower = { path: 'a', heading: 'History', anchor: '', body: fold('Review résumé entries') };
  const top = { path: 'b', heading: 'Résumé', anchor: '', body: fold('Review a saved item') };
  assert.deepEqual(search([lower, top], '  RESUME '), [top, lower]);
  assert.deepEqual(search([lower, top], 'saved    résumé'), [top]);
  assert.deepEqual(search([lower, top], '   '), []);
  assert.deepEqual(search([lower, top], 'missing'), []);
});

test('a command ranks ahead of an article that mentions it', () => {
  const section = { path: 'a', heading: 'Rooms', anchor: '#rooms', body: 'Use set-role'.toLowerCase() };
  const command = { ...section, command: 'mukade chat set-role --room-id ID' };
  assert.deepEqual(search([section, command], 'set-role'), [command, section]);
});

test('shell previews preserve a single literal argument with an apostrophe', () => {
  const code = 'show {FOLDER} {FOLDER} {UNKNOWN}';
  assert.deepEqual(fieldsOf(code), ['FOLDER']);
  const values = { FOLDER: "a b'$(echo x)" };
  const bash = "'a b'\\''$(echo x)'";
  const ps = "'a b''$(echo x)'";
  assert.equal(commandText(code, values, 'bash'), 'show ' + bash + ' ' + bash + ' {UNKNOWN}');
  assert.equal(commandText(code, values, 'powershell'), 'show ' + ps + ' ' + ps + ' {UNKNOWN}');
});

test('an unfinished or unsafe argument stays a placeholder', () => {
  for (const value of ['', ' ', ' --help', 'line\nbreak', 'smart’quote', 'a\u0000b']) {
    assert.ok(inputError('PROMPT', value));
    assert.equal(commandText('{PROMPT}', { PROMPT: value }, 'powershell'), '{PROMPT}');
  }
  assert.equal(commandText('{FOLDER}', {}, 'bash'), '{FOLDER}');
});

test('room names and UTC time fields reject invalid values before copying', () => {
  assert.equal(inputError('ROOM_NAME', 'review_2'), undefined);
  assert.ok(inputError('ROOM_NAME', 'a b'));
  assert.ok(inputError('ROOM_NAME', 'a'.repeat(65)));
  assert.equal(inputError('SINCE', '2024-02-29T22:04:59Z'), undefined);
  assert.ok(inputError('SINCE', '2026-02-29T22:04:59Z'));
  assert.ok(inputError('SINCE', '1'));
});
