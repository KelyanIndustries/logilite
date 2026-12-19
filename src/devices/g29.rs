//! Le G29 ne parle pas HID++ : il reçoit des rapports bruts.
use super::{Kind, Model};
use crate::{config::Config, hid};
use std::io;

pub const MODEL: Model = Model {
    pid: 0xC24F,
    name: "G29",
    kind: Kind::Wheel,
    buttons: &[],
    lights: &[],
    custom: Some(apply),
};

/// Angle de rotation du volant.
fn apply(c: &Config) -> io::Result<bool> {
    let [l, h] = c.wheel.to_le_bytes();
    hid::write_raw(MODEL.pid, &[0, 0xF8, 0x81, l, h, 0, 0, 0])
}
