# Tapo P110 Prometheus Exporter

![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)
![Docker](https://img.shields.io/badge/docker-%230db7ed.svg?style=for-the-badge&logo=docker&logoColor=white)
![Prometheus](https://img.shields.io/badge/Prometheus-E6522C?style=for-the-badge&logo=Prometheus&logoColor=white)

A lightweight Prometheus exporter for TP-Link Tapo P110 smart plugs written in Rust. Exposes real-time power and energy metrics via the Prometheus text format.

## Features
- 📊 Power, energy, and on/off status for each configured plug
- 🔌 Supports multiple devices using a simple `IP:NAME` list
- 🧵 Handles scrapes on-demand (no background polling loop)
- 🐳 Docker image published to GHCR for quick deployment

## Quick Start

### Configure environment
Set the required environment variables (example `.env` file shown below):

```bash
TAPO_USERNAME=your-email@example.com
TAPO_PASSWORD=your-password
TAPO_DEVICES=192.168.1.10:living_room,192.168.1.11:bedroom
```

`TAPO_DEVICES` expects a comma-separated list where each entry is `IP:NAME`.

### Run with Docker
```bash
docker pull ghcr.io/mateuxlucax/tapo-p110-prometheus-exporter:latest
docker run -d \
  --name tapo-exporter \
  --network host \
  -e TAPO_USERNAME \
  -e TAPO_PASSWORD \
  -e TAPO_DEVICES \
  ghcr.io/mateuxlucax/tapo-p110-prometheus-exporter:latest
```

The exporter listens on `0.0.0.0:9100` and serves metrics at `http://localhost:9100/metrics`.

> Need bridge networking? Replace `--network host` with `-p 9100:9100` and ensure the container can reach your plugs.

### Run with Docker Compose
The repo includes `local.compose.yml` with a ready-to-run service. Create a matching `.env` file and then:

```bash
docker compose -f local.compose.yml up -d
```

### Run locally with Cargo
```bash
export TAPO_USERNAME=your-email@example.com
export TAPO_PASSWORD=your-password
export TAPO_DEVICES=192.168.1.10:living_room

cargo build --release
./target/release/tapo-p110-prometheus-exporter
```

## Configuration

| Variable        | Required | Default     | Description                                         |
|-----------------|----------|-------------|-----------------------------------------------------|
| `TAPO_USERNAME` | Yes      | -           | Tapo account email used by the exporter             |
| `TAPO_PASSWORD` | Yes      | -           | Tapo account password                               |
| `TAPO_DEVICES`  | Yes      | -           | Comma-separated list of plugs in `IP:NAME` notation |

The server currently binds to `0.0.0.0:9100`.

## Metrics
- `tapo_power_watts`: Current power draw (W)
- `tapo_device_on`: Device state (`1` on, `0` off)
- `tapo_today_energy_wh`: Energy consumed today (Wh)

Each metric includes `device_name` and `ip_address` labels. Sample scrape:

```
# HELP tapo_power_watts Current power consumption in watts
# TYPE tapo_power_watts gauge
tapo_power_watts{device_name="living_room",ip_address="192.168.1.10"} 45.5
# HELP tapo_device_on Device state (1 = on, 0 = off)
# TYPE tapo_device_on gauge
tapo_device_on{device_name="living_room",ip_address="192.168.1.10"} 1
# HELP tapo_today_energy_wh Energy consumption today in watt-hours
# TYPE tapo_today_energy_wh gauge
tapo_today_energy_wh{device_name="living_room",ip_address="192.168.1.10"} 1250
```

## Prometheus integration
Add a scrape job similar to:

```yaml
scrape_configs:
  - job_name: tapo_plugs
    static_configs:
      - targets: ['tapo-exporter:9100']
    scrape_interval: 30s
    scrape_timeout: 10s
```

## Grafana queries
- Current draw per plug

  ```promql
  tapo_power_watts
  ```

- Total draw across all plugs

  ```promql
  sum(tapo_power_watts)
  ```

- Daily energy per plug

  ```promql
  tapo_today_energy_wh
  ```

- Device online status timeline

  ```promql
  tapo_device_on
  ```

## Development
1. Install Rust via `rustup` if you do not already have it.
2. Clone the repository and `cd` into it.
3. Copy `.env.example` to `.env`, fill in credentials, and export them for local runs.
4. Use `cargo run` for development builds or `cargo build --release` for production binaries.
5. Run `cargo fmt` and `cargo clippy` before submitting changes.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.
