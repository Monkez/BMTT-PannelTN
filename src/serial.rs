//! Serial link to the panel base. Runs on its own thread; the UI only sends commands and reads
//! the status. Ports are matched by description prefix like the old software ("Prolific", "USB"),
//! and reconnected automatically when the cable is plugged back in.

use crate::model::SerialConfig;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct SerialStatus {
    pub connected: bool,
    pub port: String,
    pub description: String,
    pub last_error: String,
    pub sent: u64,
    pub last_sent: String,
}

enum Cmd {
    Write(String),
    Configure(SerialConfig),
    Reconnect,
}

pub struct SerialLink {
    tx: Sender<Cmd>,
    pub status: Arc<Mutex<SerialStatus>>,
}

#[derive(Clone, Debug)]
pub struct PortInfo {
    pub name: String,
    pub description: String,
}

pub fn list_ports() -> Vec<PortInfo> {
    let mut v: Vec<PortInfo> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let description = match &p.port_type {
                serialport::SerialPortType::UsbPort(info) => {
                    let mut d = info.product.clone().unwrap_or_default();
                    if d.is_empty() {
                        d = info.manufacturer.clone().unwrap_or_else(|| "USB".into());
                    }
                    d
                }
                serialport::SerialPortType::PciPort => "PCI".into(),
                serialport::SerialPortType::BluetoothPort => "Bluetooth".into(),
                serialport::SerialPortType::Unknown => String::new(),
            };
            PortInfo { name: p.port_name, description }
        })
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

fn pick_port(cfg: &SerialConfig) -> Option<PortInfo> {
    let ports = list_ports();
    if !cfg.port.is_empty() {
        return ports.into_iter().find(|p| p.name.eq_ignore_ascii_case(&cfg.port)).or(Some(PortInfo {
            name: cfg.port.clone(),
            description: String::new(),
        }));
    }
    ports.into_iter().find(|p| cfg.name_prefixes.iter().any(|pre| !pre.is_empty() && p.description.starts_with(pre.as_str())))
}

impl SerialLink {
    pub fn start(cfg: SerialConfig, enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(SerialStatus::default()));
        let st = status.clone();
        std::thread::Builder::new()
            .name("serial".into())
            .spawn(move || worker(rx, st, cfg, enabled))
            .expect("serial thread");
        Self { tx, status }
    }

    pub fn send(&self, s: &str) {
        if !s.is_empty() {
            let _ = self.tx.send(Cmd::Write(s.to_string()));
        }
    }

    pub fn configure(&self, cfg: SerialConfig) {
        let _ = self.tx.send(Cmd::Configure(cfg));
    }

    pub fn reconnect(&self) {
        let _ = self.tx.send(Cmd::Reconnect);
    }

    pub fn status(&self) -> SerialStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

fn worker(rx: Receiver<Cmd>, status: Arc<Mutex<SerialStatus>>, mut cfg: SerialConfig, enabled: bool) {
    let mut port: Option<Box<dyn serialport::SerialPort>> = None;
    let mut next_try = Instant::now();
    let set = |f: &dyn Fn(&mut SerialStatus)| {
        if let Ok(mut s) = status.lock() {
            f(&mut s);
        }
    };
    loop {
        if enabled && port.is_none() && Instant::now() >= next_try {
            next_try = Instant::now() + Duration::from_secs(3);
            if let Some(info) = pick_port(&cfg) {
                match serialport::new(&info.name, cfg.baudrate).timeout(Duration::from_millis(500)).open() {
                    Ok(p) => {
                        port = Some(p);
                        set(&|s| {
                            s.connected = true;
                            s.port = info.name.clone();
                            s.description = info.description.clone();
                            s.last_error.clear();
                        });
                    }
                    Err(e) => set(&|s| {
                        s.connected = false;
                        s.last_error = format!("{}: {e}", info.name);
                    }),
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Cmd::Write(text)) => {
                let mut failed = None;
                if let Some(p) = port.as_mut() {
                    if let Err(e) = p.write_all(text.as_bytes()).and_then(|_| p.flush()) {
                        failed = Some(e.to_string());
                    }
                }
                match failed {
                    Some(e) => {
                        port = None;
                        next_try = Instant::now();
                        set(&|s| {
                            s.connected = false;
                            s.last_error = e.clone();
                        });
                    }
                    None => set(&|s| {
                        s.sent += 1;
                        s.last_sent = text.clone();
                    }),
                }
            }
            Ok(Cmd::Configure(c)) => {
                cfg = c;
                port = None;
                next_try = Instant::now();
                set(&|s| s.connected = false);
            }
            Ok(Cmd::Reconnect) => {
                port = None;
                next_try = Instant::now();
                set(&|s| s.connected = false);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// CRC tool: the bit list is wrapped as "#bits$" and sent reversed, exactly like the old code.
pub fn crc_message(bits: &[u8]) -> String {
    let mut m = String::from("#");
    for b in bits {
        m.push(if *b != 0 { '1' } else { '0' });
    }
    m.push('$');
    m.chars().rev().collect()
}

/// Binary message through an AWGN channel with BPSK mapping (same formula as before).
pub fn awgn_channel(message: &str, snr_db: f64) -> String {
    use rand::Rng;
    let mut rng = rand::rng();
    let no = 10f64.powf(-snr_db / 20.0) / 2f64.sqrt();
    message
        .chars()
        .filter(|c| *c == '0' || *c == '1')
        .map(|c| {
            let s = if c == '1' { 1.0 } else { -1.0 };
            // Box-Muller
            let u1: f64 = rng.random::<f64>().max(1e-12);
            let u2: f64 = rng.random::<f64>();
            let n = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos() * no;
            if s + n < 0.0 {
                '0'
            } else {
                '1'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_wire_format() {
        let mut bits = vec![0u8; 4];
        bits[0] = 1;
        assert_eq!(crc_message(&bits), "$0001#");
    }

    #[test]
    fn awgn_high_snr_is_clean() {
        assert_eq!(awgn_channel("1011001", 60.0), "1011001");
    }
}
