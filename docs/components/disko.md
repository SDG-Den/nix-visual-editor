# disko

Scope: declarative disk partitioning module and CLI. Source: disko README and reference documentation. Exact recursive option schema lives in the pinned disko version's `lib/types`; verify field names against that version.

## Integration

### Module option root

> v1: `disko.devices` renders as a schema-backed containment container for the device tree.

> v2: `disko.devices` renders as a schema-backed recursive container tree with direct fields in the node field panel.

- `disko.devices`: attribute set describing disks and recursive content trees.
- Module is imported from the disko flake, commonly as a NixOS module.
- Flake configurations: the CLI discovers a disk config under `.diskoConfigurations.<name>` or from the disko module of `.nixosConfigurations.<name>`.
- Visual: device tree as the primary editor; module import badge; flake config discovery hint.

### Mount integration

> v1: Mountpoint fields render as reference links to matching `fileSystems` entries.

> v2: Mountpoint fields stay in content node field panels with related `fileSystems` entries shown as inspector references.

- Filesystem and swap content nodes specify mountpoints; disko relates them to `fileSystems` configuration.
- Visual: mountpoint fields show corresponding `fileSystems` entry preview.

## Device tree model

### Disk node

> v1: Disk nodes render as schema-backed containment containers with a device picker leaf panel and nested content.

> v2: Disk nodes render as schema-backed containers with device fields offering host suggestions and raw fallback.

- `type = "disk"`.
- `device`: block device identifier, for example `/dev/sda` or `/dev/disk/by-id/...`.
- `content`: partition table or other disk-level content.
- Visual: disk node with device picker, warning about by-path stability, and nested content tree.

### Partition table content

> v1: Partition table content renders as a specialized container with ordered partition child nodes and layout fields.

> v2: Partition table containers render as schema-backed containers whose partition order comes from explicit schema fields, names, or indices.

- Types include `gpt`, `mbr`, and mixed layouts.
- `partitions`: attribute set of partition nodes.
- Visual: partition table diagram; ordered partitions; partition name and size columns.

### Partition node

> v1: Partition nodes render as schema-backed child containers with size, type, and recursive content fields.

> v2: Partition nodes render as schema-backed recursive child containers with size, type, and content fields.

- `size`: size string with units, percentage, or remaining space marker.
- `type`: partition type code where table requires it.
- `content`: nested filesystem, swap, LUKS, LVM, RAID, or other content node.
- Visual: size input with unit parser; partition type picker; recursive content region.

### Content node types

> v1: Content nodes render as schema-backed containers with a type picker and recursive `content` slot.

> v2: Content nodes render as schema-backed recursive containers with a type field and a recursive content slot.

- Known content types include `filesystem`, `swap`, `luks`, `lvm_pv`, `lvm_vg`, `mdadm`, `zfs`, `zpool`, `tmpfs`, `bcachefs`, and nested partition table content.
- Each content node has `type` plus type-specific fields and an optional nested `content` where applicable.
- Visual: type picker filtered by parent context; recursive node editor; shared `content` slot.

### Filesystem content

> v1: Filesystem content renders as a schema-backed container with format, mountpoint, and mount option field panels.

> v2: Filesystem content renders as a schema-backed container with format, mountpoint, and mountOptions fields.

- `format`: filesystem format such as ext4, vfat, btrfs, zfs, xfs, tmpfs, bcachefs.
- `mountpoint`: mount path.
- `mountOptions`: list of mount options.
- `mountpoint`-optional modes exist for filesystems not mounted directly, such as swap or LUKS containers.
- Visual: format picker; mountpoint autocomplete; mount options list with common suggestions; create/format/mount preview.

### Swap content

> v1: Swap content renders as a schema-backed container with a discard policy leaf panel.

> v2: Swap content renders as a schema-backed container with a discardPolicy field.

- `type = "swap"`.
- `discardPolicy`: optional discard behavior.
- Visual: swap configuration row with device path preview.

### LUKS content

> v1: LUKS content renders as a schema-backed container with name, settings, and nested content panels.

> v2: LUKS content renders as a schema-backed container with name, settings, and nested content fields.

- `type = "luks"`.
- Fields include `name`, `settings`, and nested `content`.
- Visual: encryption node with passphrase or key file metadata fields; nested content slot; warning that key material must not be stored in repository.

### LVM content

> v1: LVM content renders as schema-backed containers with a physical volume to volume group containment tree.

> v2: LVM physical volume and volume group entries render as schema-backed containers in the recursive device tree.

- `type = "lvm_pv"` and `type = "lvm_vg"`.
- Logical volume groups and volumes nested through content fields.
- Visual: physical volume to volume group diagram; logical volume list with size and name.

### RAID content

> v1: RAID content renders as a schema-backed container with level, member device, and nested content fields.

> v2: RAID content renders as a schema-backed container with level, member, and nested content fields.

- `type = "mdadm"`.
- RAID level and member device fields; nested content.
- Visual: RAID member list; level selector; nested filesystem.

### ZFS content

> v1: ZFS content renders as schema-backed containers with a pool and dataset containment tree.

> v2: ZFS pool and dataset entries render as schema-backed recursive containers in the device tree.

- `type = "zpool"` and `type = "zfs"`.
- Pool naming, device layout, options, root filesystem, and dataset definitions.
- Visual: pool diagram; dataset tree with properties; mountpoint mapping.

### Temporary filesystems

> v1: tmpfs content renders as a schema-backed container with size and mount option field panels.

> v2: Temporary filesystems render as schema-backed containers with size and mountOptions fields.

- `tmpfs` content for volatile mounts.
- Visual: tmpfs node with size and mount options.

## CLI modes and flags

### Modes

> v1: CLI modes render as an expression graph command node with a search-backed mode selector and destructive warning.

> v2: CLI modes render as action-layer command options with a closed mode selector and destructive confirmation.

- `-m`, `--mode`: `destroy`, `format`, `mount`, `format,mount`, `destroy,format,mount`.
- Semantics: destroy unmounts and wipes tables; format creates tables, arrays, and filesystems; mount mounts at root mountpoint.
- Visual: mode selector with destructive warning on destroy modes; dry-run preview.

### Flags

> v1: CLI flags render as a schema-backed flag list on the expression graph command node with destructive warnings.

> v2: CLI flags render as action-layer command builder fields with typed inputs and destructive warnings.

- `-f`, `--flake`: flake reference for disk config.
- `--arg`, `--argstr`: pass values into config.
- `--root-mountpoint`: alternate root mount path; default `/mnt`.
- `--dry-run`: show script path only.
- `--no-deps`: avoid extra dependency closure.
- `--debug`: shell tracing.
- `--yes-wipe-all-disks`: skip destroy safety check for automation.
- Visual: command builder form; destructive flag warning.

### Related tools

> v1: Related tools render as semantic enrichment links beside the generated disk layout preview.

> v2: Related tools render as external inspector links, not source nodes or file overview edges.

- `disko-install`: combines disko and `nixos-install`; documented separately.
- nixos-anywhere uses disko for remote installs.
- Visual: installer workflow hint; link to generated disk layout preview.

## Editor representation notes
- Model the layout as a recursive tree of typed nodes, not as a flat option list.
- Provide device, size, format, mountpoint, and partition type pickers.
- Warn on destructive operations and on non-stable device identifiers.
- Show the resulting mount layout and command preview without executing it.
