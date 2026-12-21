// The same snippets are useful as plain text on GitHub and as editable examples in Help.
import { useState } from 'react';
import { CodeBox } from '@acaprino/sigrid/code';
import { FormField, type MarkdownPlugin } from '@acaprino/sigrid/components';
import { GraphCanvas, type GraphEdge } from '@acaprino/sigrid/graph';
import { Column, Input, Text } from '@acaprino/sigrid/primitives';
import { ROOM_ROLES } from '../chatmodel.ts';
import { commandText, fieldsOf, inputError, inputs } from '../help.ts';

function Example({ code }: { code: string }) {
  const keys = fieldsOf(code);
  const [values, setValues] = useState<Record<string, string>>(() =>
    Object.fromEntries(keys.map(k => [k, inputs[k].defaultValue ?? ''])));
  const ready = keys.every(k => !inputError(k, values[k]));
  return (
    <Column gap="sm">
      {keys.map(key => (
        <FormField key={key} label={inputs[key].label} error={values[key] ? inputError(key, values[key]) : undefined}>
          <Input autoComplete="off" spellCheck={false} placeholder={inputs[key].hint} value={values[key]}
            onChange={event => setValues({ ...values, [key]: event.target.value })} />
        </FormField>
      ))}
      <CodeBox defaultWrap wrapToggle copyable={ready} tabsLabel="Shell" items={[
        { id: 'powershell', label: 'PowerShell', language: 'powershell', code: commandText(code, values, 'powershell') },
        { id: 'bash', label: 'Bash', language: 'bash', code: commandText(code, values, 'bash') },
      ]} />
      <Text variant="note">{ready ? 'Preview only. Copy the command to run it in your terminal.' : 'Complete the fields to enable copying.'}</Text>
    </Column>
  );
}

const roles = ROOM_ROLES.map(([, label]) => ({ id: label, label, width: 124 }));
const roleHelp = Object.fromEntries(ROOM_ROLES.map(([, label, permissions]) => [label, permissions]));

function RoleMap({ edges }: { edges: GraphEdge[] }) {
  const [selected, select] = useState<string | null>('Lead');
  return (
    <Column gap="sm">
      <GraphCanvas aria-label="Example interactions between four room roles" nodes={roles} edges={edges}
        direction="down" model="graph" selected={selected} onSelect={select} search={false} />
      <Text variant="soft">{selected ? selected + ' · ' + roleHelp[selected] : 'Select a role to see its permissions.'}</Text>
    </Column>
  );
}

// Only the named role diagram is interactive. Leave any other diagram as copyable source.
const roleDiagram: MarkdownPlugin = {
  languages: ['mermaid'],
  render({ code, source }) {
    const [header, ...lines] = code.trim().split('\n');
    if (header !== 'flowchart TD') return source;
    const edges: GraphEdge[] = [];
    for (const line of lines) {
      const match = /^(\w+) -->\|([^|]+)\| (\w+)$/.exec(line.trim());
      if (!match || !Object.hasOwn(roleHelp, match[1]) || !Object.hasOwn(roleHelp, match[3])) return source;
      const [, from, label, to] = match;
      edges.push({ id: String(edges.length), from, to, label, labelShown: 'always', kind: 'child', directed: true,
        style: from === 'Observer' ? 'dotted' : 'solid', tone: from === 'Lead' ? 'accent' : 'default' });
    }
    return <RoleMap edges={edges} />;
  },
};

export const examples: MarkdownPlugin[] = [
  { languages: ['mukade'], render: ({ code }) => <Example key={code} code={code} /> },
  roleDiagram,
];
