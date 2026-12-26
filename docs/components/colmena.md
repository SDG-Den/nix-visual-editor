# Colmena

Scope: Colmena hive configuration, node model, and deployment CLI. Source: Colmena README.

## Flake and library integration

### `colmenaHive` output

> v1: `colmenaHive` renders as a file overview output node backed by a schema-backed hive containment container.

> v2: `colmenaHive` renders as a flake output semantic view node linked to its `makeHive` expression container, not a file overview node.

- Flake output: `colmenaHive` created by `colmena.lib.makeHive { ... }` or `pkgs.colmena.makeHive { ... }`.
- `colmena.lib.makeHive` uses the Colmena flake input directly.
- `pkgs.colmena.makeHive` uses the Colmena source pinned in Nixpkgs and requires import from derivation (IFD).
- Visual: hive node; IFD warning badge for the Nixpkgs variant.

### NixOS configuration re-export

> v1: The re-export renders as a file overview edge between the hive node and `nixosConfigurations` entries.

> v2: The re-export renders as a flake output semantic view link between the hive node and `nixosConfigurations` entries.

- Hive nodes can be re-exposed as `nixosConfigurations` with `nixpkgs.lib.filterAttrs (_: v: v.class == "nixos") self.colmenaHive.nodes`.
- Visual: output link between hive node and `nixosConfigurations` entry.

### Evaluation entry

> v1: `meta`, `defaults`, and node definitions render as schema-backed hive containers and leaf field panels.

> v2: `meta`, `defaults`, and node definitions render as source containers and leaf panels, with `meta.nixpkgs` as an open expression or path with optional suggestions.

- `meta.nixpkgs`: Nixpkgs source as path, Nixpkgs lambda, or initialized package set.
- `meta.nodeNixpkgs.<node>`: per-node Nixpkgs override.
- `meta.machinesFile`: optional remote builder machines file.
- `defaults`: shared NixOS module imported by all nodes.
- Node definitions: attributes at hive top level, each treated as a NixOS module.
- Visual: hive editor with `meta`, `defaults`, and node sections; Nixpkgs source picker; per-node override map.

## Node model

### Node module arguments

> v1: Node module arguments render as scope links from each node module to `name`, `nodes`, `pkgs`, and module arguments.

> v2: Node module arguments render as scope links, and `nodes` cross-references render as fixed-point or reference edges in the expression graph.

- Node modules receive `name`, `nodes`, `pkgs`, and standard NixOS module arguments.
- `name`: node attribute name.
- `nodes`: access to other node configurations, for example `nodes.host-b.config.time.timeZone`.
- Visual: node header with available arguments; cross-node reference link; evaluation order note.

### Deployment options

> v1: `deployment` options render as a schema-backed deployment panel with tag chips and leaf fields.

> v2: `deployment` options render as schema-backed containers or leaf fields with tag search choices.

- `deployment.targetHost`: SSH target host; defaults to node attribute name.
- `deployment.targetPort`: SSH port override.
- `deployment.targetUser`: SSH user override.
- `deployment.tags`: list of tags for target selection.
- `deployment.replaceUnknownProfiles`: override profile replacement behavior; default true.
- Visual: deployment card per node; tag chips; target host and port fields; unknown-profile replacement toggle with warning.

### Node configuration

> v1: Each node renders as a schema-backed NixOS module containment container.

> v2: Each node renders as a source NixOS module container with schema-backed fields.

- Every node attribute set is a NixOS configuration module.
- Typical fields: `networking.hostName`, `time.timeZone`, `boot.loader.*`, `fileSystems.*`, packages, services.
- Visual: node-specific NixOS module editor using the standard module system forms.

## CLI surface

- `colmena build`: evaluate and build configurations.
  > v1: `colmena build` renders as an expression graph command node with an evaluation preview.
  > v2: `colmena build` renders as an action-layer command entry with an evaluation preview, not an expression graph node.
- `colmena apply`: build and deploy.
  > v1: `colmena apply` renders as an expression graph command node with a node selection preview.
  > v2: `colmena apply` renders as an action-layer command entry with node selection preview and explicit confirmation.
- Target selection: `--on @tag`, tag globs such as `@infra-*`, explicit host names.
  > v1: Target selection flags render as search-backed fields in the node selection panel.
  > v2: Target selection flags render as action-layer command builder choices for tags and explicit hosts.
- `SSH_CONFIG_FILE`: environment variable for custom SSH configuration.
  > v1: `SSH_CONFIG_FILE` renders as a semantic enrichment note in the command hint panel.
  > v2: `SSH_CONFIG_FILE` renders as an action-layer environment input and inspector note.
- Limitations: SSH key authentication required; interactive authentication unsupported.
  > v1: SSH authentication limitations render as a semantic warning panel beside the command preview.
  > v2: SSH key authentication requirements and interactive auth limits render as action and inspector notes.
- Visual: node selection matrix with tag filters; apply preview; command hint panel; auth requirement notice.

## Editor representation notes
- Represent a hive as `meta`, shared `defaults`, and node modules.
- Show cross-node references and per-node Nixpkgs pins.
- Show IFD badge for `pkgs.colmena.makeHive`.
- Provide tag-based deployment selection visualisation without executing deployment.
