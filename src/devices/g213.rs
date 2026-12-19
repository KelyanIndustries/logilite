use super::{Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0xC336,
    name: "G213",
    kind: Kind::Keyboard,
    buttons: &[],
    // Zone 0 covers the whole keyboard; 1 to 5 go from left to right.
    lights: &[Zone { key: "keyboard", label: ("Keyboard", "Clavier"), default: "00dcff", id: 0, parts: &[1, 2, 3, 4, 5] }],
    custom: None,
};
