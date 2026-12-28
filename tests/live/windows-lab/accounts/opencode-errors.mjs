// Offline inspection for OpenCode 2.4.2. Never export messages, raw headers or account identifiers.
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { env, root, write } from './profiles.mjs';

const db = new DatabaseSync(env.OPENCODE_DB, { readOnly: true });
try {
  // The idle event repeats the assistant error. Only count the original assistant row.
  const source = db.prepare(`
    SELECT m.time_created AS created, s.version, s.cost, s.tokens_input, s.tokens_output,
      s.tokens_reasoning, s.tokens_cache_read, s.tokens_cache_write,
      json_extract(m.data,'$.model.id') AS model,
      json_extract(m.data,'$.error.type') AS kind,
      json_extract(m.data,'$.error.status') AS status,
      json_extract(m.data,'$.error.retryAfterMs') AS delay,
      json_extract(m.data,'$.error.response.body') AS body
    FROM session_message m JOIN session_v2 s ON m.session_id=s.id
    WHERE m.type='assistant' AND json_extract(m.data,'$.model.providerID')='opencode'
      AND json_extract(m.data,'$.error.type') IS NOT NULL
      AND EXISTS (SELECT 1 FROM session_message u WHERE u.session_id=s.id AND u.type='user'
        AND json_extract(u.data,'$.text') LIKE 'MUKADEQA % opencode.%')
    ORDER BY m.time_created
  `).all();
  const records = source.map(({ created, model, kind, status, delay, body, ...totals }) => {
    let code;
    try {
      code = JSON.parse(body)?.error?.type;
    } catch {}
    return {
      time: new Date(created).toISOString(),
      model: /^[a-z0-9.-]+-free$/.test(model) ? model : 'other',
      status,
      kind: kind === 'provider.free-limit' ? kind : 'other',
      providerError: code === 'FreeUsageLimitError' ? code : 'other',
      retryAfterMs: Number.isSafeInteger(delay) ? delay : null,
      sessionTotals: totals,
    };
  });
  write(path.join(root, 'opencode-errors.json'), records);
  console.log(JSON.stringify(records));
} finally {
  db.close();
}
