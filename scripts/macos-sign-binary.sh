#!/usr/bin/env bash
set +x
set -euo pipefail

if [[ ${1:-} == --dry-run || ${2:-} == --dry-run ]]; then
  echo 'macos-sign-binary: dry-run; skipping signing'
  exit 0
fi
if [[ $(uname -s) != Darwin ]]; then
  echo 'macos-sign-binary: not macOS; skipping signing'
  exit 0
fi
binary=${1:?usage: macos-sign-binary.sh <binary-path>}
if [[ -z ${APPLE_SIGNING_CERTIFICATE_P12:-} || -z ${APPLE_SIGNING_IDENTITY:-} ||
      -z ${APPLE_SIGNING_CERTIFICATE_PASSWORD:-} ]]; then
  codesign --force --sign - "$binary"
  codesign --verify --strict "$binary"
  echo 'macos-sign-binary: no Apple signing secrets configured; applied ad-hoc signature'
  exit 0
fi

umask 077
tmp=$(mktemp -d "${TMPDIR:-/tmp}/squeal-sign.XXXXXXXX")
keychain=$tmp/build.keychain-db
cleanup() {
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf "$tmp"
}
trap cleanup EXIT

# Do not print tool diagnostics that may repeat the identity or key identifiers.
trap 'echo "macos-sign-binary: $stage failed" >&2' ERR
stage='keychain setup'
password=$(uuidgen)
printf '%s' "$APPLE_SIGNING_CERTIFICATE_P12" | base64 -D > "$tmp/cert.p12"
security create-keychain -p "$password" "$keychain" >/dev/null 2>&1
security unlock-keychain -p "$password" "$keychain" >/dev/null 2>&1
security import "$tmp/cert.p12" -k "$keychain" -P "$APPLE_SIGNING_CERTIFICATE_PASSWORD" \
  -T /usr/bin/codesign >/dev/null 2>&1
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null 2>&1

stage='Developer ID signature'
codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" \
  --keychain "$keychain" "$binary" >/dev/null 2>&1
codesign --verify --strict "$binary" >/dev/null 2>&1
echo 'macos-sign-binary: verified Developer ID signature'

if [[ -n ${APPLE_NOTARY_KEY:-} && -n ${APPLE_NOTARY_KEY_ID:-} && -n ${APPLE_NOTARY_ISSUER_ID:-} ]]; then
  stage=notarization
  # Accept the .p8 file contents or the same base64 encoding as the PKCS#12 secret.
  if [[ $APPLE_NOTARY_KEY == '-----BEGIN '* ]]; then
    printf '%s\n' "$APPLE_NOTARY_KEY" > "$tmp/key.p8"
  else
    printf '%s' "$APPLE_NOTARY_KEY" | base64 -D > "$tmp/key.p8"
  fi
  ditto -c -k --keepParent "$binary" "$tmp/squeal.zip"
  xcrun notarytool submit "$tmp/squeal.zip" --wait --key "$tmp/key.p8" \
    --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID" \
    --output-format json > "$tmp/result.json" 2>/dev/null
  [[ $(plutil -extract status raw "$tmp/result.json") == Accepted ]]
  echo 'macos-sign-binary: notarization accepted'
fi
