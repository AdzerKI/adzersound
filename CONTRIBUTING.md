# Contributing

English | [Русский](CONTRIBUTING.ru.md)

New receivers, languages and fixes are welcome. Fork the repository, make your change in a branch and open a pull request. If the change is about sound, say which receiver you tried it on.

## Building

The program is built on Linux. You need [rustup](https://rustup.rs) and these Debian or Ubuntu packages: `gcc-mingw-w64`, `g++`, `scons`, `zlib1g-dev`, `bzip2`, `curl`, `jq` and `unzip`.

```sh
scripts/build.sh
```

The script checks the code, runs the tests and prints the path to the installer, `AdzerSound-Setup.exe`. It downloads NSIS and VB-CABLE itself. Run the installer on Windows to try your build: it replaces the installed program and keeps the settings.

## Adding a receiver

Any UPnP receiver plays when you choose it in the menu. But without code for its brand, the program doesn't know whether the receiver is busy with a TV or a game console, so it won't take it again by itself after a break.

Suppose Acme receivers report their state at `http://<address>/status`. Create a folder named `acme` in [`src/receivers`](src/receivers) with this `mod.rs`:

```rust
use super::Adapter;
use crate::Result;
use crate::upnp::PATIENCE;
use std::net::IpAddr;

pub struct Acme;

impl Adapter for Acme {
    fn serves(&self, maker: &str) -> bool {
        maker.contains("acme")
    }

    fn on_network(&self, address: IpAddr) -> Result<bool> {
        let request = ureq::get(format!("http://{address}/status"));
        let request = request.config().timeout_global(Some(PATIENCE)).build();
        let status = request.call()?.body_mut().read_to_string()?;
        Ok(status.contains("power=on") && status.contains("input=network"))
    }
}
```

Then add it to the list in [`src/receivers/mod.rs`](src/receivers/mod.rs):

```rust
mod acme;
mod denon;

const ADAPTERS: [&dyn Adapter; 2] = [&acme::Acme, &denon::Denon];
```

Only `serves` is required:

| Method | What it answers |
|---|---|
| `serves` | Is this the brand? The name of the manufacturer comes in lower case |
| `on_network` | Is the receiver on, with its network input selected? |
| `sounding` | Is there a signal at the input of the receiver? If music plays and there is none, the program adds to the delay or starts the stream again |
| `head` | In what form does it get the sound: the MIME type, the length and the file header. RF64 by default |
| `reserve` | What delay does a quality need if it hasn't been measured yet? |

A complete example is [`denon`](src/receivers/denon/mod.rs).

## Adding a language

Copy one of the sets in [`src/text.rs`](src/text.rs), translate it and add it to `LANGUAGES`:

```rust
pub static LANGUAGES: [Text; 3] = [
    // English and Russian
    Text {
        code: "de",
        name: "Deutsch",
        point: ",",
        // the other lines
    },
];
```

If a line is missing, the program won't build.

## Making your own version

| To change | Look in |
|---|---|
| the menu | `src/tray.rs` |
| the colors of the icon | `src/palette.rs`, their names are in `src/text.rs` |
| the picture of the icon | `build.rs` |
| the list of qualities | `src/format.rs` |
| how the delay is chosen | `src/lag.rs` |
| the installer | `installer/setup.nsi` |

For example, to add a pink icon, add this line to `COLOURS` in `src/palette.rs`, the first shade for a dark taskbar and the second for a light one:

```rust
("pink", ["#ff5fa2", "#d6246e"]),
```

Change the length of the list from 7 to 8 and add the name of the color to `colours` in every language.

If you enable GitHub Actions in your fork, they build the installer and test it on Windows after every push. To publish a release, set the version in `Cargo.toml`, run `cargo update --workspace`, commit and push a tag with the same version:

```sh
git tag v0.2.0
git push origin v0.2.0
```

The [MIT license](LICENSE) allows all of this as long as you keep its text. VB-CABLE has its own terms, see [vb-cable.com](https://vb-cable.com).
