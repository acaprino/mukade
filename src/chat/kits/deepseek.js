// Cordis plugin loaded by this dsh invocation's --patch.
import { randomUUID } from "node:crypto";

const message = (text) => ({
  id: randomUUID(), role: "user", source: { kind: "mukade-chat" },
  content: [{ type: "text", text }],
});

export function apply(ctx) {
  const members = new WeakSet();
  const session = (agent) => ({ session_id: agent.session.header.id });
  ctx.on("agent/created", async ({ agent, signal }) => {
    if (agent.session.header.parentSession) return;
    members.add(agent);
    const answer = await mukadeHook("session-start", session(agent), signal);
    if (answer?.context) agent.inject(message(answer.context));
  });

  ctx.on("agent/pre-step", async ({ agent, messages, signal }, next) => {
    const decision = await next();
    if (!members.has(agent) || !messages.length || decision.kind !== "enter") return decision;
    const answer = await mukadeHook("prompt", session(agent), signal);
    if (!answer?.context) return decision;
    return { ...decision, messages: [...decision.messages, message(answer.context)] };
  });

  ctx.on("agent/turn-stopping", async ({ agent, signal }) => {
    if (!members.has(agent)) return;
    const answer = await mukadeHook("stop", session(agent), signal);
    if (answer?.continue && !signal.aborted) agent.steer(message(answer.continue));
  });
}
