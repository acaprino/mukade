import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const file = new URL("./skills/prova-beta/SKILL.md", import.meta.url);
const skill = { id: "prova-beta", name: "prova-beta", description: "Skill di prova di prova-beta, versione 1.0.0.", path: fileURLToPath(file), content: readFileSync(file, "utf8") };

export default {
  id: "prova-beta",
  async setup(ctx) {
    await ctx.skill.transform((editor) => editor.add(skill));
    await ctx.session.hook("context", (event) => {
      event.system.push({ type: "text", text: "MARCA-prova-beta-1.0.0" });
    });
  },
};
