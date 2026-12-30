# usbip-win for Windows older than 1903

FrameLab ships [usbip-win](https://github.com/cezanne/usbip-win) 0.3.6 as a separate program in the `driver-old` folder of its package. usbip-win is licensed under GPL-3.0. FrameLab itself is not derived from it and only runs `usbip.exe`.

- The driver files (`*.sys`, `*.inf`, `*.cat`) are unchanged from release `v0.3.6-dev` and signed by Microsoft.
- `usbip.exe` and `attacher.exe` are built from commit `0d93d7459ea79c07f06cf7bef7da0a595bad4219` with `framelab.patch`, by `build.mjs` in this folder. Visual Studio with the C++ tools is needed.
- `source.zip` in the package holds the complete source code with the patch applied.

`framelab.patch` is under GPL-3.0, like the code it changes (2026-12-30):

- `install` no longer looks for the project's test certificate, because the drivers are signed by Microsoft.
- `attacher.exe` no longer keeps the output of `usbip.exe` open.
- `usbip.exe` does not demand administrator rights for every command, and is not signed with the test certificate.
