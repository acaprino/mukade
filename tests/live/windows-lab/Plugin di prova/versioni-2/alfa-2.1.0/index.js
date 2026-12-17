import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const file = new URL("./skills/prova-alfa/SKILL.md", import.meta.url);
const skill = { id: "prova-alfa", name: "prova-alfa", description: "Skill di prova di prova-alfa, versione 2.1.0.", path: fileURLToPath(file), content: readFileSync(file, "utf8") };

export default {
  id: "prova-alfa",
  async setup(ctx) {
    await ctx.skill.transform((editor) => editor.add(skill));
    await ctx.session.hook("context", (event) => {
      event.system.push({ type: "text", text: "MARCA-prova-alfa-2.1.0" });
    });
  },
};
