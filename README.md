# zap-rs

A lightweight terminal UI for managing Linux processes, built with **Ratatui** and **Rust**.

## Cargo

To run the tool directly from source:
```bash
cargo run --release
```
## Snap
```bash
snapcraft pack
sudo snap install --dangerous zap-rs_*.snap

# Required permissions
sudo snap connect zap-rs:system-observe
sudo snap connect zap-rs:process-control
