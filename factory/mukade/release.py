"""Release packaging for the branded coordinator."""
from __future__ import annotations

import json
from pathlib import Path
import shutil

from .adapters import copy_as_lf, write_adapters
from .commands import declared as declared_commands
from .core import (catalog_source_ids, installed_name_errors, parse_router, read_json_object,
                   validate_capabilities_and_router, validate_plugin_identity)
from .delivery import (DELIVERY_FILE, allows_empty_catalog, delivery_errors, discovery_errors, load_delivery,
                       package_server_gate_errors, packaged_path_errors)
from .entries import ENTRIES_FILE, load_entries
from .factory import (PROMPT_FILES, _helper_name, copy_source_helpers, project_runtime, prompts_dir, runtime_source,
                      unpackaged_reference_errors)
from .guide import write_release_guide
from .sources import (copyright_notices, inspect_packaged_source, inspect_source_with_files, notice_paths,
                      parse_capabilities)
from .custom_instructions import copy_runtime, provenance_ids


def build_release(manifest_path: Path, project_root: Path, out_root: Path,
                  capabilities: list | None = None, router_rows: list | None = None,
                  host_roots: list[Path] | None = None,
                  packaged_inputs: dict[str, Path] | None = None, *,
                  previous_project: Path | None = None) -> Path:
    """Validate actual inputs and atomically deliver a new package.

    When `packaged_inputs` maps a source id to its unpacked `inputs/<id>/` copy from an existing
    `.mp`, that source is verified and copied offline from that copy rather than fetched from Git.
    """
    manifest = read_json_object(manifest_path)
    plugin = manifest.get("plugin", {})
    errors = validate_plugin_identity(plugin)
    if errors:
        raise ValueError("Invalid plugin: " + "; ".join(errors))
    capabilities = parse_capabilities(project_root / "capabilities")
    router_rows = parse_router(project_root / "ROUTER.md")
    sources = manifest.get("sources", [])
    source_ids = catalog_source_ids(sources)
    if not sources:
        raise ValueError("sources.json must contain at least one source")
    delivery_doc = load_delivery(project_root)
    errors = delivery_errors(delivery_doc, capabilities, source_ids)
    if errors:
        raise ValueError("Invalid delivery: " + "; ".join(errors))
    errors = validate_capabilities_and_router(
        capabilities,
        router_rows,
        provenance_ids(source_ids, delivery_doc),
        plugin_slug=plugin.get("slug"),
        allow_empty=allows_empty_catalog(delivery_doc, capabilities, source_ids),
    )
    if errors:
        raise ValueError("Invalid router: " + "; ".join(errors))
    for prompt in PROMPT_FILES:
        path = prompts_dir(project_root) / prompt
        if not path.is_file() or not path.read_text(encoding="utf-8").strip():
            raise ValueError(f"Required AI prompt missing or empty: {path}")
    for src in sources:
        if not isinstance(src.get("intake"), dict) or not src["intake"].get("goal"):
            raise ValueError(f"Source {src.get('id')} has no registered intake.goal")
    ids = [src.get("id") for src in sources]
    if len(ids) != len(set(ids)):
        raise ValueError("Duplicate source id")
    entries_doc = load_entries(project_root)
    errors = discovery_errors(delivery_doc, entries_doc, capabilities, plugin)
    if not errors and host_roots:
        shortcuts = tuple(command["name"] for command in declared_commands(delivery_doc))
        errors = installed_name_errors(plugin, host_roots, shortcuts)
    if errors:
        raise ValueError("; ".join(errors))
    from .context_eval import CASES_FILE, inspect_suites
    if (project_root / CASES_FILE).is_file():
        inspect_suites(project_root, strict=True)
    target = out_root / plugin["slug"]
    if target.exists():
        raise FileExistsError(f"Output already exists: {target}")
    verified: list[tuple[dict, bytes | None, bytes | None]] = []
    preselected: dict[str, dict[str, bytes]] = {}
    for src in sources:
        if packaged_inputs and src["id"] in packaged_inputs:
            license_bytes, notice_bytes = inspect_packaged_source(src, packaged_inputs[src["id"]])
        else:
            license_bytes, notice_bytes, _tree, selected_blobs = inspect_source_with_files(
                src, project_root, coverage=True,
            )
            preselected[src["id"]] = selected_blobs
        verified.append((src, license_bytes, notice_bytes))
    from . import project
    slug, name, version = plugin["slug"], plugin["name"], plugin["version"]
    out_root.mkdir(parents=True, exist_ok=True)
    dist = project._fresh_dir(out_root, f".{slug}.mukade-build-")
    completed = False
    try:
        shutil.copy2(project_root / "ROUTER.md", dist / "ROUTER.md")
        if (project_root / "capabilities").is_dir():
            shutil.copytree(project_root / "capabilities", dist / "capabilities")
        else:
            (dist / "capabilities").mkdir()
        shutil.copytree(prompts_dir(project_root), dist / "prompts", copy_function=copy_as_lf)
        (dist / "sources.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8", newline="\n")
        shutil.copy2(project_root / "guide-examples.json", dist / "guide-examples.json")
        if entries_doc is not None:
            shutil.copy2(project_root / ENTRIES_FILE, dist / ENTRIES_FILE)
        if delivery_doc is not None:
            shutil.copy2(project_root / DELIVERY_FILE, dist / DELIVERY_FILE)
        copy_runtime(project_root, dist, delivery_doc)
        for src in sources:
            # A file the intake AI declared as evidence only is not shipped, and no step may point at it.
            packaged_dir = packaged_inputs.get(src["id"]) if packaged_inputs else None
            unpackaged = copy_source_helpers(
                src, project_root, dist,
                packaged_dir=packaged_dir,
                selected_files=preselected.get(src["id"]),
            )
            errors = unpackaged_reference_errors(capabilities, src["id"], unpackaged)
            if errors:
                raise ValueError("Invalid helper reference: " + "; ".join(errors))

        errors = packaged_path_errors(delivery_doc, dist) + package_server_gate_errors(delivery_doc, sources)
        if errors:
            raise ValueError("Invalid delivery: " + "; ".join(errors))

        licenses = dist / "LICENSES"
        licenses.mkdir()
        for src, license_bytes, _ in verified:
            if license_bytes is not None:
                (licenses / f"{src['id']}.txt").write_bytes(license_bytes)
        lines = [f"{name} v{version} — Aggregated NOTICE", "",
                 f"The following upstream works are adapted and merged into {name}:", ""]
        for src, license_bytes, upstream_notice in verified:
            if license_bytes is None:
                lines.append(f"- {src['id']} — No license declared. No permission to redistribute is implied.")
            else:
                lines.append(f"- {src['id']} — {src['license']} (see LICENSES/{src['id']}.txt)")
                lines += [f"  {notice}" for notice in copyright_notices(license_bytes, src["license"], src.get("license_section"))]
            lines.append(f"  Modified and merged into {name}.")
            if upstream_notice:
                lines.append(upstream_notice.decode("utf-8-sig", errors="replace"))
            for declared in notice_paths(src):
                # The file itself is packaged with the source; the aggregated notice says where it is.
                lines.append(f"  Third-party notices for material included in this source: "
                             f"scripts/{src['id']}/{_helper_name(src['id'], declared)}")
            lines.append("")
        if any(src.get("license") == "Apache-2.0" for src, _, _ in verified):
            for cap_file in (dist / "capabilities").glob("*.md"):
                lines_ = cap_file.read_text(encoding="utf-8").splitlines()
                end = next((i for i in range(1, len(lines_)) if lines_[i].strip() == "---"), None)
                if end is None:
                    raise ValueError(f"Malformed capability: {cap_file}")
                lines_.insert(end + 1, "<!-- Modified by Mukade; see LICENSES and NOTICE.md. -->")
                cap_file.write_text("\n".join(lines_) + "\n", encoding="utf-8", newline="\n")
        runtime_deps = [f"  - {rd['name']} ({rd.get('version', '')}): {rd['license']}"
                        for src in sources for rd in src.get("runtime_deps", []) if not rd.get("bundled", False)]
        if runtime_deps:
            lines += ["Runtime Dependencies (Not Bundled):", *runtime_deps, ""]
        (dist / "NOTICE.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")
        write_release_guide(dist, plugin, sources)
        # A .mp carries a package-specific runtime only inside its release. Built-in
        # runtimes use a zip and are regenerated. A source override takes precedence.
        # Read the previous archive, never execute its Python during a rebuild.
        base = previous_project if previous_project is not None else project_root
        carried = project_runtime(base / "release" / plugin["slug"])
        runtime = runtime_source(project_root)
        own = project_runtime(project_root).is_dir()
        if not own and (base / "project.json").is_file() and carried.is_dir():
            if (not carried.resolve().is_relative_to(base.resolve()) or carried.is_symlink()
                    or any(path.is_symlink() for path in carried.rglob("*"))):
                raise ValueError("The package runtime must be a regular directory inside the project")
            runtime = carried
            own = True
        write_adapters(dist, plugin, runtime, capabilities=capabilities,
                       entries=entries_doc["entries"] if entries_doc else None, delivery=delivery_doc,
                       factory_runtime=not own)
        if target.exists():
            raise FileExistsError(f"Output already exists: {target}")
        project.replace_file(dist, target)
        completed = True
        return target
    finally:
        if not completed:
            shutil.rmtree(dist, ignore_errors=True)
