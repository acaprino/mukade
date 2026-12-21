import { useEffect, useMemo, useRef, useState } from 'react';
import { Tree, type TreeNode } from '@acaprino/sigrid/assemblies';
import { CopyButton, Dialog, Empty, ItemRow, SearchField } from '@acaprino/sigrid/components';
import { Panel, SplitPane, ToolbarButton, ToolbarGroup } from '@acaprino/sigrid/layout';
import { MarkdownDocument } from '@acaprino/sigrid/markdown';
import { Badge, Cell, Cluster, Column, Icon, Text } from '@acaprino/sigrid/primitives';
import { VirtualList } from '@acaprino/sigrid/virtual';
import { guides, pages, topics } from './guides.ts';
import { useRanked } from '../search/useRanked.ts';
import { home, linkTarget, search } from '../help.ts';
import { examples } from './helpExamples.tsx';
import { useController } from './hooks.ts';

const paths = new Set(pages.keys());
const leaf = (id: string, name?: string): TreeNode => ({ id, name: name ?? pages.get(id)!.name, icon: 'file' });
const group = (name: string, children: TreeNode[]): TreeNode => ({ id: name, name, icon: 'folder', openIcon: 'folderOpen', children });
const guide = (file: string, name: string) => leaf('usage/' + file + '.md', name);
const tree: TreeNode[] = [
  leaf(home, 'Using Mukade'),
  group('Getting started', [
    guide('getting-started', 'First session copy'),
    leaf('desktop.md', 'Desktop guide'), guide('configuration', 'Configuration'),
  ]),
  group('CLI commands', [
    guide('examples', 'Examples by task'), guide('commands', 'Command reference'),
    guide('plugin-cli', 'Plugin and factory examples'),
    guide('plugins', 'Plugins'), guide('factory', 'Factory CLI'), guide('vago', 'Vago CLI'), guide('automation', 'Automation & JSON'),
  ]),
  group('Cookbook', [
    guide('recipes', 'Interactive recipes'), guide('finding-sessions', 'Find sessions'), guide('moving-sessions', 'Move sessions'),
    guide('what-travels', 'Transfer options'), leaf('reading-large-sessions.md', 'Large sessions'),
    guide('work-and-handoff', 'Work & handoff'), guide('ask-and-models', 'Ask & models'), guide('model-registry', 'Model registry'),
    guide('remote-models', 'APIs & local servers'), guide('mcp-vision', 'MCP & images'),
    guide('managing-harnesses', 'Install & update'), guide('projects', 'Workflows & projects'),
  ]),
  group('Swarm', [guide('swarm', 'Roles and permissions'), guide('chat', 'Chat rooms'), guide('chat-remote', 'Remote agents')]),
  guide('troubleshooting', 'Troubleshooting'),
  group('Harness guides', [...paths].filter(path => path.startsWith('usage/harnesses/')).map(path => leaf(path))),
  leaf('README.md', 'Technical references'),
];

export default function Help() {
  const c = useController();
  const field = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [single, setSingle] = useState(false);
  const [indexOpen, showIndex] = useState(false);
  const [expanded, expand] = useState(['Getting started', 'CLI commands']);
  const [external, showExternal] = useState('');
  const [history, setHistory] = useState<{ location: string; command?: string }[]>([{ location: c.helpPage, command: c.helpCommand }]);
  const [position, setPosition] = useState(0);
  const [reset, setReset] = useState(0);
  const { location, command } = history[position];
  const [path, anchor] = location.split('#');
  const page = pages.get(path)!;
  const ranked = useRanked(guides, query);
  const results = useMemo(() => {
    const matches = query.trim().startsWith('"') ? [] : search(topics, query);
    return [...new Set([...matches, ...(ranked?.hits.map(i => topics[i]) ?? [])])];
  }, [query, ranked]);
  const searching = !!query.trim();
  const open = (next: string, example?: string) => {
    showIndex(false);
    if (next === location && command === example) {
      setReset(n => n + 1);
      return;
    }
    setHistory([...history.slice(0, position + 1), { location: next, command: example }]);
    setPosition(position + 1);
  };
  // Kept while Help is out of sight: a topic chosen elsewhere opens in it.
  useEffect(() => { c.openTopic = open; });
  const follow = (href: string) => {
    const target = linkTarget(path, href, paths);
    if (target?.local) open(target.local);
    else if (target?.web) showExternal(target.web);
    else c.report('This address is unavailable.', true);
  };
  useEffect(() => {
    c.helpPage = location;
    c.helpCommand = command;
    const branch = tree.find(n => n.children?.some(child => child.id === path));
    if (branch) expand(prev => prev.includes(branch.id) ? prev : [...prev, branch.id]);
    if (anchor) {
      const frame = requestAnimationFrame(() => {
        // Tables have one section anchor for many rows. Take a matching command straight into view.
        const row = command && Array.from(document.querySelectorAll('td code')).find(code => code.textContent === command);
        if (row) row.scrollIntoView({ block: 'center' });
        else document.getElementById(anchor)?.scrollIntoView({ block: 'start' });
      });
      return () => cancelAnimationFrame(frame);
    }
  }, [c, path, location, anchor, command, single, indexOpen, reset]);
  useEffect(() => {
    c.focusHelp = () => {
      showIndex(true);
      requestAnimationFrame(() => field.current?.focus());
    };
    return () => { c.focusHelp = () => {}; };
  }, [c]);

  const index = (
    <Panel title="Help" actions={<Badge variant="secondary" title="Local BM25 and multilingual embeddings. Double quotes search for a phrase.">{!searching ? 'Offline' : !ranked || ranked.mode === 'loading' ? 'Searching…' : ranked.mode === 'hybrid' ? 'Semantic + BM25' : 'BM25'}</Badge>} tools={
      <Cell grow>
        <SearchField ref={field} aria-label="Search all guides" placeholder="Search commands or topics"
          value={query} onValueChange={setQuery} onKeyDown={e => {
            if (e.key === 'Enter' && results.length) open(results[0].path + results[0].anchor, results[0].command);
          }} />
      </Cell>
    }>
      {!searching ? (
        <Tree fill aria-label="Help topics" nodes={tree} expanded={expanded} onExpandedChange={expand}
          selected={path} onSelect={(id, node) => { if (!node.children) open(id); }} />
      ) : !results.length ? (
        !ranked || ranked.mode === 'loading' ? <Empty fill title="Searching guides…" /> :
          <Empty fill title="No results" description="Try a command name or a shorter word." />
      ) : (
        <VirtualList key={query} fill variable aria-label="Search results" count={results.length}
          rowKey={i => results[i].path + results[i].anchor + (results[i].command ?? '')} pad="sm">
          {i => {
            const item = results[i];
            const target = item.path + item.anchor;
            return <ItemRow title={item.command ?? item.heading} wrapTitle wrapDescription
              description={item.command ? item.heading : pages.get(item.path)!.name}
              actions={item.command ? <CopyButton value={item.command} /> : undefined}
              current={item.command === command && location === target} onClick={() => open(target, item.command)} />;
          }}
        </VirtualList>
      )}
    </Panel>
  );

  return (
    <Column fill>
      <SplitPane defaultSize={305} minStart={255} minEnd={480} storageKey="mukade.split.help"
        start={index} startLabel="Index and search" endLabel="Guide" label="Resize index"
        show={indexOpen ? 'start' : 'end'} onPanesChange={n => setSingle(n === 1)}>
        <MarkdownDocument key={location + ':' + reset} docId={path} fill value={page.text} aria-label={page.name} mode="read"
          onLink={follow} plugins={examples} tools={
            <ToolbarGroup aria-label="Guide navigation">
              {single ? <ToolbarButton label="Index" keepWord icon={<Icon name="search" />} onClick={() => showIndex(true)}>Index</ToolbarButton> : null}
              <ToolbarButton label="Back" icon={<Icon name="moveLeft" />} disabled={position === 0} onClick={() => setPosition(position - 1)} />
              <ToolbarButton label="Forward" icon={<Icon name="moveRight" />} disabled={position === history.length - 1} onClick={() => setPosition(position + 1)} />
              <ToolbarButton label="Help home" icon={<Icon name="home" />} onClick={() => open(home)} />
            </ToolbarGroup>
          } />
      </SplitPane>
      {external ? (
        <Dialog open title="External link" onOpenChange={visible => { if (!visible) showExternal(''); }}>
          <Column gap="md">
            <Text>This page requires an internet connection. Copy the link to open it in your browser.</Text>
            <Cluster><Cell grow><Text selectable mono>{external}</Text></Cell><CopyButton value={external} /></Cluster>
          </Column>
        </Dialog>
      ) : null}
    </Column>
  );
}
