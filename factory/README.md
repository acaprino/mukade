# Mukade plugin factory

For [workflows using installed plugins](../docs/usage/projects.md), open **Plugins → Workflows**. The factory remains available for package projects and `.mp` archives.

Mukade builds a plugin from pinned sources and the decisions of the host AI. Use
`mukade factory --help` or run `python mukade_build.py --help` here with Python 3.10+ and Git.
Use `python -m mukade` here or `mukade-factory` after an editable install. The
[CLI reference](docs/cli.md) covers the compatibility aliases and existing archives.

## Names in generated plugins

The display name comes from `plugin.name` in `sources.json`. The plugin and its
primary MCP server share `plugin.slug`, usually the repository name. For example,
**Pressroom** exposes `coordinate` on `pressroom`. The skill folder and the command
the user invokes still follow `plugin.command`.

The optional package server uses `<slug>-tools` on hosts that support it. An
imported server keeps its name unless it conflicts with a generated ID. In that
case the build appends `-source`, then `-source-2` and so on until the ID is free.
The build updates child references and forwarding targets together. Derived
IDs get a letter prefix or a shortened base with a digest when the server
format requires it.

Existing archives retain their original registrations. When upgrading to a
rebuilt plugin, review any saved permissions or scripts that refer to
`<slug>-coordinator` or to the previous name of a package server.

## Working on a package

Read AGENTS.md and the prompts before working on a package. A preparation step only
collects evidence. The host AI must read the sources, author the intake and resolve
overlap. Validate the package and its behavior before sharing it.

See the [command guide](docs/cli.md), [store lab](docs/project-store.md) and
[design decisions](docs/adr/README.md). From this directory try

```sh
python mukade_build.py --manifest tests/fixtures/package/sources.json --validate
python mukade_build.py --manifest tests/fixtures/package/sources.json --check-sources --offline-pins
python -m pytest -q
```
