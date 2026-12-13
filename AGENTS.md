# Renderwright contribution rules

Keep the library independent of any deployment or organization.

- Use anonymous, synthetic data throughout source, tests, examples, documentation, screenshots, assets, generated files and commit messages. Never copy real projects, identities, organizations, brands, logos or private material into samples.
- Use reserved example domains or loopback addresses. Exclude credentials, internal endpoints, machine paths, private repository references and deployment configuration. Inspect binary metadata and embedded data before committing. Preserve required dependency and license attribution.
- Keep reusable inputs under the appropriate directory in [the fixture index](fixtures/README.md). Update the index and relevant guide when changing an entry point. Keep generated output outside the tree except for reviewed test expectations.
- Use the repository root as the working directory for documented commands. Avoid dependencies on sibling repositories. Keep optional integration inputs configurable.
- Stage the intended files and run `bash check.sh`. For Flutter changes, follow the [runtime checks](flutter/renderwright_flutter/README.md). Review staged changes manually for privacy and generated output.
