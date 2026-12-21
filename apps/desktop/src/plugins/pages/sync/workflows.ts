export interface Goal {
  id: string;
  goal: string;
  exclude: string;
  command: string;
  steps: string[];
}

export interface Routes { policies: string[]; intents: Goal[] }
interface Skill { plugin: string; name: string; description: string; explicit_only: boolean }
export interface Preview {
  target_id: string;
  revision: number;
  delivery: 'managed' | 'hook';
  catalog: { skills: Record<string, Skill>; hooks: Record<string, string[]> };
  suggestions: Goal[];
  routes: Routes;
  active: { warnings: string[]; prompt: string };
  review: string;
}

export function availableSuggestions(routes: Routes, suggestions: Goal[]): Goal[] {
  const used = new Set([...routes.policies, ...routes.intents.flatMap(item => item.steps)]);
  return suggestions.filter(item => !used.has(item.steps[0]) && !routes.intents.some(old => old.id === item.id));
}

export function choices(preview: Preview, routes: Routes, intent?: Pick<Goal, 'steps'>): { label: string; value: string }[] {
  const used = new Set([...routes.policies, ...(intent ? intent.steps : routes.intents.flatMap(item => item.steps))]);
  return Object.entries(preview.catalog.skills)
    .filter(([key, skill]) => !skill.explicit_only && !used.has(key))
    .map(([value, skill]) => ({ value, label: `${skill.name} · ${skill.plugin}` }));
}

export function moveEarlier(steps: string[], key: string): string[] {
  const i = steps.indexOf(key);
  return i < 1 ? steps : [...steps.slice(0, i - 1), key, steps[i - 1], ...steps.slice(i + 1)];
}
