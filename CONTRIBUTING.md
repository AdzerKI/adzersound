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

- `serves`: the brand by the manufacturer name in lower case, required
- `on_network`: the power is on and the network input is selected
- `sounding`: there is a signal at the input
- `head`: the MIME type, length and header of the stream
- `reserve`: the delay for a quality not measured yet
- `least`: the smallest delay of the stream, `None` if the brand loses the sound after a cut
- `early`: the time from the start or a break to the cut to `least`; with `None` the stream opens with silence sent at once, and the sound follows with this delay from the start
- `rise`: what a repeated break adds to the delay

## Languages

A set of strings in `LANGUAGES` in [`src/text.rs`](src/text.rs).

## Releases

Set the version in `Cargo.toml`, run `cargo update --workspace`, commit and push a `v` tag with the same version. GitHub Actions builds and publishes the installer.
