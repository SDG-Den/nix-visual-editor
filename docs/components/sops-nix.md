# sops-nix

Scope: declarative secret management module options, templates, formats, and activation behavior. Source: sops-nix README.

## Integration modules

- `sops-nix.nixosModules.sops`: NixOS module.
  > v1: Module inclusion edge in the file overview for the NixOS module.
  > v2: Module inclusion edge in the file overview, with option panels belonging to module containers rather than the edge.
- `sops-nix.darwinModules.sops`: nix-darwin module.
  > v1: Module inclusion edge in the file overview for the nix-darwin module.
  > v2: Module inclusion edge in the file overview, with option panels belonging to module containers rather than the edge.
- `sops-nix.homeManagerModules.sops`: Home Manager module.
  > v1: Module inclusion edge in the file overview for the Home Manager module.
  > v2: Module inclusion edge in the file overview, with option panels belonging to module containers rather than the edge.
- `sops-nix.finixModules.sops`: Finix module with activation script based secret installation.
  > v1: Module inclusion edge in the file overview for the Finix module.
  > v2: Module inclusion edge in the file overview, with activation behavior shown as inspector or runtime notes.
- Non-flake import paths also exist under the repository `modules/` tree.
  > v1: File overview import edges for repository module paths.
  > v2: File overview import edges for repository module paths.
- Visual: integration target selector; missing systemd warning on systems where systemd activation is assumed.

## Core options (`sops` namespace)

### Global file defaults

> v1: Containment container for global sops file option fields.

> v2: Containment container for global sops file option fields.

- `sops.defaultSopsFile`: default encrypted sops file path.
  > v1: Leaf field panel with file picker and format detection.
  > v2: Leaf field panel with file picker and format detection suggestion.
- `sops.defaultSopsFormat`: default format; `yaml` is the default; supports `yaml`, `json`, `ini`, `dotenv`, `binary`.
  > v1: Search-first leaf field panel for supported sops formats.
  > v2: Search-first leaf field for the closed set of supported sops formats.
- Visual: file picker with format detection; default badge on per-secret overrides.

### Key configuration

> v1: Containment container for age and GnuPG key option fields.

> v2: Containment container for age and GnuPG key option fields.

- `sops.age.keyFile`: age identity file path.
  > v1: Leaf field panel for the age identity file path.
  > v2: Leaf field panel for the age identity file path.
- `sops.age.sshKeyPaths`: list of SSH host key paths converted to age keys.
  > v1: Leaf field panel for the SSH host key path list.
  > v2: Leaf field panel for the SSH host key path list.
- `sops.age.sshKeyFile`: single SSH private key used directly as age recipient.
  > v1: Leaf field panel for the SSH private key path.
  > v2: Leaf field panel for the SSH private key path.
- `sops.age.sshKeyCmd`: command returning SSH private key contents.
  > v1: Leaf field panel with a command editor for the key command.
  > v2: Leaf field panel with a command editor and raw fallback.
- `sops.age.generateKey`: generate key file when missing.
  > v1: Leaf field panel with a boolean toggle for key generation.
  > v2: Boolean leaf field panel toggle for key generation.
- `sops.gnupg.home`: GnuPG home directory.
  > v1: Leaf field panel for the GnuPG home directory.
  > v2: Leaf field panel for the GnuPG home directory path.
- `sops.gnupg.sshKeyPaths`: list of SSH host key paths imported as GPG keys.
  > v1: Leaf field panel for the GPG SSH key path list.
  > v2: Leaf field panel for the GPG SSH key path list.
- `sops.gnupg.qubes-split-gpg`: Qubes split GPG options where supported.
  > v1: Leaf field panel for Qubes split GPG options.
  > v2: Leaf field panel for Qubes split GPG options, with runtime support notes in the inspector.
- Visual: key source form; key path existence indicator; generated-key toggle; never display private key contents.

### Secrets

> v1: Containment container for per-secret option fields with a secret inventory table.

> v2: Containment container for per-secret option fields with a schema secret inventory table.

- `sops.secrets.<name>`: secret entry.
  > v1: Nested containment container of per-secret fields.
  > v2: Nested containment container of per-secret option fields with schema panel rows.
- Fields:
  - `sopsFile`: per-secret file override.
    > v2: Leaf field row for the per-secret file override path.
  - `format`: per-secret format override.
    > v2: Search-first leaf field row for the closed set of sops formats.
  - `key`: key inside structured file; empty string emits whole file.
    > v2: Leaf field row for the key inside a structured file, where empty string emits the whole file.
  - `mode`: octal permission mode for secret file.
    > v2: Leaf field row for the octal permission mode.
  - `owner`: owner user name or id.
    > v2: Leaf field row for owner user name or id with optional host suggestions and raw fallback.
  - `group`: group name or id.
    > v2: Leaf field row for group name or id with optional host suggestions and raw fallback.
  - `path`: symlink destination for the secret.
    > v2: Leaf field row for the symlink destination path.
  - `restartUnits`: units to restart on change.
    > v2: Leaf field row for units to restart on change, with reference search over known units.
  - `reloadUnits`: units to reload on change.
    > v2: Leaf field row for units to reload on change, with reference search over known units.
  - `neededForUsers`: decrypt before user creation into `/run/secrets-for-users`; no owner support.
    > v2: Leaf field row for decrypting before user creation, with no owner support and runtime notes in the inspector.
- Default output path: `/run/secrets/<name>` on NixOS.
- Visual: secret table with name, file, key, mode, owner, group, path, and restart/reload units; permission form; reference autocomplete for `config.sops.secrets.<name>.path`.

### Templates

> v1: Containment container for template option fields with placeholder chips.

> v2: Containment container for template option fields with schema panels and placeholder reference edges.

- `sops.templates.<name>.content`: template content containing `config.sops.placeholder.<secret>` references.
  > v1: Leaf field panel with placeholder chips linked to secret references.
  > v2: Leaf field panel with placeholder chips linked by reference edges to secrets.
- `sops.templates.<name>.path`: rendered file path.
  > v1: Leaf field panel for the rendered template path.
  > v2: Leaf field panel for the rendered template path with derived preview provenance.
- `sops.templates.<name>.owner`, `group`, `mode`: ownership and permissions.
  > v1: Leaf field panels for template ownership and permissions.
  > v2: Leaf field panels for template ownership and permissions.
- `sops.placeholder.<secret>`: placeholder string substituted at activation.
  > v1: Reference node for the placeholder string bound to a secret.
  > v2: Read-only derived value for the placeholder string; the template selection expression is the editable reference.
- Visual: template editor with placeholder chips bound to secrets; rendered path preview; ownership form; dependency list of referenced secrets.

### Activation behavior

> v1: Containment container for activation behavior fields with a path preview.

> v2: Inspector runtime notes for activation, generation, and rollback behavior, not a containment container.

- Secrets decrypted during activation; stored under generation directories with atomic swap and rollback support.
- NixOS default paths: `/run/secrets` symlink to `/run/secrets.d/<generation>`.
- Home Manager module decrypts into `$XDG_RUNTIME_DIR/secrets.d` and symlinks under `$HOME/.config/sops-nix/secrets`.
- Home Manager `path` supports `%r` runtime directory substitution and `%%` literal percent.
- `sops.useSystemdActivation`: use systemd activation where supported.
  > v1: Leaf field panel with a boolean toggle for systemd activation.
  > v2: Boolean leaf field row for systemd activation, with runtime support notes in the inspector.
- Visual: activation timeline; path preview for each secret; generation and rollback controls display; home-manager path substitution hint.

## Secret files and encryption

- `.sops.yaml`: creation rules defining recipients per path pattern using GPG, age, or cloud KMS.
  > v1: File overview node for the external rules file with metadata only.
  > v2: External sops tooling config with no repository source anchor, not a file overview source node.
- Encryption methods: GPG, age, AWS KMS, GCP KMS, Azure Key Vault, HashiCorp Vault, plus SSH key conversion via `ssh-to-pgp` and `ssh-to-age`.
  > v1: Semantic metadata summarizing encryption methods and recipients.
  > v2: Inspector metadata from external sops tooling with provenance, not source semantic enrichment.
- Secret file formats: YAML, JSON, INI, dotenv, binary.
  > v1: Search-first schema metadata listing supported secret file formats.
  > v2: Search-first catalog entries applied to actual format fields only.
- Binary format: one encrypted file per secret.
  > v1: File overview reference for per-secret binary encrypted files.
  > v2: External secret file references in the file overview with no source anchor.
- Visual: external file metadata display only (path, format, recipient summary, last modified); never read or display decrypted values in the editor.

## Workspace safety

- Secret values must not appear in evaluation-time previews.
  > v1: Semantic safety constraint that keeps secret values out of previews.
  > v2: Inspector safety constraint keeping secret values out of derived previews and evaluation results.
- Reading secrets with `builtins.readFile` at evaluation time is unsupported and leaks into the store; show a warning when detected in configuration.
  > v1: High-severity diagnostic on secret path readFile references.
  > v2: High-severity validation diagnostic on secret path readFile references.
- Visual: secret reference nodes show metadata and paths, not contents; `readFile` on secret path triggers a high-severity diagnostic.

## Editor representation notes
- Provide a secret inventory table and a template editor as primary views.
- Autocomplete `config.sops.secrets.<name>.path` and placeholder references.
- Show ownership and restart behavior beside each service reference.
- Keep all secret material out of UI state, logs, and previews.
