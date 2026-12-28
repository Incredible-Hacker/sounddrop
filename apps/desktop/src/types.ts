export type Codec = "opus" | "pcm16";
export type TransportMode = "udp" | "usb_tcp";
export type StreamDirection = "pc_to_phone" | "phone_to_pc" | "bidirectional";
export type DeviceKind = "output_monitor" | "virtual_sink" | "input_mic";

export interface EngineConfig {
  control_port: number;
  media_udp_port: number;
  usb_media_tcp_port: number;
  device_id: string | null;
  codec: Codec;
  frame_ms: number;
  bitrate_kbps: number;
  enable_virtual_mic: boolean;
  enable_mdns: boolean;
}

export interface PairingInfo {
  host_name: string;
  ip: string;
  control_port: number;
  fingerprint: string;
  pin: string;
  uri: string;
  usb_tether_ip?: string | null;
  usb_tether_uri?: string | null;
}

export interface UsbTetherInterface {
  interface: string;
  ip: string;
  driver: string;
  firewall_allowed: boolean;
  firewall_command: string | null;
}

export interface PeerInfo {
  session_id: number;
  device_name: string;
  os: string;
  addr: string;
  transport: TransportMode;
  codec: Codec;
  frame_ms: number;
  direction: StreamDirection;
  rtt_ms: number;
  jitter_ms: number;
  packet_loss_pct: number;
  buffer_ms: number;
  underruns: number;
}

export interface AdbDevice {
  serial: string;
  state: string;
  model: string;
  product: string;
  tunnel_active: boolean;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  description: string;
  kind: DeviceKind;
  is_default: boolean;
  sample_rate: number;
  channels: number;
  warning: string | null;
}

export interface AudioLevels {
  left_rms_db: number;
  right_rms_db: number;
  left_peak_db: number;
  right_peak_db: number;
  clipping: boolean;
  spectrum?: number[];
  waveform?: number[];
}

export interface TelemetrySnapshot {
  active_peers: number;
  rtt_ms: number;
  jitter_ms: number;
  packet_loss_pct: number;
  buffer_ms: number;
  bitrate_kbps: number;
  packets_sent: number;
  bytes_sent: number;
  underruns: number;
}

export interface EngineStatus {
  running: boolean;
  config: EngineConfig;
  pairing: PairingInfo;
  peers: PeerInfo[];
  adb_devices: AdbDevice[];
  usb_tether_interfaces?: UsbTetherInterface[];
  virtual_speaker_active: boolean;
  virtual_mic_active: boolean;
  muted: boolean;
  volume: number;
  opus_supported: boolean;
}

export interface DoctorCheck {
  name: string;
  status: "ok" | "warn" | "error";
  detail: string;
  hint: string | null;
}

export interface DoctorReport {
  checks: DoctorCheck[];
  local_ips: string[];
  firewall_commands: string[];
  overall_ok: boolean;
}
