import { Maintenance } from './maintenance.tsx';
// The details of the copy of a harness chosen on the Harnesses page, in Sigrid's `Inspector` (not modal: the cards stay beside it):
// what `vago describe` says of it. Its summary, its home with what it holds and how much, who shares it, what stays outside it.
import { DescriptionList, Empty, ItemList, ItemRow, Note, type DescriptionItem } from '@acaprino/sigrid/components';
import { Inspector, useAppShell } from '@acaprino/sigrid/layout';
import { Badge, Button, Cluster, Column, Icon, Loading, Section, Skeleton, Text, TextList } from '@acaprino/sigrid/primitives';
import {
  formatSize, mergeInspectorRecord, shortPartName, type HomeInspection, type InstallationDescription, type InstallationRecord,
} from '../finder.ts';
import type { LoadStatus } from '../findercontroller.ts';
import { useController, useDocked, useStore } from './hooks.ts';

function HomeDetailsSection({
  active,
  description,
  inspection,
  describeStatus,
}: {
  active: InstallationRecord;
  description: InstallationDescription | null;
  inspection: HomeInspection | null;
  describeStatus: LoadStatus;
}) {
  const existingParts = inspection?.parts.filter((part) => part.exists) ?? [];
  const homeItems: (DescriptionItem | null)[] = [
    { name: 'Path', value: active.home.path ?? 'none', code: Boolean(active.home.path) },
    { name: 'Source', value: active.home.source, code: true },
    { name: 'Size', value: active.home.exists ? formatSize(active.home.size_bytes, active.home.size_approximate) : 'Not created yet' },
    {
      name: 'Login',
      value: active.home.login_note
        ? `${active.home.login_present ? 'Present' : 'Not detected'} (${active.home.login_note})`
        : active.home.login_present
          ? 'Present'
          : 'Not detected',
    },
    active.config?.path
      ? { name: 'Config', value: `${active.config.path} (${active.config.source})`, code: true }
      : null,
    description?.sharing_home_with && description.sharing_home_with.length > 0
      ? { name: 'Shared with', value: description.sharing_home_with.join(', ') }
      : null,
    inspection?.hermes_profiles && inspection.hermes_profiles.length > 0
      ? {
          name: 'Profiles',
          value: inspection.hermes_active_profile
            ? `${inspection.hermes_profiles.join(', ')} (active: ${inspection.hermes_active_profile})`
            : inspection.hermes_profiles.join(', '),
        }
      : null,
  ];

  return (
    <Section title="Home" level={3} icon={<Icon name="folder" />}>
      <DescriptionList aria-label={`${active.name} home`} items={homeItems} />
      {describeStatus === 'loading' && !inspection ? (
        <Loading label="Inspecting home entries">
          <Column gap="xs">
            <Skeleton line />
            <Skeleton line width="80%" />
            <Skeleton line width="65%" />
          </Column>
        </Loading>
      ) : existingParts.length > 0 ? (
        <DescriptionList
          aria-label={`${active.name} home entries`}
          values="end"
          items={existingParts.map((part) => ({
            name: shortPartName(part.path, active.home.path),
            value: formatSize(part.size_bytes, part.size_approximate),
            note: part.disposable && part.verified && part.kind !== 'history' ? 'disposable' : part.kind,
          }))}
        />
      ) : null}
    </Section>
  );
}

function CoTenantsSection({ inspection }: { inspection: HomeInspection }) {
  if (inspection.co_tenants.length === 0 && inspection.services.length === 0) {
    return null;
  }
  return (
    <Section title="Co-tenants and services" level={3} icon={<Icon name="layers" />}>
      <ItemList aria-label="Co-tenants and background services">
        {inspection.co_tenants.map((tenant) => (
          <ItemRow
            key={`tenant:${tenant.name}`}
            plain
            wrapTitle
            wrapDescription
            title={tenant.name}
            description={tenant.impact}
            end={tenant.present ? <Badge variant="outline">Present</Badge> : <Badge variant="secondary">Not detected</Badge>}
          />
        ))}
        {inspection.services.map((svc) => (
          <ItemRow
            key={`service:${svc.name}`}
            plain
            wrapTitle
            wrapDescription
            title={svc.name}
            description={svc.stop_command ? `Stop it with: ${svc.stop_command}` : undefined}
            meta={svc.running && svc.pid ? `PID ${svc.pid}` : undefined}
            end={svc.running ? <Badge tone="spot">Running</Badge> : <Badge variant="secondary">Stopped</Badge>}
          />
        ))}
      </ItemList>
    </Section>
  );
}

export function InstallationInspector() {
  const c = useController();
  const finder = c.finder;
  useStore(finder);
  useDocked(c, useAppShell().inspector === 'docked');
  const { description, describeStatus } = finder;
  const active = mergeInspectorRecord(finder.selectedRecord, description);
  const inspection = description?.inspection ?? null;
  const conflicts = active
    ? [
        ...active.home.conflicts.map((conflict) => `${conflict.source}: ${conflict.path}`),
        ...(active.home.unreadable_sources ?? []).map((source) => `could not be read: ${source}`),
      ]
    : [];
  const summary: (DescriptionItem | null)[] = active
    ? [
        { name: 'Target', value: active.target, code: true },
        { name: 'Status', value: active.bundled ? `${active.status} (bundled, not managed)` : active.active ? `${active.status} (active on PATH)` : active.status },
        { name: 'Kind', value: active.origin === 'mukade_sandbox' ? 'portable (Mukade sandbox)' : active.kind },
        { name: 'Method', value: active.method, code: true },
        { name: 'Version', value: active.version ?? 'unknown', code: Boolean(active.version) },
        active.latest_version ? { name: 'Latest', value: active.latest_version, code: true } : null,
        { name: 'Executable', value: active.executable?.path ?? 'Not found', code: Boolean(active.executable) },
        active.folder ? { name: 'Folder', value: active.folder, code: true } : null,
        description?.versions_kept?.length ? { name: 'Versions kept', value: description.versions_kept.join(', '), code: true } : null,
      ]
    : [];
  return (
    <Inspector
      title={active ? active.name : 'Details'}
      open={finder.detailsOpen}
      onOpenChange={(open) => finder.setDetailsOpen(open)}
      footer={active ? (
        <Cluster gap="sm" justify="end">
          {active.kind === 'portable' && active.status === 'missing' && active.folder ? (
            <Button variant="outline" size="sm" title="Its folder is gone: stop listing this copy" onAction={() => finder.forget(active)}>
              <Icon name="clearFilter" />Forget copy
            </Button>
          ) : null}
          <Button variant="ghost" size="sm" onAction={() => finder.describe()} loading={describeStatus === 'loading'} loadingText="Reading…">
            <Icon name="refresh" />Read again
          </Button>
        </Cluster>
      ) : undefined}
    >
      {active ? (
        <Column gap="lg" pad="md">
          {describeStatus === 'error' ? (
            <Note
              tone="error"
              title="The details could not be read"
              actions={<Button variant="outline" size="sm" onAction={() => finder.describe()}><Icon name="refresh" />Retry</Button>}
            >
              {finder.describeError}
            </Note>
          ) : null}
          <Maintenance key={active.target} item={active} />
          {active.marker_error ? <Note tone="error" announce={false} title="Unreadable or incompatible portable marker">{active.marker_error}</Note> : null}
          {description?.moved_recovery ? <Note tone="warning" announce={false} title="Portable folder moved">{description.moved_recovery}</Note> : null}
          {active.interrupted_operation ? <Note tone="warning" announce={false} title="Interrupted operation lock">{active.interrupted_operation}</Note> : null}
          {conflicts.length ? (
            <Note tone="warning" announce={false} title="Home resolution warning" items={conflicts}>
              Other sources point to a different home folder or could not be read.
            </Note>
          ) : null}
          {inspection?.credential_overrides.length ? (
            <Note tone="info" announce={false} title="Credential overrides active">
              <Text as="p">Environment variables set (values not read): {inspection.credential_overrides.join(', ')}</Text>
            </Note>
          ) : null}
          <DescriptionList aria-label={`${active.name} summary`} items={summary} />
          <HomeDetailsSection active={active} description={description} inspection={inspection} describeStatus={describeStatus} />
          {inspection ? <CoTenantsSection inspection={inspection} /> : null}
          {inspection?.outside_writes.length ? (
            <Section title="Stays outside home" level={3} icon={<Icon name="info" />}>
              <TextList items={inspection.outside_writes} />
            </Section>
          ) : null}
        </Column>
      ) : (
        <Empty
          fill
          icon={<Icon name="package" />}
          title="No copy selected"
          description="Choose a copy on a harness card to see its home folder, its login, who shares it and its services."
        />
      )}
    </Inspector>
  );
}
