# Dependency Audit / 相依套件稽核

Creator: HHHuang. License: MIT OR Apache-2.0.

## How to audit / 如何稽核
```bash
cargo audit          # RustSec advisory database against Cargo.lock
```
Dependabot (`.github/dependabot.yml`) watches Cargo and GitHub Actions
weekly; GitHub secret scanning and push protection are enabled on the repo.

## Latest result / 最近結果
- 2026-12-26: `cargo audit` (1691 advisories loaded) scanned 60 crate
  dependencies from `Cargo.lock` — **no known vulnerabilities**, exit code 0.
- 2026-12-26：`cargo audit` 掃描 60 個 crate 相依，**無已知漏洞**。

See `docs/SBOM.md` for the full pinned package list.
完整釘版清單見 `docs/SBOM.md`。
