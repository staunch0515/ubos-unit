# Test certificate

`test.crt` and `test.key` are a self-signed certificate for `localhost` and `127.0.0.1`
(ECDSA P-256, not a CA) and its private key; `other.key` is a key that does not belong to
the certificate. They are published test material for the TLS tests of `ubos-node`
(`src/tls.rs`, `tests/production.rs`) — never a credential of a deployment.

    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
      -keyout test.key -out test.crt -days 36500 -subj "/CN=ubos-test.invalid" \
      -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" -addext "basicConstraints=critical,CA:FALSE"
