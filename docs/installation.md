# Installation

## Quick Install

```bash
pip install jsonatapy
```

Pre-built wheels available for:
- **Python**: 3.11, 3.12, 3.13, 3.14, 3.15
- **Platforms**: Windows (x64), Linux (x86_64, aarch64), macOS (ARM64)

## Verify Installation

```python
import jsonatapy

print(jsonatapy.__version__)

# Test
data = {"name": "World"}
result = jsonatapy.evaluate('"Hello, " & name', data)
print(result)  # "Hello, World"
```

## Building from Source

Follow the [build guide](development/building.md#quick-build) to initialize
the reference submodule, install test dependencies and build the extension.

## Platform-Specific Notes

### Windows

Requires Visual C++ Redistributable:
https://aka.ms/vs/17/release/vc_redist.x64.exe

### macOS

Requires Xcode Command Line Tools:
```bash
xcode-select --install
```

### Linux

For building from source:
```bash
# Ubuntu/Debian
sudo apt-get install python3-dev build-essential

# Fedora/RHEL
sudo dnf install python3-devel gcc
```

## Troubleshooting

### ImportError: DLL load failed (Windows)
Install Visual C++ Redistributable (link above).

### ModuleNotFoundError: No module named '_jsonatapy'
```bash
pip uninstall jsonatapy
pip install jsonatapy
```

### Wheel not found for your platform
Build from source or file an issue on GitHub.
