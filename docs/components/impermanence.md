# impermanence

Scope: persistence modules for ephemeral root systems on NixOS and Home Manager. Source: nix-community/impermanence README.

## Integration

### NixOS module

> v1: The module renders as a schema-backed containment container for `environment.persistence` with a file overview import badge.

> v2: The module renders as a source container for `environment.persistence` with module inclusion shown in the file overview.

- Import path: repository `nixos.nix` or flake output `impermanence.nixosModules.impermanence`.
- Adds `environment.persistence` option.
- Visual: module import badge; persistence mount configuration table.

### Home Manager module

> v1: The module renders as a schema-backed containment container for `home.persistence` with an integration prerequisite indicator.

> v2: The module renders as a source container for `home.persistence` with an external integration prerequisite note.

- Adds `home.persistence` option.
- Loaded automatically when the Home Manager NixOS module and the NixOS persistence module are both imported.
- Visual: home persistence panel; integration prerequisite indicator.

## NixOS option: `environment.persistence`

### Persistent storage entry

> v1: Each storage path renders as a schema-backed containment container keyed by mount path with directory and file list panels.

> v2: Each storage path renders as a source container with direct fields in a leaf panel and list fields for directories and files.

- Shape: attribute set keyed by persistent storage path, for example `"/persistent"` or `"/nix/persist/system"`.
- Fields:
  - `enable`: enable this persistence location; default true.
  - `hideMounts`: add `x-gvfs-hide` mount option to hide bind mounts.
  - `allowTrash`: add `x-gvfs-trash` mount option for trash support.
  - `directories`: list of directories to persist.
  - `files`: list of files to persist or link.
  - `users.<name>`: per-user home persistence entries.
- Visual: persistence location cards keyed by mount path; enable toggle; mount behavior options; directory and file tables.

### Directories

> v1: Directory entries render as schema-backed list rows with expandable submodule field panels.

> v2: Directory entries render as list rows or schema-backed submodule containers with field panels.

- Form: string path or submodule.
- Submodule fields:
  - `directory`: path relative to root or user home depending on context.
  - `persistentStoragePath`: override storage location; defaults to the enclosing `environment.persistence` attribute name.
  - `user`: owner when directory is created.
  - `group`: group owner when directory is created.
  - `mode`: permission mode when directory is created; octal or symbolic.
- Visual: row list supporting simple string rows and expandable advanced rows; ownership and mode fields; creation-only note on user/group/mode changes.

### Files

> v1: File entries render as schema-backed list rows with method and parent-directory field panels.

> v2: File entries render as list rows or schema-backed submodule containers with method and parentDirectory fields.

- Form: string path or submodule.
- Submodule fields:
  - `file`: path to persist.
  - `persistentStoragePath`: override storage location.
  - `parentDirectory`: submodule with `user`, `group`, `mode` applied when parent directory is created.
  - `method`: `"auto"` default (bind mount when file exists in storage, symlink otherwise) or `"symlink"`.
- Visual: file rows with method selector; parent directory permissions group; symlink or bind-mount badge.

### Users

> v1: Per-user entries render as schema-backed child containers with directory and file list panels and duplicate entry diagnostics.

> v2: Per-user entries render as source child containers with directory and file lists and validation diagnostics for duplicates.

- `users.<name>.directories` and `users.<name>.files`: same shapes as root entries, with paths automatically prefixed by the user's home directory.
- Visual: per-user tabs or cards; path preview with home prefix; duplicate root/user entry warning.

## Home Manager option: `home.persistence`

> v1: Renders as a schema-backed containment container with directory and file list panels.

> v2: `home.persistence` renders as a source container with directory and file list fields in a leaf panel.

- Attribute set keyed by persistent storage path.
- Fields: `directories`, `files` with the same string or submodule forms as NixOS entries.
- Paths are relative to the user's home directory.
- Requires the Home Manager NixOS module and the NixOS persistence module for intended operation.
- Visual: user home persistence card; same directory and file row editors.

## System setup assumptions

- Ephemeral root mechanism: tmpfs root or BTRFS subvolume replacement.
  > v1: Ephemeral root setup renders as semantic enrichment in the persistence setup panel.
  > v2: Ephemeral root setup renders as external inspector guidance, not source nodes or file overview edges.
- Required persistent locations include `/nix` and `/boot` where applicable.
  > v1: Required persistent locations render as search-backed path fields with setup warnings.
  > v2: Required persistent locations render as validation diagnostics over filesystems and persistence entries.
- Persistent and ephemeral volumes should be marked `neededForBoot`; missing markers cause boot failures.
  > v1: `neededForBoot` markers render as schema-backed diagnostics on affected filesystem entries.
  > v2: `neededForBoot` markers render as validation diagnostics on affected filesystem and persistence entries.
- Visual: setup checklist; warning when required filesystems lack `neededForBoot`; mount option preview.

## Filesystem integration

- Persistence entries bind mount or symlink files and directories between ephemeral and persistent locations.
  > v1: Bind mounts and symlinks render as file overview edges to target filesystem nodes.
  > v2: Runtime bind mounts and symlinks are persistence and mount inspector mechanics, not file overview edges.
- Interaction with `fileSystems` options: `neededForBoot`, device, fsType.
  > v1: `fileSystems` interaction renders as a reference link to the target filesystem container.
  > v2: The `fileSystems` interaction renders as reference links and validation diagnostics on target filesystem entries.
- Visual: mount layout view; link between persistence entry and target filesystem; required boot marker diagnostics.

## Editor representation notes
- Use persistence location cards containing directory and file tables.
- Support simple string rows and expanded advanced rows without forcing all rows to be submodules.
- Show path mapping from ephemeral path to persistent storage path.
- Warn on setup omissions such as missing `neededForBoot` or wrong ownership changes.
