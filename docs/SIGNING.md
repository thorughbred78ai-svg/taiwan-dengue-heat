# Release Signing / 發布簽章

Creator: HHHuang. License: MIT.

Each GitHub Release ships:
- `taiwan-dengue-heat-linux-x86_64` — release binary
- `SHA256SUMS.txt` — SHA256 checksums
- `SHA256SUMS.txt.cosign.bundle` — cosign signature bundle over `SHA256SUMS.txt`
- `cosign.pub` — public key (also committed at repo root)

## Verify / 驗證
```bash
sha256sum -c SHA256SUMS.txt
cosign verify-blob --key cosign.pub \
  --bundle SHA256SUMS.txt.cosign.bundle SHA256SUMS.txt
```
`Verified OK` plus a matching checksum means the binary is the one signed by
the maintainer's key. The private key never leaves the maintainer's machine
and is never committed.
驗證通過且 checksum 相符，即為維護者金鑰所簽之 binary；私鑰不離開維護者
機器、不入 repo。
