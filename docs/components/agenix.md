# agenix

Scope: age-encrypted secret configuration for NixOS and Home Manager. Source: agenix README and reference documentation.

## Integration

### NixOS module

> v1: Module inclusion edge in the file overview with schema-backed age option panels.

> v2: Module inclusion edge in the file overview, with option panels belonging to module containers rather than the edge.

- Flake input `agenix.url = "github:ryantm/agenix";`.
- Import `agenix.nixosModules.default`.
- Visual: module import badge; NixOS activation target.

### Home Manager module

> v1: Separate schema-backed option panels for the Home Manager age namespace.

> v2: Separate Home Manager option set whose leaf panels belong to its module container.

- Home Manager module provided by agenix for single-user secret management.
- Options live in the same `age` namespace but are a separate option set from the NixOS module.
- Visual: integration target selector; per-target option set indicator.

### Secrets directory and rules file

> v1: File overview nodes for encrypted secret files and the rules file.

> v2: External tooling data for the rules file and opaque secret file references in the file overview, with path display only.

- Secrets stored as `.age` files.
- Rules file lists public SSH keys allowed to decrypt each file.
- Rules file discovery: `AGENIX_RULES` path, or `agenix-rules.nix` in current directory or parents, or legacy `secrets.nix` in current directory.
- Legacy `RULES` environment variable and automatic `secrets.nix` discovery emit warnings.
- Visual: rules file outline; secret path to recipient list mapping; legacy discovery warning.

## Options (`age` namespace, NixOS)

### General

> v1: Containment container for general age option fields.

> v2: Containment container for general age option fields.

- `age.enable`: enables installation and activation; default true when at least one secret is enabled, false otherwise; can be set false to disable while keeping secret definitions.
  > v1: Schema-backed leaf field panel with an enable toggle.
  > v2: Schema-backed boolean leaf field row with an enable toggle.
- `age.verbosity`: routine activation message level; values `quiet`, `summary`, `progress`, `detailed`; default `detailed`.
  > v1: Search-first leaf field panel for verbosity levels.
  > v2: Search-first leaf field row for the closed set of verbosity levels.
- `age.ageBin`: path to `age` binary.
  > v1: Leaf field panel for the age binary path under advanced fields.
  > v2: Leaf field row for the age binary path under advanced fields.
- Visual: enable toggle; verbosity selector; binary field collapsed under advanced.

### Secrets

> v1: Containment container for per-secret option fields with a secret inventory table.

> v2: Containment container for per-secret option fields with a schema secret inventory table.

- `age.secrets.<name>`: secret definition.
  > v1: Nested containment container of per-secret fields.
  > v2: Nested containment container of per-secret option fields with schema rows.
- Fields:
  - `enable`: default true; false omits the secret from the installed generation and does not require `file`.
    > v2: Leaf field row for the enable state, where false omits the secret and drops the file requirement.
  - `file`: encrypted `.age` file path; required when enabled.
    > v2: Leaf field row for the encrypted .age file path, required when enabled.
  - `path`: decrypted output path; default `/run/agenix/<name>`.
    > v2: Leaf field row for the decrypted output path, defaulting to /run/agenix/<name>.
  - `mode`: permission mode string.
    > v2: Leaf field row for the permission mode string.
  - `owner`: owner user name.
    > v2: Leaf field row for the owner user name with optional host suggestions and raw fallback.
  - `group`: group name.
    > v2: Leaf field row for the group name with optional host suggestions and raw fallback.
  - `symlink`: default true; false copies instead of symlinking.
    > v2: Boolean leaf field row, where false copies instead of symlinking.
  - `name`: output file name under `secretsDir`; default `<name>`.
    > v2: Leaf field row for the output file name under secretsDir.
- Visual: secret table with file, output path, mode, owner, group, symlink, enabled state; reference autocomplete for `config.age.secrets.<name>.path`; warning when `builtins.readFile` is used on a secret path.

### Paths and identities

> v1: Containment container for identity and secrets directory path fields.

> v2: Containment container for identity and secrets directory path fields.

- `age.identityPaths`: list of private key paths tried for decryption; default NixOS uses SSH host keys from `services.openssh.hostKeys`.
  > v1: Leaf field panel for the identity path list with string requirement warning.
  > v2: Leaf field row for the identity path list with a string-requirement validation diagnostic.
- `age.secretsDir`: directory for decrypted secrets; default `/run/agenix`.
  > v1: Leaf field panel for the decrypted secrets directory.
  > v2: Leaf field row for the decrypted secrets directory path.
- `age.secretsMountPoint`: generation directory; default `/run/agenix.d`.
  > v1: Leaf field panel for the generation directory.
  > v2: Leaf field row for the generation directory path.
- Path values in `identityPaths` must be strings, not Nix path literals, to avoid copying private keys into the store.
- Visual: identity path list with string requirement warning; directory fields; generation directory indicator.

## Options (`age` namespace, Home Manager)

- `age.enable`, `age.verbosity`.
  > v1: Schema-backed leaf fields for the Home Manager enable and verbosity options.
  > v2: Schema-backed leaf fields for the Home Manager enable and verbosity options.
- `age.package`: age package used for decryption; default `pkgs.age`.
  > v1: Search-first leaf field panel for the age package.
  > v2: Search-first leaf field for the age package from the versioned package catalog.
- `age.secrets.<name>`: `enable`, `file`, `name`, `path`, `mode`, `symlink`.
  > v1: Nested containment container of per-secret Home Manager fields.
  > v2: Nested containment container of per-secret Home Manager fields with schema subfields.
- `age.identityPaths`: default tries `~/.ssh/id_ed25519` and `~/.ssh/id_rsa`.
  > v1: Leaf field panel for the default identity path list.
  > v2: Leaf field panel for the identity path list, with platform default suggestions in the inspector.
- `age.secretsDir`: default `$XDG_RUNTIME_DIR/agenix` on Linux and Darwin user temp directory path.
  > v1: Leaf field panel for the platform-specific secrets directory.
  > v2: Leaf field panel for the platform-specific secrets directory path, with host-dependent defaults in the inspector.
- `age.secretsMountPoint`: generation directory.
  > v1: Leaf field panel for the generation directory.
  > v2: Leaf field panel for the generation directory path.
- Visual: same secret table; platform path preview; identity path list.

## CLI surface

- `agenix -e FILE [-i PRIVATE_KEY]`: edit encrypted file.
  > v1: Command palette entry for editing an encrypted file.
  > v2: Action-layer command builder for editing an encrypted file, with raw fallback.
- `agenix -r [-i PRIVATE_KEY]`: rekey all secrets.
  > v1: Command palette entry for rekeying all secrets.
  > v2: Action-layer command builder for rekeying all secrets, with raw fallback.
- `agenix -c`: check encrypted recipients against rules file; does not decrypt.
  > v1: Command palette entry for recipient checks with a results table.
  > v2: Action-layer recipient check with results shown in the inspector and no source enrichment.
- `agenix -d FILE`: decrypt to stdout.
  > v1: Command palette entry for decrypting to stdout.
  > v2: Action-layer command builder for decrypting to stdout, with raw fallback.
- `agenix -i`: specify identity.
  > v1: Command palette flag for specifying an identity.
  > v2: Action-layer flag builder for specifying an identity, with raw fallback.
- `agenix -v`: verbose output.
  > v1: Command palette flag for verbose output.
  > v2: Action-layer flag builder for verbose output.
- Non-interactive stdin replaces secret contents without decrypting.
  > v1: CLI behavior hint for non-interactive stdin secret replacement.
  > v2: Action-layer CLI behavior note for non-interactive stdin replacement, with raw fallback.
- Visual: command palette entries; check result table with per-file recipients; never decrypt in editor UI.

## Activation behavior

- Secrets decrypted at activation time for the intended machine or user.
  > v1: Behavior hint on secret runtime path references and activation timing.
  > v2: Inspector runtime note on activation timing, not a containment container or source node.
- `path` used by services at runtime; never interpolate secret contents at evaluation time.
  > v1: Reference link for runtime path references without evaluation-time interpolation.
  > v2: Runtime note on secret path references used by services without evaluation-time interpolation.
- `builtins.readFile config.age.secrets.<name>.path` is an anti-pattern and can leak plaintext to the world-readable store.
  > v1: High-severity diagnostic on evaluation-time secret path reads.
  > v2: High-severity validation diagnostic on evaluation-time secret path reads.
- Visual: high-severity diagnostic on evaluation-time reads of secret paths; runtime path reference autocomplete.

## Workspace safety

- Editor shows only secret metadata and encrypted file references.
  > v1: Secret reference nodes show metadata and paths only.
  > v2: External secret reference nodes show metadata and paths only.
- Never render decrypted content, private keys, or identity file contents.
  > v1: UI constraint keeping decrypted content and private keys out of views.
  > v2: Inspector and UI constraint keeping decrypted content, private keys, and identity contents out of views and state.
- Recipient checks operate on public keys and encrypted header metadata only.
  > v1: Semantic enrichment check operating on public keys and encrypted headers only.
  > v2: Action and inspector recipient check results over public keys and encrypted headers only.

## Editor representation notes
- Provide a secret table, rules file editor, and recipient check results view.
- Group options by NixOS versus Home Manager module set.
- Show legacy rules discovery warnings and migration to `AGENIX_RULES`.
- Keep all secret content out of evaluation and preview.
