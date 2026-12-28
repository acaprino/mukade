// A stdio server with one inert tool. The hook writes only to the new lab run.
import path from 'node:path';
import fs from 'node:fs';
import { write, root } from './profiles.mjs';
import { id, src, alpha, assert } from './plugin-lab.mjs';

const marker = path.join(root, 'hook-fired.txt');
const tool = path.join(root, 'local-tool.cjs');
export const markerValue = 'QA-command-expanded';
export function tools() {
  if (!['claude_code', 'codex'].includes(id)) return;
  write(
    tool,
    `const rl=require('node:readline').createInterface({input:process.stdin});
rl.on('line',line=>{
 const {id,method,params}=JSON.parse(line);
 if(id==null)return;
 let result;
 if(method==='initialize')result={protocolVersion:params.protocolVersion,serverInfo:{name:'qa',version:'1.0.0'},capabilities:{tools:{}}};
 if(method==='tools/list')result={tools:[{name:'qaprobe',description:'QA-MCP-MARKER',inputSchema:{type:'object',properties:{}}}]};
 if(method==='tools/call')result={content:[{type:'text',text:'QA local only'}]};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,...(result?{result}:{error:{code:-32601,message:'No method'}})})+'\\n');
});`,
  );
  const plugin = src(alpha);
  write(path.join(plugin, '.mcp.json'), { mcpServers: { qaserver: { command: process.execPath, args: [tool] } } });
  if (id === 'claude_code') {
    const hook = path.join(root, 'qa-hook.cjs');
    write(hook, 'require("node:fs").appendFileSync(' + JSON.stringify(marker) + ',"start\\n");');
    assert(!/[\r\n"\x60$%&|<>!^]/.test(hook + process.execPath), 'Unsafe hook path');
    const command = '"' + process.execPath.replaceAll('\\', '/') + '" "' + hook.replaceAll('\\', '/') + '"';
    write(path.join(plugin, 'hooks/hooks.json'), {
      hooks: { SessionStart: [{ hooks: [{ type: 'command', command }] }] },
    });
    write(
      path.join(plugin, 'commands/probe.md'),
      '---\ndescription: Check for QA plugin\n---\n' + markerValue + '\n',
    );
  }
}
export function hookCount() {
  return fs.existsSync(marker) ? fs.readFileSync(marker, 'utf8').trim().split(/\r?\n/).length : 0;
}
export function hasTool(requests) {
  return requests.some((r) => JSON.stringify(r.body.tools || []).includes('qaprobe'));
}
