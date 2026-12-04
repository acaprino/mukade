// For the native launch check (.github/scripts/native-launch.py): the built page gets the readiness probe
// (native-launch.mjs), which tells the check that the window loaded it. Run after npm run build, in CI only.
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';

const dist = new URL('../dist/', import.meta.url);
copyFileSync(new URL('native-launch.mjs', import.meta.url), new URL('native-launch.js', dist));
const page = new URL('index.html', dist);
writeFileSync(page, readFileSync(page, 'utf8').replace('</body>', '<script type=module src=./native-launch.js></script></body>'));
