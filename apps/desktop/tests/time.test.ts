import { test } from 'node:test';
import assert from 'node:assert/strict';
import { clockTime, longTime, shortTime } from '../src/time.ts';

test('short times: today, yesterday, a date, in the app’s locale on a 24-hour clock', () => {
  const now = new Date(2026, 10, 12, 15, 0);
  assert.equal(shortTime(new Date(2026, 10, 12, 9, 5).toISOString(), now), '09:05');
  assert.equal(shortTime(new Date(2026, 10, 12, 21, 5).toISOString(), now), '21:05');
  assert.equal(shortTime(new Date(2026, 10, 11, 9, 5).toISOString(), now), 'yesterday');
  assert.equal(shortTime(new Date(2026, 10, 3).toISOString(), now), 'Nov 3');
  assert.equal(shortTime(new Date(2025, 0, 3).toISOString(), now), 'Jan 3, 2025');
  assert.equal(shortTime(undefined, now), '');
  assert.equal(shortTime('not a time', now), 'not a time');
});

test('an event’s clock and the long form use the same 24-hour clock', () => {
  const at = new Date(2026, 11, 16, 23, 52, 15);
  assert.equal(clockTime(at.toISOString()), '23:52:15');
  assert.equal(longTime(at.toISOString()), 'Dec 16, 2026, 23:52:15');
  assert.equal(longTime(at), 'Dec 16, 2026, 23:52:15');
  assert.equal(clockTime('later'), 'later');
});
