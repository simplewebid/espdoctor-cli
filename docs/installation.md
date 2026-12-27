# Install the Linux host CLI

No root or agent firmware is required. From the matching source checkout, `cargo install --path . --locked` installs in Cargo's user bin directory (normally `~/.cargo/bin`). Add it to PATH if needed. Use `--offline` with a populated Cargo cache. To try an isolated prefix instead:

```sh
prefix=$(mktemp -d)
cargo install --path . --locked --offline --root "$prefix"
(cd / && "$prefix/bin/espdoctor" doctor --verbose)
```

For the binary archive, verify `sha256sum -c SHA256SUMS` in `dist` against a trusted copy of the digest, extract to a user-owned directory, and run `./espdoctor-0.9.0-beta.2-linux-x86_64/bin/espdoctor --version`. A checksum detects changed bytes; it is not a signature. No post-install steps run automatically.

This build was tested on CachyOS x86_64, not certified across distributions. The host is an x86-64 ELF PIE using `/lib64/ld-linux-x86-64.so.2`, `libgcc_s.so.1` and `libc.so.6`; the newest referenced glibc version is **GLIBC_2.39**. If the loader or symbol versions are unavailable, build from source rather than replacing system libraries. System SHA-256/MD5 commands in `/usr/bin` are needed for the relevant artifact inspectors. Serial discovery uses Linux sysfs. No additional packages are required for the built-in catalogs and virtual device. `doctor --verbose` inventories optional tools; presence is not a version or hardware compatibility test.

Config: `$XDG_CONFIG_HOME/espdoctor/settings.conf` (default `~/.config/espdoctor/settings.conf`). The CLI reads, but does not create initial settings. Invalid settings fall back to defaults with a stderr warning. Only **Settings → save** changes them. Reports are never saved automatically. In the menu use `@/name.json` to create a new file in `$XDG_DATA_HOME/espdoctor/reports` (default `~/.local/share/espdoctor/reports`); explicit CLI `--report` paths are unchanged. Firmware artifacts can be inventoried under the same data root in `firmware/s3-n8/`. Firmware builds require the matching trusted checkout, not the extracted host package.

Optional completions: source `completions/espdoctor.bash` in Bash; put `completions/_espdoctor` in a Zsh `$fpath` directory before `compinit`; copy `completions/espdoctor.fish` to `~/.config/fish/completions/`. Commands and common subcommands are provided; no serial or network discovery is used.

## Beta distribution status

**Beta candidate status:** The archive is built locally or by the manual validation workflow, but no GitHub Release exists yet. Do not download this archive by following a Release URL that has not been published. Install from the reviewed source checkout or from a downloaded archive only after maintainer approval:

```sh
# Method A: matching source after publication
 git clone --branch v0.9.0-beta.2 https://github.com/simplewebid/espdoctor-cli.git
 cd espdoctor-cli
 cargo install --path . --locked
# Method C: direct Git installation, after the tag exists
 cargo install --git https://github.com/simplewebid/espdoctor-cli.git --tag v0.9.0-beta.2 --locked espdoctor
```

**Method B:** after publication, download the archive and `SHA256SUMS` from the `v0.9.0-beta.2` release on `simplewebid/espdoctor-cli`. In a new directory containing only those downloads, compare the expected digest from a trusted source, then:

```sh
sha256sum -c SHA256SUMS
tar -xzf espdoctor-0.9.0-beta.2-linux-x86_64.tar.gz
cd espdoctor-0.9.0-beta.2-linux-x86_64
sha256sum -c SHA256SUMS
mkdir -p "$HOME/.local/bin"
install -m 755 bin/espdoctor "$HOME/.local/bin/espdoctor"
```

For Bash or CachyOS/Zsh, `export PATH="$HOME/.cargo/bin:$PATH"` enables Cargo-installed commands in this shell; add that line to `~/.bashrc` or `~/.zshrc` for future shells. For Method B use `$HOME/.local/bin` instead. In Fish use `fish_add_path $HOME/.cargo/bin` (or `fish_add_path $HOME/.local/bin`). No sudo or install script is required. Confirm with `espdoctor --version`, `espdoctor --help`, `espdoctor doctor`, `espdoctor detect`, then `espdoctor` in a terminal. No crates.io release is planned here.
