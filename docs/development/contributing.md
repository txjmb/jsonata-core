# Contributing

Contributions to jsonata-core and jsonatapy are welcome!

## Getting Started

Fork the repository on GitHub. Follow the [quick build](building.md#quick-build)
using your fork's clone URL.

## Development Process

### 1. Create a Branch

```bash
git checkout -b feature/your-feature-name
```

### 2. Make Changes

- Follow Rust and Python best practices
- Add tests for new functionality
- Update documentation as needed
- Run tests and linters

### 3. Test Your Changes

Follow the [testing guide](testing.md). Run `cargo fmt` and `cargo clippy`
for Rust changes. Preview documentation with `uv sync --only-group docs`
and `uv run --no-sync mkdocs serve` in a separate environment from the
Python extension build.

### 4. Commit

```bash
git add docs/usage.md
git commit -m "docs: clarify how filter results are returned"
```

Use conventional commit messages:
- `feat:` New feature
- `fix:` Bug fix
- `docs:` Documentation
- `test:` Tests
- `refactor:` Code refactoring
- `chore:` Maintenance

### 5. Push and Create Pull Request

```bash
git push origin feature/your-feature-name
```

Then create a pull request on GitHub.

## Code Guidelines

### Rust Code

- Follow Rust 2021 edition standards
- Run `cargo fmt` before committing
- Pass `cargo clippy` with no warnings
- Add rustdoc comments for public APIs
- Use meaningful variable names

### Python Code

- Follow PEP 8
- Add type hints where applicable
- Include docstrings for public functions
- Write clear, descriptive tests

### Testing

- All new features must include tests
- Tests should be clear and focused
- Use descriptive test names
- Aim for high test coverage

### Documentation

- Update relevant documentation for changes
- Add examples for new features
- Keep documentation concise and clear
- No unnecessary emojis or commentary

## Architecture

See the [architecture guide](architecture.md) and
[repository conventions](https://github.com/txjmb/jsonata-core/blob/main/AGENTS.md)
for the relationship between the bytecode VM, tree-walker and jsonata-js.

## Reporting Issues

When reporting bugs:
- Include minimal reproduction case
- Specify Python version and platform
- Include error messages and stack traces
- Check if issue already exists

## Questions?

- Check existing documentation
- Review [AGENTS.md](https://github.com/txjmb/jsonata-core/blob/main/AGENTS.md) for design guidelines
- Open an issue for discussion
