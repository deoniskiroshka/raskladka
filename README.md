<p align="center">
  <img src="docs/icon.png" width="128" alt="Raskladka icon">
</p>

<h1 align="center">Раскладка (Raskladka)</h1>

<p align="center">
  A menu-bar and tray app that fixes a word typed in the wrong keyboard layout and switches the layout for you.
</p>

You forget to switch layouts and type `ghbdtn` instead of «привет». Raskladka erases that word, types «привет», and turns on the Russian layout so the rest of the sentence comes out right. The other way works too: `руддщ` becomes hello.

Words that are already correct stay as they are. hello stays hello, and «привет» stays «привет».

On macOS there is no Dock icon. After launch, look for «Р» at the right of the menu bar. On Windows, look for the blue «Ра» icon in the notification area. The Windows port lives in [`windows/`](windows/).

## Features

- Fixes a word as soon as you finish it with Space, Enter, or punctuation.
- Switches the system keyboard to the layout the word should have been typed in.
- Menu-bar menu: on/off, undo the last fix, launch at login, open Accessibility settings, quit.
- Undo with one Backspace immediately after a fix. Pressing Space again does not rewrite that word.
- Conservative detection. Short words, links, email addresses, digits, code, and password fields are left alone.

## Examples

| Typed | Result |
| --- | --- |
| `ghbdtn` | привет |
| `ntcn` | тест |
| `руддщ` | hello |
| hello | hello |
| привет | привет |
| ok, и, a | unchanged |

## Install

### macOS

You need macOS 14 or later, on Apple Silicon or Intel. The keyboard should have a QWERTY English layout (ABC or U.S.) and a Russian ЙЦУКЕН layout (Russian or Russian — PC).

1. Download [Raskladka 0.1.0](https://github.com/deoniskiroshka/raskladka/releases/tag/v0.1.0). Apple Silicon: `Raskladka-0.1.0-macOS-arm64.zip`. Intel: `Raskladka-0.1.0-macOS-intel.zip`.
2. Unzip it and move `Раскладка.app` to the Applications folder.
3. The app is ad-hoc signed and not notarized, so macOS may block the first launch. Right-click the app and choose Open, or allow it in System Settings → Privacy & Security → Open Anyway.
4. Grant Accessibility. Without it, Raskladka cannot see the keyboard. If the system prompt does not appear, open the Raskladka menu and choose Open Accessibility Settings. After you turn access on, quit the app and open it again.
5. If words are still not corrected, also enable Input Monitoring in the same Privacy & Security section.

Launch at login is more reliable once the app is in Applications.

### Windows

You need Windows 10 or later, plus a QWERTY English layout and a Russian ЙЦУКЕН layout. Build and run the tray app from [`windows/`](windows/):

```powershell
cd windows
cargo build --release
.\target\release\Raskladka.exe
```

## Menu

Version 0.1.0 shows the menu in Russian. From top to bottom:

- **On** (Включена). Fixes are active while this is checked. Uncheck it to pause. The choice is remembered.
- **Undo last fix** (Отменить последнюю замену). Restores the word and switches the layout back. Backspace does the same if you press it immediately after the fix, before the next letter.
- **Launch at login** (Запускать при входе). Open Raskladka when you log in.
- **Accessibility**. Shows whether access is allowed, with a button that opens the right settings pane.
- **Quit** (Выйти).

## How it decides

A word is rewritten only when that is the confident reading.

One- and two-letter words are left alone. So are words with digits, links, email addresses, `some_identifier`, and CamelCase such as `helloWorld`. Command, Control, and Option shortcuts are ignored. A password field that macOS marks as secure input is skipped, and those keystrokes are not remembered.

Otherwise the word is looked up in the dictionary of the alphabet it is written in. A dictionary hit stays. If it is not a word there, the same keys are read in the other layout. Letter keys match between QWERTY and both Apple Russian layouts, including б, ю, х, ж, э, ъ, and ё. When that reading is a dictionary word, the text is replaced and the layout switches.

If the word is in neither dictionary, typical letter pairs are compared. Only a longer word changes, and only when the other language looks clearly more natural. A keyboard walk such as `asdfgh` is ignored. If a system spelling dictionary for that language is installed, it can veto a change. It does not add new fixes.

## Limitations

- Supported layouts are QWERTY (ABC, U.S., British) and ЙЦУКЕН. Russian phonetic, Dvorak, and Colemak are not supported, because the same keys mean different letters there.
- Punctuation on the number row differs between Russian and Russian — PC, so only letters are remapped.
- One- and two-letter words are never corrected.
- A rare word that starts or ends with б, ю, ё, ж, э, х, or ъ may be skipped. Everyday words that use those letters are in the dictionary and are corrected.
- A password is skipped only when the field enables secure input. Do not type a secret into an ordinary text field while Raskladka is on.
- Some terminals, games, and remote desktops ignore injected keystrokes. Ordinary text fields accept the correction.
- A mouse click or the arrow keys disable undo of the last fix, because the caret may no longer be just after that word.
- Switching layouts in the middle of a word is not interpreted. The word is judged whole when you finish it.

## Build from source

You need macOS 14 or later and Swift 6.1. Command Line Tools or Xcode both work. The default build is Apple Silicon and writes `build/Раскладка.app`:

```bash
xcode-select --install
git clone https://github.com/deoniskiroshka/raskladka.git
cd raskladka
scripts/make-app.sh
open "build/Раскладка.app"
```

An Intel build is separate and does not replace that app. On an Apple Silicon Mac with Xcode, cross-compile it with:

```bash
scripts/make-app.sh --arch x86_64
open "build/x86_64/Раскладка.app"
```

The script runs a release build, draws the icon, assembles the app, and ad-hoc signs it. No Xcode project is required. To check the logic without building the app:

```bash
swift test
```

Each new build changes the signature, so macOS may ask for Accessibility access again.

The Windows build needs Rust. From `windows/`:

```powershell
cargo test
cargo build --release
```

## Privacy

Everything happens on your computer. There is no network access and no account. Keystrokes are not sent anywhere and are not written to disk. Only the word you are currently typing is kept in memory, and it is dropped when the word ends. A password field is skipped when the system marks it as secure input or as a password box.

## License

[MIT](LICENSE). Copyright (c) 2026 Deonis Kiroshka.
