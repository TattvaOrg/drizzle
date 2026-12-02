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

    local config_kdl="${LNIRI_CONFIG:-${HOME}/.config/lniri/config.kdl}"
    local lniri_dir
    lniri_dir="$(dirname "${config_kdl}")"

    local tmp_kdl
    tmp_kdl="$(mktemp)"
    cat << 'EOF' > "${tmp_kdl}"
// drizzle-liquid dock rule
layer-rule {
    match namespace="drizzle-liquid"
    geometry-corner-radius 48
    shadow {
        on
        softness 24
        spread 2
        offset x=0 y=6
        color "#00000044"
    }
    background-effect {
        blur true
        xray true
        liquid-glass {
            mode "kwin-glass"
            refraction-strength 3.8
            power-factor 3.2
            refraction-bevel-intensity 10.0
            refraction-offset-strength 9.0
            edge-thickness 0.22
            oklab-saturation 1.0
            fringing 0.20
            glow-weight 0.28
            edge-lighting 0.35
            saturation 1.15
            vibrancy 0.25
            adaptive-dim 0.0
            adaptive-boost 0.0
        }
    }
}
EOF

    if ! lniri validate -c "${tmp_kdl}" >/dev/null 2>&1; then
        rm -f "${tmp_kdl}"
        echo "lniri is not detected - true liquid glass will not be supported without lniri"
        return 0
    fi

    mkdir -p "${lniri_dir}"
    if [[ -f "${config_kdl}" ]]; then
        if grep -q 'namespace="drizzle-liquid"' "${config_kdl}"; then
            rm -f "${tmp_kdl}"
            echo "lniri drizzle-liquid layer-rule already present in ${config_kdl}"
            return 0
        fi
        cp "${config_kdl}" "${config_kdl}.drizzle.bak"
        printf '\n' >> "${config_kdl}"
        cat "${tmp_kdl}" >> "${config_kdl}"
        rm -f "${tmp_kdl}"
        if ! lniri validate -c "${config_kdl}" >/dev/null 2>&1; then
            mv "${config_kdl}.drizzle.bak" "${config_kdl}"
            echo "Warning: could not validate ${config_kdl} after adding drizzle-liquid rule; restored backup."
        else
            rm -f "${config_kdl}.drizzle.bak"
            echo "Added drizzle-liquid layer-rule directly to ${config_kdl}"
        fi
    else
        mv "${tmp_kdl}" "${config_kdl}"
        echo "Created ${config_kdl} with drizzle-liquid layer-rule"
    fi
}

install_desktop_entry() {
    local app_dir="${HOME}/.local/share/applications"
    local icon_dir="${HOME}/.local/share/icons/hicolor/scalable/apps"
    mkdir -p "${app_dir}" "${icon_dir}"

    cat << 'EOF' > "${icon_dir}/drizzle.svg"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="d" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#1e293b"/>
      <stop offset="100%" stop-color="#0f172a"/>
    </linearGradient>
  </defs>
  <rect x="4" y="4" width="56" height="56" rx="15" fill="url(#d)" stroke="#ffffff" stroke-opacity="0.16" stroke-width="1.5"/>
  <rect x="11" y="38" width="42" height="14" rx="7" fill="#ffffff" fill-opacity="0.18" stroke="#ffffff" stroke-opacity="0.45" stroke-width="1.2"/>
  <rect x="17" y="41.5" width="7" height="7" rx="2.2" fill="#ffffff" fill-opacity="0.92"/>
  <rect x="28.5" y="40.5" width="7" height="8" rx="2.2" fill="#60a5fa"/>
  <rect x="40" y="41.5" width="7" height="7" rx="2.2" fill="#ffffff" fill-opacity="0.92"/>
</svg>
EOF

    cat << EOF > "${app_dir}/drizzle-settings.desktop"
[Desktop Entry]
Type=Application
Name=Drizzle Settings
Comment=Configure the Drizzle Wayland Dock
Exec=${BIN_DIR}/drizzle gui
Icon=drizzle
Terminal=false
Categories=Settings;DesktopSettings;
EOF

    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${app_dir}" >/dev/null 2>&1 || true
    fi
}

install_service_and_start() {
    configure_lniri
    install_desktop_entry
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
