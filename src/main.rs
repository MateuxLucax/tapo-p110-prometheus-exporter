use tapo::ApiClient;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Clone)]
struct DeviceConfig {
    ip: String,
    name: String,
    username: String,
    password: String,
}

async fn handle_connection(
    mut socket: tokio::net::TcpStream,
    devices: Vec<DeviceConfig>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut buffer = [0; 1024];
    socket.read(&mut buffer).await?;

    let mut body = String::new();

    let mut power_metrics = Vec::new();
    let mut device_on_metrics = Vec::new();
    let mut energy_metrics = Vec::new();

    for device in devices {
        match fetch_device_metrics(&device).await {
            Ok(metrics) => {
                power_metrics.push(format!(
                    "tapo_power_watts{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    device.name, device.ip, metrics.power
                ));
                device_on_metrics.push(format!(
                    "tapo_device_on{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    device.name, device.ip, if metrics.device_on { 1 } else { 0 }
                ));
                energy_metrics.push(format!(
                    "tapo_today_energy_wh{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    device.name, device.ip, metrics.today_energy
                ));
            }
            Err(e) => {
                eprintln!(
                    "Failed to fetch metrics for {} at {}: {:?}",
                    device.name, device.ip, e
                );
            }
        }
    }

    body.push_str("# HELP tapo_power_watts Current power consumption in watts\n");
    body.push_str("# TYPE tapo_power_watts gauge\n");
    for metric in power_metrics {
        body.push_str(&metric);
        body.push('\n');
    }

    body.push_str("# HELP tapo_device_on Device state (1 = on, 0 = off)\n");
    body.push_str("# TYPE tapo_device_on gauge\n");
    for metric in device_on_metrics {
        body.push_str(&metric);
        body.push('\n');
    }

    body.push_str("# HELP tapo_today_energy_wh Energy consumption today in watt-hours\n");
    body.push_str("# TYPE tapo_today_energy_wh gauge\n");
    for metric in energy_metrics {
        body.push_str(&metric);
        body.push('\n');
    }

    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; version=0.0.4\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );

    socket.write_all(response.as_bytes()).await?;
    socket.flush().await?;

    Ok(())
}

struct DeviceMetrics {
    power: f64,
    device_on: bool,
    today_energy: f64,
}

async fn fetch_device_metrics(
    device: &DeviceConfig,
) -> Result<DeviceMetrics, Box<dyn std::error::Error + Send + Sync>> {
    let client = ApiClient::new(&device.username, &device.password)
        .p110(&device.ip)
        .await?;

    let device_info = client.get_device_info().await?;
    let current_power = client.get_current_power().await?;
    let energy_usage = client.get_energy_usage().await?;

    Ok(DeviceMetrics {
        power: current_power.current_power as f64,
        device_on: device_info.device_on,
        today_energy: energy_usage.today_energy as f64,
    })
}

fn parse_devices_config(
    devices_str: &str,
    username: &str,
    password: &str,
) -> Result<Vec<DeviceConfig>, String> {
    devices_str
        .split(',')
        .map(|entry| {
            let parts: Vec<&str> = entry.trim().split(':').collect();
            if parts.len() != 2 {
                return Err(format!("Invalid device format: {}. Expected IP:NAME", entry));
            }
            Ok(DeviceConfig {
                ip: parts[0].to_string(),
                name: parts[1].to_string(),
                username: username.to_string(),
                password: password.to_string(),
            })
        })
        .collect()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let username = std::env::var("TAPO_USERNAME").expect("TAPO_USERNAME not set");
    let password = std::env::var("TAPO_PASSWORD").expect("TAPO_PASSWORD not set");
    let devices_str = std::env::var("TAPO_DEVICES").expect("TAPO_DEVICES not set");
    let addr = "0.0.0.0:9100";

    let devices = parse_devices_config(&devices_str, &username, &password)?;
    println!("Configured {} device(s)", devices.len());

    println!("Starting Prometheus exporter on {}", addr);
    let listener = TcpListener::bind(addr).await?;

    loop {
        let (socket, _) = listener.accept().await?;
        let devices = devices.clone();

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, devices).await {
                eprintln!("Error handling connection: {:?}", e);
            }
        });
    }
}
