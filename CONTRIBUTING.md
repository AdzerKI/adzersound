# Development

English | [Русский](CONTRIBUTING.ru.md)

## Building

Debian or Ubuntu, [rustup](https://rustup.rs):

```sh
sudo apt install gcc-mingw-w64 g++ scons zlib1g-dev bzip2 curl jq unzip
scripts/build.sh
```

The last line of the output is the path to the installer.

## Equipment

After a break the sound resumes by itself only on brands with an adapter. An adapter is an implementation of `Adapter` in [`src/receivers`](src/receivers/mod.rs) and a line in `ADAPTERS`, see [`denon`](src/receivers/denon/mod.rs).

- `makers`: the manufacturer names, required
- `section`, `usual`: the section of the brand in `AdzerSound.toml` and its defaults from `parameters.toml` next to the adapter, required
- `on_network`: the power is on and the network input is selected
- `sounding`: there is a signal at the input
- `head`: the WAV of the brand, with the MIME type, length and header; "Auto" takes only it, and without it FLAC if the equipment names it, or the common WAV if it does not or refused FLAC
- `reserve`: the delay for a quality not measured yet

Defaults of a brand:

- `delay`: the starting delay by bit depth; a quality without it is cut to the smallest delay the receiver ever started it with plus `rise`, as the brand loses the sound below that
- `settle`: the time from the start or a break to the cut; without it the stream opens with silence sent at once, and the sound follows with this delay from the start
- `rise`: what a repeated break adds to the delay, by bit depth

The names, units and limits of the parameters are `LIMITS` in [`src/parameters.rs`](src/parameters.rs).

## Languages

A set of strings in `LANGUAGES` in [`src/text.rs`](src/text.rs).

## Releases

Set the version in `Cargo.toml`, run `cargo update --workspace`, commit and push a `v` tag with the same version. GitHub Actions builds and publishes the installer.
