import * as React from 'react';
import { Button, Card, Column, Grid, Icon, Section, Split, Text } from '@acaprino/sigrid/primitives';
import type { InstalledPlugin, Target } from './types.ts';
import { adoptionRow, filesMissing, listing, unlisted } from './model.ts';
import { useNotify } from '@acaprino/sigrid/shell';
import { useRegistry } from './registry.tsx';
import { message } from './format.ts';
import { RefusalLine } from './errors.tsx';
import { registryWrite } from './registryWrite.ts';
import { useSync } from './useSync.tsx';

export const NO_FOLDER = 'It reports no folder, so the list has nothing to point at: add it with Add plugin, giving its source.';

/** Whether the list can take this installed plugin as it is: it has a folder to point at. */
export const listable = (installed: InstalledPlugin): boolean => !!installed.path;

export function useAddToList(): { add(installed: InstalledPlugin, target: Target, quiet?: boolean): Promise<{ error: string | null } | null>; adding: string | null } {
  const { snapshot, request } = useRegistry();
  const { adopt, plan } = useSync();
  const notify = useNotify();
  const latest = React.useRef({ snapshot, plan });
  latest.current = { snapshot, plan };
  const working = React.useRef(false);
  const [adding, setAdding] = React.useState<string | null>(null);
  const add = React.useCallback(async (installed: InstalledPlugin, target: Target, quiet = false): Promise<{ error: string | null } | null> => {
    const { snapshot: held, plan: checked } = latest.current;
    if (working.current || !held) return null;
    working.current = true;
    setAdding(`${target.id}:${installed.id}`);
    try {
      const { plugin, adopt: adoption } = listing(installed, target, held.registry.revision, adoptionRow(held, target, installed, checked));
      adopt(await registryWrite(request, held.registry.revision, 'save_plugin', { plugin, adopt: adoption }));
      if (!quiet) notify(added(installed));
      return { error: null };
    } catch (e) { return { error: message(e) }; }
    finally { working.current = false; setAdding(null); }
  }, [request, adopt, notify]);
  return { add, adding };
}

/** What is said when a plugin was added to the list. */
export const added = (installed: InstalledPlugin): string => `${installed.name} added to your list.`;

const lineOf = (installed: InstalledPlugin, target: Target): string => `${installed.version} · on ${target.name}${filesMissing(installed)}`;

export function Unlisted() {
  const { snapshot } = useRegistry();
  const { plan } = useSync();
  const { add, adding } = useAddToList();
  const [failure, setFailure] = React.useState<string | null>(null);
  const items = snapshot ? unlisted(snapshot, plan) : [];
  if (!snapshot || !items.length) return null;
  async function addToList(installed: InstalledPlugin, target: Target): Promise<void> {
    setFailure(null);
    const result = await add(installed, target);
    if (result?.error) setFailure(result.error);
  }

  return (
    <Card pad="lg" gap="md">
      <Section title="Installed, not in your list" icon={<Icon name="download" />} gap="md">
        <Text variant="note">Only plugins you add to the list are kept in sync.</Text>
        {failure ? <RefusalLine>{failure}</RefusalLine> : null}
        <Grid as="ul" min="lg" gap="sm" aria-label="Plugins installed, not in your list">
          {items.map(({ target, plugin }) => {
            const row = adoptionRow(snapshot, target, plugin, plan);
            const label = row ? "Adopt as " + row.name : "Add to my list";
            const key = `${target.id}:${plugin.id}`;
            return (
              <Column key={key} as="li" pad="sm" gap="xs">
                <Split gap="sm">
                  <Text variant="strong" truncate>{plugin.name}</Text>
                  {row || listable(plugin)
                    ? <Button variant="outline" size="sm" aria-label={label + " · " + plugin.name} loading={adding === key} loadingText="Adding…" disabled={adding !== null && adding !== key} onClick={() => void addToList(plugin, target)}><Icon name="plus" />{label}</Button>
                    : null}
                </Split>
                <Text variant="note" pre>{lineOf(plugin, target)}{row || listable(plugin) ? '' : ` ${NO_FOLDER}`}</Text>
              </Column>
            );
          })}
        </Grid>
      </Section>
    </Card>
  );
}
