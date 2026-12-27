// Real two-version archive, shared by the service and WebView2 regression tests.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appDir, env, lab, root, mkdir, write } from './profiles.mjs';
import { assert } from './plugin-lab.mjs';

export const python = path.join(appDir, 'resources/python/python.exe');
export const pack = path.join(lab, 'src/crates/plugin-factory/tests/common/make_project.py');
export const digest = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');
const generate = (args, folder) => {
  const r = spawnSync(python, args, { cwd: folder, env, encoding: 'utf8', timeout: 60000, windowsHide: true });
  assert(r.status === 0, r.error?.message || r.stderr?.slice(-400) || 'Fixture generation failed');
};
export function fixture(kind) {
  const folder = path.join(root, kind);
  mkdir(folder);
  generate([pack, path.join(lab, 'src/factory'), folder, kind], folder);
  const file = path.join(folder, kind + '.mp');
  const newer = path.join(folder, 'version2.mp');
  const script = path.join(folder, 'version.py');
  write(
    script,
    `import sys
from zipfile import ZipFile
with ZipFile(sys.argv[1]) as old, ZipFile(sys.argv[2],"w") as new:
    for info in old.infolist():
        data=old.read(info)
        if info.filename.endswith(".json"):
            data=data.replace(b'"0.1.0"',b'"0.2.0"')
        new.writestr(info, data)
`,
  );
  generate([script, file, newer], folder);
  assert(digest(file) !== digest(newer), 'Expected a different version');
  return { file, newer };
}
