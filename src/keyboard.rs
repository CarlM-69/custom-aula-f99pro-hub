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
            return (Connection::Receiver, None);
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
}
