# Development

English | [Русский](CONTRIBUTING.ru.md)

## Building

Debian or Ubuntu, [rustup](https://rustup.rs):

```sh
sudo apt install gcc-mingw-w64 g++ scons zlib1g-dev bzip2 curl jq unzip
scripts/build.sh
```

The last line of the output is the path to the installer.

## Receivers

After a break the program takes a brand with its own adapter again by itself, any other when you choose it in the menu. An adapter is an implementation of `Adapter` in [`src/receivers`](src/receivers/mod.rs) and a line in `ADAPTERS`, see [`denon`](src/receivers/denon/mod.rs).

- `serves`: the brand by the manufacturer name in lower case, required
- `on_network`: the receiver is on, with its network input selected
- `sounding`: there is a signal at the input
- `head`: the MIME type, length and header of the stream
- `reserve`: the delay for a quality not measured yet

## Languages

A set of strings in `LANGUAGES` in [`src/text.rs`](src/text.rs).

## Releases

Set the version in `Cargo.toml`, run `cargo update --workspace`, commit and push a tag, `v` and the same version: GitHub Actions builds and publishes the installer.
