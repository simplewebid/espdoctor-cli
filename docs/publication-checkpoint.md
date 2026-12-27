# Maintainer checkpoint — commands not executed

Repository: **simplewebid/espdoctor-cli**. The maintainer approved MIT licensing, copyright holder Afriansyah, copyright year 2026, source publication and workflow execution. Initial source publication is authorized. Public tags, GitHub Releases, crates.io publication and hardware flashing remain separate approvals. Review source, archived files, screenshot, fixture redistribution rights and third-party dependency notices. Enable private vulnerability reporting after repository creation. If source or packaged documentation changes, rebuild, repeat validation and update hashes and release notes. Do not replace a verified historical artifact with a different build under the same checksum.

**Only after explicit license and publication approval** (and after updating approved license metadata/docs):

```sh
git add -n -- .gitignore Cargo.toml Cargo.lock '*.md' .github assets completions docs firmware src tests tools
# Review this list, including every new file, not just tracked diffs.
git add -- .gitignore Cargo.toml Cargo.lock '*.md' .github assets completions docs firmware src tests tools
# If MIT was actually adopted, also stage the approved LICENSE:
git add LICENSE
git diff --cached --check
git diff --cached --stat
git diff --cached   # inspect locally; do not paste private material
 git commit -m 'Prepare ESPDOCTOR v0.9.0-beta.2 public beta'
 git branch -m main
 gh repo create simplewebid/espdoctor-cli --public --source=. --remote=origin --description 'Offline-first embedded systems diagnostic toolkit for ESP32, written in Rust.' --homepage https://afriansyah.me
 gh repo edit simplewebid/espdoctor-cli --add-topic rust,esp32,embedded-systems,iot,cli,diagnostic-tool,firmware,debugging,microcontroller,serial-monitor,signal-analysis,electronics
 git push -u origin main
```

If the repository already exists, stop and verify its owner, contents and history rather than overwriting it. Wait for CI and the security review. Run the manual candidate workflow if desired. Inspect its provenance and checksums. Once the release commit and local assets have both been approved:

```sh
tag=v0.9.0-beta.2
git tag -a "$tag" -m 'ESPDOCTOR initial public beta'
git push origin "$tag"
(cd dist && sha256sum -c SHA256SUMS)
gh release create "$tag" --repo simplewebid/espdoctor-cli --verify-tag --draft --prerelease --latest=false --title 'ESPDOCTOR v0.9.0-beta.2 — Cross-Platform Public Beta' --notes-file dist/RELEASE_NOTES.md dist/espdoctor-0.9.0-beta.2-linux-x86_64.tar.gz dist/espdoctor-0.9.0-beta.2-windows-x86_64.zip dist/SHA256SUMS-linux.txt dist/SHA256SUMS-windows.txt dist/RELEASE_NOTES.md
# Inspect the draft. Separate, final maintainer decision:
gh release edit "$tag" --repo simplewebid/espdoctor-cli --draft=false --prerelease --latest=false
```
