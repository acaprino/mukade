// Mukade: what it is, how it opens and closes, and the invented data it finds.
import fs from 'node:fs';
import path from 'node:path';

/** The conversation every run finds in the invented profile. */
export const SAMPLE = {
  id: '5ab1c0de-0000-4000-8000-0000000000a1',
  other: 'Inventario biciclette', otherAnswer: 'Restano tre biciclette blu.',
  title: 'Sistemare il modulo degli orari', answer: 'Ho corretto gli orari del modulo di prova.',
};

export default {
  name: 'Mukade', repo: 'acaprino/mukade', version: 'v0.1.24', asset: '-windows-x64.zip', exe: 'Mukade/mukade-ui.exe',
  roaming: 'dev.mukade.desktop',
  env: (data) => ({ MUKADE_DATA_DIR: data }),
  ready: (page) => page.waitForSelector('[data-window-control="close"]', { state: 'attached', timeout: 60_000 }),
  close: (page) => page.click('[data-window-control="close"]'),
  /** Claude Code sessions, in the form of fixtures/claude_code. */
  seed({ home }) {
    const folder = path.join(home, '.claude/projects/D--lavoro-prova');
    fs.mkdirSync(folder, { recursive: true });
    for (const records of sampleRecords()) {
      const file = path.join(folder, records[0].sessionId + '.jsonl');
      fs.writeFileSync(file, records.map(one => JSON.stringify(one)).join('\n') + '\n');
    }
  },
};

/** The same two conversations for the Windows profile and the isolated browser preview. */
export function sampleRecords() {
  const sessionId = SAMPLE.id;
  const common = { isSidechain: false, userType: 'external', entrypoint: 'cli', cwd: 'D:\\lavoro\\prova', sessionId, version: '2.1.318', gitBranch: 'main' };
  const lines = [
    { ...common, parentUuid: null, type: 'user', message: { role: 'user', content: SAMPLE.title }, uuid: 'u1', timestamp: '2026-11-12T09:00:10.000Z' },
    { ...common, parentUuid: 'u1', type: 'assistant', message: { id: 'msg_1', type: 'message', role: 'assistant', model: 'claude-opus-5-5', content: [{ type: 'text', text: SAMPLE.answer }], stop_reason: 'end_turn', stop_sequence: null, usage: { input_tokens: 100, output_tokens: 20 } }, uuid: 'a1', timestamp: '2026-11-12T09:00:13.000Z' },
  ];
  const other = '6ab1c0de-0000-4000-8000-0000000000b2';
  const second = lines.map((row, i) => ({
    ...row, sessionId: other, uuid: i ? 'a2' : 'u2', parentUuid: i ? 'u2' : null,
    timestamp: row.timestamp.replace('11-12', '11-10'),
    message: i ? { ...row.message, id: 'msg_2', content: [{ type: 'text', text: SAMPLE.otherAnswer }] }
      : { role: 'user', content: SAMPLE.other },
  }));
  return [lines, second];
}
