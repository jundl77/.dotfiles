# Validation — 13 December 2026

Release build and Clippy passed. Six focused tests passed:

1. Temporary and persistent marker lifetimes; idle runtime needs no timer.
2. Invalid geometry/durations leave the scene unchanged.
3. Marker capacity is bounded and reclaimed after expiry.
4. Screenshot mapping handles 150% scale and negative monitor origins.
5. GDI rendering puts the outline at the expected pixels and leaves its interior transparent.
6. A separate running process accepts commands, rejects malformed data, expires markers, toggles the cursor ring, preserves foreground focus, exposes click-through/non-activating window styles, and exits cleanly.

## Measured on this PC

| Measurement | Result |
|---|---|
| Release executable | 249,856 bytes (244 KiB) |
| Empty overlay working set | About 11.7 MB |
| Single-marker working set | About 11.9 MB |
| Empty overlay private memory | About 1.7 MB |
| CPU accumulated during a five-second idle sample | 0 ms reported |
| Direct local message delivery, 20-sample release test | Median 183 microseconds; maximum 916 microseconds |

Message timing excludes launching a command process, taking screenshots, model reasoning, and voice round trips. Zero reported CPU in a short idle sample is limited by the OS accounting resolution; it is not a guarantee of zero cost. No game FPS benchmark was performed.

## Visual acceptance

The first visual test revealed a screenshot-to-desktop scaling error. The captured image was 2560 × 1440 while the game window was 3840 × 2160 at 150% display scaling. The command interface now explicitly maps full-window screenshot coordinates into physical window bounds.

After the fix, the user confirmed correct alignment for both:

- Auré's pink health frame, left of center.
- The Sanguine Depths dungeon title panel on the right.

The overlay remained click-through and did not require a user shortcut to receive either marker. Marker alignment while moving or resizing the underlying app is not automatic: take another screenshot and redraw. Capture, continuous video understanding, and game input automation are not part of this executable.
