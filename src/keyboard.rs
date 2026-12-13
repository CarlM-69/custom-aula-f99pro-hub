use std::fmt;
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{DeviceInfo, HidApi, HidDevice, HidResult};

#[cfg(any(windows, test))]
use crate::lighting::{Frame, LED_COUNT, Rgb};

const WIRED_REPORT_LEN: usize = 520;
const WIRELESS_REPORT_LEN: usize = 20;
const MODEL_F99_PRO: u8 = 0x58;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Wired,
    Receiver,
    ReceiverOnly,
    Absent,
}

impl fmt::Display for Connection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Wired => "AULA F99 Pro on wired USB",
            Self::Receiver => "AULA F99 Pro on 2.4 GHz",
            Self::ReceiverOnly => "2.4 GHz receiver present, waiting for the keyboard",
            Self::Absent => "Waiting for the AULA F99 Pro",
        })
    }
}

pub fn find(api: &HidApi) -> (Connection, Option<HidDevice>) {
    for device in api.device_list().filter(|device| is_wired(device)) {
        if let Ok(handle) = device.open_device(api)
            && wired_identity(&handle)
        {
            return (Connection::Wired, Some(handle));
        }
    }

    let mut connection = Connection::Absent;
    for device in api.device_list().filter(|device| is_receiver(device)) {
        connection = Connection::ReceiverOnly;
        if let Ok(handle) = device.open_device(api)
            && wireless_identity(&handle)
        {
            return (Connection::Receiver, Some(handle));
        }
    }

    (connection, None)
}

fn signatures(device: &DeviceInfo) -> (u16, u16, u16, u16) {
    (
        device.vendor_id(),
        device.product_id(),
        device.usage_page(),
        device.usage(),
    )
}

fn is_wired(device: &DeviceInfo) -> bool {
    signatures(device) == (0x258A, 0x010C, 0xFF00, 0x0001)
}

fn is_receiver(device: &DeviceInfo) -> bool {
    signatures(device) == (0x3554, 0xFA09, 0xFF02, 0x0002)
}

fn wired_report(command: u8, parameter: u8, len: u16) -> [u8; WIRED_REPORT_LEN] {
    let mut report = [0; WIRED_REPORT_LEN];
    let [len_lo, len_hi] = len.to_le_bytes();
    report[..8].copy_from_slice(&[0x06, command, parameter, 0, 1, 0, len_lo, len_hi]);
    report
}

fn wired_identity(device: &HidDevice) -> bool {
    let mut response = [0; WIRED_REPORT_LEN];
    for _ in 0..2 {
        if device
            .send_feature_report(&wired_report(0x82, 1, 6))
            .is_err()
        {
            break;
        }
        thread::sleep(Duration::from_millis(50));
        response[0] = 0x06;
        if let Ok(size) = device.get_feature_report(&mut response)
            && size >= 14
            && response[..2] == [0x06, 0x82]
            && response[13] == MODEL_F99_PRO
        {
            return true;
        }
    }
    false
}

fn wireless_identity(device: &HidDevice) -> bool {
    let mut request = [0; WIRELESS_REPORT_LEN];
    request[..3].copy_from_slice(&[0x13, 0x05, 1]);
    request[19] = checksum(&request[..19]);
    if device.write(&request).is_err() {
        return false;
    }

    let mut response = [0; WIRELESS_REPORT_LEN];
    let deadline = Instant::now() + Duration::from_millis(400);
    while Instant::now() < deadline {
        match device.read_timeout(&mut response, 40) {
            Ok(WIRELESS_REPORT_LEN) if valid_receiver_identity(&response) => return true,
            Ok(_) => (),
            Err(_) => break,
        }
    }
    false
}

fn valid_receiver_identity(report: &[u8; WIRELESS_REPORT_LEN]) -> bool {
    report[..4] == [0x13, 0x05, 1, 0]
        && (6..=14).contains(&(report[4] & 0x0F))
        && report[10] == MODEL_F99_PRO
        && report[19] == checksum(&report[..19])
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().copied().fold(0_u8, u8::wrapping_add)
}

#[cfg(windows)]
pub fn wired_present(api: &HidApi) -> bool {
    api.device_list().any(is_wired)
}

// The 2.4 GHz receiver uses 20-byte output reports with report ID 0x13.
// After a one-time switch to custom mode it accepts live per-key RGB frames.
#[cfg(any(windows, test))]
const WIRELESS_CONFIG_FRAGMENTS: usize = 10;
#[cfg(any(windows, test))]
const PER_KEY_EFFECT: u8 = 21;

#[cfg(any(windows, test))]
const WIRELESS_CONFIG_TEMPLATE: [[u8; 15]; WIRELESS_CONFIG_FRAGMENTS] = [
    [
        0x0E, 0x00, 0x03, 0x03, 0x01, 0x00, 0x00, 0x04, 0x04, 0x07, 0x00, 0x00, 0x20, 0x03, 0x00,
    ],
    [
        0x0E, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0xFF, 0x0A, 0x00, 0x00, 0x00,
    ],
    [
        0x0E, 0x01, 0x00, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ],
    [
        0x0E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ],
    [
        0x0E, 0xFF, 0xFF, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
    ],
    [
        0x0E, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
    ],
    [
        0x0E, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x37, 0x04, 0x37, 0x04, 0x37, 0x04, 0x37,
    ],
    [
        0x0E, 0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44,
    ],
    [
        0x0E, 0x07, 0x44, 0x07, 0x44, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04,
    ],
    [
        0x02, 0x5A, 0xA5, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ],
];

#[cfg(any(windows, test))]
fn wireless_frame(
    command: u8,
    sub_command: u8,
    sequence: u8,
    payload: &[u8],
) -> [u8; WIRELESS_REPORT_LEN] {
    let mut frame = [0; WIRELESS_REPORT_LEN];
    frame[..4].copy_from_slice(&[0x13, command, sub_command, sequence]);
    let length = payload.len().min(15);
    frame[4..4 + length].copy_from_slice(&payload[..length]);
    frame[WIRELESS_REPORT_LEN - 1] = checksum(&frame[..WIRELESS_REPORT_LEN - 1]);
    frame
}

#[cfg(any(windows, test))]
fn wireless_config_frames(
    read: [Option<[u8; WIRELESS_REPORT_LEN]>; WIRELESS_CONFIG_FRAGMENTS],
) -> [[u8; WIRELESS_REPORT_LEN]; WIRELESS_CONFIG_FRAGMENTS] {
    // If any fragment is missing, use the known good factory page instead of
    // writing a mixed config.
    let complete = read.iter().all(Option::is_some);
    std::array::from_fn(|sequence| {
        let mut frame = if complete {
            read[sequence].expect("complete config")
        } else {
            wireless_frame(
                0x04,
                0x0A,
                sequence as u8,
                &WIRELESS_CONFIG_TEMPLATE[sequence],
            )
        };
        frame[1] = 0x04;
        frame[2] = 0x0A;
        frame[3] = sequence as u8;
        if sequence == 0 {
            frame[8] = 0x01;
            frame[14] = 0x00;
            frame[15] = PER_KEY_EFFECT;
            frame[17] = 0x01;
        }
        frame[WIRELESS_REPORT_LEN - 1] = checksum(&frame[..WIRELESS_REPORT_LEN - 1]);
        frame
    })
}

#[cfg(any(windows, test))]
fn wireless_per_key_frames(colors: &Frame) -> [[u8; WIRELESS_REPORT_LEN]; 28] {
    std::array::from_fn(|index| {
        if index == 27 {
            return wireless_frame(0x02, 0x1C, 27, &[0x06, 0x00, 0x00, 0x5A, 0xA5]);
        }
        let plane = index / 9;
        let block = index % 9;
        let mut payload = [0; 15];
        payload[0] = 0x0E;
        for (offset, color) in colors[block * 14..(block + 1) * 14].iter().enumerate() {
            payload[1 + offset] = match plane {
                0 => color.0,
                1 => color.1,
                _ => color.2,
            };
        }
        wireless_frame(0x02, 0x1C, index as u8, &payload)
    })
}

#[cfg(windows)]
pub struct WirelessSender {
    armed: bool,
}

#[cfg(windows)]
impl WirelessSender {
    pub fn new() -> Self {
        Self { armed: false }
    }

    pub fn reset(&mut self) {
        self.armed = false;
    }

    pub fn send(&mut self, device: &HidDevice, colors: &Frame) -> HidResult<()> {
        if !self.armed {
            arm_per_key(device)?;
            self.armed = true;
        }
        for frame in wireless_per_key_frames(colors) {
            device.write(&frame)?;
        }
        Ok(())
    }
}

#[cfg(windows)]
fn arm_per_key(device: &HidDevice) -> HidResult<()> {
    drain_wireless(device);
    device.write(&wireless_frame(0x44, 0x01, 0, &[]))?;

    let mut fragments = [None; WIRELESS_CONFIG_FRAGMENTS];
    let deadline = Instant::now() + Duration::from_millis(1200);
    while fragments.iter().any(Option::is_none) && Instant::now() < deadline {
        let mut response = [0; WIRELESS_REPORT_LEN];
        let Ok(size) = device.read_timeout(&mut response, 40) else {
            break;
        };
        if size != WIRELESS_REPORT_LEN
            || response[0] != 0x13
            || response[1] != 0x44
            || response[2] != 0x0A
            || response[WIRELESS_REPORT_LEN - 1] != checksum(&response[..WIRELESS_REPORT_LEN - 1])
        {
            continue;
        }
        let sequence = response[3] as usize;
        if sequence < WIRELESS_CONFIG_FRAGMENTS {
            fragments[sequence] = Some(response);
        }
    }

    for frame in wireless_config_frames(fragments) {
        device.write(&frame)?;
        await_wireless_echo(device, 0x04);
    }
    device.write(&wireless_frame(0x0A, 0x01, 0, &[0x04, 0x07]))?;
    await_wireless_echo(device, 0x0A);
    Ok(())
}

#[cfg(windows)]
fn drain_wireless(device: &HidDevice) {
    let mut response = [0; WIRELESS_REPORT_LEN];
    while device
        .read_timeout(&mut response, 1)
        .is_ok_and(|size| size > 0)
    {}
}

#[cfg(windows)]
fn await_wireless_echo(device: &HidDevice, command: u8) {
    let mut response = [0; WIRELESS_REPORT_LEN];
    let deadline = Instant::now() + Duration::from_millis(150);
    while Instant::now() < deadline {
        match device.read_timeout(&mut response, 20) {
            Ok(0) => continue,
            Ok(_) if response[0] == 0x13 && response[1] == command => return,
            Ok(_) => continue,
            Err(_) => return,
        }
    }
}

#[cfg(any(windows, test))]
fn direct_report(frame: &Frame) -> [u8; WIRED_REPORT_LEN] {
    // SinoWealth direct streaming frames use interleaved RGB.
    let mut report = wired_report(0x08, 0, (LED_COUNT * 3) as u16);
    for (pixel, &Rgb(r, g, b)) in report[8..8 + LED_COUNT * 3]
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(frame)
    {
        pixel.copy_from_slice(&[r, g, b]);
    }
    report
}

#[cfg(windows)]
pub fn display(device: &HidDevice, frame: &Frame) -> HidResult<()> {
    device.send_feature_report(&direct_report(frame))
}

pub fn detect() -> HidResult<()> {
    let api = HidApi::new()?;
    let (connection, _) = find(&api);
    println!("{connection}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_packet_contains_interleaved_colors_without_a_save_command() {
        let mut frame = [Rgb::BLACK; LED_COUNT];
        frame[0] = Rgb(1, 2, 3);
        frame[125] = Rgb(4, 5, 6);
        let report = direct_report(&frame);
        assert_eq!(report[..11], [6, 8, 0, 0, 1, 0, 0x7A, 1, 1, 2, 3]);
        assert_eq!(report[383..386], [4, 5, 6]);
        assert!(report[386..].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn receiver_identity_checks_model_and_checksum() {
        let mut response = [0; 20];
        response[..11].copy_from_slice(&[0x13, 5, 1, 0, 0x16, 3, 0, 0, 0, 1, 0x58]);
        response[19] = checksum(&response[..19]);
        assert!(valid_receiver_identity(&response));
        response[10] = 0x59;
        response[19] = checksum(&response[..19]);
        assert!(!valid_receiver_identity(&response));
        response[10] = 0x58;
        assert!(!valid_receiver_identity(&response));
    }

    #[test]
    fn wireless_per_key_frames_use_planes_and_checksums() {
        let mut colors = [Rgb::BLACK; LED_COUNT];
        colors[0] = Rgb(1, 2, 3);
        colors[125] = Rgb(4, 5, 6);
        let frames = wireless_per_key_frames(&colors);
        assert_eq!(frames.len(), 28);
        assert_eq!(frames[0][..6], [0x13, 0x02, 0x1C, 0, 0x0E, 1]);
        assert_eq!(frames[8][18], 4);
        assert_eq!(frames[9][5], 2);
        assert_eq!(frames[26][18], 6);
        assert_eq!(
            frames[27][..9],
            [0x13, 0x02, 0x1C, 27, 0x06, 0, 0, 0x5A, 0xA5]
        );
        for frame in &frames {
            assert_eq!(frame[19], checksum(&frame[..19]));
        }
    }

    #[test]
    fn wireless_config_uses_effect_21_and_custom_colors() {
        let frames = wireless_config_frames([None; WIRELESS_CONFIG_FRAGMENTS]);
        assert_eq!(frames.len(), 10);
        assert_eq!(frames[0][1], 0x04);
        assert_eq!(frames[0][2], 0x0A);
        assert_eq!(frames[0][8], 0x01);
        assert_eq!(frames[0][14], 0x00);
        assert_eq!(frames[0][15], 21);
        assert_eq!(frames[0][17], 0x01);
        assert_eq!(frames[3][4], 0x0E);
        assert_eq!(frames[3][5], 0x00);
        for (sequence, frame) in frames.iter().enumerate() {
            assert_eq!(frame[3] as usize, sequence);
            assert_eq!(frame[19], checksum(&frame[..19]));
        }
    }
}
