import { Note } from '@acaprino/sigrid/components';
import { Text } from '@acaprino/sigrid/primitives';

export function NotSaved({ text: said }: { text: string }) {
  return <Note tone="error" title="Not saved">{said}</Note>;
}

export function RefusalLine({ children }: { children: React.ReactNode }) {
  return <Note tone="error" title={<Text>{children}</Text>} />;
}
