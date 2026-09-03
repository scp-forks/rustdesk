#!/usr/bin/env bash
set -euo pipefail

IDENTITY_NAME="${RUSTDESK_LAN_SIGNING_IDENTITY:-RustDesk LAN Local Code Signing}"
KEYCHAIN="${RUSTDESK_LAN_KEYCHAIN:-$HOME/Library/Keychains/login.keychain-db}"

if security find-identity -v -p codesigning "$KEYCHAIN" | grep -Fq "\"$IDENTITY_NAME\""; then
  echo "Code-signing identity already exists: $IDENTITY_NAME"
  exit 0
fi

if security find-certificate -c "$IDENTITY_NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "A certificate named '$IDENTITY_NAME' exists but is not a valid code-signing identity." >&2
  echo "Inspect or remove that item in Keychain Access before trying again." >&2
  exit 1
fi

umask 077
temporary_directory="$(mktemp -d /tmp/rustdesk-lan-signing.XXXXXX)"
case "$temporary_directory" in
  /tmp/rustdesk-lan-signing.*|/private/tmp/rustdesk-lan-signing.*) ;;
  *) echo "Unexpected temporary directory: $temporary_directory" >&2; exit 1 ;;
esac
cleanup() {
  rm -rf "$temporary_directory"
}
trap cleanup EXIT

openssl_binary="$(command -v openssl)"
package_password="$($openssl_binary rand -hex 32)"

"$openssl_binary" req -new -x509 -newkey rsa:3072 -sha256 -nodes -days 7300 \
  -subj "/CN=$IDENTITY_NAME/O=SCP Forks/OU=Private Local Code Signing" \
  -addext 'basicConstraints=critical,CA:TRUE' \
  -addext 'keyUsage=critical,digitalSignature,keyCertSign' \
  -addext 'extendedKeyUsage=codeSigning' \
  -keyout "$temporary_directory/private-key.pem" \
  -out "$temporary_directory/certificate.pem"

"$openssl_binary" pkcs12 -export -legacy \
  -inkey "$temporary_directory/private-key.pem" \
  -in "$temporary_directory/certificate.pem" \
  -name "$IDENTITY_NAME" \
  -passout "pass:$package_password" \
  -out "$temporary_directory/identity.p12"

security import "$temporary_directory/identity.p12" \
  -k "$KEYCHAIN" \
  -P "$package_password" \
  -T /usr/bin/codesign
security add-trusted-cert -r trustRoot -p codeSign \
  -k "$KEYCHAIN" "$temporary_directory/certificate.pem"

if ! security find-identity -v -p codesigning "$KEYCHAIN" | grep -Fq "\"$IDENTITY_NAME\""; then
  echo "The identity was imported but macOS does not consider it valid for code signing." >&2
  exit 1
fi

echo "Created private local code-signing identity: $IDENTITY_NAME"
echo "Keep it in the login keychain; every RustDesk LAN rebuild will use it."
