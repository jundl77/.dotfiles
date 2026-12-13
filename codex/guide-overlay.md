## Guide Overlay (Windows)

When Julian asks to highlight, circle, point to, or visually demonstrate something on the live desktop, use the local Guide Overlay if installed. This draws click-through, non-activating markers; it does not capture the screen or send input.

- Stable executable: `$env:USERPROFILE\AppData\Local\Programs\GuideOverlay\guide-overlay.exe`.
- Source and documentation: `tools/guide-overlay` in the dotfiles checkout (normally `$HOME\.dotfiles`). Install/update with `windows/install-guide-overlay.ps1` in that checkout.
- Capture a fresh screenshot through the authorized computer-use tools. Use the actual target window title and full screenshot dimensions. For cropped screenshots, convert coordinates correctly; never treat a crop as the full window.
- Check `status` first. If not running, start the executable with `Start-Process -WindowStyle Hidden`. Then send one of `rect`, `circle`, or `arrow` with `--window 'Exact title' --image-size WIDTHxHEIGHT --seconds 12`.
- Example: `& $overlay rect 100 200 400 300 --window 'Exact title' --image-size 2560x1440 --seconds 12`, where `$overlay` is the stable executable path. Rectangle coordinates are X, Y, X2, Y2; circles take center X, Y, radius; arrows take start and end coordinates.
- Keep markers brief; use `clear` to remove them. Leave the live cursor halo off unless requested. The overlay sleeps when idle and never starts screen capture in the background.
- A marker stays at its original desktop position. If the target moves, changes, or resizes, capture again and redraw. Verify alignment before claiming success.
- Screen capture, application input, and their permissions remain separate. This tool is for visual guidance; it does not bypass permission blocks or provide continuous vision.
- If unavailable, report that and use ordinary verbal guidance. Do not silently install another overlay or purchase anything.
