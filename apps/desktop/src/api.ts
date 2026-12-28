import { invoke } from "@tauri-apps/api/core";
import type {
  AdbDevice,
  AudioDeviceInfo,
  DoctorReport,
  EngineConfig,
  EngineStatus,
  PairingInfo,
  UsbTetherInterface,
} from "./types";

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function getStatus(): Promise<EngineStatus> {
  if (!isTauri()) {
    return {
      running: false,
      config: {
        control_port: 59420,
        media_udp_port: 59421,
        usb_media_tcp_port: 59422,
        device_id: null,
        codec: "opus",
        frame_ms: 10,
        bitrate_kbps: 192,
        enable_virtual_mic: false,
        enable_mdns: true,
      },
      pairing: {
        host_name: "cachyos-desktop",
        ip: "192.168.1.10",
        control_port: 59420,
        fingerprint: "a1b2c3d4e5f6",
        pin: "482910",
        uri: "sounddrop://pair?v=1&name=cachyos-desktop&ip=192.168.1.10&port=59420&fp=a1b2c3d4e5f6&pin=482910",
      },
      peers: [],
      adb_devices: [],
      usb_tether_interfaces: [],
      virtual_speaker_active: false,
      virtual_mic_active: false,
      muted: false,
      volume: 1.0,
      opus_supported: true,
    };
  }
  return invoke<EngineStatus>("get_status");
}

export const listAudioDevices = (): Promise<AudioDeviceInfo[]> =>
  isTauri() ? invoke("list_audio_devices") : Promise.resolve([]);

export const startServer = (): Promise<EngineStatus> => invoke("start_server");
export const stopServer = (): Promise<EngineStatus> => invoke("stop_server");
export const selectDevice = (deviceId: string | null): Promise<EngineStatus> =>
  invoke("select_device", { deviceId });
export const updateStreamConfig = (config: EngineConfig): Promise<EngineStatus> =>
  invoke("update_stream_config", { config });
export const setVolume = (volume: number): Promise<void> => invoke("set_volume", { volume });
export const setMute = (mute: boolean): Promise<void> => invoke("set_mute", { mute });
export const toggleVirtualSpeaker = (): Promise<string> => invoke("toggle_virtual_speaker");
export const toggleVirtualMic = (): Promise<string> => invoke("toggle_virtual_mic");
export const listAdbDevices = (): Promise<AdbDevice[]> => invoke("list_adb_devices");
export const listUsbTetherInterfaces = (): Promise<UsbTetherInterface[]> =>
  isTauri() ? invoke("list_usb_tether_interfaces") : Promise.resolve([]);
export const setupAdbUsb = (serial?: string): Promise<string[]> =>
  invoke("setup_adb_usb", { serial: serial ?? null });
export const getPairingInfo = (): Promise<PairingInfo> => invoke("get_pairing_info");
export const regeneratePin = (): Promise<PairingInfo> => invoke("regenerate_pin");
export const runDoctor = (): Promise<DoctorReport> => invoke("run_doctor");
export const hasTauriRuntime = isTauri;
