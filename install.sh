#!/usr/bin/env bash
set -euo pipefail

REPO="TattvaOrg/drizzle"
BIN_DIR="${HOME}/.local/bin"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
SERVICE_URL_MAIN="https://raw.githubusercontent.com/${REPO}/main/systemd/drizzle.service"

MODE=""
for arg in "$@"; do
    case "${arg}" in
        --release) MODE="release" ;;
        --main)    MODE="main" ;;
        --local)   MODE="local" ;;
        -h|--help)
            echo "Usage: install.sh [--release | --main | --local]"
            echo "  --release  Install latest stable release binary (recommended)"
            echo "  --main     Install from main branch CI build or source (dev only)"
            echo "  --local    Build and install from the current local checkout"
            exit 0
            ;;
        *)
            echo "Unknown option: ${arg}" >&2
            exit 1
            ;;
    esac
done

if [[ -z "${MODE}" ]]; then
    echo "drizzle installer"
    echo "  1) Install latest release (recommended)"
    echo "  2) Install from main branch directly (dev only)"
    printf "Choose an option [1]: "
    read -r choice || choice="1"
    case "${choice:-1}" in
        1) MODE="release" ;;
        2) MODE="main" ;;
        *)
            echo "Invalid choice: ${choice}" >&2
            exit 1
            ;;
    esac
fi

mkdir -p "${BIN_DIR}" "${SYSTEMD_DIR}"

download_file() {
    local url="$1"
    local dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "${url}" -o "${dest}"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "${dest}" "${url}"
    else
        echo "Error: curl or wget is required." >&2
        exit 1
    fi
}

configure_lniri() {
    if ! command -v lniri >/dev/null 2>&1; then
        echo "lniri is not detected - true liquid glass will not be supported without lniri"
        return 0
    fi

    local config_kdl=""
    if [[ -n "${LNIRI_CONFIG:-}" && -f "${LNIRI_CONFIG}" ]]; then
        config_kdl="${LNIRI_CONFIG}"
    elif [[ -n "${NIRI_CONFIG:-}" && -f "${NIRI_CONFIG}" ]]; then
        config_kdl="${NIRI_CONFIG}"
    elif [[ -f "${HOME}/.config/lniri/config.kdl" ]]; then
        config_kdl="${HOME}/.config/lniri/config.kdl"
    else
        config_kdl="${HOME}/.config/niri/config.kdl"
    fi

    local niri_dir
    niri_dir="$(dirname "${config_kdl}")"
    local drizzle_kdl="${niri_dir}/drizzle.kdl"

    mkdir -p "${niri_dir}"
    cat << 'EOF' > "${drizzle_kdl}"
layer-rule {
    match namespace="drizzle-liquid"
    geometry-corner-radius 24
    background-effect {
        blur false
        xray true
        liquid-glass {
            mode "liquid"
            liquidity 0.8
            refraction-strength 4.0
            power-factor 3.5
            refraction-power 1.5
            glow-weight 0.0
            edge-lighting 0.5
            saturation 1.1
            vibrancy 0.35
            adaptive-dim 0.0
            adaptive-boost 0.0
            physical-refraction 0.0
            lens-distortion 0.2
            fringing 0.4
        }
    }
}
EOF

    if ! lniri validate -c "${drizzle_kdl}" >/dev/null 2>&1; then
        rm -f "${drizzle_kdl}"
        echo "lniri is not detected - true liquid glass will not be supported without lniri"
        return 0
    fi

    if [[ -f "${config_kdl}" ]]; then
        if ! grep -q 'drizzle.kdl' "${config_kdl}"; then
            cp "${config_kdl}" "${config_kdl}.drizzle.bak"
            printf '\ninclude "drizzle.kdl"\n' >> "${config_kdl}"
            if ! lniri validate -c "${config_kdl}" >/dev/null 2>&1; then
                mv "${config_kdl}.drizzle.bak" "${config_kdl}"
                echo "Warning: could not validate ${config_kdl} after adding include \"drizzle.kdl\"; restored backup."
            else
                rm -f "${config_kdl}.drizzle.bak"
                echo "Configured lniri liquid-glass layer-rule in ${drizzle_kdl} and included in ${config_kdl}"
            fi
        else
            echo "lniri drizzle.kdl already referenced in ${config_kdl}"
        fi
    else
        printf 'include "drizzle.kdl"\n' > "${config_kdl}"
        echo "Created ${config_kdl} including ${drizzle_kdl}"
    fi
}

install_service_and_start() {
    configure_lniri
    if command -v systemctl >/dev/null 2>&1; then
        systemctl --user daemon-reload || true
        systemctl --user enable --now drizzle.service || true
    fi
    echo "Installed drizzle to ${BIN_DIR}/drizzle"
    echo "Run 'drizzle -h' to see all available commands."
}

install_from_release_tag() {
    local tag="$1"
    local base_url="https://github.com/${REPO}/releases/download/${tag}"
    local tmp_dir
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "${tmp_dir}"' RETURN

    echo "Downloading drizzle (${tag})..."
    download_file "${base_url}/drizzle-linux-x86_64" "${tmp_dir}/drizzle"

    if download_file "${base_url}/SHA256SUMS.txt" "${tmp_dir}/SHA256SUMS.txt" 2>/dev/null; then
        local expected actual
        expected="$(awk '{print $1}' "${tmp_dir}/SHA256SUMS.txt")"
        actual="$(sha256sum "${tmp_dir}/drizzle" | awk '{print $1}')"
        if [[ -n "${expected}" && "${expected}" != "${actual}" ]]; then
            echo "Checksum verification failed for ${tag}." >&2
            exit 1
        fi
    fi

    install -m 755 "${tmp_dir}/drizzle" "${BIN_DIR}/drizzle"

    if download_file "${base_url}/drizzle.service" "${tmp_dir}/drizzle.service" 2>/dev/null; then
        install -m 644 "${tmp_dir}/drizzle.service" "${SYSTEMD_DIR}/drizzle.service"
    else
        download_file "${SERVICE_URL_MAIN}" "${SYSTEMD_DIR}/drizzle.service"
        chmod 644 "${SYSTEMD_DIR}/drizzle.service"
    fi

    install_service_and_start
}

build_from_local_repo() {
    local repo_dir="$1"
    if ! command -v cargo >/dev/null 2>&1; then
        echo "Error: cargo is required to build from source." >&2
        exit 1
    fi
    echo "Building drizzle in release mode from ${repo_dir}..."
    cargo build --release --manifest-path "${repo_dir}/Cargo.toml"
    install -m 755 "${repo_dir}/target/release/drizzle" "${BIN_DIR}/drizzle"
    install -m 644 "${repo_dir}/systemd/drizzle.service" "${SYSTEMD_DIR}/drizzle.service"
    install_service_and_start
}

case "${MODE}" in
    release)
        api_url="https://api.github.com/repos/${REPO}/releases/latest"
        if command -v curl >/dev/null 2>&1; then
            latest_tag="$(curl -fsSL "${api_url}" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
        else
            latest_tag="$(wget -qO- "${api_url}" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
        fi
        if [[ -z "${latest_tag}" ]]; then
            echo "No stable GitHub release found yet. Use '--main' for dev-main or build locally." >&2
            exit 1
        fi
        install_from_release_tag "${latest_tag}"
        ;;

    main)
        echo "Checking main branch CI release (dev-main)..."
        if install_from_release_tag "dev-main" 2>/dev/null; then
            exit 0
        fi
        echo "CI binary for dev-main not found; building from main branch source..."
        tmp_repo="$(mktemp -d)"
        trap 'rm -rf "${tmp_repo}"' EXIT
        git clone --depth 1 --branch main "https://github.com/${REPO}.git" "${tmp_repo}"
        build_from_local_repo "${tmp_repo}"
        ;;

    local)
        script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
        build_from_local_repo "${script_dir}"
        ;;
esac
