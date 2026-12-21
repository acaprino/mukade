import { useEffect, useMemo } from 'react';
import { Chat } from '@acaprino/sigrid/assemblies';
import { Dialog, Disclosure, Empty, Note, PermissionRequest } from '@acaprino/sigrid/components';
import { Button, Cluster, Column, Select, Text } from '@acaprino/sigrid/primitives';
import { api, inTauri } from '../api.ts';
import { excerpt, QUESTION_LIMIT, type Questions } from '../questions.ts';
import type { Transcript } from '../types.ts';
import { useController, useStore } from './hooks.ts';
import { HarnessMark } from './mark.tsx';

export function Ask({ thread, transcript }: { thread: Questions; transcript: Transcript }) {
  const c = useController();
  const h = c.harnesses;
  useStore(h);
  useStore(thread);
  useEffect(() => { void h.show(); }, [h]);
  const context = useMemo(() => excerpt(transcript.entries, thread.turns), [transcript, thread.turns]);
  const choices = h.inventory?.filter(one => one.ask_session) ?? [];
  const selected = choices.find(one => one.id === thread.harness) ?? choices.find(one => one.id === transcript.meta.harness) ?? choices[0];
  const pending = thread.reviewing;
  if (!selected) {
    return <Empty fill title={h.reading || (!h.error && !h.inventory) ? 'Checking available harnesses…' : 'No compatible harness found'}
      description={h.error ?? 'Ask needs an installed Claude Code, OpenCode or Pi with tools disabled and ephemeral runs.'}
      action={<Button variant="outline" disabled={h.reading} onAction={() => h.refresh()}>Check again</Button>} />;
  }
  const review = (text: string) => thread.review(selected.id, selected.display, text, context);
  return (
    <Column fill pad="lg" gap="sm">
      <Cluster gap="sm">
        <Select aria-label="Answer with" disabled={thread.busy} value={selected.id} renderMark={option => <HarnessMark harness={option.value} />}
          options={choices.map(one => ({ value: one.id, label: one.display }))}
          onValueChange={value => { thread.harness = value; thread.touch(); }} />
        <Select aria-label="Session context" disabled={thread.busy} value={String(thread.turns)}
          options={[1, 2, 5, 10].map(n => ({ value: String(n), label: n === 1 ? 'Last turn' : 'Last ' + n + ' turns' }))}
          onValueChange={value => { thread.turns = Number(value); thread.touch(); }} />
      </Cluster>
      {thread.cleanup.length ? (
        <Note tone="warning" title="The harness left temporary session data. To remove it, run the following.">
          <Text pre selectable>{thread.cleanup.join('\n')}</Text>
        </Note>
      ) : null}
      {!context ? <Empty fill title="No prompts or answers in this excerpt" description="Choose more turns or open another session." /> : (
        <Chat
          messages={thread.messages} label="Ask about this session" placeholder="Ask about this session…" maxLength={QUESTION_LIMIT}
          draft={thread.draft} onDraftChange={value => { thread.draft = value; thread.touch(); }}
          busy={thread.busy} onSend={review}
          empty={<Empty title="Ask about this session" description="Review the excerpt before each question. Replies and feedback stay in this window until you close it." />}
          onRetry={thread.busy ? undefined : message => {
            const previous = thread.messages[thread.messages.indexOf(message) - 1];
            if (previous?.from === 'user') review(previous.text);
          }}
          onVote={(message, vote) => {
            thread.vote(message.id, vote);
            c.report(vote ? 'Feedback kept in this window only' : 'Feedback removed');
          }}
          suggestions={thread.busy || thread.messages.length ? [] : [
            { id: 'handoff', label: 'Draft a handoff note' }, { id: 'tests', label: 'Which tests passed?' }, { id: 'open', label: 'List open questions' },
          ]}
          tools={<Text variant="note">{inTauri ? 'No tools' : 'Browser preview'} · {context.length.toLocaleString()} characters</Text>}
        />
      )}
      {/* Kept in the page while it is closed, so that it gives the focus back to the question. */}
      <Dialog open={pending !== null} title="Review question" width="lg" onOpenChange={open => { if (!open) thread.cancel(); }}>
        {pending ? (
          <Column gap="md">
            <Text variant="strong" pre>{pending.question}</Text>
            <Disclosure label="Exact text to send" summary={pending.prompt.length.toLocaleString() + ' characters'}>
              <Text as="p" variant="soft" pre selectable>{pending.prompt}</Text>
            </Disclosure>
            <PermissionRequest title={'Ask ' + pending.display + ' once?'} target={transcript.title}
              reason="An ephemeral request with tools disabled. The original session will stay unchanged."
              caution={inTauri ? { title: 'The configured provider may receive and retain this text.', text: 'Check the excerpt for private data. Provider charges may apply.' } : undefined}
              note={inTauri ? 'Only this request is authorized.' : 'Browser preview. No request goes to a provider.'}
              allowLabel="Send once" denyLabel="Edit question" onAllow={() => void thread.send(api.askSession)} onDeny={() => thread.cancel()} />
          </Column>
        ) : null}
      </Dialog>
    </Column>
  );
}
