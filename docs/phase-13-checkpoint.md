# Phase 13 — recovery, 2026-12-28

Branch `main`, local and GitHub HEAD `652a0ad5f9cff4321b7d7a2718b107445133bd46`. Working tree clean before recovery. [PR #1](https://github.com/simplewebid/espdoctor-cli/pull/1) merged in `2a6074f2113e7b535845374f6624f103c2ff24ba`. Version already advanced to `0.9.0-beta.2`. No tag or draft release returned at recovery start. Do not merge, bump or publish again.

Passed on release HEAD: [Linux Host CI](https://github.com/simplewebid/espdoctor-cli/actions/runs/52170568282), [Windows native validation](https://github.com/simplewebid/espdoctor-cli/actions/runs/52170568255). Earlier [dependency review](https://github.com/simplewebid/espdoctor-cli/actions/runs/52166032413) was on validation branch, not release HEAD.

Next: verify archive provenance and checksums, locate successful CI artifacts; check exact-commit packaging/security workflow state before dispatch. Complete combined checksums and unpublished draft after gates. ESP32 hardware, Windows 10/11 desktop and physical COM remain PENDING.

## Paket dipulihkan

Kedua `BUILD-PROVENANCE.json` mengacu pada HEAD dan versi di atas; hash executable dan lockfile cocok (CRLF pada checkout Windows). Paket Linux lokal lolos verifikasi manifest. ZIP Windows dipulihkan dari artifact `18000501177` pada run Windows di atas; SHA-256 pembungkus Actions cocok. Tidak ada build ulang.

- `dist/espdoctor-0.9.0-beta.2-linux-x86_64.tar.gz`: `f20c3fe8444215830dfe0e0b11dbb041e421685821abdf93e3c1738b4de47002`
- `dist/espdoctor-0.9.0-beta.2-windows-x86_64.zip`: `7a040083666d9248f483aa57536a25f8177ff64fa08cac574080778c593e34eb`
- `dist/SHA256SUMS`: manifest gabungan. [Dependency review HEAD](https://github.com/simplewebid/espdoctor-cli/actions/runs/52239031463) dipicu sekali. Jangan dispatch ulang.

Dependency review HEAD **success** (RustSec + licenses). Notes and Windows installation instructions corrected locally. Fixed stale beta.1 upload path in manual Linux workflow locally; not dispatched, as existing Linux archive already verified. These documentation/workflow edits are not part of the candidate commit or its immutable archives. Next: create only the draft for the verified SHA, confirm uploaded asset digests; no public tag or publication requested.

## Checkpoint akhir

Draf prerelease: https://github.com/simplewebid/espdoctor-cli/releases/tag/untagged-bc75b3b400d8cf5473c3 (ID `500451887`). GitHub mengonfirmasi draft=true, prerelease=true, target SHA benar, dan SHA-256 keempat aset persis sama dengan salinan lokal. Tidak ada publikasi. Langkah selanjutnya: maintainer meninjau draf dan perubahan dokumentasi/workflow lokal. Jangan publish tanpa persetujuan eksplisit.

## Publikasi final — selesai

Dengan persetujuan maintainer, draf ID `500451887` diterbitkan pada 2026-12-28T06:41:26Z sebagai **prerelease**, bukan stable/latest. [Halaman publik](https://github.com/simplewebid/espdoctor-cli/releases/tag/v0.9.0-beta.2). Tag `v0.9.0-beta.2` terverifikasi menunjuk ke `652a0ad5f9cff4321b7d7a2718b107445133bd46`. Commit dokumentasi/workflow `cfc26ca` berada setelah commit rilis; paket tidak dibangun ulang. Halaman dan keempat aset berhasil diunduh tanpa autentikasi; byte, ukuran dan SHA-256 cocok dengan aset lokal. Linux: 718715 byte; Windows: 631565 byte. Checksum paket tercatat di atas. Audit RustSec dan lisensi sukses pada commit rilis. Tidak ada langkah publikasi tersisa.

Validasi ESP32 fisik: **PENDING**. Windows 10/11 desktop: **PENDING**. Komunikasi COM fisik: **PENDING**.
