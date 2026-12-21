import { useEffect, useMemo, useState } from 'react';
import { SearchScope } from './client.ts';
import type { Document } from './rank.ts';
import type { Answer } from './worker.ts';

export function useRanked(documents: readonly Document[], input: string) {
  const query = input.trim();
  const scope = useMemo(() => new SearchScope(), []);
  const [result, setResult] = useState<{ documents: readonly Document[]; query: string; answer: Answer }>();
  useEffect(() => () => scope.clear(), [scope]);
  useEffect(() => {
    if (!query || !documents.length) {
      scope.clear();
      setResult(undefined);
      return;
    }
    const timer = window.setTimeout(() => {
      scope.search(documents, query, answer => setResult({ documents, query, answer }));
    }, 90);
    return () => window.clearTimeout(timer);
  }, [scope, documents, query]);
  return result?.documents === documents && result.query === query ? result.answer : undefined;
}
