# Guide Overlay

A small native Windows app that lets an assistant mark things on your desktop. Rust + Win32/GDI; no Python, browser engine, network service, or runtime package installation.

**Run `windows/install-guide-overlay.ps1` from the dotfiles checkout to install. Open `%USERPROFILE%\AppData\Local\Programs\GuideOverlay\guide-overlay.exe` to start.** It starts empty and lets clicks pass through. In Codex, ask for a circle, box, or arrow around a visible item. The assistant captures the relevant app using the separately authorized computer-control tool and sends the marker to the overlay.

## Controls

| Action | Control |
|---|---|
| Show a marker | Ask the assistant |
| Clear markers | Ask the assistant, or Ctrl + Alt + F9 |
| Toggle live cursor ring | Ask the assistant, or Ctrl + Alt + F8 |
| Exit | Ask the assistant, or Ctrl + Alt + F10 |

Shortcuts are optional. If another app owns a shortcut, `status` reports it unavailable. The local commands still work. Starting the app again leaves the existing instance running.

Markers expire after 12 seconds by default. Cursor highlighting is off by default. No background capture or object tracking is implemented in this version. Existing markers stay at their desktop position when a window or its contents move; take a fresh screenshot and redraw. Screen capture and click control are separate capabilities of the assistant, subject to their own permissions.

## Assistant command interface

Commands go directly to the running window through local Windows messages. No sockets, file polling, credentials, or executable payloads are used. Examples in PowerShell:

```powershell
$overlay = Join-Path $env:USERPROFILE 'AppData\Local\Programs\GuideOverlay\guide-overlay.exe'
& $overlay status
& $overlay rect 715 448 880 536 --window 'Example Application' --image-size 2560x1440 --seconds 15
& $overlay circle 800 490 60 --window 'Example Application' --image-size 2560x1440
& $overlay arrow 500 300 800 490 --window 'Example Application' --image-size 2560x1440
& $overlay halo on
& $overlay halo off
& $overlay clear
& $overlay quit
```

`--window` identifies the window by its exact title. Use it with `--image-size WIDTHxHEIGHT` for a **full-window screenshot**. The app maps screenshot pixels to the target window's physical pixel bounds, including display scaling and negative monitor coordinates. Do not pass cropped screenshots as full-window images. Avoid ambiguous window titles. The target's layout must still match the screenshot.

Without those two options, coordinates are physical desktop pixels. Rectangles and arrows take X, Y, X2, Y2; circles take center X, Y, radius. Add `--label "Text"`, `--color ffca28`, or `--seconds 0` for a persistent marker. `window "Window title"` reports physical bounds and DPI without capturing or activating that window.

Works over ordinary desktop and borderless applications. Exclusive fullscreen and protected surfaces may prevent an ordinary overlay from appearing. Multi-monitor coordinates are supported; user-confirmed placement so far was on the current primary display at 150% scaling.

## Small runtime

- One native window and one UI thread.
- No timer when empty or showing only permanent static markers.
- Temporary markers schedule their expiry; no constant repaint loop.
- Cursor ring uses an approximately 60 Hz timer only while enabled, and repaints only when the cursor moves.
- The window shrinks to the active annotation area and to one transparent pixel when empty.
- No startup registration, application hooks, input injection, or capture in the overlay itself.

Markers on widely separated displays can require a larger drawing surface. Normal memory usage depends on annotation extent and Windows composition.

## Build and checks

Requires a recent Rust Windows MSVC toolchain to build. Running the provided executable needs no Rust installation.

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --release -- --nocapture
cargo build --release
```

Close the running overlay before the process integration test. Tests cover rendering pixels, lifetimes, idle timer behavior, bounded command handling, cross-process delivery, focus preservation, shutdown, and scaled screenshot mapping. See [Validation](VALIDATION.md) for measured results.

## Existing tools reviewed

[Screen Draw](https://github.com/1-apex/screen-draw) provides a Python/PySide6 manual annotation overlay. [Screenpen](https://pypi.org/project/screenpen/) provides Python/Qt manual screen annotation. [ZoomIt](https://learn.microsoft.com/windows/powertoys/zoomit) is Microsoft's existing annotation and zoom utility.

This program is an original, narrower Rust implementation for assistant-controlled markers; it does not copy their code.
