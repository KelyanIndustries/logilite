# Adding a device (no coding skills needed)

[Version française](AJOUTER_UN_APPAREIL.md)

In logilite, **one device = one small file** in `src/devices/`. For a mouse or keyboard similar to the supported ones, you only need to describe the device: the code that talks to it already exists. An AI can write that file for you, as long as you give it your hardware diagnostic and test the result yourself.

## Is my device compatible?

Connect it **over USB, with a cable**, and run the diagnostic (step 2).

| The diagnostic says | Difficulty |
|---|---|
| `HID++ 2.0: yes`, with features 2201, 8110 or 8070 marked "used by logilite" | Easy: one description file |
| `HID++ 2.0: yes`, but 2202, 8061, 8071, 8080 or 8081 instead | Medium: the code for that feature must be written too |
| `HID++ 2.0: no` | Hard: you need to know the device protocol, as for the G29 |
| Nothing, or only a wireless receiver | Not possible yet: logilite supports neither receivers nor Bluetooth |

`046D:C232` is not a real device: it is G HUB's virtual keyboard.

## Steps

### 1. Get the project

1. Install [Git](https://git-scm.com) and [Rust](https://rustup.rs). If Rust asks for the Visual Studio "Build Tools", accept.
2. On GitHub, click **Fork** at the top of the project page.
3. In a terminal, with your own user name:

```
git clone https://github.com/YOUR-NAME/logilite
cd logilite
git switch -c my-device
```

### 2. Run the diagnostic

Quit G HUB and logilite, then:

```
cargo run -- --diagnostic
```

This command only reads, and the report contains no serial number.

For a mouse, also find the number of each button. Press the buttons one by one and write down which number is which:

```
cargo run -- --buttons
```

### 3. Give the prompt to the AI

The easiest way is an AI that can open the project folder (Claude Code, Cursor, Copilot…). With an AI in the browser, also attach `src/devices/mod.rs`, `src/devices/g502_hero.rs`, `src/devices/g213.rs` and this guide.

Copy this prompt and fill in the three parts in brackets:

````text
You are going to add support for a Logitech device to logilite, a lightweight
G HUB replacement for Windows, written in Rust with no dependencies.

MY DEVICE: [exact name, for example: G203 Lightsync mouse, over USB]

DIAGNOSTIC:
[paste the output of: cargo run -- --diagnostic]

BUTTONS (mice only):
[for example: 6 = DPI button behind the wheel]

Start by reading docs/ADDING_A_DEVICE.md, src/devices/mod.rs, and the files
g502_hero.rs and g213.rs in the same folder.

Before writing code, tell me in a few simple sentences what will work, what
will not, and whether a description is enough or new code is needed.

Rules:
1. Create a single file src/devices/<model>.rs, then add the "mod" line to
   mod.rs and the entry at the END of MODELS.
2. Only use the diagnostic and my answers. Never make up an ID, a button
   number, a zone or a command. If something is missing, ask me.
3. Only declare what the diagnostic confirms: "buttons" only with feature
   8110, "lights" only with feature 8070.
4. If an unsupported feature is needed, name the documentation you rely on. Do
   not copy GPL code (Solaar, Linux kernel): this project uses the MIT license.
   Only use the feature if the device reports it (d.has), so that other models
   are not affected.
5. NEVER write to the device's permanent memory (onboard profiles, persistence
   options) and never touch the firmware (features 00C0 to 00D0). Unplugging
   the device must undo everything.
6. Do not add dependencies or change other models. Write comments in English.
   Labels shown in the app are in English, then French.
7. Add the device to the table in README.md and README.fr.md.

At the end, run "cargo test" and fix everything until it passes. Do not tell me
that the device works: give me the exact list of things I must check by hand.
````

### 4. Test on the real device

`cargo test` checks the description, but only your hardware can tell whether it works. G HUB and logilite must be closed:

```
cargo test
cargo run
```

Open **Settings…** from the tray icon, then check:

- [ ] "Apply" shows `OK` for your device;
- [ ] clicks and the wheel still work normally;
- [ ] each configurable button does the right thing;
- [ ] the DPI really changes;
- [ ] each light zone is the right one, in every mode;
- [ ] after **Quit**, the device behaves as before.

Something wrong? Quit logilite, unplug the device and plug it back in, then paste the error to the AI.

### 5. Submit your device

```
git add .
git commit -m "Add the DEVICE-NAME"
git push -u origin my-device
```

Then open your fork on GitHub and click **Compare & pull request**. In the description, include the diagnostic, the list above with what you really tested, and the AI you used. Untested parts are fine, as long as you say so.

## How to describe a device

Example with a **fictional** mouse:

```rust
use super::{Button, Kind, Model, Zone};

pub const MODEL: Model = Model {
    pid: 0x1234,
    name: "G000",
    kind: Kind::Mouse,
    buttons: &[Button { number: 6, label: ("DPI button", "Bouton DPI") }],
    lights: &[Zone { key: "mouse_logo", label: ("Mouse: logo", "Souris : logo"), default: "cycle 8000", id: 0, parts: &[] }],
    custom: None,
};
```

| Field | Where to find the value |
|---|---|
| `pid` | In the diagnostic, after `046D:` |
| `kind` | `Mouse`, `Keyboard` or `Wheel` |
| `buttons` | Numbers printed by `--buttons`, 6 to 16. Buttons 1 to 5 keep their normal role |
| `label` | Text shown in the app: English, then French |
| `lights` → `id` | Zone number in the diagnostic, 4 zones at most |
| `lights` → `key` | Name in the settings file. Reuse an existing key if it fits (`keyboard`, `mouse_dpi`, `mouse_logo`), with the same `default` |
| `lights` → `parts` | The 5 zones of a keyboard like the G213, otherwise empty |
| `custom` | `None`, except for a device without HID++ 2.0 (see `g29.rs`) |

The settings window, the settings file and the tray icon adapt by themselves.

Current limit: if two known mice are connected, only one is handled. The same goes for keyboards and wheels.
