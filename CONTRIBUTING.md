Contributing
First off, thank you for considering contributing to Oxytools!

🌍 Translations
The best way to contribute right now is to help us with translations.
If you are fluent in multiple languages, your help is invaluable to make this project accessible to everyone.

To add a language:

1. Copy `locales/en.toml` to `locales/<code>.toml` (for example `locales/de.toml`).
2. Translate the values only. Keep the keys unchanged and keep the same number of `{}` placeholders.
3. Register the language in the `LANGUAGES` list in `src/lang.rs`:
   `Language { id: "de", name: "Deutsch", source: include_str!("../locales/de.toml") },`
4. Run `cargo test lang` to check the file.

Keys missing from your file fall back to English, so a partial translation is welcome.

💡 Share Your Ideas
We value your feedback and suggestions.
Please share your ideas or feature requests by opening an issue.

🐛 Reporting Bugs
If you’ve encountered a bug, please help us fix it by providing as much detail as possible.
When submitting a report, make sure to include:

Version: The version of the software you are using.

OS: Your operating system (e.g., Windows 11, macOS Sonoma, Ubuntu 24.04).

Logs: Please attach or paste your application logs.

🧪 Tests and Code Quality
New functionality must come with automated tests, and a bug fix should include a test that fails without it.

Before opening a pull request, run:

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo clippy --all-targets --no-default-features -- -D warnings`
- `cargo test`
- `cargo test --no-default-features`

Some tests need the bundled binaries (see [BUILD.md](BUILD.md)). The `Oxytools checks Windows` and `Oxytools checks Linux` workflows run the same checks and can be started manually from your fork.

🛠 Pull Requests & Self-Testing
If you are submitting code or a fix, you are responsible for testing it before opening a PR.

Use your own GitHub Actions or local environment to auto-test and build your branch.

Proof of Work: Please provide a screenshot or a log snippet showing that your build and tests passed successfully.

Quick checklist for Pull Requests:
Fork the repository and create your branch from main.

Ensure your code follows the existing style of the project.

Write a clear, concise commit message.

Attach proof that the code runs correctly in your environment.