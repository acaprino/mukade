"""Compatibility entry point for existing factory scripts and MCP registrations."""
from mukade_build import (build_release, check_sources, main, parse_capability, resolve_plan,
                          validate_capabilities_and_router, validate_plugin_identity)

if __name__ == "__main__":
    raise SystemExit(main())
