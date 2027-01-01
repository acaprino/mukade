import { seed } from './setup.mjs';

export default {
  id: 'mukade', remoteOnly: true, name: 'Mukade', repo: 'acaprino/mukade', version: 'v0.1.24', asset: '-windows-x64.zip', exe: 'Mukade/mukade-ui.exe',
  roaming: 'dev.mukade.desktop',
  env: (data) => ({ MUKADE_DATA_DIR: data }),
  ready: (page) => page.waitForSelector('[data-window-control="close"]', { state: 'attached', timeout: 60_000 }),
  close: (page) => page.click('[data-window-control="close"]'),
  seed,
};
