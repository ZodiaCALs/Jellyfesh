//! This computer as the Jellyfesh Pro server is told it when a code signs it
//! in (ADR-0043 §2): the system from os-release (the host's, in the Flatpak)
//! and the model from the firmware's DMI fields. Never the computer's name.

/// The system's name and version from an os-release file's text:
/// `PRETTY_NAME`, else `NAME` and `VERSION_ID`, else "Linux".
pub fn os_name(os_release: &str) -> String {
    let field = |key: &str| {
        os_release.lines().find_map(|line| {
            let value = line.trim().strip_prefix(key)?.strip_prefix('=')?;
            let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
            (!value.is_empty()).then(|| value.to_owned())
        })
    };
    field("PRETTY_NAME")
        .or_else(|| {
            field("NAME").map(|name| {
                [name, field("VERSION_ID").unwrap_or_default()]
                    .join(" ")
                    .trim()
                    .to_owned()
            })
        })
        .unwrap_or_else(|| "Linux".to_owned())
}

/// What firmware writes when nobody filled the field in.
fn placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.is_empty()
        || lower.contains("to be filled")
        || lower.contains("not specified")
        || lower.contains("default string")
        || lower.contains("system product name")
        || lower.contains("system manufacturer")
        || lower == "none"
        || lower == "o.e.m."
        || lower == "oem"
}

/// The model from the firmware's vendor and product names ("LENOVO" and
/// "21CB00A2US" give "LENOVO 21CB00A2US"; a product name that already starts
/// with the vendor keeps it once); empty when the firmware gives neither.
pub fn model(vendor: &str, product: &str) -> String {
    let vendor = vendor.trim();
    let product = product.trim();
    let vendor = if placeholder(vendor) { "" } else { vendor };
    let product = if placeholder(product) { "" } else { product };
    if product
        .to_ascii_lowercase()
        .starts_with(&vendor.to_ascii_lowercase())
    {
        return product.to_owned();
    }
    [vendor, product]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_comes_from_os_release() {
        assert_eq!(
            os_name("NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n"),
            "Ubuntu 24.04.1 LTS"
        );
        assert_eq!(os_name("NAME=Fedora Linux\nVERSION_ID=41\n"), "Fedora Linux 41");
        assert_eq!(os_name("NAME=Arch Linux\n"), "Arch Linux");
        assert_eq!(os_name(""), "Linux");
    }

    #[test]
    fn the_model_comes_from_the_firmware_without_its_placeholders() {
        assert_eq!(model("LENOVO", "21CB00A2US"), "LENOVO 21CB00A2US");
        assert_eq!(
            model("Framework", "Framework Laptop 13 (AMD Ryzen 7040Series)"),
            "Framework Laptop 13 (AMD Ryzen 7040Series)"
        );
        assert_eq!(model("System manufacturer", "System Product Name"), "");
        assert_eq!(model("Dell Inc.", "To Be Filled By O.E.M."), "Dell Inc.");
        assert_eq!(model("", ""), "");
    }
}
