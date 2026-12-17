# Mukade plugin factory

Mukade builds a plugin from pinned sources and the decisions of the host AI. Use
`mukade factory --help` or run `python muro_build.py --help` here with Python 3.10+ and Git.
The Python module, launcher, environment variables, MCP tool names and archive format
keep their original names for existing projects and packaged coordinators.

Read AGENTS.md and the prompts before working on a package. A preparation step only
collects evidence. The host AI must read the sources, author the intake and resolve
overlap. Validate the package and its behavior before sharing it.

See the [command guide](docs/cli.md), [store lab](docs/project-store.md) and
[design decisions](docs/adr/README.md). From this directory try

```sh
python muro_build.py --manifest tests/fixtures/package/sources.json --validate
python muro_build.py --manifest tests/fixtures/package/sources.json --check-sources --offline-pins
python -m pytest -q
```
