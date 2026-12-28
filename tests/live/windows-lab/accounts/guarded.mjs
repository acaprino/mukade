// Local form of the test relay. Only the parent holds the OpenRouter credential.
// No request/reply bodies are logged. Use in a dedicated single-user VM.
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import path from 'node:path';
import { options, env } from './profiles.mjs';

const key = process.env.OPENROUTER_API_KEY;
if (!options.live || !key || options.native || options.bridge)
  throw Error('Use --live with OPENROUTER_API_KEY in the parent environment');
const port = 19562;
const address = '127.0.0.1';
const endpoints = ['/responses', '/chat/completions', '/messages'];
const models = ['anthropic/claude-haiku-4.5', 'openai/gpt-4.1-mini'];
let requests = 0;
const server = createServer(async (req, res) => {
  const stop = (code) => {
    res.writeHead(code);
    res.end();
  };
  const endpoint = req.url.split('?')[0].replace(/^\/v1\//, '/');
  if (
    req.headers.host !== address + ':' + port ||
    req.headers.origin ||
    req.method !== 'POST' ||
    !endpoints.includes(endpoint)
  )
    return stop(404);
  try {
    let body = '';
    req.setEncoding('utf8');
    for await (const part of req) {
      body += part;
      if (body.length > 220000) return stop(413);
    }
    const input = JSON.parse(body);
    if (
      !models.includes(input.model) ||
      !body.includes('alpha,beta') ||
      !body.includes('MUKADEQA') ||
      body.includes(key)
    )
      return stop(400);
    if (++requests > 15) return stop(429);
    for (const name of [
      'tools',
      'tool_choice',
      'parallel_tool_calls',
      'metadata',
      'context_management',
      'betas',
      'thinking',
      'output_config',
      'reasoning',
      'include',
      'prompt_cache_key',
      'safety_identifier',
      'service_tier',
      'previous_response_id',
      'store',
      'max_completion_tokens',
    ])
      delete input[name];
    if (endpoint === '/responses') {
      input.max_output_tokens = 100;
      input.store = false;
    } else input.max_tokens = 100;
    const headers = { 'Content-Type': 'application/json', Authorization: 'Bearer ' + key };
    if (endpoint === '/messages') headers['anthropic-version'] = '2023-06-01';
    const upstream = await fetch('https://openrouter.ai/api/v1' + endpoint, {
      method: 'POST',
      headers,
      body: JSON.stringify(input),
      redirect: 'error',
      signal: AbortSignal.timeout(60000),
    });
    const reply = await upstream.text();
    console.error('OpenRouter', endpoint, input.model, upstream.status);
    if (!upstream.ok) return stop(upstream.status);
    if (reply.includes(key) || /function_call|tool_use|custom_tool_call|"tool_calls"\s*:\s*\[\s*\{/.test(reply))
      return stop(502);
    res.writeHead(200, { 'Content-Type': upstream.headers.get('content-type') || 'application/json' });
    res.end(reply);
  } catch {
    return stop(502);
  }
});
server.listen(port, address);
await once(server, 'listening');
try {
  const script = path.join(import.meta.dirname, options.copilot ? 'copilot.mjs' : 'live.mjs');
  const child = spawn(
    process.execPath,
    [script, ...process.argv.slice(2), '--bridge', 'http://' + address + ':' + port],
    { env, stdio: 'inherit' },
  );
  const [status] = await once(child, 'exit');
  process.exitCode = status ?? 1;
} finally {
  server.close();
  server.closeAllConnections();
}
