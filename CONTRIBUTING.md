# Contributing

ESPDOCTOR is licensed under MIT; contributors should discuss significant changes in an issue before sending code. Keep patches focused and retain CLI compatibility, input bounds, provenance and explicit consent gates. Never substitute simulation for hardware evidence.

Run `cargo fmt --check`, `cargo check --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and `cargo build --release --locked`. Run `python3 tools/release-smoke.py target/release/espdoctor`. Use fabricated fixtures or private PTYs. Document changed command syntax and whether evidence is observed, simulated, or untested. Do not attach private dumps or project trees.
