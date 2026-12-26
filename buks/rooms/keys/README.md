# Demonstration keys — not secrets

The two files hold Ed25519 seeds as 64 hexadecimal characters, the key form of the
conformance convention that `forge sign --key` and `forge verify --key` read. They are
**published in this repository on purpose** and protect nothing:

| File | Used by `build.sh` for |
|---|---|
| `demo-publisher.key` | `forge sign`: the publisher `did:web:rooms.ubos.example` of the `rooms` Buk |
| `demo-verifier.key` | `forge verify`: the signature of the verification record |

Each seed is the SHA-256 of a fixed sentence (`ubos rooms buk demonstration publisher key -
not a secret`, and the same with `verifier`), so anybody can derive it. Use them for the
PH-4 demonstration of the `rooms` Buk only; a real publisher signs with its own key, kept
outside the repository.
