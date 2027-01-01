// Served only to a @profilo page, with the two sets of records from setup.mjs prepended.
// Keep the real preview for everything outside the session reader and stopped service.
import { answer as fallback } from '/src/mock.ts?original';

const sessions = records.map(([user, assistant]) => ({
  id: user.sessionId, title: user.message.content, updated: assistant.timestamp, archived: false,
  cwd: user.cwd, path: 'D:\\QA\\.claude\\projects\\D--lavoro-prova\\' + user.sessionId + '.jsonl',
}));

export async function answer(command, args = {}) {
  if (command === 'installations') {
    const data = await fallback(command, args);
    const claude = data.installations.find(row => row.key === 'claude_code');
    if (!claude) throw Error('Claude Code assente in anteprima');
    return { ...data, installations: [{ ...claude, count: sessions.length }] };
  }
  if (command === 'sessions') return sessions;
  if (command === 'chat_status') return { state: 'stopped', data_dir: 'QA' };
  if (command !== 'transcript' && command !== 'raw') return fallback(command, args);
  const position = sessions.findIndex(row => row.id === args.id);
  const sample = records[position];
  if (!sample) throw Error('Sessione di prova assente');
  if (command === 'raw') {
    const index = args.offset ?? 0;
    const record = sample[index];
    return { total: sample.length, items: [{ index, entry_id: record.uuid, kind: 'step', raw: [record] }] };
  }
  return {
    meta: { ...sessions[position], harness: 'claude_code', entries: sample.length, models: [], branches: 0 },
    rows: sample.map((row, index) => ({
      index, role: row.type, entry_id: row.uuid, time: row.timestamp,
      text: row.type === 'user' ? row.message.content : row.message.content[0].text, truncated: false, error: false,
    })),
    hidden_turns: 0, total_turns: 1,
  };
}
