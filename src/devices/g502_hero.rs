use super::{Button, Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0xC08B,
    name: "G502 HERO",
    kind: Kind::Mouse,
    buttons: &[
        Button { number: 6, label: ("G6", "G6") },
        Button { number: 7, label: ("G7", "G7") },
        Button { number: 8, label: ("G8", "G8") },
        Button { number: 9, label: ("G9", "G9") },
        Button { number: 10, label: ("Wheel tilt right", "Molette à droite") },
        Button { number: 11, label: ("Wheel tilt left", "Molette à gauche") },
    ],
    lights: &[
        Zone { key: "mouse_dpi", label: ("Mouse: DPI", "Souris : DPI"), default: "cycle 8000", id: 0, parts: &[] },
        Zone { key: "mouse_logo", label: ("Mouse: logo", "Souris : logo"), default: "cycle 8000", id: 1, parts: &[] },
    ],
    custom: None,
};
