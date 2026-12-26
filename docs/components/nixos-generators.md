# nixos-generators

Scope: legacy NixOS image generation formats and their replacement in Nixpkgs. Source: nix-community/nixos-generators README.

## Status

- Deprecated since NixOS 25.05; most functionality moved into Nixpkgs.
  > v1: Deprecation status renders as a semantic banner on legacy format configurations.
  > v2: Deprecation status renders as an inspector note on legacy format entries.
- Replacement command: `nixos-rebuild build-image --image-variant <variant>`.
  > v1: `nixos-rebuild build-image` renders as an expression graph command node with a variant search field.
  > v2: `nixos-rebuild build-image` renders as a single action-layer command entry with variant choices.
- Replacement flake path: `nixosConfigurations.<name>.config.system.build.images.<variant>`.
  > v1: `system.build.images.<variant>` renders as a file overview output reference to the structured flake output.
  > v2: `system.build.images.<variant>` renders as a project semantic flake output reference with provenance and state.
- Old helper name referenced in README: `nixos-generators.nixosGenerate`; use `system.build.images.<variant>` in its place.
  > v1: `nixosGenerate` renders as a legacy reference link with migration mapping to `system.build.images`.
  > v2: `nixosGenerate` renders as an expression graph call with a migration diagnostic.
- Visual: deprecation banner on legacy configs; migration mapping to new command and attribute path.

## Image formats

The legacy format catalog maps to image variants. Variants marked supported in Nixpkgs can be built with `nixos-rebuild build-image`.

### Cloud and virtual machine images

> v1: Cloud and VM image variants render as schema-backed catalog entries with artifact previews and file overview output links.

> v2: Cloud and VM image variants render as versioned catalog entries for legacy format fields and action-layer variant choices, not file overview nodes.

- `amazon`: Amazon EC2 image.
  > v1: `amazon` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `amazon` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `azure`: Microsoft Azure image, generation 1 VHD.
  > v1: `azure` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `azure` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `cloudstack`: qcow2 image for CloudStack.
  > v1: `cloudstack` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `cloudstack` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `do`: DigitalOcean image.
  > v1: `do` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `do` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `gce`: Google Compute Engine image.
  > v1: `gce` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `gce` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `hyperv`: Hyper-V generation 2 VHDX.
  > v1: `hyperv` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `hyperv` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `kubevirt`: KubeVirt image.
  > v1: `kubevirt` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `kubevirt` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `linode`: Linode image.
  > v1: `linode` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `linode` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `openstack`: qcow2 image for OpenStack.
  > v1: `openstack` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `openstack` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `proxmox`: VMA file for Proxmox.
  > v1: `proxmox` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `proxmox` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `proxmox-lxc`: LXC template for Proxmox.
  > v1: `proxmox-lxc` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `proxmox-lxc` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `vagrant-virtualbox`: VirtualBox image for Vagrant.
  > v1: `vagrant-virtualbox` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `vagrant-virtualbox` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `virtualbox`: VirtualBox VM image.
  > v1: `virtualbox` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `virtualbox` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `vmware`: VMware VMDK image.
  > v1: `vmware` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `vmware` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- Visual: cloud provider cards with format and artifact preview; support badge.

### Installer and disk images

> v1: Installer and disk image variants render as schema-backed catalog entries with boot mode and target system fields.

> v2: Installer and disk image variants render as versioned catalog entries for legacy format fields and action-layer variant choices, not file overview nodes.

- `iso`: ISO image.
  > v1: `iso` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `iso` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `install-iso`: installer ISO; Nixpkgs variant name is `iso-installer`.
  > v1: `install-iso` renders as a schema-backed image variant entry with a variant mapping note.
  > v2: `install-iso` is a versioned catalog entry mapped to the `iso-installer` Nixpkgs variant.
- `install-iso-hyperv`: installer ISO with Hyper-V support; migrate with `hyperv` variant plus customisation.
  > v1: `install-iso-hyperv` renders as a schema-backed image variant entry with a migration mapping note.
  > v2: `install-iso-hyperv` is a versioned catalog entry with a migration note to the `hyperv` variant plus customisation.
- `qcow`, `qcow-efi`: qcow2 images, BIOS and EFI.
  > v1: `qcow` and `qcow-efi` render as schema-backed image variant entries with boot mode fields.
  > v2: `qcow` and `qcow-efi` are versioned catalog entries distinguished by boot mode fields.
- `raw`, `raw-efi`: raw disk images, BIOS and EFI.
  > v1: `raw` and `raw-efi` render as schema-backed image variant entries with boot mode fields.
  > v2: `raw` and `raw-efi` are versioned catalog entries distinguished by boot mode fields.
- `sd-aarch64`, `sd-aarch64-installer`, `sd-x86_64`: SD card images; Nixpkgs uses `sd-card` with target system.
  > v1: `sd-aarch64`, `sd-aarch64-installer`, and `sd-x86_64` render as schema-backed image variant entries with target system mappings.
  > v2: `sd-aarch64`, `sd-aarch64-installer`, and `sd-x86_64` are versioned catalog entries mapped to Nixpkgs `sd-card` with target systems.
- Visual: image size, boot mode, and target system fields; variant mapping notes.

### Containers and lightweight images

> v1: Container image variants render as schema-backed catalog entries with artifact previews.

> v2: Container image variants render as versioned catalog entries with optional derived artifact previews and states.

- `docker`: Docker image using systemd to run.
  > v1: `docker` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `docker` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `lxc`: LXC tarball.
  > v1: `lxc` renders as a schema-backed image variant entry with a paired metadata reference.
  > v2: `lxc` is a versioned catalog entry paired with `lxc-metadata` in the catalog.
- `lxc-metadata`: metadata for LXC import.
  > v1: `lxc-metadata` renders as a schema-backed image variant entry with a paired LXC reference.
  > v2: `lxc-metadata` is a versioned catalog entry paired with `lxc` in the catalog.
- Visual: container format preview; pairing note for `lxc` and `lxc-metadata`.

### Kernel and VM runner images

> v1: Kernel and VM runner variants render as schema-backed catalog entries with runner and boot mode distinctions.

> v2: Kernel and VM runner variants render as versioned catalog entries for legacy format fields and action-layer variant choices, not file overview nodes.

- `kexec`: kexec tarball extractable to root.
  > v1: `kexec` renders as a schema-backed image variant entry with a file overview output link.
  > v2: `kexec` is a versioned catalog entry for the legacy format field and action-layer variant choice, not a file overview node.
- `kexec-bundle`: single executable kexec image; migrate using `kexec` variant.
  > v1: `kexec-bundle` renders as a schema-backed image variant entry with a migration mapping note.
  > v2: `kexec-bundle` is a versioned catalog entry with a migration note to the `kexec` variant.
- `vm`: QEMU/KVM runner; migration uses `nixos-rebuild build-vm`.
  > v1: `vm` renders as a schema-backed image variant entry with a runner command link.
  > v2: `vm` is a versioned catalog entry with an action-layer note for `nixos-rebuild build-vm`.
- `vm-bootloader`: VM with real bootloader; migration uses `nixos-rebuild build-vm-with-bootloader`.
  > v1: `vm-bootloader` renders as a schema-backed image variant entry with a runner command link.
  > v2: `vm-bootloader` is a versioned catalog entry with an action-layer note for `nixos-rebuild build-vm-with-bootloader`.
- `vm-nogui`: VM without GUI; migrate using `nixos-rebuild build-vm` with customisation.
  > v1: `vm-nogui` renders as a schema-backed image variant entry with a migration mapping note.
  > v2: `vm-nogui` is a versioned catalog entry with a migration note to `nixos-rebuild build-vm` with customisation.
- Visual: runner versus image distinction; boot mode badge.

## CLI replacement

- Legacy concept: `nixos-generate` selected format and produced image.
  > v1: `nixos-generate` renders as a legacy reference link with a mapping to the current command and variant.
  > v2: `nixos-generate` renders as an external command migration hint in the action layer.
- Current: `nixos-rebuild build-image --image-variant <variant> [--flake .#<host>]`.
  > v1: `nixos-rebuild build-image` renders as an expression graph command node with search-backed flag fields.
  > v2: `nixos-rebuild build-image` renders as a single action-layer command entry with flag fields.
- Explicit Nix path form: `packages.<system>.<name> = self.nixosConfigurations.<host>.config.system.build.images.<variant>;`.
  > v1: The explicit package path renders as a schema-backed Nix expression with a file overview output link.
  > v2: The explicit package path renders as a source expression binding linked to the flake output semantic view.
- Visual: command builder for `nixos-rebuild build-image`; mapping from old format name to current variant; copyable command preview.

## Editor representation notes
- Mark legacy format keys with migration suggestions.
- Show variant support status for the active Nixpkgs release.
- Use `system.build.images.<variant>` as the structured target when editing flakes.
- Never invoke image builds from the editor without explicit user action.
