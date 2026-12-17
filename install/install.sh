#!/bin/sh
# MoAI-ADK installer (Rust edition) — served at https://adk.mo.ai.kr/install.sh.
#
#   curl -fsSL https://adk.mo.ai.kr/install.sh | sh
#
# Downloads the release archive for this machine (`moai-<target>.tar.xz`), verifies its
# SHA-256 before anything is written (a missing, malformed or different checksum stops the
# install), and places its binary in the version folder the binary itself names:
#
#   <state home>/versions/<version>/bin/moai   (a regular file; no bin/moai-cli is made)
#   <link dir>/moai                            (a symbolic link; default <state home>/path)
#
# The archive's `moai` is the binary; an archive that holds only an earlier `moai-cli` is copied
# under the name `moai`, and an archive with neither stops before anything is written
# (SPEC-20261127-installed-binary-name-moai). A `moai-cli` that an earlier install left, in a
# version folder or as a link in the link folder, is never changed or removed.
#
# <state home> is the `home_state_root` that `moai install-inspect` reports, so the one
# rule for it lives in the binary, not here. The shell configuration and PATH are
# never edited. A Go-edition `moai` that is first on PATH is shown and asked about once (--yes
# answers); on a yes it is renamed in its own folder to `moai.v3-backup-<UTC>`, never deleted,
# and otherwise left as it is while the script prints the exact `mv` command and what to run
# next (SPEC-20261207-install-go-aside). The script never raises its rights.
# POSIX sh, so it runs under `sh` and `bash` alike.
#
# The language of the conversation with the model comes from --language, else
# MOAI_LANGUAGE, else (at a terminal) a numbered menu, else the locale, else English. After the
# commands are linked the script runs `moai language-set --home --if-absent <code>` once;
# that records only when nothing is recorded yet, so a reinstall never overwrites an earlier
# choice, and a moai without it only costs a warning. Everything this script prints stays
# English whatever the language, except the four-line documentation and star notice that ends
# a finished install at a terminal (SPEC-20261208-star-notice): it speaks that language.
#
# A release archive carries the skill package and the base agents beside the binary (`skills/`,
# `agents/`); they go into the version folder next to `bin/`, where `moai update` reads them
# (SPEC-20261117-installer-skill-agents). Into the host (Claude Code) they go only
# through the product's own preview and confirmed apply, `moai update --json` and then
# `moai update --confirm <plan_digest> --json`: this script copies nothing into a host
# folder. It shows the folders the preview names, asks once at a terminal (--yes answers for a
# run without one) and then names the next steps for each host it found.

set -eu

REPO_URL="https://github.com/modu-ai/moai-adk"
RELEASE_BASE="${MOAI_RELEASE_BASE:-$REPO_URL/releases/download}"
RELEASE_FEED="${MOAI_RELEASE_FEED:-$REPO_URL/releases.atom}"
RELEASE_API="${MOAI_RELEASE_API:-https://api.github.com/repos/modu-ai/moai-adk/releases?per_page=100}"
TAG_PREFIX="moai-adk-v"

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
    RED=$(printf '\033[0;31m'); GREEN=$(printf '\033[0;32m'); YELLOW=$(printf '\033[1;33m')
    BLUE=$(printf '\033[0;34m'); NC=$(printf '\033[0m')
else
    RED=""; GREEN=""; YELLOW=""; BLUE=""; NC=""
fi

print_info() { printf '%s[INFO]%s %s\n' "$BLUE" "$NC" "$1"; }
print_success() { printf '%s[SUCCESS]%s %s\n' "$GREEN" "$NC" "$1"; }
print_warning() { printf '%s[WARNING]%s %s\n' "$YELLOW" "$NC" "$1"; }
print_error() { printf '%s[ERROR]%s %s\n' "$RED" "$NC" "$1" >&2; }

TMP_DIR=""
STAGE_DIR=""
PART_TMP=""
# The captured stderr of the inspect invocation (SPEC-20261217-linux-glibc-baseline): the
# loader's or kernel's own failure lines, shown beside the message when the binary cannot run.
INSPECT_ERR=""
cleanup() {
    if [ -n "$PART_TMP" ] && [ -d "$PART_TMP" ]; then rm -rf "$PART_TMP"; fi
    if [ -n "$STAGE_DIR" ] && [ -d "$STAGE_DIR" ]; then rm -rf "$STAGE_DIR"; fi
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then rm -rf "$TMP_DIR"; fi
    if [ -n "$INSPECT_ERR" ] && [ -f "$INSPECT_ERR" ]; then rm -f "$INSPECT_ERR"; fi
}
trap cleanup EXIT
trap 'exit 1' INT TERM

die() {
    print_error "$1"
    exit 1
}

usage() {
    cat <<EOF
Usage: install.sh [OPTIONS]

Options:
  --version VERSION     Install a specific version, for example 4.2647.12 (default: latest)
  --install-dir DIR     Put the moai command link in DIR (default: <state home>/path)
  --channel CHANNEL     stable (default) or rc: rc also takes releases marked as pre-releases
  --language CODE       Language of your conversation with the model, for example en, ko, ja or
                        zh (default: asked at a terminal, else MOAI_LANGUAGE, else your locale,
                        else en). MoAI's own messages stay English, except the documentation
                        and star notice that ends a finished install.
  --yes                 Answer yes to the questions: install the MoAI skill and agents into the
                        hosts found (the preview is still shown) and rename a Go edition moai
                        that is first on your PATH to moai.v3-backup-<UTC> in its own folder;
                        without a terminal and without --yes nothing is written into your home
                        folder's host settings and the Go moai is left as it is; --yes never
                        asks the improvement participation question, which is asked once at
                        a terminal when no answer is recorded (moai participation shows it)
  -h, --help           Show this help message

Examples:
  curl -fsSL https://adk.mo.ai.kr/install.sh | sh
  curl -fsSL https://adk.mo.ai.kr/install.sh | sh -s -- --version 4.2647.12
  curl -fsSL https://adk.mo.ai.kr/install.sh | sh -s -- --channel rc
  curl -fsSL https://adk.mo.ai.kr/install.sh | sh -s -- --language ko
EOF
}

# The conversation language is one of the four codes the language module holds:
# en, ko, ja and zh, the same list the install menu offers and moai accepts. Anything else —
# a well-shaped code like fr or pt-BR included — is refused here, so nothing outside the list
# reaches the binary or the recorded file, and no multi-line value can slip through.
valid_language() {
    case "$1" in
        en | ko | ja | zh) return 0 ;;
    esac
    return 1
}

# The language part of the first of LC_ALL, LC_MESSAGES, LANG that is set (`ko_KR.UTF-8` -> ko),
# as written; nothing when it is C, POSIX or not a code. Always succeeds.
locale_language() {
    for loc in "${LC_ALL:-}" "${LC_MESSAGES:-}" "${LANG:-}"; do
        [ -n "$loc" ] || continue
        part="${loc%%[_.@]*}"
        case "$part" in C | POSIX) return 0 ;; esac
        if valid_language "$part"; then printf '%s' "$part"; fi
        return 0
    done
    return 0
}

# Where a question's answer is read from (SPEC-20261117-installer-tty): standard input when it is
# a terminal; else the session's terminal, /dev/tty, when it can be opened — the documented
# `curl ... | sh` gives this script on standard input while the person sits at that terminal, as
# rustup's installer does; else nowhere. A question is asked only when the output is a terminal
# too, so the person sees it. ANSWER_FROM is `stdin`, `tty` or empty (ask nothing).
answer_source() {
    ANSWER_FROM=""
    [ -t 1 ] || return 0
    if [ -t 0 ]; then
        ANSWER_FROM='stdin'
    elif (exec </dev/tty) 2>/dev/null; then
        ANSWER_FROM='tty'
    fi
}

# Reads one answer line into `answer` from ANSWER_FROM; fails at the end of input. /dev/tty is
# opened for this read only, so standard input (the rest of a piped script) is never read.
ask_line() {
    if [ "$ANSWER_FROM" = tty ]; then
        read -r answer </dev/tty
    else
        read -r answer
    fi
}

# Asks for the language at a terminal; the answer goes to LANGUAGE_CODE. A wrong answer is asked
# again, three answers at most, then the default is used; an empty answer or the end of input
# takes the default too.
choose_language() {
    default=$1
    echo ""
    echo "Which language should the model use when it talks with you?"
    echo "  1) English"
    echo "  2) 한국어"
    echo "  3) 日本語"
    echo "  4) 中文"
    tries=0
    while [ "$tries" -lt 3 ]; do
        tries=$((tries + 1))
        printf 'Choose 1-4 [default: %s]: ' "$default"
        if ! ask_line; then
            echo ""
            break
        fi
        case "$answer" in
            "") LANGUAGE_CODE="$default"; return 0 ;;
            1) LANGUAGE_CODE="en"; return 0 ;;
            2) LANGUAGE_CODE="ko"; return 0 ;;
            3) LANGUAGE_CODE="ja"; return 0 ;;
            4) LANGUAGE_CODE="zh"; return 0 ;;
            *) print_warning "Please type a number from 1 to 4." ;;
        esac
    done
    LANGUAGE_CODE="$default"
    print_info "Using $default."
}

# Settles LANGUAGE_CODE before anything is downloaded or written: --language, else
# MOAI_LANGUAGE, else the menu at a terminal, else the locale, else en.
resolve_language() {
    if [ -z "$LANGUAGE_CODE" ] && [ -n "${MOAI_LANGUAGE:-}" ]; then
        valid_language "$MOAI_LANGUAGE" || die "Not a language code: '$MOAI_LANGUAGE' (for example en, ko, ja, zh)"
        LANGUAGE_CODE="$MOAI_LANGUAGE"
    fi
    [ -z "$LANGUAGE_CODE" ] || return 0
    default=$(locale_language)
    # A locale outside the four codes falls back to English: fr_FR does not become a default fr
    # that the menu would offer and the binary would refuse later.
    valid_language "$default" || default="en"
    answer_source
    if [ -n "$ANSWER_FROM" ]; then
        choose_language "$default"
    else
        LANGUAGE_CODE="$default"
    fi
}

# Records the language once, with the installed moai. It passes the record-once mode
# (--if-absent), so a value that is already recorded is never overwritten: only an explicit
# `moai language-set --home <code>` replaces it. A moai that has no language-set (an older
# pinned version) or refuses the code costs a warning, not the install.
record_language() {
    if ! out=$("$DEST/bin/moai" language-set --home --if-absent "$LANGUAGE_CODE" </dev/null 2>/dev/null); then
        print_warning "Could not record the conversation language ($LANGUAGE_CODE): this moai has no language-set or does not accept the code. The install is complete."
        return 0
    fi
    case "$out" in
        *'"written":true'*) print_success "Conversation language recorded: $LANGUAGE_CODE" ;;
        *'"reason":"exists"'*) print_info "A conversation language is already recorded; left as it is" ;;
        *'"reason":"no_home_state"'*) print_info "No MoAI state folder in your home yet; the conversation language was not recorded" ;;
        *) print_warning "The conversation language answer was not understood; it may not be recorded." ;;
    esac
}

# A version is SemVer-shaped text only: it becomes part of a URL and a folder name. A HeadVer
# version (`4.2647.12`, `{head}.{yearweek}.{build}`) is one; so is `2026.11.0-rc.1` of the earlier
# scheme.
valid_version() {
    case "$1" in
        "" | *[!0-9A-Za-z.+-]* | .* | *..*) return 1 ;;
    esac
    case "$1" in
        [0-9]*) return 0 ;;
    esac
    return 1
}

# The supported platforms (SPEC-20261117-supported-platforms): macOS on
# Apple silicon, Linux x86_64 and Windows x86_64 (install.ps1). Anything else stops here, before a
# download or a write.
detect_target() {
    os=$(uname -s)
    arch=$(uname -m)
    machine="$arch"
    # An x86_64 shell under Rosetta 2 on Apple silicon reports x86_64; the machine is arm64.
    # The system's own sysctl, by absolute path: a `sysctl` earlier on PATH is not asked.
    if [ "$os" = "Darwin" ] && [ "$arch" = "x86_64" ] &&
        [ "$(/usr/sbin/sysctl -n sysctl.proc_translated 2>/dev/null || true)" = "1" ]; then
        machine="arm64"
    fi
    case "$os/$machine" in
        Darwin/arm64 | Darwin/aarch64) TARGET="aarch64-apple-darwin" ;;
        Linux/x86_64 | Linux/amd64)
            TARGET="x86_64-unknown-linux-gnu"
            if [ -n "${WSL_DISTRO_NAME:-}" ]; then
                print_info "Detected WSL environment: $WSL_DISTRO_NAME"
            fi
            ;;
        *)
            print_info "Supported platforms: macOS arm64 (Apple silicon), Linux x86_64, Windows x86_64 (install.ps1)"
            die "Unsupported platform: $os $arch"
            ;;
    esac
    print_success "Detected platform: $TARGET"
}

# fetch URL FILE — curl first, wget second; file:// works with curl (tests use it).
fetch() {
    if command -v curl >/dev/null 2>&1; then
        # No redirect may leave https; file:// is for the tests.
        curl -fsSL --proto '=https,file' --proto-redir '=https' --connect-timeout 10 --max-time 300 "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --timeout=30 --tries=2 "$1" -O "$2"
    else
        die "Neither curl nor wget found. Please install one of them."
    fi
}

# Takes the first candidate line `<tag> <draft> <prerelease>` (newest first) that is a
# `moai-adk-v<version>` release for the channel. Sets VERSION, or leaves it empty.
pick_version() {
    while read -r tag draft pre; do
        case "$tag" in "$TAG_PREFIX"*) ;; *) continue ;; esac
        [ "$draft" = "true" ] && continue
        v="${tag#"$TAG_PREFIX"}"
        valid_version "$v" || continue
        if [ "$CHANNEL" != "rc" ]; then
            # A pre-release is told by the release's own mark; a `-` in the version marks one of
            # the earlier scheme only, because a HeadVer version has no suffix.
            [ "$pre" = "true" ] && continue
            case "$v" in *-*) continue ;; esac
        fi
        VERSION="$v"
        return 0
    done
    return 0
}

# The newest `moai-adk-v<version>` release. `/releases/latest` cannot be used: the Rust
# edition's final releases are published with `--latest=false` so the Go edition's updater
# keeps its latest (docs/release-checklist.md). First the REST list (100 newest, with the
# draft and prerelease fields); when it cannot be read (no network to the API, or the
# unauthenticated limit of 60 requests an hour is spent), the releases feed, which is not
# rate limited but holds only the 10 newest entries.
latest_version() {
    VERSION=""
    api_file="$TMP_DIR/releases.json"
    if fetch "$RELEASE_API" "$api_file" 2>/dev/null; then
        # One `"key": value` per line; a release's tag_name, draft and prerelease come in
        # that order, so each prerelease line closes one candidate. Escaped quotes inside
        # text (\"tag_name\") do not match.
        pick_version <<EOF
$(tr ',' '\n' <"$api_file" | tr '{' '\n' | tr '}' '\n' | sed -n -E 's/^[[:space:]]*"(tag_name|draft|prerelease)"[[:space:]]*:[[:space:]]*"?([^"]*)"?[[:space:]]*$/\1 \2/p' |
    awk '$1 == "tag_name" { t = $2; d = "" } $1 == "draft" { d = $2 } $1 == "prerelease" && t != "" { print t, d, $2; t = "" }')
EOF
    fi
    if [ -z "$VERSION" ]; then
        feed_file="$TMP_DIR/releases.atom"
        if ! fetch "$RELEASE_FEED" "$feed_file"; then
            print_info "You can install a specific version: install.sh --version <version>"
            die "Could not read the release list from GitHub"
        fi
        # The feed lists published releases only and has no prerelease field: a `-` in the
        # version marks a release candidate of the earlier scheme, and a HeadVer pre-release
        # (no suffix) cannot be told here, so the newest `moai-adk-v*` is taken. Pin a version
        # with --version when the REST list is out of reach (docs/release-checklist.md).
        pick_version <<EOF
$(tr '<' '\n' <"$feed_file" | tr '>' '\n' | tr '"' '\n' | sed -n "s|^.*/releases/tag/\\(${TAG_PREFIX}[^/?#]*\\)\$|\\1 false false|p")
EOF
    fi
    if [ -z "$VERSION" ]; then
        if [ "$CHANNEL" = "stable" ]; then
            print_info "No stable release yet. For a release candidate: install.sh --channel rc"
        fi
        die "No $TAG_PREFIX* release found for channel $CHANNEL"
    fi
    print_success "Latest version ($CHANNEL): $VERSION"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        die "sha256sum/shasum not found: the download cannot be verified, so nothing is installed"
    fi
}

download_and_verify() {
    asset="moai-$TARGET.tar.xz"
    url="$RELEASE_BASE/$TAG_PREFIX$VERSION/$asset"
    ARCHIVE="$TMP_DIR/$asset"
    print_info "Downloading from: $url"
    fetch "$url" "$ARCHIVE" || die "Download failed"
    fetch "$url.sha256" "$ARCHIVE.sha256" ||
        die "Could not download the checksum $asset.sha256: nothing is installed without it"
    expected=$(awk 'NR == 1 {print tolower($1)}' "$ARCHIVE.sha256")
    case "$expected" in
        *[!0-9a-f]* | "") die "The checksum file is not a SHA-256 digest: nothing is installed" ;;
    esac
    [ "${#expected}" -eq 64 ] || die "The checksum file is not a SHA-256 digest: nothing is installed"
    actual=$(sha256_of "$ARCHIVE")
    if [ "$expected" != "$actual" ]; then
        print_error "Expected: $expected"
        print_error "Actual:   $actual"
        die "Checksum mismatch!"
    fi
    print_success "Checksum verified"
}

extract() {
    mkdir "$TMP_DIR/x"
    tar -xJf "$ARCHIVE" -C "$TMP_DIR/x" ||
        die "Failed to extract the archive (tar needs xz support: install xz-utils)"
    # The archive's `moai` is the binary; an archive that holds only the earlier `moai-cli` is
    # placed under the name `moai`. Nothing is written outside TMP_DIR before this check.
    NEW_BIN=$(find "$TMP_DIR/x" -maxdepth 2 -type f -name moai | head -n 1)
    if [ -z "$NEW_BIN" ]; then
        NEW_BIN=$(find "$TMP_DIR/x" -maxdepth 2 -type f -name moai-cli | head -n 1)
    fi
    [ -n "$NEW_BIN" ] || die "The archive holds neither moai nor moai-cli: nothing is installed"
    chmod 755 "$NEW_BIN"
    ARCHIVE_ROOT=$(dirname "$NEW_BIN")
}

# Copies the release parts the archive carries beside the binary (`skills/`, `agents/`) into the
# version folder $1, each under a temporary name renamed into place. A part the folder already
# has, or one the archive does not carry (an older release), is left alone.
add_parts() {
    for part in skills agents; do
        src="$ARCHIVE_ROOT/$part"
        if [ ! -d "$src" ] || [ -L "$src" ] || [ -e "$1/$part" ] || [ -L "$1/$part" ]; then
            continue
        fi
        PART_TMP="$1/.$part.install-$$"
        cp -R "$src" "$PART_TMP" || die "Could not copy $part/ into $1"
        mv "$PART_TMP" "$1/$part"
        PART_TMP=""
        PARTS_ADDED="$PARTS_ADDED $part/"
    done
}

# Asks the downloaded binary where its state lives and what `moai` on PATH is. Read only.
#
# Every `moai` child below reads its standard input from /dev/null
# (SPEC-20261118-installer-stdin-null): under `curl ... | sh` this script itself is standard
# input, and a child that read it would eat the part not yet run. Answers are read by `ask_line`,
# from standard input or /dev/tty, never by a child.
inspect() {
    # The failure output is captured, not discarded (SPEC-20261217-linux-glibc-baseline REQ-5):
    # when the downloaded binary cannot run, the loader's or kernel's own lines are the real
    # cause and they are shown beside the message. Standard input stays /dev/null
    # (SPEC-20261118-installer-stdin-null).
    INSPECT_ERR=$(mktemp "${TMPDIR:-/tmp}/moai-inspect.XXXXXXXX")
    out=$("$NEW_BIN" install-inspect </dev/null 2>"$INSPECT_ERR") || {
        die "The downloaded moai does not run on this machine:
$(head -n 5 "$INSPECT_ERR")"
    }
    rm -f "$INSPECT_ERR"
    INSPECT_ERR=""
    STATE_HOME=$(printf '%s' "$out" | sed -n 's/.*"home_state_root":"\([^"\\]*\)".*/\1/p')
    case "$STATE_HOME" in
        /*) ;;
        *) die "The downloaded moai did not name an absolute state folder: nothing is installed" ;;
    esac
    GO_ON_PATH=""
    GO_PATH=""
    case "$out" in
        *'"path_first_moai":{'*'"generation":"go"'*) GO_ON_PATH=1 ;;
    esac
    # The path of that first `moai` is read from its own object only, and only when that object
    # says Go: another candidate being Go must never name the file to move
    # (SPEC-20261207-install-go-aside). A path that cannot be read leaves GO_PATH empty and the
    # file untouched.
    first_obj=$(printf '%s' "$out" | sed -n 's/.*"path_first_moai":{\([^}]*\)}.*/\1/p')
    case "$first_obj" in
        *'"generation":"go"'*)
            GO_PATH=$(printf '%s' "$first_obj" | sed -n 's/.*"path":"\([^"\\]*\)".*/\1/p')
            ;;
    esac
}

place() {
    versions="$STATE_HOME/versions"
    DEST="$versions/$VERSION"
    if [ -e "$DEST" ] || [ -L "$DEST" ]; then
        if [ -f "$DEST/bin/moai" ] && [ "$(sha256_of "$DEST/bin/moai")" = "$(sha256_of "$NEW_BIN")" ]; then
            print_success "$VERSION is already installed: $DEST"
            # A folder an earlier installer placed holds bin/ only: add what this archive carries.
            PARTS_ADDED=""
            add_parts "$DEST"
            [ -z "$PARTS_ADDED" ] || print_success "Added to $DEST:$PARTS_ADDED"
            return
        fi
        print_error "$DEST already exists with different contents; it is left as it is."
        die "Remove or rename that folder yourself if you want this download in its place"
    fi
    mkdir -p "$versions"
    STAGE_DIR=$(mktemp -d "$versions/.install-$VERSION.XXXXXX")
    mkdir "$STAGE_DIR/bin"
    cp "$NEW_BIN" "$STAGE_DIR/bin/moai"
    chmod 755 "$STAGE_DIR/bin/moai"
    chmod 755 "$STAGE_DIR"
    PARTS_ADDED=""
    add_parts "$STAGE_DIR"
    mv "$STAGE_DIR" "$DEST"
    STAGE_DIR=""
    print_success "Installed to: $DEST/bin"
    [ -z "$PARTS_ADDED" ] || print_success "With the release parts:$PARTS_ADDED"
}

# The hosts this machine has: the host's command on PATH, or its folder: CLAUDE_CONFIG_DIR when
# that variable is set and not empty, else `.claude` in HOME.
detect_hosts() {
    HOSTS=""
    # One host today; the loop stays for the next one.
    # shellcheck disable=SC2043
    for host in claude; do
        if command -v "$host" >/dev/null 2>&1 || [ -d "${CLAUDE_CONFIG_DIR:-$HOME/.$host}" ]; then
            HOSTS="$HOSTS $host"
        fi
    done
}

# What a preview says keeps the card ledger from being registered in this HOME, if anything
# (SPEC-20261213-fresh-home-marker REQ-8). Each preview read replaces the answer of the one
# before; `finish` prints it once. The message holds no quote and no backslash, so the plain
# match is enough.
note_home_not_ready() {
    HOME_NOT_READY=$(printf '%s' "$1" | sed -n 's/.*"home_not_ready":"\([^"]*\)".*/\1/p')
}

# A blocked host is not "up to date" (SPEC-20261213-install-blocked-second-branch REQ-1, REQ-2):
# when the preview in $1 names one, this names what is blocked, why, and the exact command that
# finishes it — never a success line — and returns 0; otherwise it prints nothing and returns 1.
report_blocked_host() {
    printf '%s' "$1" | grep -q '"preflight":"blocked"' || return 1
    print_error "Your MoAI skill folder belongs to an earlier (Go-era) installation; moai update left that host blocked and wrote nothing there."
    printf '%s' "$1" | grep -o '"blocked_reason":"[^"]*"' | sed 's/^"blocked_reason":"\(.*\)"$/  reason: \1/' | head -1
    blocked_token=$(printf '%s' "$1" | sed -n 's/.*"apply_flag":"--confirm-backup-replace \([^"]*\)".*/\1/p')
    blocked_digest=$(printf '%s' "$1" | grep -o '"plan_digest":"sha256:[0-9a-f]*"' | head -1 | sed 's/.*"plan_digest":"\(.*\)"/\1/')
    if [ -n "$blocked_token" ] && [ -n "$blocked_digest" ]; then
        print_info "To finish this host yourself, run:"
        echo "  cd $DEST && bin/moai update --confirm $blocked_digest --confirm-backup-replace $blocked_token"
        echo "  (the old folder moves to a dated backup under ~/.moai/backups first; nothing is deleted)"
    fi
    return 0
}

# A failed `moai update`: the binary stays installed, and the product's own message is shown.
update_failed() {
    msg=$(printf '%s' "$1" | sed -n 's/.*"message":"\([^"]*\)".*/\1/p' | head -n 1)
    [ -n "$msg" ] || msg=$(head -n 1 "$TMP_DIR/update.err" 2>/dev/null || true)
    print_warning "The MoAI skill and agents were not installed: ${msg:-moai update did not succeed}"
    print_info "The moai command is installed; try again later with: moai update"
}

# The commands that do by hand what a declined or unasked skill step did not: `moai update`
# and, when the preview had a home clean-up step ($1 is its token), `--confirm-home` first.
skill_commands_shown() {
    if [ -n "$1" ]; then
        print_info "To do it yourself, run these two commands, one after the other:"
        echo "  moai update --confirm-home $1"
        echo "  moai update"
    fi
}

# Installs the skill and the agents into the hosts found, through `moai update` run from the
# version folder (so the hooks of the project the user stands in are not part of the plan).
install_skill() {
    SKILL_READY=""
    NOTICE_HOLD=""
    detect_hosts
    echo ""
    if [ -z "$HOSTS" ]; then
        print_warning "No Claude Code found (no claude command, no folder: CLAUDE_CONFIG_DIR when set, else ~/.claude)."
        print_info "Install it, then install the MoAI skill and agents with: moai update"
        return 0
    fi
    print_info "Previewing the MoAI skill and agents for your hosts (writes nothing):"
    # Both `moai update` calls keep their stderr in a file: on the person's terminal, what
    # the product prints there (or a question it asks) would wait unseen behind this script's
    # own prompt (SPEC-20261117-installer-tty REQ-3).
    if ! preview=$(cd "$DEST" && "$DEST/bin/moai" update --json </dev/null 2>"$TMP_DIR/update.err"); then
        update_failed "$preview"
        return 0
    fi
    case "$preview" in
        *'"ok":true'*) ;;
        *) update_failed "$preview"; return 0 ;;
    esac
    note_left_over "$preview"
    note_home_not_ready "$preview"
    # The preview's home clean-up step (SPEC-20261207-v3-stop-and-update-aside REQ-14): a Go
    # generation home state folder is moved to a dated backup by `--confirm-home <token>`, and
    # `moai update` writes nothing else until that is done.
    home_token=$(printf '%s' "$preview" | sed -n 's/.*"apply_flag":"--confirm-home \([^"]*\)".*/\1/p')
    home_backup=$(printf '%s' "$preview" | sed -n 's/.*"home":{[^}]*"backup_root":"\([^"]*\)".*/\1/p')
    case "$preview" in
        *'"nothing_to_apply":true'*)
            if [ -z "$home_token" ]; then
                if report_blocked_host "$preview"; then
                    return 0
                fi
                print_success "The MoAI skill and agents are already installed and up to date"
                SKILL_READY=1
                return 0
            fi
            ;;
    esac
    digest=$(printf '%s' "$preview" | sed -n 's/.*"confirm_with":"moai update --confirm \(sha256:[0-9a-f]\{64\}\)".*/\1/p')
    if [ -z "$digest" ] && [ -z "$home_token" ]; then
        update_failed '"message":"the preview named no plan to confirm"'
        return 0
    fi
    printf '%s' "$preview" | grep -o '"projection_root":"[^"]*"' | sed 's/^"projection_root":"\(.*\)"$/  skill:  \1/' || true
    printf '%s' "$preview" | grep -o '"dir":"[^"]*"' | sed 's/^"dir":"\(.*\)"$/  agents: \1/' || true
    echo "  and MoAI's sections in those hosts' settings files (moai update lists every file)"
    if [ -n "$home_token" ]; then
        print_warning "Your home state folder still holds files of the Go edition; moai update writes nothing else until they are moved."
        echo "  home:   the Go files move to ${home_backup:-a dated backup folder} (nothing is deleted)"
    fi
    if [ -n "$YES" ]; then
        print_info "--yes: installing them"
    elif answer_source && [ -n "$ANSWER_FROM" ]; then
        if [ -n "$home_token" ]; then
            printf 'Move the Go home files aside and install them now? [y/N] '
        else
            printf 'Install them now? [y/N] '
        fi
        if ! ask_line; then
            echo ""
            answer=""
        fi
        case "$answer" in
            y | Y | yes | Yes | YES) ;;
            *)
                print_info "Nothing was written to your home folder. Install them later with: moai update"
                skill_commands_shown "$home_token"
                return 0
                ;;
        esac
    else
        print_info "Nothing was written to your home folder (no terminal to ask at). Install them with: moai update (or run this installer with --yes)"
        skill_commands_shown "$home_token"
        return 0
    fi
    if [ -n "$home_token" ]; then
        if ! out=$(cd "$DEST" && "$DEST/bin/moai" update --confirm-home "$home_token" --json </dev/null 2>"$TMP_DIR/update.err"); then
            update_failed "$out"
            print_info "Nothing else was changed. Run these two commands, one after the other:"
            echo "  moai update --confirm-home $home_token"
            echo "  moai update"
            return 0
        fi
        print_success "Moved the Go files in your home state folder to ${home_backup:-the backup folder}"
        if ! preview=$(cd "$DEST" && "$DEST/bin/moai" update --json </dev/null 2>"$TMP_DIR/update.err"); then
            update_failed "$preview"
            return 0
        fi
        case "$preview" in
            *'"ok":true'*) ;;
            *) update_failed "$preview"; return 0 ;;
        esac
        note_left_over "$preview"
        note_home_not_ready "$preview"
        case "$preview" in
            *'"nothing_to_apply":true'*)
                if report_blocked_host "$preview"; then
                    return 0
                fi
                print_success "The MoAI skill and agents are already installed and up to date"
                SKILL_READY=1
                return 0
                ;;
        esac
        digest=$(printf '%s' "$preview" | sed -n 's/.*"confirm_with":"moai update --confirm \(sha256:[0-9a-f]\{64\}\)".*/\1/p')
        if [ -z "$digest" ]; then
            update_failed '"message":"the preview after the home clean-up named no plan to confirm"'
            print_info "The home clean-up is done; install them with: moai update"
            return 0
        fi
    fi
    if ! out=$(cd "$DEST" && "$DEST/bin/moai" update --confirm "$digest" --json </dev/null 2>"$TMP_DIR/update.err"); then
        update_failed "$out"
        return 0
    fi
    case "$out" in
        *'"ok":true'*'"applied":true'*)
            print_success "Installed the MoAI skill and agents"
            SKILL_READY=1
            note_left_over "$out"
            note_run_record "$out"
            ;;
        *) update_failed "$out" ;;
    esac
}

link_commands() {
    LINK_DIR="${INSTALL_DIR:-$STATE_HOME/path}"
    mkdir -p "$LINK_DIR"
    # The link `moai` only; a `moai-cli` link an earlier install left is never touched
    # (SPEC-20261127-installed-binary-name-moai REQ-4).
    # One link today; the loop stays for the next one.
    # shellcheck disable=SC2043
    for name in moai; do
        link="$LINK_DIR/$name"
        if [ -L "$link" ]; then
            current=$(readlink "$link")
            [ "$current" = "$DEST/bin/$name" ] && continue
            # Only a link this installer made (into a version folder) is replaced: a link to
            # anything else — the Go edition's `moai`, say — is someone else's.
            case "$current" in
                "$STATE_HOME/versions/"*) ;;
                *)
                    print_warning "$link points to $current, not a version this installer placed; left as it is"
                    continue
                    ;;
            esac
        elif [ -e "$link" ]; then
            print_warning "$link is not a link made by this installer; left as it is"
            continue
        fi
        # Made under a temporary name and renamed over the old link, so `moai` never goes
        # missing in between (rename is atomic within a folder).
        tmp_link="$LINK_DIR/.$name.install-$$"
        ln -s "$DEST/bin/$name" "$tmp_link"
        mv -f "$tmp_link" "$link"
        print_success "Linked: $link -> $DEST/bin/$name"
    done
}

# The earlier command folder, `<state home>/bin` (SPEC-20261214-install-old-bin-link). An earlier
# install put the command link there, and the instructions of that time told users to keep the
# folder first on PATH, so a link there to an older version hides the one just installed. Only a
# link into a version folder of this state home is moved; a file, a folder or a link elsewhere is
# the user's and stays, and nothing is created when the name is absent.
link_earlier_bin() {
    EARLIER_KEPT=""
    earlier="$STATE_HOME/bin/moai"
    if [ -L "$earlier" ]; then
        earlier_target=$(readlink "$earlier")
        [ "$earlier_target" = "$DEST/bin/moai" ] && return 0
        case "$earlier_target" in
            "$STATE_HOME/versions/"*) ;;
            *)
                print_warning "$earlier points to $earlier_target, not a version this installer placed; left as it is"
                EARLIER_KEPT=1
                return 0
                ;;
        esac
    elif [ -e "$earlier" ]; then
        print_warning "$earlier is not a link made by this installer; left as it is"
        EARLIER_KEPT=1
        return 0
    else
        return 0
    fi
    # Made under a temporary name and renamed over the old link, as link_commands does.
    earlier_tmp="$STATE_HOME/bin/.moai.install-$$"
    if ln -s "$DEST/bin/moai" "$earlier_tmp" 2>/dev/null && mv -f "$earlier_tmp" "$earlier" 2>/dev/null; then
        print_success "Linked: $earlier -> $DEST/bin/moai"
    else
        rm -f "$earlier_tmp" 2>/dev/null || true
        print_warning "Could not update the earlier command link $earlier; it still leads to $earlier_target. To make it yourself:"
        echo "  ln -sf -- '$DEST/bin/moai' '$earlier'"
    fi
}

NL='
'

# Follows a link to the file it leads to, one step at a time (a relative target is read against
# the folder of the link that holds it; twenty steps at most). Prints the path.
resolve_link() {
    rl_path=$1
    rl_steps=0
    while [ -L "$rl_path" ] && [ "$rl_steps" -lt 20 ]; do
        rl_target=$(readlink "$rl_path") || break
        case "$rl_target" in
            /*) rl_path=$rl_target ;;
            *) rl_path="$(dirname "$rl_path")/$rl_target" ;;
        esac
        rl_steps=$((rl_steps + 1))
    done
    printf '%s' "$rl_path"
}

# Whether GO_PATH names a file this installer may offer to rename: an absolute path with no
# quote or line break in it (it is printed inside a command), that exists, and that is the
# `moai` this shell finds first too, so the file the binary named and the one on PATH agree.
go_path_usable() {
    case "$GO_PATH" in
        /*) ;;
        *) return 1 ;;
    esac
    case "$GO_PATH" in
        *\'* | *"$NL"*) return 1 ;;
    esac
    [ -e "$GO_PATH" ] || [ -L "$GO_PATH" ] || return 1
    go_here=$(command -v moai 2>/dev/null) || return 1
    # -ef is not in POSIX, but every sh this script runs under has it.
# shellcheck disable=SC3013
    [ "$go_here" -ef "$GO_PATH" ]
}

# Names the moai the PATH actually runs when it is not the binary this install linked
# (SPEC-20261217-install-update-cleanup REQ-5): the link this script maintains and the command the shell finds can differ
# (an earlier dev-build install kept first on PATH, say), and the version the user then runs
# is not the one just installed. Read only: nothing on the PATH is moved or edited.
warn_path_first_moai() {
    [ -n "$PATH_SHOWN" ] && return 0
    warn_first=$(command -v moai 2>/dev/null || true)
    if [ -z "$warn_first" ]; then
        echo ""
        print_warning "Nothing on your PATH provides a moai command; this install linked $LINK_DIR/moai"
        print_path_line
        return 0
    fi
    warn_resolved=$(resolve_link "$warn_first")
    # -ef is not in POSIX, but every sh this script runs under has it.
    # shellcheck disable=SC3013
    if [ "$warn_resolved" -ef "$DEST/bin/moai" ]; then
        return 0
    fi
    echo ""
    print_warning "The moai your PATH runs is $warn_first (it leads to $warn_resolved), not the one this install linked ($LINK_DIR/moai -> $DEST/bin/moai); the old version keeps running until your PATH finds the link first"
}

# The PATH hint, in the words of the one the installer always had: the link folder is missing
# from PATH, or another moai comes before it.
print_path_line() {
    case ":$PATH:" in
        *":$LINK_DIR:"*) print_info "$LINK_DIR is on your PATH but another moai comes first. Put it first in ~/.zshrc or ~/.bashrc:" ;;
        *) print_info "$LINK_DIR is not on your PATH. Add it to ~/.zshrc or ~/.bashrc:" ;;
    esac
    echo "  export PATH=\"$LINK_DIR:\$PATH\""
    PATH_SHOWN=1
}

# The `lsof` program, also where it sits outside a short PATH (it is in /usr/sbin on macOS).
find_lsof() {
    fl_found=$(command -v lsof 2>/dev/null || true)
    if [ -n "$fl_found" ]; then
        printf '%s' "$fl_found"
        return 0
    fi
    for fl_try in /usr/sbin/lsof /usr/bin/lsof; do
        if [ -x "$fl_try" ]; then
            printf '%s' "$fl_try"
            return 0
        fi
    done
    return 1
}

# This shell and its parents, as " pid pid pid ": none of them is ever signalled, so a Go moai
# that started this installer is left alone.
go_ancestors() {
    ga_list=" $$ "
    ga_pid=$$
    ga_n=0
    while [ "$ga_n" -lt 64 ]; do
        ga_parent=$(ps -o ppid= -p "$ga_pid" 2>/dev/null | tr -d ' ' || true)
        case "$ga_parent" in
            '' | 0 | 1 | *[!0-9]*) break ;;
        esac
        ga_list="$ga_list$ga_parent "
        ga_pid=$ga_parent
        ga_n=$((ga_n + 1))
    done
    printf '%s' "$ga_list"
}

# Whether a process is still there; a process that ended and waits to be collected is not.
pid_alive() {
    pa_state=$(ps -o stat= -p "$1" 2>/dev/null | tr -d ' ' || true)
    [ -n "$pa_state" ] || return 1
    case "$pa_state" in
        Z*) return 1 ;;
    esac
    return 0
}

# The processes of this user that run the Go moai file (a link is followed to the file): GO_PIDS
# is their pids, "123 456", and GO_LIST is `unreadable` when they cannot be listed. The file is
# told by what the system says the process runs (`lsof` text entries, or /proc/<pid>/exe), never
# by a name. This shell and its parents are left out.
go_list_pids() {
    GO_PIDS=""
    GO_LIST=""
    GO_REAL=$(resolve_link "$GO_PATH")
    GO_LSOF=$(find_lsof || true)
    gl_uid=$(id -u 2>/dev/null || true)
    if [ -z "$gl_uid" ]; then
        GO_LIST=unreadable
        return 0
    fi
    gl_found=""
    if [ -n "$GO_LSOF" ]; then
        "$GO_LSOF" -nP -F pRuf -- "$GO_REAL" >"$TMP_DIR/lsof.out" 2>"$TMP_DIR/lsof.err" &
        gl_job=$!
        gl_i=0
        while kill -0 "$gl_job" 2>/dev/null; do
            if [ "$gl_i" -ge 15 ]; then
                kill "$gl_job" 2>/dev/null || true
                GO_LIST=unreadable
                return 0
            fi
            sleep 1
            gl_i=$((gl_i + 1))
        done
        gl_rc=0
        wait "$gl_job" || gl_rc=$?
        if [ "$gl_rc" -gt 1 ]; then
            GO_LIST=unreadable
            return 0
        fi
        gl_found=$(awk -v uid="$gl_uid" '
            /^p/ { pid = substr($0, 2); owner = "" }
            /^u/ { owner = substr($0, 2) }
            /^ftxt/ { if (owner == uid && !(pid in seen)) { seen[pid] = 1; print pid } }
        ' "$TMP_DIR/lsof.out")
    elif [ -d /proc/self ]; then
        for gl_exe in /proc/[0-9]*/exe; do
            [ -e "$gl_exe" ] || continue
            gl_p=${gl_exe#/proc/}
            gl_p=${gl_p%/exe}
            [ -O "/proc/$gl_p" ] || continue
            # -ef is not in POSIX, but every sh this script runs under has it.
# shellcheck disable=SC3013
            if [ "$gl_exe" -ef "$GO_REAL" ]; then
                gl_found="$gl_found$gl_p$NL"
            fi
        done
    else
        GO_LIST=unreadable
        return 0
    fi
    gl_anc=$(go_ancestors)
    for gl_pid in $gl_found; do
        case "$gl_pid" in
            *[!0-9]*) continue ;;
        esac
        case "$gl_anc" in
            *" $gl_pid "*) continue ;;
        esac
        GO_PIDS="${GO_PIDS:+$GO_PIDS }$gl_pid"
    done
}

# Whether the process still runs the Go moai file, read again just before it is signalled: a pid
# can be given to another program between the listing and the signal.
go_pid_is_go() {
    if [ -n "$GO_LSOF" ]; then
        gp_out=$("$GO_LSOF" -nP -a -p "$1" -d txt -F n 2>/dev/null || true)
        printf '%s\n' "$gp_out" | sed -n 's/^n//p' >"$TMP_DIR/pidfiles"
        while IFS= read -r gp_file; do
            # -ef is not in POSIX, but every sh this script runs under has it.
# shellcheck disable=SC3013
            if [ -n "$gp_file" ] && [ "$gp_file" -ef "$GO_REAL" ]; then
                return 0
            fi
        done <"$TMP_DIR/pidfiles"
        return 1
    fi
    # -ef is not in POSIX, but every sh this script runs under has it.
# shellcheck disable=SC3013
    [ "/proc/$1/exe" -ef "$GO_REAL" ]
}

# SIGTERM, once, to each process of GO_PIDS that still runs the Go moai file, then up to ten
# seconds of waiting. Nothing else is ever sent. GO_REMAIN is what is left.
go_stop() {
    gs_sent=""
    GO_REMAIN=""
    for gs_pid in $GO_PIDS; do
        if ! go_pid_is_go "$gs_pid"; then
            print_info "pid $gs_pid no longer runs it; not signalled."
            continue
        fi
        if kill -TERM "$gs_pid" 2>/dev/null; then
            gs_sent="${gs_sent:+$gs_sent }$gs_pid"
            print_info "Sent SIGTERM to pid $gs_pid"
        else
            GO_REMAIN="${GO_REMAIN:+$GO_REMAIN }$gs_pid"
        fi
    done
    gs_wait=0
    while [ -n "$gs_sent" ] && [ "$gs_wait" -lt 10 ]; do
        gs_left=""
        for gs_pid in $gs_sent; do
            if pid_alive "$gs_pid"; then
                gs_left="${gs_left:+$gs_left }$gs_pid"
            fi
        done
        gs_sent=$gs_left
        [ -n "$gs_sent" ] || break
        sleep 1
        gs_wait=$((gs_wait + 1))
    done
    for gs_pid in $gs_sent; do
        if pid_alive "$gs_pid"; then
            GO_REMAIN="${GO_REMAIN:+$GO_REMAIN }$gs_pid"
        fi
    done
    if [ -n "$GO_REMAIN" ]; then
        print_warning "Not signalled again, still running: $GO_REMAIN (it goes on running from the moved file)"
    fi
}

# The Go edition's `moai` first on PATH (SPEC-20261207-install-go-aside): shown and asked about
# once, before the skill and agents are installed (SPEC-20261207-v3-stop-and-update-aside D-10),
# so a running Go session no longer blocks the home clean-up of that step. On a yes the
# processes that run the file get SIGTERM here (go_stop); the rename comes last (go_aside).
# GO_STAGE is `unusable` when the file cannot be moved from here, `asked` otherwise.
go_aside_ask() {
    GO_CONSENT=""
    GO_STAGE=""
    GO_PIDS=""
    GO_LIST=""
    [ -n "$GO_ON_PATH" ] || return 0
    echo ""
    if ! go_path_usable; then
        GO_STAGE=unusable
        print_warning "The moai first on your PATH is the Go edition; it was not changed."
        print_info "Preview what moving to the Rust edition changes (writes nothing):"
        echo "  $DEST/bin/moai update"
        return 0
    fi
    GO_DIR=$(dirname "$GO_PATH")
    go_base="$GO_DIR/moai.v3-backup-$(date -u +%Y%m%dT%H%M%SZ)"
    GO_BACKUP="$go_base"
    go_n=2
    while [ -e "$GO_BACKUP" ] || [ -L "$GO_BACKUP" ]; do
        GO_BACKUP="$go_base-$go_n"
        go_n=$((go_n + 1))
    done
    print_warning "The moai first on your PATH is the Go edition (v3):"
    echo "  $GO_PATH"
    if [ -L "$GO_PATH" ]; then
        echo "  a link to: $(resolve_link "$GO_PATH")"
    fi
    if [ ! -w "$GO_DIR" ]; then
        print_warning "$GO_DIR is not writable by you, so it cannot be moved from here."
    elif [ "$GO_BACKUP" != "$go_base" ]; then
        print_warning "$go_base already exists; it is never overwritten."
    else
        go_list_pids
        if [ "$GO_LIST" = unreadable ]; then
            print_warning "This installer could not list the processes that run it, so none will be stopped (the move itself does not need that)."
        elif [ -n "$GO_PIDS" ]; then
            go_pid_text=""
            for go_one in $GO_PIDS; do
                go_pid_text="${go_pid_text:+$go_pid_text, }pid $go_one"
            done
            print_warning "It is running now: $go_pid_text. Moving it aside first sends each of them SIGTERM (a request to stop, never SIGKILL) and waits up to 10 seconds."
        fi
        print_info "Move it aside so the moai you just installed is found instead? It is only renamed in its own folder, never deleted:"
        echo "  $GO_PATH -> $GO_BACKUP"
        case ":$PATH:" in
            *":$LINK_DIR:"*) ;;
            *) print_warning "$LINK_DIR is not on your PATH: after the move, moai is not found until you add it (the line is shown below)." ;;
        esac
        if [ -n "$YES" ]; then
            GO_CONSENT=1
            print_info "--yes: moving it aside"
        elif answer_source && [ -n "$ANSWER_FROM" ]; then
            if [ -n "$GO_PIDS" ]; then
                printf 'Stop them and move it aside now? [y/N] '
            else
                printf 'Move it aside now? [y/N] '
            fi
            if ! ask_line; then
                echo ""
                answer=""
            fi
            case "$answer" in
                y | Y | yes | Yes | YES) GO_CONSENT=1 ;;
            esac
        else
            print_info "No terminal to ask at, so nothing was moved (run this installer with --yes to move it)."
        fi
    fi
    GO_STAGE=asked
    if [ -n "$GO_CONSENT" ] && [ -n "$GO_PIDS" ]; then
        go_stop
    fi
}

# The rename of the Go edition's `moai` to `moai.v3-backup-<UTC>` in its own folder, when the
# one question was answered yes: never deleted, its bytes never changed. A no, no terminal to
# ask at without --yes, a folder the person cannot write to and a backup name already taken
# change nothing and print the exact `mv` command. This script never raises its rights.
go_aside() {
    [ "$GO_STAGE" = asked ] || return 0
    echo ""
    GO_MOVED=""
    if [ -n "$GO_CONSENT" ]; then
        if mv -- "$GO_PATH" "$GO_BACKUP" 2>"$TMP_DIR/mv.err"; then
            GO_MOVED=1
            print_success "Moved aside, nothing was deleted: $GO_PATH -> $GO_BACKUP"
            print_info "To undo it:"
            echo "  mv -- '$GO_BACKUP' '$GO_PATH'"
            # When the Go moai sat in the folder the new command is linked into, that place is
            # free now: link again (a link already made stays as it is).
            link_commands
            hash -r 2>/dev/null || true
        else
            print_warning "Could not move it: $(head -n 1 "$TMP_DIR/mv.err" 2>/dev/null)"
        fi
    fi
    if [ -z "$GO_MOVED" ]; then
        print_info "The Go edition's moai was not changed. To move it aside yourself:"
        echo "  mv -- '$GO_PATH' '$GO_BACKUP'"
        if [ ! -w "$GO_DIR" ]; then
            print_info "Run it as a user who can write to $GO_DIR."
        fi
        print_info "Or put the moai you just installed first on your PATH instead:"
        echo "  export PATH=\"$LINK_DIR:\$PATH\""
        PATH_SHOWN=1
    else
        go_first=$(command -v moai 2>/dev/null || true)
        # -ef is not in POSIX, but every sh this script runs under has it.
# shellcheck disable=SC3013
        if [ -n "$go_first" ] && [ "$go_first" -ef "$LINK_DIR/moai" ]; then
            print_success "The moai first on your PATH is now the one just installed: $go_first"
        else
            print_path_line
        fi
    fi
    print_info "Preview what moving to the Rust edition changes (writes nothing):"
    echo "  $DEST/bin/moai update"
}

# Notes that a preview or an applied answer still leaves something for the person: a file in
# conflict, a folder the plan could not take, a conflict that stayed beside what was written.
# The closing notice is for an install that has nothing left to do (SPEC-20261208-star-notice
# REQ-4). `moai update --json` answers one compact line, so a plain match is enough.
note_left_over() {
    case "$1" in
        *'"action":"conflict"'* | *'"status":"conflict"'* | *'"preflight":"blocked"'*) NOTICE_HOLD=1 ;;
    esac
}

# The run record has the last word on an applied answer: anything but a complete run leaves a
# part undone.
note_run_record() {
    case "$1" in
        *'"run":{'*)
            run_tail=${1#*'"run":{'}
            case "$run_tail" in
                *'"status":"complete"'*) ;;
                *) NOTICE_HOLD=1 ;;
            esac
            ;;
    esac
}

# Whether the install ends with the documentation and star notice (REQ-1, REQ-4, REQ-5): the
# skill and agents are installed or up to date, nothing is left over, no Go edition moai stays
# first on PATH, and standard output is a terminal (a pipe or a file prints what it printed).
star_notice_wanted() {
    [ -n "$SKILL_READY" ] || return 1
    [ -z "$NOTICE_HOLD" ] || return 1
    [ -t 1 ] || return 1
    case "$GO_STAGE" in
        unusable) return 1 ;;
        asked) [ -n "${GO_MOVED:-}" ] || return 1 ;;
    esac
    return 0
}

# The notice in the conversation language this run settled: a sentence that points to the
# documentation, its address, a sentence that asks for a GitHub star and the repository
# address. The only text of this script that is not English (REQ-7, REQ-10). Plain lines, no
# network call and no file written (REQ-8, REQ-9).
print_star_notice() {
    case "$LANGUAGE_CODE" in
        ko)
            docs_line="공식 문서는 여기에서 볼 수 있어요."
            star_line="moai-adk가 마음에 드셨다면 GitHub star를 눌러 주세요."
            ;;
        ja)
            docs_line="公式ドキュメントはこちらです。"
            star_line="moai-adk が気に入ったら、GitHub でスターをお願いします。"
            ;;
        zh)
            docs_line="官方文档在这里："
            star_line="如果您喜欢 moai-adk，请在 GitHub 上为它点个 Star。"
            ;;
        *)
            docs_line="Read the official documentation:"
            star_line="If you like moai-adk, please give it a star on GitHub."
            ;;
    esac
    printf '%s\n%s\n%s\n%s\n' "$docs_line" "https://adk.mo.ai.kr" "$star_line" "$REPO_URL"
}

# The improvement participation question in the language this run settled (the same sentences
# as `moai update` asks; SPEC-20261208-improvement-participation REQ-1). Plain lines; the last
# one waits for the answer.
print_participation_question() {
    case "$LANGUAGE_CODE" in
        ko)
            printf '%s\n%s\n%s' \
                "사용자 개선 참여에 동의할까요?" \
                "moai 안에서 오류가 나면 가린 이슈 초안을 보여 드리고, 보낼지 그때마다 다시 물어요." \
                '지금은 아무것도 보내지 않고, moai participation off로 언제든 끌 수 있어요. [Y/n] '
            ;;
        ja)
            printf '%s\n%s\n%s' \
                "ユーザー改善プログラムに参加しますか？" \
                "moai の内部でエラーが起きると、伏せ字にした Issue の下書きを表示し、送るかどうかをその都度たずねます。" \
                '今は何も送信しません。moai participation off でいつでもやめられます。 [Y/n] '
            ;;
        zh)
            printf '%s\n%s\n%s' \
                "是否参与用户改进计划？" \
                "当 moai 内部出错时，会显示隐去敏感内容的 Issue 草稿，并且每次发送前都会再问您。" \
                '现在不会发送任何内容，随时可用 moai participation off 关闭。 [Y/n] '
            ;;
        *)
            printf '%s\n%s\n%s' \
                "Take part in improving MoAI?" \
                "When moai fails inside, it shows you a masked issue draft and asks each time before sending it." \
                'Nothing is sent now, and moai participation off turns this off. [Y/n] '
            ;;
    esac
}

# Asks the participation question once, before the closing notice (REQ-1, REQ-3, REQ-7, REQ-26,
# REQ-27): only at a terminal, never with --yes, never in a CI or agent session, only when the
# installed moai knows the command, no answer is recorded and the home state folder is there to
# hold one. An empty line, y or yes in any case records on, every other line records off, and
# the end of input records nothing. A failure to record is not an install failure.
ask_participation() {
    [ -z "$YES" ] || return 0
    [ -z "${CI:-}" ] && [ -z "${CLAUDECODE:-}" ] && [ -z "${CLAUDE_CODE_CHILD_SESSION:-}" ] || return 0
    answer_source
    [ -n "$ANSWER_FROM" ] || return 0
    state=$("$DEST/bin/moai" participation </dev/null 2>/dev/null) || return 0
    case "$state" in
        *'"recorded":null'*) ;;
        *) return 0 ;;
    esac
    state_file=$(printf '%s' "$state" | sed -n 's/.*"path":"\([^"]*\)".*/\1/p')
    [ -n "$state_file" ] || return 0
    [ -d "${state_file%/config/participation.yaml}" ] || return 0
    echo ""
    print_participation_question
    if ! ask_line; then
        echo ""
        return 0
    fi
    reply=$(printf '%s' "$answer" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | tr '[:upper:]' '[:lower:]')
    case "$reply" in
        '' | y | yes) word=on ;;
        *) word=off ;;
    esac
    "$DEST/bin/moai" participation "$word" --if-absent </dev/null >/dev/null 2>&1 || true
    echo ""
}

finish() {
    "$DEST/bin/moai" --version </dev/null || print_warning "moai did not report its version"
    PATH_SHOWN=""
    go_aside
    # The language is recorded once the Go edition's file has been moved aside (go_aside
    # above): a Go-era HOME state folder refuses every HOME write, so recording it before
    # that move only printed a warning and left the language unrecorded. Still before the
    # closing notice, so the last screen lines stay the notice.
    record_language
    warn_path_first_moai
    if [ -z "$PATH_SHOWN" ]; then
        case ":$PATH:" in
            *":$LINK_DIR:"*)
                # The earlier command folder was left as it is and the shell still finds
                # another `moai` first: say how to put the link folder first.
                if [ -n "$EARLIER_KEPT" ]; then
                    finish_first=$(command -v moai 2>/dev/null || true)
                    # -ef is not in POSIX, but every sh this script runs under has it.
                    # shellcheck disable=SC3013
                    if [ -n "$finish_first" ] && ! [ "$finish_first" -ef "$LINK_DIR/moai" ]; then
                        echo ""
                        print_path_line
                    fi
                fi
                ;;
            *)
                echo ""
                print_path_line
                ;;
        esac
    fi
    echo ""
    print_success "Installation complete!"
    echo ""
    print_info "Next steps:"
    n=1
    if [ -z "$SKILL_READY" ]; then
        echo "  $n. Install the MoAI skill and agents (shows what it writes, then asks): moai update"
        n=$((n + 1))
    fi
    echo "  $n. Make a project folder and enter it: mkdir my-project && cd my-project"
    n=$((n + 1))
    echo "  $n. Start a session there, then set the project up inside it:"
    # One entry per host found, or Claude Code when none was: the list is split on purpose.
    # shellcheck disable=SC2086
    for host in ${HOSTS:-claude}; do
        case "$host" in
            claude) echo "     Claude Code: moai cc (or moai glm; -l leader, -a agent), then /moai project" ;;
        esac
    done
    echo ""
    if [ -n "$HOME_NOT_READY" ]; then
        print_warning "$HOME_NOT_READY"
        echo ""
    fi
    ask_participation
    if star_notice_wanted; then
        print_star_notice
    else
        print_info "Documentation: $REPO_URL"
    fi
}

main() {
    VERSION=""
    INSTALL_DIR="${MOAI_INSTALL_DIR:-}"
    CHANNEL="stable"
    LANGUAGE_CODE=""
    YES=""
    HOSTS=""
    SKILL_READY=""
    HOME_NOT_READY=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --version)
                [ $# -ge 2 ] || die "--version needs a value"
                # `v4.2650.0` and the tag `moai-adk-v4.2650.0` name the same version.
                VERSION="${2#"$TAG_PREFIX"}"
                VERSION="${VERSION#v}"
                valid_version "$VERSION" || die "Not a version: '$2'"
                shift 2
                ;;
            --install-dir)
                [ $# -ge 2 ] || die "--install-dir needs a value"
                INSTALL_DIR="$2"
                shift 2
                ;;
            --channel)
                [ $# -ge 2 ] || die "--channel needs a value"
                CHANNEL="$2"
                case "$CHANNEL" in stable | rc) ;; *) die "Unknown channel: $CHANNEL (stable or rc)" ;; esac
                shift 2
                ;;
            --language)
                [ $# -ge 2 ] || die "--language needs a value"
                valid_language "$2" || die "Not a language code: '$2' (for example en, ko, ja, zh)"
                LANGUAGE_CODE="$2"
                shift 2
                ;;
            --yes)
                YES=1
                shift
                ;;
            -h | --help)
                usage
                exit 0
                ;;
            *)
                print_error "Unknown option: $1"
                echo "Use --help for usage information"
                exit 1
                ;;
        esac
    done

    # Releases are read over https only (file:// for the tests): the checksum comes from the
    # same place as the archive, so a plain-http source would make the check meaningless.
    for url in "$RELEASE_BASE" "$RELEASE_FEED" "$RELEASE_API"; do
        case "$url" in
            https://* | file://*) ;;
            *) die "Release sources must be https:// (or file://): $url" ;;
        esac
    done

    echo ""
    echo "MoAI-ADK installer (Rust edition)"
    echo ""
    resolve_language
    detect_target
    TMP_DIR=$(mktemp -d)
    if [ -z "$VERSION" ]; then
        latest_version
    else
        print_info "Installing version: $VERSION"
    fi
    download_and_verify
    extract
    inspect
    place
    link_commands
    link_earlier_bin
    go_aside_ask
    install_skill
    finish
}

main "$@"
