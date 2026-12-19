use super::{Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0xC336,
    name: "G213",
    kind: Kind::Keyboard,
    buttons: &[],
    // La zone 0 couvre tout le clavier ; 1 à 5 vont de gauche à droite.
    lights: &[Zone { key: "clavier", label: "Clavier", default: "00dcff", id: 0, parts: &[1, 2, 3, 4, 5] }],
    custom: None,
};
