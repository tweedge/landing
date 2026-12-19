#!/usr/bin/env bats

# Hermetic tests for scripts/install.sh: curl, uname, and the release fixtures
# are stubbed so no network is touched. The real sha256sum and tar run.

setup() {
  REPO_ROOT="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  STUBS="$TMP/stubs"
  FIXTURES="$TMP/fixtures"
  INSTALL_DIR="$TMP/install"
  mkdir -p "$STUBS" "$FIXTURES" "$INSTALL_DIR"

  cat > "$STUBS/uname" <<'STUB'
#!/bin/sh
case "$1" in
  -s) echo Linux ;;
  -m) echo "${FAKE_ARCH:-x86_64}" ;;
  *) echo Linux ;;
esac
STUB
  cat > "$STUBS/curl" <<STUB
#!/bin/sh
out=""
url=""
while [ \$# -gt 0 ]; do
  case "\$1" in
    -o) out="\$2"; shift 2 ;;
    -H) shift 2 ;;
    -*) shift ;;
    *) url="\$1"; shift ;;
  esac
done
name="\${url##*/}"
if [ ! -f "$FIXTURES/\$name" ]; then
  echo "stub curl: missing fixture \$name" >&2
  exit 22
fi
if [ -z "\$out" ]; then
  cat "$FIXTURES/\$name"
else
  cp "$FIXTURES/\$name" "\$out"
fi
STUB
  chmod +x "$STUBS/uname" "$STUBS/curl"

  cat > "$TMP/src-landing" <<'BIN'
#!/bin/sh
echo "landing 1.2.3-test"
BIN
  chmod +x "$TMP/src-landing"
  make_release amd64 "$TMP/src-landing"
}

make_release() {
  arch="$1"
  binary="$2"
  work="$TMP/build-$arch"
  mkdir -p "$work"
  cp "$binary" "$work/landing"
  tar -C "$work" -czf "$FIXTURES/landing_linux_${arch}.tar.gz" landing
  rm -rf "$work"
}

write_sums() {
  (cd "$FIXTURES" && sha256sum landing_linux_*.tar.gz > SHA256SUMS)
}

teardown() {
  rm -rf "$TMP"
}

run_install() {
  run env PATH="$STUBS:$PATH" FAKE_ARCH="${FAKE_ARCH:-x86_64}" \
    VERSION=v1.2.3 INSTALL_DIR="$INSTALL_DIR" \
    sh "$REPO_ROOT/scripts/install.sh"
}

@test "installs the verified archive for the host architecture" {
  write_sums
  run_install
  [ "$status" -eq 0 ]
  [[ "$output" == *"installed v1.2.3"* ]]
  [ -x "$INSTALL_DIR/landing" ]
  [ "$("$INSTALL_DIR/landing")" = "landing 1.2.3-test" ]
}

@test "accepts SHA256SUMS lines with ./* and * prefixes" {
  hash="$(cd "$FIXTURES" && sha256sum landing_linux_amd64.tar.gz | cut -d' ' -f1)"
  printf '%s  ./landing_linux_amd64.tar.gz\n' "$hash" > "$FIXTURES/SHA256SUMS"
  run_install
  [ "$status" -eq 0 ]

  printf '%s  *landing_linux_amd64.tar.gz\n' "$hash" > "$FIXTURES/SHA256SUMS"
  run_install
  [ "$status" -eq 0 ]
}

@test "picks the arm64 asset on aarch64" {
  make_release arm64 "$TMP/src-landing"
  write_sums
  FAKE_ARCH=aarch64 run_install
  [ "$status" -eq 0 ]
  [[ "$output" == *"landing_linux_arm64.tar.gz"* ]]
  [ -x "$INSTALL_DIR/landing" ]
}

@test "picks the arm asset on armv7l" {
  make_release arm "$TMP/src-landing"
  write_sums
  FAKE_ARCH=armv7l run_install
  [ "$status" -eq 0 ]
  [[ "$output" == *"landing_linux_arm.tar.gz"* ]]
}

@test "rejects armv6l with an actionable message" {
  write_sums
  FAKE_ARCH=armv6l run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"ARMv6 is not supported"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}

@test "rejects an archive whose checksum does not match" {
  printf '0000000000000000000000000000000000000000000000000000000000000000  landing_linux_amd64.tar.gz\n' > "$FIXTURES/SHA256SUMS"
  run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"checksum mismatch for landing_linux_amd64.tar.gz"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}

@test "rejects a release whose SHA256SUMS has no entry for the asset" {
  printf 'deadbeef  landing_linux_386.tar.gz\n' > "$FIXTURES/SHA256SUMS"
  run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"has no entry for landing_linux_amd64.tar.gz"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}

@test "falls back to the GitHub release asset digest when SHA256SUMS is absent" {
  rm -f "$FIXTURES/SHA256SUMS"
  hash="$(cd "$FIXTURES" && sha256sum landing_linux_amd64.tar.gz | cut -d' ' -f1)"
  cat > "$FIXTURES/v1.2.3" <<EOF
{
  "name": "v1.2.3",
  "assets": [
    {
      "name": "landing_linux_amd64.tar.gz",
      "digest": "sha256:$hash"
    }
  ]
}
EOF
  run_install
  [ "$status" -eq 0 ]
  [[ "$output" == *"GitHub release digest"* ]]
  [ -x "$INSTALL_DIR/landing" ]
}

@test "refuses when neither SHA256SUMS nor a GitHub asset digest is available" {
  rm -f "$FIXTURES/SHA256SUMS"
  printf '{"name": "v1.2.3", "assets": []}\n' > "$FIXTURES/v1.2.3"
  run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"has no SHA256SUMS and no GitHub digest"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}

@test "refuses when release metadata cannot be fetched for a legacy release" {
  rm -f "$FIXTURES/SHA256SUMS" "$FIXTURES/v1.2.3"
  run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"could not download SHA256SUMS or release metadata"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}

@test "refuses when the archive cannot be downloaded" {
  write_sums
  rm -f "$FIXTURES/landing_linux_amd64.tar.gz"
  run_install
  [ "$status" -ne 0 ]
  [[ "$output" == *"download failed"* ]]
  [ ! -e "$INSTALL_DIR/landing" ]
}
