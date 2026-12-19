use super::{Button, Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0xC08B,
    name: "G502 HERO",
    kind: Kind::Mouse,
    buttons: &[
        Button { number: 6, label: "G6" },
        Button { number: 7, label: "G7" },
        Button { number: 8, label: "G8" },
        Button { number: 9, label: "G9" },
        Button { number: 10, label: "Molette à droite" },
        Button { number: 11, label: "Molette à gauche" },
    ],
    lights: &[
        Zone { key: "souris_dpi", label: "Souris : DPI", default: "cycle 8000", id: 0, parts: &[] },
        Zone { key: "souris_logo", label: "Souris : logo", default: "cycle 8000", id: 1, parts: &[] },
    ],
    custom: None,
};
