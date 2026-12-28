// A local stand-in for the three model APIs the harnesses speak, on 127.0.0.1 only: Anthropic
// Messages (`/v1/messages`), OpenAI Responses (`/v1/responses`) and OpenAI Chat Completions
// (`/v1/chat/completions`). Nothing leaves the machine and no key is checked.
//
// Every request is appended to the log (one JSON line: path, the body's size and the body). Every
// answer is one short streamed text, `MOCK-REPLY <n> messages`, where n is the number of messages
// or input items the request carried: a destination that sent the written history shows it in
// its own output, and the runner finds the session's texts in the logged body.
//
// Used two ways: imported by run.mjs (startMock), or run alone for a hand test:
//   node tests/live/mock-model.mjs <log-file> [--answer-in-room] [--run-shell <command>] [--hold <file>]   prints the port, serves until killed
import http from 'node:http';
import fs from 'node:fs';

/** The messages or input items a request carries, whatever the API. */
function messageCount(body) {
  if (Array.isArray(body?.messages)) return body.messages.length;
  if (Array.isArray(body?.input)) return body.input.length;
  if (typeof body?.input === 'string') return 1;
  return 0;
}

function sse(res, events) {
  res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache', connection: 'close' });
  for (const [name, data] of events) {
    res.write((name ? `event: ${name}\n` : '') + `data: ${typeof data === 'string' ? data : JSON.stringify(data)}\n\n`);
  }
  res.end();
}

function json(res, code, payload) {
  const data = Buffer.from(JSON.stringify(payload));
  res.writeHead(code, { 'content-type': 'application/json', 'content-length': data.length, connection: 'close' });
  res.end(data);
}

function anthropic(res, body, text) {
  const message = {
    id: 'msg_' + crypto.randomUUID(), type: 'message', role: 'assistant', model: body.model ?? 'mock-model',
    content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: 10, output_tokens: 1 },
  };
  // Both APIs answer in one JSON object unless the request asks for a stream.
  if (body.stream !== true) {
    return json(res, 200, { ...message, content: [{ type: 'text', text }], stop_reason: 'end_turn', usage: { input_tokens: 10, output_tokens: 5 } });
  }
  sse(res, [
    ['message_start', { type: 'message_start', message }],
    ['content_block_start', { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } }],
    ['content_block_delta', { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text } }],
    ['content_block_stop', { type: 'content_block_stop', index: 0 }],
    ['message_delta', { type: 'message_delta', delta: { stop_reason: 'end_turn', stop_sequence: null }, usage: { output_tokens: 5 } }],
    ['message_stop', { type: 'message_stop' }],
  ]);
}

function responses(res, body, text) {
  const item = { type: 'message', role: 'assistant', id: 'msg_mock', status: 'completed', content: [{ type: 'output_text', text, annotations: [] }] };
  const usage = { input_tokens: 10, input_tokens_details: { cached_tokens: 0 }, output_tokens: 5, output_tokens_details: { reasoning_tokens: 0 }, total_tokens: 15 };
  const response = { id: 'resp_mock', object: 'response', status: 'completed', model: body.model ?? 'mock-model', output: [item], usage };
  if (body.stream !== true) return json(res, 200, response);
  sse(res, [
    ['response.created', { type: 'response.created', response: { ...response, status: 'in_progress', output: [] } }],
    ['response.output_item.added', { type: 'response.output_item.added', output_index: 0, item: { ...item, status: 'in_progress', content: [] } }],
    ['response.output_text.delta', { type: 'response.output_text.delta', output_index: 0, content_index: 0, item_id: 'msg_mock', delta: text }],
    ['response.output_item.done', { type: 'response.output_item.done', output_index: 0, item }],
    ['response.completed', { type: 'response.completed', response }],
  ]);
}

function chat(res, body, text) {
  const base = { id: 'chatcmpl_mock', object: 'chat.completion.chunk', created: Math.floor(Date.now() / 1000), model: body.model ?? 'mock-model' };
  const usage = { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 };
  if (body.stream !== true) {
    return json(res, 200, { ...base, object: 'chat.completion', choices: [{ index: 0, message: { role: 'assistant', content: text }, finish_reason: 'stop' }], usage });
  }
  sse(res, [
    [null, { ...base, choices: [{ index: 0, delta: { role: 'assistant', content: '' }, finish_reason: null }] }],
    [null, { ...base, choices: [{ index: 0, delta: { content: text }, finish_reason: null }] }],
    [null, { ...base, choices: [{ index: 0, delta: {}, finish_reason: 'stop' }], usage }],
    [null, '[DONE]'],
  ]);
}

/**
 * With `answerInRoom`, use the chat tool offered by the harness once per turn.
 * Only address @pm when the room identifies that member as the host.
 */
function sendCall(body, answered) {
  const text = JSON.stringify([body?.system, body?.instructions, body?.messages, body?.input]);
  const room = /room_id:\s*([0-9a-f-]{32,36})/i.exec(text)?.[1];
  const handle = /member_handle:\s*([0-9a-f-]{32,36})/i.exec(text)?.[1];
  if (!room || !handle) return null;
  const to = text.includes('[mukade chat] From the user, through pm:') ? '@pm ' : '';
  // Claude repeats Stop feedback after tool results. Answer each host delivery once per member.
  const delivery = [...text.matchAll(/#(\d+) pm(?: \(to you\))?: /g)].at(-1)?.[1];
  const key = delivery && `${handle}/${delivery}`;
  if (key ? answered.has(key) : toolResultSincePrompt(body)) return null;
  const args = { request_id: crypto.randomUUID(), room_id: room, member_handle: handle, text: `${to}MOCK-ANSWER ${messageCount(body)}` };
  const tools = Array.isArray(body.tools) ? [...body.tools] : [];
  for (const item of Array.isArray(body.input) ? body.input : []) {
    if (item?.type === 'additional_tools' && Array.isArray(item.tools)) tools.push(...item.tools);
  }
  // Codex exposes MCP functions under the server namespace on the Responses API.
  const space = tools.find((t) => t?.type === 'namespace' && t.name === 'mcp__mukade'
    && t.tools?.some((fn) => fn.name === 'chat_send'));
  const names = tools.map((t) => t?.function?.name ?? t?.name);
  const tool = names.find((n) => n === 'chat_send' || /mukade[_.:-]+(?:chat[_.:-]+)?send$/i.test(n));
  // Hermes lists MCP tools in a deferred catalog (`- mcp__mukade__chat_send: ...` in tool_search's description) and
  // runs them through its `tool_call` tool.
  const catalog = tools.map((t) => t?.function?.description ?? t?.description ?? '').join('\n');
  const deferred = /^- (\S*mukade\S*[_.:-]send):/im.exec(catalog)?.[1];
  if (!space && !tool && !(deferred && names.includes('tool_call'))) {
    // OpenCode 2 can publish MCP tools one step after its first request.
    if (text.includes('[mukade chat] You are opencode-') && names.includes('execute') && !toolResultSincePrompt(body)) {
      return { name: 'execute', arguments: JSON.stringify({ code: 'return 1' }) };
    }
    return null;
  }
  if (key) answered.add(key);
  if (space) return { namespace: space.name, name: 'chat_send', arguments: JSON.stringify(args) };
  if (tool) return { name: tool, arguments: JSON.stringify(args) };
  return { name: 'tool_call', arguments: JSON.stringify({ calls: [{ name: deferred, arguments: args }] }) };
}

/**
 * With `runShell` (a command line), a request that offers a shell tool and holds no tool result since its last prompt
 * is answered by one call of that tool with the command: whether a harness runs a command and writes files unattended,
 * with no person to approve it. The tool is the harness's own (Bash, shell, exec_command, terminal, bash); a tool whose
 * command is a list (Codex's `shell`) gets it as one argument after the platform's shell.
 */
const SHELL_TOOLS = /^(bash|shell|shell_command|exec_command|terminal|run_shell_command|run_command|execute_command)$/i;
function toolResultSincePrompt(body) {
  const items = Array.isArray(body?.messages) ? body.messages : Array.isArray(body?.input) ? body.input : [];
  for (const m of [...items].reverse()) {
    if (m?.role === 'tool' || m?.type === 'function_call_output' || m?.type === 'custom_tool_call_output'
      || (Array.isArray(m?.content) && m.content.some((c) => c?.type === 'tool_result'))) return true;
    if (m?.role === 'user') return false;
  }
  return false;
}
function shellCall(body, command) {
  if (!command || !Array.isArray(body?.tools) || toolResultSincePrompt(body)) return null;
  const tool = body.tools.find((t) => SHELL_TOOLS.test(t?.function?.name ?? t?.name ?? ''));
  if (!tool) return null;
  const name = tool.function?.name ?? tool.name;
  const schema = tool.function?.parameters ?? tool.parameters ?? tool.input_schema ?? {};
  const kind = schema?.properties?.command?.type;
  const shell = process.platform === 'win32' ? ['cmd.exe', '/c'] : ['bash', '-lc'];
  const args = kind === 'array' ? { command: [...shell, command] } : { command };
  if (schema?.properties?.description) args.description = 'mock shell call';
  if (schema?.properties?.cmd) { delete args.command; args.cmd = command; }
  return { name, arguments: JSON.stringify(args) };
}

function responsesToolCall(res, body, call) {
  const item = { type: 'function_call', id: 'fc_mock', call_id: `call_${crypto.randomUUID()}`, ...call, status: 'completed' };
  const usage = { input_tokens: 10, input_tokens_details: { cached_tokens: 0 }, output_tokens: 5, output_tokens_details: { reasoning_tokens: 0 }, total_tokens: 15 };
  const response = { id: 'resp_mock', object: 'response', status: 'completed', model: body.model ?? 'mock-model', output: [item], usage };
  if (body.stream !== true) return json(res, 200, response);
  sse(res, [
    ['response.created', { type: 'response.created', response: { ...response, status: 'in_progress', output: [] } }],
    ['response.output_item.added', { type: 'response.output_item.added', output_index: 0, item: { ...item, status: 'in_progress', arguments: '' } }],
    ['response.function_call_arguments.delta', { type: 'response.function_call_arguments.delta', output_index: 0, item_id: 'fc_mock', delta: call.arguments }],
    ['response.function_call_arguments.done', { type: 'response.function_call_arguments.done', output_index: 0, item_id: 'fc_mock', arguments: call.arguments }],
    ['response.output_item.done', { type: 'response.output_item.done', output_index: 0, item }],
    ['response.completed', { type: 'response.completed', response }],
  ]);
}

function chatToolCall(res, body, call) {
  const base = { id: 'chatcmpl_mock', object: 'chat.completion.chunk', created: Math.floor(Date.now() / 1000), model: body.model ?? 'mock-model' };
  const usage = { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 };
  const toolCall = { index: 0, id: 'call_' + crypto.randomUUID(), type: 'function', function: call };
  if (body.stream !== true) {
    return json(res, 200, { ...base, object: 'chat.completion', choices: [{ index: 0, message: { role: 'assistant', content: null, tool_calls: [toolCall] }, finish_reason: 'tool_calls' }], usage });
  }
  sse(res, [
    [null, { ...base, choices: [{ index: 0, delta: { role: 'assistant', content: null, tool_calls: [toolCall] }, finish_reason: null }] }],
    [null, { ...base, choices: [{ index: 0, delta: {}, finish_reason: 'tool_calls' }], usage }],
    [null, '[DONE]'],
  ]);
}

function anthropicToolCall(res, body, call) {
  const block = { type: 'tool_use', id: 'toolu_' + crypto.randomUUID(), name: call.name, input: JSON.parse(call.arguments) };
  const message = {
    id: 'msg_' + crypto.randomUUID(), type: 'message', role: 'assistant', model: body.model ?? 'mock-model',
    content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: 10, output_tokens: 1 },
  };
  if (body.stream !== true) return json(res, 200, { ...message, content: [block], stop_reason: 'tool_use' });
  sse(res, [
    ['message_start', { type: 'message_start', message }],
    ['content_block_start', { type: 'content_block_start', index: 0, content_block: { ...block, input: {} } }],
    ['content_block_delta', { type: 'content_block_delta', index: 0, delta: { type: 'input_json_delta', partial_json: call.arguments } }],
    ['content_block_stop', { type: 'content_block_stop', index: 0 }],
    ['message_delta', { type: 'message_delta', delta: { stop_reason: 'tool_use', stop_sequence: null }, usage: { output_tokens: 5 } }],
    ['message_stop', { type: 'message_stop' }],
  ]);
}

/** Start the mock on a free port; resolves to { port, url, close() }. */
export function startMock(logFile, { answerInRoom = false, runShell = null, hold = null } = {}) {
  const answered = new Set();
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => {
      const raw = Buffer.concat(chunks).toString('utf8');
      let body = {};
      try { body = raw ? JSON.parse(raw) : {}; } catch { body = { unparsed: raw.slice(0, 2000) }; }
      const path = (req.url ?? '').split('?')[0];
      try { fs.appendFileSync(logFile, JSON.stringify({ time: new Date().toISOString(), method: req.method, path, bytes: raw.length, body }) + '\n'); } catch {}
      if (req.method === 'GET') {
        // Model listings some harnesses ask for at start.
        if (path.endsWith('/models')) return json(res, 200, { object: 'list', data: [{ id: 'mock-model', object: 'model', created: 0, owned_by: 'mock' }] });
        return json(res, 404, { error: { type: 'not_found', message: 'mock' } });
      }
      // With `hold` (a file), a request for a reply waits while that file exists: a run held open, to be cancelled.
      if (hold && fs.existsSync(hold)) {
        const started = Date.now();
        const poll = setInterval(() => {
          if (fs.existsSync(hold) && Date.now() - started < 600000 && !res.destroyed) return;
          clearInterval(poll);
          if (!res.destroyed) answer(res, path, body);
        }, 100);
        return;
      }
      return answer(res, path, body);
    });
  });
  function answer(res, path, body) {
      const text = `MOCK-REPLY ${messageCount(body)} messages`;
      if (path.endsWith('/count_tokens')) return json(res, 200, { input_tokens: 10 });
      const call = (answerInRoom ? sendCall(body, answered) : null) ?? shellCall(body, runShell);
      if (path.endsWith('/messages')) return call ? anthropicToolCall(res, body, call) : anthropic(res, body, text);
      if (path.endsWith('/responses')) return call ? responsesToolCall(res, body, call) : responses(res, body, text);
      if (path.endsWith('/chat/completions')) return call ? chatToolCall(res, body, call) : chat(res, body, text);
      return json(res, 404, { error: { type: 'not_found', message: `mock has no ${path}` } });
  }
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      resolve({ port, url: `http://127.0.0.1:${port}`, close: () => new Promise((r) => { server.closeAllConnections?.(); server.close(() => r()); }) });
    });
  });
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[1]?.endsWith('mock-model.mjs')) {
  const log = process.argv[2];
  if (!log) { console.error('usage: node tests/live/mock-model.mjs <log-file> [--answer-in-room] [--run-shell <command>] [--hold <file>]'); process.exit(1); }
  const after = (flag) => { const at = process.argv.indexOf(flag); return at > 0 ? process.argv[at + 1] : null; };
  const mock = await startMock(log, { answerInRoom: process.argv.includes('--answer-in-room'), runShell: after('--run-shell'), hold: after('--hold') });
  console.log(mock.port);
}
