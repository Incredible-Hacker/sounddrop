use clap::{Parser, Subcommand, ValueEnum};
use qrcode::render::unicode;
use qrcode::QrCode;
use sounddrop_audio::{list_audio_devices, DeviceKind};
use sounddrop_core::{
    detect_usb_tether_interfaces, list_adb_devices, run_doctor, EngineConfig, EngineEvent,
    SoundDropEngine,
};
use sounddrop_protocol::Codec;

#[derive(Parser)]
#[command(
    name = "sounddrop",
    version,
    about = "Ultra-low-latency open-source PC ↔ Android audio streaming"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum CodecArg {
    Opus,
    Pcm16,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the SoundDrop streaming server with QR pairing and live telemetry
    Serve {
        /// PulseAudio/PipeWire source ID to capture (defaults to active output monitor)
        #[arg(long)]
        device: Option<String>,

        /// Create and capture SoundDrop Virtual Speaker (Phone Only mode)
        #[arg(long)]
        virtual_speaker: bool,

        /// Enable bidirectional Phone -> PC Virtual Mic sink
        #[arg(long)]
        mic: bool,

        /// Preferred audio codec
        #[arg(long, value_enum, default_value_t = CodecArg::Opus)]
        codec: CodecArg,

        /// Audio frame duration in ms (5, 10, or 20)
        #[arg(long, default_value_t = 10)]
        frame_ms: u16,

        /// Opus bitrate in kbps (64..=256)
        #[arg(long, default_value_t = 192)]
        bitrate: u32,

        /// Automatically configure USB ADB reverse tunnel if a phone is plugged in
        #[arg(long)]
        usb: bool,
    },
    /// List available audio output monitors, virtual sinks, and microphones
    Devices,
    /// List connected Android devices and configure USB ADB reverse tunnels
    Adb {
        /// Specific ADB device serial
        #[arg(long)]
        serial: Option<String>,
    },
    /// Run audio, codec, firewall, network, and ADB diagnostics
    Doctor,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sounddrop=info,sounddrop_core=info".into()),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Devices => cmd_devices()?,
        Commands::Adb { serial } => cmd_adb(serial.as_deref())?,
        Commands::Doctor => cmd_doctor(),
        Commands::Serve {
            device,
            virtual_speaker,
            mic,
            codec,
            frame_ms,
            bitrate,
            usb,
        } => {
            cmd_serve(device, virtual_speaker, mic, codec, frame_ms, bitrate, usb).await?;
        }
    }
    Ok(())
}

fn cmd_devices() -> anyhow::Result<()> {
    let devices = list_audio_devices()?;
    if devices.is_empty() {
        println!("No audio devices detected.");
        return Ok(());
    }

    println!("\n=== System Outputs (Recommended for PC -> Phone) ===");
    for d in devices
        .iter()
        .filter(|d| d.kind == DeviceKind::OutputMonitor)
    {
        let def = if d.is_default { " [DEFAULT]" } else { "" };
        println!(
            "  • {}{def}\n    id: {}  ({}Hz, {}ch)",
            d.name, d.id, d.sample_rate, d.channels
        );
    }

    let vsinks: Vec<_> = devices
        .iter()
        .filter(|d| d.kind == DeviceKind::VirtualSink)
        .collect();
    if !vsinks.is_empty() {
        println!("\n=== Virtual Speakers (Phone Only) ===");
        for d in vsinks {
            println!("  • {}\n    id: {}", d.name, d.id);
        }
    }

    println!("\n=== Inputs / Microphones (Advanced — Feedback Warning) ===");
    for d in devices.iter().filter(|d| d.kind == DeviceKind::InputMic) {
        println!("  ! {} (feedback risk)\n    id: {}", d.name, d.id);
    }
    println!();
    Ok(())
}

fn cmd_adb(serial: Option<&str>) -> anyhow::Result<()> {
    let devs = list_adb_devices()?;
    if devs.is_empty() {
        println!("No Android USB devices detected. Plug in your phone with USB Debugging enabled.");
        return Ok(());
    }
    for d in &devs {
        println!(
            "  • {}  serial={}  state={}  tunnel={}",
            d.model,
            d.serial,
            d.state,
            if d.tunnel_active {
                "active"
            } else {
                "inactive"
            }
        );
    }
    let cfg = EngineConfig::default();
    let engine = SoundDropEngine::new(cfg);
    match engine.setup_usb_adb(serial) {
        Ok(list) => println!("\nUSB ADB reverse tunnels enabled for: {}", list.join(", ")),
        Err(e) => println!("\nCould not enable USB tunnel: {e}"),
    }
    Ok(())
}

fn cmd_doctor() {
    let report = run_doctor();
    println!("\nSoundDrop System Doctor\n=======================");
    for c in &report.checks {
        let badge = match c.status.as_str() {
            "ok" => "[OK]  ",
            "warn" => "[WARN]",
            _ => "[FAIL]",
        };
        println!("{badge} {:<24} {}", c.name, c.detail);
        if let Some(hint) = &c.hint {
            println!("       -> {hint}");
        }
    }
    if !report.firewall_commands.is_empty() {
        println!("\nSuggested UFW commands for LAN Wi-Fi streaming:");
        for cmd in &report.firewall_commands {
            println!("  {cmd}");
        }
    }
    println!();
}

async fn cmd_serve(
    device: Option<String>,
    virtual_speaker: bool,
    mic: bool,
    codec: CodecArg,
    frame_ms: u16,
    bitrate: u32,
    usb: bool,
) -> anyhow::Result<()> {
    let cfg = EngineConfig {
        device_id: device,
        codec: match codec {
            CodecArg::Opus => Codec::Opus,
            CodecArg::Pcm16 => Codec::Pcm16,
        },
        frame_ms,
        bitrate_kbps: bitrate,
        enable_virtual_mic: mic,
        ..Default::default()
    };

    let engine = SoundDropEngine::new(cfg);
    if virtual_speaker {
        let src = engine.enable_virtual_speaker()?;
        println!("Virtual speaker ready: {src}");
    }
    if mic {
        let src = engine.enable_virtual_mic()?;
        println!("Virtual microphone ready: {src} (select it in Discord/OBS/Zoom)");
    }
    if usb {
        match engine.setup_usb_adb(None) {
            Ok(list) => println!("USB ADB reverse tunnel active on: {}", list.join(", ")),
            Err(e) => println!("USB ADB skipped: {e}"),
        }
    }

    engine.start().await?;
    let pair = engine.pairing_info();

    println!("\nSoundDrop Server Listening");
    println!("  LAN IP  : {}", pair.ip);
    for u in detect_usb_tether_interfaces() {
        println!(
            "  USB IP  : {} ({}, {})",
            u.ip,
            u.interface,
            if u.firewall_allowed {
                "firewall OK"
            } else {
                "UFW rule needed"
            }
        );
        if let Some(cmd) = u.firewall_command {
            println!("            -> {cmd}");
        }
    }
    println!(
        "  Control : TCP {}   Media UDP: 59421   USB TCP: 59422",
        pair.control_port
    );
    println!("  PIN     : {}", pair.pin);
    println!("  URI     : {}\n", pair.uri);

    if let Ok(code) = QrCode::new(pair.uri.as_bytes()) {
        let qr = code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Light)
            .light_color(unicode::Dense1x2::Dark)
            .build();
        println!("{qr}\n");
    }

    println!("Press Ctrl+C to stop.\n");

    let mut rx = engine.subscribe();
    let log_task = tokio::spawn(async move {
        let mut last_peers = 0usize;
        while let Ok(evt) = rx.recv().await {
            match evt {
                EngineEvent::PeersChanged(peers) => {
                    if peers.len() != last_peers {
                        last_peers = peers.len();
                        println!("Connected devices: {last_peers}");
                        for p in peers {
                            println!(
                                "  -> {} ({}, {:?}, {:?}, {}ms)",
                                p.device_name, p.addr, p.transport, p.codec, p.frame_ms
                            );
                        }
                    }
                }
                EngineEvent::Error(e) => eprintln!("Error: {e}"),
                _ => {}
            }
        }
    });

    tokio::signal::ctrl_c().await?;
    log_task.abort();
    engine.stop();
    println!("SoundDrop stopped.");
    Ok(())
}
