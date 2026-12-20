# Install jsonatapy

Use Python 3.11 through 3.15. The project publishes wheels for Linux
(x86_64 and aarch64), macOS (ARM64) and Windows (x64).

```bash
python -m pip install jsonatapy
```

Run this check with the same Python interpreter.

```python
import jsonatapy

assert jsonatapy.evaluate('"Hello, " & name', {"name": "World"}) == "Hello, World"
print(jsonatapy.__version__)
```

The printed version identifies the Python package. Use
`jsonatapy.__jsonata_version__` to see the upstream language version it targets.

Continue with the [Python quick start](usage.md) or use the
[installed command-line tool](cli.md).

## Troubleshooting

- **Import fails.** Run `python -m pip show jsonatapy` in the environment
  running your application. Check the installation location and interpreter.
- **Windows reports a missing DLL.** Check the
  [Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe).
- **No compatible wheel.** Follow the [source build instructions](development/building.md#quick-build)
  for compiler prerequisites and a local build.
