// Replay a real directed exchange with the window's clock advanced, without holding the model open.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { recipientRefusal, unansweredMentions } from '../../apps/desktop/src/chatmodel.ts';

const { events, members, target, request } = JSON.parse(readFileSync(0, 'utf8'));
const agent = members.find(m => m.member_id === target);
const room = { room_id: agent.room_id, closed_at: null };
const index = events.findIndex(e => e.event_id === request);
assert.ok(index >= 0);
const at = Date.parse(events[index].timestamp);
const beforeReply = events.slice(0, index + 1);
const pending = (history, ms) => unansweredMentions(room, history, members, at + ms).get(target)?.event_id;
assert.equal(pending(beforeReply, 59_999), undefined);
assert.equal(pending(beforeReply, 60_000), request);
assert.equal(pending(events, 60_000), undefined);
assert.equal(recipientRefusal('hello', [agent.name], members), null);
assert.ok(recipientRefusal('hello', [agent.name], [{ ...agent, left_at: events[index].timestamp }]));
