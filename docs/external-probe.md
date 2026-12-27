# Readiness, not capture

`espdoctor probe list`, `probe capabilities [--adapter virtual|sigrok|agent|companion]`, and `probe doctor` show the local adapter registry. Only the virtual adapter can produce recordings. For sigrok the check is executable presence in absolute PATH entries only; no invocation, driver installation, USB scan or compatibility inference. The existing diagnostic agent does not stream a sampled logic bus. Manual instrument export into the documented layouts is the external-data path today. Electrical compatibility and all physical acceptance tests are PENDING.

A future adapter should first publish target-specific input-only capability metadata, then accept explicitly mapped channels, bounded size and duration, loss/overflow status and explicit instrument selection. Discovery is not authorization. No capture/control API is enabled in this release. See `firmware/espdoctor-probe/README.md` and `docs/hardware-validation.md`.
