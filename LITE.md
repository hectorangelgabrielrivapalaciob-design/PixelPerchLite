# PixelPerch Lite

Same island, same look, for PCs with little power and for **Windows 10**.

## What is different from PixelPerch 1.2.9

| Change | Why |
|---|---|
| Installs and runs on Windows 10 2004 (build 19041) or newer | the original stops at "needs Windows 11" |
| Before Windows 11 the island uses a denser tint instead of the host backdrop blur | the blur is a Windows 11 feature and is the heaviest thing to draw without a graphics card |
| Settings has no Mica or caption colours before Windows 11 | they don't exist there; the window is painted solid |
| The dock (taskbar replacement) is off before Windows 11 | it is built on Windows 11's taskbar |
| **Lite mode** (`[general] lite = true`, on by default before Windows 11) | screen time looks every 10 s (5), task manager samples every 2 s (1), the hover check runs every 150 ms (100) |
| No update checks unless built with `PIXELPERCH_FEED` | the upstream's releases are for Windows 11 only |

Lite mode is in `data\config.toml`, under `[general]`:

```toml
[general]
lite = true     # false: the usual pace
```

## Building without space on your PC

The build needs Rust and Visual Studio's C++ tools (several GB). GitHub builds it
for you instead:

1. Make a free account at github.com and a new empty repository.
2. Upload this folder's contents (the `.github` folder too).
3. Open the repository's **Actions** tab, pick **Build PixelPerch Lite** and
   press **Run workflow**. It takes 5 to 10 minutes.
4. When it ends, open the run and download **PixelPerchLite-windows**.

It holds `PixelPerchLite-Setup.exe` (installs, and can set up notifications) and
`PixelPerchLite.exe` (runs from where it is; no notifications). Windows says
"Windows protected your PC": **More info**, then **Run anyway**.

## Not tested

These changes were made without a Windows PC at hand and have not been run.
The first run on your PC is the test. If something fails, copy what it says.
