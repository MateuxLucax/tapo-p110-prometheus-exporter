use tapo::ApiClient;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

#[derive(Clone)]
struct DeviceConfig {
    ip: String,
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

    let semaphore = Arc::new(Semaphore::new(10));
    let mut handles = Vec::new();

    for device in devices {
        let sem = semaphore.clone();
        let dev = device.clone();

        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.expect("semaphore acquire");
            let res = fetch_device_metrics(&dev).await;
            (dev, res)
        });

        handles.push(handle);
    }

    for handle in handles {
        match handle.await {
            Ok((device, Ok(metrics))) => {
                power_metrics.push(format!(
                    "tapo_power_watts{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    metrics.nickname, device.ip, metrics.power
                ));
                device_on_metrics.push(format!(
                    "tapo_device_on{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    metrics.nickname, device.ip, if metrics.device_on { 1 } else { 0 }
                ));
                energy_metrics.push(format!(
                    "tapo_today_energy_wh{{device_name=\"{}\",ip_address=\"{}\"}} {}",
                    metrics.nickname, device.ip, metrics.today_energy
                ));
            }
            Ok((device, Err(e))) => {
                eprintln!("Failed to fetch metrics for {}: {:?}", device.ip, e);
            }
            Err(join_err) => {
                eprintln!("Task join error: {:?}", join_err);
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
    nickname: String,
    power: u64,
    device_on: bool,
    today_energy: u64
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
        nickname: device_info.nickname,
        power: current_power.current_power,
        device_on: device_info.device_on,
        today_energy: energy_usage.today_energy,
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
            let ip = entry.trim().to_string();
            Ok(DeviceConfig {
                ip: ip,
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
