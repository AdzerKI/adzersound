# AdzerSound

[![CI](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml/badge.svg)](https://github.com/AdzerKI/adzersound/actions/workflows/ci.yml)

English | [Русский](README.ru.md)

AdzerSound plays all the sound of a Windows computer on a network receiver: the browser, the player, videos and games. The sound goes over the home network without lossy compression, at up to 24 bit 192 kHz. On a wired Denon AVR-X1800H the delay is 0.6 seconds.

The program is an icon next to the Windows clock. Its menu has everything:

- the outputs of the computer and the receivers found on the network;
- the quality, from 8 bit 44.1 kHz to 24 bit 192 kHz;
- resetting the delay, in case it has become too long;
- the name the receiver shows on its display;
- the color of the icon while the sound plays on the receiver, otherwise it is gray;
- whether to connect to the receiver on start;
- the language, English or Russian.

The volume keys of Windows change the volume of the receiver.

## Requirements

- 64-bit Windows 11
- [VB-CABLE](https://vb-cable.com), a virtual sound device by VB-Audio. It is donationware: if you find it useful, pay the author what you think is right
- a receiver that supports UPnP (DLNA)

So far the program has been tested with one receiver, a Denon AVR-X1800H. If yours is different, tell us in an [issue](https://github.com/AdzerKI/adzersound/issues) how it went.

## Getting started

1. Download [`AdzerSound-Setup.exe`](https://github.com/AdzerKI/adzersound/releases/latest/download/AdzerSound-Setup.exe) and run it. If the computer doesn't have VB-CABLE, it will be installed too.
2. Click the sound wave icon next to the clock and choose the receiver.

The installer has no digital signature, so Windows may stop it. Click "More info", then "Run anyway".

To bring the sound back to the computer, choose its speakers in the same menu.

To update the program, run the new installer: your settings stay. To remove it, open the list of installed apps in Windows Settings. If the installer added VB-CABLE, it will be removed too.

## How it works

Windows plays into VB-CABLE, and the program records what comes there. It then starts a small web server and tells the receiver over UPnP to play a link to an endless WAV file.

About once a second the program asks the receiver how much it has played. The difference between that and what was sent is the delay. The clocks of the computer and the receiver never run at exactly the same speed, so the program finds out how far apart they are and corrects the speed of the sound, by no more than 0.1%.

A receiver gathers a small reserve of sound before it starts to play, and the program remembers this reserve. Right after power-on it can be several times larger than usual. The program then starts the stream once more, and the delay is back to normal.

If the sound breaks twice within 10 minutes, the reserve is too small. This happens over Wi-Fi when the connection stalls for a moment. The program adds 0.1 seconds and repeats this until the breaks stop. It remembers the reserve for each quality, separately for the cable and for Wi-Fi.

A receiver may take complete silence for a lost signal. In pauses, 16 and 24 bit streams therefore carry a very quiet 10 Hz tone, which people can't hear. There is no tone under the music.

## Adding a receiver

Everything common to UPnP receivers is in the core. What is special about a brand is in its own folder in `src/receivers`, see [`denon`](src/receivers/denon/mod.rs) for an example.

A receiver without a folder also plays when you choose it in the menu. But the program doesn't know whether it is busy with a TV or a game console, so it won't take the receiver again by itself after a break.

To add a brand:

1. Create `src/receivers/<brand>/mod.rs` with a type that implements the `Adapter` trait from [`src/receivers/mod.rs`](src/receivers/mod.rs).
2. Add `mod <brand>;` and the type to the `ADAPTERS` list in `src/receivers/mod.rs`.

| Method | What it answers |
|---|---|
| `serves` | Is this the brand? The name of the manufacturer comes in lower case |
| `on_network` | Is the receiver on, with its network input selected? |
| `sounding` | Is there a signal at the input of the receiver? If music plays and there is none, the program starts the stream again |
| `head` | In what form does it get the sound: the MIME type, the length and the file header. RF64 by default |
| `reserve` | What delay does a quality need if it hasn't been measured yet? |

Only `serves` is required.

## Adding a language

Copy one of the sets in [`src/text.rs`](src/text.rs), translate it and add it to the `LANGUAGES` list. If a line is missing, the program won't build.

## Building

The program is built on Linux. You need [rustup](https://rustup.rs) and these Debian or Ubuntu packages: `gcc-mingw-w64`, `g++`, `scons`, `zlib1g-dev`, `bzip2`, `curl`, `jq` and `unzip`.

```sh
scripts/build.sh
```

The script checks the code, runs the tests and prints the path to the installer, `AdzerSound-Setup.exe`. It downloads NSIS and VB-CABLE itself.

## Finding where the sound breaks

This command listens to VB-CABLE for a minute and writes down gaps, silence and the spectrum. If there are no gaps in the report, the sound breaks on the way to the receiver.

```powershell
Start-Process .\AdzerSound.exe 'listen', 60 -RedirectStandardOutput report.txt -Wait
```

## License

[MIT](LICENSE). VB-CABLE is a separate product of VB-Audio with its own terms.
